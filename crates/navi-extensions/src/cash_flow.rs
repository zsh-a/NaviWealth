//! One calendar shared by the owner-selected Assets page and Today.
//! A publisher only supplies its own confirmed schedules. It receives no
//! repayment, oversight, or ledger-write authority in exchange.
use crate::{EntryPointKind, Manifest, Page, RouteParam, Scope, Suggestion, io::required_nullable};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FixedKind {
    Expense,
    Income,
    Repayment,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CashPlan {
    pub key: String,
    pub name: String,
    pub kind: FixedKind,
    #[serde(deserialize_with = "required_nullable")]
    pub account: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_minor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
    pub minor: String,
    pub due: String,
    pub cycle: u8,
    pub anchor: i8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CashPublication {
    pub suggestions: Vec<Suggestion>,
    pub lead_days: u8,
    pub plans: Vec<CashPlan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CashProvider {
    Missing,
    Disabled,
    Update,
    Permission,
    Pending,
    Ready,
    Failed,
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CashPoint {
    pub day: String,
    pub minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CashAccount {
    pub id: String,
    pub name: String,
    pub currency: String,
    #[serde(deserialize_with = "required_nullable")]
    pub checked_day: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub opening_minor: Option<String>,
    pub reserved_minor: String,
    #[serde(deserialize_with = "required_nullable")]
    pub closing_minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub low: Option<CashPoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub gap: Option<CashPoint>,
    pub count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CashEventKind {
    Income,
    Expense,
    Repayment,
    Debt,
    CardPurchase,
    Unbilled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CashEvent {
    pub day: String,
    pub name: String,
    pub kind: CashEventKind,
    pub currency: String,
    #[serde(deserialize_with = "required_nullable")]
    pub minor: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub debt: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub plan_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CashRiskResult {
    #[serde(deserialize_with = "required_nullable")]
    pub account: Option<CashAccount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CashFlowResult {
    pub today: String,
    pub through: String,
    pub provider: CashProvider,
    #[serde(deserialize_with = "required_nullable")]
    pub selected: Option<CashAccount>,
    pub points: Vec<CashPoint>,
    pub accounts: Page<CashAccount>,
    pub events: Page<CashEvent>,
    pub unassigned: Page<CashEvent>,
}

pub(crate) fn valid_params(params: &std::collections::BTreeMap<String, RouteParam>) -> bool {
    let (Some(RouteParam::Text(id)), Some(RouteParam::Text(day))) =
        (params.get("id"), params.get("day"))
    else {
        return false;
    };
    params.len() == 2
        && (id.is_empty() || crate::account_detail::valid_account_detail_id(id))
        && (day.is_empty() || (!id.is_empty() && day.parse::<jiff::civil::Date>().is_ok()))
}

pub(crate) fn feature(manifest: &Manifest, scope: &Scope) -> bool {
    matches!(scope, Scope::Feature { route, params }
        if manifest.entry_point(EntryPointKind::CashFlow) == Some(route.as_str()) && valid_params(params))
}
