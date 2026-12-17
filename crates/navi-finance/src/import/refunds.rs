//! A refund reverses spending on its own date. A link records the owner's
//! choice of purchase, never another posting or a mutation of that purchase.
use super::{Account, AccountKind, Candidate, Kind, Transaction, store::Draft};
use crate::repository::Error;
use navi_storage::sqlite::{Connection, params};
use std::collections::{HashMap, HashSet};

/// Simple purchases only. Splits, FX and transfers need manual classification.
fn amounts(t: &Transaction) -> Option<(&Account, i64, &Account)> {
    if t.postings.len() != 2 {
        return None;
    }
    let cash = t.own_postings().next()?;
    let expense = t
        .postings
        .iter()
        .find(|p| p.account.kind() == AccountKind::Expenses)?;
    Some((&cash.account, expense.amount, &expense.account))
}

pub fn category(purchase: &Transaction) -> Option<&Account> {
    amounts(purchase).map(|(_, _, category)| category)
}

/// The picker, confirmation, edits and restore share the same amount limit.
fn total_after(purchase: &Transaction, refund: &Transaction, returned: i64) -> Option<i64> {
    let (account, paid, _) = amounts(purchase)?;
    let (target, credit, _) = amounts(refund)?;
    if account != target || paid <= 0 || credit >= 0 || purchase.at > refund.at {
        return None;
    }
    returned.checked_sub(credit).filter(|total| *total <= paid)
}

pub fn links(c: &Connection, id: &str) -> Result<Vec<(String, String)>, Error> {
    let mut q = c.prepare(
        "SELECT refund_id, purchase_id FROM finance_refunds
         WHERE refund_id=?1 OR purchase_id=?1 ORDER BY refund_id",
    )?;
    Ok(q.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

pub(crate) fn insert(c: &Connection, refund: &str, purchase: &str) -> Result<(), Error> {
    c.execute(
        "INSERT INTO finance_refunds(refund_id,purchase_id) VALUES(?1,?2)",
        params![refund, purchase],
    )?;
    Ok(())
}

/// Balance already returned by linked refunds, including partial refunds.
pub fn returned(c: &Connection) -> Result<HashMap<String, i64>, Error> {
    let mut q = c.prepare(
        "SELECT r.purchase_id, sum(p.amount) FROM finance_refunds r
         JOIN finance_postings p ON p.transaction_id=r.refund_id
         WHERE p.amount>0 GROUP BY r.purchase_id",
    )?;
    Ok(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?)
}

pub fn candidates<'a>(
    draft: &'a Draft,
    rows: &'a [Candidate],
    i: usize,
    mut used: HashMap<String, i64>,
) -> Vec<&'a Transaction> {
    let Some(refund) = rows
        .get(i)
        .filter(|r| r.row.kind == Kind::Refund)
        .and_then(|r| r.transaction.as_ref())
    else {
        return vec![];
    };
    if refund.payee.trim().is_empty() {
        return vec![];
    }
    for (&j, id) in &draft.refunds {
        if j != i
            && let Some(row) = rows.get(j)
            && draft.is_selected(j, row)
        {
            let amount = used.entry(id.clone()).or_default();
            *amount = amount.saturating_add(row.row.amount.saturating_abs());
        }
    }
    let batch = rows
        .iter()
        .enumerate()
        .filter(|(j, c)| *j != i && draft.is_selected(*j, c))
        .filter_map(|(_, c)| c.transaction.as_ref());
    let mut options: Vec<_> = draft
        .journal
        .iter()
        .chain(batch)
        .filter(|t| {
            t.payee == refund.payee
                && total_after(t, refund, used.get(&t.id).copied().unwrap_or_default()).is_some()
        })
        .collect();
    options.sort_by_key(|t| std::cmp::Reverse(t.at));
    options
}

/// Check all proposed links in one pass. Only purchases that will actually
/// exist after confirmation may be used, including selected rows in this file.
pub fn check_selection(c: &Connection, draft: &Draft, rows: &[Candidate]) -> Result<(), Error> {
    if draft.refunds.is_empty() {
        return Ok(());
    }
    let mut used = returned(c)?;
    let batch = rows
        .iter()
        .enumerate()
        .filter(|(i, row)| draft.is_selected(*i, row))
        .filter_map(|(_, row)| row.transaction.as_ref());
    let entries: HashMap<_, _> = draft
        .journal
        .iter()
        .chain(batch)
        .map(|t| (t.id.as_str(), t))
        .collect();
    for (&i, id) in &draft.refunds {
        let row = rows.get(i).ok_or(Error::RecordChanged)?;
        if !draft.is_selected(i, row) {
            continue;
        }
        let refund = row.transaction.as_ref().ok_or(Error::RecordChanged)?;
        let purchase = entries.get(id.as_str()).ok_or(Error::RecordChanged)?;
        if row.row.kind != Kind::Refund
            || refund.payee.trim().is_empty()
            || purchase.payee != refund.payee
        {
            return Err(Error::RecordChanged);
        }
        let total = used.entry(id.clone()).or_default();
        *total = total_after(purchase, refund, *total).ok_or(Error::RecordChanged)?;
    }
    Ok(())
}

/// Check signed postings independently of the incoming SQLite constraints.
pub(crate) fn validate(c: &Connection, journal: &[Transaction]) -> Result<(), Error> {
    let mut query = c.prepare("SELECT refund_id,purchase_id FROM finance_refunds")?;
    let mut links = query.query([])?;
    let entries = std::cell::LazyCell::new(|| {
        journal
            .iter()
            .map(|t| (t.id.as_str(), t))
            .collect::<HashMap<_, _>>()
    });
    let mut seen = HashSet::new();
    let mut totals = HashMap::new();
    while let Some(link) = links.next()? {
        let (refund, purchase): (String, String) = (link.get(0)?, link.get(1)?);
        let r = entries.get(refund.as_str()).ok_or(Error::RecordChanged)?;
        let p = entries.get(purchase.as_str()).ok_or(Error::RecordChanged)?;
        if !seen.insert(refund) {
            return Err(Error::Invalid("duplicate refund link"));
        }
        let total = totals.entry(purchase).or_default();
        *total = total_after(p, r, *total).ok_or(Error::Invalid("invalid refund link"))?;
    }
    Ok(())
}
