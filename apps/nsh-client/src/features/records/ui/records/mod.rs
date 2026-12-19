//! Native recovery for an exact Records date outside the extension
//! provider’s authorized window. The main timeline lives in its provider.

#[cfg(test)]
mod tests;
mod timeline;

use nsh_core::prelude::*;

use crate::{
    features::{
        finance::ui::transactions::transaction_row,
        records::record_projection::{DayHeader, DayRecords, Entry, Filter, day_index},
    },
    i18n::{format, s},
    infrastructure::clock,
    shell::components::rows::{divider, leading_width, meal_row, text_inset, weight_row},
    ui::{Btn, Icon, IconBtn, Size, Type, Typo, color, feedback::empty_state, space},
};
use navi_health::{meal::Day, weight::records::Weight};

/// The same native timeline, explicitly focused on a semantic Records day.
/// Keep the selected Records extension intact; Back returns to the invoking
/// detail page, and All days returns to the user's chosen Records tab.
pub fn records_day_page(
    day: Day,
    kind: crate::shell::nav::RecordsFocus,
) -> nsh_core::element::NavPage {
    use crate::shell::components::parts::{status_bar, top_bar};
    let focus = signal(Some(day));
    let selected = match kind {
        crate::shell::nav::RecordsFocus::All => Filter::All,
        crate::shell::nav::RecordsFocus::Transactions => Filter::Transactions,
        crate::shell::nav::RecordsFocus::Meal => Filter::Meal,
        crate::shell::nav::RecordsFocus::Body => Filter::Body,
        crate::shell::nav::RecordsFocus::Weight => Filter::Weight,
        crate::shell::nav::RecordsFocus::Garmin => Filter::Garmin,
        crate::shell::nav::RecordsFocus::Event => Filter::Event,
    };
    let filter = signal(selected);
    let days = computed(day_index);
    let timeline =
        computed(move || days.with(|days| timeline::project(days, selected, focus.get())));
    nsh_base::nav_page()
        .title(|| s().records)
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            crate::ui::surface::viewport()
                .child(top_bar(|| s().records.into(), crate::shell::nav::pop, None))
                .child(view().px(px(space::GUTTER)).py_2().child(focus_bar(
                    focus,
                    filter,
                    days,
                    crate::shell::nav::all_records,
                )))
                .child(
                    scroll().flex_1().test_id("native-records-day").child(
                        view()
                            .gap_4()
                            .pb(move || px(safe_area().bottom.0 + 24.0))
                            .child(
                                when(
                                    move || timeline.with(Vec::is_empty),
                                    || {
                                        view()
                                            .px(px(space::GUTTER))
                                            .child(empty_state(Icon::List, || s().empty_day.into()))
                                    },
                                )
                                .otherwise(move || timeline::list(timeline)),
                            ),
                    ),
                ),
        )
}

/// Over a focused day: its short date, steps to the days matching `filter`
/// before and after it, and All days back to the whole list.
fn focus_bar(
    focus: Signal<Option<Day>>,
    filter: Signal<Filter>,
    days: Memo<Vec<DayRecords>>,
    all_days: impl Fn() + 'static,
) -> impl IntoElement {
    // A calendar selection need not have records. Step to the adjacent
    // recorded day in the chosen filter relative to that date, not an
    // implicit replacement of the date itself.
    let step = move |earlier: bool| {
        let day = focus.get()?;
        let active_filter = filter.get();
        days.with(|d| {
            if earlier {
                d.iter().find(|r| r.day < day && r.matches(active_filter))
            } else {
                d.iter()
                    .rev()
                    .find(|r| r.day > day && r.matches(active_filter))
            }
            .map(|record| record.day)
        })
    };
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            IconBtn::new(Icon::ChevronLeft, || s().previous_day.into())
                .on_press(move || {
                    if let Some(day) = untracked(|| step(true)) {
                        crate::ui::haptics::selection();
                        focus.set(Some(day));
                    }
                })
                .disabled(move || step(true).is_none()),
        )
        .child(
            text(move || focus.get().map(|d| s().short_date(d)).unwrap_or_default())
                .typo(Type::Headline)
                .text_color(color::ink())
                .text_center()
                .number_of_lines(1)
                .flex_1(),
        )
        .child(
            IconBtn::new(Icon::ChevronRight, || s().next_day.into())
                .on_press(move || {
                    if let Some(day) = untracked(|| step(false)) {
                        crate::ui::haptics::selection();
                        focus.set(Some(day));
                    }
                })
                .disabled(move || step(false).is_none()),
        )
        .child(
            Btn::tonal()
                .size(Size::Small)
                .label(|| s().all_days.into())
                .on_press(all_days),
        )
}

fn day_header(records: &DayHeader) -> impl IntoElement + use<> {
    let today = untracked(clock::today);
    let title = match today.days_since(records.day) {
        0 => s().today.to_owned(),
        1 => s().yesterday.to_owned(),
        _ => s().long_date(records.day),
    };
    let kcal = records
        .kcal
        .map(|kcal| format!("{} {}", format::kcal(kcal), s().kcal));
    let mut parts: Vec<String> = Vec::new();
    if let Some(amount) = records.spending {
        parts.push(format!(
            "{} {}",
            s().spending,
            crate::features::finance::ui::currency::format(
                amount,
                navi_finance::currency::Currency::CNY
            )
        ));
    }
    if let Some(kcal) = kcal {
        parts.push(kcal);
    }
    for (currency, amount) in &records.foreign_spending {
        parts.push(format!(
            "{} {}",
            s().spending,
            crate::features::finance::ui::currency::format(*amount, *currency)
        ));
    }
    // V5: each day heads its records with a glass band.
    crate::ui::material::card_face(view().px(px(space::GUTTER)).py_2())
        .test_id(&format!("records-day-{}", records.day))
        .gap_1()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .min_h(px(30.0))
                .style_when(|| font_scale() > 1.2, |s| s.flex_col().items_start())
                .child(
                    text(title)
                        .typo(Type::Headline)
                        .text_color(color::ink())
                        .min_w(px(0.0))
                        .flex_1()
                        .style_when(
                            || font_scale() > 1.2,
                            |s| s.flex_grow(0.0).basis(auto()).w_full(),
                        )
                        .role(AccessibilityRole::Header),
                ),
        )
        .child((!parts.is_empty()).then(|| {
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .style_when(|| font_scale() > 1.2, |s| s.flex_col().items_stretch())
                .children(parts.into_iter().enumerate().map(|(idx, part)| {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .min_w(px(0.0))
                        .max_w(relative(1.0))
                        .style_when(|| font_scale() > 1.2, |s| s.w_full())
                        .child((idx > 0).then(|| {
                            text("·")
                                .style_when(|| font_scale() > 1.2, |s| s.hidden())
                                .typo(Type::Subhead)
                                .text_color(color::faint())
                                .accessibility_elements_hidden(true)
                        }))
                        .child(
                            text(part)
                                .typo(Type::Subhead)
                                .tabular_nums()
                                .min_w(px(0.0))
                                .style_when(|| font_scale() > 1.2, |s| s.flex_1())
                                .text_color(color::muted()),
                        )
                }))
        }))
}
