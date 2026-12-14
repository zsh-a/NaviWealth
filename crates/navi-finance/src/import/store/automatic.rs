//! An ephemeral batch: only a new capture can earn eligibility. Loading the
//! queue, sharing a receipt, redelivery and Undo cannot recreate that grant.
use super::{Error, Receipt, Rules, Status, Transaction, repository};
use crate::import::{
    DuplicateIndex, method_of, payment_match, prepare_indexed,
    receipts::{self, EnqueueOutcome},
    remembered_category, within_a_day,
};
use crate::statement::Report;
use jiff::civil::Date;
use navi_storage::sqlite::Connection;

#[derive(Default)]
pub struct Captures {
    fresh: Vec<Report>,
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
        let outcome = receipts::enqueue_traced(c, &report, trace);
        if matches!(outcome, Ok(EnqueueOutcome::Inserted)) {
            self.fresh.push(report);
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

fn known(report: &Report, rules: &Rules, today: Date) -> bool {
    let row = &report.rows[0];
    let Some(method) = row
        .payment_method
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    else {
        return false;
    };
    // No fallback provider, inferred card suffix, category hint or default.
    row.amount < 0
        && row.at.date() <= today
        && rules
            .methods
            .get(report.provider.key())
            .is_some_and(|m| m.contains_key(method))
        && row.payee.as_ref().is_some_and(|s| !s.trim().is_empty())
        && remembered_category(rules, row).is_some_and(|category| {
            row.category_hint.is_none()
                || crate::import::category_of(&Rules::default(), row) == category
        })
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
    pub fn prepare(self, reader: &Connection, today: Date) -> Result<Option<Ready>, Error> {
        if reader.query_row(
            "SELECT EXISTS(SELECT 1 FROM finance_import_drafts)",
            [],
            |r| r.get::<_, bool>(0),
        )? {
            return Ok(None);
        }
        let rules = repository::rules(reader)?;
        let Captures {
            mut fresh,
            mut other,
        } = self.captures;
        fresh.retain(|report| known(report, &rules, today));
        if fresh.is_empty() {
            return Ok(None);
        }
        let mut query = reader.prepare("SELECT body FROM finance_receipt_queue")?;
        for body in query.query_map([], |r| r.get::<_, String>(0))? {
            let report: Report = serde_json::from_str(&body?)?;
            receipts::identity(&report)?;
            other.push(report);
        }
        fresh.retain(|report| {
            other.contains(report) && !other.iter().any(|peer| conflicts(report, peer, &rules))
        });
        if fresh.is_empty() {
            return Ok(None);
        }
        let journal = repository::transactions(reader)?;
        let index = DuplicateIndex::new(&journal);
        let mut entries = Vec::new();
        for report in fresh {
            if let Some(candidate) = prepare_indexed(&report, &rules, &index).pop()
                && candidate.status == Status::New
                && let Some(entry) = candidate.transaction
            {
                entries.push((report, entry));
            }
        }
        Ok((!entries.is_empty()).then_some(Ready {
            revision: self.revision,
            journal,
            entries,
        }))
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
            receipt.entries.push(entry.clone());
            receipt.consumed_receipts.push(evidence);
        }
        tx.commit()?;
        Ok(Some(receipt))
    }
}
