//! A single-line note on its own day, shared by Review and capture receipts.
use crate::{
    data::notes,
    domain::meal::Day,
    i18n::s,
    ui::{
        Btn, Type, Typo, color,
        field::{note, text_input},
        surface::{hairline, section},
    },
};
use nsh_core::prelude::*;
use std::collections::BTreeMap;

/// Retain failed writes while navigating within the app, including a failed removal.
#[derive(Clone, Default, PartialEq)]
struct Unsaved(BTreeMap<Day, String>);

pub fn note_editor(days: Memo<Vec<Day>>) -> impl IntoElement {
    dynamic(move || {
        let (first, last) = days.with(|d| (d[0], d[d.len() - 1]));
        untracked(move || {
            let default_day = last.min(crate::data::clock::today()).max(first);
            let day = global::<Unsaved>()
                .with(|v| v.0.range(first..=last).next_back().map(|(d, _)| *d))
                .or_else(|| notes::between(first, last).last().map(|(d, _)| *d))
                .unwrap_or(default_day);
            section()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .items_baseline()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(|| s().review_note)
                                .typo(Type::Headline)
                                .text_color(color::INK)
                                .role(AccessibilityRole::Header),
                        )
                        .child(
                            text(move || s().long_date(day))
                                .typo(Type::Caption)
                                .tabular_nums()
                                .text_color(color::MUTED),
                        ),
                )
                .child(dynamic(move || {
                    let earlier: Vec<_> = notes::between(first, last)
                        .into_iter()
                        .filter(|(d, _)| *d != day)
                        .collect();
                    if earlier.is_empty() {
                        return view().into_element();
                    }
                    view()
                        .children(earlier.into_iter().enumerate().map(|(idx, (d, line))| {
                            view().child((idx > 0).then(|| hairline(0.0))).child(
                                view()
                                    .py(px(6.0))
                                    .gap(px(2.0))
                                    .child(
                                        text(s().short_date(d))
                                            .typo(Type::Caption)
                                            .tabular_nums()
                                            .text_color(color::MUTED),
                                    )
                                    .child(text(line).typo(Type::Subhead).text_color(color::BODY)),
                            )
                        }))
                        .into_element()
                }))
                .child(input(day))
        })
    })
}

pub(super) fn input(day: Day) -> impl IntoElement {
    let drafts = global::<Unsaved>();
    let value = signal(String::new());
    let failed = computed(move || drafts.with(|v| v.0.contains_key(&day)));
    effect(move || {
        let pending = drafts.with(|v| v.0.get(&day).cloned());
        let saved = notes::between(day, day)
            .pop()
            .map(|(_, s)| s)
            .unwrap_or_default();
        if let Some(pending) = pending {
            value.set(pending);
        } else if value.with_untracked(|v| v.trim() != saved) {
            value.set(saved);
        }
    });
    let save = move |line: &str| {
        if notes::set(day, line) {
            if failed.get_untracked() {
                drafts.update(|v| {
                    v.0.remove(&day);
                });
            }
        } else {
            drafts.update(|v| {
                v.0.insert(day, line.to_owned());
            });
        }
    };
    let count = computed(move || value.with(|v| v.chars().count()));
    view()
        .gap_2()
        .child(
            text_input(value)
                .label(|| s().review_note)
                .placeholder(|| s().review_note_hint)
                .max_length(notes::MAX_CHARS as u32)
                .on_change(move |raw: &str| {
                    let line = raw.replace(['\n', '\r'], " ");
                    value.set(line.clone());
                    save(&line);
                }),
        )
        .child(when(
            move || count.get() >= notes::MAX_CHARS - 20,
            move || {
                text(move || format!("{} / {}", count.get(), notes::MAX_CHARS))
                    .typo(Type::Caption)
                    .tabular_nums()
                    .text_right()
                    .text_color(color::MUTED)
            },
        ))
        .child(note(
            move || failed.get().then(|| s().error_transaction_storage.into()),
            || true,
        ))
        .child(when(
            move || failed.get(),
            move || {
                Btn::ghost()
                    .label(|| s().try_again.into())
                    .on_press(move || save(&value.get_untracked()))
            },
        ))
}
