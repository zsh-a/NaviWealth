//! Interactive extensions still communicate only through typed data.
//! Effects ask the host for a capability; no JavaScript host handle exists.

use jiff::{Span, civil::Date};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::{Inputs, Manifest, Permission, Scope, valid_extension_id};

/// The host supplies an event only for a current owner action or a response
/// to the extension's own checked query. Render calls have no event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Interaction {
    Action {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        payload: Option<Value>,
    },
    QueryResult {
        id: String,
        query: QueryKind,
        value: Value,
    },
}

impl Interaction {
    pub(crate) fn check(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
        slot: crate::Slot,
    ) -> Result<(), String> {
        match self {
            Self::Action { id, payload }
                if valid_extension_id(id)
                    && slot.allows_actions()
                    && valid_action_payload(payload.as_ref()) =>
            {
                Ok(())
            }
            Self::QueryResult { id, query, value }
                if valid_extension_id(id)
                    && serde_json::to_vec(value).is_ok_and(|json| json.len() <= 64 * 1024) =>
            {
                // Never feed query data back into JS after either its grant
                // or its invocation scope has ceased to authorize that kind.
                query.check_scope(manifest, granted, inputs)
            }
            _ => Err("invalid or oversized interaction".into()),
        }
    }
}

/// At most one effect is returned per invocation. The client binds effects
/// to a current invocation and checks its grants again before execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Effect {
    Query { id: String, query: Query },
    Command { command: Command },
}

/// Read-only host computations. The data returned is typed by query kind,
/// and never a general-purpose database or reflection handle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Query {
    Spending {
        from: String,
        to: String,
    },
    /// Today's portfolio, not the balance at a historical Review date.
    Portfolio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QueryKind {
    Spending,
    Portfolio,
}

/// Owner-initiated operations. Budget changes still require native review;
/// navigation requests target a currently existing native object.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Command {
    Budget {
        /// Exact CNY minor units (fen); explicit null proposes clearing it.
        // The deserialize hook requires the field to exist, even when null.
        #[serde(deserialize_with = "required_nullable_minor")]
        monthly_minor: Option<String>,
    },
    OpenAccount {
        id: String,
    },
    OpenHolding {
        id: String,
    },
}

pub(crate) fn valid_action_payload(payload: Option<&Value>) -> bool {
    payload.is_none_or(|value| serde_json::to_vec(value).is_ok_and(|json| json.len() <= 1024))
}

fn required_nullable_minor<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Option::deserialize(d)
}

fn has(manifest: &Manifest, granted: &[Permission], permission: Permission) -> bool {
    manifest.permissions.contains(&permission) && granted.contains(&permission)
}

fn civil(value: &str) -> Option<Date> {
    let date = value.parse::<Date>().ok()?;
    (date.to_string() == value).then_some(date)
}

fn general_scope(scope: &Scope) -> bool {
    matches!(
        scope,
        Scope::Today | Scope::Review { .. } | Scope::Page | Scope::Settings | Scope::Tab { .. }
    )
}

fn spending_range(manifest: &Manifest, inputs: &Inputs) -> Result<(Date, Date), String> {
    if !general_scope(&inputs.scope) {
        return Err("spending needs a general scope".into());
    }
    let days = manifest
        .inputs
        .transactions_days
        .ok_or("spending needs transactions_days")?;
    let today = civil(&inputs.today).ok_or("invalid spending query origin date")?;
    let first = today
        .checked_sub(Span::new().days(i64::from(days)))
        .map_err(|_| "invalid spending query window")?;
    let range = match &inputs.scope {
        Scope::Review { from, to } => (
            civil(from).ok_or("invalid review start")?.max(first),
            civil(to).ok_or("invalid review end")?.min(today),
        ),
        _ => (first, today),
    };
    if range.0 > range.1 {
        return Err("empty spending query window".into());
    }
    Ok(range)
}

impl Query {
    pub const fn kind(&self) -> QueryKind {
        match self {
            Self::Spending { .. } => QueryKind::Spending,
            Self::Portfolio => QueryKind::Portfolio,
        }
    }

    fn check_context(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
    ) -> Result<(), String> {
        self.kind().check_scope(manifest, granted, inputs)?;
        if let Self::Spending { from, to } = self {
            let (first, last) = spending_range(manifest, inputs)?;
            let from = civil(from).ok_or("invalid spending query start")?;
            let to = civil(to).ok_or("invalid spending query end")?;
            if from < first || to > last || from > to {
                return Err("spending query exceeds granted date or Review scope".into());
            }
        }
        Ok(())
    }
}

impl QueryKind {
    fn check_permission(self, manifest: &Manifest, granted: &[Permission]) -> Result<(), String> {
        match self {
            Self::Spending
                if has(manifest, granted, Permission::ReadFinance)
                    && manifest.inputs.transactions_days.is_some() =>
            {
                Ok(())
            }
            Self::Portfolio if has(manifest, granted, Permission::ReadPortfolio) => Ok(()),
            Self::Spending => {
                Err("spending query needs finance grant and transactions_days".into())
            }
            Self::Portfolio => Err("portfolio query needs the read-portfolio grant".into()),
        }
    }

    fn check_scope(
        self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
    ) -> Result<(), String> {
        self.check_permission(manifest, granted)?;
        match self {
            Self::Spending => spending_range(manifest, inputs).map(|_| ()),
            Self::Portfolio
                if general_scope(&inputs.scope)
                    && !matches!(inputs.scope, Scope::Review { .. }) =>
            {
                Ok(())
            }
            Self::Portfolio => Err("today's portfolio is unavailable in this scope".into()),
        }
    }
}

impl Command {
    fn check_permission(&self, manifest: &Manifest, granted: &[Permission]) -> Result<(), String> {
        match self {
            Self::Budget { monthly_minor } => {
                if !has(manifest, granted, Permission::ProposeBudget) {
                    return Err("budget proposal needs the propose-budget grant".into());
                }
                if monthly_minor.as_ref().is_some_and(|minor| {
                    minor.parse::<i64>().map_or(true, |n| {
                        !(1..=10_000_000_000).contains(&n) || n.to_string() != *minor
                    })
                }) {
                    return Err("invalid exact monthly budget".into());
                }
            }
            Self::OpenAccount { id } | Self::OpenHolding { id } => {
                if !has(manifest, granted, Permission::ReadPortfolio) {
                    return Err("opening portfolio objects needs the read-portfolio grant".into());
                }
                // Account IDs are canonical account/currency names and may
                // contain Unicode. The native domain validates actual identity.
                if id.is_empty()
                    || id.len() > 180
                    || id.trim() != id
                    || id.chars().any(char::is_control)
                {
                    return Err("invalid portfolio object identity".into());
                }
            }
        }
        Ok(())
    }
}

impl Effect {
    /// Validate declarative output even before applying the invocation context.
    pub(crate) fn check_permission(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
    ) -> Result<(), String> {
        match self {
            Self::Query { id, query } => {
                if !valid_extension_id(id) {
                    return Err("invalid query identity".into());
                }
                query.kind().check_permission(manifest, granted)
            }
            Self::Command { command } => command.check_permission(manifest, granted),
        }
    }

    pub(crate) fn check_context(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
        event: Option<&Interaction>,
    ) -> Result<(), String> {
        match self {
            Self::Query { query, .. } => query.check_context(manifest, granted, inputs),
            Self::Command { .. } => {
                if !matches!(event, Some(Interaction::Action { .. }))
                    || !general_scope(&inputs.scope)
                {
                    return Err("host command needs a current owner button action".into());
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Outputs, Slot};
    use serde_json::json;

    fn manifest() -> Manifest {
        Manifest::parse(
            r#"{"id":"test","name":"Test","version":"1","api":"2","slots":["extension-page","review-sections","record-details"],"inputs":{"transactions_days":10},"permissions":["read-finance","propose-budget"]}"#,
        ).unwrap()
    }

    fn review() -> Inputs {
        Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Review {
                from: "2026-12-01".into(),
                to: "2026-12-05".into(),
            },
            ..Default::default()
        }
    }

    #[test]
    fn spending_queries_are_date_and_scope_bounded() {
        let manifest = manifest();
        let inputs = review();
        let query = |from: &str, to: &str| Effect::Query {
            id: "q".into(),
            query: Query::Spending {
                from: from.into(),
                to: to.into(),
            },
        };
        assert!(
            query("2026-12-01", "2026-12-05")
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_ok()
        );
        for (from, to) in [
            ("2026-11-30", "2026-12-05"),
            ("2026-12-01", "2026-12-06"),
            ("2026-12-04", "2026-12-03"),
            ("2026-12-01", "2026-12-32"),
        ] {
            assert!(
                query(from, to)
                    .check_context(&manifest, &manifest.permissions, &inputs, None)
                    .is_err()
            );
        }
        let mut page = inputs.clone();
        page.scope = Scope::Page;
        assert!(
            query("2026-11-25", "2026-12-06")
                .check_context(&manifest, &manifest.permissions, &page, None)
                .is_err()
        );
        assert!(
            query("2026-11-26", "2026-12-06")
                .check_context(&manifest, &manifest.permissions, &page, None)
                .is_ok()
        );
        assert!(
            query("2026-12-01", "2026-12-05")
                .check_context(&manifest, &[], &page, None)
                .is_err()
        );
        page.scope = Scope::Account { id: "cash".into() };
        assert!(
            query("2026-12-01", "2026-12-05")
                .check_context(&manifest, &manifest.permissions, &page, None)
                .is_err()
        );
    }

    #[test]
    fn budget_proposals_are_exact_and_require_a_direct_current_action() {
        let manifest = manifest();
        let inputs = review();
        let action = Interaction::Action {
            id: "set".into(),
            payload: None,
        };
        let result = Interaction::QueryResult {
            id: "q".into(),
            query: QueryKind::Spending,
            value: json!({}),
        };
        let parse = |value: Value, granted: &[Permission]| {
            Outputs::parse(&value.to_string(), &manifest, granted, Slot::ReviewSections)
        };
        for invalid in [
            json!(0),
            json!("0"),
            json!("-1"),
            json!("01"),
            json!("+1"),
            json!("1.5"),
            json!("10000000001"),
            json!(""),
        ] {
            assert!(
                parse(
                    json!({"effect":{"type":"command","command":{"type":"budget","monthly_minor":invalid}}}),
                    &manifest.permissions
                )
                .is_err()
            );
        }
        assert!(
            parse(
                json!({"effect":{"type":"command","command":{"type":"budget"}}}),
                &manifest.permissions
            )
            .is_err()
        );
        assert!(
            parse(
                json!({"effect":{"type":"command","command":{"type":"budget","monthly_minor":"1"}},"storage":{}}),
                &manifest.permissions
            )
            .is_err()
        );
        assert!(
            parse(
                json!({"effect":{"type":"command","command":{"type":"budget","monthly_minor":"1"}}}),
                &[Permission::ReadFinance]
            )
            .is_err()
        );
        for valid in [json!("1"), json!("10000000000"), json!(null)] {
            let effect = parse(
                json!({"effect":{"type":"command","command":{"type":"budget","monthly_minor":valid}}}),
                &manifest.permissions,
            )
            .unwrap()
            .effect
            .unwrap();
            assert!(
                effect
                    .check_context(&manifest, &manifest.permissions, &inputs, None)
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &manifest.permissions, &inputs, Some(&result))
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &manifest.permissions, &inputs, Some(&action))
                    .is_ok()
            );
        }
    }

    #[test]
    fn portfolio_query_and_response_need_current_scope_and_exact_grant() {
        let mut manifest = manifest();
        manifest.permissions.push(Permission::ReadPortfolio);
        let effect = Effect::Query {
            id: "portfolio".into(),
            query: Query::Portfolio,
        };
        assert_eq!(Query::Portfolio.kind(), QueryKind::Portfolio);
        let parse = |grant: &[Permission]| {
            Outputs::parse(
                &json!({"effect":effect}).to_string(),
                &manifest,
                grant,
                Slot::ExtensionPage,
            )
        };
        assert!(parse(&[Permission::ReadPortfolio]).is_ok());
        assert!(parse(&[Permission::ReadFinance]).is_err());
        let response = Interaction::QueryResult {
            id: "portfolio".into(),
            query: QueryKind::Portfolio,
            value: json!({}),
        };
        let mut inputs = review();
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
        assert!(
            response
                .check(
                    &manifest,
                    &manifest.permissions,
                    &inputs,
                    Slot::ReviewSections
                )
                .is_err()
        );
        inputs.scope = Scope::Page;
        assert!(
            effect
                .check_context(&manifest, &[Permission::ReadPortfolio], &inputs, None)
                .is_ok()
        );
        assert!(
            response
                .check(
                    &manifest,
                    &[Permission::ReadPortfolio],
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_ok()
        );
        // A generic finance grant must not authorize a current portfolio result.
        assert!(
            response
                .check(
                    &manifest,
                    &[Permission::ReadFinance],
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_err()
        );
        inputs.scope = Scope::Holding { id: "one".into() };
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
        inputs.scope = Scope::Tab {
            tab: crate::PageTab::Assets,
        };
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_ok()
        );
        assert!(
            response
                .check(
                    &manifest,
                    &manifest.permissions,
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_ok()
        );
        // A grant absent from the manifest is never enough.
        manifest
            .permissions
            .retain(|grant| *grant != Permission::ReadPortfolio);
        assert!(
            response
                .check(
                    &manifest,
                    &[Permission::ReadPortfolio],
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_err()
        );
    }

    #[test]
    fn portfolio_navigation_commands_need_read_portfolio_and_current_owner_action() {
        let mut manifest = manifest();
        manifest.permissions.push(Permission::ReadPortfolio);
        let inputs = Inputs {
            scope: Scope::Page,
            ..review()
        };
        let action = Interaction::Action {
            id: "open".into(),
            payload: None,
        };
        let response = Interaction::QueryResult {
            id: "portfolio".into(),
            query: QueryKind::Portfolio,
            value: json!({}),
        };
        for kind in ["open-account", "open-holding"] {
            let parse = |id: &str, grants: &[Permission], storage: Option<Value>| {
                let mut output =
                    json!({"effect":{"type":"command","command":{"type":kind,"id":id}}});
                if let Some(storage) = storage {
                    output["storage"] = storage;
                }
                Outputs::parse(&output.to_string(), &manifest, grants, Slot::ExtensionPage)
            };
            for invalid in [
                "",
                " cash",
                "cash ",
                "cash
",
                &"x".repeat(181),
            ] {
                assert!(parse(invalid, &manifest.permissions, None).is_err());
            }
            assert!(parse("资产:银行卡", &[Permission::ReadFinance], None).is_err());
            assert!(parse("资产:银行卡", &manifest.permissions, Some(json!({}))).is_err());
            let effect = parse("资产:银行卡", &manifest.permissions, None)
                .unwrap()
                .effect
                .unwrap();
            assert!(
                effect
                    .check_context(&manifest, &manifest.permissions, &inputs, Some(&action))
                    .is_ok()
            );
            assert!(
                effect
                    .check_context(&manifest, &manifest.permissions, &inputs, Some(&response))
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &manifest.permissions, &inputs, None)
                    .is_err()
            );
        }
    }

    #[test]
    fn action_payloads_are_bounded_and_resolved_by_stable_button_id() {
        let manifest = manifest();
        let payload = json!({"id":"资产:银行卡"});
        let tree: crate::View = serde_json::from_value(json!({
            "type":"card","title":"Account",
            "children":[{"type":"button","label":"Open","action":"open","payload":payload},
                        {"type":"button","label":"Other","action":"other"}]
        }))
        .unwrap();
        assert!(tree.check().is_ok());
        assert_eq!(tree.button_payload("open"), Some(Some(&payload)));
        assert_eq!(tree.button_payload("other"), Some(None));
        assert_eq!(tree.button_payload("missing"), None);
        let huge = json!("x".repeat(1023)); // two quote bytes also count
        let bad: crate::View = serde_json::from_value(json!({
            "type":"button","label":"Open","action":"open","payload":huge
        }))
        .unwrap();
        assert!(bad.check().is_err());
        let inputs = Inputs {
            scope: Scope::Page,
            ..review()
        };
        let event = |payload| Interaction::Action {
            id: "open".into(),
            payload: Some(payload),
        };
        assert!(
            event(payload)
                .check(
                    &manifest,
                    &manifest.permissions,
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_ok()
        );
        assert!(
            event(huge)
                .check(
                    &manifest,
                    &manifest.permissions,
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_err()
        );
        assert!(
            event(json!("x".repeat(1022)))
                .check(
                    &manifest,
                    &manifest.permissions,
                    &inputs,
                    Slot::ExtensionPage
                )
                .is_ok()
        );
    }

    #[test]
    fn buttons_have_unique_bounded_ids_and_only_owner_action_slots() {
        let manifest = manifest();
        let parse = |view: Value, slot| {
            Outputs::parse(
                &json!({"views":[{"slot":slot,"view":view}]}).to_string(),
                &manifest,
                &manifest.permissions,
                slot,
            )
        };
        let button = json!({"type":"button","label":"Run","action":"refresh"});
        assert!(parse(button.clone(), Slot::ExtensionPage).is_ok());
        assert!(parse(button.clone(), Slot::RecordDetails).is_err());
        assert!(
            parse(
                json!({"type":"stack","children":[button.clone(),button]}),
                Slot::ExtensionPage
            )
            .is_err()
        );
        for invalid in [
            json!({"type":"button","label":"Run","action":"other/id"}),
            json!({"type":"button","label":" ","action":"refresh"}),
            json!({"type":"button","label":"Run","action":"refresh","onclick":"native"}),
        ] {
            assert!(parse(invalid, Slot::ExtensionPage).is_err());
        }
    }

    #[test]
    fn sample_tab_claim_must_match_manifest() {
        let manifest = manifest();
        let mut source = json!({"manifest":manifest,"script":"function page(){return {}}","samples":[
            {"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"tab","tab":"assets"},"storage":{}},"expected":{}}
        ]});
        let parse = |value: &Value| crate::Package::parse(value.to_string().as_bytes());
        assert!(parse(&source).is_err());
        source["manifest"]["page_tab"] = json!("review");
        assert!(parse(&source).is_err());
        source["manifest"]["page_tab"] = json!("assets");
        assert!(parse(&source).is_ok());
        source["manifest"]["slots"] = json!(["review-sections"]);
        assert!(parse(&source).is_err());
    }
}
