//! Explicit, bounded read contexts an extension can offer to the active
//! assistant. They reuse canonical domain queries; no arbitrary query/scope
//! or extension code is chosen by the model.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    AssetHistoryPeriod, EntryPointKind, Manifest, Permission, Query, QueryKind, RouteParam, Scope,
    valid_extension_id,
};

pub const MAX_AGENT_CONTEXTS: usize = 8;
pub const MAX_AGENT_MEMBER_ID: usize = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AgentContextKind {
    TodaySummary,
    Spending,
    Health,
    ReviewSummary,
    Portfolio,
    AssetHistory,
    AssetHistoryBreakdown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentContext {
    pub id: String,
    pub label: String,
    pub kind: AgentContextKind,
}

impl AgentContext {
    pub(crate) fn check(&self, manifest: &Manifest) -> Result<(), String> {
        if !valid_extension_id(&self.id)
            || self.id.len() > MAX_AGENT_MEMBER_ID
            || self.label.trim().is_empty()
            || self.label.chars().count() > 80
            || self.label.chars().any(char::is_control)
        {
            return Err("invalid agent context declaration".into());
        }
        self.check_grants(manifest, &manifest.permissions)
    }

    pub fn check_grants(&self, manifest: &Manifest, grants: &[Permission]) -> Result<(), String> {
        if !manifest.permissions.contains(&Permission::AssistantTools)
            || !grants.contains(&Permission::AssistantTools)
        {
            return Err("agent context requires assistant-tools".into());
        }
        self.kind.query_kind().check_permission(manifest, grants)?;
        self.scope(manifest)?;
        Ok(())
    }

    /// Asset history requires the owner's declared semantic feature route. The
    /// assistant uses the unfiltered history scope, never an arbitrary route or span.
    pub fn scope(&self, manifest: &Manifest) -> Result<Scope, String> {
        if matches!(
            self.kind,
            AgentContextKind::AssetHistory | AgentContextKind::AssetHistoryBreakdown
        ) {
            let route = manifest
                .entry_point(EntryPointKind::AssetHistory)
                .ok_or("asset history context requires a semantic entry point")?;
            let params = BTreeMap::from([
                ("from".into(), RouteParam::Text(String::new())),
                ("to".into(), RouteParam::Text(String::new())),
            ]);
            manifest.route(route, &params)?;
            Ok(Scope::Feature {
                route: route.into(),
                params,
            })
        } else {
            Ok(Scope::Page)
        }
    }

    /// Closed parameters for the specific native query; no model-supplied
    /// query tag, scope, provider identity or unsanitized SQL.
    pub fn parameters(&self, manifest: &Manifest) -> Value {
        let day = || json!({"type":"string","pattern":"^-?[0-9]{4}-[0-9]{2}-[0-9]{2}$"});
        let page = || json!({"type":"object","properties":{"offset":{"type":"integer","minimum":0,"maximum":u32::MAX},"limit":{"type":"integer","minimum":1,"maximum":16}},"required":["offset","limit"],"additionalProperties":false});
        let period = || json!({"type":"string","enum":["week","month","quarter","year-to-date","year","all"]});
        let (properties, required) = match self.kind {
            AgentContextKind::TodaySummary => (json!({}), json!([])),
            AgentContextKind::Spending | AgentContextKind::Health => {
                (json!({"from":day(),"to":day()}), json!(["from", "to"]))
            }
            AgentContextKind::ReviewSummary => (
                json!({"selection":{"type":"object","properties":{
                    "period":{"type":"string","enum":["week","month"]},
                    "back":{"type":"integer","minimum":0,"maximum":manifest.inputs.review.as_ref().map_or(0, |spec| spec.max_back)},
                    "currency":{"type":"string","enum":["CNY","HKD","USD"]}
                },"required":["period","back","currency"],"additionalProperties":false}}),
                json!(["selection"]),
            ),
            AgentContextKind::Portfolio => (
                json!({"accounts":page(),"holdings":page(),"debts":page()}),
                json!(["accounts", "holdings", "debts"]),
            ),
            AgentContextKind::AssetHistory => (
                json!({"period":period(),"page":page(),"gaps":page()}),
                json!(["period", "page", "gaps"]),
            ),
            AgentContextKind::AssetHistoryBreakdown => (
                json!({"period":period(),"end":day(),"page":page()}),
                json!(["period", "end", "page"]),
            ),
        };
        json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
    }

    pub fn domain_bounds(&self, manifest: &Manifest) -> Value {
        match self.kind {
            AgentContextKind::TodaySummary => json!({"period":"today"}),
            AgentContextKind::Spending => {
                json!({"days_including_today":manifest.inputs.transactions_days})
            }
            AgentContextKind::Health => {
                json!({"health":manifest.inputs.health,"max_query_days":31})
            }
            AgentContextKind::ReviewSummary => json!({"review":manifest.inputs.review}),
            AgentContextKind::Portfolio => json!({"period":"today","page_limit":16}),
            AgentContextKind::AssetHistory | AgentContextKind::AssetHistoryBreakdown => {
                json!({"periods":["week","month","quarter","year-to-date","year","all"],"page_limit":16,"values":"estimated CNY minor units, null when unavailable"})
            }
        }
    }

    pub fn query(&self, args: &Value) -> Result<Query, String> {
        let mut object = args
            .as_object()
            .cloned()
            .ok_or("context arguments must be an object")?;
        if object
            .insert(
                "type".into(),
                serde_json::to_value(self.kind).expect("serializable kind"),
            )
            .is_some()
        {
            return Err("context query kind is declared, not an argument".into());
        }
        let query: Query = serde_json::from_value(Value::Object(object))
            .map_err(|_| "invalid context arguments")?;
        match &query {
            Query::AssetHistory {
                period, page, gaps, ..
            } if *period == AssetHistoryPeriod::Comparison
                || page.limit > 16
                || gaps.limit > 16 =>
            {
                return Err("invalid asset history context bounds".into());
            }
            Query::AssetHistoryBreakdown {
                period,
                page,
                source,
                ..
            } if source.is_some()
                || *period == AssetHistoryPeriod::Comparison
                || page.limit > 16 =>
            {
                return Err("invalid asset history context bounds".into());
            }
            _ => {}
        }
        Ok(query)
    }
}

impl AgentContextKind {
    const fn query_kind(self) -> QueryKind {
        match self {
            Self::TodaySummary => QueryKind::TodaySummary,
            Self::Spending => QueryKind::Spending,
            Self::Health => QueryKind::Health,
            Self::ReviewSummary => QueryKind::ReviewSummary,
            Self::Portfolio => QueryKind::Portfolio,
            Self::AssetHistory => QueryKind::AssetHistory,
            Self::AssetHistoryBreakdown => QueryKind::AssetHistoryBreakdown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Inputs, Scope};

    #[test]
    fn context_reuses_native_permissions_dates_and_closed_arguments() {
        let manifest = Manifest::parse(r#"{"id":"day-context","name":"Day","version":"1.0.0","api":"4","slots":[],"inputs":{"transactions_days":7},"permissions":["assistant-tools","read-finance"],"agent_contexts":[{"id":"spending","label":"Spending","kind":"spending"}]}"#).unwrap();
        let context = &manifest.agent_contexts[0];
        assert!(
            context
                .check_grants(&manifest, &[Permission::AssistantTools])
                .is_err()
        );
        let inputs = Inputs {
            today: "2026-12-08".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        assert_eq!(
            context.domain_bounds(&manifest),
            json!({"days_including_today":7})
        );
        let args = json!({"from":"2026-12-02","to":"2026-12-08"});
        let query = context.query(&args).unwrap();
        assert!(
            query
                .check_context(&manifest, &manifest.permissions, &inputs)
                .is_ok()
        );
        let too_old = context
            .query(&json!({"from":"2026-12-01","to":"2026-12-08"}))
            .unwrap();
        assert!(
            too_old
                .check_context(&manifest, &manifest.permissions, &inputs)
                .is_err()
        );
        assert!(
            context
                .query(&json!({"from":"2026-12-02","to":"2026-12-08","type":"portfolio"}))
                .is_err()
        );
        assert!(
            context
                .query(&json!({"from":"2026-12-02","to":"2026-12-08","scope":"today"}))
                .is_err()
        );
        let mut lacking = manifest.clone();
        lacking.permissions.remove(1);
        assert!(lacking.check().is_err());
    }

    #[test]
    fn asset_context_uses_only_the_declared_semantic_feature_and_bounded_pages() {
        let manifest = Manifest::parse(r#"{"id":"history-context","name":"History","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["assistant-tools","read-asset-history"],"entry_points":[{"kind":"asset-history","route":"my-history"}],"routes":[{"id":"my-history","title":"History","params":{"from":"text","to":"text"}}],"agent_contexts":[{"id":"summary","label":"Summary","kind":"asset-history"},{"id":"breakdown","label":"Breakdown","kind":"asset-history-breakdown"}]}"#).unwrap();
        let page = json!({"offset":0,"limit":16});
        for (context, args) in [
            (
                &manifest.agent_contexts[0],
                json!({"period":"month","page":page,"gaps":page}),
            ),
            (
                &manifest.agent_contexts[1],
                json!({"period":"month","page":page,"end":"2026-12-08"}),
            ),
        ] {
            assert!(
                context
                    .check_grants(&manifest, &[Permission::ReadAssetHistory])
                    .is_err()
            );
            assert!(
                context
                    .check_grants(&manifest, &[Permission::AssistantTools])
                    .is_err()
            );
            let inputs = Inputs {
                today: "2026-12-08".into(),
                scope: context.scope(&manifest).unwrap(),
                ..Default::default()
            };
            assert_eq!(
                inputs.scope,
                Scope::Feature {
                    route: "my-history".into(),
                    params: BTreeMap::from([
                        ("from".into(), RouteParam::Text(String::new())),
                        ("to".into(), RouteParam::Text(String::new()))
                    ])
                }
            );
            let query = context.query(&args).unwrap();
            query
                .check_context(&manifest, &manifest.permissions, &inputs)
                .unwrap();
            let mut invalid = args.clone();
            invalid["period"] = json!("comparison");
            assert!(context.query(&invalid).is_err());
            invalid["period"] = json!("month");
            invalid["page"]["limit"] = json!(17);
            assert!(context.query(&invalid).is_err());
            invalid["page"]["limit"] = json!(16);
            invalid["scope"] = json!({"type":"page"});
            assert!(context.query(&invalid).is_err());
        }
        let mut lacking = manifest.clone();
        lacking.entry_points.clear();
        assert!(lacking.check().is_err());
    }
}
