//! Explicitly resolve late evidence. A time/amount match alone never writes.
use super::{Draft, Error, Transaction, active, repository, save};
use crate::import::{self, ExactMatch, Status, payment_match, receipts};
use crate::statement::Report;
use navi_storage::sqlite::{Connection, params};
use std::collections::HashMap;

impl Draft {
    pub(super) fn read_links(&mut self, c: &Connection) -> Result<(), Error> {
        // Bind the whole file once instead of stepping a query per statement line.
        let refs = self
            .parsed
            .rows
            .iter()
            .filter_map(|r| r.reference.as_deref())
            .collect::<Vec<_>>();
        let mut query = c.prepare_cached(
            "SELECT transaction_id,reference FROM finance_receipt_links
             WHERE provider=?1 AND reference IN (SELECT value FROM json_each(?2))",
        )?;
        let mut by_entry = HashMap::<String, Vec<String>>::new();
        let mut result =
            query.query((self.parsed.provider.key(), serde_json::to_string(&refs)?))?;
        while let Some(row) = result.next()? {
            by_entry.entry(row.get(0)?).or_default().push(row.get(1)?);
        }
        self.links = Default::default();
        if !by_entry.is_empty() {
            let links = std::sync::Arc::make_mut(&mut self.links);
            for (position, entry) in self.journal.iter().enumerate() {
                if let Some(refs) = by_entry.remove(&entry.id) {
                    links.extend(refs.into_iter().map(|r| (r, position)));
                    if by_entry.is_empty() {
                        break;
                    }
                }
            }
            if !by_entry.is_empty() {
                return Err(Error::RecordChanged);
            }
        }
        Ok(())
    }

    pub(super) fn apply_links(&self, rows: &mut [import::Candidate]) {
        if self.links.is_empty() {
            return;
        }
        for c in rows {
            if c.status == Status::Conflict {
                continue;
            }
            if let Some(&position) = self.links.get(&c.id) {
                let same = self.journal[position].own_postings().any(|p| {
                    p.amount == c.row.amount && p.account.currency().code() == c.row.currency
                });
                c.exact = Some(ExactMatch::Journal(position));
                c.status = if same {
                    Status::Duplicate
                } else {
                    Status::Conflict
                };
            }
        }
    }

    /// Suggest one existing payment even when a bank SMS has no account rule.
    /// Multiple candidates, a group in progress or conflicting identities need review.
    pub fn payment_target(&self, i: usize) -> Option<&Transaction> {
        let mut candidates = self.payment_candidates(i);
        let entry = candidates.next()?;
        candidates.next().is_none().then_some(entry)
    }

    /// Compare all nearby candidates even before a method has a mapping.
    /// A list of two or more is context, never permission to link one.
    pub fn payment_candidates(&self, i: usize) -> impl Iterator<Item = &Transaction> {
        self.parsed
            .rows
            .get(i)
            .into_iter()
            .filter(move |row| {
                let Some(reference) = row.reference.as_ref() else {
                    return false;
                };
                self.companions.is_empty()
                    && !self.links.contains_key(reference)
                    && !self.corrections.contains_key(&i)
                    && !self.payee_overrides.contains_key(&i)
                    && self
                        .parsed
                        .rows
                        .iter()
                        .filter(|r| r.reference.as_ref() == Some(reference))
                        .take(2)
                        .count()
                        == 1
            })
            .flat_map(|row| {
                payment_match::candidates(self.parsed.provider.key(), row, &self.journal)
            })
    }
}

/// Use the same comparison when previewing a single queued receipt before
/// opening a draft. The ledger snapshot is ordered by transaction time.
pub fn receipt_has_match(report: &Report, journal: &[Transaction]) -> bool {
    matches!(report.rows.as_slice(), [row] if payment_match::candidates(report.provider.key(), row, journal).next().is_some())
}

/// Deleting a payment also deletes its evidence. Reject a stale batch undo
/// if a later review linked more evidence than this receipt would restore.
pub(super) fn check_undo(c: &Connection, receipt: &super::Receipt) -> Result<(), Error> {
    let ids = receipt.entries.iter().map(|t| &t.id).collect::<Vec<_>>();
    let mut query = c.prepare(
        "SELECT body FROM finance_receipt_links
         WHERE transaction_id IN (SELECT value FROM json_each(?1))",
    )?;
    let mut rows = query.query([serde_json::to_string(&ids)?])?;
    while let Some(row) = rows.next()? {
        let linked: Report = serde_json::from_str(&row.get::<_, String>(0)?)?;
        if !receipt.consumed_receipts.iter().any(|e| e.report == linked) {
            return Err(Error::RecordChanged);
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Dismiss,
    Link,
}

pub struct Resolved {
    queued: Option<receipts::Evidence>,
    link: Option<(Transaction, Report)>,
}

impl Resolved {
    pub fn trace_id(&self) -> Option<&str> {
        self.queued.as_ref()?.trace_id.as_deref()
    }

    pub fn restore(&self, connection: &Connection) -> Result<(), Error> {
        let tx = connection.unchecked_transaction()?;
        if let Some((target, report)) = &self.link {
            let (provider, reference) = receipts::linked_identity(report)?;
            if !repository::transactions(&tx)?.contains(target)
                || tx.execute(
                    "DELETE FROM finance_receipt_links WHERE transaction_id=?1 AND provider=?2 AND reference=?3 AND body=?4",
                    params![target.id,provider,reference,serde_json::to_string(report)?],
                )? != 1 {
                return Err(Error::RecordChanged);
            }
            if let Some(trace) = self.trace_id() {
                tx.execute(
                    "DELETE FROM device_receipt_routes WHERE trace_id=?1 AND transaction_id=?2",
                    params![trace, target.id],
                )?;
            }
        }
        if let Some(evidence) = &self.queued {
            receipts::restore(&tx, evidence)?;
        }
        tx.commit()?;
        Ok(())
    }
}

pub fn resolve_duplicate(
    connection: &Connection,
    expected: &Draft,
    index: usize,
    decision: Resolution,
) -> Result<(Resolved, Option<Draft>), Error> {
    let tx = connection.unchecked_transaction()?;
    let mut draft = active(&tx)?.ok_or(Error::RecordChanged)?;
    if &draft != expected {
        return Err(Error::RecordChanged);
    }
    let queued = draft.receipt_batch;
    if queued {
        draft.validate_receipts(&tx)?;
    }
    let rows = draft.review();
    let row = rows.get(index).ok_or(Error::RecordChanged)?;
    let target = match decision {
        Resolution::Link => {
            if queued {
                receipts::ocr::check_reviewed(&tx, &draft.parsed)?;
            }
            if !matches!(row.status, Status::PossibleDuplicate | Status::NeedsAccount)
                || row.exact.is_some()
            {
                return Err(Error::RecordChanged);
            }
            Some(
                draft
                    .payment_target(index)
                    .ok_or(Error::RecordChanged)?
                    .clone(),
            )
        }
        Resolution::Dismiss => {
            let similar = row.status == Status::PossibleDuplicate
                && row
                    .transaction
                    .as_ref()
                    .is_some_and(|t| import::matching_kept(t, &draft.journal).next().is_some());
            if !queued || !similar && !matches!(row.exact, Some(ExactMatch::Journal(_))) {
                return Err(Error::Invalid("receipt needs a saved match"));
            }
            None
        }
    };
    let provider = draft.parsed.provider.key();
    let evidence = if queued {
        Some(receipts::remove(&tx, provider, &row.id)?.ok_or(Error::RecordChanged)?)
    } else {
        receipts::consume_matching(
            &tx,
            provider,
            &row.id,
            row.row.amount,
            &row.row.currency,
            row.row.at.date(),
        )?
    };
    let link = if let Some(entry) = target {
        let report = if queued {
            evidence
                .as_ref()
                .ok_or(Error::RecordChanged)?
                .report
                .clone()
        } else {
            Report {
                provider: draft.parsed.provider.clone(),
                rows: vec![draft.parsed.rows[index].clone()],
                issues: vec![],
                candidates: 1,
            }
        };
        receipts::group::link(&tx, &entry.id, &report)?;
        if let Some(item) = &evidence {
            receipts::route(&tx, item, &entry.id)?;
        }
        Some((entry, report))
    } else {
        None
    };
    let remaining = if queued && rows.len() == 1 {
        tx.execute("DELETE FROM finance_import_drafts", [])?;
        None
    } else {
        if queued {
            let keep = (0..rows.len()).filter(|&i| i != index).collect::<Vec<_>>();
            draft.keep_receipts(&keep);
        } else {
            draft.selected.remove(&index);
        }
        draft.read_links(&tx)?;
        save(&tx, &draft)?;
        Some(draft)
    };
    tx.commit()?;
    Ok((
        Resolved {
            queued: evidence,
            link,
        },
        remaining,
    ))
}
