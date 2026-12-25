//! Comparable readings. Keep exact totals and presence until the presentation boundary.
/// Weekends and short holidays are normal; an older price is not an actionable signal.
pub(crate) const FRESH_DAYS: i64 = 4;
mod catalog;
mod period;
mod presentation;
mod readings;
mod ui;
pub(crate) use catalog::{Bucket, Dimension, Domain, Metric, Spec, Tracker, Unit};
#[cfg(test)]
pub(crate) use readings::Valuation;
pub(crate) use readings::{Evidence, Point, Sample, Window, Windows};
pub(crate) mod query;
use navi_finance::{
    currency::Currency,
    journal::Transaction,
    review::{FlowKind, FlowTotals, flow_in},
};
use navi_health::meal::Day;
pub(crate) use period::{Calendar, MAX_REPORT_DAYS, Span, Spans, period_properties, shift};
use std::collections::BTreeMap;
impl From<(Day, Day)> for Span {
    fn from((from, to): (Day, Day)) -> Self {
        Self { from, to }
    }
}
pub(crate) struct ComparedCategory {
    pub account: String,
    pub current: Option<i128>,
    pub previous: Option<i128>,
}

impl ComparedCategory {
    pub fn change(&self) -> i128 {
        self.current.unwrap_or_default() - self.previous.unwrap_or_default()
    }
}
pub(crate) struct ComparedFlow {
    pub current: FlowTotals,
    pub previous: FlowTotals,
}
impl ComparedFlow {
    pub fn new(
        entries: &[Transaction],
        currency: Currency,
        current: Span,
        previous: Span,
        kind: FlowKind,
    ) -> Self {
        let total = |span: Span| flow_in(entries, span.from.0, span.to.0, currency, kind);
        Self {
            current: total(current),
            previous: total(previous),
        }
    }
    pub fn change(&self) -> Option<i128> {
        (self.current.records > 0 && self.previous.records > 0)
            .then(|| self.current.total - self.previous.total)
    }
    pub fn categories(&self) -> Vec<ComparedCategory> {
        let current: BTreeMap<_, _> = self
            .current
            .categories
            .iter()
            .map(|(name, amount)| (name, *amount))
            .collect();
        let previous: BTreeMap<_, _> = self
            .previous
            .categories
            .iter()
            .map(|(name, amount)| (name, *amount))
            .collect();
        // Preserve native ordering; prior-only categories follow current
        // categories, including observed net-zero amounts.
        self.current
            .categories
            .iter()
            .map(|(name, _)| name)
            .chain(
                self.previous
                    .categories
                    .iter()
                    .map(|(name, _)| name)
                    .filter(|name| !current.contains_key(name)),
            )
            .map(|name| ComparedCategory {
                account: name.clone(),
                current: current.get(name).copied(),
                previous: previous.get(name).copied(),
            })
            .collect()
    }
}
