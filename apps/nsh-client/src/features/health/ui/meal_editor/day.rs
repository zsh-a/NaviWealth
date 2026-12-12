//! The day a meal counts toward: a chip and a confirmed calendar choice.

use nsh_base::button;
use nsh_core::prelude::*;

use super::draft::Draft;
use crate::{
    i18n::s,
    infrastructure::clock,
    ui::{Icon, Type, Typo, color, icon},
};

/// The day the meal counts toward, as a chip that opens the date picker.
pub fn day_chip(draft: Draft) -> impl IntoElement {
    view().flex_row().child(
        button()
            .on_press(move || draft.choosing_day.set(true))
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .h(px(36.0))
            .pl(px(12.0))
            .pr(px(10.0))
            .rounded_full()
            .hit_slop(EdgeInsets {
                top: px(6.0),
                bottom: px(6.0),
                left: px(2.0),
                right: px(2.0),
            })
            .bg(color::surface_2())
            .active(|s| s.bg(color::sunken()))
            .accessibility_label(move || {
                Some(format!("{}, {}", s().meal_day, s().long_date(draft.day.get())).into())
            })
            .child(icon(Icon::Calendar, 16.0, color::muted()))
            .child(
                text(move || s().day_title(draft.day.get(), clock::today()))
                    .typo(Type::Subhead)
                    .font_weight(FontWeight::SEMIBOLD)
                    .tabular_nums()
                    .text_color(color::body()),
            )
            .child(icon(Icon::ChevronDown, 16.0, color::muted())),
    )
}

/// A date choice stays local until confirmed; saving the meal is separate.
pub fn day_sheet(draft: Draft) -> impl IntoElement {
    use crate::ui::date_picker::{Limits, Picker, sheet};
    // This content can outlive a closed sheet, so start from the draft on open.
    let today = clock::today();
    let state = Picker::new(Some(draft.day.get_untracked()), today);
    effect(move || {
        if draft.choosing_day.get() {
            state.reset(Some(draft.day.get_untracked()), clock::today());
        }
    });
    // The calendar turns months on its own, so mark every logged day so far.
    let marks = computed(move || {
        let today = clock::today();
        crate::features::health::meals::record_days(
            navi_health::meal::Day(jiff::civil::date(1970, 1, 1)),
            today,
        )
        .collect::<std::collections::BTreeSet<_>>()
    });
    sheet(
        draft.choosing_day,
        || s().meal_day.into(),
        state,
        Limits {
            no_future: true,
            quick: true,
            ..Default::default()
        },
        Some(marks),
        move |day| {
            if draft.day.get_untracked() != day {
                draft.day.set(day);
                draft.dirty.set(true);
            }
        },
    )
}
