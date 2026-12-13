//! A waiting message is a draft until the runtime accepts it.
use super::*;
use assistant::queue::{self, Delivery};

fn mode(choice: &str) -> Option<Delivery> {
    match choice {
        "steer" => Some(Delivery::Steer),
        "after" => Some(Delivery::After),
        "interrupt" => Some(Delivery::Interrupt),
        _ => None,
    }
}

fn confirm_each_time() -> bool {
    assistant::selected_thread()
        .is_some_and(|id| crate::features::settings::preferences::asks_before_send_in(&id))
}

pub(super) fn send_button(
    choosing: Signal<bool>,
    explained: Signal<Option<(String, String)>>,
    input: Signal<String>,
    error: Signal<Option<String>>,
    asking: Signal<bool>,
    picking: Signal<bool>,
) -> impl IntoElement {
    let more = move || {
        dismiss_keyboard();
        choosing.set(true);
        haptic(nsh_core::Haptic::Selection);
    };
    let blocked = move || {
        asking.get()
            || picking.get()
            || !assistant::attachments().is_empty()
            || assistant::composer_day().is_some()
    };
    let ask = move || {
        explained.with(|key| key.is_none() || *key != destination_key()) || confirm_each_time()
    };
    view()
        .size(px(48.))
        .rounded_full()
        .bg(color::accent())
        .items_center()
        .justify_center()
        .role(AccessibilityRole::Button)
        .label(move || {
            if ask() {
                copy("Send options", "发送方式")
            } else {
                copy("Queue message", "排队发送")
            }
        })
        .style_when(blocked, |s| s.opacity(0.45))
        .active(|s| s.opacity(0.75))
        .on_long_press(move || {
            if !blocked() {
                more();
            }
        })
        .on_press(move || {
            if blocked() || choosing.get_untracked() {
                return;
            }
            if ask() {
                more();
            } else {
                report(
                    error,
                    queue::enqueue(input.get_untracked(), Delivery::After),
                );
            }
        })
        .child(icon(Icon::Send, 19., color::on_media()))
}

fn destination_key() -> Option<(String, String)> {
    assistant::with_current(|session| {
        let session = session?;
        Some((session.id.clone(), session.model_target.clone()?))
    })
}

pub(super) fn options(
    open: Signal<bool>,
    explained: Signal<Option<(String, String)>>,
    input: Signal<String>,
    error: Signal<Option<String>>,
) -> impl IntoElement {
    use crate::ui::{
        sheet::{SheetMode, retained, sheet_header, task_sheet},
        surface::row_button,
    };
    let close = move || open.set(false);
    retained(
        move || open.get().then_some(()),
        move |_| {
            let run = queue::live();
            let original = input.get_untracked();
            let scope = work::workspace().lens;
            let mut destination = assistant::target();
            if let Some(lens) = &scope {
                destination.push_str(&format!(" · {}", lens.title()));
            }
            let deliver = move |mode| {
                close();
                if queue::live() != run
                    || input.get_untracked() != original
                    || work::workspace().lens != scope
                {
                    error.set(Some(
                        copy(
                            "The task changed. Review the draft.",
                            "任务已变化，请核对草稿。",
                        )
                        .into(),
                    ));
                    return;
                }
                let result = queue::enqueue(original.clone(), mode);
                if result.is_ok() {
                    explained.set(destination_key());
                    haptic(nsh_core::Haptic::Selection);
                }
                report(error, result);
            };
            let body = view()
                .gap_2()
                .child(
                    text(destination)
                        .typo(Type::Subhead)
                        .text_color(color::muted()),
                )
                .child(
                    text(input.get_untracked())
                        .number_of_lines(3)
                        .typo(Type::Body)
                        .text_color(color::ink()),
                )
                .child(
                    text(if confirm_each_time(){
                        copy("Choose how to send this message. Follow-ups skip memory search.", "请选择发送方式。另发消息不会额外检索记忆。")
                    }else{copy(
                        "Tap Send to queue next time, or hold for options. Follow-ups include local context without extra memory search.",
                        "下次轻点发送即可排队，长按可更改方式。另发消息沿用本地上下文，不额外检索记忆。",
                    )})
                    .typo(Type::Caption)
                    .text_color(color::muted()),
                )
                .child(hairline(0.))
                .children(
                    [
                        (
                            Delivery::Steer,
                            Icon::Plus,
                            copy("Add to the next step", "下一步补充"),
                        ),
                        (
                            Delivery::After,
                            Icon::List,
                            copy("Send after reply", "回复后发送"),
                        ),
                        (
                            Delivery::Interrupt,
                            Icon::Send,
                            copy("Stop and send now", "停止并立即发送"),
                        ),
                    ]
                    .into_iter()
                    .map(move |(mode, glyph, label)| {
                        let deliver = deliver.clone();
                        let tint = if mode == Delivery::Interrupt {
                            color::danger()
                        } else {
                            color::accent_ink()
                        };
                        row_button(move || deliver(mode))
                            .gap_3()
                            .min_h(px(50.))
                            .px_0()
                            .child(icon(glyph, 19., tint))
                            .child(text(label).typo(Type::Body).text_color(
                                if mode == Delivery::Interrupt {
                                    tint
                                } else {
                                    color::ink()
                                },
                            ))
                    }),
                );
            task_sheet(
                move || open.get(),
                close,
                || SheetMode::Compact,
                sheet_header(
                    || copy("Send options", "发送方式").into(),
                    None,
                    || s().close.into(),
                    close,
                ),
                body,
                Btn::tonal().label(|| s().cancel.into()).on_press(close),
            )
            .into_element()
        },
    )
}

fn manage(item: queue::Queued, error: Signal<Option<String>>) {
    let swap = !assistant::composer_text().trim().is_empty();
    let mut sheet = Actions::new(item.text).action(
        "withdraw",
        if swap {
            copy("Swap with draft (pause draft)", "与当前草稿交换并暂停草稿")
        } else {
            copy("Return to composer", "取回编辑")
        },
    );
    if queue::active(&item.id) {
        if item.mode != Delivery::Steer {
            sheet = sheet.action("steer", copy("Correct next step", "改为下一步补充"));
        }
        if item.mode != Delivery::After {
            sheet = sheet.action("after", copy("Send after reply", "改为回复后发送"));
        }
        sheet = sheet.destructive("interrupt", copy("Stop and send now", "停止并立即发送"));
    }
    let answer = sheet
        .destructive("discard", copy("Discard waiting draft", "丢弃这条草稿"))
        .show();
    spawn(async move {
        if let Ok(choice) = answer.await {
            if choice == "withdraw" {
                report(error, queue::withdraw(&item.id));
            } else if choice == "discard" {
                let confirm = alert_dialog()
                    .title(copy("Discard this draft?", "丢弃这条草稿？"))
                    .cancel("cancel", s().cancel)
                    .destructive("yes", copy("Discard", "丢弃"))
                    .show()
                    .await;
                if confirm.is_ok_and(|v| v.action.as_deref() == Some("yes")) {
                    report(error, queue::discard(&item.id));
                }
            } else if let Some(mode) = mode(choice) {
                report(error, queue::change(&item.id, mode));
            }
        }
    });
}

pub(super) fn waiting(error: Signal<Option<String>>) -> impl IntoElement {
    let outbox = computed(queue::items);
    when(
        move || !outbox.with(Vec::is_empty),
        move || {
            crate::ui::surface::form_scroll()
                .max_h(px(124.0))
                .child(when(
                    move || outbox.with(|items| items.iter().any(|q| !queue::active(&q.id))),
                    || {
                        text(queue::pause_reason)
                            .typo(Type::Caption)
                            .text_color(color::muted())
                            .px_2()
                            .pb_1()
                    },
                ))
                .child(each(
                    move || outbox.get(),
                    |q| q.id.clone(),
                    move |item, _| {
                        button()
                            .min_h(px(44.))
                            .px_3()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .rounded(px(radius::FIELD))
                            .bg(color::accent_soft())
                            .on_press(move || manage(item.get_untracked(), error))
                            .child(
                                text(move || {
                                    item.with(|q| {
                                        if !queue::active(&q.id) {
                                            copy("Paused", "已暂停")
                                        } else {
                                            match q.mode {
                                                Delivery::After => copy("Waiting", "排队中"),
                                                Delivery::Steer => copy("Next step", "待补充"),
                                                Delivery::Interrupt => copy("Stopping", "停止中"),
                                            }
                                        }
                                    })
                                })
                                .typo(Type::Caption)
                                .text_color(color::accent_ink()),
                            )
                            .child(
                                text(move || item.with(|q| q.text.clone()))
                                    .typo(Type::Subhead)
                                    .number_of_lines(1)
                                    .flex_1()
                                    .text_color(color::ink()),
                            )
                            .child(icon(Icon::ChevronDown, 14., color::muted()))
                    },
                ))
        },
    )
}
