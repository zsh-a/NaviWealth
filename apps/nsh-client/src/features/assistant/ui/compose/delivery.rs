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

pub(super) fn options(
    open: Signal<bool>,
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
                report(error, queue::enqueue(original.clone(), mode));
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
                    text(copy(
                        "New turns use this thread and local context without extra memory search.",
                        "另发消息会沿用当前对话和本地上下文，不额外检索记忆。",
                    ))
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
    let mut sheet = alert_dialog()
        .title(item.text)
        .action("withdraw", copy("Return to composer", "取回编辑"));
    if queue::active(&item.id) {
        if item.mode != Delivery::Steer {
            sheet = sheet.action("steer", copy("Correct next step", "改为下一步补充"));
        }
        if item.mode != Delivery::After {
            sheet = sheet.action("after", copy("Send after reply", "改为回复后发送"));
        }
        sheet = sheet.destructive("interrupt", copy("Stop and send now", "停止并立即发送"));
    }
    let answer = sheet.cancel("cancel", s().cancel).action_sheet().show();
    spawn(async move {
        if let Some(choice) = answer.await.ok().and_then(|v| v.action) {
            if choice == "withdraw" {
                report(error, queue::withdraw(&item.id));
            } else if let Some(mode) = mode(&choice) {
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
                .max_h(px(102.0))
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
