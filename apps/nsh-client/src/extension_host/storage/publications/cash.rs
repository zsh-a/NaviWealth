//! A schedule is a local publication, not permission to inspect another
//! extension's storage. Reject ambiguous sources rather than add forecasts.
use super::*;
use navi_extensions::{CashProvider, CashPublication, FixedKind};
use navi_finance::forecast::{Fixed, Kind};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Schedule {
    pub lead_days: u8,
    pub items: Arc<Vec<Fixed>>,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            lead_days: 3,
            items: Arc::default(),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct CashSource {
    pub state: CashProvider,
    pub owner: Option<String>,
    pub schedule: Schedule,
}

pub(super) fn sharing(owner: &Extension) -> bool {
    owner.granted.contains(&Permission::PublishCashPlans)
        && owner.granted.contains(&Permission::ReadFinance)
}

pub(super) fn publication(
    value: serde_json::Value,
    today: &str,
    references: &std::collections::BTreeMap<Account, String>,
) -> Result<(Schedule, Vec<Suggestion>), String> {
    let data: CashPublication = serde_json::from_value(value).map_err(|e| e.to_string())?;
    if data.plans.len() > 512 || !matches!(data.lead_days, 1 | 3 | 7) {
        return Err("invalid payment calendar".into());
    }
    let accounts = references
        .iter()
        .map(|(account, key)| (key.as_str(), account))
        .collect::<std::collections::HashMap<_, _>>();
    let mut keys = HashSet::new();
    let mut items = vec![];
    for p in data.plans {
        let due = p
            .due
            .parse::<jiff::civil::Date>()
            .map_err(|_| "invalid due date")?;
        let positive = |s: &str| {
            s.parse::<i64>()
                .ok()
                .filter(|n| *n > 0 && n.to_string() == s)
                .ok_or("invalid scheduled amount")
        };
        let cash = |id: &str| {
            accounts
                .get(id)
                .map(|account| (*account).clone())
                .or_else(|| {
                    Account::parse(id)
                        .ok()
                        .filter(|a| a.as_str() == id && !references.contains_key(a))
                })
                .filter(|a| a.is_cash() && a.currency() == navi_finance::currency::Currency::CNY)
                .ok_or("invalid cash account")
        };
        let amount = positive(&p.minor)?;
        let first_amount = p.first_minor.as_deref().map(positive).transpose()?;
        let account = p.account.as_deref().map(cash).transpose()?;
        let debt = p.debt.as_deref().map(cash).transpose()?;
        let end = p
            .end
            .as_deref()
            .map(|value| {
                value
                    .parse::<jiff::civil::Date>()
                    .ok()
                    .filter(|d| *d >= due && d.to_string() == value)
                    .ok_or("invalid plan end")
            })
            .transpose()?;
        if p.key.is_empty()
            || p.key.len() > 120
            || p.key.chars().any(char::is_control)
            || !keys.insert(p.key.clone())
            || p.name.trim().is_empty()
            || p.name.chars().count() > 80
            || p.name.chars().any(char::is_control)
            || p.due.as_str() < today
            || due.to_string() != p.due
            || !(1..=31).contains(&p.anchor)
            || !matches!(p.cycle, 1 | 3 | 12)
            || account.as_ref().is_some_and(|a| {
                a.kind() == AccountKind::Liabilities && p.kind != FixedKind::Expense
            })
            || debt.as_ref().is_some_and(|d| {
                p.kind != FixedKind::Repayment || d.kind() != AccountKind::Liabilities
            })
        {
            return Err("invalid fixed payment".into());
        }
        items.push(Fixed {
            key: p.key,
            name: p.name,
            kind: match p.kind {
                FixedKind::Expense => Kind::Expense,
                FixedKind::Income => Kind::Income,
                FixedKind::Repayment => Kind::Repayment,
            },
            account,
            debt,
            amount,
            first_amount,
            end,
            due,
            months: p.cycle,
            anchor: p.anchor,
        });
    }
    Ok((
        Schedule {
            lead_days: data.lead_days,
            items: Arc::new(items),
        },
        data.suggestions,
    ))
}

/// A revoked grant, provider replacement or changed input invalidates every
/// output immediately, even while the next publication is being computed.
pub(crate) fn cash_source() -> CashSource {
    let modules = installed();
    let mut active = modules.iter().filter(|e| e.enabled && sharing(e));
    let mut source = CashSource {
        state: CashProvider::Missing,
        owner: None,
        schedule: Schedule::default(),
    };
    let Some(owner) = active.next() else {
        if let Some(e) = modules
            .iter()
            .find(|e| e.manifest().id == "subs")
            .or_else(|| {
                modules.iter().find(|e| {
                    e.manifest()
                        .permissions
                        .contains(&Permission::PublishCashPlans)
                })
            })
        {
            source.owner = Some(e.manifest().id.clone());
            source.state = if !e.enabled {
                CashProvider::Disabled
            } else if !e
                .manifest()
                .permissions
                .contains(&Permission::PublishCashPlans)
            {
                CashProvider::Update
            } else {
                CashProvider::Permission
            };
        }
        return source;
    };
    if active.next().is_some() {
        source.state = CashProvider::Conflict;
        return source;
    }
    source.owner = Some(owner.manifest().id.clone());
    source.state = cache().with(|c| {
        let Some(p) = c.0.iter().find(|p| {
            p.slot == Slot::TodaySuggestions
                && p.owner == owner.manifest().id
                && available(p).is_some()
        }) else {
            return CashProvider::Pending;
        };
        if p.pending {
            return CashProvider::Pending;
        }
        if let Some(schedule) = &p.schedule
            && !p.failed
        {
            source.schedule = schedule.clone();
            CashProvider::Ready
        } else {
            CashProvider::Failed
        }
    });
    source
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_whole_well_formed_schedules_are_published() {
        let plan = json!({"name":"Rent","kind":"expense","minor":"250000","cycle":1,"anchor":5,"due":"2027-01-05","account":"资产:Bank","key":"rent"});
        let data = json!({"lead_days":7,"suggestions":[],"plans":[plan]});
        let check = |v| publication(v, "2027-01-01", &Default::default());
        let renamed = Account::parse("资产:Renamed").unwrap();
        let refs = [
            (renamed.clone(), "资产:Bank".to_owned()),
            (Account::parse("资产:Bank").unwrap(), "@new".to_owned()),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            publication(data.clone(), "2027-01-01", &refs)
                .unwrap()
                .0
                .items[0]
                .account,
            Some(renamed)
        );
        assert_eq!(check(data.clone()).unwrap().0.items[0].amount, 250_000);
        for (field, value) in [
            ("first_minor", json!("0")),
            ("end", json!("2027-01-04")),
            ("debt", json!("负债:Card")),
        ] {
            let mut invalid = data.clone();
            invalid["plans"][0][field] = value;
            assert!(check(invalid).is_err(), "{field}");
        }
        for (path, value) in [
            ("/plans/0/minor", json!("0")),
            ("/plans/0/cycle", json!(0)),
            ("/plans/0/due", json!("2026-12-31")),
            ("/plans/0/anchor", json!(32)),
            ("/plans/0/account", json!("资产/USD:Bank")),
            ("/plans/0/key", json!("")),
            ("/plans", json!([plan, plan])),
            ("/lead_days", json!(10)),
        ] {
            let mut invalid = data.clone();
            *invalid.pointer_mut(path).unwrap() = value;
            assert!(check(invalid).is_err(), "{path}");
        }
    }
}
