//! Persistent conversations share native navigation and the owner's model account.
//! Only explicit Send calls the model; memory and record proposals stay reviewable.

use std::time::Duration;

#[path = "assistant_scroll.rs"]
mod thread_scroll;
use thread_scroll::ThreadScroll;
#[path = "assistant_trace.rs"]
mod trace;

use nsh_base::{alert_dialog, button, nav_page, text_view};
use nsh_core::{element::NavPage, picker::PickRequest, prelude::*};

use super::parts::{status_bar, top_bar};
use crate::{
    data::{
        assistant,
        assistant_store::{Message, Role},
        clock, photos,
    },
    domain::recognition::Lang,
    i18n::s,
    nav::{self, Route},
    ui::{
        Btn, Icon, IconBtn, Lift, Size, Type, Typo, Variant, color,
        feedback::{Tone, appear, badge, confirm_discard, empty_state, spinner},
        field::{composer_input, field, text_input},
        icon, space,
        surface::{HAIRLINE, card, hairline, row_button, section},
        theme::{material, motion, radius, shadow, size},
    },
};

#[derive(Clone, Copy)]
struct PreviewPhoto(Signal<Option<String>>);

fn copy(en: &'static str, zh: &'static str) -> &'static str {
    if s().lang == Lang::Zh { zh } else { en }
}

/// Opens the conversation. `prefill` goes into an empty composer to start the sentence
/// (V5 has no creation forms: accounts, trades and records begin here); unsent text wins.
pub fn ask(prefill: &str) {
    if !prefill.is_empty()
        && assistant::current_view().is_none_or(|s| s.composer.trim().is_empty())
        && let Err(problem) = assistant::set_composer(prefill.to_owned())
    {
        log::warn!("assistant: could not prefill the composer: {problem}");
    }
    nav::push(Route::Assistant);
}

/// With asking before sending on (V5), shows exactly what this message sends — its text, how many
/// photos, the local context the assistant may add, and where it goes — and offers to stop asking
/// for the rest of this conversation. Nothing is sent before an answer.
fn check_then_send(input: Signal<String>, error: Signal<Option<String>>, asking: Signal<bool>) {
    let Some(session) = assistant::current_view() else {
        send(input, error);
        return;
    };
    if !crate::data::settings::asks_before_send_in(&session.id) {
        send(input, error);
        return;
    }
    let typed = input.get_untracked();
    let excerpt: String = typed.trim().chars().take(140).collect();
    let more = if typed.trim().chars().count() > 140 {
        "…"
    } else {
        ""
    };
    let photos = session.attachments.len();
    let lines = [
        format!("{} “{excerpt}{more}”", copy("Text:", "文字：")),
        format!("{} {photos}", copy("Photos:", "照片：")),
        copy(
            "Local context: account and category names; recent records, favorites and approved memories only if the task needs them",
            "本地上下文：账户与分类名称；仅在任务需要时附带近期记录、收藏与已确认的记忆",
        )
        .to_owned(),
        format!("{} {}", copy("To:", "发送到："), assistant::target()),
    ];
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
    let id = session.id;
    spawn(async move {
        let choice = answer.await.ok().and_then(|a| a.action);
        asking.set(false);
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

pub(super) fn title() -> &'static str {
    copy("Conversation", "对话")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Chat,
    History,
    Memory,
}

fn report(error: Signal<Option<String>>, result: Result<(), String>) {
    error.try_set(result.err());
}

fn keyboard_remainder(window_height: f32, root_height: Option<f32>, reported: f32) -> f32 {
    let native_shrink = root_height.map_or(0.0, |height| (window_height - height).max(0.0));
    (reported - native_shrink).max(0.0)
}

/// Adoption keeps an internal capture link for persistence. It is not a
/// conversational turn until it has something to review or a failure to show.
fn visible_messages() -> Vec<Message> {
    let Some(session) = assistant::current_view() else {
        return Vec::new();
    };
    session
        .messages
        .iter()
        .enumerate()
        .filter(|(index, message)| {
            if !message.text.is_empty() || !message.images.is_empty() {
                return true;
            }
            let Some(id) = message.capture_id.as_deref() else {
                return true;
            };
            if session.messages[*index + 1..]
                .iter()
                .any(|later| later.capture_id.as_deref() == Some(id))
            {
                return false;
            }
            crate::data::capture::get(id).is_none_or(|draft| {
                !draft.records.is_empty() || draft.status == crate::domain::capture::Status::Failed
            })
        })
        .map(|(_, message)| message.clone())
        .collect()
}

pub(crate) fn page() -> NavPage {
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
        let value = assistant::current_view()
            .map(|session| session.composer)
            .unwrap_or_default();
        if input.get_untracked() != value {
            input.set(value);
        }
    });
    let memory_input = signal(String::new());
    let memory_editing = signal(None::<String>);
    let error = signal(None::<String>);
    let asking = signal(false);
    let input_height = signal(48.0f32);
    let composer_height = signal(96.0f32);
    let preview_photo = signal(None::<String>);
    provide_context(PreviewPhoto(preview_photo));
    let shown = signal(40usize);
    let thread = ThreadScroll::new();
    provide_context(thread);
    let list = thread.list;
    let following = thread.following;
    effect(move || {
        if let Some(id) = assistant::capture_focus() {
            let messages = visible_messages();
            if let Some(index) = messages
                .iter()
                .rposition(|m| m.capture_id.as_deref() == Some(&id))
            {
                following.set(false);
                shown.update(|n| *n = (*n).max(messages.len() - index));
            } else {
                assistant::clear_capture_focus(&id);
            }
        }
    });
    let previous = stored(None::<(Option<String>, usize, usize)>);
    effect(move || {
        let session = assistant::current_view();
        let signature = (
            session.as_ref().map(|s| s.id.clone()),
            session.as_ref().map_or(0, |s| s.messages.len()),
            session
                .as_ref()
                .and_then(|s| s.messages.last())
                .map_or(0, |m| m.text.len()),
        );
        let prior = previous.replace(Some(signature.clone()));
        let switched = prior.as_ref().map(|s| &s.0) != Some(&signature.0);
        if switched && assistant::capture_focus().is_none() {
            following.set(true);
        }
        if prior.as_ref() != Some(&signature)
            && following.get_untracked()
            && assistant::capture_focus().is_none()
        {
            set_timeout(Duration::from_millis(40), move || {
                if following.get_untracked() && assistant::capture_focus().is_none() {
                    list.scroll_to_end(false);
                }
            });
        }
    });
    let back = move || {
        if preview_photo.get_untracked().is_some() {
            preview_photo.set(None);
        } else if panel.get_untracked() != Panel::Chat {
            panel.set(Panel::Chat);
        } else if !memory_input.get_untracked().trim().is_empty() {
            confirm_discard(asking, nav::pop);
        } else {
            nav::pop();
        }
    };
    let start = move || {
        let change = move || match assistant::new_session() {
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
        .pop_on_back(move || {
            preview_photo.with(Option::is_none)
                && panel.get() == Panel::Chat
                && memory_input.with(|s| s.trim().is_empty())
        })
        .on_back_press(back)
        .child(
            view()
                .test_id("conversation-root")
                .flex_1()
                .on_layout(move |bounds: &Bounds<Points>| root_height.set(Some(bounds.size.height.0)))
                .pb(move || px(keyboard_padding()))
                .bg(color::CANVAS)
                // V5: the conversation sits on the same light field as the tabs.
                .child(crate::ui::surface::light_field())
                .child(dynamic(move || match panel.get() {
                    Panel::Chat => view()
                        .z_index(1)
                        .child(
                            view()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom(px(-12.0))
                                .h(px(12.0))
                                .pointer_events(PointerEvents::None)
                                .accessibility_elements_hidden(true)
                                .bg_linear_to_b()
                                .gradient_from(color::CANVAS)
                                .gradient_to(color::CANVAS.opacity(0.0)),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .pt_safe_area_plus(px(10.0))
                                .pb(px(10.0))
                                .px(px(space::GUTTER))
                                .child(
                                    crate::ui::toolbar::ToolbarIcon::new(Icon::ChevronLeft, || {
                                        s().back.into()
                                    })
                                    .on_press(back),
                                )
                                .child(
                                    text(move || {
                                        let name = assistant::current_view()
                                            .map(|s| s.title)
                                            .unwrap_or_default();
                                        let trimmed = name.trim();
                                        if trimmed.is_empty()
                                            || trimmed == "New conversation"
                                            || trimmed == "新对话"
                                        {
                                            String::new()
                                        } else {
                                            trimmed.to_owned()
                                        }
                                    })
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .typo(Type::Headline)
                                    .text_color(color::INK)
                                    .number_of_lines(1),
                                )
                                .child(crate::ui::toolbar::toolbar_cluster(vec![
                                    crate::ui::toolbar::cluster_action(
                                        Some(Icon::List),
                                        || copy("Conversations", "对话记录").into(),
                                        None,
                                        move || {
                                            dismiss_keyboard();
                                            panel.set(Panel::History);
                                        },
                                    ),
                                    crate::ui::toolbar::cluster_action(
                                        Some(Icon::Plus),
                                        || copy("New conversation", "新对话").into(),
                                        Some(std::rc::Rc::new(assistant::busy)),
                                        start,
                                    ),
                                ])),
                        )
                        .into_element(),
                    Panel::History => {
                        top_bar(|| copy("Conversations", "对话记录").into(), back, None)
                            .into_element()
                    }
                    Panel::Memory => {
                        top_bar(|| copy("Saved memories", "已保存的记忆").into(), back, None)
                            .into_element()
                    }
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
                            .bg(color::DANGER_SOFT)
                            .flex_row()
                            .items_start()
                            .gap_2()
                            .child(view().pt(px(1.0)).child(icon(Icon::Alert, 16.0, color::DANGER)))
                            .child(
                                text(move || {
                                    error.get().or_else(assistant::error).unwrap_or_default()
                                })
                                .typo(Type::Subhead)
                                .text_color(color::DANGER)
                                .flex_1()
                                .min_w(px(0.0)),
                            )
                    },
                ))
                .child(dynamic(move || match panel.get() {
                    Panel::Chat => view()
                        .flex_1()
                        .child(
                            view()
                                .flex_1()
                                .child(
                                    scroll()
                                        .element_ref(&list)
                                        .on_scroll(move |event: &nsh_core::element::ScrollEvent| {
                                            thread.offset.set(event.offset.y.0);
                                            following.set(
                                                event.content_size.height.0
                                                    - event.size.height.0
                                                    - event.offset.y.0
                                                    < 80.0,
                                            );
                                        })
                                        .flex_1()
                                        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
                                        .child(
                                            view()
                                                .px(px(space::GUTTER))
                                                .pt_4()
                                                .pb(px(56.0))
                                                .gap_4()
                                                .child(when(
                                                    || visible_messages().is_empty(),
                                                    move || empty(input, error),
                                                ))
                                                .child(when(
                                                    move || visible_messages().len() > shown.get(),
                                                    move || {
                                                        view().items_center().child(
                                                            Btn::tonal()
                                                                .size(Size::Small)
                                                                .label(|| {
                                                                    copy(
                                                                        "Earlier messages",
                                                                        "更早的消息",
                                                                    )
                                                                    .into()
                                                                })
                                                                .on_press(move || {
                                                                    shown.update(|n| *n += 40)
                                                                }),
                                                        )
                                                    },
                                                ))
                                                .child(each(
                                                    move || {
                                                        let all = visible_messages();
                                                        all.into_iter()
                                                            .rev()
                                                            .take(shown.get())
                                                            .collect::<Vec<_>>()
                                                            .into_iter()
                                                            .rev()
                                                            .collect::<Vec<_>>()
                                                    },
                                                    |m: &Message| m.id.clone(),
                                                    |message, _| message_row(message),
                                                ))
                                                .child(when(
                                                    || !assistant::status_text().is_empty(),
                                                    || {
                                                        view()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap_2()
                                                            .py_1()
                                                            .child(dynamic(|| {
                                                                if assistant::busy() {
                                                                    spinner(14.0, color::ACCENT_INK)
                                                                        .into_element()
                                                                } else {
                                                                    icon(
                                                                        Icon::Alert,
                                                                        14.0,
                                                                        color::CAUTION,
                                                                    )
                                                                    .into_element()
                                                                }
                                                            }))
                                                            .child(
                                                                text(assistant::status_text)
                                                                    .typo(Type::Subhead)
                                                                    .text_color(move || {
                                                                        if assistant::busy() {
                                                                            color::MUTED
                                                                        } else {
                                                                            color::CAUTION
                                                                        }
                                                                    }),
                                                            )
                                                    },
                                                ))
                                                .child(when(
                                                    || {
                                                        assistant::current_view().is_some_and(
                                                            |session| {
                                                                matches!(
                                                                    session.status,
                                                                    crate::data::assistant_store::Status::Failed
                                                                        | crate::data::assistant_store::Status::Interrupted
                                                                ) && session
                                                                    .messages
                                                                    .iter()
                                                                    .any(|message| {
                                                                        message.role == Role::User
                                                                    })
                                                            },
                                                        )
                                                    },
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
                                    move || !following.get(),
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
                        .child(composer(
                            input,
                            input_height,
                            composer_height,
                            error,
                            asking,
                            move || keyboard_open.get(),
                        ))
                        .into_element(),
                    Panel::History => history(panel, error).into_element(),
                    Panel::Memory => memory(error, memory_input, memory_editing).into_element(),
                }))
                .child(crate::ui::toast::toast_host(move || {
                    composer_height.get() + 12.0
                }))
                .child(photo_lightbox(preview_photo)),
        )
}

fn photo_lightbox(preview_photo: Signal<Option<String>>) -> impl IntoElement {
    when(
        move || preview_photo.with(Option::is_some),
        move || {
            let dismiss = move || preview_photo.set(None);
            view()
                .test_id("conversation-photo-preview")
                .absolute()
                .inset_0()
                .z_index(10)
                .bg(color::MEDIA_SCRIM.opacity(0.92))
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
                            image(move || {
                                preview_photo
                                    .get()
                                    .and_then(|name| photos::uri(&name))
                                    .unwrap_or_default()
                            })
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

fn empty(input: Signal<String>, error: Signal<Option<String>>) -> impl IntoElement {
    let starter = move |label: fn() -> &'static str, prompt: fn() -> &'static str| {
        button()
            .on_press(move || {
                let text_val = prompt().to_owned();
                input.set(text_val.clone());
                report(error, assistant::set_composer(text_val));
            })
            .min_h(px(36.0))
            .px_3()
            .py(px(6.0))
            .rounded_full()
            .hit_slop(EdgeInsets {
                top: px(6.0),
                bottom: px(6.0),
                left: px(2.0),
                right: px(2.0),
            })
            .bg(color::SURFACE)
            .border(px(HAIRLINE))
            .border_color(color::LINE)
            .active(|s| s.bg(color::SURFACE_2))
            .child(
                text(label)
                    .typo(Type::Subhead)
                    .text_color(color::BODY)
                    .number_of_lines(1),
            )
    };
    view()
        .items_center()
        .gap_3()
        .pt_10()
        .pb_6()
        .child(
            view()
                .size(px(56.0))
                .rounded_full()
                .items_center()
                .justify_center()
                .bg(color::SURFACE_2)
                .border(px(HAIRLINE))
                .border_color(color::LINE)
                .child(icon(Icon::Conversation, 24.0, color::ACCENT_INK)),
        )
        .child(
            text(|| copy("A place for your day", "随手记录，接着聊"))
                .typo(Type::Title)
                .text_color(color::INK)
                .text_center(),
        )
        .child(
            text(|| {
                copy(
                    "Send a photo, record something, or ask a question. Review proposed records here before saving.",
                    "发张照片、记一笔，或问个问题。记录会先留在这里，等你核对后保存。",
                )
            })
            .typo(Type::Body)
            .text_color(color::MUTED)
            .text_center()
            .max_w(px(300.0)),
        )
        .child(when(
            assistant::ready,
            move || {
                view()
                    .items_center()
                    .gap_3()
                    .pt_2()
                    .child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .justify_center()
                            .gap_2()
                            .child(starter(
                                || copy("Log an expense", "记一笔消费"),
                                || copy("Lunch 35 CNY ", "午饭花了 35 元 "),
                            ))
                            .child(starter(
                                || copy("Log a meal", "记录一餐"),
                                || copy("Breakfast: two eggs and milk", "早餐：两个鸡蛋和一杯牛奶"),
                            ))
                            .child(starter(
                                || copy("This week's summary", "回顾本周"),
                                || copy(
                                    "Summarize my spending and intake this week",
                                    "帮我总结这周的支出和饮食摄入",
                                ),
                            )),
                    )
                    .child(
                        text(|| {
                            copy(
                                "Use + below for manual entry, favorites, or statement import.",
                                "点下方 ＋ 可手动记录、使用收藏餐食或导入账单。",
                            )
                        })
                        .typo(Type::Caption)
                        .text_color(color::MUTED)
                        .text_center(),
                    )
            },
        ))
        .child(when(
            || !assistant::ready(),
            || {
                card()
                    .w_full()
                    .mt_3()
                    .p_4()
                    .gap_3()
                    .child(
                        text(copy(
                            "Without a model you can still reuse a favorite meal or import a statement from +.",
                            "未配置模型时，仍可从下方＋使用收藏餐食或导入账单。",
                        ))
                        .typo(Type::Subhead)
                        .text_color(color::MUTED),
                    )
                    .child(
                        Btn::tonal()
                            .icon(Icon::Sliders)
                            .label(|| copy("Set up model", "设置模型").into())
                            .on_press(|| nav::push(Route::ModelSettings)),
                    )
            },
        ))
}

fn message_images(message: ReadSignal<Message>, align_end: bool) -> impl IntoElement {
    let preview = use_context::<PreviewPhoto>();
    when(
        move || message.with(|m| !m.images.is_empty()),
        move || {
            let row = view().flex_row().flex_wrap().gap_2();
            let row = if align_end { row.justify_end() } else { row };
            row.child(each(
                move || message.get().images,
                |name| name.clone(),
                move |name, _| {
                    spawn(photos::load(vec![name.get_untracked()]));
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
                        .bg(color::PHOTO_WELL)
                        .border(px(HAIRLINE))
                        .border_color(color::LINE)
                        .overflow_hidden()
                        .active(|s| s.opacity(0.86))
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK))
                        .child(
                            image(move || photos::uri(&name.get()).unwrap_or_default())
                                .size_full()
                                .object_fit(ResizeMode::Cover)
                                .accessibility_elements_hidden(true),
                        )
                },
            ))
        },
    )
}

fn message_markdown(message: ReadSignal<Message>, tint: AdaptiveColor) -> impl IntoElement {
    text_view()
        .markdown(move || Some(SharedString::from(message.get().text)))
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

fn message_row(message: ReadSignal<Message>) -> impl IntoElement {
    // Keep editors mounted while unrelated conversation tokens arrive.
    let capture_card = computed(move || {
        let current = message.get();
        let id = current.capture_id?;
        let latest = assistant::current_view()
            .and_then(|session| {
                session
                    .messages
                    .into_iter()
                    .rev()
                    .find(|m| m.capture_id.as_deref() == Some(&id))
            })
            .is_some_and(|m| m.id == current.id);
        Some((id, latest))
    });
    let thread = use_context::<ThreadScroll>().expect("conversation scroll context");
    let row = element_ref();
    effect(move || {
        if let Some((id, true)) = capture_card.get()
            && assistant::capture_focus().as_deref() == Some(&id)
        {
            thread.reveal(row, id);
        }
    });
    let is_user = message.get_untracked().role == Role::User;
    let body = if is_user {
        view()
            .items_end()
            .pl(px(44.0))
            .gap_2()
            .child(message_images(message, true))
            .child(when(
                move || message.with(|m| !m.text.is_empty()),
                move || {
                    view()
                        .bg(color::SURFACE_2)
                        .border(px(HAIRLINE))
                        .border_color(color::LINE)
                        .rounded(px(radius::CARD))
                        .border_curve(BorderCurve::Continuous)
                        .px_4()
                        .py(px(10.0))
                        .child(
                            text(move || message.with(|m| m.text.clone()))
                                .typo(Type::Body)
                                .text_color(color::INK),
                        )
                },
            ))
            .into_element()
    } else {
        view()
            .gap_3()
            .child(message_images(message, false))
            .child(when(
                move || message.with(|m| !m.text.is_empty()),
                move || message_markdown(message, color::BODY),
            ))
            .into_element()
    };
    view()
        .element_ref(&row)
        .test_id(&format!(
            "conversation-message-{}",
            message.get_untracked().id
        ))
        .on_layout(move |_: &Bounds<Points>| {
            if let Some((id, true)) = capture_card.get()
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
                capture_card.get().is_some_and(|(id, latest)| {
                    latest && thread.highlighted.get().as_deref() == Some(&id)
                })
            },
            |style| style.bg(color::ACCENT_SOFT).p_2(),
        )
        .gap_3()
        .child(when(
            move || {
                let current = message.get();
                let messages = visible_messages();
                let position = messages
                    .iter()
                    .position(|m| m.id == current.id)
                    .unwrap_or(0);
                position == 0
                    || clock::day_of(messages[position - 1].created_at_ms)
                        != clock::day_of(current.created_at_ms)
            },
            move || {
                view().items_center().py_1().child(
                    view()
                        .px_3()
                        .py(px(3.0))
                        .rounded_full()
                        .bg(color::SURFACE_2)
                        .child(
                            text(move || s().long_date(clock::day_of(message.get().created_at_ms)))
                                .typo(Type::Caption)
                                .text_color(color::MUTED),
                        ),
                )
            },
        ))
        .child(body)
        .child(when(
            move || message.with(|m| !m.run_steps.is_empty()),
            move || trace::run_details(message),
        ))
        .child(dynamic(move || {
            let Some((id, latest)) = capture_card.get() else {
                return view().into_element();
            };
            if latest {
                super::capture::inline_review(id).into_element()
            } else {
                text(copy("Record updated below", "记录已在下方更新"))
                    .typo(Type::Caption)
                    .text_color(color::MUTED)
                    .into_element()
            }
        }))
}

fn composer(
    input: Signal<String>,
    height: Signal<f32>,
    composer_height: Signal<f32>,
    error: Signal<Option<String>>,
    asking: Signal<bool>,
    keyboard_open: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    // Streaming events update the session throughout a press. Keep the Stop
    // button mounted until the run actually finishes.
    let busy = computed(assistant::busy);
    let options = signal(false);
    let favorites = signal(false);
    let composer_focus = element_ref();
    let previous_target = stored(None::<String>);
    effect(move || {
        let target = assistant::current_view().and_then(|s| s.editing_capture);
        if previous_target.replace(target.clone()) != target && target.is_some() {
            set_timeout(Duration::from_millis(40), move || composer_focus.focus());
        }
    });
    let picking = signal(false);
    let finance = signal(None::<String>);
    let weight = signal(None);
    let overview = signal(None);
    let empty_input = move || {
        input.with(|text| text.trim().is_empty())
            && assistant::current_view().is_none_or(|session| session.attachments.is_empty())
    };
    let submit = move || {
        if assistant::busy() || empty_input() || asking.get_untracked() || picking.get_untracked() {
            return;
        }
        if assistant::consented() {
            check_then_send(input, error, asking);
            return;
        }
        asking.set(true);
        let target = assistant::target();
        let answer = alert_dialog()
            .title(copy("Send to your configured model?", "将内容发送给这个模型？"))
            .description(format!("{target}\n\n{}", copy(
                "Your messages, attached photos, and local account and category names go to the model account shown above. Depending on your settings and request, it may also receive recent records, favorites, approved memories and tool query results. Search queries go to Brave Search; opened pages are fetched directly. Records and proposed memories are saved only after your confirmation. This choice is remembered for this model account.",
                "消息、附加照片以及本地账户和分类名称会发送给上方你配置的模型账户。按你的设置或任务需要，还可能附带近期记录、收藏、已确认的记忆及工具查询结果。搜索词会发送给 Brave Search，网页会直接访问。记录和建议的记忆需经你确认后保存。此选择仅对当前模型账户生效。"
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
            || {
                assistant::current_view()
                    .and_then(|session| session.editing_capture)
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
                    .bg(color::ACCENT_SOFT)
                    .child(icon(Icon::Pencil, 15.0, color::ACCENT_INK))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap(px(2.0))
                            .child(
                                text(|| copy("Editing selected record", "正在修改选中的记录"))
                                    .typo(Type::Caption)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::ACCENT_INK),
                            )
                            .child(
                                text(|| {
                                    assistant::current_view()
                                        .and_then(|session| session.editing_capture)
                                        .and_then(|id| crate::data::capture::get(&id))
                                        .map(|draft| super::capture::record_brief(&draft.records))
                                        .unwrap_or_default()
                                })
                                .typo(Type::Caption)
                                .text_color(color::BODY)
                                .number_of_lines(2),
                            ),
                    )
                    .child(
                        Btn::ghost()
                            .size(Size::Small)
                            .label(|| copy("Locate", "定位").into())
                            .on_press(|| {
                                dismiss_keyboard();
                                if let Some(id) =
                                    assistant::current_view().and_then(|s| s.editing_capture)
                                {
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
                let tile = |glyph: Icon,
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
                        .flex_1()
                        .min_w(px(0.0))
                        .min_h(px(64.0))
                        .px_1()
                        .py_2()
                        .gap(px(6.0))
                        .items_center()
                        .justify_center()
                        .rounded(px(radius::FIELD))
                        .transition_colors()
                        .duration(motion::INSTANT)
                        .hover(|s| s.bg(color::SURFACE_2))
                        .active(|s| s.bg(color::SUNKEN))
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK))
                        .disabled_style(|s| s.opacity(0.4))
                        .child(
                            view()
                                .size(px(36.0))
                                .rounded(px(12.0))
                                .bg(color::SURFACE_2)
                                .items_center()
                                .justify_center()
                                .child(icon(glyph, 18.0, color::INK)),
                        )
                        .child(
                            text(label)
                                .typo(Type::Caption)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(color::BODY)
                                .text_center()
                                .number_of_lines(2),
                        )
                };
                appear(
                    0,
                    card().rounded(px(radius::WELL)).p_2().gap_1().child(
                        view()
                            .flex_row()
                            .gap_1()
                            .child(tile(
                                Icon::Photo,
                                || copy("Add photos", "添加照片"),
                                Some(std::rc::Rc::new(move || picking.get() || assistant::busy())),
                                Box::new(move || {
                                    options.set(false);
                                    pick_photos(picking, error);
                                }),
                            ))
                            .child(tile(
                                Icon::Bookmark,
                                || copy("Favorite meals", "收藏餐食"),
                                None,
                                Box::new(move || {
                                    options.set(false);
                                    favorites.set(true);
                                }),
                            ))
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
                    .child(spinner(13.0, color::ACCENT_INK))
                    .child(
                        text(|| copy("Preparing photos…", "正在准备照片…"))
                            .typo(Type::Caption)
                            .text_color(color::MUTED),
                    )
            },
        ))
        .child(
            view()
                .bg(color::SURFACE)
                .rounded(px(28.0))
                .border_curve(BorderCurve::Continuous)
                .border(px(1.0))
                .border_color(color::LINE)
                .lift(&shadow::CONTACT)
                .focus_within(|s| s.border_color(color::LINE_STRONG))
                .child(when(
                    || {
                        assistant::current_view()
                            .is_some_and(|session| !session.attachments.is_empty())
                    },
                    move || {
                        view()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .px_3()
                            .pt_3()
                            .child(each(
                                || {
                                    assistant::current_view()
                                        .map(|session| session.attachments)
                                        .unwrap_or_default()
                                },
                                |name| name.clone(),
                                move |name, _| {
                                    spawn(photos::load(vec![name.get_untracked()]));
                                    let badge_slop = (size::TOUCH - 22.0) / 2.0;
                                    view()
                                        .size(px(64.0))
                                        .child(
                                            view()
                                                .size(px(64.0))
                                                .rounded(px(radius::THUMB))
                                                .bg(color::PHOTO_WELL)
                                                .border(px(HAIRLINE))
                                                .border_color(color::LINE)
                                                .overflow_hidden()
                                                .child(
                                                    image(move || {
                                                        photos::uri(&name.get()).unwrap_or_default()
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
                                                .top(px(-4.0))
                                                .right(px(-4.0))
                                                .size(px(22.0))
                                                .rounded_full()
                                                .items_center()
                                                .justify_center()
                                                .bg(color::MEDIA_SCRIM
                                                    .opacity(material::MEDIA_OPACITY))
                                                .hit_slop(EdgeInsets::all(px(badge_slop)))
                                                .active(|s| {
                                                    s.bg(color::MEDIA_SCRIM
                                                        .opacity(material::MEDIA_PRESSED_OPACITY))
                                                })
                                                .focus_visible(|s| {
                                                    s.outline(px(2.0)).outline_color(color::INK)
                                                })
                                                .child(icon(Icon::Close, 12.0, color::ON_MEDIA)),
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
                            .style_when(move || options.get(), |s| s.bg(color::ACCENT_SOFT)),
                        )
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
                                .placeholder(|| {
                                    copy("Record something or ask…", "记点什么，或问个问题…")
                                }),
                        )
                        .child(dynamic(move || {
                            if busy.get() {
                                Btn::tonal()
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
        .child(super::finance::finance_editor(finance))
        .child(crate::ui::sheet::bottom_sheet(
            move || favorites.get(),
            move || favorites.set(false),
            view()
                .gap_3()
                .child(
                    when(crate::data::favorites::any, move || {
                        super::capture::favorites::favorites_row(move || favorites.set(false))
                    })
                    .otherwise(|| {
                        text(copy(
                            "Save a meal as a favorite from its details, then log it again here.",
                            "在餐食详情中收藏，之后就能在这里快速记录。",
                        ))
                        .typo(Type::Body)
                        .text_color(color::MUTED)
                    }),
                )
                .child(
                    Btn::ghost()
                        .label(|| s().close.into())
                        .on_press(move || favorites.set(false)),
                ),
        ))
        .child(crate::ui::sheet::task_host_with_keyboard(
            move || weight.get().is_some(),
            move || weight.set(None),
            || true,
            move || super::today::weight_editor(weight, overview).into_element(),
        ))
}

static NEXT_PHOTO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn pick_photos(picking: Signal<bool>, error: Signal<Option<String>>) {
    if assistant::current_view().is_none()
        && let Err(problem) = assistant::set_composer(String::new())
    {
        error.try_set(Some(problem));
        return;
    }
    let session = assistant::current_view();
    let selected = session.as_ref().map(|session| session.id.clone());
    let remaining = crate::domain::capture::MAX_ATTACHMENTS
        .saturating_sub(session.map_or(0, |session| session.attachments.len()));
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
            if assistant::current_view().map(|session| session.id) != selected {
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
    if let Some((pending_id, answers)) = assistant::current_view().and_then(|session| {
        session.pending.into_iter().find_map(|p| match p.kind {
            assistant::PendingKind::Questions { answers, .. } if !answers.is_empty() => {
                Some((p.id, answers))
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
    each(
        || {
            assistant::current_view()
                .map(|session| session.pending)
                .unwrap_or_default()
        },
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
                };
                card()
                    .p_4()
                    .gap_3()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(icon(glyph, 16.0, color::ACCENT_INK))
                            .child(
                                text(heading)
                                    .typo(Type::Headline)
                                    .text_color(color::INK)
                                    .flex_1(),
                            ),
                    )
                    .child(
                        (!body.is_empty())
                            .then(|| text(body).typo(Type::Body).text_color(color::BODY)),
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
                                .text_color(color::INK),
                        )
                        .child(
                            text(if question.required {
                                copy("Required", "必选")
                            } else {
                                copy("Optional", "可选")
                            })
                            .typo(Type::Caption)
                            .text_color(if question.required {
                                color::CAUTION
                            } else {
                                color::MUTED
                            }),
                        ),
                )
                .child((!question.reason.is_empty()).then(|| {
                    text(question.reason)
                        .typo(Type::Subhead)
                        .text_color(color::MUTED)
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
                        .bg(color::SURFACE_2)
                        .border(px(1.0))
                        .border_color(color::LINE)
                        .transition_colors()
                        .duration(motion::INSTANT)
                        .style_when(checked, |style| {
                            style.bg(color::ACCENT_SOFT).border_color(color::ACCENT)
                        })
                        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK))
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap(px(2.0))
                                .child(text(option.label).typo(Type::Body).text_color(move || {
                                    if checked() {
                                        color::ACCENT_INK
                                    } else {
                                        color::INK
                                    }
                                }))
                                .child((!option.description.is_empty()).then(|| {
                                    text(option.description)
                                        .typo(Type::Caption)
                                        .text_color(color::MUTED)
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
                                        color::ACCENT
                                    } else {
                                        color::LINE_STRONG
                                    }
                                })
                                .style_when(checked, |s| s.bg(color::ACCENT))
                                .child(when(checked, || icon(Icon::Check, 12.0, color::ON_ACTION))),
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
            .text_color(color::MUTED),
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
                            let session = assistant::current_view();
                            let text = session
                                .as_ref()
                                .map(|session| session.composer.clone())
                                .unwrap_or_default();
                            let values = answers.get_untracked();
                            if validation
                                .validate_answers(
                                    &values,
                                    &text,
                                    session.is_some_and(|session| !session.attachments.is_empty()),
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

fn history(panel: Signal<Panel>, error: Signal<Option<String>>) -> impl IntoElement {
    scroll().flex_1().child(
        view()
            .px(px(space::GUTTER))
            .py_4()
            .pb_safe_area_plus(px(24.0))
            .gap_4()
            .child(
                card().overflow_hidden().child(
                    row_button(move || panel.set(Panel::Memory))
                        .child(
                            view()
                                .size(px(36.0))
                                .items_center()
                                .justify_center()
                                .rounded(px(12.0))
                                .bg(color::SURFACE_2)
                                .child(icon(Icon::Bookmark, 18.0, color::MUTED)),
                        )
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .gap(px(2.0))
                                .child(
                                    text(|| copy("Memory & search", "记忆与搜索"))
                                        .typo(Type::Headline)
                                        .text_color(color::INK),
                                )
                                .child(
                                    text(|| {
                                        let count = assistant::memories().len();
                                        if s().lang == Lang::Zh {
                                            format!("{count} 条已保存记忆")
                                        } else if count == 1 {
                                            "1 saved memory".into()
                                        } else {
                                            format!("{count} saved memories")
                                        }
                                    })
                                    .typo(Type::Subhead)
                                    .text_color(color::MUTED),
                                ),
                        )
                        .child(icon(Icon::ChevronRight, 18.0, color::MUTED)),
                ),
            )
            .child(when(
                || assistant::conversation_list().is_empty(),
                || {
                    empty_state(Icon::Conversation, || {
                        copy("No conversations yet.", "还没有对话。").into()
                    })
                },
            ))
            .child(when(
                || !assistant::conversation_list().is_empty(),
                move || {
                    card().overflow_hidden().child(each(
                        assistant::conversation_list,
                        |session| session.id.clone(),
                        move |session, index| {
                            let is_active = move || {
                                let id = session.with(|s| s.id.clone());
                                assistant::current_view().is_some_and(|cur| cur.id == id)
                            };
                            view()
                                .child(when(move || index.get() > 0, || hairline(space::CARD)))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .pr_2()
                                        .child(
                                            row_button(move || {
                                                let id = session.get_untracked().id;
                                                match assistant::select(&id) {
                                                    Ok(()) => {
                                                        panel.set(Panel::Chat);
                                                        error.set(None);
                                                    }
                                                    Err(problem) => error.set(Some(problem)),
                                                }
                                            })
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .disabled(assistant::busy)
                                            .child(when(is_active, || {
                                                view()
                                                    .size(px(7.0))
                                                    .rounded_full()
                                                    .bg(color::ACCENT)
                                            }))
                                            .child(
                                                view()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .gap(px(2.0))
                                                    .child(
                                                        text(move || session.get().title)
                                                            .number_of_lines(2)
                                                            .typo(Type::Body)
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(move || {
                                                                if is_active() {
                                                                    color::ACCENT_INK
                                                                } else {
                                                                    color::INK
                                                                }
                                                            }),
                                                    )
                                                    .child(
                                                        view()
                                                            .flex_row()
                                                            .items_center()
                                                            .flex_wrap()
                                                            .gap_2()
                                                            .child(when(
                                                                move || {
                                                                    session.with(|s| {
                                                                        s.updated_at_ms > 0
                                                                    })
                                                                },
                                                                move || {
                                                                    text(move || {
                                                                        s().short_date(
                                                                            clock::day_of(
                                                                                session
                                                                                    .get()
                                                                                    .updated_at_ms,
                                                                            ),
                                                                        )
                                                                    })
                                                                    .typo(Type::Caption)
                                                                    .tabular_nums()
                                                                    .text_color(color::MUTED)
                                                                },
                                                            ))
                                                            .child(dynamic(move || {
                                                                use crate::data::assistant_store::Status;
                                                                match session.get().status {
                                                                    Status::Running => badge(
                                                                        copy("Working", "处理中"),
                                                                        Tone::Accent,
                                                                        None,
                                                                    )
                                                                    .into_element(),
                                                                    Status::Interrupted => badge(
                                                                        copy("Stopped", "已中断"),
                                                                        Tone::Caution,
                                                                        None,
                                                                    )
                                                                    .into_element(),
                                                                    Status::Failed => badge(
                                                                        copy("Failed", "失败"),
                                                                        Tone::Danger,
                                                                        None,
                                                                    )
                                                                    .into_element(),
                                                                    Status::Idle => {
                                                                        view().into_element()
                                                                    }
                                                                }
                                                            })),
                                                    ),
                                            ),
                                        )
                                        .child(
                                            IconBtn::new(Icon::Trash, || {
                                                copy("Delete conversation", "删除对话").into()
                                            })
                                            .on_press(move || {
                                                let session = session.get_untracked();
                                                delete_confirmation(
                                                    copy(
                                                        "Delete this conversation?",
                                                        "删除这段对话？",
                                                    ),
                                                    session.title,
                                                    move || assistant::delete_session(&session.id),
                                                    error,
                                                );
                                            })
                                            .disabled(assistant::busy),
                                        ),
                                )
                        },
                    ))
                },
            )),
    )
}

fn memory(
    error: Signal<Option<String>>,
    input: Signal<String>,
    editing: Signal<Option<String>>,
) -> impl IntoElement {
    let key = signal(untracked(assistant::search_key));
    let list = element_ref();
    scroll()
        .flex_1()
        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
        .element_ref(&list)
        .child(
            view()
                .px(px(space::GUTTER))
                .py_4()
                .pb_safe_area_plus(px(24.0))
                .gap_5()
                .child(
                    text(|| {
                        copy(
                            "These notes can be recalled in any conversation. Save only what you want the assistant to remember.",
                            "这些内容可在不同对话中被检索。只保存你希望助手记住的信息。",
                        )
                    })
                    .typo(Type::Subhead)
                    .text_color(color::MUTED),
                )
                .child(
                    card()
                        .p_4()
                        .gap_3()
                        .child(field(
                            move || {
                                if editing.get().is_some() {
                                    copy("Edit memory", "编辑记忆")
                                } else {
                                    copy("Add a memory", "添加记忆")
                                }
                            },
                            text_input(input)
                                .label(|| copy("Memory text", "记忆内容"))
                                .placeholder(|| copy("A preference or useful fact", "偏好或有用的信息"))
                                .multiline(true)
                                .min_h(px(80.0)),
                        ))
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(
                                    Btn::tonal()
                                        .size(Size::Small)
                                        .label(|| copy("Save memory", "保存记忆").into())
                                        .disabled(move || {
                                            input.with(|s| s.trim().is_empty()) || assistant::busy()
                                        })
                                        .on_press(move || {
                                            match if let Some(id) = editing.get_untracked() {
                                                assistant::update_memory(&id, input.get_untracked())
                                            } else {
                                                assistant::save_memory(input.get_untracked())
                                            } {
                                                Ok(()) => {
                                                    input.set(String::new());
                                                    editing.set(None);
                                                    error.set(None);
                                                    dismiss_keyboard();
                                                }
                                                Err(problem) => error.set(Some(problem)),
                                            }
                                        }),
                                )
                                .child(when(
                                    move || editing.get().is_some(),
                                    move || {
                                        Btn::ghost()
                                            .size(Size::Small)
                                            .label(|| copy("Cancel editing", "取消编辑").into())
                                            .on_press(move || {
                                                input.set(String::new());
                                                editing.set(None);
                                            })
                                    },
                                )),
                        ),
                )
                .child(when(
                    || assistant::memories().is_empty(),
                    || {
                        text(|| copy("No saved memories.", "还没有保存的记忆。"))
                            .typo(Type::Subhead)
                            .text_color(color::MUTED)
                    },
                ))
                .child(when(
                    || !assistant::memories().is_empty(),
                    move || {
                        card().overflow_hidden().child(each(
                            assistant::memories,
                            |memory| memory.id.clone(),
                            move |memory, index| {
                                view()
                                    .child(when(
                                        move || index.get() > 0,
                                        || hairline(space::CARD),
                                    ))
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
                                                            .text_color(color::BODY),
                                                    )
                                                    .child(
                                                        text(move || {
                                                            let m = memory.get();
                                                            let date = s().short_date(
                                                                clock::day_of(m.updated_at_ms),
                                                            );
                                                            let source = m
                                                                .source_session
                                                                .as_deref()
                                                                .and_then(|sid| {
                                                                    assistant::conversation_list()
                                                                        .into_iter()
                                                                        .find(|c| c.id == sid)
                                                                        .map(|c| c.title)
                                                                })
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
                                                        .text_color(color::MUTED)
                                                        .number_of_lines(1),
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
                                                    list.scroll_to(
                                                        Point {
                                                            x: px(0.0),
                                                            y: px(0.0),
                                                        },
                                                        false,
                                                    );
                                                })
                                                .disabled(assistant::busy),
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
                                                .disabled(assistant::busy),
                                            ),
                                    )
                            },
                        ))
                    },
                ))
                .child(
                    section()
                        .gap_3()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    text(|| copy("Web search", "网页搜索"))
                                        .typo(Type::Title)
                                        .text_color(color::INK),
                                )
                                .child(when(assistant::search_configured, || {
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .child(icon(Icon::Check, 14.0, color::POSITIVE))
                                        .child(
                                            text(|| copy("Ready", "已就绪"))
                                                .typo(Type::Caption)
                                                .text_color(color::POSITIVE),
                                        )
                                })),
                        )
                        .child(
                            text(|| {
                                copy(
                                    "Web search uses your Brave Search API key. Search terms go to Brave. Opening a web link does not require a search key.",
                                    "网页搜索需要你的 Brave Search API key，搜索词会发送给 Brave。打开网页链接无需搜索密钥。",
                                )
                            })
                            .typo(Type::Subhead)
                            .text_color(color::MUTED),
                        )
                        .child(field(
                            || copy("Brave Search API key", "Brave Search API key"),
                            {
                                let show_key = signal(false);
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        text_input(key)
                                            .label(|| copy("Search API key", "搜索 API key"))
                                            .masked(move || !show_key.get())
                                            .on_change(move |raw: &str| {
                                                key.set(raw.to_owned());
                                                report(error, assistant::set_search_key(raw));
                                            })
                                            .on_blur(move || {
                                                report(
                                                    error,
                                                    assistant::set_search_key(&key.get_untracked()),
                                                )
                                            })
                                            .flex_1()
                                            .min_w(px(0.0)),
                                    )
                                    .child(dynamic(move || {
                                        let shown = show_key.get();
                                        untracked(|| {
                                            IconBtn::new(
                                                if shown { Icon::EyeOff } else { Icon::Eye },
                                                move || {
                                                    if shown { s().hide_key } else { s().show_key }
                                                        .into()
                                                },
                                            )
                                            .on_press(move || show_key.set(!shown))
                                        })
                                    }))
                            },
                        ))
                        .child(
                            text(|| {
                                if assistant::search_configured() {
                                    copy(
                                        "Search is configured. The key stays on this device and is excluded from backups.",
                                        "已配置搜索。密钥仅保存在本机，不包含在备份中。",
                                    )
                                } else {
                                    copy(
                                        "Add a key to enable web search. Changes save automatically.",
                                        "填写密钥后即可搜索，输入时自动保存。",
                                    )
                                }
                            })
                            .typo(Type::Subhead)
                            .text_color(color::MUTED),
                        ),
                ),
        )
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
