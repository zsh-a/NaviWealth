//! Persistent conversations share native navigation and the owner's model account.
//! Only explicit Send calls the model; memory and record proposals stay reviewable.

use std::time::Duration;

#[path = "assistant_studio.rs"]
pub(crate) mod studio;
use assistant::studio as work;
#[path = "assistant_tasks.rs"]
mod task_directory;
#[path = "assistant_directory.rs"]
mod thread_directory;
#[path = "assistant_scroll.rs"]
mod thread_scroll;
use thread_scroll::ThreadScroll;
#[path = "assistant_event_review.rs"]
mod event_review_cards;
#[path = "assistant_extension.rs"]
mod extension_cards;
#[path = "assistant_model_task.rs"]
mod model_task_cards;
#[path = "assistant_view.rs"]
mod thread_view;
#[path = "assistant_trace.rs"]
mod trace;
use thread_view::{DisplayRow, ThreadView};

use nsh_base::{alert_dialog, button, nav_page, text_view};
use nsh_core::{element::NavPage, picker::PickRequest, prelude::*};

use super::parts::{status_bar, top_bar};
use crate::{
    data::{assistant, assistant_store::Role, clock, photos},
    domain::{meal::Day, recognition::Lang},
    i18n::s,
    nav::{self, Route},
    ui::{
        Btn, Icon, IconBtn, Lift, Size, Type, Typo, Variant, color,
        feedback::{appear, spinner},
        field::{composer_input, field, text_input},
        icon, space,
        surface::{HAIRLINE, card, hairline},
        theme::{material, motion, radius, shadow, size},
    },
};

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

/// With asking before sending on (V5), shows exactly what this message sends — its text, how many
/// photos, the local context the assistant may add, and where it goes — and offers to stop asking
/// for the rest of this conversation. Nothing is sent before an answer.
fn check_then_send(input: Signal<String>, error: Signal<Option<String>>, asking: Signal<bool>) {
    let Some(id) = assistant::selected_thread() else {
        send(input, error);
        return;
    };
    if !crate::data::settings::asks_before_send_in(&id) {
        send(input, error);
        return;
    }
    let destination = crate::data::settings::ready_account();
    let typed = input.get_untracked();
    let excerpt: String = typed.trim().chars().take(140).collect();
    let more = if typed.trim().chars().count() > 140 {
        "…"
    } else {
        ""
    };
    let photos = assistant::attachments().len();
    let day = assistant::composer_day();
    let mut lines = vec![
        format!("{} “{excerpt}{more}”", copy("Text:", "文字：")),
        format!("{} {photos}", copy("Photos:", "照片：")),
        copy(
            "Local context: account and category names, bounded earlier messages from this thread; recent records, favorites and approved memories when needed",
            "本地上下文：账户与分类名称、同一主题中的部分历史消息；任务需要时附带近期记录、常吃餐食及已确认记忆",
        )
        .to_owned(),
        format!("{} {}", copy("To:", "发送到："), assistant::target()),
    ];
    if let Some(day) = day {
        lines.insert(0, record_date_label(day));
    }
    let workspace = work::workspace();
    if let Some(lens) = &workspace.lens {
        lines.insert(0, lens.title());
    }
    if workspace.pause_memory {
        lines.push(
            copy(
                "Saved memory search off; thread history remains.",
                "已暂停检索记忆，仍会使用本主题的对话历史。",
            )
            .into(),
        );
    }
    asking.set(true);
    let answer = alert_dialog()
        .title(copy("Send this message?", "发送这条消息？"))
        .description(lines.join("\n"))
        .cancel("cancel", s().cancel)
        .action(
            "quiet",
            copy("Send, stop asking here", "发送，此对话不再询问"),
        )
        .action("send", copy("Send", "发送"))
        .show();
    spawn(async move {
        let choice = answer.await.ok().and_then(|a| a.action);
        asking.set(false);
        if matches!(choice.as_deref(), Some("quiet" | "send"))
            && (crate::data::settings::ready_account() != destination
                || assistant::selected_thread().as_ref() != Some(&id)
                || work::workspace() != workspace
                || assistant::composer_day() != day
                || input.get_untracked() != typed)
        {
            error.set(Some(
                copy(
                    "Model or conversation changed. Review and send again.",
                    "模型或对话已切换，请重新确认发送。",
                )
                .into(),
            ));
            return;
        }
        match choice.as_deref() {
            Some("quiet") => {
                crate::data::settings::stop_asking_in(&id);
                send(input, error);
            }
            Some("send") => send(input, error),
            _ => {}
        }
    });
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
    if let Err(err) = work::attach_page() {
        crate::ui::toast::show_toast(err, None);
    }
    global::<PendingOpening>().set(PendingOpening(opening));
    nav::push(crate::nav::Route::Assistant);
}

fn take_opening() -> Opening {
    let pending = global::<PendingOpening>();
    let opening = pending.get_untracked().0;
    if opening != Opening::Read {
        pending.set(PendingOpening(Opening::Read));
    }
    opening
}

pub(super) fn title() -> &'static str {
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

/// A live thread's context occupies the same reading plane as pushed-page
/// headers, with the model and execution state beneath the thread name.
fn chat_toolbar(
    conversation_title: impl Fn() -> String + 'static,
    back: impl Fn() + 'static,
    start: impl Fn() + 'static,
    directory: impl Fn() + 'static,
) -> View {
    let pending_total = computed(|| {
        assistant::thread_list()
            .iter()
            .map(|t| t.pending_count)
            .sum::<usize>()
    });
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .pt_safe_area_plus(px(6.0))
        .pb(px(6.0))
        .pl(px(space::GUTTER))
        .pr(px(space::GUTTER - 10.0))
        .style_with(crate::ui::material::page_header_face)
        .z_index(1)
        .child(
            crate::ui::toolbar::ToolbarIcon::new(Icon::ChevronLeft, || s().back.into())
                .on_press(back),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .pl_1()
                .gap(px(2.0))
                .child(
                    text(conversation_title)
                        .typo(Type::Title)
                        .style_when(|| window().width.0 < 350.0, |s| s.typo(Type::Headline))
                        .text_color(color::ink())
                        .role(AccessibilityRole::Header)
                        .number_of_lines(1)
                        .shrink_to_fit(0.78)
                        .max_w(relative(1.0)),
                )
                .child(
                    button()
                        .on_press(|| {
                            dismiss_keyboard();
                            crate::presentation::present(crate::presentation::Task::ModelPicker)
                        })
                        .disabled(crate::data::settings::model_switch_blocked)
                        .accessibility_label(|| {
                            Some(
                                format!(
                                    "{}, {}",
                                    copy("Switch model", "切换模型"),
                                    super::model_picker::active_name()
                                )
                                .into(),
                            )
                        })
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .min_h(px(26.0))
                        .hit_slop(EdgeInsets {
                            top: px(11.0),
                            bottom: px(11.0),
                            left: px(0.0),
                            right: px(0.0),
                        })
                        .child(when(assistant::busy, || {
                            view()
                                .size(px(6.0))
                                .rounded_full()
                                .flex_shrink_0()
                                .bg(color::accent())
                                .accessibility_elements_hidden(true)
                        }))
                        .child(
                            text(|| {
                                if assistant::busy() {
                                    copy("Working", "处理中").into()
                                } else if !assistant::ready()
                                    && window().width.0 / font_scale() < 345.0
                                {
                                    copy("No model", "未配置模型").into()
                                } else {
                                    super::model_picker::active_name()
                                }
                            })
                            .flex_shrink(1.0)
                            .min_w(px(0.0))
                            .typo(Type::Caption)
                            .text_color(color::muted())
                            .number_of_lines(1),
                        )
                        .child(when(
                            || !crate::data::settings::model_switch_blocked(),
                            || icon(Icon::ChevronDown, 13.0, color::muted()),
                        )),
                ),
        )
        .child(
            IconBtn::new(Icon::Plus, || copy("New topic", "新建主题").into())
                .disabled(assistant::busy)
                .on_press(start),
        )
        .child(
            view()
                .relative()
                .child(
                    IconBtn::new(Icon::List, || copy("Threads", "主题").into()).on_press(directory),
                )
                .child(when(
                    move || pending_total.get() > 0,
                    move || {
                        view()
                            .absolute()
                            .top(px(4.0))
                            .right(px(4.0))
                            .min_w(px(16.0))
                            .h(px(16.0))
                            .px(px(4.0))
                            .rounded_full()
                            .bg(color::accent())
                            .items_center()
                            .justify_center()
                            .pointer_events(PointerEvents::None)
                            .accessibility_elements_hidden(true)
                            .child(
                                text(move || {
                                    let count = pending_total.get();
                                    if count > 9 {
                                        "9+".to_owned()
                                    } else {
                                        count.to_string()
                                    }
                                })
                                .typo(Type::Caption)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::on_action()),
                            )
                    },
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
    let input = signal(String::new());
    effect(move || {
        let value = assistant::composer_text();
        if input.get_untracked() != value {
            input.set(value);
        }
    });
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
    let scroll_signature = computed(|| {
        assistant::with_current(|session| {
            (
                session.map(|s| s.id.clone()),
                session.map_or(0, |s| s.messages.len()),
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
            thread.reset();
            messages.reset_earlier();
            if assistant::capture_focus().is_none() && assistant::history_focus().is_none() {
                following.set(true);
                shown.set(40);
            }
            if messages.count() < 40 {
                messages.load_earlier(thread, error, false);
            }
        }
        if prior.as_ref() != Some(&signature) {
            thread.follow_after_layout();
        }
    });
    let conversation_title = computed(thread_directory::selected_title);
    let selected_task = signal(None::<assistant::TaskSummary>);
    let can_retry = computed(|| {
        assistant::with_current(|session| {
            session.is_some_and(|session| {
                matches!(
                    session.status,
                    crate::data::assistant_store::Status::Failed
                        | crate::data::assistant_store::Status::Interrupted
                ) && session
                    .messages
                    .iter()
                    .any(|message| message.role == Role::User)
            })
        })
    });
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
        let change = move || match assistant::new_topic() {
            Ok(()) => {
                input.set(String::new());
                panel.set(Panel::Chat);
                shown.set(40);
                error.set(None);
            }
            Err(problem) => error.set(Some(problem)),
        };
        change()
    };
    nav_page()
        .title(|| SharedString::from(title()))
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(move || preview_photo.with(Option::is_none) && panel.get() == Panel::Chat)
        .on_back_press(back)
        .child(
            crate::ui::surface::viewport()
                .test_id("conversation-root")
                .on_layout(move |bounds: &Bounds<Points>| {
                    root_height.set(Some(bounds.size.height.0))
                })
                .pb(move || px(keyboard_padding()))
                .child(dynamic(move || match panel.get() {
                    Panel::Chat => chat_toolbar(
                        move || conversation_title.get(),
                        back,
                        start,
                        move || {
                            dismiss_keyboard();
                            assistant::refresh_directory();
                            panel.set(Panel::Directory);
                        },
                    ).into_element(),
                    Panel::Directory => {
                        top_bar(|| copy("Threads", "主题").into(), back, None).into_element()
                    }
                    Panel::Pending => {
                        top_bar(|| copy("Pending review", "待确认").into(), back, None)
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
                .child(dynamic(move || match panel.get() {
                    Panel::Chat => view()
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
                                .on_layout(move |bounds: &Bounds<Points>| thread_height.set(bounds.size.height.0))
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
                                                    move || empty(input, error, tools, thread_height),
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
                                                    |message, _| message_row(message),
                                                ))
                                                .child(when(
                                                    || !assistant::busy() && !assistant::status_text().is_empty(),
                                                    || {
                                                        view()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap_2()
                                                            .py_1()
                                                            .child(icon(Icon::Alert, 14.0, color::caution()))
                                                            .child(
                                                                text(assistant::status_text)
                                                                    .typo(Type::Subhead)
                                                                    .text_color(color::caution()),
                                                            )
                                                    },
                                                ))
                                                .child(when(
                                                    move || can_retry.get(),
                                                    move || {
                                                        view().flex_row().child(
                                                            Btn::tonal()
                                                                .size(Size::Small)
                                                                .icon(Icon::Refresh)
                                                                .label(|| {
                                                                    copy("Retry", "重试").into()
                                                                })
                                                                .disabled(assistant::busy)
                                                                .on_press(move || {
                                                                    report(
                                                                        error,
                                                                        assistant::retry(),
                                                                    )
                                                                }),
                                                        )
                                                    },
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
                                                    .label(|| {
                                                        copy("Back to latest", "回到最新").into()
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
                    Panel::Directory => {
                        thread_directory::directory(panel, error, start).into_element()
                    }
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
                .child(photo_lightbox(preview_photo)),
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
    input: Signal<String>,
    error: Signal<Option<String>>,
    tools: ComposerTools,
    thread_height: Signal<f32>,
) -> impl IntoElement {
    let tab = untracked(nav::tab);
    // Measure the space between the toolbar and composer. An overlay IME
    // and a resized Android root leave different amounts of room here.
    let room = move || thread_height.get() / font_scale();
    let drafting = move || has_composer_content(input);
    let dated = || assistant::composer_day().is_some();
    let room_for_help = move || room() >= 330.0 && !drafting() && !dated() && assistant::ready();
    let starter = move |glyph, label: &'static str, prompt: &'static str| {
        button()
            .disabled(move || !input.with(|value| value.trim().is_empty()))
            .disabled_style(|s| s.opacity(0.5))
            .on_press(move || {
                // Suggestions only fill an empty composer. A draft resumed
                // from another tab still belongs to this conversation.
                if !input.with_untracked(|value| value.trim().is_empty()) {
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
            .child(icon(Icon::Pencil, 14.0, color::muted()))
    };
    view()
        .items_start()
        .gap_3()
        .pt(|| px(if keyboard_height().0 > 0.0 { 4.0 } else { 20.0 }))
        .pb_2()
        .child(
            text(move || match tab {
                _ if dated() => copy("Add a record", "补记一笔"),
                nav::Tab::Assets => copy("What would you like to add?", "想添加什么？"),
                nav::Tab::Review => copy("Ask about your records", "问问你的记录"),
                _ => copy("What can I help with?", "今天想记点什么？"),
            })
            .typo(Type::LargeTitle)
            .style_when(
                || window().width.0 / font_scale() < 345.0,
                |s| s.typo(Type::Title),
            )
            .text_color(color::ink())
            .role(AccessibilityRole::Header),
        )
        .child(when(room_for_help, move || {
            text(move || conversation_hint(tab))
                .typo(Type::Body)
                .text_color(color::muted())
        }))
        .child(when(
            move || assistant::ready() && !drafting(),
            move || {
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
                                copy("Compare this week to two weeks ago", "这周和上上周比呢？"),
                            ),
                        ],
                        _ => [
                            (
                                Icon::Utensils,
                                copy("Log a meal", "记一顿饭"),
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
                )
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
                view()
                    .w_full()
                    .gap(px(20.0))
                    .child(when(
                        move || !tools.menu.get() && assistant::can_compose() && !drafting(),
                        move || local_shortcuts(tools.favorites),
                    ))
                    .child(when(
                        move || !drafting(),
                        move || {
                            view()
                                .items_start()
                                .gap_2()
                                .child(when(
                                    move || room() >= 240.0,
                                    || {
                                        text(copy("For text and photo entries", "用文字或照片记录"))
                                            .typo(Type::Subhead)
                                            .text_color(color::muted())
                                    },
                                ))
                                .child(
                                    Btn::tonal()
                                        .icon(Icon::Sliders)
                                        .label(|| copy("Set up model", "设置模型").into())
                                        .on_press(configure_model),
                                )
                        },
                    ))
            },
        ))
}

fn configure_model() {
    dismiss_keyboard();
    nav::push(Route::ModelSettings);
}

fn has_composer_content(input: Signal<String>) -> bool {
    input.with(|text| !text.trim().is_empty()) || !assistant::attachments().is_empty()
}

fn conversation_hint(tab: nav::Tab) -> &'static str {
    match tab {
        nav::Tab::Assets => copy(
            "Describe an account, a trade or a budget. Review the proposal before saving.",
            "说说账户、交易或预算，核对后再保存。",
        ),
        nav::Tab::Review => copy(
            "Ask about spending, nutrition or body metrics. Answers use your records.",
            "从记录里看看支出、饮食和身体变化。",
        ),
        _ => copy(
            "Try “Lunch cost 32 yuan”. Review the draft before saving.",
            "试试「午餐花了 32 元」。核对后再保存。",
        ),
    }
}

fn local_shortcuts(favorites: Signal<bool>) -> impl IntoElement {
    view()
        .w_full()
        .gap_1()
        .child(when(crate::data::favorites::any, move || {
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
    let content =
        computed(move || message.with(|row| SharedString::from(row.message.text.clone())));
    text_view()
        .markdown(move || Some(content.get()))
        .selectable(true)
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

fn message_row(message: ReadSignal<DisplayRow>) -> impl IntoElement {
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
    let history_error = signal(None::<String>);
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
                        .rounded(px(18.0))
                        .rounded_br(px(6.0))
                        .border_curve(BorderCurve::Continuous)
                        .bg(|| crate::ui::theme::active().accent_soft)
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
        .child(body)
        .child(studio::content(message))
        // The run belongs to the submitted owner message or retry marker.
        // Display it after the request, before the separately indexed reply.
        .child(when(
            move || message.with(|row| !row.message.run_steps.is_empty()),
            move || view().mt_2().child(trace::run_details(message)),
        ))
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
                let draft_summary = crate::data::capture::project(|drafts| {
                    drafts
                        .iter()
                        .find(|draft| draft.id == id)
                        .map(|draft| super::capture::record_brief(&draft.records))
                });
                let pending = draft_summary.is_some();
                view()
                    .mt_2()
                    .child(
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
                                        text(if pending {
                                            copy("Pending record", "待确认记录")
                                        } else {
                                            copy("Record receipt", "记录凭证")
                                        })
                                        .typo(Type::Headline)
                                        .text_color(color::ink())
                                        .flex_1(),
                                    ),
                            )
                            .child(draft_summary.filter(|summary| !summary.is_empty()).map(
                                |summary| {
                                    text(summary).typo(Type::Caption).text_color(color::muted())
                                },
                            ))
                            .child(
                                Btn::tonal()
                                    .size(Size::Small)
                                    .label(move || {
                                        if pending {
                                            copy("Review record", "核对记录")
                                        } else {
                                            copy("Open receipt", "打开凭证")
                                        }
                                        .into()
                                    })
                                    .disabled(assistant::busy)
                                    .on_press(move || {
                                        report(
                                            history_error,
                                            assistant::open_capture_from_segment(&segment, &id),
                                        )
                                    }),
                            ),
                    )
                    .into_element()
            } else if latest {
                view()
                    .mt_2()
                    .child(super::capture::inline_review(id))
                    .into_element()
            } else {
                text(copy("Record updated below", "记录已在下方更新"))
                    .mt_2()
                    .typo(Type::Caption)
                    .text_color(color::muted())
                    .into_element()
            }
        }))
        .child(when(
            move || history_error.with(Option::is_some),
            move || {
                text(move || history_error.get().unwrap_or_default())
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

fn record_date(error: Signal<Option<String>>) -> impl IntoElement {
    use crate::ui::date_picker::{Limits, Picker, sheet};
    let open = signal(false);
    let picker = Picker::new(untracked(assistant::composer_day), clock::today());
    let label = || {
        assistant::composer_day()
            .map(record_date_label)
            .unwrap_or_default()
    };
    view()
        .test_id("composer-date")
        .px_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    button()
                        .test_id("change-record-date")
                        .accessibility_label(move || Some(label().into()))
                        .on_press(move || {
                            dismiss_keyboard();
                            picker.reset(assistant::composer_day(), clock::today());
                            open.set(true);
                        })
                        .flex_1()
                        .min_w(px(0.0))
                        .min_h(px(size::TOUCH))
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .active(|s| s.opacity(0.65))
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                        .child(icon(Icon::Calendar, 17.0, color::accent_ink()))
                        .child(
                            text(move || {
                                if window().width.0 / font_scale() < 345.0 {
                                    assistant::composer_day()
                                        .map(|day| {
                                            s().axis_date(
                                                day,
                                                day.0.year() != clock::today().0.year(),
                                            )
                                        })
                                        .unwrap_or_default()
                                } else {
                                    label()
                                }
                            })
                            .typo(Type::Callout)
                            .tabular_nums()
                            .text_color(color::accent_ink())
                            .flex_shrink(1.0),
                        )
                        .child(icon(Icon::ChevronDown, 14.0, color::accent_ink())),
                )
                .child(
                    IconBtn::new(Icon::Close, || {
                        copy("Remove record date", "移除记录日期").into()
                    })
                    .on_press(move || report(error, assistant::set_composer_day(None))),
                ),
        )
        .child(hairline(8.0))
        .child(sheet(
            open,
            || copy("Record date", "记录日期").into(),
            picker,
            Limits {
                no_future: true,
                year_nav: true,
                quick: true,
                ..Default::default()
            },
            None,
            move |day| report(error, assistant::set_composer_day(Some(day))),
        ))
}

fn composer(
    input: Signal<String>,
    tools: ComposerTools,
    composer_height: Signal<f32>,
    error: Signal<Option<String>>,
    asking: Signal<bool>,
    keyboard_open: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    // Streaming events update the session throughout a press. Keep the Stop
    // button mounted until the run actually finishes.
    let busy = computed(assistant::busy);
    let ComposerTools {
        focus: composer_focus,
        favorites,
        menu: options,
    } = tools;
    let height = signal(48.0f32);
    let previous_target = stored(None::<String>);
    effect(move || {
        let target = assistant::editing_capture();
        if previous_target.replace(target.clone()) != target && target.is_some() {
            set_timeout(Duration::from_millis(40), move || composer_focus.focus());
        }
    });
    let picking = signal(false);
    match untracked(take_opening) {
        Opening::Read => {}
        Opening::Type => {
            set_timeout(Duration::from_millis(320), move || composer_focus.focus());
        }
        Opening::Photos => {
            set_timeout(Duration::from_millis(320), move || {
                if !picking.get_untracked() {
                    pick_photos(picking, error);
                }
            });
        }
    }
    let empty_input = move || !has_composer_content(input);
    let submit = move || {
        if !assistant::ready()
            || assistant::busy()
            || empty_input()
            || asking.get_untracked()
            || picking.get_untracked()
        {
            return;
        }
        if assistant::consented() {
            check_then_send(input, error, asking);
            return;
        }
        let destination = crate::data::settings::ready_account();
        let thread = assistant::selected_thread();
        asking.set(true);
        let target = assistant::target();
        let answer = alert_dialog()
            .title(copy("Send to your configured model?", "将内容发送给这个模型？"))
            .description(format!("{target}\n\n{}", copy(
                "Your messages, attached photos, and local account and category names go to the model account shown above. Depending on your settings and request, it may also receive bounded earlier messages from this thread, recent records, favorites, approved memories and tool query results. Search queries go to Brave Search; opened pages are fetched directly. Records and proposed memories are saved only after your confirmation. This choice is remembered for this model account.",
                "消息、附加照片以及本地账户和分类名称会发送给上方你配置的模型账户。按你的设置或任务需要，还可能附带同一主题中的部分历史消息、近期记录、常吃餐食、已确认的记忆及工具查询结果。搜索词会发送给 Brave Search，网页会直接访问。记录和建议的记忆需经你确认后保存。此选择仅对当前模型账户生效。"
            )))
            .cancel("cancel", s().cancel)
            .action("send", copy("Agree and send", "同意并发送"))
            .show();
        spawn(async move {
            let accepted = answer
                .await
                .is_ok_and(|a| a.action.as_deref() == Some("send"));
            asking.set(false);
            if accepted {
                if crate::data::settings::ready_account() != destination
                    || assistant::selected_thread() != thread
                {
                    error.set(Some(
                        copy(
                            "Model or conversation changed. Review and send again.",
                            "模型或对话已切换，请重新确认发送。",
                        )
                        .into(),
                    ));
                    return;
                }
                match assistant::grant_consent() {
                    Ok(()) => check_then_send(input, error, asking),
                    Err(problem) => error.set(Some(problem)),
                }
            }
        });
    };
    view()
        .test_id("conversation-composer")
        .on_layout(move |bounds: &Bounds<Points>| composer_height.set(bounds.size.height.0))
        .px(px(space::GUTTER))
        .pt_2()
        .pb(move || {
            px(12.0
                + if keyboard_open() {
                    0.0
                } else {
                    safe_area().bottom.0
                })
        })
        .gap_2()
        .child(when(
            move || busy.get(),
            || {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .child(spinner(14.0, color::accent_ink()))
                    .child(
                        text(|| {
                            let activity = assistant::status_text();
                            if activity.is_empty() {
                                copy("Working…", "正在处理…").to_owned()
                            } else {
                                activity
                            }
                        })
                        .flex_1()
                        .min_w(px(0.0))
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                        .number_of_lines(2),
                    )
            },
        ))
        .child(when(
            || {
                assistant::editing_capture()
                    .and_then(|id| crate::data::capture::get(&id))
                    .is_some_and(|draft| !draft.records.is_empty())
            },
            move || {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(px(radius::FIELD))
                    .bg(color::accent_soft())
                    .child(icon(Icon::Pencil, 15.0, color::accent_ink()))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap(px(2.0))
                            .child(
                                text(|| copy("Editing selected record", "正在修改选中的记录"))
                                    .typo(Type::Caption)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::accent_ink()),
                            )
                            .child(
                                text(|| {
                                    assistant::editing_capture()
                                        .and_then(|id| crate::data::capture::get(&id))
                                        .map(|draft| super::capture::record_brief(&draft.records))
                                        .unwrap_or_default()
                                })
                                .typo(Type::Caption)
                                .text_color(color::body())
                                .number_of_lines(2),
                            ),
                    )
                    .child(
                        Btn::ghost()
                            .size(Size::Small)
                            .label(|| copy("Locate", "定位").into())
                            .on_press(|| {
                                dismiss_keyboard();
                                if let Some(id) = assistant::editing_capture() {
                                    assistant::focus_capture(&id);
                                }
                            }),
                    )
                    .child(
                        IconBtn::new(Icon::Close, || {
                            copy("Cancel record editing", "取消修改记录").into()
                        })
                        .on_press(move || report(error, assistant::cancel_edit_capture())),
                    )
            },
        ))
        .child(when(
            move || options.get(),
            move || {
                let stacked = || window().width.0 / font_scale() < 320.0;
                let tile = move |glyph: Icon,
                                 label: fn() -> &'static str,
                                 disabled: Option<std::rc::Rc<dyn Fn() -> bool>>,
                                 press: Box<dyn Fn()>| {
                    let is_disabled = {
                        let disabled = disabled.clone();
                        move || disabled.as_ref().is_some_and(|f| f())
                    };
                    button()
                        .disabled(is_disabled)
                        .on_press(press)
                        .accessibility_label(move || Some(label().into()))
                        .min_w(px(0.0))
                        .items_center()
                        .style_when(
                            move || !stacked(),
                            |s| {
                                s.flex_1()
                                    .min_h(px(64.0))
                                    .px_1()
                                    .py_2()
                                    .gap(px(6.0))
                                    .justify_center()
                            },
                        )
                        .style_when(stacked, |s| {
                            s.flex_row().min_h(px(size::TOUCH)).px_2().gap_3()
                        })
                        .rounded(px(radius::FIELD))
                        .transition_colors()
                        .duration(motion::INSTANT)
                        .hover(|s| s.bg(color::surface_2()))
                        .active(|s| s.bg(color::sunken()))
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                        .disabled_style(|s| s.opacity(0.4))
                        .child(icon(glyph, 21.0, color::accent_ink()))
                        .child(
                            text(label)
                                .typo(Type::Caption)
                                .style_when(stacked, |s| s.typo(Type::Body))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(color::body())
                                .text_center()
                                .flex_shrink(1.0),
                        )
                };
                appear(
                    0,
                    view()
                        .rounded(px(radius::WELL))
                        .border_curve(BorderCurve::Continuous)
                        .style_with(crate::ui::material::glass_float)
                        .p_2()
                        .child(
                            view()
                                .flex_row()
                                .style_when(stacked, |s| s.flex_col())
                                .gap_1()
                                .child(tile(
                                    Icon::Chart,
                                    || copy("Analysis", "分析"),
                                    None,
                                    Box::new(move || {
                                        options.set(false);
                                        studio::open();
                                    }),
                                ))
                                .child(tile(
                                    Icon::Photo,
                                    || copy("Add photos", "添加照片"),
                                    Some(std::rc::Rc::new(move || {
                                        picking.get()
                                            || assistant::busy()
                                            || assistant::attachments().len()
                                                >= crate::domain::capture::MAX_ATTACHMENTS
                                    })),
                                    Box::new(move || {
                                        options.set(false);
                                        pick_photos(picking, error);
                                    }),
                                ))
                                .child(when(crate::data::favorites::any, move || {
                                    tile(
                                        Icon::Bookmark,
                                        || copy("Favorite meals", "常吃餐食"),
                                        None,
                                        Box::new(move || {
                                            options.set(false);
                                            favorites.set(true);
                                        }),
                                    )
                                }))
                                .child(tile(
                                    Icon::Receipt,
                                    crate::i18n::statement_import::title,
                                    None,
                                    Box::new(move || {
                                        options.set(false);
                                        nav::push(Route::StatementImport);
                                    }),
                                )),
                        ),
                )
            },
        ))
        .child(when(
            move || picking.get(),
            || {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .child(spinner(13.0, color::accent_ink()))
                    .child(
                        text(|| copy("Preparing photos…", "正在准备照片…"))
                            .typo(Type::Caption)
                            .text_color(color::muted()),
                    )
            },
        ))
        .child(
            view()
                .rounded(px(26.0))
                .border_curve(BorderCurve::Continuous)
                .style_with(crate::ui::material::glass_float)
                .transition_colors()
                .duration(motion::FAST)
                .focus_within(|s| s.border_color(|| color::accent().opacity(0.6)))
                .child(studio::context_bar(error))
                .child(when(
                    || assistant::composer_day().is_some(),
                    move || record_date(error),
                ))
                .child(when(
                    move || !assistant::ready() && !empty_input(),
                    || {
                        button()
                            .test_id("composer-setup")
                            .accessibility_label(|| {
                                Some(copy("Not sent. Set up a model", "尚未发送，设置模型").into())
                            })
                            .on_press(configure_model)
                            .min_h(px(size::TOUCH))
                            .px_4()
                            .gap_2()
                            .flex_row()
                            .items_center()
                            .active(|s| s.opacity(0.65))
                            .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                            .child(
                                text(copy("Not sent", "尚未发送"))
                                    .typo(Type::Subhead)
                                    .text_color(color::muted())
                                    .min_w(px(0.0))
                                    .flex_1(),
                            )
                            .child(
                                text(copy("Set up model", "设置模型"))
                                    .typo(Type::Callout)
                                    .text_color(color::accent_ink()),
                            )
                            .child(icon(Icon::ChevronRight, 14.0, color::accent_ink()))
                    },
                ))
                .child(when(
                    || !assistant::attachments().is_empty(),
                    move || {
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .px_3()
                            .pt_3()
                            .child(each(
                                assistant::attachments,
                                |name| name.clone(),
                                move |name, _| {
                                    let source = photos::resource(
                                        move || Some(name.get()),
                                        photos::MediaSize::Thumbnail,
                                    );
                                    view()
                                        .size(px(64.0))
                                        .child(
                                            view()
                                                .size(px(64.0))
                                                .rounded(px(radius::THUMB))
                                                .bg(color::photo_well())
                                                .border(px(HAIRLINE))
                                                .border_color(color::line())
                                                .overflow_hidden()
                                                .child(
                                                    image(move || {
                                                        source.get().unwrap_or_else(|| "".into())
                                                    })
                                                    .size_full()
                                                    .object_fit(ResizeMode::Cover)
                                                    .accessibility_elements_hidden(true),
                                                ),
                                        )
                                        .child(
                                            button()
                                                .accessibility_label(|| {
                                                    Some(copy("Remove photo", "移除照片").into())
                                                })
                                                .disabled(assistant::busy)
                                                .on_press(move || {
                                                    report(
                                                        error,
                                                        assistant::remove_attachment(
                                                            &name.get_untracked(),
                                                        ),
                                                    )
                                                })
                                                .absolute()
                                                .top_0()
                                                .right_0()
                                                .size(px(size::TOUCH))
                                                .rounded_full()
                                                .items_end()
                                                .justify_start()
                                                .active(|s| {
                                                    s.bg(color::media_scrim().opacity(0.12))
                                                })
                                                .focus_visible(|s| {
                                                    s.outline(px(2.0)).outline_color(color::ink())
                                                })
                                                .child(
                                                    view()
                                                        .size(px(22.0))
                                                        .rounded_full()
                                                        .items_center()
                                                        .justify_center()
                                                        .bg(color::media_scrim()
                                                            .opacity(material::MEDIA_OPACITY))
                                                        .child(icon(
                                                            Icon::Close,
                                                            12.0,
                                                            color::on_media(),
                                                        )),
                                                ),
                                        )
                                },
                            ))
                    },
                ))
                .child(
                    view()
                        .flex_row()
                        .items_end()
                        .gap_1()
                        .p(px(4.0))
                        .child(
                            IconBtn::new(Icon::Plus, || {
                                copy("Add to conversation", "添加到对话").into()
                            })
                            .on_press(move || {
                                dismiss_keyboard();
                                options.update(|value| *value = !*value);
                            })
                            .expanded(move || Some(options.get()))
                            .style_when(move || options.get(), |s| s.bg(color::accent_soft())),
                        )
                        .child(when(
                            move || empty_input() && !options.get(),
                            move || {
                                IconBtn::new(Icon::Photo, || {
                                    copy("Attach photo", "添加照片").into()
                                })
                                .variant(Variant::Ghost)
                                .disabled(move || {
                                    picking.get()
                                        || assistant::busy()
                                        || assistant::attachments().len()
                                            >= crate::domain::capture::MAX_ATTACHMENTS
                                })
                                .on_press(move || {
                                    options.set(false);
                                    pick_photos(picking, error);
                                })
                            },
                        ))
                        .child(
                            composer_input(input)
                                .element_ref(&composer_focus)
                                .on_change(move |value: &str| {
                                    options.set(false);
                                    input.set(value.into());
                                    report(error, assistant::set_composer(value.into()));
                                })
                                .multiline(true)
                                .min_w(px(0.0))
                                .flex_1()
                                .h(move || px(height.get()))
                                .on_content_size_change(move |size: &nsh_core::Size<Points>| {
                                    height.set((size.height.0 + 16.0).clamp(48.0, 120.0))
                                })
                                .label(|| copy("Message", "消息"))
                                .placeholder(move || {
                                    if busy.get() {
                                        copy("Reply…", "继续输入…")
                                    } else if window().width.0 < 350.0 || font_scale() > 1.15 {
                                        copy("Message…", "说点什么…")
                                    } else {
                                        copy("Record or ask…", "记一笔或提问…")
                                    }
                                }),
                        )
                        .child(dynamic(move || {
                            if busy.get() {
                                Btn::primary()
                                    .size(Size::Small)
                                    .label(|| copy("Stop", "停止").into())
                                    .on_press(assistant::cancel)
                                    .min_h(px(48.0))
                                    .into_element()
                            } else {
                                IconBtn::new(Icon::Send, || copy("Send message", "发送消息").into())
                                    .variant(Variant::Primary)
                                    .disabled(move || {
                                        !assistant::ready()
                                            || empty_input()
                                            || asking.get()
                                            || picking.get()
                                    })
                                    .on_press(submit)
                                    .into_element()
                            }
                        })),
                ),
        )
        .child(super::capture::favorites::sheet(
            favorites,
            assistant::composer_day,
        ))
}

static NEXT_PHOTO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn pick_photos(picking: Signal<bool>, error: Signal<Option<String>>) {
    if assistant::selected_segment().is_none()
        && let Err(problem) = assistant::set_composer(String::new())
    {
        error.try_set(Some(problem));
        return;
    }
    let selected = assistant::selected_segment();
    let remaining =
        crate::domain::capture::MAX_ATTACHMENTS.saturating_sub(assistant::attachments().len());
    if remaining == 0 {
        error.try_set(Some(
            copy(
                "Remove a photo before adding another.",
                "请先移除一张照片再添加。",
            )
            .into(),
        ));
        return;
    }
    picking.set(true);
    let request = pick_images(PickRequest::new(true, remaining as u32));
    crate::data::tasks::spawn_app(async move {
        for file in request.await.into_iter().take(remaining) {
            let bytes = file.data.to_vec();
            let prepared = blocking(move || photos::prepare_capture(&bytes))
                .await
                .ok()
                .flatten();
            if assistant::selected_segment() != selected {
                break;
            }
            let Some((upload, _)) = prepared else {
                error.try_set(Some(s().failure_photo.0.into()));
                continue;
            };
            let serial = NEXT_PHOTO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let extension = if upload.starts_with(b"\x89PNG") {
                "png"
            } else {
                "jpg"
            };
            let name = format!("conversation-{}-{serial}.{extension}", clock::now_ms());
            if photos::keep(&name, &upload).is_err() {
                error.try_set(Some(s().error_transaction_storage.into()));
                continue;
            }
            report(error, assistant::add_attachment(name));
        }
        picking.try_set(false);
    });
}

fn send(input: Signal<String>, error: Signal<Option<String>>) {
    let text = input.get_untracked();
    // If an unresolved question card already has staged option choices, submit
    // them together with the typed answer instead of silently bypassing them.
    if let Some((pending_id, answers)) = assistant::with_current(|session| {
        session?.pending.iter().find_map(|p| match &p.kind {
            assistant::PendingKind::Questions { answers, .. } if !answers.is_empty() => {
                Some((p.id.clone(), answers.clone()))
            }
            _ => None,
        })
    }) {
        match assistant::answer_questions(&pending_id, answers, text) {
            Ok(()) => {
                input.set(String::new());
                error.set(None);
                dismiss_keyboard();
            }
            Err(problem) => error.set(Some(problem)),
        }
        return;
    }
    match assistant::send(text) {
        Ok(()) => {
            input.set(String::new());
            error.set(None);
            dismiss_keyboard();
        }
        Err(problem) => error.set(Some(problem)),
    }
}

fn pending(error: Signal<Option<String>>) -> impl IntoElement {
    // Comparing in place avoids cloning proposal payloads (which may contain
    // an entire extension package) on every model token.
    let cache = stored(std::rc::Rc::new(Vec::<assistant::PendingAction>::new()));
    let proposals = computed(move || {
        assistant::with_current(|session| {
            let pending = session.map_or(&[][..], |s| s.pending.as_slice());
            cache.with(|old| {
                if old.as_slice() != pending {
                    *old = std::rc::Rc::new(pending.to_vec());
                }
                old.clone()
            })
        })
    });
    each(
        move || proposals.with(|proposals| proposals.as_ref().clone()),
        |proposal| proposal.id.clone(),
        move |proposal, _| {
            dynamic(move || {
                let proposal = proposal.get();
                let confirm_id = proposal.id.clone();
                let dismiss_id = proposal.id.clone();
                if let assistant::PendingKind::Questions { request, answers } = proposal.kind {
                    return untracked(move || questions(proposal.id, request, answers, error))
                        .into_element();
                }
                if let assistant::PendingKind::Extension { proposal: draft } = proposal.kind {
                    return untracked(move || {
                        extension_cards::proposal_card(proposal.id, *draft, error)
                    });
                }
                let (glyph, heading, body, action) = match proposal.kind {
                    assistant::PendingKind::Memory { text } => (
                        Icon::Bookmark,
                        copy("Remember this?", "保存这条记忆？"),
                        text,
                        copy("Save memory", "保存记忆"),
                    ),
                    assistant::PendingKind::Capture { text } => (
                        Icon::Pencil,
                        copy("Review a new record", "核对新记录"),
                        text,
                        copy("Open record draft", "打开记录草稿"),
                    ),
                    assistant::PendingKind::Records { .. } => (
                        Icon::Pencil,
                        copy("Review proposed records", "核对记录提议"),
                        String::new(),
                        copy("Review and edit", "核对并编辑"),
                    ),
                    assistant::PendingKind::Questions { .. } => unreachable!(),
                    assistant::PendingKind::Extension { .. } => unreachable!(),
                };
                card()
                    .p_3()
                    .gap_2()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(icon(glyph, 16.0, color::accent_ink()))
                            .child(
                                text(heading)
                                    .typo(Type::Headline)
                                    .text_color(color::ink())
                                    .flex_1(),
                            ),
                    )
                    .child(
                        (!body.is_empty())
                            .then(|| text(body).typo(Type::Body).text_color(color::body())),
                    )
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                Btn::tonal()
                                    .size(Size::Small)
                                    .label(move || action.into())
                                    .disabled(assistant::busy)
                                    .on_press(move || {
                                        report(error, assistant::confirm_pending(&confirm_id))
                                    }),
                            )
                            .child(
                                Btn::ghost()
                                    .size(Size::Small)
                                    .label(|| copy("Dismiss suggestion", "忽略建议").into())
                                    .disabled(assistant::busy)
                                    .on_press(move || {
                                        report(error, assistant::dismiss_pending(&dismiss_id))
                                    }),
                            ),
                    )
                    .into_element()
            })
        },
    )
}

fn questions(
    id: String,
    request: crate::domain::capture::AskUser,
    initial_answers: Vec<crate::domain::capture::AskAnswer>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    use crate::domain::capture::AskAnswer;
    let answers = signal(initial_answers);
    let pending_id = stored(id.clone());
    let submit_id = id.clone();
    let validation = request.clone();
    card()
        .p_4()
        .gap_3()
        .children(request.questions.into_iter().map(move |question| {
            view()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .items_baseline()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(question.text)
                                .flex_1()
                                .min_w(px(0.0))
                                .typo(Type::Headline)
                                .text_color(color::ink()),
                        )
                        .child(
                            text(if question.required {
                                copy("Required", "必选")
                            } else {
                                copy("Optional", "可选")
                            })
                            .typo(Type::Caption)
                            .text_color(if question.required {
                                color::caution()
                            } else {
                                color::muted()
                            }),
                        ),
                )
                .child((!question.reason.is_empty()).then(|| {
                    text(question.reason)
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                }))
                .children(question.options.into_iter().map(move |option| {
                    let question_id = question.id.clone();
                    let checked_question = question_id.clone();
                    let option_id = option.id;
                    let checked_option = option_id.clone();
                    let checked_question = stored(checked_question);
                    let checked_option = stored(checked_option);
                    let checked = move || {
                        answers.with(|answers| {
                            answers.iter().any(|answer| {
                                checked_question.with(|id| answer.question_id == *id)
                                    && checked_option
                                        .with(|id| answer.option_id.as_deref() == Some(id.as_str()))
                            })
                        })
                    };
                    nsh_base::toggle()
                        .pressed(checked)
                        .on_change(move |_: &bool| {
                            let was = checked();
                            answers.update(|answers| {
                                answers.retain(|answer| answer.question_id != question_id);
                                if !was {
                                    answers.push(AskAnswer {
                                        question_id: question_id.clone(),
                                        option_id: Some(option_id.clone()),
                                        text: String::new(),
                                    });
                                }
                            });
                            report(
                                error,
                                assistant::set_question_answers(
                                    &pending_id.get(),
                                    &answers.get_untracked(),
                                ),
                            );
                        })
                        .accessibility_label(Some(option.label.clone().into()))
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .min_h(px(48.0))
                        .px_3()
                        .py_2()
                        .rounded(px(radius::FIELD))
                        .bg(color::surface_2())
                        .border(px(1.0))
                        .border_color(color::line())
                        .transition_colors()
                        .duration(motion::INSTANT)
                        .style_when(checked, |style| {
                            style.bg(color::accent_soft()).border_color(color::accent())
                        })
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap(px(2.0))
                                .child(text(option.label).typo(Type::Body).text_color(move || {
                                    if checked() {
                                        color::accent_ink()
                                    } else {
                                        color::ink()
                                    }
                                }))
                                .child((!option.description.is_empty()).then(|| {
                                    text(option.description)
                                        .typo(Type::Caption)
                                        .text_color(color::muted())
                                })),
                        )
                        .child(
                            view()
                                .size(px(20.0))
                                .rounded_full()
                                .items_center()
                                .justify_center()
                                .border(px(1.5))
                                .border_color(move || {
                                    if checked() {
                                        color::accent()
                                    } else {
                                        color::line_strong()
                                    }
                                })
                                .style_when(checked, |s| s.bg(color::accent()))
                                .child(when(checked, || {
                                    icon(Icon::Check, 12.0, color::on_action())
                                })),
                        )
                }))
        }))
        .child(
            text(|| {
                copy(
                    "Choose an option, or add your answer in the message below.",
                    "选择选项，或在下方输入补充回答。",
                )
            })
            .typo(Type::Caption)
            .text_color(color::muted()),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    Btn::primary()
                        .size(Size::Small)
                        .label(|| copy("Continue", "继续").into())
                        .disabled(assistant::busy)
                        .on_press(move || {
                            let text = assistant::composer_text();
                            let values = answers.get_untracked();
                            if validation
                                .validate_answers(
                                    &values,
                                    &text,
                                    !assistant::attachments().is_empty(),
                                )
                                .is_err()
                            {
                                error.set(Some(
                                    copy(
                                        "Answer the required questions or add a message.",
                                        "请选择必填问题，或输入补充回答。",
                                    )
                                    .into(),
                                ));
                                return;
                            }
                            report(error, assistant::answer_questions(&submit_id, values, text));
                        }),
                )
                .child(
                    Btn::ghost()
                        .size(Size::Small)
                        .label(|| copy("Dismiss suggestion", "忽略建议").into())
                        .disabled(assistant::busy)
                        .on_press(move || report(error, assistant::dismiss_pending(&id))),
                ),
        )
}

/// The one management page, opened by Settings or the History shortcut.
#[derive(Clone, Default, PartialEq)]
struct MemoryForm {
    input: String,
    editing: Option<String>,
}

pub(crate) fn memories_page() -> NavPage {
    use crate::ui::sheet::{SheetMode, initial_focus, retained, sheet_header, task_sheet};

    // Only an explicit Save changes durable memory. Closing the editor or
    // leaving this page preserves the draft for this app lifetime.
    let form = global::<MemoryForm>();
    let previous = form.get_untracked();
    let input = signal(previous.input);
    let editing = signal(previous.editing);
    let error = signal(None::<String>);
    let editor_error = signal(None::<String>);
    let open = signal(false);
    let has_draft = move || editing.get().is_some() || input.with(|s| !s.is_empty());
    effect(move || {
        form.set(MemoryForm {
            input: input.get(),
            editing: editing.get(),
        });
    });
    let close = move || {
        dismiss_keyboard();
        open.set(false);
        editor_error.set(None);
    };
    let discard = move || {
        input.set(String::new());
        editing.set(None);
        close();
    };
    let back = move || {
        if open.get_untracked() {
            close();
        } else {
            nav::pop();
        }
    };
    let title = move || {
        if editing.get().is_some() {
            copy("Edit memory", "编辑记忆")
        } else {
            copy("Add memory", "添加记忆")
        }
    };
    super::settings_kit::page_with_overlay(
        || copy("Saved memories", "已保存的记忆"),
        back,
        view()
            .gap_3()
            .child(when(
                move || error.get().is_some(),
                move || {
                    text(move || error.get().unwrap_or_default())
                        .typo(Type::Subhead)
                        .text_color(color::danger())
                },
            ))
            .child(memory_list(error, input, editing, open)),
        retained(
            move || open.get().then_some(()),
            move |_| {
                let focus = initial_focus();
                task_sheet(
                    move || open.get(),
                    close,
                    || SheetMode::Compact,
                    sheet_header(move || title().into(), None, || s().close.into(), close),
                    view()
                        .gap_3()
                        .child(field(
                            || copy("Memory text", "记忆内容"),
                            text_input(input)
                                .label(|| copy("Memory text", "记忆内容"))
                                .placeholder(|| {
                                    copy("A preference or useful fact", "偏好或有用的信息")
                                })
                                .multiline(true)
                                .min_h(px(112.0))
                                .element_ref(&focus),
                        ))
                        .child(when(
                            move || editor_error.get().is_some(),
                            move || {
                                text(move || editor_error.get().unwrap_or_default())
                                    .typo(Type::Subhead)
                                    .text_color(color::danger())
                            },
                        )),
                    view()
                        .gap_2()
                        .child(
                            Btn::primary()
                                .label(|| copy("Save memory", "保存记忆").into())
                                .disabled(move || {
                                    input.with(|s| s.trim().is_empty()) || assistant::busy()
                                })
                                .on_press(move || {
                                    let result = if let Some(id) = editing.get_untracked() {
                                        assistant::update_memory(&id, input.get_untracked())
                                    } else {
                                        assistant::save_memory(input.get_untracked())
                                    };
                                    match result {
                                        Ok(()) => discard(),
                                        Err(problem) => editor_error.set(Some(problem)),
                                    }
                                }),
                        )
                        .child(when(has_draft, move || {
                            Btn::ghost()
                                .label(|| copy("Discard draft", "放弃草稿").into())
                                .on_press(discard)
                        })),
                )
                .into_element()
            },
        ),
    )
}

fn memory_list(
    error: Signal<Option<String>>,
    input: Signal<String>,
    editing: Signal<Option<String>>,
    open: Signal<bool>,
) -> impl IntoElement {
    let saved = computed(assistant::memories);
    let has_draft = move || editing.get().is_some() || input.with(|text| !text.is_empty());
    view()
        .gap_4()
        .child(
            text(|| {
                copy(
                    "Choose where each memory can be recalled and when it expires.",
                    "点每条记忆旁的设置，选择适用的主题与有效期。",
                )
            })
            .typo(Type::Subhead)
            .text_color(color::muted()),
        )
        .child(
            view()
                .gap_2()
                .items_start()
                .style_when(
                    move || {
                        !saved.with(Vec::is_empty)
                            && window().width.0 >= 340.0
                            && font_scale() <= 1.2
                    },
                    |v| v.flex_row().items_center().justify_between(),
                )
                .child(
                    text(move || {
                        if saved.with(Vec::is_empty) {
                            copy("No saved memories.", "还没有保存的记忆。").to_owned()
                        } else {
                            format!("{} {}", saved.with(Vec::len), copy("saved", "条已保存"))
                        }
                    })
                    .typo(Type::Headline)
                    .text_color(move || {
                        if saved.with(Vec::is_empty) {
                            color::muted()
                        } else {
                            color::ink()
                        }
                    }),
                )
                .child(
                    Btn::tonal()
                        .icon(Icon::Plus)
                        .label(move || {
                            if has_draft() {
                                copy("Resume draft", "继续草稿")
                            } else {
                                copy("Add memory", "添加记忆")
                            }
                            .into()
                        })
                        .disabled(assistant::busy)
                        .on_press(move || open.set(true)),
                ),
        )
        .child(when(
            move || has_draft() && !open.get(),
            || {
                text(|| {
                    copy(
                        "Resume or discard your draft before editing another memory.",
                        "继续或放弃草稿后即可编辑其他记忆。",
                    )
                })
                .typo(Type::Caption)
                .text_color(color::muted())
            },
        ))
        .child(when(
            move || saved.with(|items| !items.is_empty()),
            move || {
                card().overflow_hidden().child(thread_view::continuous_rows(
                    move || saved.get(),
                    |memory| memory.id.clone(),
                    move |memory, index| {
                        view()
                            .child(when(move || index.get() > 0, || hairline(space::CARD)))
                            .child(
                                view()
                                    .flex_row()
                                    .items_start()
                                    .gap_2()
                                    .pl(px(space::CARD))
                                    .pr_2()
                                    .py_3()
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .gap(px(3.0))
                                            .pt_2()
                                            .child(
                                                text(move || memory.get().text)
                                                    .typo(Type::Body)
                                                    .text_color(color::body()),
                                            )
                                            .child(
                                                text(move || studio::memory_scope(&memory.get()))
                                                    .typo(Type::Caption)
                                                    .text_color(color::accent_ink()),
                                            )
                                            .child(
                                                text(move || {
                                                    let m = memory.get();
                                                    let date = s()
                                                        .short_date(clock::day_of(m.updated_at_ms));
                                                    let source = m
                                                        .source_session
                                                        .as_deref()
                                                        .and_then(
                                                            assistant::thread_title_for_segment,
                                                        )
                                                        .filter(|t| !t.trim().is_empty());
                                                    match source {
                                                        Some(title) => format!(
                                                            "{date} · {} {title}",
                                                            copy("From", "来自")
                                                        ),
                                                        None => format!(
                                                            "{date} · {}",
                                                            copy("Manual", "手动添加")
                                                        ),
                                                    }
                                                })
                                                .typo(Type::Caption)
                                                .tabular_nums()
                                                .text_color(color::muted())
                                                .number_of_lines(1),
                                            ),
                                    )
                                    .child(
                                        IconBtn::new(Icon::Sliders, || {
                                            copy("Recall settings", "使用范围").into()
                                        })
                                        .disabled(assistant::busy)
                                        .on_press(
                                            move || {
                                                studio::memory_policy(memory.get_untracked(), error)
                                            },
                                        ),
                                    )
                                    .child(
                                        IconBtn::new(Icon::Pencil, || {
                                            copy("Edit memory", "编辑记忆").into()
                                        })
                                        .on_press(move || {
                                            let memory = memory.get_untracked();
                                            input.set(memory.text);
                                            editing.set(Some(memory.id));
                                            open.set(true);
                                        })
                                        .disabled(move || assistant::busy() || has_draft()),
                                    )
                                    .child(
                                        IconBtn::new(Icon::Trash, || {
                                            copy("Delete memory", "删除记忆").into()
                                        })
                                        .on_press(move || {
                                            let memory = memory.get_untracked();
                                            delete_confirmation(
                                                copy("Delete this memory?", "删除这条记忆？"),
                                                memory.text,
                                                move || assistant::delete_memory(&memory.id),
                                                error,
                                            );
                                        })
                                        .disabled(
                                            move || {
                                                assistant::busy()
                                                    || editing.with(|id| {
                                                        id.as_deref()
                                                            == Some(memory.get().id.as_str())
                                                    })
                                            },
                                        ),
                                    ),
                            )
                    },
                ))
            },
        ))
}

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
