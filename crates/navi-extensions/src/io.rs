//! What an extension receives (a snapshot filtered by its grants) and what it returns.

use std::collections::BTreeMap;

use jiff::{Span, civil::Date};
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
    pub(crate) fn allowed_for(&self, manifest: &Manifest, slot: Slot) -> bool {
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
    /// Host-owned transient page state; never a persisted preference.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub state: Map<String, Value>,
}

impl Inputs {
    pub(crate) fn check_state(&self, slot: Option<Slot>) -> Result<(), String> {
        if !self.state.is_empty() && !slot.is_some_and(Slot::allows_state) {
            return Err("transient state requires Settings or ExtensionPage".into());
        }
        if !state_within_limit(&self.state) {
            return Err("transient state over 16 KiB".into());
        }
        Ok(())
    }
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
    /// Replaces only the current mount's transient state when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<Map<String, Value>>,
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
pub const MAX_STATE: usize = 16 * 1024;

fn state_within_limit(state: &Map<String, Value>) -> bool {
    serde_json::to_vec(state).is_ok_and(|bytes| bytes.len() <= MAX_STATE)
}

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
        if out
            .views
            .iter()
            .any(|view| matches!(view.view, crate::View::Page { .. }))
            && out.views.len() != 1
        {
            return Err("a complete page must be the only output view".into());
        }
        let mut budget = crate::view::MAX_VIEW_ELEMENTS;
        let mut control_keys = std::collections::BTreeSet::new();
        let mut button_actions = std::collections::BTreeSet::new();
        let mut has_review_contributions = false;
        let mut today_contributions = 0usize;
        let mut account_contributions = 0usize;
        let mut holding_contributions = 0usize;
        for v in &out.views {
            if v.slot != slot || !manifest.slots.contains(&v.slot) {
                return Err(format!("view outside current slot {:?}", v.slot));
            }
            v.view.check_with_budget(&mut budget)?;
            v.view.check_controls(slot, &mut control_keys)?;
            holding_contributions += v.view.holding_contributions();
            if holding_contributions > 0
                && (holding_contributions > 1
                    || slot != Slot::ExtensionPage
                    || !granted.contains(&Permission::ReadPortfolio)
                    || !manifest.permissions.contains(&Permission::ReadPortfolio)
                    || !granted.contains(&Permission::ReadHoldingDetails)
                    || !manifest
                        .permissions
                        .contains(&Permission::ReadHoldingDetails)
                    || manifest
                        .entry_point(crate::EntryPointKind::HoldingDetail)
                        .is_none())
            {
                return Err(
                    "holding contributions require one authorized semantic holding page mount"
                        .into(),
                );
            }
            account_contributions += v.view.account_contributions();
            if account_contributions > 0
                && (account_contributions > 1
                    || slot != Slot::ExtensionPage
                    || !granted.contains(&Permission::ReadPortfolio)
                    || !manifest.permissions.contains(&Permission::ReadPortfolio)
                    || !granted.contains(&Permission::ReadAccountDetails)
                    || !manifest
                        .permissions
                        .contains(&Permission::ReadAccountDetails)
                    || manifest
                        .entry_point(crate::EntryPointKind::AccountDetail)
                        .is_none())
            {
                return Err(
                    "account contributions require one authorized semantic account page mount"
                        .into(),
                );
            }
            today_contributions += v.view.today_contributions();
            if today_contributions > 0
                && (today_contributions > 1
                    || slot != Slot::ExtensionPage
                    || !granted.contains(&Permission::ReadToday)
                    || !manifest.permissions.contains(&Permission::ReadToday))
            {
                return Err(
                    "Today contributions require one authorized ExtensionPage mount".into(),
                );
            }
            for selection in v.view.review_contributions() {
                if has_review_contributions
                    || slot != Slot::ExtensionPage
                    || !granted.contains(&Permission::ReadReview)
                    || !manifest.permissions.contains(&Permission::ReadReview)
                {
                    return Err(
                        "Review contributions require one authorized ExtensionPage mount".into(),
                    );
                }
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?;
                spec.check_event_details()?;
                spec.check_selection(selection)?;
                has_review_contributions = true;
            }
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
        if let Some(state) = &out.state {
            if !slot.allows_state() {
                return Err("transient state requires Settings or ExtensionPage".into());
            }
            if !state_within_limit(state) {
                return Err("transient state over 16 KiB".into());
            }
        }
        if let Some(effect) = &out.effect {
            effect.check_permission(manifest, granted)?;
            if effect.one_shot().is_some()
                && (!slot.allows_actions()
                    || !out.views.is_empty()
                    || !out.facts.is_empty()
                    || !out.suggestions.is_empty()
                    || out.storage.is_some()
                    || out.state.is_some())
            {
                return Err(
                    "a one-shot request needs an interactive slot and cannot return other outputs"
                        .into(),
                );
            }
            if matches!(effect, crate::Effect::Command { .. })
                && (out.storage.is_some() || out.state.is_some())
            {
                return Err("a host command cannot also replace storage or transient state".into());
            }
        }
        Ok(out)
    }
    pub(crate) fn check_view_context(
        &self,
        manifest: &Manifest,
        inputs: &Inputs,
    ) -> Result<(), String> {
        if (crate::holding_detail::holding_feature_id(manifest, &inputs.scope).is_none()
            || civil(&inputs.today).is_none())
            && self
                .views
                .iter()
                .any(|view| view.view.holding_contributions() > 0)
        {
            return Err(
                "holding contributions require exact current semantic holding feature scope".into(),
            );
        }

        if (crate::account_detail::account_feature_id(manifest, &inputs.scope).is_none()
            || civil(&inputs.today).is_none())
            && self
                .views
                .iter()
                .any(|view| view.view.account_contributions() > 0)
        {
            return Err(
                "account contributions require exact current semantic account feature scope".into(),
            );
        }

        if (!crate::today::today_scope(&inputs.scope) || civil(&inputs.today).is_none())
            && self
                .views
                .iter()
                .any(|view| view.view.today_contributions() > 0)
        {
            return Err(
                "Today contributions require current Today or own extension page scope".into(),
            );
        }
        if !crate::review::review_scope(&inputs.scope)
            && self
                .views
                .iter()
                .any(|view| !view.view.review_contributions().is_empty())
        {
            return Err("Review contributions require Review tab or extension page scope".into());
        }
        Ok(())
    }

    pub(crate) fn check_interaction(
        &self,
        event: Option<&crate::Interaction>,
    ) -> Result<(), String> {
        if event
            .and_then(crate::Interaction::one_shot_result)
            .is_some()
            && (!self.facts.is_empty()
                || !self.suggestions.is_empty()
                || self.storage.is_some()
                || self.effect.is_some())
        {
            return Err("a one-shot result may only return views and transient state".into());
        }
        Ok(())
    }

    pub(crate) fn check_control_bindings(&self, prior: &Inputs) -> Result<(), String> {
        let storage = self.storage.as_ref().unwrap_or(&prior.storage);
        let state = self.state.as_ref().unwrap_or(&prior.state);
        for descriptor in self
            .views
            .iter()
            .flat_map(|view| view.view.control_descriptors())
        {
            let effective = match descriptor.binding {
                crate::ControlBinding::Storage => storage,
                crate::ControlBinding::State => state,
            };
            if effective
                .get(&descriptor.key)
                .is_some_and(|saved| saved != &descriptor.value.json())
            {
                return Err("control value disagrees with its binding".into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ControlBinding;
    use serde_json::json;

    fn manifest() -> Manifest {
        Manifest::parse(
            r#"{"id":"state-test","name":"State","version":"1","api":"2","slots":["today-cards","review-sections","settings","extension-page"],"permissions":["read-finance"],"inputs":{"transactions_days":7},"routes":[{"id":"detail","title":"Detail","params":{}}]}"#,
        ).unwrap()
    }

    #[test]
    fn holding_contributions_mount_is_single_exact_semantic_feature() {
        let manifest = crate::holding_detail::tests::manifest();
        let grants = [Permission::ReadPortfolio, Permission::ReadHoldingDetails];
        let node = json!({"type":"holding-contributions"});
        let parse = |manifest: &Manifest, granted: &[Permission], slot: Slot, view: Value| {
            Outputs::parse(
                &json!({"views":[{"slot":slot,"view":view}]}).to_string(),
                manifest,
                granted,
                slot,
            )
        };
        let output = parse(&manifest, &grants, Slot::ExtensionPage, node.clone()).unwrap();
        assert!(parse(&manifest, &grants[..1], Slot::ExtensionPage, node.clone()).is_err());
        assert!(parse(&manifest, &grants[1..], Slot::ExtensionPage, node.clone()).is_err());
        assert!(parse(&manifest, &grants, Slot::HoldingDetails, node.clone()).is_err());
        assert!(
            parse(
                &manifest,
                &grants,
                Slot::ExtensionPage,
                json!({"type":"holding-contributions","id":"stock"})
            )
            .is_err()
        );
        assert!(
            parse(
                &manifest,
                &grants,
                Slot::ExtensionPage,
                json!({"type":"stack","children":[node.clone(),node.clone()]})
            )
            .is_err()
        );
        for (scope, allowed) in [
            (crate::holding_detail::tests::feature("stock-1"), true),
            (crate::holding_detail::tests::feature("bad/id"), false),
            (
                Scope::Feature {
                    route: "other".into(),
                    params: [("id".into(), crate::RouteParam::Text("stock-1".into()))]
                        .into_iter()
                        .collect(),
                },
                false,
            ),
            (
                Scope::Holding {
                    id: "stock-1".into(),
                },
                false,
            ),
            (Scope::Page, false),
        ] {
            let inputs = Inputs {
                today: "2026-12-06".into(),
                scope,
                ..Default::default()
            };
            assert_eq!(
                output.check_view_context(&manifest, &inputs).is_ok(),
                allowed
            );
        }
    }

    #[test]
    fn account_contributions_mount_requires_single_exact_semantic_feature() {
        let manifest = crate::account_detail::tests::manifest();
        let grants = [Permission::ReadPortfolio, Permission::ReadAccountDetails];
        let node = json!({"type":"account-contributions"});
        let parse = |manifest: &Manifest, granted: &[Permission], slot: Slot, view: Value| {
            Outputs::parse(
                &json!({"views":[{"slot":slot,"view":view}]}).to_string(),
                manifest,
                granted,
                slot,
            )
        };
        let output = parse(&manifest, &grants, Slot::ExtensionPage, node.clone()).unwrap();
        assert!(parse(&manifest, &grants[..1], Slot::ExtensionPage, node.clone()).is_err());
        assert!(parse(&manifest, &grants[1..], Slot::ExtensionPage, node.clone()).is_err());
        assert!(parse(&manifest, &grants, Slot::AccountDetails, node.clone()).is_err());
        let mut independent = manifest.clone();
        independent.entry_points.clear();
        assert!(parse(&independent, &grants, Slot::ExtensionPage, node.clone()).is_err());
        assert!(
            parse(
                &manifest,
                &grants,
                Slot::ExtensionPage,
                json!({"type":"account-contributions","id":"资产:X"})
            )
            .is_err()
        );
        assert!(
            parse(
                &manifest,
                &grants,
                Slot::ExtensionPage,
                json!({"type":"stack","children":[node.clone(),node.clone()]})
            )
            .is_err()
        );
        let duplicate = json!({"views":[{"slot":"extension-page","view":node.clone()},{"slot":"extension-page","view":node}]});
        assert!(
            Outputs::parse(
                &duplicate.to_string(),
                &manifest,
                &grants,
                Slot::ExtensionPage
            )
            .is_err()
        );
        for (scope, allowed) in [
            (
                Scope::Feature {
                    route: "account".into(),
                    params: [("id".into(), crate::RouteParam::Text("资产:银行卡".into()))]
                        .into_iter()
                        .collect(),
                },
                true,
            ),
            (
                Scope::Feature {
                    route: "other".into(),
                    params: [("id".into(), crate::RouteParam::Text("资产:银行卡".into()))]
                        .into_iter()
                        .collect(),
                },
                false,
            ),
            (
                Scope::Feature {
                    route: "account".into(),
                    params: [(
                        "id".into(),
                        crate::RouteParam::Text("not-an-account".into()),
                    )]
                    .into_iter()
                    .collect(),
                },
                false,
            ),
            (
                Scope::Account {
                    id: "资产:银行卡".into(),
                },
                false,
            ),
            (Scope::Page, false),
        ] {
            let inputs = Inputs {
                today: "2026-12-06".into(),
                scope,
                ..Default::default()
            };
            assert_eq!(
                output.check_view_context(&manifest, &inputs).is_ok(),
                allowed
            );
        }
    }

    #[test]
    fn today_contributions_mount_requires_single_granted_page_and_today_scope() {
        let manifest=Manifest::parse(r#"{"id":"mount","name":"Mount","version":"1","api":"2","slots":["extension-page","today-cards"],"permissions":["read-today"]}"#).unwrap();
        let grants = [Permission::ReadToday];
        let node = json!({"type":"today-contributions"});
        let parse = |manifest: &Manifest, granted: &[Permission], slot: Slot, view: Value| {
            Outputs::parse(
                &json!({"views":[{"slot":slot,"view":view}]}).to_string(),
                manifest,
                granted,
                slot,
            )
        };
        let output = parse(&manifest, &grants, Slot::ExtensionPage, node.clone()).unwrap();
        assert!(
            parse(
                &manifest,
                &grants,
                Slot::ExtensionPage,
                json!({"type":"today-contributions","day":"2026-12-05"})
            )
            .is_err()
        );

        assert!(parse(&manifest, &[], Slot::ExtensionPage, node.clone()).is_err());
        assert!(parse(&manifest, &grants, Slot::TodayCards, node.clone()).is_err());
        let mut denied = manifest.clone();
        denied.permissions.clear();
        assert!(parse(&denied, &grants, Slot::ExtensionPage, node.clone()).is_err());
        assert!(
            parse(
                &manifest,
                &grants,
                Slot::ExtensionPage,
                json!({"type":"stack","children":[node.clone(),node.clone()]})
            )
            .is_err()
        );
        let duplicate = json!({"views":[{"slot":"extension-page","view":node.clone()},{"slot":"extension-page","view":node}]});
        assert!(
            Outputs::parse(
                &duplicate.to_string(),
                &manifest,
                &grants,
                Slot::ExtensionPage
            )
            .is_err()
        );
        for (scope, allowed) in [
            (Scope::Page, true),
            (
                Scope::Feature {
                    route: "detail".into(),
                    params: Default::default(),
                },
                true,
            ),
            (
                Scope::Tab {
                    tab: crate::PageTab::Today,
                },
                true,
            ),
            (
                Scope::Tab {
                    tab: crate::PageTab::Assets,
                },
                false,
            ),
            (
                Scope::Review {
                    from: "2026-12-01".into(),
                    to: "2026-12-05".into(),
                },
                false,
            ),
        ] {
            let inputs = Inputs {
                today: "2026-12-06".into(),
                scope,
                ..Default::default()
            };
            assert_eq!(
                output.check_view_context(&manifest, &inputs).is_ok(),
                allowed
            );
        }
    }

    #[test]
    fn review_contributions_mount_is_single_scoped_and_authorized() {
        let manifest=Manifest::parse(r#"{"id":"mount","name":"Mount","version":"1","api":"2","slots":["extension-page","review-sections"],"permissions":["read-review"],"inputs":{"review":{"sections":["events"],"max_back":4,"event_details":true}}}"#).unwrap();
        let grants = [Permission::ReadReview];
        let node = json!({"type":"review-contributions","selection":{"period":"month","back":4,"currency":"CNY"}});
        let parse = |manifest: &Manifest, granted: &[Permission], slot: Slot, view: Value| {
            Outputs::parse(
                &json!({"views":[{"slot":slot,"view":view}]}).to_string(),
                manifest,
                granted,
                slot,
            )
        };
        let output = parse(&manifest, &grants, Slot::ExtensionPage, node.clone()).unwrap();
        assert!(parse(&manifest, &[], Slot::ExtensionPage, node.clone()).is_err());
        assert!(parse(&manifest, &grants, Slot::ReviewSections, node.clone()).is_err());
        let mut denied = manifest.clone();
        denied.inputs.review.as_mut().unwrap().event_details = false;
        assert!(parse(&denied, &grants, Slot::ExtensionPage, node.clone()).is_err());
        let mut outside = node.clone();
        outside["selection"]["back"] = json!(5);
        assert!(parse(&manifest, &grants, Slot::ExtensionPage, outside).is_err());
        assert!(
            parse(
                &manifest,
                &grants,
                Slot::ExtensionPage,
                json!({"type":"stack","children":[node.clone(),node.clone()]})
            )
            .is_err()
        );
        let duplicates = json!({"views":[{"slot":"extension-page","view":node.clone()},{"slot":"extension-page","view":node}]});
        assert!(
            Outputs::parse(
                &duplicates.to_string(),
                &manifest,
                &grants,
                Slot::ExtensionPage
            )
            .is_err()
        );
        for (scope, allowed) in [
            (Scope::Page, true),
            (
                Scope::Tab {
                    tab: crate::PageTab::Review,
                },
                true,
            ),
            (
                Scope::Feature {
                    route: "detail".into(),
                    params: Default::default(),
                },
                true,
            ),
            (
                Scope::Tab {
                    tab: crate::PageTab::Assets,
                },
                false,
            ),
            (
                Scope::Review {
                    from: "2026-12-01".into(),
                    to: "2026-12-05".into(),
                },
                false,
            ),
        ] {
            let inputs = Inputs {
                scope,
                ..Default::default()
            };
            assert_eq!(
                output.check_view_context(&manifest, &inputs).is_ok(),
                allowed
            );
        }
    }

    #[test]
    fn transient_state_is_bounded_and_confined_to_real_mounts() {
        let manifest = manifest();
        let parse = |value: Value, slot| {
            Outputs::parse(&value.to_string(), &manifest, &manifest.permissions, slot)
        };
        for slot in [Slot::TodayCards, Slot::ReviewSections] {
            let mut input = Inputs::default();
            assert!(input.check_state(Some(slot)).is_ok());
            input.state.insert("value".into(), json!(1));
            assert!(input.check_state(Some(slot)).is_err());
            assert!(input.check_state(None).is_err());
            assert!(parse(json!({"state":{}}), slot).is_err());
        }
        for slot in [Slot::Settings, Slot::ExtensionPage] {
            let limit = "x".repeat(MAX_STATE - r#"{"x":""}"#.len());
            let mut input = Inputs::default();
            input.state.insert("x".into(), json!(limit));
            assert!(input.check_state(Some(slot)).is_ok());
            assert!(parse(json!({"state":input.state}), slot).is_ok());
            input.state.insert("extra".into(), json!(1));
            assert!(input.check_state(Some(slot)).is_err());
            assert!(parse(json!({"state":input.state}), slot).is_err());
        }
        let state = json!({"count":2});
        assert!(
            parse(
                json!({"state":state,"effect":{"type":"query","id":"spend",
            "query":{"type":"spending","from":"2026-12-06","to":"2026-12-06"}}}),
                Slot::ExtensionPage
            )
            .is_ok()
        );
        assert!(
            parse(
                json!({"state":state,"effect":{"type":"command","command":{
            "type":"open-page","route":"detail","params":{}}}}),
                Slot::ExtensionPage
            )
            .is_err()
        );
    }

    #[test]
    fn control_descriptor_checks_its_selected_staged_binding_only() {
        let manifest = manifest();
        let control = |binding: &str, value: i64| {
            json!({"type":"control","control":{"key":"count","label":"Count","binding":binding,
                "value":value,"spec":{"type":"stepper","min":0,"max":10,"step":1}}})
        };
        let parse = |view: Value, state: Option<Value>, storage: Option<Value>| {
            let mut output = json!({"views":[{"slot":"extension-page","view":view}]});
            if let Some(state) = state {
                output["state"] = state;
            }
            if let Some(storage) = storage {
                output["storage"] = storage;
            }
            Outputs::parse(
                &output.to_string(),
                &manifest,
                &manifest.permissions,
                Slot::ExtensionPage,
            )
            .unwrap()
        };
        let mut input = Inputs::default();
        input.state.insert("count".into(), json!(1));
        input.storage.insert("count".into(), json!(2));
        assert!(
            parse(control("state", 1), None, None)
                .check_control_bindings(&input)
                .is_ok()
        );
        assert!(
            parse(control("storage", 2), None, None)
                .check_control_bindings(&input)
                .is_ok()
        );
        assert!(
            parse(control("state", 2), None, None)
                .check_control_bindings(&input)
                .is_err()
        );
        assert!(
            parse(control("storage", 1), None, None)
                .check_control_bindings(&input)
                .is_err()
        );
        assert!(
            parse(control("state", 3), Some(json!({"count":3})), None)
                .check_control_bindings(&input)
                .is_ok()
        );
        assert!(
            parse(control("storage", 3), None, Some(json!({"count":3})))
                .check_control_bindings(&input)
                .is_ok()
        );
        assert!(
            parse(control("state", 3), None, Some(json!({"count":3})))
                .check_control_bindings(&input)
                .is_err()
        );
        let mut raw = control("storage", 2);
        raw["control"].as_object_mut().unwrap().remove("binding");
        let legacy: View = serde_json::from_value(raw).unwrap();
        assert_eq!(
            legacy.control_descriptors()[0].binding,
            ControlBinding::Storage
        );
    }
}
