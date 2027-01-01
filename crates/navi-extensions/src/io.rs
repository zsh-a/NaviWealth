//! What an extension receives (a snapshot filtered by its grants) and what it returns.

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::RangeInclusive,
};

use jiff::{Span, civil::Date};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{EventValue, Slot};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventInput {
    pub extension_id: String,
    pub kind_id: String,
    pub day: String,
    pub at_ms: i64,
    pub value: EventValue,
}

/// Largest integer that survives an exact round trip through a JS number.
pub const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

/// One CNY spending or income line: negative minor units (fen) are spending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Txn {
    pub day: String,
    pub payee: String,
    pub minor: i64,
    /// A receipt entirely from income accounts in a ledger snapshot. Refunds
    /// and import-hook rows have no such evidence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub income: Option<bool>,
    /// Present only for a single exact CNY cash posting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// One exact native-currency position on the opened holding page.
/// All quantities/prices use millionths; money uses currency minor units.
/// Strings preserve integers outside JavaScript's safe numeric range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoldingInput {
    pub id: String,
    pub name: String,
    pub currency: String,
    pub quantity_scaled: String,
    pub cost_minor: String,
    pub value_minor: Option<String>,
    pub quote_day: Option<String>,
    pub price_scaled: Option<String>,
}

/// The host's invocation scope. Object identities are stripped before JS
/// when the corresponding read capability is absent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Scope {
    #[default]
    Today,
    Review {
        from: String,
        to: String,
    },
    Account {
        id: String,
    },
    Holding {
        id: String,
    },
    Record {
        id: String,
    },
    Meal {
        id: String,
    },
    Body {
        day: String,
    },
    Garmin {
        day: String,
    },
    Event {
        owner: String,
        id: String,
    },
    Settings,
    Page,
    Feature {
        route: String,
        params: BTreeMap<String, crate::RouteParam>,
    },
    Tab {
        tab: crate::PageTab,
    },
}
impl Scope {
    pub fn matches(&self, slot: Slot) -> bool {
        matches!(
            (self, slot),
            (Self::Today, Slot::TodayCards | Slot::TodaySuggestions)
                | (Self::Review { .. }, Slot::ReviewSections)
                | (Self::Account { .. }, Slot::AccountDetails)
                | (Self::Holding { .. }, Slot::HoldingDetails)
                | (
                    Self::Record { .. }
                        | Self::Meal { .. }
                        | Self::Body { .. }
                        | Self::Garmin { .. }
                        | Self::Event { .. },
                    Slot::RecordDetails
                )
                | (Self::Settings, Slot::Settings)
                | (
                    Self::Page | Self::Feature { .. } | Self::Tab { .. },
                    Slot::ExtensionPage
                )
        )
    }
    pub fn is_nonfinance_record(&self) -> bool {
        matches!(
            self,
            Self::Meal { .. } | Self::Body { .. } | Self::Garmin { .. } | Self::Event { .. }
        )
    }
    /// A page or overview, not a detail limited to one selected object.
    pub fn is_general(&self) -> bool {
        matches!(
            self,
            Self::Today
                | Self::Review { .. }
                | Self::Settings
                | Self::Page
                | Self::Feature { .. }
                | Self::Tab { .. }
        )
    }

    /// A grant counts calendar days including today. Review can narrow
    /// this interval but cannot shift it into the past or the future.
    pub fn read_window(&self, today: Date, days: u16) -> Option<RangeInclusive<Date>> {
        let mut first = today
            .checked_sub(Span::new().days(i64::from(days.checked_sub(1)?)))
            .ok()?;
        let mut last = today;
        if let Self::Review { from, to } = self {
            first = first.max(civil(from)?);
            last = last.min(civil(to)?);
        }
        (first <= last).then_some(first..=last)
    }
}

/// Exact signed native amount/quantity strings never pass through JS numbers.
pub(crate) fn exact_integer(value: &str) -> bool {
    parse_exact_integer(value).is_some()
}

pub(crate) fn parse_exact_integer(value: &str) -> Option<i64> {
    value.parse::<i64>().ok().filter(|n| n.to_string() == value)
}

pub(crate) fn valid_rate_currency(value: &str) -> bool {
    matches!(value, "HKD" | "USD")
}

pub(crate) fn currency(value: &str) -> bool {
    value == "CNY" || valid_rate_currency(value)
}

pub(crate) fn missing_currencies(values: &[String]) -> bool {
    let mut seen = BTreeSet::new();
    values
        .iter()
        .all(|value| valid_rate_currency(value) && seen.insert(value))
}

pub(crate) fn display_text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control)
}

/// An explicitly nullable wire property must still be present.
pub(crate) fn required_nullable<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::deserialize(deserializer)
}

/// A canonical civil date, with no alternative formatting accepted.
pub(crate) fn civil(value: &str) -> Option<Date> {
    let date: Date = value.parse().ok()?;
    (date.to_string() == value).then_some(date)
}

/// The snapshot an extension runs on. Absent fields were not granted (or not asked for).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inputs {
    pub today: String,
    pub scope: Scope,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transactions: Option<Vec<Txn>>,
    /// Current CNY account ID to stable plan reference. Missing means identity.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub account_keys: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub archived_accounts: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub events: Option<Vec<EventInput>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holding: Option<HoldingInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<crate::HealthInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<crate::RecordInput>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<SharedInput>,
    pub storage: Map<String, Value>,
}

/// Snapshot of explicitly granted provider contributions. No provider
/// private storage, raw ledger rows, or write handles are present.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharedInput {
    pub provider: String,
    pub version: String,
    pub facts: Vec<Fact>,
    pub records: Vec<SharedKind>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SharedKind {
    pub kind: crate::RecordKind,
    pub events: Vec<EventInput>,
}
impl SharedInput {
    pub fn check(&self, dep: &crate::Dependency) -> Result<(), String> {
        if self.provider != dep.provider
            || self.version.is_empty()
            || self.version.len() > 40
            || !self
                .version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
            || self.facts.len() > 24
            || self.records.len() > 12
        {
            return Err("invalid shared provider".into());
        }
        for (i, fact) in self.facts.iter().enumerate() {
            if !dep.facts.contains(&fact.id)
                || fact.label.trim().is_empty()
                || fact.label.chars().count() > 80
                || self.facts[..i].iter().any(|old| old.id == fact.id)
            {
                return Err("invalid shared fact".into());
            }
        }
        for (i, kind) in self.records.iter().enumerate() {
            kind.kind.check()?;
            if !dep.record_kinds.contains(&kind.kind.id)
                || self.records[..i]
                    .iter()
                    .any(|old| old.kind.id == kind.kind.id)
                || kind.events.len() > 4096
            {
                return Err("invalid shared record kind".into());
            }
            for event in &kind.events {
                if event.extension_id != dep.provider
                    || event.kind_id != kind.kind.id
                    || !kind.kind.value.accepts(event.value)
                    || event.at_ms < 0
                    || event.day.parse::<jiff::civil::Date>().is_err()
                {
                    return Err("invalid shared record".into());
                }
            }
        }
        Ok(())
    }
}

/// A named number the extension publishes; values are integers (minor units or counts).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub id: String,
    pub label: String,
    pub value: i64,
    /// How the app formats `value`; a count unless stated.
    #[serde(default)]
    pub unit: FactUnit,
}

/// The unit of a published fact: the app formats it, the extension never does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactUnit {
    #[default]
    Count,
    /// CNY minor units (fen).
    CnyMinor,
    Milligrams,
    MilligramsPerCup,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suggestion {
    /// Optional owner feature. The host supplies only this occurrence's key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    pub key: String,
    /// Acknowledging a higher priority item also acknowledges its underlying occurrences.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covers: Vec<String>,
    pub title: String,
    pub subtitle: String,
}

impl Suggestion {
    pub fn route_params(&self) -> BTreeMap<String, crate::RouteParam> {
        BTreeMap::from([("key".into(), crate::RouteParam::Text(self.key.clone()))])
    }
}

pub const MAX_STORAGE: usize = 64 * 1024;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_window_counts_calendar_days_and_intersects_review() {
        let today = civil("2024-03-01").unwrap();
        let leap_day = civil("2024-02-29").unwrap();
        assert_eq!(Scope::Today.read_window(today, 0), None);
        assert_eq!(Scope::Today.read_window(today, 1), Some(today..=today));
        assert_eq!(Scope::Page.read_window(today, 2), Some(leap_day..=today));
        let review = |from: &str, to: &str| {
            Scope::Review {
                from: from.into(),
                to: to.into(),
            }
            .read_window(today, 2)
        };
        assert_eq!(
            review("2024-01-01", "2024-02-29"),
            Some(leap_day..=leap_day)
        );
        assert_eq!(review("2024-03-01", "2024-03-02"), Some(today..=today));
        assert_eq!(review("2024-01-01", "2024-02-28"), None);
        assert_eq!(review("2024-03-02", "2024-03-03"), None);
        assert_eq!(review("2024-03-01", "2024-02-29"), None);
        assert_eq!(review("bad", "2024-03-01"), None);
        assert_eq!(review("2024-02-29", "2024-03-01T00:00"), None);
    }
}
