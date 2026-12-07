//! Explicit, bounded read contexts an extension can offer to the active
//! assistant. They reuse canonical domain queries; no arbitrary query/scope
//! or extension code is chosen by the model.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Manifest, Permission, Query, QueryKind, valid_extension_id};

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
        self.kind.query_kind().check_permission(manifest, grants)
    }

    /// Closed parameters for the specific native query; no model-supplied
    /// query tag, scope, provider identity or unsanitized SQL.
    pub fn parameters(&self, manifest: &Manifest) -> Value {
        let day = || json!({"type":"string","pattern":"^-?[0-9]{4}-[0-9]{2}-[0-9]{2}$"});
        let page = || json!({"type":"object","properties":{"offset":{"type":"integer","minimum":0,"maximum":u32::MAX},"limit":{"type":"integer","minimum":1,"maximum":16}},"required":["offset","limit"],"additionalProperties":false});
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
        };
        json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
    }

    pub fn domain_bounds(&self, manifest: &Manifest) -> Value {
        match self.kind {
            AgentContextKind::TodaySummary => json!({"period":"today"}),
            AgentContextKind::Spending => {
                json!({"preceding_days":manifest.inputs.transactions_days})
            }
            AgentContextKind::Health => {
                json!({"health":manifest.inputs.health,"max_query_days":31})
            }
            AgentContextKind::ReviewSummary => json!({"review":manifest.inputs.review}),
            AgentContextKind::Portfolio => json!({"period":"today","page_limit":16}),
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
        serde_json::from_value(Value::Object(object))
            .map_err(|_| "invalid context arguments".into())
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Inputs, Scope};

    #[test]
    fn context_reuses_native_permissions_dates_and_closed_arguments() {
        let manifest = Manifest::parse(r#"{"id":"day-context","name":"Day","version":"1","api":"3","slots":[],"inputs":{"transactions_days":7},"permissions":["assistant-tools","read-finance"],"agent_contexts":[{"id":"spending","label":"Spending","kind":"spending"}]}"#).unwrap();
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
        let args = json!({"from":"2026-12-02","to":"2026-12-08"});
        let query = context.query(&args).unwrap();
        assert!(
            query
                .check_context(&manifest, &manifest.permissions, &inputs)
                .is_ok()
        );
        let too_old = context
            .query(&json!({"from":"2026-11-01","to":"2026-12-08"}))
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
}
