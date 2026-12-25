//! Owner-confirmed joins. No journal postings or meals are written by linking.

use crate::infrastructure::database::{self as db, Store};
use navi_finance::{journal::Transaction, money::shared_cost};
use navi_storage::TableSpec;
use nsh_core::prelude::*;
use rusqlite::{Connection, OptionalExtension, params};

pub(crate) mod report;
pub(crate) mod ui;

#[derive(Default, Clone, PartialEq)]
struct Revision(u64);

pub(crate) fn revision() -> u64 {
    global::<Revision>().get_untracked().0
}

/// One bounded lookup per timeline page. Never collapse split bills or
/// purchases whose date differs from the saved meal.
pub(crate) fn timeline_links(
    ids: &[&str],
) -> Result<std::collections::BTreeMap<String, String>, String> {
    if ids.is_empty() {
        return Ok(Default::default());
    }
    let selected = serde_json::to_string(ids).map_err(|err| err.to_string())?;
    db::with(|db| -> rusqlite::Result<_> {
        let mut query = db.prepare_cached(
            "SELECT p.transaction_id, p.meal_id
             FROM meal_payments p
             JOIN dining_bills b USING(transaction_id)
             JOIN meals m ON m.id = p.meal_id
             JOIN finance_transactions t ON t.id = p.transaction_id
             WHERE p.transaction_id IN (SELECT value FROM json_each(?1))
               AND b.diners = 1 AND m.day = substr(t.at, 1, 10)
               AND NOT EXISTS (
                   SELECT 1 FROM meal_payments x
                   WHERE x.transaction_id = p.transaction_id AND x.meal_id <> p.meal_id
               )",
        )?;
        query
            .query_map([selected], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<std::collections::BTreeMap<String, String>>>()
    })
    .ok_or("database unavailable")?
    .map_err(|err| err.to_string())
}

pub(crate) fn observe_changes() {
    global::<Revision>().with(|_| ());
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Bill {
    pub payment: String,
    pub diners: u16,
    pub delivery: bool,
    pub meals: Vec<String>,
}

impl Bill {
    fn new(payment: String) -> Self {
        Self {
            payment,
            diners: 1,
            delivery: false,
            meals: vec![],
        }
    }

    fn cost(&self, paid: i64, meal: &str) -> Option<i64> {
        let index = self.meals.iter().position(|id| id == meal)?;
        shared_cost(paid, self.diners, self.meals.len(), index)
    }

    /// Store only the delta; the last unlink prunes the empty bill.
    fn replace(&self, c: &Connection, old: Option<&Bill>) -> rusqlite::Result<()> {
        if !self.meals.is_empty() {
            c.execute("INSERT INTO dining_bills(transaction_id,diners,delivery) VALUES(?1,?2,?3)
                ON CONFLICT(transaction_id) DO UPDATE SET diners=excluded.diners,delivery=excluded.delivery",
                params![self.payment,self.diners,self.delivery])?;
            for id in &self.meals {
                if old.is_none_or(|b| !b.meals.contains(id)) {
                    c.execute(
                        "INSERT INTO meal_payments(meal_id,transaction_id) VALUES(?1,?2)",
                        params![id, self.payment],
                    )?;
                }
            }
        }
        if let Some(old) = old {
            for id in &old.meals {
                if !self.meals.contains(id) {
                    c.execute(
                        "DELETE FROM meal_payments WHERE meal_id=?1 AND transaction_id=?2",
                        params![id, self.payment],
                    )?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn restore(
        &self,
        c: &Connection,
        removed_meal: Option<&str>,
    ) -> rusqlite::Result<()> {
        let mut remaining = self.clone();
        remaining
            .meals
            .retain(|id| removed_meal.is_some_and(|removed| removed != id));
        let expected = (!remaining.meals.is_empty()).then_some(&remaining);
        if for_payment(c, &self.payment)?.as_ref() != expected {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        self.replace(c, expected)
    }
}

/// Include both sides of a bill even when the charge and meal dates differ.
pub(crate) fn bills_in_window(
    from: navi_health::meal::Day,
    to: navi_health::meal::Day,
) -> Result<std::collections::BTreeMap<String, Bill>, String> {
    use std::collections::BTreeMap;
    db::with(|c| -> rusqlite::Result<_> {
            let mut q = c.prepare(
                "SELECT b.transaction_id,b.diners,b.delivery,l.meal_id
                 FROM dining_bills b JOIN meal_payments l USING(transaction_id)
                 WHERE b.transaction_id IN (
                    SELECT p.transaction_id FROM meals m JOIN meal_payments p ON m.id=p.meal_id
                    WHERE m.day BETWEEN ?1 AND ?2
                    UNION SELECT id FROM finance_transactions WHERE substr(at,1,10) BETWEEN ?1 AND ?2)
                 ORDER BY b.transaction_id,l.meal_id",
            )?;
            let mut rows = q.query([from.to_string(), to.to_string()])?;
            let mut bills = BTreeMap::new();
            while let Some(row) = rows.next()? {
                let payment: String = row.get(0)?;
                let bill = bills.entry(payment.clone()).or_insert(Bill {
                    payment,
                    diners: row.get(1)?,
                    delivery: row.get(2)?,
                    meals: vec![],
                });
                bill.meals.push(row.get(3)?);
            }
            Ok(bills)
        })
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())
}

/// Only compare explicit local times on the same day. Order is not evidence of identity.
pub(crate) fn minutes_from(a: Option<jiff::civil::Time>, b: Option<jiff::civil::Time>) -> i32 {
    let minute = |t: jiff::civil::Time| i32::from(t.hour()) * 60 + i32::from(t.minute());
    a.zip(b)
        .map_or(i32::MAX, |(a, b)| (minute(a) - minute(b)).abs())
}

pub(crate) fn meal_time(meal: &navi_health::meal::Meal) -> Option<jiff::civil::Time> {
    let logged = crate::infrastructure::clock::zoned(meal.logged_at_ms);
    if meal.occurrence == navi_health::meal::Occurrence::Logged && meal.day.0 != logged.date() {
        return None;
    }
    meal.occurrence.time(|| logged.time())
}

pub(crate) fn purchases(
    entries: &[Transaction],
    day: navi_health::meal::Day,
) -> impl DoubleEndedIterator<Item = &Transaction> {
    let start = entries.partition_point(|t| t.at.date() < day.0);
    let end = entries.partition_point(|t| t.at.date() <= day.0);
    entries[start..end]
        .iter()
        .filter(|t| t.purchase().is_some())
}

/// Rank before limiting results, including when the relevant purchase is older
/// than the last page of transactions. Ties keep newest first.
pub(crate) fn payment_candidates(
    entries: &[Transaction],
    day: navi_health::meal::Day,
    at: Option<jiff::civil::Time>,
) -> Vec<&Transaction> {
    let mut rows: Vec<_> = purchases(entries, day).rev().collect();
    let dining = navi_finance::account::defaults::expense("餐饮");
    rows.sort_by_key(|t| {
        let distance = minutes_from((!t.time_unknown).then(|| t.at.time()), at);
        (distance > 15, t.amount_in(&dining) <= 0, distance)
    });
    rows
}

/// Only the host supplies the transaction snapshot; a tool supplies an ID.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaymentProposal {
    pub entry: Transaction,
    pub diners: u16,
    pub delivery: bool,
}

impl PaymentProposal {
    pub(crate) fn valid(&self) -> bool {
        (1..=99).contains(&self.diners)
            && !self.entry.id.is_empty()
            && self.entry.purchase().is_some()
    }

    /// Never charge a matching purchase again alongside its own meal link.
    pub(crate) fn matches_expense(
        &self,
        day: navi_health::meal::Day,
        draft: &navi_finance::recognition::MoneyDraft,
    ) -> bool {
        use navi_finance::{money, recognition::Kind};
        let Some((unit, paid)) = self.entry.purchase() else {
            return false;
        };
        let same_account = draft
            .account
            .as_ref()
            .is_some_and(|account| self.entry.amount_in(account) == -paid);
        let payee = draft.payee.trim();
        let same_merchant =
            !payee.is_empty() && payee.eq_ignore_ascii_case(self.entry.payee.trim());
        draft.kind == Kind::Expense
            && day.0 == self.entry.at.date()
            && draft.currency == unit.code()
            && draft.amount.as_deref().and_then(|s| money::parse(s, false)) == Some(paid)
            && (same_account || same_merchant)
    }

    pub(crate) fn prepare(id: &str, diners: u16, delivery: bool) -> Result<Box<Self>, String> {
        let entry = super::finance::ledger::transactions_snapshot()
            .iter()
            .find(|t| t.id == id)
            .cloned()
            .ok_or("payment_unavailable")?;
        let proposal = Self {
            entry,
            diners,
            delivery,
        };
        if !proposal.valid() || !matches!(db::with(|c| for_payment(c, id)), Some(Ok(None))) {
            return Err("payment_unavailable".into());
        }
        Ok(Box::new(proposal))
    }

    pub(crate) fn link(
        &self,
        tx: &rusqlite::Transaction<'_>,
        meal: &str,
    ) -> rusqlite::Result<Bill> {
        if !self.valid() || for_payment(tx, &self.entry.id)?.is_some() {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        let bill = Bill {
            payment: self.entry.id.clone(),
            diners: self.diners,
            delivery: self.delivery,
            meals: vec![meal.to_owned()],
        };
        bill.replace(tx, None)?;
        Ok(bill)
    }
}

pub(crate) fn is_linked(id: &str) -> bool {
    matches!(db::with(|c| for_payment(c, id)), Some(Ok(Some(_))))
}

pub(crate) fn for_payment(c: &Connection, payment: &str) -> rusqlite::Result<Option<Bill>> {
    let state = c
        .query_row(
            "SELECT diners,delivery FROM dining_bills WHERE transaction_id=?1",
            [payment],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((diners, delivery)) = state else {
        return Ok(None);
    };
    let mut stmt =
        c.prepare("SELECT meal_id FROM meal_payments WHERE transaction_id=?1 ORDER BY meal_id")?;
    let meals = stmt
        .query_map([payment], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(Some(Bill {
        payment: payment.into(),
        diners,
        delivery,
        meals,
    }))
}

pub(crate) fn for_meal(c: &Connection, meal: &str) -> rusqlite::Result<Option<Bill>> {
    let payment: Option<String> = c
        .query_row(
            "SELECT transaction_id FROM meal_payments WHERE meal_id=?1",
            [meal],
            |r| r.get(0),
        )
        .optional()?;
    match payment {
        Some(id) => for_payment(c, &id),
        None => Ok(None),
    }
}

fn save(entry: &Transaction, expected: Option<&Bill>, next: &Bill) -> Result<(), String> {
    if next.payment != entry.id
        || entry.purchase().is_none()
        || !super::finance::ledger::transactions_snapshot().contains(entry)
    {
        return Err("payment changed".into());
    }
    db::with(|c| -> rusqlite::Result<()> {
        let tx = c.unchecked_transaction()?;
        if for_payment(&tx, &entry.id)?.as_ref() != expected {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        next.replace(&tx, expected)?;
        tx.commit()
    })
    .ok_or("database unavailable")?
    .map_err(|e| e.to_string())?;
    global::<Revision>().update(|v| v.0 += 1);
    Ok(())
}

pub(crate) fn validate(c: &Connection) -> Result<(), String> {
    let invalid: bool = c.query_row(
        "SELECT EXISTS(SELECT 1 FROM dining_bills b WHERE b.diners NOT BETWEEN 1 AND 99 OR b.delivery NOT IN (0,1)
            OR NOT EXISTS(SELECT 1 FROM meal_payments l WHERE l.transaction_id=b.transaction_id))",
        [],
        |r| r.get(0),
    ).map_err(|e| e.to_string())?;
    if invalid {
        return Err("invalid dining records".into());
    }
    let mut stmt = c
        .prepare("SELECT transaction_id FROM dining_bills")
        .map_err(|e| e.to_string())?;
    let mut ids = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<std::collections::HashSet<_>, _>>()
        .map_err(|e| e.to_string())?;
    if !ids.is_empty() {
        for payment in navi_finance::repository::transactions(c).map_err(|e| e.to_string())? {
            if payment.purchase().is_some() {
                ids.remove(&payment.id);
            }
        }
    }
    if !ids.is_empty() {
        return Err("invalid meal payment".into());
    }
    Ok(())
}

/// Meals joined to the purchases that paid for them. The history table holds
/// day confirmations from earlier releases and is kept for backups only.
pub(crate) const STORE: Store = Store {
    validate,
    ..Store::new(&[
        TableSpec::portable("meal_confirmation_history", "day"),
        TableSpec::portable("dining_bills", "transaction_id, diners, delivery"),
        TableSpec::portable("meal_payments", "meal_id, transaction_id"),
    ])
};

#[cfg(test)]
pub(crate) mod tests;
