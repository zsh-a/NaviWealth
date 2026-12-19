//! What an extension receives (a snapshot filtered by its grants) and what it returns.

use std::collections::BTreeMap;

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

/// One CNY spending or income line: negative minor units (fen) are spending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Txn {
    pub day: String,
    pub payee: String,
    pub minor: i64,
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
    #[cfg(test)]
    pub(crate) fn allowed_for(&self, manifest: &crate::Manifest, slot: Slot) -> bool {
        self.matches(slot)
            && match self {
                Self::Tab { tab } => manifest.page_tab == Some(*tab),
                Self::Feature { route, params } => manifest.route(route, params).is_ok(),
                _ => true,
            }
    }
    pub fn is_nonfinance_record(&self) -> bool {
        matches!(
            self,
            Self::Meal { .. } | Self::Body { .. } | Self::Garmin { .. } | Self::Event { .. }
        )
    }
    pub fn allows_health_series(&self) -> bool {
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
}

/// Exact signed native amount/quantity strings never pass through JS numbers.
pub(crate) fn exact_integer(value: &str) -> bool {
    value.parse::<i64>().is_ok_and(|n| n.to_string() == value)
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

/// Recent inclusive date window intersected with the selected Review period.
/// An empty (reversed) intersection lets callers distinguish no observations
/// from an invalid date. The spending projection intentionally keeps its
/// separate legacy preceding-days convention.
pub(crate) fn recent_range(today: &str, scope: &Scope, days: u16) -> Option<(Date, Date)> {
    let mut to = civil(today)?;
    let mut from = to
        .checked_sub(Span::new().days(i64::from(days.checked_sub(1)?)))
        .ok()?;
    if let Scope::Review {
        from: first,
        to: last,
    } = scope
    {
        from = from.max(civil(first)?);
        to = to.min(civil(last)?);
    }
    Some((from, to))
}

/// The snapshot an extension runs on. Absent fields were not granted (or not asked for).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inputs {
    pub today: String,
    #[serde(default)]
    pub scope: Scope,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transactions: Option<Vec<Txn>>,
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
    #[serde(default)]
    pub facts: Vec<Fact>,
    #[serde(default)]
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
