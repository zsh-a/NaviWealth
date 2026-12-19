//! An ephemeral batch: only a new capture can earn eligibility. Loading the
//! queue, sharing a receipt, redelivery and Undo cannot recreate that grant.
use super::{Error, Receipt, Rules, Status, Transaction, repository};
use crate::import::{
    DuplicateIndex, method_of, payment_match, prepare_indexed,
    receipts::{self, EnqueueOutcome},
    remembered_category, within_a_day,
};
use crate::statement::{Provider, Report, Row};
use jiff::civil::Date;
use navi_storage::sqlite::Connection;

#[derive(Default)]
pub struct Captures {
    fresh: Vec<(Report, Option<String>)>,
    // A conflicting observation may have been coalesced by the queue.
    other: Vec<Report>,
}

impl Captures {
    pub fn enqueue(
        &mut self,
        c: &Connection,
        report: Report,
        trace: Option<&str>,
    ) -> Result<EnqueueOutcome, Error> {
        receipts::identity(&report)?;
        let outcome = receipts::enqueue_from(c, &report, trace, "capture");
        if matches!(outcome, Ok(EnqueueOutcome::Inserted)) {
            self.fresh.push((report, trace.map(str::to_owned)));
        } else {
            self.other.push(report);
        }
        outcome
    }

    /// Freeze the writer revision before moving the expensive duplicate scan
    /// to a consistent read snapshot. Never re-plan a stale batch automatically.
    pub fn snapshot(self, writer: &Connection) -> Result<Snapshot, Error> {
        Ok(Snapshot {
            captures: self,
            revision: revision(writer)?,
        })
    }
}

fn revision(c: &Connection) -> Result<(u64, i64), Error> {
    Ok((
        c.total_changes(),
        c.pragma_query_value(None, "data_version", |r| r.get(0))?,
    ))
}

pub struct Snapshot {
    captures: Captures,
    revision: (u64, i64),
}

pub struct Ready {
    revision: (u64, i64),
    journal: Vec<Transaction>,
    entries: Vec<(Report, Transaction)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewReason {
    Method,
    Merchant,
    Conflict,
    OpenDraft,
    NotEligible,
}

pub struct Plan {
    pub ready: Option<Ready>,
    pub review: Vec<(String, ReviewReason)>,
}

pub fn review_reason(
    provider: &Provider,
    row: &Row,
    rules: &Rules,
    today: Date,
) -> Option<ReviewReason> {
    if row.amount >= 0 || row.at.date() > today {
        return Some(ReviewReason::NotEligible);
    }
    // An inferred card suffix is useful in review but never grants automatic posting.
    if !row.payment_method.as_deref().is_some_and(|method| {
        !method.trim().is_empty()
            && rules
                .methods
                .get(provider.key())
                .is_some_and(|m| m.contains_key(method))
    }) {
        return Some(ReviewReason::Method);
    }
    let Some(category) = remembered_category(rules, row)
        .filter(|_| row.payee.as_ref().is_some_and(|s| !s.trim().is_empty()))
    else {
        return Some(ReviewReason::Merchant);
    };
    (row.category_hint.is_some() && crate::import::category_of(&Rules::default(), row) != category)
        .then_some(ReviewReason::Conflict)
}

fn conflicts(report: &Report, other: &Report, rules: &Rules) -> bool {
    let (a, b) = (&report.rows[0], &other.rows[0]);
    if report.provider.key() == other.provider.key() && a.reference == b.reference {
        return a != b;
    }
    if a.amount != b.amount || !within_a_day(a.at, b.at) {
        return false;
    }
    // Even an unmapped receipt could be the other side of this payment.
    let (start, end) = payment_match::window(a.at);
    (start..=end).contains(&b.at)
        || b.payment_method
            .as_deref()
            .and_then(|method| rules.resolve_method(&other.provider, method))
            .is_none_or(|account| {
                Some(account)
                    == rules.resolve_method(&report.provider, &method_of(&report.provider, a))
            })
}

impl Snapshot {
    pub fn prepare(self, reader: &Connection, today: Date) -> Result<Plan, Error> {
        let mut plan = Plan {
            ready: None,
            review: Vec::new(),
        };
        let draft = reader.query_row(
            "SELECT EXISTS(SELECT 1 FROM finance_import_drafts)",
            [],
            |r| r.get::<_, bool>(0),
        )?;
        let rules = repository::rules(reader)?;
        let Captures {
            mut fresh,
            mut other,
        } = self.captures;
        fresh.retain(|(report, trace)| {
            let reason = if draft {
                Some(ReviewReason::OpenDraft)
            } else {
                review_reason(&report.provider, &report.rows[0], &rules, today)
            };
            if let Some(reason) = reason {
                if let Some(trace) = trace {
                    plan.review.push((trace.clone(), reason));
                }
                return false;
            }
            true
        });
        if fresh.is_empty() {
            return Ok(plan);
        }
        let mut query = reader.prepare("SELECT body FROM finance_receipt_queue")?;
        for body in query.query_map([], |r| r.get::<_, String>(0))? {
            let report: Report = serde_json::from_str(&body?)?;
            receipts::identity(&report)?;
            other.push(report);
        }
        fresh.retain(|(report, trace)| {
            let clear =
                other.contains(report) && !other.iter().any(|peer| conflicts(report, peer, &rules));
            if !clear && let Some(trace) = trace {
                plan.review.push((trace.clone(), ReviewReason::Conflict));
            }
            clear
        });
        if fresh.is_empty() {
            return Ok(plan);
        }
        let journal = repository::transactions(reader)?;
        let index = DuplicateIndex::new(&journal);
        let mut entries = Vec::new();
        let mut linked = reader.prepare_cached(
            "SELECT EXISTS(SELECT 1 FROM finance_receipt_links WHERE provider=?1 AND reference=?2)",
        )?;
        for (report, trace) in fresh {
            let identity = receipts::identity(&report)?;
            if !linked.query_row(identity, |row| row.get::<_, bool>(0))?
                && let Some(candidate) = prepare_indexed(&report, &rules, &index).pop()
                && candidate.status == Status::New
                && let Some(entry) = candidate.transaction
            {
                entries.push((report, entry));
            } else if let Some(trace) = trace {
                plan.review.push((trace, ReviewReason::Conflict));
            }
        }
        plan.ready = (!entries.is_empty()).then_some(Ready {
            revision: self.revision,
            journal,
            entries,
        });
        Ok(plan)
    }
}

impl Ready {
    pub fn baseline(&self) -> &[Transaction] {
        &self.journal
    }

    /// Use the same writer that froze the snapshot. A concurrent edit, new
    /// receipt, or open review leaves every candidate pending.
    pub fn commit(&self, writer: &Connection) -> Result<Option<Receipt>, Error> {
        let tx = writer.unchecked_transaction()?;
        if revision(&tx)? != self.revision {
            return Ok(None);
        }
        let mut receipt = Receipt {
            name: "Auto-capture".into(),
            entries: vec![],
            consumed_receipts: vec![],
        };
        for (report, entry) in &self.entries {
            let (provider, reference) = receipts::identity(report)?;
            let evidence = receipts::remove(&tx, provider, reference)?
                .filter(|e| e.report == *report)
                .ok_or(Error::Invalid("capture changed"))?;
            repository::save_in_transaction(&tx, entry)?;
            receipts::proof::record(
                &tx,
                &entry.id,
                "auto",
                &crate::import::method_of(&report.provider, &report.rows[0]),
                Some(&evidence),
            )?;
            receipts::route(&tx, &evidence, &entry.id)?;
            receipt.entries.push(entry.clone());
            receipt.consumed_receipts.push(evidence);
        }
        tx.commit()?;
        Ok(Some(receipt))
    }
}
