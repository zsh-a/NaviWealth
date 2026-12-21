//! Local threshold crossings. React to committed observations, never poll a feed.
use crate::{
    features::{finance::ledger, health::weights},
    i18n::catalog::copy,
    infrastructure::{clock, database as db, tasks},
};
pub(crate) mod ui;
use navi_finance::{
    currency::{Currency, rate_in},
    holdings,
    review::{FlowKind, flow_in},
};
use nsh_core::prelude::*;
use rusqlite::params;
use serde_json::{Value, json};

#[derive(Clone, PartialEq, Default)]
struct State(Option<Panel>);
#[derive(Clone, PartialEq)]
enum Panel {
    List,
    Choose,
    Draft(String, String, bool, bool),
}
#[derive(Default, Clone, PartialEq)]
struct Revision(u64);
fn changed() {
    global::<Revision>().update(|v| v.0 += 1);
}
fn show(p: Panel) {
    global::<State>().set(State(Some(p)))
}
pub(crate) fn open() {
    show(Panel::List)
}
pub(crate) fn price(id: &str) {
    show(Panel::Draft(
        format!("price:{id}"),
        String::new(),
        true,
        false,
    ))
}
fn metrics() -> Vec<(String, String)> {
    let mut rows = vec![
        (
            "wealth".into(),
            copy("Net worth · CNY", "净资产 · 元").into(),
        ),
        (
            "spending".into(),
            copy("Month spending · CNY", "本月支出 · 元").into(),
        ),
        (
            "budget".into(),
            copy("Budget used · %", "预算使用 · %").into(),
        ),
        (
            "weight".into(),
            copy("7-day weight · kg", "近七日平均体重 · kg").into(),
        ),
        ("USD".into(), "USD / CNY".into()),
        ("HKD".into(), "HKD / CNY".into()),
    ];
    for account in ledger::accounts_snapshot().iter().filter(|a| a.is_cash()) {
        rows.push((
            format!("account:{account}"),
            format!("{} · {}", copy("Balance", "余额"), account),
        ));
    }
    for sec in &ledger::holdings_snapshot().securities {
        rows.push((
            format!("share:{}", sec.id),
            format!("{} · {} %", sec.name, copy("Portfolio weight", "持仓占比")),
        ));
        rows.push((
            format!("price:{}", sec.id),
            format!("{} · {}", sec.name, sec.currency().code()),
        ));
    }
    rows
}
fn observed(metric: &str) -> Option<i64> {
    let day = clock::today();
    match metric {
        "weight" => navi_health::weight::records::trend_weight(&weights::snapshot(), day)
            .map(|v| (v * 1_000_000.).round() as i64),
        key if key.starts_with("account:") => {
            let account =
                navi_finance::account::Account::parse(key.strip_prefix("account:")?).ok()?;
            let entries = ledger::transactions_snapshot();
            let checks = ledger::checks_snapshot();
            let basis = crate::features::finance::portfolio::current::balance_dates(
                &entries, &checks, day.0,
            );
            basis.get(&account)?;
            let balances = navi_finance::journal::own_balances_checked(
                entries.iter().filter(|t| t.at.date() <= day.0),
            )
            .ok()?;
            balances
                .get(&account)
                .copied()
                .unwrap_or_default()
                .checked_mul(10_000)
        }
        key if key.starts_with("share:") => {
            let id = key.strip_prefix("share:")?;
            let book = ledger::holdings_snapshot();
            let rates = ledger::rates_snapshot();
            let mut total = 0i128;
            let mut part = 0i128;
            for s in &book.securities {
                let p = book.position(s, day.0).ok()?;
                if p.quantity == 0 {
                    continue;
                }
                let fx = rate_in(&rates, s.currency(), day.0)?;
                let value =
                    i128::from(navi_finance::currency::convert_to_cny(p.value?, fx.rate).ok()?);
                if s.id == id {
                    part = value;
                }
                total += value;
            }
            i64::try_from((part * 100_000_000).checked_div(total)?).ok()
        }
        "wealth" => {
            let book = ledger::holdings_snapshot();
            for s in &book.securities {
                let p = book.position(s, day.0).ok()?;
                if p.quantity > 0 && p.quote.is_none() {
                    return None;
                }
            }
            let entries = ledger::transactions_snapshot();
            let checks = ledger::checks_snapshot();
            let basis = crate::features::finance::portfolio::current::balance_dates(
                &entries, &checks, day.0,
            );
            if entries.is_empty()
                || entries
                    .iter()
                    .filter(|t| t.at.date() <= day.0)
                    .flat_map(|t| t.own_postings())
                    .any(|p| p.account.is_cash() && !basis.contains_key(&p.account))
            {
                return None;
            }
            let view = book
                .overview_with_rates(&entries, day.0, &ledger::rates_snapshot())
                .ok()?;
            view.missing
                .is_empty()
                .then_some(view.snapshot.net)?
                .checked_mul(10000)
        }
        "USD" | "HKD" => {
            rate_in(&ledger::rates_snapshot(), Currency::parse(metric)?, day.0).map(|r| r.rate)
        }
        "budget" | "spending" => {
            let flow = flow_in(
                &ledger::transactions_snapshot(),
                day.0.first_of_month(),
                day.0,
                Currency::CNY,
                FlowKind::Spending,
            );
            if flow.records == 0 {
                return None;
            }
            i64::try_from(if metric == "budget" {
                flow.total * 100_000_000 / i128::from(ledger::monthly_budget().filter(|v| *v > 0)?)
            } else {
                flow.total * 10_000
            })
            .ok()
        }
        _ => {
            let id = metric.strip_prefix("price:")?;
            ledger::holdings_snapshot()
                .quotes
                .iter()
                .filter(|q| q.security == id && q.day <= day.0)
                .max_by_key(|q| q.day)
                .map(|q| q.price)
        }
    }
}
struct Alert {
    id: i64,
    metric: String,
    threshold: i64,
    above: bool,
    recurring: bool,
    notify: bool,
    matched: bool,
    fired: Option<String>,
}
impl Alert {
    fn transition(&self, value: Option<i64>) -> Option<bool> {
        if self.fired.is_some() && !self.recurring {
            return None;
        }
        let matched = if self.above {
            value? >= self.threshold
        } else {
            value? <= self.threshold
        };
        (matched != self.matched).then_some(matched)
    }
}
fn rules() -> rusqlite::Result<Vec<Alert>> {
    let _ = global::<Revision>().get();
    db::with(|c| {
        c.prepare(
            "SELECT id,metric,threshold,above,recurring,notify,matched,fired
                   FROM condition_alerts ORDER BY fired DESC,id DESC",
        )?
        .query_map([], |row| {
            Ok(Alert {
                id: row.get(0)?,
                metric: row.get(1)?,
                threshold: row.get(2)?,
                above: row.get(3)?,
                recurring: row.get(4)?,
                notify: row.get(5)?,
                matched: row.get(6)?,
                fired: row.get(7)?,
            })
        })?
        .collect()
    })
    .unwrap_or(Err(rusqlite::Error::QueryReturnedNoRows))
}
fn evaluate() {
    let Ok(rows) = rules() else {
        return;
    };
    let mut notify = false;
    let mut updated = false;
    for rule in rows {
        let Some(matched) = rule.transition(observed(&rule.metric)) else {
            continue;
        };
        let saved = db::with(|c| {
            c.execute(
                "UPDATE condition_alerts SET matched=?1,fired=CASE WHEN ?1 THEN ?2 ELSE fired END
                 WHERE id=?3 AND matched<>?1",
                params![matched, clock::today().to_string(), rule.id],
            )
        });
        if matches!(saved, Some(Ok(1))) {
            updated = true;
            notify |= matched && rule.notify;
        }
    }
    if updated {
        changed();
    }
    if notify {
        tasks::spawn_app(async {
            let _ = host_call("alerts.post", Value::Null).await;
        });
    }
}
pub(crate) fn propose(_: &str, args: &Value) -> Result<Value, String> {
    let invalid = "invalid_arguments";
    let metric = args["metric"].as_str().ok_or(invalid)?;
    if global::<State>().get_untracked().0.is_some() {
        return Err("alert_review_open".into());
    }
    if metric == "manage" {
        open();
    } else {
        let key = match metric {
            "price" | "share" => format!("{metric}:{}", args["security"].as_str().ok_or(invalid)?),
            "account" => format!("account:{}", args["account"].as_str().ok_or(invalid)?),
            _ => metric.to_string(),
        };
        if !metrics().iter().any(|(k, _)| *k == key) {
            return Err(invalid.into());
        }
        let threshold = args["threshold"]
            .as_str()
            .filter(|v| holdings::parse_units(v).is_some_and(|n| n > 0))
            .ok_or(invalid)?;
        show(Panel::Draft(
            key,
            threshold.into(),
            args["above"].as_bool().ok_or(invalid)?,
            args["recurring"].as_bool().unwrap_or(false),
        ));
    }
    Ok(json!({"status":"awaiting_owner","saved":false}))
}

pub(crate) fn fired_today() -> bool {
    let _ = global::<Revision>().get();
    matches!(
        db::with(|c| c.query_row(
            "SELECT EXISTS(SELECT 1 FROM condition_alerts WHERE fired=?1)",
            [clock::today().to_string()],
            |r| r.get::<_, bool>(0)
        )),
        Some(Ok(true))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_samples_do_not_rearm_a_recurring_rule() {
        let mut rule = Alert {
            id: 1,
            metric: "price:s".into(),
            above: false,
            threshold: 25,
            notify: false,
            matched: false,
            fired: None,
            recurring: true,
        };
        assert_eq!(rule.transition(Some(25)), Some(true));
        rule.matched = true;
        rule.fired = Some("2026-11-20".into());
        assert_eq!(rule.transition(None), None);
        assert_eq!(rule.transition(Some(24)), None);
        assert_eq!(rule.transition(Some(26)), Some(false));
        rule.recurring = false;
        assert_eq!(rule.transition(Some(26)), None);
    }
}
