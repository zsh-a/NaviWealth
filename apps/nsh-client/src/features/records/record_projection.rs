//! Shared local record grouping and exact-day recovery projection.
use crate::{
    features::{
        finance::ledger as finance,
        health::{meals, wearable, weights},
    },
    infrastructure::clock,
};
use navi_finance::{currency::Currency, journal::Transaction, money};
use navi_health::{
    meal::{Day, Meal},
    wearable::WearableDay,
    weight::records::Weight,
};
use std::{collections::BTreeMap, rc::Rc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Filter {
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
pub(crate) enum Entry {
    Meal(Rc<Meal>),
    Transaction(Rc<Transaction>),
    Event(Rc<crate::extension_host::EventRecord>),
}

impl Filter {
    pub(crate) fn accepts(self, entry: &Entry) -> bool {
        matches!(
            (self, entry),
            (Self::All, _)
                | (Self::Transactions, Entry::Transaction(_))
                | (Self::Meal, Entry::Meal(_))
                | (Self::Event, Entry::Event(_))
        )
    }
    pub(crate) fn includes_weight(self) -> bool {
        matches!(self, Self::All | Self::Body | Self::Weight)
    }
    pub(crate) fn includes_garmin(self) -> bool {
        matches!(self, Self::All | Self::Body | Self::Garmin)
    }
}

/// A day with entries, newest entry first.
#[derive(Clone, PartialEq)]
pub(crate) struct DayRecords {
    pub(crate) day: Day,
    pub(crate) kcal: f64,
    pub(crate) meals: usize,
    pub(crate) weight: Option<Weight>,
    pub(crate) garmin: Option<WearableDay>,
    pub(crate) spending: Option<money::Minor>,
    pub(crate) foreign_spending: Vec<(navi_finance::currency::Currency, i64)>,
    pub(crate) entries: Vec<Entry>,
}

/// Only the totals and actions visible in this filter.
#[derive(Clone, PartialEq)]
pub(crate) struct DayHeader {
    pub(crate) day: Day,
    pub(crate) kcal: Option<f64>,
    pub(crate) spending: Option<money::Minor>,
    pub(crate) foreign_spending: Vec<(navi_finance::currency::Currency, i64)>,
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

    pub(crate) fn matches(&self, filter: Filter) -> bool {
        self.entries.iter().any(|e| filter.accepts(e))
            || filter.includes_weight() && self.weight.is_some()
            || filter.includes_garmin() && self.garmin.is_some()
    }

    pub(crate) fn header(&self, filter: Filter) -> DayHeader {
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
pub(crate) fn has_records() -> bool {
    if meals::has_any_data()
        || weights::has_any_data()
        || !finance::transactions_snapshot().is_empty()
        || wearable::has_any_data()
    {
        return true;
    }
    crate::extension_host::has_visible_events()
}

pub(crate) fn day_index() -> Vec<DayRecords> {
    let grouped = group(
        meals::all(),
        weights::all(),
        wearable::all(),
        finance::transactions(),
        &clock::zone(),
    );
    merge_events(grouped, crate::extension_host::events(), &clock::zone())
}

pub(crate) fn group(
    meals: Vec<Meal>,
    weights: Vec<Weight>,
    garmin: Vec<(Day, WearableDay)>,
    transactions: Vec<Transaction>,
    zone: &jiff::tz::TimeZone,
) -> Vec<DayRecords> {
    let mut days: BTreeMap<Day, DayRecords> = BTreeMap::new();
    fn at(days: &mut BTreeMap<Day, DayRecords>, day: Day) -> &mut DayRecords {
        days.entry(day).or_insert_with(|| DayRecords::empty(day))
    }
    for meal in meals {
        let d = at(&mut days, meal.day);
        d.kcal += meal.total().kcal;
        d.meals += 1;
        d.entries.push(Entry::Meal(Rc::new(meal)));
    }
    for weight in weights {
        at(&mut days, weight.day).weight = Some(weight);
    }
    for (day, summary) in garmin {
        if !summary.is_empty() {
            at(&mut days, day).garmin = Some(summary);
        }
    }
    let mut ledger_days = BTreeMap::<Day, Vec<Transaction>>::new();
    for transaction in transactions {
        ledger_days
            .entry(Day(transaction.at.date()))
            .or_default()
            .push(transaction);
    }
    for (day, rows) in ledger_days {
        let d = at(&mut days, day);
        for currency in Currency::ALL {
            let spend = navi_finance::review::spending_in(&rows, day.0, day.0, currency);
            if spend.records > 0 {
                if currency == Currency::CNY {
                    d.spending = Some(spend.total);
                } else {
                    d.foreign_spending.push((currency, spend.total));
                }
            }
        }
        d.entries
            .extend(rows.into_iter().map(Rc::new).map(Entry::Transaction));
    }
    days.into_values()
        .rev()
        .map(|mut d| {
            sort_entries(&mut d.entries, zone);
            d
        })
        .collect()
}

fn sort_entries(entries: &mut [Entry], zone: &jiff::tz::TimeZone) {
    entries.sort_by_key(|e| {
        std::cmp::Reverse(match e {
            Entry::Meal(m) => m.occurrence.time(|| local_time(m.logged_at_ms, zone)),
            Entry::Transaction(t) => (!t.time_unknown).then(|| t.at.time()),
            Entry::Event(e) => Some(local_time(e.at_ms, zone)),
        })
    });
}

pub(crate) fn merge_events(
    days: Vec<DayRecords>,
    events: Vec<crate::extension_host::EventRecord>,
    zone: &jiff::tz::TimeZone,
) -> Vec<DayRecords> {
    let mut days: BTreeMap<Day, DayRecords> = days.into_iter().map(|d| (d.day, d)).collect();
    for event in events {
        days.entry(event.day)
            .or_insert_with(|| DayRecords::empty(event.day))
            .entries
            .push(Entry::Event(Rc::new(event)));
    }
    days.into_values()
        .rev()
        .map(|mut day| {
            sort_entries(&mut day.entries, zone);
            day
        })
        .collect()
}

fn local_time(ms: i64, zone: &jiff::tz::TimeZone) -> jiff::civil::Time {
    jiff::Timestamp::from_millisecond(ms)
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
        .to_zoned_datetime(zone.clone())
        .time()
}
