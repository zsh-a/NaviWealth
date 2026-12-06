//! Select a local date in Records. Dots describe actual records; an empty
//! day is still a valid destination. Only confirmation navigates.

use std::collections::BTreeSet;

use nsh_core::prelude::*;

use super::home::Sheets;
use crate::{
    data::{clock, finance, garmin, meals, weights},
    i18n::s,
    ui::date_picker::{Limits, Picker, month_days, sheet},
};

pub fn jump_sheet(sheets: Sheets) -> impl IntoElement {
    let today = clock::today();
    let state = Picker::new(Some(today), today);
    effect(move || {
        if sheets.jump.get() {
            let today = untracked(clock::today);
            state.reset(Some(today), today);
        }
    });
    // Browsing a month requests its uncovered Garmin dates, never future days.
    effect(move || {
        if !sheets.jump.get() || !garmin::connected() {
            return;
        }
        let first = state.month.get();
        let last = crate::domain::meal::Day(first.0.last_of_month()).min(clock::today());
        if first <= last && !garmin::is_range_covered(first, last) {
            garmin::request_range(first, last, false);
        }
    });
    let marks = computed(move || {
        let transactions = finance::transactions();
        #[cfg(feature = "extensions")]
        let event_days: BTreeSet<_> = crate::data::extensions::events()
            .into_iter()
            .map(|event| event.day)
            .collect();
        let today = clock::today();
        month_days(state.month.get())
            .filter(|&day| day <= today)
            .filter(|&day| {
                #[cfg(feature = "extensions")]
                if event_days.contains(&day) {
                    return true;
                }
                meals::summary(day).meals > 0
                    || weights::on(day).is_some()
                    || garmin::on(day).is_some_and(|summary| !summary.is_empty())
                    || transactions.iter().any(|txn| txn.at.date() == day.0)
            })
            .collect::<BTreeSet<_>>()
    });
    sheet(
        sheets.jump,
        || s().go_to_day.into(),
        state,
        Limits {
            no_future: true,
            quick: true,
            ..Default::default()
        },
        Some(marks),
        move |day| super::records::jump_to_day(sheets, day, crate::nav::RecordsFocus::All),
    )
}
