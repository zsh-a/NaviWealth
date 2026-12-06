//! Go to a day in Records: a month calendar in a sheet, stepping back
//! through earlier months. Days with records are pressable; choosing one
//! closes the sheet and scrolls Records to that day.

use std::rc::Rc;

use nsh_core::prelude::*;

use super::{
    home::Sheets,
    review_calendar::{calendar, legend_for, month_days},
};
use crate::{
    data::{clock, finance, garmin, meals, settings, weights},
    domain::review::{self, Period},
    i18n::{catalog::copy, s},
    ui::{Btn, Icon, IconBtn, Size, Type, Typo, color, sheet::sheet_header},
};

/// The sheet's content; `sheets.jump` opens it.
pub fn jump_sheet(sheets: Sheets) -> impl IntoElement {
    // Months back from the current one.
    let back = signal(0_i32);
    let days = computed(move || {
        review::period_days_starting(Period::Month, clock::today(), back.get(), s().week_start())
    });
    // Stepping back in the jump calendar pulls uncovered Garmin months on demand.
    effect(move || {
        if !sheets.jump.get() || !garmin::connected() {
            return;
        }
        let span = days.get();
        if let (Some(&first), Some(&last)) = (span.first(), span.last())
            && !garmin::is_range_covered(first, last)
        {
            garmin::request_range(first, last, false);
        }
    });
    view()
        .gap_4()
        .child(sheet_header(
            || s().go_to_day.into(),
            None,
            || s().close.into(),
            move || sheets.jump.set(false),
        ))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    IconBtn::new(Icon::ChevronLeft, || s().previous_month.into())
                        .on_press(move || back.update(|b| *b += 1)),
                )
                .child(
                    text(move || days.with(|d| s().month_name(d[0])))
                        .flex_1()
                        .text_center()
                        .typo(Type::Headline)
                        .tabular_nums()
                        .text_color(color::INK),
                )
                .child(when(
                    move || back.get() > 0,
                    move || {
                        Btn::ghost()
                            .size(Size::Small)
                            .label(|| copy("Today", "今天").into())
                            .on_press(move || back.set(0))
                    },
                ))
                .child(
                    IconBtn::new(Icon::ChevronRight, || s().next_month.into())
                        .on_press(move || back.update(|b| *b = (*b - 1).max(0)))
                        .disabled(move || back.get() == 0),
                ),
        )
        .child(dynamic(move || {
            let days = days.get();
            let kcal: Vec<Option<f64>> = days
                .iter()
                .map(|&d| {
                    let summary = meals::summary(d);
                    (summary.meals > 0).then_some(summary.total.kcal)
                })
                .collect();
            let weighed: Vec<bool> = days.iter().map(|&d| weights::on(d).is_some()).collect();
            let transactions = finance::transactions();
            let mut cells = month_days(&days, &kcal, &weighed);
            #[cfg(feature = "extensions")]
            let event_days: std::collections::BTreeSet<_> = crate::data::extensions::events()
                .into_iter()
                .map(|e| e.day)
                .collect();
            for cell in &mut cells {
                cell.has_transactions = transactions.iter().any(|t| t.at.date() == cell.day.0);
                cell.has_garmin = garmin::on(cell.day).is_some_and(|g| !g.is_empty());
                #[cfg(feature = "extensions")]
                {
                    cell.has_events = event_days.contains(&cell.day);
                }
            }
            let has_body = weighed.iter().any(|w| *w) || cells.iter().any(|c| c.has_garmin);
            let has_money = cells.iter().any(|c| c.has_transactions);
            let has_events = cells.iter().any(|c| c.has_events);
            let (goal, start) = (settings::goal(), s().week_start());
            untracked(move || {
                let pick = Rc::new(move |day| {
                    sheets.jump.set(false);
                    sheets.jump_to.set(Some(day));
                });
                view()
                    .gap_3()
                    .child(calendar(cells, goal, start, Some(pick)))
                    .child(legend_for(goal.is_some(), has_body, has_money, has_events))
            })
        }))
}
