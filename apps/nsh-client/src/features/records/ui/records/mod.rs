//! Native recovery for an exact Records date outside the extension
//! provider’s authorized window. The main timeline lives in its provider.

#[cfg(test)]
mod tests;
mod timeline;

use nsh_core::prelude::*;

use crate::{
    features::{
        finance::ui::transactions::transaction_row,
        records::record_projection::{ConfirmedRecords, DayHeader, DayRecords, Entry},
    },
    i18n::{format, s},
    infrastructure::clock,
    shell::components::rows::{TIME_COLUMN, divider, meal_row, text_inset, weight_row},
    ui::{Btn, Icon, IconBtn, Size, Type, Typo, color, feedback::empty_state, space},
};
use navi_health::{meal::Day, weight::records::Weight};

/// Back returns to the invoking detail; All days opens the selected provider.
pub fn records_day_page(
    day: Day,
    filter: navi_extensions::RecordFocus,
) -> nsh_core::element::NavPage {
    use crate::shell::components::parts::{status_bar, top_bar};
    let focus = signal(day);
    let records = computed(move || {
        ConfirmedRecords::capture(|kind| filter.kinds().contains(&kind))
            .on(focus.get(), &clock::zone())
    });
    let timeline = computed(move || records.with(timeline::project));
    nsh_base::nav_page()
        .title(|| s().records)
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            crate::ui::surface::viewport()
                .child(top_bar(|| s().records.into(), crate::shell::nav::pop, None))
                .child(view().px(px(space::GUTTER)).py_2().child(focus_bar(
                    focus,
                    records,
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

fn focus_bar(
    focus: Signal<Day>,
    records: Memo<DayRecords>,
    all_days: impl Fn() + 'static,
) -> impl IntoElement {
    let previous = move || records.with(|r| r.previous);
    let next = move || records.with(|r| r.next);
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            IconBtn::new(Icon::ChevronLeft, || s().previous_day.into())
                .on_press(move || {
                    if let Some(day) = untracked(previous) {
                        crate::ui::haptics::selection();
                        focus.set(day);
                    }
                })
                .disabled(move || previous().is_none()),
        )
        .child(
            text(move || s().short_date(focus.get()))
                .typo(Type::Headline)
                .text_color(color::ink())
                .text_center()
                .number_of_lines(1)
                .flex_1(),
        )
        .child(
            IconBtn::new(Icon::ChevronRight, || s().next_day.into())
                .on_press(move || {
                    if let Some(day) = untracked(next) {
                        crate::ui::haptics::selection();
                        focus.set(day);
                    }
                })
                .disabled(move || next().is_none()),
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
                        .max_w_full()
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
