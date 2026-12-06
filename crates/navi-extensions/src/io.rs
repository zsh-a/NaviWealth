//! What an extension receives (a snapshot filtered by its grants) and what it returns.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    EventValue,
    manifest::{Manifest, Permission},
    view::{Slot, View},
};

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
                | (Self::Page | Self::Tab { .. }, Slot::ExtensionPage)
        )
    }
    pub(crate) fn allowed_for(&self, manifest: &Manifest, slot: Slot) -> bool {
        self.matches(slot)
            && match self {
                Self::Tab { tab } => manifest.page_tab == Some(*tab),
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
            Self::Today | Self::Review { .. } | Self::Settings | Self::Page | Self::Tab { .. }
        )
    }
    #[cfg(feature = "runtime")]
    pub(crate) fn sample(slot: Slot) -> Self {
        match slot {
            Slot::TodayCards | Slot::TodaySuggestions => Self::Today,
            Slot::ReviewSections => Self::Review {
                from: "2025-12-26".into(),
                to: "2026-01-01".into(),
            },
            Slot::AccountDetails => Self::Account {
                id: "sample".into(),
            },
            Slot::HoldingDetails => Self::Holding {
                id: "sample".into(),
            },
            Slot::RecordDetails => Self::Record {
                id: "sample".into(),
            },
            Slot::Settings => Self::Settings,
            Slot::ExtensionPage => Self::Page,
        }
    }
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotView {
    pub slot: Slot,
    pub view: View,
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

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outputs {
    #[serde(default)]
    pub views: Vec<SlotView>,
    #[serde(default)]
    pub facts: Vec<Fact>,
    /// Replaces the extension's own storage when present.
    #[serde(default)]
    pub storage: Option<Map<String, Value>>,
    /// Dismissible Today suggestions. Keys are stable across foreground
    /// refreshes and never identify another extension's suggestion.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<Suggestion>,
    /// One inert, typed host request. Only the current app mount can execute it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<crate::Effect>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suggestion {
    pub key: String,
    pub title: String,
    pub subtitle: String,
}

pub const MAX_STORAGE: usize = 64 * 1024;

impl Outputs {
    /// Parses a run's result and checks it against the manifest and the grants.
    pub fn parse(
        json: &str,
        manifest: &Manifest,
        granted: &[Permission],
        slot: Slot,
    ) -> Result<Self, String> {
        let out: Outputs = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if out.views.len() > 12 || out.facts.len() > 24 {
            return Err("too many views or facts".into());
        }
        let mut budget = crate::view::MAX_VIEW_ELEMENTS;
        let mut control_keys = std::collections::BTreeSet::new();
        let mut button_actions = std::collections::BTreeSet::new();
        for v in &out.views {
            if v.slot != slot || !manifest.slots.contains(&v.slot) {
                return Err(format!("view outside current slot {:?}", v.slot));
            }
            v.view.check_with_budget(&mut budget)?;
            v.view.check_controls(slot, &mut control_keys)?;
            for action in v.view.button_actions() {
                if !slot.allows_actions() {
                    return Err("buttons require an interactive contribution".into());
                }
                if !button_actions.insert(action) {
                    return Err("duplicate button action".into());
                }
            }
        }
        if !out.facts.is_empty() && !matches!(slot, Slot::TodayCards | Slot::ReviewSections) {
            return Err(
                "facts may only come from Today cards or the selected Review period".into(),
            );
        }
        if out.suggestions.len() > 12
            || (!out.suggestions.is_empty() && slot != Slot::TodaySuggestions)
        {
            return Err("suggestions require the Today suggestions slot".into());
        }
        if slot == Slot::TodaySuggestions && !out.views.is_empty() {
            return Err("Today suggestions use typed suggestion cards, not views".into());
        }
        for (i, s) in out.suggestions.iter().enumerate() {
            if s.key.is_empty()
                || s.key.len() > 120
                || s.key.chars().any(char::is_control)
                || s.title.trim().is_empty()
                || s.title.chars().count() > 160
                || s.subtitle.chars().count() > 160
                || out.suggestions[..i].iter().any(|old| old.key == s.key)
            {
                return Err("invalid or duplicate suggestion identity".into());
            }
        }
        if !out.facts.is_empty()
            && (!granted.contains(&Permission::PublishFacts)
                || !manifest.permissions.contains(&Permission::PublishFacts))
        {
            return Err("publishing facts needs the publish-facts permission".into());
        }
        for (i, fact) in out.facts.iter().enumerate() {
            if fact.id.is_empty()
                || fact.id.len() > 40
                || !fact
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                || fact.label.trim().is_empty()
                || fact.label.chars().count() > 80
                || out.facts[..i].iter().any(|f| f.id == fact.id)
                || ((!manifest.record_kinds.is_empty() || manifest.owner_defined_kinds)
                    && fact.id.starts_with("event-"))
            {
                return Err("invalid or duplicate fact identity".into());
            }
        }
        let storage_len =
            |s: &Map<String, Value>| serde_json::to_string(s).map_or(usize::MAX, |t| t.len());
        if out
            .storage
            .as_ref()
            .is_some_and(|s| storage_len(s) > MAX_STORAGE)
        {
            return Err("storage over 64 KB".into());
        }
        if let Some(effect) = &out.effect {
            effect.check_permission(manifest, granted)?;
            if matches!(effect, crate::Effect::Command { .. }) && out.storage.is_some() {
                return Err("a host command cannot also replace storage".into());
            }
        }
        Ok(out)
    }
    pub(crate) fn check_control_storage(&self, prior: &Map<String, Value>) -> Result<(), String> {
        let effective = self.storage.as_ref().unwrap_or(prior);
        for descriptor in self
            .views
            .iter()
            .flat_map(|view| view.view.control_descriptors())
        {
            if effective
                .get(&descriptor.key)
                .is_some_and(|saved| saved != &descriptor.value.json())
            {
                return Err("control value disagrees with extension storage".into());
            }
        }
        Ok(())
    }
}
