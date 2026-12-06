//! A single-line note on its own day, shared by Review and capture receipts.
use crate::{
    data::notes,
    domain::meal::Day,
    i18n::{catalog::copy, s},
    pages::rows::PRESS_BLEED,
    ui::{
        Btn, Icon, Size, Type, Typo, color,
        field::{note, text_input},
        icon, radius,
        surface::{hairline, row_button, section},
    },
};
use nsh_core::prelude::*;
use std::collections::BTreeMap;

/// Retain failed writes while navigating within the app, including a failed removal.
#[derive(Clone, Default, PartialEq)]
struct Unsaved(BTreeMap<Day, String>);

pub fn note_editor(days: Memo<Vec<Day>>) -> impl IntoElement {
    let picked = signal(None::<Day>);
    dynamic(move || {
        let (first, last) = days.with(|d| (d[0], d[d.len() - 1]));
        let selected = picked.get();
        untracked(move || {
            let default_day = last.min(crate::data::clock::today()).max(first);
            let fallback_day = global::<Unsaved>()
                .with(|v| v.0.range(first..=last).next_back().map(|(d, _)| *d))
                .or_else(|| notes::between(first, last).last().map(|(d, _)| *d))
                .unwrap_or(default_day);
            let day = selected
                .filter(|d| *d >= first && *d <= last)
                .unwrap_or(fallback_day);
            let editing_earlier =
                selected.is_some_and(|d| d >= first && d <= last && d != fallback_day);
            section()
                .gap_3()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text(|| s().review_note)
                                .typo(Type::Headline)
                                .text_color(color::INK)
                                .role(AccessibilityRole::Header),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    text(move || s().long_date(day))
                                        .typo(Type::Caption)
                                        .tabular_nums()
                                        .text_color(if editing_earlier {
                                            color::ACCENT_INK
                                        } else {
                                            color::MUTED
                                        }),
                                )
                                .child(editing_earlier.then(move || {
                                    Btn::ghost()
                                        .size(Size::Small)
                                        .label(|| copy("Latest", "回到最新").into())
                                        .on_press(move || picked.set(None))
                                })),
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
                                row_button(move || picked.set(Some(d)))
                                    .mx(px(-PRESS_BLEED))
                                    .px(px(PRESS_BLEED))
                                    .py(px(8.0))
                                    .min_h(px(48.0))
                                    .rounded(px(radius::FIELD))
                                    .gap_2()
                                    .child(
                                        view()
                                            .flex_1()
                                            .min_w(px(0.0))
                                            .gap(px(2.0))
                                            .child(
                                                text(s().short_date(d))
                                                    .typo(Type::Caption)
                                                    .tabular_nums()
                                                    .text_color(color::MUTED),
                                            )
                                            .child(
                                                text(line)
                                                    .typo(Type::Subhead)
                                                    .text_color(color::BODY),
                                            ),
                                    )
                                    .child(icon(Icon::Pencil, 14.0, color::FAINT)),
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

/// The same autosaving native note input, pinned to the selected date.
/// No extension can write through this route; only owner edits do.
#[cfg(feature = "extensions")]
pub fn note_day_page(day: Day) -> nsh_core::element::NavPage {
    use super::parts::{status_bar, top_bar};
    use crate::ui::theme::space;
    nsh_base::nav_page()
        .title(|| s().review_note)
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(top_bar(|| s().review_note.into(), crate::nav::pop, None))
                .child(
                    scroll().flex_1().test_id("review-note-day").child(
                        view()
                            .px(px(space::GUTTER))
                            .py_3()
                            .gap_3()
                            .pb(move || px(safe_area().bottom.0 + 24.0))
                            .child(
                                text(move || s().long_date(day))
                                    .typo(Type::Subhead)
                                    .text_color(color::MUTED),
                            )
                            .child(input(day)),
                    ),
                ),
        )
}
