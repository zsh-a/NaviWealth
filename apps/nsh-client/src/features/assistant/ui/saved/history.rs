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

fn label(op: Operation) -> &'static str {
    match op {
        Operation::Create => copy("Saved", "保存"),
        Operation::Revise => copy("Updated", "更新"),
        Operation::Correct => copy("Corrected", "纠错"),
        Operation::Revoke => copy("Paused", "暂停使用"),
        Operation::Restore => copy("Restored", "恢复"),
    }
}

pub(super) fn confirm(page: Page, target: Option<Version>) {
    let inspecting = if target.is_some() {
        page.inspecting
    } else {
        page.detail
    };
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
            .title(copy("Pause this memory?", "暂停使用这条记忆？"))
            .description(copy(
                "Stops recall but keeps all versions for restoration.",
                "助理将不再使用这条记忆。所有版本都会保留，随时可以恢复。",
            ))
            .action("confirm", copy("Pause", "暂停使用")),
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
                page.lookup.date.try_set(None);
                page.close_search();
                page.refresh_paused();
                page.inactive.try_set(false);
            }
            report(page.error, result);
        }
    });
}

#[derive(Clone, Copy)]
pub(super) struct Lookup {
    pub date: Signal<Option<Day>>,
    open: Signal<bool>,
    picker: Picker,
}

impl Lookup {
    pub(super) fn new() -> Self {
        Self {
            date: signal(None),
            open: signal(false),
            picker: Picker::new(None, clock::today()),
        }
    }

    pub(super) fn button(self) -> impl IntoElement {
        ToolbarIcon::new(Icon::Calendar, || {
            copy("Look up by date", "按日期查询").into()
        })
        .on_press(move || {
            self.picker.reset(self.date.get_untracked(), clock::today());
            self.open.set(true);
        })
    }

    pub(super) fn sheet(self) -> impl IntoElement {
        sheet(
            self.open,
            || copy("Effective on", "生效日期").into(),
            self.picker,
            Limits {
                no_future: true,
                quick: true,
                immediate: true,
                ..Default::default()
            },
            None,
            move |day| self.date.set(Some(day)),
        )
    }
}

pub(super) fn panel(page: Page) -> impl IntoElement {
    let inspecting = page.inspecting;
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
    let rows = signal(rows);
    let date = page.lookup.date;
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
        .child(when(
            move || date.get().is_some(),
            move || {
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || {
                            date.get()
                                .map(|d| s().axis_date(d, true))
                                .unwrap_or_default()
                        })
                        .typo(Type::Callout)
                        .text_color(color::ink())
                        .flex_1(),
                    )
                    .child(
                        Btn::ghost()
                            .label(|| copy("Show all versions", "显示所有版本").into())
                            .on_press(move || date.set(None)),
                    )
            },
        ))
        .child(
            when(
                move || visible.with(Vec::is_empty),
                || {
                    text(copy(
                        "No effective version on this date.",
                        "当天没有生效的版本。",
                    ))
                    .typo(Type::Body)
                    .text_color(color::muted())
                },
            )
            .otherwise(move || {
                card()
                    .px(px(space::CARD))
                    .py_4()
                    .child(thread_view::continuous_rows(
                        move || visible.get(),
                        |v| v.number,
                        move |item, index| {
                            let version = item.get_untracked();
                            let current = rows.with_untracked(|r| r.first() == Some(&version));
                            let first = index.get_untracked() == 0;
                            let last =
                                visible.with_untracked(|r| index.get_untracked() + 1 == r.len());
                            let older = rows.with_untracked(|r| {
                                r.binary_search_by(|item| version.number.cmp(&item.number))
                                    .ok()
                                    .and_then(|index| r.get(index + 1))
                                    .cloned()
                            });
                            entry(page, version, older.as_ref(), current, first, last)
                        },
                    ))
            }),
        )
        .into_element()
}

fn entry(
    page: Page,
    v: Version,
    older: Option<&Version>,
    current: bool,
    first: bool,
    last: bool,
) -> View {
    let m = &v.memory;
    let day = clock::day_of(m.updated_at_ms);
    let date = s().axis_date(day, day.0.year() != clock::today().0.year());
    let time = format_time_hm(m.updated_at_ms);
    let mut heading = label(v.operation);
    let policy_only =
        v.operation == Operation::Revise && older.is_some_and(|o| o.memory.text == m.text);
    if policy_only {
        heading = copy("Settings changed", "修改使用设置");
    }
    let title = if current {
        format!("{} · {heading}", copy("Current", "当前"))
    } else {
        heading.to_owned()
    };
    let tint = if current {
        color::accent_ink()
    } else {
        color::muted()
    };
    let mut content = view()
        .flex_1()
        .min_w(px(0.))
        .gap_1()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_1()
                .child(
                    text(title)
                        .typo(Type::Subhead)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tint),
                )
                .child(
                    text(format!("{date}  {time}"))
                        .typo(Type::Caption)
                        .tabular_nums()
                        .text_color(color::muted()),
                ),
        )
        .child(snapshot(m, older, current));
    let scope = studio::memory_scope(m);
    if let Some(prev) = older
        .map(|o| studio::memory_scope(&o.memory))
        .filter(|prev| prev != &scope)
    {
        content = content.child(
            text(format!("{prev} → {scope}"))
                .typo(Type::Subhead)
                .text_color(color::accent_ink()),
        );
    } else if m.thread.is_some() || m.preference || m.through.is_some() || m.rule.is_some() {
        content = content.child(text(scope).typo(Type::Caption).text_color(color::muted()));
    }
    if m.valid_from != day {
        content = content.child(
            text(format!(
                "{} {}",
                copy("Effective from", "生效日期"),
                s().axis_date(m.valid_from, true)
            ))
            .typo(Type::Caption)
            .text_color(color::muted()),
        );
    }
    if !current && v.operation != Operation::Revoke {
        content = content.child(
            view().items_start().child(
                crate::ui::compact::row(move || confirm(page, Some(v.clone())))
                    .disabled(move || page.locked())
                    .min_h(px(48.))
                    .child(
                        text(copy("Restore version", "恢复此版本"))
                            .typo(Type::Callout)
                            .text_color(color::accent_ink()),
                    ),
            ),
        );
    }
    if !last {
        content = content.pb_4();
    }
    let rail = view()
        .items_center()
        .child(
            view()
                .w(px(1.))
                .h(px(6.))
                .style_when(move || !first, |v| v.bg(color::line())),
        )
        .child(view().size(px(8.)).rounded_full().bg(tint))
        .child(
            view()
                .w(px(1.))
                .flex_1()
                .style_when(move || !last, |v| v.bg(color::line())),
        );
    view().flex_row().gap_3().child(rail).child(content)
}

// Unicode word boundaries keep a number, an English word or an emoji intact.
// Compare adjacent snapshots only, including when looking up a single day.
fn change<'a>(old: &'a str, new: &'a str) -> (&'a str, &'a str, &'a str, &'a str) {
    use unicode_segmentation::UnicodeSegmentation;
    let prefix: usize = old
        .split_word_bounds()
        .zip(new.split_word_bounds())
        .take_while(|(a, b)| a == b)
        .map(|(w, _)| w.len())
        .sum();
    let suffix: usize = old[prefix..]
        .split_word_bounds()
        .rev()
        .zip(new[prefix..].split_word_bounds().rev())
        .take_while(|(a, b)| a == b)
        .map(|(w, _)| w.len())
        .sum();
    (
        &new[..prefix],
        &old[prefix..old.len() - suffix],
        &new[prefix..new.len() - suffix],
        &new[new.len() - suffix..],
    )
}

fn snapshot(m: &Memory, previous: Option<&Version>, current: bool) -> View {
    let tone = if current { color::ink() } else { color::body() };
    let plain = || view().child(text(m.text.clone()).typo(Type::Body).text_color(tone));
    let Some(old) = previous.filter(|v| v.memory.text != m.text) else {
        return plain();
    };
    let (prefix, removed, added, suffix) = change(&old.memory.text, &m.text);
    if added.is_empty() {
        return plain().gap_1().child(
            text(format!(
                "{} {}",
                copy("Removed:", "已移除："),
                removed.trim()
            ))
            .typo(Type::Subhead)
            .text_color(color::accent_ink()),
        );
    }
    view().child(
        text(prefix.to_owned())
            .typo(Type::Body)
            .text_color(tone)
            .child(
                text(added.to_owned())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color::accent_ink()),
            )
            .child(text(suffix.to_owned())),
    )
}

#[cfg(test)]
mod tests {
    use super::change;
    #[test]
    fn highlights_whole_words_amounts_and_emoji() {
        assert_eq!(
            change("每日走 2000 步", "每日走 3000 步"),
            ("每日走 ", "2000", "3000", " 步")
        );
        assert_eq!(
            change("Tea with sugar", "Tea without sugar"),
            ("Tea ", "with", "without", " sugar")
        );
        assert_eq!(change("喝冰美式", "喝美式"), ("喝", "冰", "", "美式"));
        assert_eq!(change("Walk 👨‍👧", "Walk 👨‍👦"), ("Walk ", "👨‍👧", "👨‍👦", ""));
    }
}
