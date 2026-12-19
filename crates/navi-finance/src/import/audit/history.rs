//! Evidence from owner-confirmed complete exports. The statement is a fixed
//! reference; differences are recomputed from the live journal, never replayed.
use super::{Account, Date, Draft, ExactMatch, Kind, Source, Transaction, reverse_range};
use crate::{
    import::store,
    repository::{self, Error},
    statement::Report,
};
use navi_storage::sqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    rows: Vec<Line>,
    ledger_only: Vec<Posting>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    reference: String,
    day: Date,
    amount: i64,
    name: String,
    expense: bool,
    captured: bool,
    prior: Option<Posting>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Posting {
    id: String,
    day: Date,
    // None means the payment was recorded against a different account.
    amount: Option<i64>,
}

impl Posting {
    fn matches(&self, day: Date, amount: i64) -> bool {
        self.day == day && self.amount == Some(amount)
    }

    fn of(t: &Transaction, account: &Account) -> Self {
        Self {
            id: t.id.clone(),
            day: t.at.date(),
            amount: t
                .own_postings()
                .find(|p| p.account == *account)
                .map(|p| p.amount),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    Unmatched,
    Different,
    LedgerOnly,
    NoCapture,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    pub day: Date,
    pub amount: i64,
    pub name: String,
    pub transaction: Option<String>,
    pub reason: Reason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconciliation {
    pub id: i64,
    pub provider: String,
    pub account: Account,
    pub first: Date,
    pub last: Date,
    pub checked: i64,
    pub total: usize,
    pub matched_then: usize,
    pub expenses: usize,
    pub captured: usize,
    pub changed: bool,
    pub outstanding: usize,
    pub differences: Vec<Difference>,
    pub uncaptured: Vec<Difference>,
}

fn label(name: &str) -> String {
    name.chars().take(80).collect()
}

struct Pending {
    day: Date,
    currency: String,
    amount: i64,
}

/// A posted file or a manual match is not capture evidence. Pending captures
/// must have the same provider reference, day, currency and signed amount.
fn pending(c: &Connection, provider: &str) -> Result<HashMap<String, Pending>, Error> {
    let mut query = c.prepare(
        "SELECT reference,body FROM finance_receipt_queue
        WHERE provider=?1 AND origin='capture'",
    )?;
    let mut result = HashMap::new();
    let mut items = query.query([provider])?;
    while let Some(item) = items.next()? {
        let report: Report = serde_json::from_str(&item.get::<_, String>(1)?)?;
        let [row] = report.rows.as_slice() else {
            return Err(Error::Invalid("capture evidence"));
        };
        result.insert(
            item.get(0)?,
            Pending {
                day: row.at.date(),
                currency: row.currency.clone(),
                amount: row.amount,
            },
        );
    }
    Ok(result)
}

/// The caller must explicitly confirm full coverage of the displayed dates.
/// Saving this comparison neither confirms nor discards the open review.
pub fn save(c: &Connection, draft: &Draft) -> Result<(), Error> {
    let tx = c.unchecked_transaction()?;
    if store::active(&tx)?.as_ref() != Some(draft)
        || repository::rules(&tx)? != draft.baseline_rules
    {
        return Err(Error::RecordChanged);
    }
    let rows = draft.review();
    let (first, last) = reverse_range(draft, &rows).ok_or(Error::Invalid("incomplete export"))?;
    let provider = draft.parsed.provider.key();
    let pending = pending(&tx, provider)?;
    let mut captured = tx
        .prepare(
            "SELECT transaction_id FROM finance_payment_proofs
        WHERE channel IN ('screen','notice','sms')",
        )?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<HashSet<_>, _>>()?;
    let mut groups = BTreeMap::<Account, Snapshot>::new();
    let mut seen = HashSet::new();
    for row in &rows {
        if !seen.insert(&row.id) {
            continue;
        }
        let account = draft
            .rules
            .resolve_method(&draft.parsed.provider, &row.method)
            .ok_or(Error::Invalid("missing account"))?;
        let prior = match row.exact {
            Some(ExactMatch::Journal(i)) => Some(Posting::of(&draft.journal[i], &account)),
            _ => None,
        };
        let expense = row.row.kind == Kind::Expense && row.row.amount < 0;
        let evidence = expense
            && (prior.as_ref().is_some_and(|p| {
                p.matches(row.row.at.date(), row.row.amount) && captured.remove(&p.id)
            }) || pending.get(&row.id).is_some_and(|receipt| {
                receipt.day == row.row.at.date()
                    && receipt.currency == row.row.currency
                    && receipt.amount == row.row.amount
            }));
        groups.entry(account).or_default().rows.push(Line {
            reference: row.id.clone(),
            day: row.row.at.date(),
            amount: row.row.amount,
            name: label(row.row.payee.as_deref().unwrap_or(&row.row.description)),
            expense,
            captured: evidence,
            prior,
        });
    }
    for (account, mut snapshot) in groups {
        let known = snapshot
            .rows
            .iter()
            .filter_map(|l| l.prior.as_ref().map(|p| p.id.as_str()))
            .collect();
        snapshot.ledger_only = extras(&draft.journal, provider, &account, first, last, &known)
            .map(|(posting, _)| posting)
            .collect();
        tx.execute(
            "INSERT INTO finance_reconciliations(provider,account,first_day,last_day,body)
            VALUES(?1,?2,?3,?4,?5)",
            params![
                provider,
                account.as_str(),
                first.to_string(),
                last.to_string(),
                serde_json::to_string(&snapshot)?
            ],
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn extras<'a>(
    journal: &'a [Transaction],
    provider: &'a str,
    account: &'a Account,
    first: Date,
    last: Date,
    known: &'a HashSet<&str>,
) -> impl Iterator<Item = (Posting, &'a str)> {
    journal.iter().filter_map(move |t| {
        if !(first..=last).contains(&t.at.date())
            || !matches!(&t.source,Source::Statement{provider:source,..} if source==provider)
            || known.contains(t.id.as_str())
        {
            return None;
        }
        let posting = Posting::of(t, account);
        posting.amount.map(|_| (posting, t.payee.as_str()))
    })
}

struct Saved {
    id: i64,
    provider: String,
    account: Account,
    first: Date,
    last: Date,
    checked: i64,
    snapshot: Snapshot,
}

fn read(row: &navi_storage::sqlite::Row<'_>) -> Result<Saved, Error> {
    let invalid = || Error::Invalid("invalid reconciliation");
    let account = row.get::<_, String>(2)?;
    let saved = Saved {
        id: row.get(0)?,
        provider: row.get(1)?,
        account: Account::parse(&account).map_err(|_| invalid())?,
        first: row.get::<_, String>(3)?.parse().map_err(|_| invalid())?,
        last: row.get::<_, String>(4)?.parse().map_err(|_| invalid())?,
        checked: row.get(5)?,
        snapshot: serde_json::from_str(&row.get::<_, String>(6)?)?,
    };
    let mut ids = HashSet::new();
    if saved.id <= 0
        || saved.checked < 0
        || saved.checked > 253_402_300_799
        || saved.provider.is_empty()
        || saved.provider.len() > 44
        || !saved
            .provider
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b':'))
        || !saved.account.is_cash()
        || saved.account.as_str() != account
        || saved.first > saved.last
        || saved.snapshot.rows.is_empty()
        || saved.snapshot.rows.len() > 100_000
        || saved.snapshot.rows.iter().any(|line| {
            line.reference.is_empty()
                // Generated ids also include the statement description, method and date.
                || line.reference.len() > 81 * 1024
                || !ids.insert(&line.reference)
                || !(saved.first..=saved.last).contains(&line.day)
                || line.name.chars().count() > 80
                || line.name.chars().any(|c| c.is_control() && c != '\t')
                || matches!(line.amount, 0 | i64::MIN)
                || (line.expense && line.amount >= 0)
                || (line.captured && !line.expense)
                || line
                    .prior
                    .as_ref()
                    .is_some_and(|p| p.id.is_empty() || matches!(p.amount, Some(0 | i64::MIN)))
        })
        || saved.snapshot.ledger_only.iter().any(|p| {
            p.id.is_empty()
                || !(saved.first..=saved.last).contains(&p.day)
                || matches!(p.amount, None | Some(0 | i64::MIN))
        })
    {
        return Err(invalid());
    }
    Ok(saved)
}

const SELECT: &str = "SELECT id,provider,account,first_day,last_day,checked,body
    FROM finance_reconciliations ORDER BY id DESC LIMIT ?1";

pub(crate) fn validate(c: &Connection) -> Result<(), Error> {
    let mut query = c.prepare(SELECT)?;
    let mut rows = query.query([-1])?;
    while let Some(row) = rows.next()? {
        read(row)?;
    }
    Ok(())
}

/// Read only the newest comparisons requested by the list. Resolve primary
/// and owner-linked identities in one pass, not one SQL query per file row.
pub fn recent(
    c: &Connection,
    limit: usize,
    detail: Option<i64>,
    detail_limit: usize,
) -> Result<Vec<Reconciliation>, Error> {
    let mut query = c.prepare(SELECT)?;
    let mut rows = query.query([limit as i64])?;
    let Some(first) = rows.next()? else {
        return Ok(vec![]);
    };
    let mut saved = read(first)?;
    let journal = repository::transactions(c)?;
    let mut index = HashMap::<String, HashMap<String, &Transaction>>::new();
    let mut by_id = HashMap::new();
    for t in &journal {
        by_id.insert(t.id.as_str(), t);
        if let Source::Statement { provider, id } = &t.source {
            index
                .entry(provider.clone())
                .or_default()
                .insert(id.clone(), t);
        }
    }
    let mut links =
        c.prepare("SELECT provider,reference,transaction_id FROM finance_receipt_links")?;
    let mut links = links.query([])?;
    while let Some(link) = links.next()? {
        let id: String = link.get(2)?;
        let entry = by_id.get(id.as_str()).ok_or(Error::RecordChanged)?;
        index
            .entry(link.get(0)?)
            .or_default()
            .insert(link.get(1)?, entry);
    }
    let mut result = Vec::new();
    loop {
        let max = if detail == Some(saved.id) {
            detail_limit
        } else {
            0
        };
        let refs = index.get(&saved.provider);
        result.push(saved.compare(&journal, refs, &by_id, max));
        let Some(row) = rows.next()? else { break };
        saved = read(row)?;
    }
    Ok(result)
}

impl Saved {
    fn compare(
        self,
        journal: &[Transaction],
        refs: Option<&HashMap<String, &Transaction>>,
        by_id: &HashMap<&str, &Transaction>,
        max: usize,
    ) -> Reconciliation {
        let mut report = Reconciliation {
            id: self.id,
            provider: self.provider,
            account: self.account,
            first: self.first,
            last: self.last,
            checked: self.checked,
            total: self.snapshot.rows.len(),
            matched_then: 0,
            expenses: 0,
            captured: 0,
            changed: false,
            outstanding: 0,
            differences: vec![],
            uncaptured: vec![],
        };
        let mut known = HashSet::new();
        for line in self.snapshot.rows {
            report.expenses += usize::from(line.expense);
            report.captured += usize::from(line.captured);
            report.matched_then += usize::from(
                line.prior
                    .as_ref()
                    .is_some_and(|p| p.matches(line.day, line.amount)),
            );
            let entry = refs
                .and_then(|map| map.get(&line.reference))
                .or_else(|| by_id.get(format!("{}:{}", report.provider, line.reference).as_str()));
            let current = entry.map(|t| {
                known.insert(t.id.as_str());
                Posting::of(t, &report.account)
            });
            report.changed |= current != line.prior;
            if line.expense && !line.captured && report.uncaptured.len() < max {
                report.uncaptured.push(Difference {
                    day: line.day,
                    amount: line.amount,
                    name: line.name.clone(),
                    reason: Reason::NoCapture,
                    transaction: current.as_ref().map(|p| p.id.clone()),
                });
            }
            if current
                .as_ref()
                .is_some_and(|p| p.matches(line.day, line.amount))
            {
                continue;
            }
            report.outstanding += 1;
            if report.differences.len() < max {
                report.differences.push(Difference {
                    day: line.day,
                    amount: line.amount,
                    name: line.name,
                    reason: if current.is_some() {
                        Reason::Different
                    } else {
                        Reason::Unmatched
                    },
                    transaction: current.map(|p| p.id),
                });
            }
        }
        let extras = extras(
            journal,
            &report.provider,
            &report.account,
            report.first,
            report.last,
            &known,
        );
        let mut prior = self
            .snapshot
            .ledger_only
            .into_iter()
            .map(|p| (p.id.clone(), p))
            .collect::<HashMap<_, _>>();
        for (p, name) in extras {
            report.changed |= prior.remove(&p.id).as_ref() != Some(&p);
            report.outstanding += 1;
            if report.differences.len() < max {
                report.differences.push(Difference {
                    day: p.day,
                    amount: p.amount.unwrap(),
                    name: label(name),
                    reason: Reason::LedgerOnly,
                    transaction: Some(p.id),
                });
            }
        }
        report.changed |= !prior.is_empty();
        report
    }
}
