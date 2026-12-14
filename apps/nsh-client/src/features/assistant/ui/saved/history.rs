//! Owner-only inspection. Historical text is never added to the recall index.
use super::*;
use crate::ui::date_picker::{Limits, Picker, sheet};
use memory::model::{Operation, Version};

pub(super) fn forget_notice(m: &Memory) -> String {
    format!(
        "{}\n\n{}",
        m.text,
        copy(
            "Deletes all versions from saved memories. Chats and existing backups are unchanged.",
            "将删除这条记忆的所有版本。聊天记录和已有备份不变。"
        )
    )
}

pub(super) fn revoked(
    inspecting: Signal<Option<Memory>>,
    error: Signal<Option<String>>,
    has_draft: impl Fn() -> bool + Copy + 'static,
) -> impl IntoElement {
    let rows = match memory::revoked() {
        Ok(rows) => rows,
        Err(e) => {
            error.set(Some(e));
            return view().into_element();
        }
    };
    if rows.is_empty() {
        return view().into_element();
    }
    view()
        .gap_2()
        .child(
            text(|| copy("Revoked", "已撤销"))
                .typo(Type::Headline)
                .text_color(color::ink()),
        )
        .child(card().child(thread_view::continuous_rows(
            move || rows.clone(),
            |m| m.id.clone(),
            move |item, _| {
                view()
                    .px_3()
                    .py_2()
                    .gap_1()
                    .child(
                        text(move || item.get().text)
                            .typo(Type::Body)
                            .text_color(color::muted()),
                    )
                    .child(
                        Btn::ghost()
                            .label(|| copy("History", "历史版本").into())
                            .disabled(move || assistant::busy() || has_draft())
                            .on_press(move || inspecting.set(Some(item.get_untracked()))),
                    )
            },
        )))
        .into_element()
}

fn label(op: Operation) -> &'static str {
    match op {
        Operation::Create => copy("Saved", "保存"),
        Operation::Revise => copy("Updated", "更新"),
        Operation::Correct => copy("Corrected", "纠错"),
        Operation::Revoke => copy("Revoked", "撤销"),
        Operation::Restore => copy("Restored", "恢复"),
    }
}

type Selected = Signal<Option<Memory>>;
type Error = Signal<Option<String>>;

fn confirm(inspecting: Selected, error: Error, target: Option<Version>) {
    let Some(old) = inspecting.get_untracked() else {
        return;
    };
    let dialog = match &target {
        Some(v) => alert_dialog()
            .title(copy("Restore this version?", "恢复此版本？"))
            .description(format!(
                "{}\n{}",
                v.memory.text,
                studio::memory_scope(&v.memory)
            ))
            .action("confirm", copy("Restore", "恢复")),
        None => alert_dialog()
            .title(copy("Revoke this memory?", "撤销这条记忆？"))
            .description(copy(
                "Stops recall but keeps all versions for restoration.",
                "停止召回，保留所有版本以便恢复。",
            ))
            .action("confirm", copy("Revoke", "撤销")),
    };
    let answer = dialog.cancel("cancel", s().cancel).show();
    spawn(async move {
        if answer
            .await
            .is_ok_and(|a| a.action.as_deref() == Some("confirm"))
        {
            let result = match target {
                Some(v) => memory::restore(&old, &v),
                None => memory::revoke(&old),
            };
            if result.is_ok() {
                inspecting.try_set(None);
            }
            report(error, result);
        }
    });
}

pub(super) fn panel(inspecting: Selected, error: Error) -> impl IntoElement {
    let Some(head) = inspecting.get_untracked() else {
        return view().into_element();
    };
    let rows = match memory::history(&head) {
        Ok(rows) => rows,
        Err(e) => {
            return text(e)
                .typo(Type::Body)
                .text_color(color::danger())
                .into_element();
        }
    };
    let revoked = rows
        .first()
        .is_some_and(|r| r.operation == Operation::Revoke);
    let rows = signal(rows);
    let date = signal(None::<navi_health::meal::Day>);
    let open = signal(false);
    let picker = Picker::new(None, clock::today());
    let visible = computed(move || {
        rows.with(|rows| match date.get() {
            Some(day) => memory::as_of(rows, day, i64::MAX)
                .cloned()
                .into_iter()
                .collect(),
            None => rows.clone(),
        })
    });
    view()
        .gap_3()
        .child(
            Btn::tonal()
                .icon(Icon::Calendar)
                .label(move || {
                    date.get()
                        .map(|d| format!("{} {d}", copy("Effective on", "生效日期")))
                        .unwrap_or_else(|| copy("Look up by date", "按日期查询").into())
                        .into()
                })
                .on_press(move || {
                    picker.reset(date.get_untracked(), clock::today());
                    open.set(true);
                }),
        )
        .child(sheet(
            open,
            || copy("Effective on", "生效日期").into(),
            picker,
            Limits {
                no_future: true,
                year_nav: true,
                quick: true,
                ..Default::default()
            },
            None,
            move |day| date.set(Some(day)),
        ))
        .child(when(
            move || date.get().is_some(),
            move || {
                Btn::ghost()
                    .label(|| copy("Show all versions", "显示所有版本").into())
                    .on_press(move || date.set(None))
            },
        ))
        .child(when(
            move || visible.with(Vec::is_empty),
            || {
                text(|| copy("No effective version on this date.", "当天没有生效的版本。"))
                    .typo(Type::Body)
                    .text_color(color::muted())
            },
        ))
        .child(card().child(thread_view::continuous_rows(
            move || visible.get(),
            |v| v.number,
            move |item, _| {
                let v = item.get_untracked();
                let current = rows.with_untracked(|r| r.first() == Some(&v));
                let mut row = view()
                    .gap_2()
                    .p_3()
                    .child(
                        text(format!(
                            "v{} · {} · {}",
                            v.number,
                            label(v.operation),
                            clock::day_of(v.memory.updated_at_ms)
                        ))
                        .typo(Type::Callout)
                        .text_color(color::accent_ink()),
                    )
                    .child(
                        text(v.memory.text.clone())
                            .typo(Type::Body)
                            .text_color(color::ink()),
                    )
                    .child(
                        text(studio::memory_scope(&v.memory))
                            .typo(Type::Caption)
                            .text_color(color::muted()),
                    )
                    .child(
                        text(format!(
                            "{} {}",
                            copy("Effective from", "生效日期"),
                            v.memory.valid_from
                        ))
                        .typo(Type::Caption)
                        .text_color(color::muted()),
                    );
                if !current && v.operation != Operation::Revoke {
                    row = row.child(
                        Btn::tonal()
                            .label(|| copy("Restore version", "恢复此版本").into())
                            .disabled(assistant::busy)
                            .on_press(move || {
                                confirm(inspecting, error, Some(item.get_untracked()))
                            }),
                    );
                }
                row.child(hairline(0.0))
            },
        )))
        .child(when(
            move || !revoked,
            move || {
                Btn::ghost()
                    .label(|| copy("Revoke memory", "撤销记忆").into())
                    .disabled(assistant::busy)
                    .on_press(move || confirm(inspecting, error, None))
            },
        ))
        .child(
            Btn::ghost()
                .label(|| copy("Delete all versions", "删除全部版本").into())
                .disabled(assistant::busy)
                .on_press(move || {
                    let old = head.clone();
                    delete_confirmation(
                        copy("Delete this memory?", "删除这条记忆？"),
                        forget_notice(&old),
                        move || {
                            assistant::delete_memory(&old)?;
                            inspecting.try_set(None);
                            Ok(())
                        },
                        error,
                    )
                }),
        )
        .into_element()
}
