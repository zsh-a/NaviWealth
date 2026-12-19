//! A single-line note on its own day, shared by Review and capture receipts.
use crate::{
    features::review::notes,
    i18n::s,
    ui::{
        Btn, Type, Typo, color,
        field::{note, text_input},
    },
};
use navi_health::meal::Day;
use nsh_core::prelude::*;
use std::collections::BTreeMap;

/// Retain failed writes while navigating within the app, including a failed removal.
#[derive(Clone, Default, PartialEq)]
struct Unsaved(BTreeMap<Day, String>);

pub(crate) fn input(day: Day) -> impl IntoElement {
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
        let saved = notes::set(day, line);
        if saved {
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
        saved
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
                    .text_color(color::muted())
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
                    .on_save(move || save(&value.get_untracked()))
            },
        ))
}

/// The same autosaving native note input, pinned to the selected date.
/// No extension can write through this route; only owner edits do.
pub fn note_day_page(day: Day) -> nsh_core::element::NavPage {
    use crate::{
        shell::components::parts::{status_bar, top_bar},
        ui::theme::space,
    };
    nsh_base::nav_page()
        .title(|| s().review_note)
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            crate::ui::surface::viewport()
                .child(top_bar(
                    || s().review_note.into(),
                    crate::shell::nav::pop,
                    None,
                ))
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
                                    .text_color(color::muted()),
                            )
                            .child(input(day)),
                    ),
                ),
        )
}
