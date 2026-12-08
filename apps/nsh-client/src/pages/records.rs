//! Native recovery for an exact Records date outside the extension
//! provider’s authorized window. The main timeline lives in its provider.

#[path = "records_data.rs"]
mod data;
#[path = "records_timeline.rs"]
mod timeline;
use data::group;
use std::{collections::BTreeMap, rc::Rc};

use navi_finance::{journal::Transaction, money};
use navi_health::wearable::WearableDay;
use nsh_core::prelude::*;

use super::{
    finance::transaction_row,
    rows::{divider, leading_width, meal_row, text_inset, weight_row},
};
use crate::{
    data::{clock, finance, meals, wearable, weights},
    domain::{
        format,
        meal::{Day, Meal},
        weight::Weight,
    },
    i18n::s,
    ui::{Btn, Icon, IconBtn, Size, Type, Typo, color, feedback::empty_state, space},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Transactions,
    Meal,
    Body,
    Weight,
    Garmin,
    Event,
}

/// One row of a day.
#[derive(Clone, PartialEq)]
enum Entry {
    Meal(Rc<Meal>),
    Transaction(Rc<Transaction>),
    #[cfg(feature = "extensions")]
    Event(Rc<crate::data::extensions::EventRecord>),
}

impl Filter {
    fn accepts(self, entry: &Entry) -> bool {
        match (self, entry) {
            (Self::All, _)
            | (Self::Transactions, Entry::Transaction(_))
            | (Self::Meal, Entry::Meal(_)) => true,
            #[cfg(feature = "extensions")]
            (Self::Event, Entry::Event(_)) => true,
            _ => false,
        }
    }
    fn includes_weight(self) -> bool {
        matches!(self, Self::All | Self::Body | Self::Weight)
    }
    fn includes_garmin(self) -> bool {
        matches!(self, Self::All | Self::Body | Self::Garmin)
    }
}

/// A day with entries, newest entry first.
#[derive(Clone, PartialEq)]
struct DayRecords {
    day: Day,
    kcal: f64,
    meals: usize,
    weight: Option<Weight>,
    garmin: Option<WearableDay>,
    spending: Option<money::Minor>,
    foreign_spending: Vec<(navi_finance::currency::Currency, i64)>,
    entries: Vec<Entry>,
}

/// Only the totals and actions visible in this filter.
#[derive(Clone, PartialEq)]
struct DayHeader {
    day: Day,
    kcal: Option<f64>,
    spending: Option<money::Minor>,
    foreign_spending: Vec<(navi_finance::currency::Currency, i64)>,
}

impl DayRecords {
    fn empty(day: Day) -> Self {
        Self {
            day,
            kcal: 0.0,
            meals: 0,
            weight: None,
            garmin: None,
            spending: None,
            foreign_spending: Vec::new(),
            entries: Vec::new(),
        }
    }

    fn matches(&self, filter: Filter) -> bool {
        self.entries.iter().any(|e| filter.accepts(e))
            || filter.includes_weight() && self.weight.is_some()
            || filter.includes_garmin() && self.garmin.is_some()
    }

    fn header(&self, filter: Filter) -> DayHeader {
        DayHeader {
            day: self.day,
            kcal: (matches!(filter, Filter::All | Filter::Meal) && self.meals > 0)
                .then_some(self.kcal),
            spending: matches!(filter, Filter::All | Filter::Transactions)
                .then_some(self.spending)
                .flatten(),
            foreign_spending: if matches!(filter, Filter::All | Filter::Transactions) {
                self.foreign_spending.clone()
            } else {
                Vec::new()
            },
        }
    }
}

/// Whether the timeline has any confirmed data, across enabled record kinds.
pub(super) fn has_records() -> bool {
    #[cfg(feature = "extensions")]
    let has_events = !crate::data::extensions::events().is_empty();
    #[cfg(not(feature = "extensions"))]
    let has_events = false;
    !meals::all().is_empty()
        || !weights::all().is_empty()
        || !finance::transactions_snapshot().is_empty()
        || wearable::all()
            .iter()
            .any(|(_, summary)| !summary.is_empty())
        || has_events
}

fn day_index() -> Vec<DayRecords> {
    let grouped = group(
        meals::all(),
        weights::all(),
        wearable::all(),
        finance::transactions(),
        &clock::zone(),
    );
    #[cfg(feature = "extensions")]
    let grouped = data::merge_events(grouped, crate::data::extensions::events(), &clock::zone());
    grouped
}

/// The same native timeline, explicitly focused on a semantic Records day.
/// Keep the selected Records extension intact; Back returns to the invoking
/// detail page, and All days returns to the user's chosen Records tab.
#[cfg(feature = "extensions")]
pub fn records_day_page(day: Day, kind: crate::nav::RecordsFocus) -> nsh_core::element::NavPage {
    use super::parts::{status_bar, top_bar};
    let focus = signal(Some(day));
    let selected = match kind {
        crate::nav::RecordsFocus::All => Filter::All,
        crate::nav::RecordsFocus::Transactions => Filter::Transactions,
        crate::nav::RecordsFocus::Meal => Filter::Meal,
        crate::nav::RecordsFocus::Body => Filter::Body,
        crate::nav::RecordsFocus::Weight => Filter::Weight,
        crate::nav::RecordsFocus::Garmin => Filter::Garmin,
        crate::nav::RecordsFocus::Event => Filter::Event,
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
                .child(top_bar(|| s().records.into(), crate::nav::pop, None))
                .child(view().px(px(space::GUTTER)).py_2().child(focus_bar(
                    focus,
                    filter,
                    days,
                    || {
                        crate::nav::truncate(0);
                        crate::nav::select(crate::nav::Tab::Records);
                    },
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

/// Focus the selected Records provider at an exact date, or its narrow native recovery page.
pub(super) fn jump_to_day(day: Day, filter: crate::nav::RecordsFocus) {
    use crate::nav::{self, Tab};
    nav::truncate(0);
    nav::select(Tab::Records);
    nav::open_records_day(day, filter);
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
                        focus.set(Some(day));
                    }
                })
                .disabled(move || step(true).is_none()),
        )
        .child(
            text(move || focus.get().map(|d| s().short_date(d)).unwrap_or_default())
                .typo(Type::Headline)
                .text_color(color::INK)
                .text_center()
                .number_of_lines(1)
                .flex_1(),
        )
        .child(
            IconBtn::new(Icon::ChevronRight, || s().next_day.into())
                .on_press(move || {
                    if let Some(day) = untracked(|| step(false)) {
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
            crate::ui::currency::format(amount, navi_finance::currency::Currency::CNY)
        ));
    }
    if let Some(kcal) = kcal {
        parts.push(kcal);
    }
    for (currency, amount) in &records.foreign_spending {
        parts.push(format!(
            "{} {}",
            s().spending,
            crate::ui::currency::format(*amount, *currency)
        ));
    }
    // V5: each day heads its records with a glass band.
    crate::ui::material::glass_card_face(view().px(px(space::GUTTER)).py_2())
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
                        .text_color(color::INK)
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
                                .text_color(color::FAINT)
                                .accessibility_elements_hidden(true)
                        }))
                        .child(
                            text(part)
                                .typo(Type::Subhead)
                                .tabular_nums()
                                .min_w(px(0.0))
                                .style_when(|| font_scale() > 1.2, |s| s.flex_1())
                                .text_color(color::MUTED),
                        )
                }))
        }))
}
