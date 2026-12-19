//! Persistent conversations share native navigation and the owner's model account.
//! Only explicit Send calls the model; memory and record proposals stay reviewable.

use std::time::Duration;

pub(crate) mod studio;
use assistant::studio as work;
mod task_directory;
mod thread_directory;
mod thread_scroll;
use thread_scroll::ThreadScroll;
mod actions;
mod event_review_cards;
mod extension_cards;
use actions::Actions;
mod message_actions;
mod model_task_cards;
mod thread_view;
mod trace;
use thread_view::{DisplayRow, ThreadView};

use nsh_base::{alert_dialog, button, nav_page, text_view};
use nsh_core::{element::NavPage, picker::PickRequest, prelude::*};

use crate::{
    features::{assistant, assistant::model::Role},
    i18n::s,
    infrastructure::{clock, photos},
    shell::{
        components::parts::{status_bar, top_bar},
        nav,
        nav::Route,
    },
    ui::{
        Btn, Icon, IconBtn, Lift, Size, Type, Typo, Variant, color,
        feedback::{appear, spinner},
        field::{composer_input, field, text_input},
        icon, space,
        surface::{HAIRLINE, card, hairline},
        theme::{material, motion, radius, shadow, size},
    },
};
use navi_health::{meal::Day, recognition::Lang};

#[derive(Clone, Copy)]
struct PreviewPhoto(Signal<Option<String>>);

fn copy(en: &'static str, zh: &'static str) -> &'static str {
    if s().lang == Lang::Zh { zh } else { en }
}

fn format_time_hm(ms: i64) -> String {
    let dt = clock::zoned(ms).datetime();
    format!("{:02}:{:02}", dt.hour(), dt.minute())
}

fn meal_starter_prompt() -> &'static str {
    match clock::zoned(clock::now_ms()).hour() {
        5..=10 => copy("Breakfast: ", "早餐吃了"),
        11..=14 => copy("Lunch: ", "午餐吃了"),
        15..=16 => copy("Snack: ", "下午茶吃了"),
        17..=21 => copy("Dinner: ", "晚餐吃了"),
        _ => copy("Snack: ", "夜宵吃了"),
    }
}

/// Generic record and extension starters resume Main's existing unsent draft.
/// Explicit scoped questions use ask_context instead.
pub fn ask(prefill: &str) {
    if !prefill.is_empty()
        && let Err(problem) = assistant::prefill_starter(prefill.to_owned())
    {
        log::warn!("assistant: could not prefill the composer: {problem}");
    }
    nav::push(Route::Assistant);
}

/// Open an explicit question with its originating context, preserving any
/// different unsent conversation in history. Only Send starts the model.
pub fn ask_context(prefill: String, lens: work::Lens) -> Result<(), String> {
    work::attach(lens, prefill)?;
    nav::push(Route::Assistant);
    Ok(())
}

/// What the conversation does as it opens from a capture entry.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Opening {
    #[default]
    Read,
    /// Focus the composer: the shortest path to writing a record.
    Type,
    /// Open the photo picker straight away.
    Photos,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct PendingOpening(Opening);

/// Open the conversation for capture; the composer consumes the intent once.
pub(crate) fn open_to(opening: Opening) {
    if let Err(err) = work::attach_page(nav::tab()) {
        crate::ui::toast::show_toast(err, None);
    }
    global::<PendingOpening>().set(PendingOpening(opening));
    nav::push(crate::shell::nav::Route::Assistant);
}

fn take_opening() -> Opening {
    let pending = global::<PendingOpening>();
    let opening = pending.get_untracked().0;
    if opening != Opening::Read {
        pending.set(PendingOpening(Opening::Read));
    }
    opening
}

pub(crate) fn title() -> &'static str {
    copy("Personal Agent", "个人助理")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Chat,
    Directory,
    Pending,
    Tasks,
}

fn report(error: Signal<Option<String>>, result: Result<(), String>) {
    error.try_set(result.err());
}

fn chat_toolbar(
    conversation_title: impl Fn() -> String + 'static,
    back: impl Fn() + 'static,
    directory: impl Fn() + 'static,
) -> View {
    use crate::ui::toolbar::ToolbarIcon;
    let pending = computed(|| assistant::thread_list().iter().any(|t| t.pending_count > 0));
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .pt_safe_area_plus(px(6.0))
        .pb_2()
        .px(px(14.0))
        .child(ToolbarIcon::new(Icon::ChevronLeft, || s().back.into()).on_press(back))
        .child(
            button()
                .on_press(directory)
                .test_id("conversation-directory")
                .accessibility_label(|| Some(copy("Threads", "主题").into()))
                .flex_1()
                .min_w(px(0.))
                .min_h(px(48.))
                .flex_row()
                .gap_2()
                .items_center()
                .active(|s| s.opacity(0.6))
                .child(
                    text(conversation_title)
                        .typo(Type::Headline)
                        .number_of_lines(1)
                        .role(AccessibilityRole::Header)
                        .flex_shrink(1.)
                        .text_color(color::ink()),
                )
                .child(icon(Icon::ChevronDown, 14., color::muted()))
                .child(when(
                    move || pending.get(),
                    || view().size(px(7.)).rounded_full().bg(color::accent()),
                )),
        )
        .child(
            button()
                .on_press(|| {
                    dismiss_keyboard();
                    if !assistant::ready() {
                        configure_model();
                        return;
                    }
                    crate::shell::presentation::present(
                        crate::shell::presentation::Task::ModelPicker,
                    )
                })
                .disabled(crate::features::settings::preferences::model_switch_blocked)
                .accessibility_label(|| {
                    if !assistant::ready() {
                        return Some(copy("Set up model", "设置模型").into());
                    }
                    Some(
                        format!(
                            "{}, {}",
                            copy("Switch model", "切换模型"),
                            crate::features::models::ui::model_picker::active_name()
                        )
                        .into(),
                    )
                })
                .rounded_full()
                .style_with(crate::ui::material::card_face)
                .max_w(relative(0.36))
                .min_h(px(40.))
                .px_3()
                .gap_1()
                .flex_row()
                .items_center()
                .active(|s| s.bg(color::surface_2()))
                .child(when(assistant::busy, || spinner(14., color::accent_ink())))
                .child(
                    text(|| {
                        if assistant::busy() {
                            copy("Working", "处理中").to_owned()
                        } else if !assistant::ready() {
                            copy("Set up model", "设置模型").to_owned()
                        } else {
                            crate::features::models::ui::model_picker::active_name().to_string()
                        }
                    })
                    .number_of_lines(1)
                    .flex_shrink(1.)
                    .typo(Type::Subhead)
                    .text_color(color::accent_ink()),
                )
                .child(when(
                    || assistant::ready() && !assistant::busy(),
                    || icon(Icon::ChevronDown, 13., color::muted()),
                )),
        )
}

fn keyboard_remainder(window_height: f32, root_height: Option<f32>, reported: f32) -> f32 {
    let native_shrink = root_height.map_or(0.0, |height| (window_height - height).max(0.0));
    (reported - native_shrink).max(0.0)
}

/// The empty state and the attachment menu share one set of destinations.
#[derive(Clone, Copy)]
struct ComposerTools {
    focus: ElementRef,
    favorites: Signal<bool>,
    menu: Signal<bool>,
}

pub(crate) fn page() -> NavPage {
    // A calendar visit alone isn't a draft. A message or an attachment,
    // however, keeps its date through Back, model setup and restart.
    cleanup(|| {
        untracked(|| {
            if assistant::composer_day().is_some()
                && assistant::composer_text().trim().is_empty()
                && assistant::attachments().is_empty()
                && let Err(problem) = assistant::set_composer_day(None)
            {
                log::warn!("assistant: could not clear the empty draft date: {problem}");
            }
        });
    });
    let panel = signal(Panel::Chat);
    let root_height = signal(None::<f32>);
    // Android may overlay its IME or resize the native root. Consume only
    // the keyboard height the native root has not already made room for.
    let keyboard_shrink = move || {
        root_height
            .get()
            .map_or(0.0, |height| (window().height.0 - height).max(0.0))
    };
    let keyboard_open = computed(move || keyboard_height().0 > 0.0 || keyboard_shrink() > 100.0);
    let keyboard_padding =
        move || keyboard_remainder(window().height.0, root_height.get(), keyboard_height().0);
    let input = nsh_core::element::linked_signal(move || {
        assistant::selected_segment();
        assistant::composer_text()
    });
    provide_context(assistant::context::watch(input));
    let error = signal(None::<String>);
    let asking = signal(false);
    let composer_height = signal(96.0f32);
    let thread_height = signal(0.0f32);
    let tools = ComposerTools {
        focus: element_ref(),
        favorites: signal(false),
        menu: signal(false),
    };
    let preview_photo = signal(None::<String>);
    provide_context(PreviewPhoto(preview_photo));
    let selection = signal(None::<String>);
    provide_context(message_actions::TextSelection(selection));
    let shown = signal(40usize);
    let messages = ThreadView::new(shown);
    let thread = ThreadScroll::new();
    provide_context(thread);
    let list = thread.list;
    let following = thread.following;
    effect(move || {
        if let Some(id) = assistant::capture_focus() {
            if let Some(history) = messages.history_for_capture(&id) {
                following.set(false);
                shown.update(|n| *n = (*n).max(history));
            } else {
                assistant::clear_capture_focus(&id);
            }
        }
        if let Some(id) = assistant::history_focus() {
            if let Some(history) = messages.history_for_message(&id) {
                following.set(false);
                shown.update(|n| *n = (*n).max(history));
            } else {
                assistant::clear_history_focus(&id);
            }
        }
    });
    let scroll_signature = computed(move || {
        assistant::with_current(|session| {
            (
                session.map(|s| s.id.clone()),
                messages.count(),
                session
                    .and_then(|s| s.messages.last())
                    .map_or(0, |m| m.text.len()),
            )
        })
    });
    let previous = stored(None::<(Option<String>, usize, usize)>);
    effect(move || {
        let signature = scroll_signature.get();
        let prior = previous.replace(Some(signature.clone()));
        let switched = prior.as_ref().map(|s| &s.0) != Some(&signature.0);
        if switched {
            if let Some((Some(id), _, _)) = &prior {
                thread.remember(id, shown.get_untracked());
            }
            thread.reset();
            messages.reset_earlier();
            if assistant::capture_focus().is_none() && assistant::history_focus().is_none() {
                thread.restore(signature.0.as_deref(), shown);
            }
            if messages.count() < 40 {
                messages.load_earlier(thread, error, false);
            }
        }
        if switched {
            thread.follow_after_layout();
        } else if let Some((_, count, bytes)) = prior {
            let appended = signature.1.saturating_sub(count);
            if !following.get_untracked() {
                // The 40-row window slides at the live edge only. Don't evict
                // the first visible message while someone is reading above it.
                if appended > 0 && signature.1 > shown.get_untracked() {
                    shown.update(|limit| *limit = (*limit).min(count) + appended);
                }
                if (appended > 0 || (signature.1 == count && signature.2 > bytes))
                    && !thread.unread.get_untracked()
                {
                    thread.unread.set(true);
                }
            } else if appended > 0 {
                thread.follow_after_layout();
            }
        }
    });
    let conversation_title = computed(thread_directory::selected_title);
    let selected_task = signal(None::<assistant::TaskSummary>);
    let retry_target = computed(|| {
        assistant::with_current(|s| {
            let session = s?;
            let (_, attempt, _) = session.retry_attempt()?;
            let reason = attempt
                .failure_note
                .clone()
                .unwrap_or_else(assistant::status_text);
            Some((attempt.id.clone(), reason))
        })
    });
    provide_context(RetryTarget(retry_target));
    let back = move || {
        if preview_photo.get_untracked().is_some() {
            preview_photo.set(None);
        } else if panel.get_untracked() == Panel::Tasks
            && selected_task.with_untracked(Option::is_some)
        {
            selected_task.set(None);
        } else if matches!(panel.get_untracked(), Panel::Pending | Panel::Tasks) {
            panel.set(Panel::Directory);
        } else if panel.get_untracked() == Panel::Directory {
            panel.set(Panel::Chat);
        } else {
            nav::pop();
        }
    };
    let start = move || {
        if assistant::busy() {
            return;
        }
        assistant::begin_topic();
        input.set(String::new());
        panel.set(Panel::Chat);
        shown.set(40);
        tools.menu.set(false);
        error.set(None);
        set_timeout(Duration::from_millis(260), move || tools.focus.focus());
    };
    // The drawer overlays the mounted chat. Opening it must not reset the
    // input, either scroll anchor or the open disclosure in the timeline.
    let page_panel = computed(move || match panel.get() {
        Panel::Directory => Panel::Chat,
        other => other,
    });
    let show_directory = move || {
        dismiss_keyboard();
        assistant::refresh_directory();
        tools.menu.set(false);
        panel.set(Panel::Directory);
    };
    let action_host = actions::host();
    let drawer = nsh_base::sheet()
        .side(Placement::Left)
        .open(move || Some(panel.get() == Panel::Directory))
        .auto_focus(false)
        .on_open_change(move |event: &nsh_base::SheetEvent| {
            if matches!(event, nsh_base::SheetEvent::OpenChange(false, _))
                && panel.get_untracked() == Panel::Directory
            {
                panel.set(Panel::Chat);
            }
        })
        .backdrop_style(|s| s.bg(color::scrim()))
        .popup_style(|s| crate::ui::material::dialog_finish(s).rounded_r(px(26.)))
        .child(
            view()
                .test_id("thread-drawer")
                .w(move || px((window().width.0 * 0.89).min(410.)))
                .pan_activation(PanActivation::default().direction(PanDirection::Left))
                .on_pan_end(move |e: &nsh_core::element::PanEvent| {
                    if !e.cancelled
                        && e.translation.x.0 < -64.
                        && -e.translation.x.0 > e.translation.y.0.abs() * 1.6
                    {
                        panel.set(Panel::Chat);
                    }
                })
                .flex_1()
                .pt_safe_area_plus(px(6.))
                .child(
                    view()
                        .px_4()
                        .flex_row()
                        .items_center()
                        .child(
                            text(copy("Threads", "对话"))
                                .typo(Type::PageTitle)
                                .text_color(color::ink())
                                .flex_1(),
                        )
                        .child(
                            IconBtn::new(Icon::Close, || s().close.into())
                                .on_press(move || panel.set(Panel::Chat)),
                        ),
                )
                .child(thread_directory::directory(panel, error, start)),
        );
    nav_page()
        .title(|| SharedString::from(title()))
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(move || preview_photo.with(Option::is_none) && panel.get() == Panel::Chat)
        .on_back_press(back)
        .child(
            crate::ui::surface::viewport()
                .test_id("conversation-root")
                .pan_activation(PanActivation::default().direction(PanDirection::Right))
                .on_pan_end(move|e:&nsh_core::element::PanEvent|{
                    if !e.cancelled && panel.get_untracked()==Panel::Chat && e.origin.x.0<72. && e.translation.x.0>64. && e.translation.x.0>e.translation.y.0.abs()*1.6{show_directory();}
                })
                .on_layout(move |bounds: &Bounds<Points>| {
                    root_height.set(Some(bounds.size.height.0))
                })
                .pb(move || px(keyboard_padding()))
                .child(dynamic(move || match page_panel.get() {
                    Panel::Chat | Panel::Directory => chat_toolbar(
                        move || conversation_title.get(),
                        back,
                        show_directory,
                    ).into_element(),

                    Panel::Pending => {
                        top_bar(|| copy("Drafts & approvals", "草稿与待确认").into(), back, None)
                            .into_element()
                    }
                    Panel::Tasks => top_bar(
                        move || if selected_task.with(Option::is_some) { copy("Task details", "任务详情") } else { copy("Tasks", "任务") }.into(),
                        back,
                        None,
                    ).into_element(),

                }))
                .child(when(
                    move || error.get().or_else(assistant::error).is_some(),
                    move || {
                        view()
                            .mx(px(space::GUTTER))
                            .mt_2()
                            .px_3()
                            .py_2()
                            .rounded(px(radius::FIELD))
                            .bg(color::danger_soft())
                            .flex_row()
                            .items_start()
                            .gap_2()
                            .child(
                                view()
                                    .pt(px(1.0))
                                    .child(icon(Icon::Alert, 16.0, color::danger())),
                            )
                            .child(
                                text(move || {
                                    error.get().or_else(assistant::error).unwrap_or_default()
                                })
                                .typo(Type::Subhead)
                                .text_color(color::danger())
                                .flex_1()
                                .min_w(px(0.0)),
                            )
                    },
                ))
                .child(dynamic(move || match page_panel.get() {
                    Panel::Chat | Panel::Directory => view()
                        .flex_1()
                        .child(when(assistant::is_archived_segment, move || {
                            view()
                                .mx(px(space::GUTTER))
                                .py_2()
                                .gap_2()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .child(
                                    view()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .gap_1()
                                        .child(
                                            text(copy("Viewing an earlier item", "正在查看历史事项"))
                                                .typo(Type::Headline)
                                                .text_color(color::ink()),
                                        )
                                        .child(
                                            text(move || {
                                                assistant::with_current(|s| {
                                                    s.map(|s| {
                                                        crate::i18n::s().long_date(clock::day_of(
                                                            s.updated_at_ms,
                                                        ))
                                                    })
                                                    .unwrap_or_default()
                                                })
                                            })
                                            .typo(Type::Caption)
                                            .text_color(color::muted()),
                                        ),
                                )
                                .child(
                                    Btn::tonal()
                                        .size(Size::Small)
                                        .label(|| copy("Return to latest", "回到最新").into())
                                        .disabled(assistant::busy)
                                        .on_press(move || {
                                            if thread_directory::latest(error) {
                                                thread.latest();
                                            }
                                        }),
                                )
                        }))
                        .child(
                            view()
                                .flex_1()
                                .on_layout(move |bounds: &Bounds<Points>| {
                                    let height = bounds.size.height.0;
                                    if (thread_height.get_untracked() - height).abs() > 0.5 {
                                        thread_height.set(height);
                                        thread.follow_after_layout();
                                    }
                                })
                                .child(
                                    crate::ui::surface::form_scroll()
                                        .test_id("assistant-thread-scroll")
                                        .element_ref(&list)
                                        .on_scroll(move |event: &nsh_core::element::ScrollEvent| {
                                            if thread.observe_scroll(event)
                                                && messages.can_load_earlier()
                                                && !messages.loading.get_untracked()
                                            {
                                                messages.load_earlier(thread, error, true);
                                            }
                                        })
                                        .flex_1()
                                        .child(
                                            view()
                                                .on_layout(move |bounds: &Bounds<Points>| {
                                                    thread.content_layout(bounds.size.height.0);
                                                })
                                                .px(px(space::GUTTER))
                                                .pt_3()
                                                .pb(px(28.0))
                                                .gap_4()
                                                .child(when(
                                                    move || {
                                                        messages.rows.with(Vec::is_empty)
                                                            && !messages.loading.get()
                                                            && !messages.can_load_earlier()
                                                            && !assistant::is_archived_segment()
                                                    },
                                                    move || empty(input, error, tools, thread_height,panel),
                                                ))
                                                .child(when(
                                                    move || messages.can_load_earlier(),
                                                    move || {
                                                        view().items_center().child(
                                                            when(move || messages.loading.get(), || {
                                                                view().flex_row().gap_2().items_center().py_2()
                                                                    .child(spinner(14.0, color::muted()))
                                                                    .child(text(copy("Loading earlier messages…", "正在加载更早消息…")).typo(Type::Caption).text_color(color::muted()))
                                                            }).otherwise(move || {
                                                                Btn::ghost().size(Size::Small)
                                                                    .label(|| copy("Earlier messages", "更早的消息").into())
                                                                    .on_press(move || messages.load_earlier(thread, error, true))
                                                            })
                                                        )
                                                    },
                                                ))
                                                .child(each(
                                                    move || messages.rows.get(),
                                                    |row: &DisplayRow| (row.segment_id.clone(), row.message.id.clone()),
                                                    move |message, _| message_row(message,messages,tools,error),
                                                ))
                                                .child(pending(error)),
                                        ),
                                )
                                .child(when(
                                    move || !following.get() && !assistant::is_archived_segment(),
                                    move || {
                                        view()
                                            .absolute()
                                            .left_0()
                                            .right_0()
                                            .bottom(px(12.0))
                                            .items_center()
                                            .pointer_events(PointerEvents::BoxNone)
                                            .child(
                                                Btn::secondary()
                                                    .size(Size::Small)
                                                    .icon(Icon::ChevronDown)
                                                    .label(move || {
                                                        if thread.unread.get() {
                                                            copy("New messages", "有新消息")
                                                        } else {
                                                            copy("Back to latest", "回到最新")
                                                        }.into()
                                                    })
                                                    .on_press(move || thread.latest())
                                                    .lift(&shadow::FLOAT),
                                            )
                                    },
                                )),
                        )
                        .child(
                            when(assistant::can_compose, move || {
                                composer(
                                    input,
                                    tools,
                                    composer_height,
                                    error,
                                    asking,
                                    move || keyboard_open.get(),
                                )
                            })
                            .otherwise(|| view().pb_safe_area_plus(px(12.0))),
                        )
                        .into_element(),

                    Panel::Pending => thread_directory::pending(panel, error).into_element(),
                    Panel::Tasks => task_directory::page(panel, selected_task, error).into_element(),
                }))
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .pointer_events(PointerEvents::BoxNone)
                        .style_when(move || tools.favorites.get(), |s| s.hidden())
                        .accessibility_elements_hidden(move || tools.favorites.get())
                        .child(crate::ui::toast::toast_host(move || {
                            if panel.get() == Panel::Chat && assistant::can_compose() {
                                composer_height.get() + 12.0
                            } else {
                                safe_area().bottom.0 + 12.0
                            }
                        })),
                )
                .child(drawer).child(action_host).child(message_actions::selection_sheet(selection)).child(photo_lightbox(preview_photo)),
        )
}

fn photo_lightbox(preview_photo: Signal<Option<String>>) -> impl IntoElement {
    when(
        move || preview_photo.with(Option::is_some),
        move || {
            let dismiss = move || preview_photo.set(None);
            let source = photos::resource(move || preview_photo.get(), photos::MediaSize::Original);
            view()
                .test_id("conversation-photo-preview")
                .absolute()
                .inset_0()
                .z_index(10)
                .bg(color::media_scrim().opacity(0.92))
                .child(
                    button()
                        .accessibility_label(|| {
                            Some(copy("Close photo preview", "关闭照片预览").into())
                        })
                        .on_press(dismiss)
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .p_4()
                        .child(
                            image(move || source.get().unwrap_or_else(|| "".into()))
                                .size_full()
                                .object_fit(ResizeMode::Contain)
                                .accessibility_elements_hidden(true),
                        ),
                )
                .child(
                    view()
                        .absolute()
                        .bottom(move || px(safe_area().bottom.0 + 16.0))
                        .left(px(space::GUTTER))
                        .child(crate::features::storage::ui::original_control(move || {
                            preview_photo.get()
                        })),
                )
                .child(
                    view()
                        .absolute()
                        .top(move || px(safe_area().top.0 + 12.0))
                        .right(px(space::GUTTER))
                        .child(
                            IconBtn::new(Icon::Close, || s().close.into())
                                .variant(Variant::Glass)
                                .on_press(dismiss),
                        ),
                )
        },
    )
}

fn empty(
    input: nsh_core::element::LinkedSignal<String>,
    error: Signal<Option<String>>,
    tools: ComposerTools,
    thread_height: Signal<f32>,
    panel: Signal<Panel>,
) -> impl IntoElement {
    let tab = untracked(nav::tab);
    // Measure the space between the toolbar and composer. An overlay IME
    // and a resized Android root leave different amounts of room here.
    let room = move || thread_height.get() / font_scale();
    let drafting =
        move || input.with(|t| !t.trim().is_empty()) || !assistant::attachments().is_empty();
    let dated = || assistant::composer_day().is_some();
    let hour = clock::hour_minute(clock::now_ms()).0;
    let greeting = match hour {
        5..=10 => copy("Good morning", "早上好"),
        11..=13 => copy("Good afternoon", "中午好"),
        14..=17 => copy("Good afternoon", "下午好"),
        _ => copy("Good evening", "晚上好"),
    };
    let show_next = move || room() >= 330. && !drafting() && !dated();
    let pending = computed(|| {
        assistant::thread_list()
            .iter()
            .map(|t| t.pending_count)
            .sum::<usize>()
    });
    let starter = move |glyph, label: &'static str, prompt: &'static str| {
        button()
            .disabled(move || !input.with(|value| value.trim().is_empty()))
            .disabled_style(|s| s.opacity(0.5))
            .on_press(move || {
                // Suggestions only fill an empty composer. A draft resumed
                // from another tab still belongs to this conversation.
                if !input.get_untracked().trim().is_empty() {
                    return;
                }
                let text_val = prompt.to_owned();
                input.set(text_val.clone());
                report(error, assistant::set_composer(text_val));
                tools.focus.focus();
            })
            .min_h(px(size::TOUCH))
            .flex_row()
            .items_center()
            .gap_3()
            .py_2()
            .rounded(px(radius::FIELD))
            .active(|s| s.bg(color::accent_soft()))
            .child(icon(glyph, 18.0, color::accent_ink()))
            .child(
                text(label)
                    .typo(Type::Body)
                    .text_color(color::ink())
                    .flex_1()
                    .min_w(px(0.0)),
            )
    };
    let intro = animated_value(if untracked(drafting) { 0. } else { 1. });
    let editing = computed(drafting);
    effect(move || {
        let target = if editing.get() { 0. } else { 1. };
        if reduce_motion() {
            intro.set(target);
        } else {
            intro.timing(target, motion::REFLOW, motion::SETTLE);
        }
    });
    view()
        .items_start()
        .gap_3()
        .bind_translate_y(&intro.interpolate(&[0., 1.], &[-14., 0.]))
        .pt(move || {
            px(if room() < 370. {
                8.
            } else {
                (room() * 0.13).min(102.)
            })
        })
        .child(when(
            move || room() > 240.,
            move || {
                view()
                    .flex_row()
                    .gap_3()
                    .items_center()
                    .child(
                        view()
                            .bind_scale(&intro.interpolate(&[0., 1.], &[0.86, 1.]))
                            .child(icon(Icon::Compass, 40., color::accent_ink())),
                    )
                    .child(
                        text(greeting)
                            .typo(Type::Headline)
                            .text_color(color::accent_ink()),
                    )
            },
        ))
        .pb_2()
        .child(
            text(move || match tab {
                _ if dated() => copy("Add a record", "补记一笔"),
                nav::Tab::Assets => copy("What would you like to add?", "想添加什么？"),
                nav::Tab::Review => copy("Ask about your records", "问问你的记录"),
                _ => copy("What can I help with?", "今天想聊什么？"),
            })
            .typo(Type::LargeTitle)
            .bind_opacity(&intro)
            .style_when(
                || window().width.0 / font_scale() < 345.0,
                |s| s.typo(Type::Title),
            )
            .text_color(color::ink())
            .role(AccessibilityRole::Header),
        )
        .child(when(
            move || !dated() && room() > 235.,
            move || {
                text(copy(
                    "Type / for commands or @ for records",
                    "输入 / 选择操作，@ 引用记录",
                ))
                .typo(Type::Subhead)
                .text_color(color::muted())
                .bind_opacity(&intro)
            },
        ))
        .child(when(show_next, move || {
            let overview = work::insights::watch_when(move || {
                pending.get() == 0 && matches!(tab, nav::Tab::Today | nav::Tab::Review)
            });
            dynamic(move || {
                if pending.get() > 0 {
                    return local_action(
                        Icon::List,
                        copy("Drafts & approvals", "草稿与待确认"),
                        move || panel.set(Panel::Pending),
                    )
                    .into_element();
                }
                let overview = overview.get();
                let options = crate::features::settings::preferences::insight_options();
                if let Some((title, request)) = options
                    .ranked(&overview.findings, clock::today(), true)
                    .into_iter()
                    .find_map(|item| {
                        if let work::insights::Target::Report(r) = &item.target {
                            Some((item.title.clone(), r.clone()))
                        } else {
                            None
                        }
                    })
                {
                    return crate::ui::surface::row_button(move || {
                        report(error, work::local_report(request.clone()))
                    })
                    .test_id("starter-report")
                    .min_h(px(52.))
                    .px_0()
                    .gap_2()
                    .child(icon(Icon::Chart, 18., color::accent_ink()))
                    .child(
                        text(title)
                            .typo(Type::Callout)
                            .tabular_nums()
                            .text_color(color::ink())
                            .flex_1()
                            .min_w(px(0.)),
                    )
                    .child(icon(Icon::ChevronRight, 15., color::muted()))
                    .into_element();
                }
                view().into_element()
            })
        }))
        .child(when(
            move || assistant::ready() && !drafting(),
            move || {
                appear(
                    0,
                    view().w_full().pt_2().gap_1().children(
                        match tab {
                            _ if dated() => [
                                (
                                    Icon::Utensils,
                                    copy("Log a meal", "记一顿饭"),
                                    copy("I ate ", "吃了"),
                                ),
                                (
                                    Icon::Receipt,
                                    copy("Log an expense", "记一笔支出"),
                                    copy("Spent ", "花了"),
                                ),
                                (
                                    Icon::Scale,
                                    copy("Log weight", "记录体重"),
                                    copy("I weighed ", "体重 "),
                                ),
                            ],
                            nav::Tab::Assets => [
                                (
                                    Icon::CreditCard,
                                    copy("Add an account", "加一个账户"),
                                    copy("Add a credit card account ", "加一个信用卡账户，"),
                                ),
                                (
                                    Icon::Chart,
                                    copy("Log a buy", "记一笔买入"),
                                    copy("I bought ", "昨天买了"),
                                ),
                                (
                                    Icon::Target,
                                    copy("Change budget", "改预算"),
                                    copy("Change my monthly budget to ", "每月预算改成"),
                                ),
                            ],
                            nav::Tab::Review => [
                                (
                                    Icon::Wallet,
                                    copy("Where did my money go?", "钱都花在哪了？"),
                                    copy("Where did my money go?", "钱都花在哪了？"),
                                ),
                                (
                                    Icon::Moon,
                                    copy("How has my sleep been?", "最近睡得怎么样？"),
                                    copy("How has my sleep been?", "最近睡得怎么样？"),
                                ),
                                (
                                    Icon::Chart,
                                    copy("Compare to two weeks ago", "和上上周比呢？"),
                                    copy(
                                        "Compare this week to two weeks ago",
                                        "这周和上上周比呢？",
                                    ),
                                ),
                            ],
                            _ => [
                                (
                                    Icon::Utensils,
                                    match hour {
                                        5..=10 => copy("Log breakfast", "记一份早餐"),
                                        11..=14 => copy("Log lunch", "记一顿午餐"),
                                        17..=21 => copy("Log dinner", "记一顿晚餐"),
                                        _ => copy("Log a meal", "记一顿饭"),
                                    },
                                    meal_starter_prompt(),
                                ),
                                (
                                    Icon::Receipt,
                                    copy("Log an expense", "记一笔支出"),
                                    copy("Spent ", "刚花了"),
                                ),
                                (
                                    Icon::Calendar,
                                    copy("How was my week?", "这周过得怎么样？"),
                                    copy("How was my week?", "这周过得怎么样？"),
                                ),
                            ],
                        }
                        .into_iter()
                        .map(move |(glyph, label, prompt)| starter(glyph, label, prompt)),
                    ),
                )
                .w_full()
            },
        ))
        .child(when(
            move || !drafting() && !dated() && room() >= 275.,
            || {
                view().w_full().child(local_action(
                    Icon::Chart,
                    copy("Local analysis & plans", "本地分析与复盘"),
                    studio::open,
                ))
            },
        ))
        .child(when(
            || !assistant::ready(),
            move || {
                view().w_full().gap(px(20.0)).child(when(
                    move || !tools.menu.get() && assistant::can_compose() && !drafting(),
                    move || local_shortcuts(tools.favorites),
                ))
            },
        ))
}

fn configure_model() {
    dismiss_keyboard();
    nav::push(Route::ModelSettings);
}

fn has_composer_content(input: nsh_core::element::LinkedSignal<String>) -> bool {
    input.with(|text| !matches!(text.trim(), "" | "/" | "／" | "@" | "＠"))
        || !assistant::attachments().is_empty()
}

fn local_shortcuts(favorites: Signal<bool>) -> impl IntoElement {
    view()
        .w_full()
        .gap_1()
        .child(when(crate::features::health::favorites::any, move || {
            view()
                .child(local_action(
                    Icon::Bookmark,
                    copy("Use a favorite meal", "选择常吃的餐食"),
                    move || favorites.set(true),
                ))
                .child(hairline(32.0))
        }))
        .child(local_action(
            Icon::Receipt,
            copy("Import from a statement", "从账单导入"),
            || nav::push(Route::StatementImport),
        ))
}

fn local_action(glyph: Icon, label: &'static str, press: impl Fn() + 'static) -> impl IntoElement {
    crate::ui::surface::row_button(move || {
        dismiss_keyboard();
        press();
    })
    .accessibility_label(Some(label.into()))
    .min_h(px(size::TOUCH))
    .px(px(0.0))
    .child(icon(glyph, 20.0, color::accent_ink()))
    .child(
        text(label)
            .typo(Type::Body)
            .text_color(color::ink())
            .flex_1()
            .min_w(px(0.0)),
    )
    .child(icon(Icon::ChevronRight, 15.0, color::muted()))
}

fn message_images(message: ReadSignal<DisplayRow>, align_end: bool) -> impl IntoElement {
    let preview = use_context::<PreviewPhoto>();
    let images = computed(move || message.with(|row| row.message.images.clone()));
    when(
        move || images.with(|images| !images.is_empty()),
        move || {
            let row = view().flex_row().flex_wrap().gap_2();
            let row = if align_end { row.justify_end() } else { row };
            row.child(each(
                move || images.get(),
                |name| name.clone(),
                move |name, _| {
                    let source =
                        photos::resource(move || Some(name.get()), photos::MediaSize::Thumbnail);
                    button()
                        .accessibility_label(|| Some(copy("View photo", "查看照片").into()))
                        .on_press(move || {
                            dismiss_keyboard();
                            if let Some(preview) = preview {
                                preview.0.set(Some(name.get_untracked()));
                            }
                        })
                        .w(px(164.0))
                        .h(px(124.0))
                        .rounded(px(radius::THUMB))
                        .bg(color::photo_well())
                        .border(px(HAIRLINE))
                        .border_color(color::line())
                        .overflow_hidden()
                        .active(|s| s.opacity(0.86))
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                        .child(
                            image(move || source.get().unwrap_or_else(|| "".into()))
                                .size_full()
                                .object_fit(ResizeMode::Cover)
                                .accessibility_elements_hidden(true),
                        )
                },
            ))
        },
    )
}

fn message_markdown(message: ReadSignal<DisplayRow>, tint: AdaptiveColor) -> impl IntoElement {
    // Render the first snapshot immediately. Later tokens can arrive many
    // times in a frame; only parse the latest Markdown, without delaying
    // worker events, tool approvals or persisted conversation updates.
    let read = move || message.with_untracked(|row| SharedString::from(row.message.text.clone()));
    let content = signal(read());
    let scheduled = stored(false);
    let owner = Owner::current();
    effect(move || {
        let changed =
            message.with(|row| content.with_untracked(|shown| shown.as_str() != row.message.text));
        if changed && !scheduled.replace(true) {
            owner.run(move || {
                spawn(async move {
                    next_frame().await;
                    scheduled.replace(false);
                    content.set(read());
                })
            });
        }
    });
    text_view()
        .markdown(move || Some(content.get()))
        .selectable(false)
        // Model-supplied images must not issue implicit network requests.
        .render_image(|InContext(image, _): &InContext<_, _>| text(image.alt.clone()))
        .on_link_press(|event: &nsh_base::TextViewLinkPressEvent| {
            if url::Url::parse(&event.url).is_ok_and(|u| {
                matches!(u.scheme(), "http" | "https")
                    && u.host_str().is_some()
                    && u.username().is_empty()
                    && u.password().is_none()
            }) {
                drop(open_url(event.url.to_string()));
            }
        })
        .typo(Type::Body)
        .text_color(tint)
        .gap_2()
}

#[derive(Clone, Copy)]
struct RetryTarget(Memo<Option<(String, String)>>);

// Continue in the existing conversation without resubmitting the failed
// request, replacing a draft, or executing a tool before the owner sends.
fn can_continue(id: &str) -> bool {
    !assistant::busy()
        && assistant::can_compose()
        && assistant::with_current(|current| {
            current.is_some_and(|session| {
                session.composer.is_empty()
                    && session.composer_day.is_none()
                    && session.attachments.is_empty()
                    && session.editing_capture.is_none()
                    && session.editing_extension.is_none()
                    && session.retry_attempt().is_some_and(|(_, attempt, _)| {
                        attempt.id == id
                            && attempt.run_steps.iter().any(|step| {
                                matches!(
                                    step,
                                    assistant::model::RunStep::Tool {
                                        phase: assistant::model::ToolPhase::Completed,
                                        ..
                                    }
                                )
                            })
                    })
            })
        })
}

fn recovery(id: Memo<String>, error: Signal<Option<String>>) -> impl IntoElement {
    let thread = use_context::<ThreadScroll>().expect("conversation scroll context");
    let target = use_context::<RetryTarget>().expect("active request").0;
    dynamic(move || {
        let (key, reason) = target.get()?;
        let (summary, code) = reason.split_once('\n').unwrap_or((&reason, ""));
        if key != id.get() {
            return None;
        }
        let continue_key = key.clone();
        Some(
            view()
                .mt_1()
                .gap_2()
                .flex_row()
                .items_center()
                .child(icon(Icon::Alert, 15., color::caution()))
                .child(
                    view()
                        .gap_1()
                        .flex_1()
                        .min_w(px(0.))
                        .child(
                            text(summary.to_owned())
                                .typo(Type::Subhead)
                                .text_color(color::caution()),
                        )
                        .child((!code.is_empty()).then(|| {
                            text(code.to_owned())
                                .typo(Type::Caption)
                                .number_of_lines(1)
                                .text_color(color::muted())
                        })),
                )
                .flex_wrap()
                .child(when(move || can_continue(&id.get()), move || {
                    let attempt = continue_key.clone();
                    Btn::tonal()
                        .size(Size::Small)
                        .label(|| copy("Continue", "继续").into())
                        .on_press(move || {
                            if can_continue(&attempt) {
                                let result = assistant::set_composer(copy(
                                    "Continue from the last completed step. Check existing results first and do not repeat completed actions.",
                                    "请先核对已有结果，从上次中断处继续，不要重复已完成的操作。"
                                ).into());
                                if result.is_ok() {
                                    thread.latest();
                                }
                                report(error, result);
                            }
                        })
                }))
                .child(
                    Btn::ghost()
                        .size(Size::Small)
                        .icon(Icon::Refresh)
                        .label(|| copy("Retry", "重试").into())
                        .on_press(move || {
                            if target.with_untracked(|t| t.as_ref().is_some_and(|v| v.0 == key)) {
                                let result = assistant::retry();
                                if result.is_ok() {
                                    thread.latest();
                                }
                                report(error, result);
                            }
                        }),
                ),
        )
    })
}

fn message_row(
    message: ReadSignal<DisplayRow>,
    messages: ThreadView,
    tools: ComposerTools,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    let menu = move || message_actions::menu(message, messages, tools, error);
    // Keep editors mounted while unrelated conversation tokens arrive.
    let capture_card = computed(move || {
        message.with(|row| {
            row.message
                .capture_id
                .clone()
                .map(|id| (id, row.latest_capture))
        })
    });
    let extension_receipt =
        computed(move || message.with(|row| row.message.extension_receipt.clone()));
    let event_review_receipt =
        computed(move || message.with(|row| row.message.event_review_receipt.clone()));
    let model_task_receipt =
        computed(move || message.with(|row| row.message.model_task_receipt.clone()));
    let thread = use_context::<ThreadScroll>().expect("conversation scroll context");
    let row = element_ref();
    let search_message = computed(move || message.with(|row| row.message.id.clone()));
    let response_expanded = signal(false);
    let historical = move || message.with(|row| row.historical);
    let has_receipt = move || {
        extension_receipt.get().is_some()
            || event_review_receipt.get().is_some()
            || model_task_receipt.get().is_some()
    };
    effect(move || {
        let id = search_message.get();
        if !historical() && assistant::history_focus().as_deref() == Some(id.as_str()) {
            response_expanded.set(true);
            thread.reveal_message(row, id);
        }
    });
    effect(move || {
        if !historical()
            && let Some((id, true)) = capture_card.get()
            && assistant::capture_focus().as_deref() == Some(&id)
        {
            thread.reveal(row, id);
        }
    });
    let is_user = message.with_untracked(|row| row.message.role == Role::User);
    let body = if is_user {
        view()
            .items_end()
            .pl(px(44.0))
            .child(dynamic(move || {
                message.with(|row| row.message.record_day).map(|day| {
                    text(record_date_label(day))
                        .typo(Type::Caption)
                        .text_color(color::muted())
                        .pb_1()
                })
            }))
            .child(message_images(message, true))
            .child(when(
                move || message.with(|row| !row.message.text.is_empty()),
                move || {
                    view()
                        .on_long_press(menu)
                        .rounded(px(22.0))
                        .rounded_br(px(10.0))
                        .border_curve(BorderCurve::Continuous)
                        .bg(|| crate::ui::theme::active().accent.opacity(0.11))
                        .style_when(
                            move || message.with(|row| !row.message.images.is_empty()),
                            |s| s.mt_2(),
                        )
                        .px_3()
                        .py(px(10.0))
                        .child(
                            text(move || message.with(|row| row.message.text.clone()))
                                .typo(Type::Body)
                                .text_color(color::ink()),
                        )
                },
            ))
            .into_element()
    } else if message.with_untracked(|r| r.message.history_start.is_some()) {
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(icon(Icon::Refresh, 15., color::muted()))
            .child(
                text(move || {
                    let id = search_message.get();
                    messages.rows.with(|rows| {
                        let owner = rows.iter().position(|r| r.message.id == id).and_then(|i| {
                            rows[..i]
                                .iter()
                                .rev()
                                .find(|r| r.message.role == Role::User)
                        });
                        let title = copy("Retry", "重试");
                        if let Some(owner) =
                            owner.filter(|r| !r.message.folded && !r.message.text.is_empty())
                        {
                            format!(
                                "{title} · {}",
                                owner.message.text.chars().take(48).collect::<String>()
                            )
                        } else {
                            title.to_owned()
                        }
                    })
                })
                .typo(Type::Subhead)
                .text_color(color::muted())
                .number_of_lines(1)
                .flex_1(),
            )
            .into_element()
    } else if message.with_untracked(|r| r.message.correction_for.is_some()) {
        view()
            .on_long_press(menu)
            .flex_row()
            .items_center()
            .gap_2()
            .py_1()
            .child(icon(Icon::Pencil, 14., color::accent_ink()))
            .child(
                text(move || message.with(|r| r.message.text.clone()))
                    .typo(Type::Subhead)
                    .text_color(color::accent_ink())
                    .flex_1(),
            )
            .into_element()
    } else if message.with_untracked(|row| row.message.exhibit.is_some()) {
        view()
            .on_long_press(menu)
            .flex_row()
            .gap_2()
            .items_center()
            .pb_2()
            .child(icon(
                message.with_untracked(|r| match r.message.exhibit.as_deref() {
                    Some(
                        work::Exhibit::Report(_)
                        | work::Exhibit::HealthOverview(_)
                        | work::Exhibit::View(_),
                    ) => Icon::Chart,
                    Some(work::Exhibit::Portfolio(_)) => Icon::Wallet,
                    Some(work::Exhibit::Skill(_) | work::Exhibit::SkillChange(_)) => Icon::Bolt,
                    _ => Icon::Pencil,
                }),
                18.,
                color::accent_ink(),
            ))
            .child(
                text(move || {
                    message.with(|row| match row.message.exhibit.as_deref() {
                        Some(work::Exhibit::Skill(_)) => copy("Suggested skill", "建议技能").into(),
                        _ => row.message.text.clone(),
                    })
                })
                .typo(Type::Headline)
                .text_color(color::ink())
                .flex_1(),
            )
            .into_element()
    } else {
        view()
            .child(message_images(message, false))
            .child(when(
                move || message.with(|row| !row.message.text.is_empty()),
                move || {
                    view()
                        .style_when(
                            move || message.with(|row| !row.message.images.is_empty()),
                            |s| s.mt_2(),
                        )
                        .child(
                            when(
                                move || has_receipt() && !response_expanded.get(),
                                move || {
                                    Btn::ghost()
                                        .size(Size::Small)
                                        .icon(Icon::ChevronDown)
                                        .label(|| copy("Assistant response", "助理回复").into())
                                        .on_press(move || response_expanded.set(true))
                                },
                            )
                            .otherwise(move || {
                                view()
                                    .on_long_press(menu)
                                    .child(message_markdown(message, color::body()))
                                    .child(when(has_receipt, move || {
                                        Btn::ghost()
                                            .size(Size::Small)
                                            .label(|| copy("Collapse response", "收起回复").into())
                                            .on_press(move || response_expanded.set(false))
                                    }))
                            }),
                        )
                },
            ))
            .into_element()
    };
    view()
        .element_ref(&row)
        .test_id(&format!(
            "conversation-message-{}",
            message.with_untracked(|row| row.message.id.clone())
        ))
        .on_layout(move |_: &Bounds<Points>| {
            let message_id = search_message.get();
            if !historical() && assistant::history_focus().as_deref() == Some(message_id.as_str()) {
                thread.reveal_message(row, message_id);
            }
            if !historical()
                && let Some((id, true)) = capture_card.get()
                && assistant::capture_focus().as_deref() == Some(&id)
            {
                thread.reveal(row, id);
            }
        })
        .rounded(px(radius::CARD))
        .transition_colors()
        .duration(motion::FAST)
        .style_when(
            move || {
                !historical()
                    && (thread.highlighted.get().as_deref() == Some(search_message.get().as_str())
                        || capture_card.get().is_some_and(|(id, latest)| {
                            latest && thread.highlighted.get().as_deref() == Some(&id)
                        }))
            },
            |style| style.bg(color::accent_soft()),
        )
        .child(when(
            move || message.with(|row| row.date_start),
            move || {
                view().items_center().py_1().mb_1().child(
                    text(move || {
                        s().long_date(clock::day_of(message.with(|row| row.message.created_at_ms)))
                    })
                    .typo(Type::Caption)
                    .text_color(color::muted()),
                )
            },
        ))
        .child(when(
            move || message.with(|row| row.time_start),
            move || {
                view().items_center().py_1().mb_1().child(
                    text(move || format_time_hm(message.with(|row| row.message.created_at_ms)))
                        .typo(Type::Caption)
                        .tabular_nums()
                        .text_color(color::muted()),
                )
            },
        ))
        .child(
            view()
                .style_when(move || message.with(|r| r.message.folded), |v| v.hidden())
                .child(appear(0, body)),
        )
        .child(when(
            move || message.with(|r| r.message.folded),
            move || {
                Btn::ghost()
                    .size(Size::Small)
                    .icon(Icon::Eye)
                    .label(|| copy("Show hidden message", "展开已隐藏的消息").into())
                    .disabled(assistant::busy)
                    .on_press(move || {
                        report(
                            error,
                            message_actions::fold(&search_message.get_untracked(), false),
                        )
                    })
            },
        ))
        .child(dynamic(move || {
            let labels = message.with(|r| {
                r.message
                    .references
                    .iter()
                    .map(work::Lens::title)
                    .collect::<Vec<_>>()
            });
            (!labels.is_empty()).then(|| {
                view().items_end().pt_1().child(
                    text(labels.join(" · "))
                        .typo(Type::Caption)
                        .text_color(color::muted())
                        .number_of_lines(2),
                )
            })
        }))
        .child(studio::content(message))
        .child(when(
            move || {
                message.with(|row| {
                    row.message.role == Role::Assistant
                        && !row.message.folded
                        && !row.message.text.is_empty()
                        && row.message.capture_id.is_none()
                        && !has_receipt()
                        && !assistant::with_current(|s| {
                            s.is_some_and(|s| {
                                s.status == assistant::model::Status::Running
                                    && s.messages
                                        .last()
                                        .is_some_and(|last| last.id == row.message.id)
                            })
                        })
                })
            },
            move || {
                view()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        IconBtn::new(Icon::Copy, || copy("Copy reply", "复制回复").into())
                            .on_press(move || {
                                message_actions::copy_text(
                                    message.with_untracked(|r| r.message.text.clone()),
                                )
                            }),
                    )
                    .child(
                        IconBtn::new(Icon::More, || copy("Message options", "消息选项").into())
                            .on_press(menu),
                    )
            },
        ))
        .child(when(
            move || {
                message.with(|row| {
                    row.message.run_steps.is_empty()
                        && assistant::state()
                            .with(|s| s.running.is_some() && s.attempt_id == row.message.id)
                })
            },
            || {
                view()
                    .flex_row()
                    .gap_2()
                    .items_center()
                    .py_3()
                    .child(spinner(13., color::accent_ink()))
                    .child(
                        text(assistant::status_text)
                            .typo(Type::Subhead)
                            .text_color(color::muted()),
                    )
            },
        ))
        // The run belongs to the submitted owner message or retry marker.
        // Display it after the request, before the separately indexed reply.
        .child(when(
            move || message.with(|row| !row.message.run_steps.is_empty()),
            move || view().mt_2().child(trace::run_details(message)),
        ))
        .child(recovery(search_message, error))
        .child(dynamic(move || {
            extension_receipt
                .get()
                .map(|receipt| {
                    view()
                        .mt_2()
                        .child(extension_cards::receipt(receipt))
                        .into_element()
                })
                .unwrap_or_else(|| view().into_element())
        }))
        .child(dynamic(move || {
            event_review_receipt
                .get()
                .map(|receipt| {
                    view()
                        .mt_2()
                        .child(event_review_cards::receipt(
                            receipt,
                            !historical() && !assistant::is_archived_segment(),
                        ))
                        .into_element()
                })
                .unwrap_or_else(|| view().into_element())
        }))
        .child(dynamic(move || {
            model_task_receipt
                .get()
                .map(|receipt| {
                    view()
                        .mt_2()
                        .child(model_task_cards::receipt(receipt))
                        .into_element()
                })
                .unwrap_or_else(|| view().into_element())
        }))
        .child(dynamic(move || {
            let Some((id, latest)) = capture_card.get() else {
                return view().into_element();
            };
            if latest && historical() {
                let segment = message.with(|row| row.segment_id.clone());
                historical_capture(segment, id).into_element()
            } else if latest {
                view()
                    .mt(px(2.0))
                    .child(crate::features::capture::ui::inline_review(id))
                    .into_element()
            } else {
                text(copy("Record updated below", "记录已在下方更新"))
                    .mt_2()
                    .typo(Type::Caption)
                    .text_color(color::muted())
                    .into_element()
            }
        }))
}

// Reading a receipt must not select its segment: that replaces the composer
// and resets the loaded history. Only a pending draft needs its original editor.
fn historical_capture(segment: String, id: String) -> impl IntoElement {
    let error = signal(None::<String>);
    let receipt = signal(None);
    let segment = stored(segment);
    let id = stored(id);
    let load_receipt = move || {
        let result = assistant::conversation::historical_receipt(&segment.get(), &id.get());
        report(error, result.map(|action| receipt.set(Some(action))));
    };
    view()
        .mt_2()
        .child(dynamic(move || {
            let draft_summary = crate::features::capture::workflow::project(|drafts| {
                drafts
                    .iter()
                    .find(|draft| id.with(|id| draft.id == *id))
                    .map(|draft| crate::features::capture::ui::record_brief(&draft.records))
            });
            let pending = draft_summary.is_some();
            if !pending && let Some(action) = receipt.get() {
                return crate::features::capture::ui::inline_receipt(action, error, load_receipt)
                    .into_element();
            }
            let (title, button) = if pending {
                (
                    copy("Pending record", "待确认记录"),
                    copy("Review record", "核对记录"),
                )
            } else {
                (
                    copy("Record receipt", "记录凭证"),
                    copy("Open receipt", "打开凭证"),
                )
            };
            card()
                .p_3()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icon(Icon::Receipt, 17.0, color::muted()))
                        .child(
                            text(title)
                                .typo(Type::Headline)
                                .text_color(color::ink())
                                .flex_1(),
                        ),
                )
                .child(
                    draft_summary
                        .filter(|summary| !summary.is_empty())
                        .map(|summary| {
                            text(summary).typo(Type::Caption).text_color(color::muted())
                        }),
                )
                .child(
                    Btn::tonal()
                        .size(Size::Small)
                        .label(move || button.into())
                        .disabled(assistant::busy)
                        .on_press(move || {
                            if pending {
                                report(
                                    error,
                                    assistant::open_capture_from_segment(&segment.get(), &id.get()),
                                );
                            } else {
                                load_receipt();
                            }
                        }),
                )
                .into_element()
        }))
        .child(when(
            move || error.with(Option::is_some),
            move || {
                text(move || error.get().unwrap_or_default())
                    .typo(Type::Caption)
                    .text_color(color::danger())
            },
        ))
}

fn record_date_label(day: Day) -> String {
    let date = s().axis_date(day, day.0.year() != clock::today().0.year());
    if s().lang == Lang::Zh {
        format!("记录日期 · {date}")
    } else {
        format!("Record date · {date}")
    }
}

mod compose;
use compose::composer;

mod approvals;
use approvals::pending;

mod saved;
pub(crate) use saved::memories_page;
fn delete_confirmation(
    title: &'static str,
    description: String,
    remove: impl FnOnce() -> Result<(), String> + 'static,
    error: Signal<Option<String>>,
) {
    let answer = alert_dialog()
        .title(title)
        .description(description)
        .cancel("cancel", s().cancel)
        .destructive("delete", copy("Delete", "删除"))
        .show();
    spawn(async move {
        if answer
            .await
            .is_ok_and(|a| a.action.as_deref() == Some("delete"))
        {
            report(error, remove());
        }
    });
}

pub(crate) fn open_capture_session(id: &str) -> Result<(), String> {
    assistant::select_capture_session(id)?;
    nav::push(Route::Assistant);
    Ok(())
}

pub(crate) fn view_capture(action: &assistant::model::RecordAction) -> Result<(), String> {
    use assistant::SavedTarget;
    match assistant::saved_target(action)? {
        SavedTarget::Transaction(id) => crate::features::finance::ui::transactions::open_record(id),
        SavedTarget::Meal(id) => crate::features::health::ui::meal_detail::open(id),
        SavedTarget::Account(id) => nav::push(Route::Account(id)),
        SavedTarget::Holding(id) => nav::push(Route::Holding(id)),
        SavedTarget::Batch { id, records } => nav::push(Route::SavedBatch { id, records }),
    }
    Ok(())
}

#[cfg(test)]
mod keyboard_tests {
    use super::keyboard_remainder;

    #[test]
    fn keyboard_padding_only_consumes_space_not_already_resized_by_the_host() {
        assert_eq!(keyboard_remainder(844.0, Some(844.0), 300.0), 300.0);
        assert_eq!(keyboard_remainder(844.0, Some(544.0), 300.0), 0.0);
        assert_eq!(keyboard_remainder(844.0, Some(700.0), 300.0), 156.0);
        assert_eq!(keyboard_remainder(844.0, Some(544.0), 0.0), 0.0);
        assert_eq!(keyboard_remainder(844.0, Some(844.0), 0.0), 0.0);
    }
}
