//! The day a meal counts toward: a chip on the review page, and the last
//! four weeks in a sheet for logging late.

use nsh_base::button;
use nsh_core::prelude::*;

use super::draft::Draft;
use crate::{
    data::clock,
    i18n::s,
    pages::today::day_strip,
    ui::{Icon, Type, Typo, color, icon},
};

/// The day the meal counts toward, as a chip: Today unless the owner is
/// logging late, which opens the four-week strip.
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
            .bg(color::SURFACE_2)
            .active(|s| s.bg(color::SUNKEN))
            .accessibility_label(move || {
                Some(format!("{}, {}", s().meal_day, s().long_date(draft.day.get())).into())
            })
            .child(icon(Icon::Calendar, 16.0, color::MUTED))
            .child(
                text(move || s().day_title(draft.day.get(), clock::today()))
                    .typo(Type::Subhead)
                    .font_weight(FontWeight::SEMIBOLD)
                    .tabular_nums()
                    .text_color(color::BODY),
            )
            .child(icon(Icon::ChevronDown, 16.0, color::MUTED)),
    )
}

/// The last four weeks, with an optional full calendar for earlier dates.
pub fn day_sheet(draft: Draft) -> impl IntoElement {
    let calendar_mode = signal(false);
    let offset = signal(untracked(|| draft.day.get().days_since(clock::today())));
    let iso_day = signal(untracked(|| draft.day.get().0.to_string()));
    effect(move || {
        let day = clock::today().plus_days(offset.get());
        if untracked(|| draft.day.get()) != day {
            draft.day.set(day);
            draft.dirty.set(true);
            draft.choosing_day.set(false);
        }
    });
    view()
        .gap_4()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(|| s().meal_day)
                        .typo(Type::Title)
                        .text_color(color::INK)
                        .role(AccessibilityRole::Header),
                )
                .child(
                    crate::ui::Btn::ghost()
                        .size(crate::ui::Size::Small)
                        .label(move || {
                            if calendar_mode.get() {
                                crate::i18n::statement_import::copy("Recent 4 weeks", "最近 4 周")
                            } else {
                                crate::i18n::statement_import::copy("Calendar", "完整日历")
                            }
                            .into()
                        })
                        .on_press(move || calendar_mode.update(|v| *v = !*v)),
                ),
        )
        .child(dynamic(move || {
            if calendar_mode.get() {
                crate::pages::finance::date_picker_through(
                    iso_day,
                    Some(clock::today()),
                    move || {
                        if let Ok(date) = iso_day.get_untracked().parse::<jiff::civil::Date>() {
                            draft.day.set(crate::domain::meal::Day(date));
                            draft.dirty.set(true);
                        }
                        draft.choosing_day.set(false);
                    },
                )
                .into_element()
            } else {
                day_strip(offset).into_element()
            }
        }))
}
