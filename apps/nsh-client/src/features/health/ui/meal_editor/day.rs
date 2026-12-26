//! The day a meal counts toward: a row and a confirmed calendar choice.

use nsh_core::prelude::*;

use super::draft::Draft;
use crate::{i18n::s, infrastructure::clock};

pub fn day_row(draft: Draft) -> impl IntoElement {
    crate::ui::field::picker_row(
        || s().meal_day,
        move || s().day_title(draft.day.get(), clock::today()),
        move || draft.choosing_day.set(true),
    )
    .accessibility_label(move || {
        Some(format!("{}, {}", s().meal_day, s().long_date(draft.day.get())).into())
    })
}

/// A date choice stays local until confirmed; saving the meal is separate.
pub fn day_sheet(draft: Draft) -> impl IntoElement {
    use crate::ui::date_picker::{Limits, Picker, sheet};
    let state = Picker::draft(
        move || draft.choosing_day.get(),
        move || Some(draft.day.get()),
    );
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
            }
        },
    )
}
