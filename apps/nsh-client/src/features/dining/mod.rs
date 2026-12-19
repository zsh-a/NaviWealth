//! Owner-confirmed joins. No journal postings or meals are written by linking.

use crate::infrastructure::database as db;
use navi_finance::{journal::Transaction, money::shared_cost};
use nsh_core::prelude::*;
use rusqlite::{Connection, OptionalExtension, params};

pub(crate) mod report;
pub(crate) mod ui;

#[derive(Default, Clone, PartialEq)]
struct Revision(u64);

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
        "SELECT EXISTS(SELECT 1 FROM complete_meal_days d WHERE NOT EXISTS(SELECT 1 FROM meals m WHERE m.day=d.day))
         OR EXISTS(SELECT 1 FROM dining_bills b WHERE b.diners NOT BETWEEN 1 AND 99 OR b.delivery NOT IN (0,1)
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

#[cfg(test)]
pub(crate) mod tests;
