//! Exact native account timeline, confined to a single selected account.

use std::collections::BTreeSet;

use jiff::{
    Span,
    civil::{Date, DateTime},
};
use serde::{Deserialize, Serialize};

use crate::{
    EntryPointKind, HoldingPeriod, Manifest, Page, PortfolioAccount, RouteParam, Scope,
    io::{civil, exact_integer, required_nullable},
    record_query::{exact_time, own_account},
};

/// The ordinary 64 KiB result bound covers both full history pages:
/// conservative maximum 58,000 compact bytes using 16 maximal activities
/// (2,219 bytes each), 16 maximal linked checks (927 each), account and trend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountDetailResult {
    pub day: String,
    pub account: PortfolioAccount,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<AccountPlan>,
    #[serde(deserialize_with = "required_nullable")]
    pub opening: Option<AccountOpening>,
    #[serde(deserialize_with = "required_nullable")]
    pub change_30d_minor: Option<String>,
    pub period: HoldingPeriod,
    /// Every day of the default month; at most 90 sampled days otherwise.
    pub trend: Vec<AccountBalancePoint>,
    pub can_backfill: bool,
    pub transactions: Page<AccountActivity>,
    pub checks: Page<AccountCheck>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum AccountPlan {
    Reserve {
        minor: String,
    },
    Repayment {
        due: String,
        statement: Option<String>,
        installments: Option<u16>,
        funding: Option<String>,
        payment: Option<AccountPayment>,
    },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountPayment {
    pub billed: String,
    pub paid: String,
    pub principal: String,
    pub interest: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountOpening {
    pub day: String,
    pub minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountBalancePoint {
    pub day: String,
    #[serde(deserialize_with = "required_nullable")]
    pub minor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountActivity {
    pub id: String,
    pub day: String,
    pub time: String,
    pub title: String,
    pub note: String,
    pub minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountCheck {
    pub id: String,
    pub day: String,
    pub checked_at: String,
    pub actual_minor: String,
    pub status: String,
    #[serde(deserialize_with = "required_nullable")]
    pub correction: Option<AccountCheckCorrection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountCheckCorrection {
    pub id: String,
    pub day: String,
    pub minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum AccountAction {
    CheckBalance {},
    BackfillOpening {},
    EditAccount {},
    Record {},
    Transfer {},
    ManagePlan {},
    PlanReminder {},
    OpenTransaction { id: String, day: String },
}

pub(crate) fn valid_account_detail_id(id: &str) -> bool {
    ["CNY", "HKD", "USD"]
        .into_iter()
        .any(|currency| own_account(id, currency))
}

/// The host only mounts this detail on an exact semantic feature route. An
/// independent native account contribution may read the selected account,
/// but cannot issue detail-owner commands or mount another contribution.
pub(crate) fn account_feature_id<'a>(manifest: &Manifest, scope: &'a Scope) -> Option<&'a str> {
    let Scope::Feature { route, params } = scope else {
        return None;
    };
    if manifest.entry_point(EntryPointKind::AccountDetail) != Some(route.as_str())
        || params.len() != 1
    {
        return None;
    }
    match params.get("id")? {
        RouteParam::Text(id) if valid_account_detail_id(id) => Some(id),
        _ => None,
    }
}

pub(crate) fn account_read_scope(manifest: &Manifest, scope: &Scope, id: &str) -> bool {
    account_feature_id(manifest, scope) == Some(id)
        || matches!(scope,Scope::Account{id:scoped} if scoped==id && valid_account_detail_id(scoped))
}

fn transaction_id(id: &str) -> bool {
    !id.trim().is_empty() && id.len() <= 180 && !id.chars().any(char::is_control)
}

fn observed_day(value: &str, today: Date) -> bool {
    civil(value).is_some_and(|date| date <= today)
}

fn display_text(value: &str, max: usize) -> bool {
    value.chars().count() <= max
        && !value
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
}

impl AccountDetailResult {
    pub fn check(&self, today: &str) -> Result<(), String> {
        let day = civil(&self.day)
            .filter(|_| self.day == today)
            .ok_or("account detail must describe today")?;
        self.account.check(day)?;
        if let Some(plan) = &self.plan {
            let minor = |v: &str| exact_integer(v) && v.parse::<i64>().is_ok_and(|v| v >= 0);
            let valid = match plan {
                AccountPlan::Reserve { minor: value } => {
                    self.account.kind == "asset" && minor(value) && value != "0"
                }
                AccountPlan::Repayment {
                    due,
                    statement,
                    installments,
                    funding,
                    payment,
                } => {
                    self.account.kind == "liability"
                        && civil(due).is_some()
                        && statement.is_some() != installments.is_some()
                        && statement
                            .as_deref()
                            .is_none_or(|d| observed_day(d, day) && d < due.as_str())
                        && installments.is_none_or(|n| n <= 600)
                        && funding
                            .as_ref()
                            .is_none_or(|s| !s.is_empty() && s.chars().count() <= 40)
                        && payment.as_ref().is_none_or(|p| {
                            [&p.billed, &p.paid, &p.principal, &p.interest]
                                .iter()
                                .all(|n| minor(n))
                        })
                }
            };
            if !valid {
                return Err("invalid account plan".into());
            }
        }
        if !own_account(&self.account.id, &self.account.currency)
            || (self.account.kind == "asset") != self.account.id.starts_with("资产")
        {
            return Err("invalid native account identity or purpose".into());
        }
        if self.opening.as_ref().is_some_and(|opening| {
            !observed_day(&opening.day, day) || !exact_integer(&opening.minor)
        }) {
            return Err("invalid account opening balance observation".into());
        }
        if self.can_backfill
            && (self.account.archived
                || self.opening.is_some()
                || self.account.checked_day.is_some())
        {
            return Err("account opening backfill is unavailable".into());
        }
        let month = self.period == HoldingPeriod::Month;
        if (month && self.trend.len() != 31) || !(1..=90).contains(&self.trend.len()) {
            return Err("account trend requires 31 consecutive or 90 sampled dates".into());
        }
        let first = if month {
            day.checked_sub(Span::new().days(30)).ok()
        } else {
            self.period.expected_start(day)
        };
        let mut observed = false;
        let mut previous = None;
        for point in &self.trend {
            let date = civil(&point.day).ok_or("invalid account trend date")?;
            let ordered = match previous {
                None => first.is_none_or(|first| first == date),
                Some(prior) if month => date.yesterday().ok() == Some(prior),
                Some(prior) => prior < date,
            };
            previous = Some(date);
            if !ordered
                || point
                    .minor
                    .as_ref()
                    .is_some_and(|minor| !exact_integer(minor))
                || (observed && point.minor.is_none())
            {
                return Err("account trend dates or observation continuity are invalid".into());
            }
            observed |= point.minor.is_some();
        }
        if previous != Some(day)
            || self.trend.last().and_then(|point| point.minor.as_ref())
                != self.account.balance_minor.as_ref()
        {
            return Err("account trend does not end at current observed balance".into());
        }
        let expected = self
            .trend
            .first()
            .and_then(|point| point.minor.as_ref())
            .zip(self.account.balance_minor.as_ref())
            .map(|(before, after)| {
                let before = i128::from(before.parse::<i64>().expect("checked amount"));
                let after = i128::from(after.parse::<i64>().expect("checked amount"));
                (after - before).to_string()
            });
        if month && self.change_30d_minor != expected
            || !self.change_30d_minor.as_deref().is_none_or(|change| {
                change
                    .parse::<i128>()
                    .is_ok_and(|n| n.to_string() == change)
            })
        {
            return Err("account 30-day change disagrees with observed endpoints".into());
        }
        self.transactions.check()?;
        let mut ids = BTreeSet::new();
        let mut previous = None;
        for row in &self.transactions.items {
            if !transaction_id(&row.id)
                || !ids.insert(&row.id)
                || !observed_day(&row.day, day)
                || !exact_time(&row.time)
                || !display_text(&row.title, 160)
                || !display_text(&row.note, 280)
                || !exact_integer(&row.minor)
            {
                return Err("invalid account activity row".into());
            }
            let order = (civil(&row.day).expect("checked date"), row.time.as_str());
            if previous.is_some_and(|prior| prior < order) {
                return Err("account activity must be newest first".into());
            }
            previous = Some(order);
        }
        self.checks.check()?;
        let mut ids = BTreeSet::new();
        let mut previous = None;
        for check in &self.checks.items {
            let effective = civil(&check.day)
                .filter(|date| *date <= day)
                .ok_or("invalid balance check day")?;
            let checked_at = check
                .checked_at
                .parse::<DateTime>()
                .ok()
                .filter(|at| at.to_string() == check.checked_at && at.date() >= effective)
                .ok_or("invalid balance check timestamp")?;
            if !transaction_id(&check.id)
                || !ids.insert(&check.id)
                || !exact_integer(&check.actual_minor)
            {
                return Err("invalid account balance check".into());
            }
            match (check.status.as_str(), &check.correction) {
                ("matched" | "unavailable", None) => {}
                ("adjusted", Some(correction))
                    if correction.id == check.id
                        && observed_day(&correction.day, day)
                        && exact_integer(&correction.minor) => {}
                _ => return Err("balance check status disagrees with linked correction".into()),
            }
            let order = (effective, checked_at);
            if previous.is_some_and(|prior| prior < order) {
                return Err("account balance checks must be newest first".into());
            }
            previous = Some(order);
        }
        let earliest_evidence = self
            .opening
            .iter()
            .map(|opening| opening.day.as_str())
            .chain(self.account.checked_day.as_deref())
            .chain(self.transactions.items.iter().map(|row| row.day.as_str()))
            .chain(self.checks.items.iter().map(|row| row.day.as_str()))
            .filter_map(civil)
            .min();
        if earliest_evidence.is_some_and(|first| {
            self.trend.iter().any(|point| {
                point.minor.is_none() && civil(&point.day).is_some_and(|day| day >= first)
            })
        }) {
            return Err("account trend hides a known observation".into());
        }
        Ok(())
    }
}

impl AccountAction {
    pub(crate) fn check(&self, today: Option<Date>) -> Result<(), String> {
        if let Self::OpenTransaction { id, day } = self
            && (!transaction_id(id)
                || !civil(day).is_some_and(|date| today.is_none_or(|today| date <= today)))
        {
            return Err("invalid account transaction identity or date".into());
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{Command, Inputs, PageRequest, Permission, Query};
    use serde_json::{Value, json};

    pub(crate) fn manifest() -> Manifest {
        Manifest::parse(r#"{"id":"asset","name":"Assets","version":"1.0.0","api":"4","slots":["extension-page","account-details"],"page_tab":"assets","permissions":["read-portfolio","read-account-details"],"routes":[{"id":"account","title":"Account","params":{"id":"text"}},{"id":"other","title":"Other","params":{"id":"text"}}],"entry_points":[{"kind":"account-detail","route":"account"}]}"#).unwrap()
    }

    fn feature(id: &str) -> Scope {
        Scope::Feature {
            route: "account".into(),
            params: [("id".into(), RouteParam::Text(id.into()))]
                .into_iter()
                .collect(),
        }
    }

    fn result() -> AccountDetailResult {
        let today = civil("2026-12-06").unwrap();
        let trend: Vec<_> = (0..=30)
            .map(|offset| {
                json!({"day":today.checked_sub(Span::new().days(30-offset)).unwrap().to_string(),
            "minor":if offset==30 {i64::MAX.to_string()}else{i64::MIN.to_string()}})
            })
            .collect();
        serde_json::from_value(json!({
            "day":"2026-12-06","account":{"id":"资产:银行卡","name":"银行卡","currency":"CNY","balance_minor":"9223372036854775807","kind":"asset","purpose":"bank","archived":false,"checked_day":"2026-12-05","fx_day":"2026-12-06","fx_source":"base"},
            "opening":{"day":"2026-01-01","minor":"-9223372036854775808"},"change_30d_minor":"18446744073709551615","period":"month","trend":trend,"can_backfill":false,
            "transactions":{"offset":0,"limit":16,"total":1,"items":[{"id":"check-1","day":"2026-12-05","time":"23:59:59","title":"Balance check","note":"Native memo\nsecond line","minor":"100"}]},
            "checks":{"offset":0,"limit":16,"total":1,"items":[{"id":"check-1","day":"2026-12-05","checked_at":"2026-12-06T09:30:05.123","actual_minor":"100","status":"adjusted","correction":{"id":"check-1","day":"2026-12-05","minor":"100"}}]}
        })).unwrap()
    }

    #[test]
    fn account_detail_checks_exact_observations_history_and_provenance() {
        let good = result();
        good.check("2026-12-06").unwrap();
        let wire = serde_json::to_value(&good).unwrap();
        for (pointer, bad) in [
            ("/day", json!("2026-12-05")),
            ("/account/id", json!("收入:Salary")),
            ("/account/currency", json!("USD")),
            ("/account/kind", json!("liability")),
            ("/account/purpose", json!("loan")),
            ("/opening/day", json!("2026-12-07")),
            ("/opening/minor", json!("01")),
            ("/change_30d_minor", json!("18446744073709551614")),
            ("/trend/0/day", json!("2026-11-07")),
            ("/trend/30/minor", json!("0")),
            ("/trend/1/minor", Value::Null),
            ("/can_backfill", json!(true)),
            ("/transactions/items/0/day", json!("2026-12-07")),
            ("/transactions/items/0/time", json!("23:59")),
            ("/transactions/items/0/note", json!("x".repeat(281))),
            ("/transactions/items/0/title", json!("x".repeat(161))),
            ("/transactions/items/0/note", json!("x\0y")),
            ("/checks/items/0/checked_at", json!("2026-12-04T10:00:00")),
            ("/checks/items/0/status", json!("matched")),
            ("/checks/items/0/correction/id", json!("foreign")),
        ] {
            let mut changed = wire.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(
                serde_json::from_value::<AccountDetailResult>(changed)
                    .unwrap()
                    .check("2026-12-06")
                    .is_err(),
                "{pointer}"
            );
        }
        let mut year = good.clone();
        year.period = HoldingPeriod::Year;
        year.trend = [("2025-12-06", "5"), ("2026-06-01", "7")]
            .map(|(day, minor)| AccountBalancePoint {
                day: day.into(),
                minor: Some(minor.into()),
            })
            .into();
        year.trend.push(good.trend[30].clone());
        year.check("2026-12-06").unwrap();
        for index in 0..3 {
            let mut gap = year.clone();
            gap.trend.remove(index);
            assert_eq!(gap.check("2026-12-06").is_ok(), index == 1);
        }
        year.trend.swap(0, 1);
        assert!(year.check("2026-12-06").is_err());
        let mut missing = wire;
        missing["trend"][0].as_object_mut().unwrap().remove("minor");
        assert!(serde_json::from_value::<AccountDetailResult>(missing).is_err());
        let mut unknown = good.clone();
        unknown.account.balance_minor = None;
        unknown.account.checked_day = None;
        unknown.opening = None;
        unknown.change_30d_minor = None;
        unknown.transactions.total = 0;
        unknown.transactions.items.clear();
        unknown.checks.total = 0;
        unknown.checks.items.clear();
        unknown.can_backfill = true;
        for point in &mut unknown.trend {
            point.minor = None;
        }
        assert!(unknown.check("2026-12-06").is_ok());
        let mut partial = good;
        partial.trend[0].minor = None;
        partial.change_30d_minor = None;
        assert!(
            partial.check("2026-12-06").is_err(),
            "known opening predates trend"
        );
        partial.opening = None;
        assert!(partial.check("2026-12-06").is_ok());
    }

    #[test]
    fn detail_query_and_actions_require_exact_semantic_or_read_only_account_scope() {
        let manifest = manifest();
        let grants = [Permission::ReadPortfolio, Permission::ReadAccountDetails];
        let id = "资产:银行卡";
        let page = PageRequest {
            offset: 0,
            limit: 16,
        };
        let query = Query::AccountDetail {
            id: id.into(),
            period: HoldingPeriod::Month,
            transactions: page,
            checks: page,
        };
        let command = Command::AccountAction {
            id: id.into(),
            target: AccountAction::CheckBalance {},
        };
        let ask = Command::AskAsset {
            question: crate::AssetQuestion::Reconcile { id: id.into() },
            currency: Default::default(),
            from: "2026-12-01".into(),
            to: "2026-12-06".into(),
        };
        for (scope, can_read, can_act) in [
            (feature(id), true, true),
            (Scope::Account { id: id.into() }, true, false),
            (feature("资产:Other"), false, false),
            (
                Scope::Account {
                    id: "资产:Other".into(),
                },
                false,
                false,
            ),
            (
                Scope::Feature {
                    route: "other".into(),
                    params: [("id".into(), RouteParam::Text(id.into()))]
                        .into_iter()
                        .collect(),
                },
                false,
                false,
            ),
            (Scope::Page, false, false),
            (
                Scope::Tab {
                    tab: crate::PageTab::Assets,
                },
                false,
                false,
            ),
        ] {
            let inputs = Inputs {
                today: "2026-12-06".into(),
                scope,
                ..Default::default()
            };
            assert_eq!(
                query.check_context(&manifest, &grants, &inputs).is_ok(),
                can_read
            );
            assert_eq!(
                command.check_context(&manifest, &grants, &inputs).is_ok(),
                can_act
            );
            assert_eq!(
                ask.check_context(&manifest, &grants, &inputs).is_ok(),
                can_act
            );
            for denied in [&grants[..1], &grants[1..]] {
                assert!(ask.check_context(&manifest, denied, &inputs).is_err());
                assert!(query.check_context(&manifest, denied, &inputs).is_err());
                assert!(command.check_context(&manifest, denied, &inputs).is_err());
            }
        }
        let mut independent = manifest.clone();
        independent.entry_points.clear();
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Account { id: id.into() },
            ..Default::default()
        };
        assert!(query.check_context(&independent, &grants, &inputs).is_ok());
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: feature(id),
            ..Default::default()
        };
        for day in ["2026-12-07", "2026-12-6"] {
            let command = Command::AccountAction {
                id: id.into(),
                target: AccountAction::OpenTransaction {
                    id: "txn".into(),
                    day: day.into(),
                },
            };
            assert!(command.check_context(&manifest, &grants, &inputs).is_err());
        }
        assert!(
            serde_json::from_value::<AccountAction>(
                json!({"type":"check-balance","day":"2026-12-06"})
            )
            .is_err()
        );
    }

    #[test]
    fn maximal_account_history_pages_fit_ordinary_query_result_bound() {
        let mut result = result();
        result.transactions.items = (0..16)
            .map(|index| AccountActivity {
                id: format!("{}{:02}", "\"".repeat(178), index),
                day: "2026-12-05".into(),
                time: "23:59:59".into(),
                title: "🌿".repeat(160),
                note: "🌿".repeat(280),
                minor: i64::MIN.to_string(),
            })
            .collect();
        result.transactions.total = 16;
        result.checks.items = (0..16)
            .map(|index| {
                let id = format!("{}{:02}", "\"".repeat(178), index);
                AccountCheck {
                    id: id.clone(),
                    day: "2026-12-05".into(),
                    checked_at: "2026-12-06T09:30:05.123456789".into(),
                    actual_minor: i64::MIN.to_string(),
                    status: "adjusted".into(),
                    correction: Some(AccountCheckCorrection {
                        id,
                        day: "2026-12-05".into(),
                        minor: i64::MIN.to_string(),
                    }),
                }
            })
            .collect();
        result.checks.total = 16;
        result.check("2026-12-06").unwrap();
        assert!(serde_json::to_vec(&result).unwrap().len() < 64 * 1024);
    }
}
