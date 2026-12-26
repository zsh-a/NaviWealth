//! The signed timeline and native day inspector use the same committed
//! sources. Only the inspector can navigate outside a provider's read window.
use crate::{
    extension_host::storage::events::{self, VisibleEvents},
    features::{
        finance::ledger as finance,
        health::{meals, wearable, weights},
    },
};
use navi_extensions::RecordType;
use navi_finance::{currency::Currency, journal::Transaction, money};
use navi_health::{
    meal::{Day, Meal},
    wearable::WearableDay,
    weight::records::Weight,
};
use std::{rc::Rc, sync::Arc};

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

/// Capture only requested sources. Drafts have separate visibility and are
/// projected by the extension host, never by the saved-day inspector.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct ConfirmedRecords {
    pub transactions: Option<Arc<Vec<Transaction>>>,
    pub meals: Option<Arc<Vec<Meal>>>,
    pub weights: Option<Arc<Vec<Weight>>>,
    pub garmin: Option<wearable::Days>,
    pub events: Option<VisibleEvents>,
}

impl ConfirmedRecords {
    pub(crate) fn capture(include: impl Fn(RecordType) -> bool) -> Self {
        Self {
            transactions: include(RecordType::Transaction).then(finance::transactions_snapshot),
            meals: include(RecordType::Meal).then(meals::snapshot),
            weights: include(RecordType::Weight).then(weights::snapshot),
            garmin: include(RecordType::Garmin).then(wearable::snapshot),
            events: include(RecordType::Event).then(events::visible_snapshot),
        }
    }

    /// Materialize only the selected day. Navigation needs just the nearest
    /// earlier and later date, including when the selection itself is empty.
    pub(crate) fn on(&self, day: Day, zone: &jiff::tz::TimeZone) -> DayRecords {
        let mut result = DayRecords::empty(day);
        if let Some(rows) = &self.meals {
            for meal in rows.iter() {
                if result.select(meal.day) {
                    *result.header.kcal.get_or_insert(0.) += meal.total().kcal;
                    result.entries.push(Entry::Meal(Rc::new(meal.clone())));
                }
            }
        }
        if let Some(rows) = &self.weights {
            for row in rows.iter() {
                if result.select(row.day) {
                    result.weight = Some(*row);
                }
            }
        }
        if let Some(rows) = &self.garmin {
            for (&date, row) in rows.iter() {
                if !row.is_empty() && result.select(date) {
                    result.garmin = Some(row.clone());
                }
            }
        }
        if let Some(rows) = &self.transactions {
            let range = finance::transaction_range(rows, day.0, day.0);
            if let Some(row) = rows[..range.start].last() {
                result.select(Day(row.at.date()));
            }
            if let Some(row) = rows.get(range.end) {
                result.select(Day(row.at.date()));
            }
            let entries = &rows[range];
            for currency in Currency::ALL {
                let spend = navi_finance::review::spending_in(entries, day.0, day.0, currency);
                if spend.records > 0 {
                    if currency == Currency::CNY {
                        result.header.spending = Some(spend.total);
                    } else {
                        result.header.foreign_spending.push((currency, spend.total));
                    }
                }
            }
            result
                .entries
                .extend(entries.iter().cloned().map(Rc::new).map(Entry::Transaction));
        }
        if let Some(rows) = &self.events {
            for event in rows.iter() {
                if result.select(event.day) {
                    result.entries.push(Entry::Event(Rc::new(event.clone())));
                }
            }
        }
        sort_entries(&mut result.entries, zone);
        result
    }
}

/// One row of a day.
#[derive(Clone, PartialEq)]
pub(crate) enum Entry {
    Meal(Rc<Meal>),
    Transaction(Rc<Transaction>),
    Event(Rc<crate::extension_host::EventRecord>),
}

/// Only the totals and actions visible in this filter.
#[derive(Clone, PartialEq)]
pub(crate) struct DayHeader {
    pub(crate) day: Day,
    pub(crate) kcal: Option<f64>,
    pub(crate) spending: Option<money::Minor>,
    pub(crate) foreign_spending: Vec<(navi_finance::currency::Currency, i64)>,
}

#[derive(Clone, PartialEq)]
pub(crate) struct DayRecords {
    pub header: DayHeader,
    pub weight: Option<Weight>,
    pub garmin: Option<WearableDay>,
    pub entries: Vec<Entry>,
    pub previous: Option<Day>,
    pub next: Option<Day>,
}

impl DayRecords {
    fn empty(day: Day) -> Self {
        Self {
            header: DayHeader {
                day,
                kcal: None,
                spending: None,
                foreign_spending: Vec::new(),
            },
            weight: None,
            garmin: None,
            entries: Vec::new(),
            previous: None,
            next: None,
        }
    }

    fn select(&mut self, day: Day) -> bool {
        if day < self.header.day && self.previous.is_none_or(|d| d < day) {
            self.previous = Some(day);
        } else if day > self.header.day && self.next.is_none_or(|d| day < d) {
            self.next = Some(day);
        }
        day == self.header.day
    }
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

fn local_time(ms: i64, zone: &jiff::tz::TimeZone) -> jiff::civil::Time {
    jiff::Timestamp::from_millisecond(ms)
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
        .to_zoned_datetime(zone.clone())
        .time()
}
