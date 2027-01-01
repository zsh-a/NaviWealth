//! Durable statement review and owner-authorized capture.
pub mod automatic;
mod evidence;
use super::{Candidate, Rules, Status};
use crate::{
    account::{Account, AccountPurpose},
    journal::{self, Entry, Source, Transaction},
    repository::{self, Error},
    statement::{self, Kind},
};
pub use evidence::{Resolution, Resolved, receipt_has_match, resolve_duplicate};
use navi_storage::sqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Correction {
    pub kind: Kind,
    pub category: Account,
    pub other: Option<Account>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub name: String,
    /// Cheap identity check for edits, even if a different file has the same name.
    #[serde(skip)]
    source_key: i64,
    /// Imports persist validated typed rows, never the picked file or script.
    pub parsed: Arc<statement::Report>,
    /// Stable snapshot of the pending receipt queue, rather than a picked file.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub receipt_batch: bool,
    /// Other channels shown alongside a single receipt. Never implicitly selected.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub companions: Vec<statement::Report>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combine: Option<bool>,
    pub rules: Rules,
    pub selected: BTreeMap<usize, bool>,
    pub corrections: BTreeMap<usize, Correction>,
    /// Statement row to explicitly chosen purchase id, never inferred on save.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub refunds: BTreeMap<usize, String>,
    /// The owner accepted a merchant enrichment for the original source row.
    /// It never changes the provider id/fingerprint or the source amount.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub payee_overrides: BTreeMap<usize, String>,
    /// Types selected while reviewing the statement.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pending_purposes: BTreeMap<Account, AccountPurpose>,
    /// Exact state reviewed, for optimistic confirmation against fresh truth.
    #[serde(skip)]
    pub journal: Arc<Vec<Transaction>>,
    /// Confirmed secondary identities for this provider, never serialized into a draft.
    #[serde(skip)]
    links: Arc<BTreeMap<String, usize>>,
    pub baseline_rules: Rules,
}

/// Only the decisions that archiving would clear. Do not copy the statement
/// or its unrelated transactions into a confirmation receipt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArchiveImpact {
    source_key: i64,
    pub methods: Vec<(String, String)>,
    baseline: Vec<(String, String)>,
    pub corrections: Vec<usize>,
    pub deselected: Vec<usize>,
    purposes: BTreeMap<Account, AccountPurpose>,
}

impl Draft {
    /// Identifies one local file review, including when a file is replaced by
    /// a second statement with the same name.
    pub fn source_key(&self) -> i64 {
        self.source_key
    }

    pub fn archive_impact(&self, account: &Account) -> Option<ArchiveImpact> {
        let mut next = self.clone();
        if !next.forget_archived(std::slice::from_ref(account)) {
            return None;
        }
        Some(ArchiveImpact {
            source_key: self.source_key,
            methods: self.rules.methods_for_account(account),
            baseline: self.baseline_rules.methods_for_account(account),
            corrections: self
                .corrections
                .iter()
                .filter_map(|(i, c)| (c.other.as_ref() == Some(account)).then_some(*i))
                .collect(),
            deselected: self
                .selected
                .keys()
                .filter(|i| !next.selected.contains_key(i))
                .copied()
                .collect(),
            purposes: self
                .pending_purposes
                .iter()
                .filter(|(a, _)| !next.pending_purposes.contains_key(a))
                .map(|(a, p)| (a.clone(), *p))
                .collect(),
        })
    }

    // Receipt line numbers are local to the open review. Reindex the owner's
    // choices with the retained evidence, never with a newly arrived batch.
    fn keep_receipts(&mut self, keep: &[usize]) {
        fn remap<T>(map: &mut BTreeMap<usize, T>, keep: &[usize]) {
            *map = keep
                .iter()
                .enumerate()
                .filter_map(|(new, old)| map.remove(old).map(|value| (new, value)))
                .collect();
        }
        remap(&mut self.selected, keep);
        remap(&mut self.corrections, keep);
        remap(&mut self.payee_overrides, keep);
        let rows = keep
            .iter()
            .enumerate()
            .map(|(new, &old)| {
                let mut row = self.parsed.rows[old].clone();
                row.line = Some(new + 1);
                row
            })
            .collect();
        let report = Arc::make_mut(&mut self.parsed);
        report.rows = rows;
        report.candidates = keep.len();
        self.prune_pending_purposes();
    }

    pub fn prune_pending_purposes(&mut self) {
        if self.pending_purposes.is_empty() {
            return;
        }
        let used: std::collections::BTreeSet<_> = self
            .rules
            .methods
            .values()
            .flat_map(|m| m.values())
            .chain(self.corrections.values().filter_map(|c| c.other.as_ref()))
            .collect();
        self.pending_purposes
            .retain(|account, _| used.contains(account));
    }

    fn check_purposes(&self) -> Result<(), Error> {
        check_pending_purposes(&self.pending_purposes)
    }

    /// Forget future destinations only. The comparison journal retains its
    /// original accounts so duplicate detection still sees historical rows.
    fn forget_archived(&mut self, archived: &[Account]) -> bool {
        let mut changed = false;
        for rules in [&mut self.rules, &mut self.baseline_rules] {
            rules.methods.retain(|_, methods| {
                methods.retain(|_, account| {
                    let keep = !archived.contains(account);
                    changed |= !keep;
                    keep
                });
                !methods.is_empty()
            });
        }
        for edit in self.corrections.values_mut() {
            if edit.other.as_ref().is_some_and(|a| archived.contains(a)) {
                edit.other = None;
                changed = true;
            }
        }
        if changed {
            self.prune_pending_purposes();
        }
        if changed && !self.selected.is_empty() {
            let rows = self.review();
            self.selected.retain(|i, selected| {
                !*selected || rows.get(*i).is_some_and(|row| row.transaction.is_some())
            });
        }
        changed
    }

    fn check_active_accounts(&self, connection: &Connection) -> Result<(), Error> {
        let archived = repository::archived_accounts(connection)?;
        let mapped = [&self.rules, &self.baseline_rules]
            .into_iter()
            .flat_map(|r| r.methods.values())
            .flat_map(|m| m.values());
        let corrected = self.corrections.values().filter_map(|c| c.other.as_ref());
        if mapped.chain(corrected).any(|a| archived.contains(a)) {
            return Err(Error::Invalid("archived import account"));
        }
        Ok(())
    }

    fn validate_receipts(&self, connection: &Connection) -> Result<(), Error> {
        super::receipts::validate_batch(connection, &self.parsed)?;
        for peer in &self.companions {
            super::receipts::validate_batch(connection, peer)?;
        }
        Ok(())
    }
    pub fn report(&self) -> Arc<statement::Report> {
        let mut report = self.parsed.clone();
        if self.combine == Some(true) {
            super::receipts::group::supplement(Arc::make_mut(&mut report), &self.companions);
        }
        report
    }
    pub fn review(&self) -> Vec<Candidate> {
        self.review_report(&self.report())
    }
    pub fn review_report(&self, report: &statement::Report) -> Vec<Candidate> {
        let index = super::DuplicateIndex::new(&self.journal);
        let mut rows = super::prepare_indexed(report, &self.rules, &index);
        for (i, c) in rows.iter_mut().enumerate() {
            if let Some(payee) = self.payee_overrides.get(&i) {
                c.row.payee = Some(payee.clone());
                if let Some(transaction) = c.transaction.as_mut() {
                    transaction.payee = payee.clone();
                }
            }
            if let Some(edit) = self.corrections.get(&i) {
                c.row.kind = edit.kind;
                c.category = crate::currency::Currency::parse(&c.row.currency)
                    .map(|currency| edit.category.in_currency(currency))
                    .unwrap_or_else(|| edit.category.clone());
                let own = self.rules.resolve_method(&report.provider, &c.method);
                c.transaction = own.as_ref().and_then(|own| {
                    if own.currency().code() != c.row.currency {
                        return None;
                    }
                    if matches!(edit.kind, Kind::TransferIn | Kind::TransferOut) {
                        let other = edit.other.as_ref()?;
                        let entry = Entry {
                            id: format!("{}:{}", report.provider.key(), c.id),
                            at: c.row.at,
                            payee: c.row.payee.clone().unwrap_or_default(),
                            note: c.row.item.clone().unwrap_or_default(),
                            source: Source::Statement {
                                provider: report.provider.key().into(),
                                id: c.id.clone(),
                            },
                        };
                        let amount = c.row.amount.checked_abs()?;
                        if edit.kind == Kind::TransferIn {
                            journal::transfer(entry, other, own, amount).ok()
                        } else {
                            journal::transfer(entry, own, other, amount).ok()
                        }
                    } else {
                        super::transaction(&report.provider, &c.row, &c.id, own, &c.category)
                    }
                });
            }
            if c.exact.is_none() {
                c.status = if crate::currency::Currency::parse(&c.row.currency).is_none()
                    || c.transaction.is_none()
                    || (c.row.kind == Kind::Refund && !self.corrections.contains_key(&i))
                {
                    if self
                        .rules
                        .resolve_method(&report.provider, &c.method)
                        .is_none()
                    {
                        Status::NeedsAccount
                    } else {
                        Status::NeedsAttention
                    }
                } else if c.transaction.as_ref().is_some_and(|t| index.possible(t)) {
                    Status::PossibleDuplicate
                } else {
                    Status::New
                };
            }
        }
        self.apply_links(&mut rows);
        super::mark_possible_observation_batch_duplicates(&report.provider, &mut rows);
        rows
    }
    pub fn is_selected(&self, index: usize, row: &Candidate) -> bool {
        (self.companions.is_empty() || self.combine.is_some())
            && row.transaction.is_some()
            && matches!(row.status, Status::New | Status::PossibleDuplicate)
            && self.selected.get(&index).copied().unwrap_or(row.selected())
    }
    pub fn refresh(&mut self, connection: &Connection) -> Result<(), Error> {
        self.journal = Arc::new(repository::transactions(connection)?);
        self.read_links(connection)?;
        let latest = repository::rules(connection)?;
        let mut merged = latest.clone();
        for (provider, methods) in &self.rules.methods {
            for (method, account) in methods {
                if self
                    .baseline_rules
                    .methods
                    .get(provider)
                    .and_then(|m| m.get(method))
                    != Some(account)
                {
                    merged
                        .methods
                        .entry(provider.clone())
                        .or_default()
                        .insert(method.clone(), account.clone());
                }
            }
        }
        for (payee, account) in &self.rules.payees {
            if self.baseline_rules.payees.get(payee) != Some(account) {
                merged.payees.insert(payee.clone(), account.clone());
            }
        }
        self.rules = merged;
        self.baseline_rules = latest;
        self.prune_pending_purposes();
        self.invalidate_matches();
        Ok(())
    }

    fn invalidate_matches(&mut self) {
        // The original purchase might have changed or disappeared.
        for i in self.refunds.keys() {
            self.selected.insert(*i, false);
        }
        self.refunds.clear();
        // A new or changed duplicate must never inherit approval.
        self.selected.retain(|_, selected| !*selected);
    }
}

/// A file parsed and checked away from the UI thread.
pub struct Prepared {
    pub draft: Draft,
    pub report: Arc<statement::Report>,
    pub rows: Vec<Candidate>,
}
/// The approved extension parser has already run. Store the exact report,
/// with stable source key and version provenance, not its script or file.
pub fn read_parsed(
    name: &str,
    report: statement::Report,
    rules: Rules,
    journal: Vec<Transaction>,
) -> Result<Prepared, Error> {
    report.check_external().map_err(Error::Invalid)?;
    let report = Arc::new(report);
    let draft = Draft {
        name: name.into(),
        source_key: 0,
        parsed: report.clone(),
        receipt_batch: false,
        companions: Vec::new(),
        combine: None,
        rules: rules.clone(),
        selected: BTreeMap::new(),
        corrections: BTreeMap::new(),
        refunds: BTreeMap::new(),
        payee_overrides: BTreeMap::new(),
        pending_purposes: BTreeMap::new(),
        journal: Arc::new(journal),
        links: Arc::default(),
        baseline_rules: rules,
    };
    let rows = draft.review_report(&report);
    Ok(Prepared {
        draft,
        report,
        rows,
    })
}

/// Open the next batch without removing pending evidence. New receipts can
/// arrive during review; only selected rows are consumed on confirmation.
pub fn prepare_receipts(
    connection: &Connection,
    trace: Option<&str>,
) -> Result<Option<Prepared>, Error> {
    let target = match trace {
        Some(trace) => {
            let Some(target) = super::receipts::pending(connection, trace)? else {
                return Ok(None);
            };
            Some(target)
        }
        None => None,
    };
    let (report, companions) =
        match super::receipts::group::next(connection, target.as_ref().map(|t| t.0))? {
            Some(group) => group,
            None if target.is_some() => (target.unwrap().1, Vec::new()),
            None => {
                let Some(report) = super::receipts::next_batch(connection)? else {
                    return Ok(None);
                };
                (report, Vec::new())
            }
        };
    let mut prepared = read_parsed(
        "payment-receipts.txt",
        report,
        repository::rules(connection)?,
        repository::transactions(connection)?,
    )?;
    prepared.draft.receipt_batch = true;
    prepared.draft.companions = companions;
    Ok(Some(prepared))
}

#[cfg(test)]
pub(super) fn open_receipts(connection: &Connection) -> Result<Option<Prepared>, Error> {
    let Some(mut prepared) = prepare_receipts(connection, None)? else {
        return Ok(None);
    };
    keep_prepared(connection, &mut prepared)?;
    Ok(Some(prepared))
}

pub fn keep_prepared(connection: &Connection, prepared: &mut Prepared) -> Result<(), Error> {
    keep_prepared_with_expected(connection, prepared, None)
}

/// Replace only the unmodified review snapshot. Unlike discarding a review,
/// refreshing it never deletes payment evidence from the queue.
pub fn replace_prepared_receipts(
    connection: &Connection,
    prepared: &mut Prepared,
    expected: &Draft,
) -> Result<(), Error> {
    if !expected.receipt_batch || !prepared.draft.receipt_batch {
        return Err(Error::Invalid("expected receipt review"));
    }
    keep_prepared_with_expected(connection, prepared, Some(expected))
}

fn keep_prepared_with_expected(
    connection: &Connection,
    prepared: &mut Prepared,
    expected: Option<&Draft>,
) -> Result<(), Error> {
    let tx = connection.unchecked_transaction()?;
    if active(&tx)?.as_ref() != expected {
        return Err(Error::Invalid("resume or discard the current import first"));
    }
    write_prepared(&tx, prepared)?;
    tx.commit()?;
    Ok(())
}

fn write_prepared(connection: &Connection, prepared: &mut Prepared) -> Result<(), Error> {
    if prepared.draft.receipt_batch {
        prepared.draft.validate_receipts(connection)?;
    }
    prepared.draft.read_links(connection)?;
    // The owner can disable an account while the file is parsed off-thread.
    if prepared
        .draft
        .forget_archived(&repository::archived_accounts(connection)?)
    {
        prepared.rows = prepared.draft.review_report(&prepared.report);
    } else {
        prepared.draft.apply_links(&mut prepared.rows);
    }
    prepared.draft.source_key = connection.query_row("SELECT random()", [], |r| r.get(0))?;
    persist(connection, &prepared.draft, false)
}

fn persist(connection: &Connection, draft: &Draft, needs_review: bool) -> Result<(), Error> {
    connection.execute(
        "INSERT INTO finance_import_drafts(singleton,body,needs_review,source_key) VALUES(1,?1,?2,?3)
         ON CONFLICT(singleton) DO UPDATE SET body=excluded.body,
         needs_review=excluded.needs_review, source_key=excluded.source_key",
        params![serde_json::to_string(draft)?, needs_review, draft.source_key],
    )?;
    Ok(())
}

#[cfg(test)]
pub(super) fn create_parsed(
    connection: &Connection,
    name: &str,
    report: statement::Report,
) -> Result<Draft, Error> {
    let mut prepared = read_parsed(
        name,
        report,
        repository::rules(connection)?,
        repository::transactions(connection)?,
    )?;
    keep_prepared(connection, &mut prepared)?;
    Ok(prepared.draft)
}

pub(crate) fn has_draft(connection: &Connection) -> Result<bool, Error> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM finance_import_drafts)",
        [],
        |row| row.get(0),
    )?)
}

pub fn active(connection: &Connection) -> Result<Option<Draft>, Error> {
    let Some((mut draft, stale)) = stored(connection)? else {
        return Ok(None);
    };
    draft.journal = Arc::new(repository::transactions(connection)?);
    draft.read_links(connection)?;
    if stale {
        draft.invalidate_matches();
    }
    Ok(Some(draft))
}

fn stored(connection: &Connection) -> Result<Option<(Draft, bool)>, Error> {
    let mut query = connection.prepare(
        "SELECT d.singleton,d.body,d.needs_review,e.decisions,d.source_key
            FROM finance_import_drafts d LEFT JOIN finance_import_edits e USING(singleton)",
    )?;
    let mut rows = query.query([])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    if row.get::<_, i64>(0)? != 1 {
        return Err(Error::Invalid("import draft key"));
    }
    let body: String = row.get(1)?;
    let edits: Option<String> = row.get(3)?;
    let source_key = row.get(4)?;
    let stale = match row.get::<_, i64>(2)? {
        0 => false,
        1 => true,
        _ => return Err(Error::Invalid("invalid review state")),
    };
    if rows.next()?.is_some() {
        return Err(Error::Invalid("multiple import drafts"));
    }
    let mut draft: Draft = serde_json::from_str(&body)?;
    draft.source_key = source_key;
    if let Some(edits) = edits {
        if draft.receipt_batch {
            return Err(Error::Invalid("file edits on receipts"));
        }
        (
            draft.rules,
            draft.selected,
            draft.corrections,
            draft.refunds,
            draft.payee_overrides,
            draft.pending_purposes,
        ) = serde_json::from_str(&edits)?;
    }
    check(&draft)?;
    Ok(Some((draft, stale)))
}

fn check_pending_purposes(purposes: &BTreeMap<Account, AccountPurpose>) -> Result<(), Error> {
    if purposes
        .iter()
        .any(|(account, purpose)| !account.is_cash() || account.kind() != purpose.kind())
    {
        return Err(Error::Invalid("import account purpose"));
    }
    Ok(())
}

fn check_payee_overrides(overrides: &BTreeMap<usize, String>) -> Result<(), Error> {
    if overrides.values().any(|payee| {
        payee.trim().is_empty() || payee.len() > 1024 || payee.chars().any(char::is_control)
    }) {
        return Err(Error::Invalid("import merchant override"));
    }
    Ok(())
}

fn check(draft: &Draft) -> Result<(), Error> {
    draft.check_purposes()?;
    if draft.name.len() > 4096 {
        return Err(Error::Invalid("import draft size"));
    }
    let report = draft.report();
    report.check_external().map_err(Error::Invalid)?;
    if draft.receipt_batch
        && (report.rows.is_empty()
            || report.rows.iter().any(|row| row.reference.is_none())
            || !report.issues.is_empty())
    {
        return Err(Error::Invalid("invalid receipt batch"));
    }
    if !draft.companions.is_empty() {
        if !draft.receipt_batch {
            return Err(Error::Invalid("file import cannot combine receipts"));
        }
        super::receipts::group::check(&draft.parsed, &draft.companions)?;
    } else if draft.combine.is_some() {
        return Err(Error::Invalid("no receipts to compare"));
    }
    check_choices(draft)
}

fn check_choices(draft: &Draft) -> Result<(), Error> {
    let report = &draft.parsed;
    if report.candidates == 0
        || !report.accounts_for_every_candidate()
        || draft
            .selected
            .keys()
            .chain(draft.corrections.keys())
            .chain(draft.payee_overrides.keys())
            .any(|i| *i >= report.rows.len())
    {
        return Err(Error::Invalid("import draft rows"));
    }
    if !draft.refunds.is_empty()
        && (draft.receipt_batch
            || draft.refunds.iter().any(|(i, id)| {
                *i >= report.rows.len()
                    || id.is_empty()
                    || draft
                        .corrections
                        .get(i)
                        .is_none_or(|c| c.kind != Kind::Refund)
            }))
    {
        return Err(Error::Invalid("invalid refund choice"));
    }
    check_payee_overrides(&draft.payee_overrides)?;
    Ok(())
}
/// Persist only the mutable choices of the current file. Full replacements,
/// receipt groups and changes to the ledger go through the normal save path.
pub fn save_edit(connection: &Connection, old: &Draft, draft: &Draft) -> Result<(), Error> {
    if old.receipt_batch
        || draft.receipt_batch
        || !Arc::ptr_eq(&old.parsed, &draft.parsed)
        || !Arc::ptr_eq(&old.journal, &draft.journal)
        || old.name != draft.name
        || old.baseline_rules != draft.baseline_rules
        || !draft.companions.is_empty()
        || draft.combine.is_some()
    {
        return save(connection, draft);
    }
    draft.check_purposes()?;
    draft.check_active_accounts(connection)?;
    check_choices(draft)?;
    let decisions = serde_json::to_string(&(
        &draft.rules,
        &draft.selected,
        &draft.corrections,
        &draft.refunds,
        &draft.payee_overrides,
        &draft.pending_purposes,
    ))?;
    let written = connection.execute(
        "INSERT INTO finance_import_edits(singleton,decisions)
         SELECT singleton,?1 FROM finance_import_drafts
         WHERE singleton=1 AND needs_review=0 AND source_key=?2
         ON CONFLICT(singleton) DO UPDATE SET decisions=excluded.decisions",
        params![decisions, old.source_key],
    )?;
    if written == 0 {
        let current = active(connection)?.ok_or(Error::RecordChanged)?;
        if current.source_key != old.source_key
            || current.parsed != old.parsed
            || current.name != old.name
        {
            return Err(Error::RecordChanged);
        }
        return save(connection, draft);
    }
    Ok(())
}

pub fn save(connection: &Connection, draft: &Draft) -> Result<(), Error> {
    draft.check_purposes()?;
    draft.check_active_accounts(connection)?;
    let source: Option<(String, bool)> = connection
        .query_row(
            "SELECT body,needs_review FROM finance_import_drafts WHERE singleton=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((source, stale)) = source else {
        check(draft)?;
        return persist(
            connection,
            draft,
            repository::transactions(connection)? != *draft.journal,
        );
    };
    let old: Draft = serde_json::from_str(&source)?;
    let unchanged = {
        old.parsed == draft.parsed
            && old.name == draft.name
            && old.receipt_batch == draft.receipt_batch
            && old.companions == draft.companions
            && old.combine == draft.combine
            && old.refunds == draft.refunds
            && old.payee_overrides == draft.payee_overrides
    };
    if !unchanged {
        check(draft)?;
    }
    let still_stale = stale && repository::transactions(connection)? != *draft.journal;
    persist(connection, draft, still_stale)
}

pub(crate) fn rename_account(
    connection: &Connection,
    old: &Account,
    new: &Account,
) -> Result<(), Error> {
    let Some(mut draft) = active(connection)? else {
        return Ok(());
    };
    draft.pending_purposes.remove(old);
    draft.pending_purposes.remove(new);
    for rules in [&mut draft.rules, &mut draft.baseline_rules] {
        for methods in rules.methods.values_mut() {
            for a in methods.values_mut() {
                if a == old {
                    *a = new.clone()
                }
            }
        }
    }
    for edit in draft.corrections.values_mut() {
        if edit.other.as_ref() == Some(old) {
            edit.other = Some(new.clone())
        }
    }
    save(connection, &draft)
}

pub(crate) fn archive_account(
    connection: &Connection,
    account: &Account,
) -> Result<Option<Draft>, Error> {
    if let Some(mut draft) = active(connection)?
        && draft.forget_archived(std::slice::from_ref(account))
    {
        save(connection, &draft)?;
        return Ok(Some(draft));
    }
    Ok(None)
}
pub fn discard(connection: &Connection) -> Result<(), Error> {
    discard_traced(connection).map(|_| ())
}

pub fn discard_traced(connection: &Connection) -> Result<Vec<String>, Error> {
    let tx = connection.unchecked_transaction()?;
    let mut traces = Vec::new();
    if let Some((draft, _)) = stored(&tx)?
        && draft.receipt_batch
    {
        let report = draft.report();
        for row in &report.rows {
            if let Some(reference) = &row.reference
                && let Some(evidence) =
                    super::receipts::remove(&tx, report.provider.key(), reference)?
                && let Some(trace) = evidence.trace_id
            {
                traces.push(trace);
            }
        }
    }
    tx.execute("DELETE FROM finance_import_drafts", [])?;
    tx.commit()?;
    Ok(traces)
}
pub fn validate(connection: &Connection) -> Result<(), Error> {
    if let Some((draft, _)) = stored(connection)? {
        draft.check_active_accounts(connection)?;
        if draft.receipt_batch {
            draft.validate_receipts(connection)?;
        }
    }
    Ok(())
}

/// The exact, committed import batch. Undo keeps its owner-confirmed mappings
/// and accounts (they may already be used by subsequent records).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receipt {
    pub name: String,
    entries: Vec<Transaction>,
    consumed_receipts: Vec<super::receipts::Evidence>,
}

impl Receipt {
    pub fn entries(&self) -> &[Transaction] {
        &self.entries
    }
    pub fn summary(&self) -> super::Summary {
        super::Summary::from_entries(&self.entries)
    }
    /// Exactly the pending receipt identities consumed by the committed batch.
    pub fn trace_ids(&self) -> impl Iterator<Item = &str> {
        self.consumed_receipts
            .iter()
            .filter_map(|evidence| evidence.trace_id.as_deref())
    }
}

/// Remove every unchanged imported row in one transaction, or none. Rules,
/// accounts and all unrelated transactions retain their current state.
pub fn undo(connection: &Connection, receipt: &Receipt) -> Result<(), Error> {
    let tx = connection.unchecked_transaction()?;
    undo_in_transaction(&tx, receipt)?;
    tx.commit()?;
    Ok(())
}

pub fn undo_in_transaction(
    tx: &navi_storage::sqlite::Transaction<'_>,
    receipt: &Receipt,
) -> Result<(), Error> {
    let journal = repository::transactions(tx)?;
    let checks = repository::balance_checks(tx)?;
    let batch = receipt
        .entries
        .iter()
        .map(|t| (t.id.as_str(), t))
        .collect::<std::collections::HashMap<_, _>>();
    if journal
        .iter()
        .filter(|t| batch.get(t.id.as_str()) == Some(t))
        .count()
        != receipt.entries.len()
        || checks
            .iter()
            .any(|check| batch.contains_key(check.id.as_str()))
    {
        return Err(Error::RecordChanged);
    }
    evidence::check_undo(tx, receipt)?;
    for entry in &receipt.entries {
        if super::refunds::links(tx, &entry.id)?
            .iter()
            .any(|(refund, _)| !batch.contains_key(refund.as_str()))
        {
            return Err(Error::RecordChanged);
        }
        tx.execute(
            "DELETE FROM finance_refunds WHERE refund_id=?1",
            [&entry.id],
        )?;
    }
    for entry in &receipt.entries {
        tx.execute(
            "DELETE FROM finance_payment_proofs WHERE transaction_id=?1",
            [&entry.id],
        )?;
        repository::delete_entry_rows(tx, &entry.id)?;
    }
    for evidence in &receipt.consumed_receipts {
        super::receipts::restore(tx, evidence)?;
    }
    // The next receipt batch may already be on screen when Undo is tapped.
    if let Some((mut draft, _)) = stored(tx)?.filter(|(d, _)| d.receipt_batch) {
        draft.refresh(tx)?;
        save(tx, &draft)?;
    }

    Ok(())
}

/// None means the journal changed: retain the draft and show the new review.
pub fn confirm(connection: &Connection, draft: &Draft) -> Result<Option<Receipt>, Error> {
    let tx = connection.unchecked_transaction()?;
    let (mut current, stale) = stored(&tx)?.ok_or(Error::RecordChanged)?;
    if repository::transactions(&tx)? != *draft.journal {
        return Ok(None);
    }
    if stale {
        current.invalidate_matches();
    }
    current.journal = Arc::clone(&draft.journal);
    current.read_links(&tx)?;
    if current.links != draft.links {
        return Ok(None);
    }
    if &current != draft {
        return Err(Error::Invalid("import review changed"));
    }
    if repository::rules(&tx)? != draft.baseline_rules {
        return Ok(None);
    }
    if draft.receipt_batch {
        draft.validate_receipts(&tx)?;
        super::receipts::ocr::check_reviewed(&tx, &draft.parsed)?;
    }
    let mut rows = draft.review();
    let selected: Vec<_> = rows
        .iter()
        .enumerate()
        .filter(|(i, c)| draft.is_selected(*i, c))
        .collect();
    if selected.is_empty() {
        return Err(Error::Invalid("select at least one ready row"));
    }
    // Exact duplicates can never be forced in, even through a malformed selection.
    if rows.iter().enumerate().any(|(i, c)| {
        draft.selected.get(&i) == Some(&true)
            && !matches!(c.status, Status::New | Status::PossibleDuplicate)
    }) {
        return Err(Error::Invalid("selected row needs review"));
    }
    super::refunds::check_selection(&tx, draft, &rows)?;
    // A remembered payment mapping is itself a confirmed reference. Counter-accounts
    // belong only to their selected transfers. Unused corrections never create accounts.
    if !draft.pending_purposes.is_empty() {
        let used_accounts = draft
            .rules
            .methods
            .values()
            .flat_map(|methods| methods.values())
            .chain(
                selected
                    .iter()
                    .filter_map(|(_, c)| c.transaction.as_ref())
                    .flat_map(|t| t.own_postings().map(|p| &p.account)),
            );
        for account in used_accounts.collect::<std::collections::BTreeSet<_>>() {
            if let Some(&purpose) = draft.pending_purposes.get(account) {
                repository::create_if_new_with_purpose(&tx, account, purpose)?;
            }
        }
    }
    let entries = selected
        .iter()
        .map(|(_, c)| {
            c.transaction
                .as_ref()
                .ok_or(Error::Invalid("missing import transaction"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    repository::save_entries_in_transaction(&tx, entries.iter().copied())?;
    let mut consumed_receipts = Vec::new();
    let pending_receipts = super::receipts::count(&tx)?;
    for ((_, c), entry) in selected.iter().zip(entries) {
        if let Source::Statement { provider, id } = &entry.source {
            let evidence = if consumed_receipts.len() < pending_receipts {
                super::receipts::consume_matching(
                    &tx,
                    provider,
                    id,
                    c.row.amount,
                    &c.row.currency,
                    c.row.at.date(),
                )?
            } else {
                None
            };
            let mode = if draft.receipt_batch {
                "review"
            } else {
                "file"
            };
            super::receipts::proof::record(&tx, &entry.id, mode, &c.method, evidence.as_ref())?;
            if let Some(evidence) = evidence {
                super::receipts::route(&tx, &evidence, &entry.id)?;
                consumed_receipts.push(evidence);
            }
        }
    }
    for (i, c) in &selected {
        if let Some(purchase) = draft.refunds.get(i) {
            let refund = c.transaction.as_ref().ok_or(Error::RecordChanged)?;
            super::refunds::insert(&tx, &refund.id, purchase)?;
        }
    }
    if draft.combine == Some(true) {
        let [(_, row)] = selected.as_slice() else {
            return Err(Error::Invalid("expected a single payment"));
        };
        if row.row.kind != Kind::Expense {
            return Err(Error::Invalid("only purchases can combine receipts"));
        }
        let entry = row.transaction.as_ref().ok_or(Error::RecordChanged)?;
        for peer in &draft.companions {
            let (provider, reference) = super::receipts::identity(peer)?;
            let evidence = super::receipts::remove(&tx, provider, reference)?
                .filter(|e| &e.report == peer)
                .ok_or(Error::RecordChanged)?;
            super::receipts::group::link(&tx, &entry.id, peer)?;
            super::receipts::route(&tx, &evidence, &entry.id)?;
            consumed_receipts.push(evidence);
        }
    }
    repository::save_rules_in_transaction(&tx, &draft.rules)?;
    let pending = if draft.receipt_batch {
        rows.iter()
            .enumerate()
            .filter_map(|(i, row)| (!draft.is_selected(i, row)).then_some(i))
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    if pending
        .iter()
        .any(|i| draft.corrections.contains_key(i) || draft.payee_overrides.contains_key(i))
    {
        let mut remaining = draft.clone();
        remaining.keep_receipts(&pending);
        remaining.refresh(&tx)?;
        save(&tx, &remaining)?;
    } else {
        tx.execute(
            "DELETE FROM finance_import_drafts WHERE singleton=?1",
            params![1],
        )?;
    }
    let indices = selected.into_iter().map(|(i, _)| i).collect::<Vec<_>>();
    let receipt = Receipt {
        name: draft.name.clone(),
        entries: indices
            .into_iter()
            .map(|i| {
                rows[i]
                    .transaction
                    .take()
                    .expect("selected validated transaction")
            })
            .collect(),
        consumed_receipts,
    };
    tx.commit()?;
    Ok(Some(receipt))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::statement::{CanonicalSource, fixtures};
    use crate::{
        account::{AccountKind, defaults},
        statement::Provider,
    };
    fn pair() -> statement::Report {
        let mut dinner = fixtures::row(
            3,
            "2026-07-02T19:30:00",
            "餐厅",
            -6800,
            Kind::Expense,
            "银行卡",
        );
        dinner.category_hint = Some("dining".into());
        dinner.reference = Some("trade-9".into());
        let mut shop = fixtures::row(
            4,
            "2026-07-03T19:30:00",
            "超市",
            -1000,
            Kind::Expense,
            "银行卡",
        );
        shop.category_hint = Some("groceries".into());
        shop.reference = Some("trade-10".into());
        fixtures::report(CanonicalSource::Alipay, vec![dinner, shop])
    }
    fn create(
        connection: &Connection,
        name: &str,
        report: statement::Report,
    ) -> Result<Draft, Error> {
        create_parsed(connection, name, report)
    }
    fn db() -> Connection {
        navi_storage::memory(&[crate::SCHEMA]).unwrap()
    }
    fn mapped(db: &Connection) -> Draft {
        let mut d = create(db, "a.csv", pair()).unwrap();
        d.rules.remember_method(
            Provider::Alipay,
            "银行卡",
            Account::parse("资产:银行").unwrap(),
        );
        save(db, &d).unwrap();
        d
    }
    #[test]
    fn large_file_edits_leave_source_untouched_and_expire_with_review() {
        let db = db();
        let mut report = pair();
        let template = report.rows[0].clone();
        report.rows = (1..=10_000)
            .map(|i| {
                let mut row = template.clone();
                row.reference = Some(format!("trade-{i}"));
                row.line = Some(i);
                row
            })
            .collect();
        report.candidates = report.rows.len();
        let old = create(&db, "review.csv", report).unwrap();
        let mut draft = old.clone();
        assert!(Arc::ptr_eq(&old.parsed, &draft.report()));
        draft.rules.remember_method(
            Provider::Alipay,
            "银行卡",
            Account::parse("资产:银行").unwrap(),
        );
        draft.selected.insert(4_999, false);
        db.execute_batch(
            "CREATE TRIGGER reject_rewrite BEFORE UPDATE OF body ON finance_import_drafts
            BEGIN SELECT RAISE(ABORT,'source rewritten'); END;",
        )
        .unwrap();
        save_edit(&db, &old, &draft).unwrap();
        let mut last = draft.clone();
        last.payee_overrides.insert(8_000, "Grocer".into());
        save_edit(&db, &draft, &last).unwrap();
        let (source, choices): (i64, i64) = db
            .query_row(
                "SELECT length(CAST(body AS BLOB)),length(CAST(decisions AS BLOB))
            FROM finance_import_drafts JOIN finance_import_edits USING(singleton)",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        eprintln!("10,000 rows: {source} source bytes, {choices} bytes per edit");
        assert!(choices < 512 && source > 1_000_000);
        assert_eq!(active(&db).unwrap().as_ref(), Some(&last));
        let started = std::time::Instant::now();
        let receipt = confirm(&db, &last).unwrap().unwrap();
        eprintln!("10,000-row confirmation: {:?}", started.elapsed());
        assert_eq!(receipt.entries().len(), 9_999);
        assert_eq!(repository::transactions(&db).unwrap().len(), 9_999);
        assert!(active(&db).unwrap().is_none());
        let next = create(&db, "review.csv", pair()).unwrap();
        assert!(matches!(
            save_edit(&db, &draft, &last),
            Err(Error::RecordChanged)
        ));
        assert_eq!(active(&db).unwrap(), Some(next));
    }

    #[test]
    fn history_tracks_current_differences_without_counting_file_rows_as_capture() {
        use crate::import::{
            audit::history::{self, Reason},
            receipts,
        };
        let db = db();
        let not_mapped = create(&db, "first.csv", pair()).unwrap();
        assert!(history::save(&db, &not_mapped).is_err());
        discard(&db).unwrap();
        let draft = mapped(&db);
        assert!(history::recent(&db, 4, None, 0).unwrap().is_empty());
        let mut one = pair();
        one.rows.truncate(1);
        one.rows[0].line = Some(1);
        one.candidates = 1;
        receipts::enqueue_from(&db, &one, None, "capture").unwrap();
        history::save(&db, &draft).unwrap();
        let first = history::recent(&db, 4, Some(1), 1).unwrap().remove(0);
        assert_eq!(
            (
                first.total,
                first.captured,
                first.matched_then,
                first.outstanding
            ),
            (2, 1, 0, 2)
        );
        assert_eq!(first.differences.len(), 1);
        assert_eq!(first.differences[0].reason, Reason::Unmatched);
        assert!(!first.changed);
        assert!(repository::transactions(&db).unwrap().is_empty());
        let batch = confirm(&db, &draft).unwrap().unwrap();
        let after = history::recent(&db, 4, Some(1), 2).unwrap().remove(0);
        assert_eq!((after.outstanding, after.captured), (0, 1));
        assert!(after.changed);
        let second = mapped(&db);
        history::save(&db, &second).unwrap();
        let latest = || history::recent(&db, 1, Some(2), 12).unwrap().remove(0);
        let then = latest();
        assert_eq!((then.matched_then, then.expenses, then.captured), (2, 2, 1));
        assert!(!then.changed);
        let mut changed = batch.entries()[1].clone();
        for p in &mut changed.postings {
            p.amount *= 2;
        }
        repository::save(&db, &changed).unwrap();
        assert!(matches!(
            history::save(&db, &second),
            Err(Error::RecordChanged)
        ));
        let changed_report = latest();
        assert!(changed_report.changed);
        assert_eq!(changed_report.differences[0].reason, Reason::Different);
        assert_eq!(
            changed_report.differences[0].transaction.as_ref(),
            Some(&changed.id)
        );
        repository::remove_confirmed(&db, &changed).unwrap();
        let removed = latest();
        assert_eq!(removed.differences[0].reason, Reason::Unmatched);
        assert_eq!(removed.captured, 1);
        discard(&db).unwrap();
        let tx = db.unchecked_transaction().unwrap();
        let renamed = Account::parse("资产:新名字").unwrap();
        repository::rename_account(&tx, &removed.account, &renamed).unwrap();
        tx.commit().unwrap();
        assert_eq!(latest().account, renamed);
        history::validate(&db).unwrap();
        db.execute(
            "UPDATE finance_reconciliations SET body='{}' WHERE id=1",
            [],
        )
        .unwrap();
        assert!(history::validate(&db).is_err());
    }

    #[test]
    fn wrong_day_is_not_a_match_or_capture_even_with_the_same_reference_and_amount() {
        use crate::import::{
            audit::{self, history},
            receipts,
        };
        let conn = db();
        let draft = mapped(&conn);
        let wrong_day = "2026-07-01T19:30:00".parse().unwrap();
        let mut pending = pair();
        pending.rows.truncate(1);
        pending.rows[0].line = Some(1);
        pending.rows[0].at = wrong_day;
        pending.candidates = 1;
        receipts::enqueue_from(&conn, &pending, None, "capture").unwrap();
        history::save(&conn, &draft).unwrap();
        assert_eq!(history::recent(&conn, 1, None, 0).unwrap()[0].captured, 0);
        confirm(&conn, &draft).unwrap().unwrap();
        assert_eq!(receipts::count(&conn).unwrap(), 1);

        let conn = db();
        let draft = mapped(&conn);
        pending.rows[0].at = draft.parsed.rows[0].at;
        receipts::enqueue_from(&conn, &pending, None, "capture").unwrap();
        let batch = confirm(&conn, &draft).unwrap().unwrap();
        let mut edited = batch.entries()[0].clone();
        edited.at = wrong_day;
        repository::save(&conn, &edited).unwrap();
        let draft = mapped(&conn);
        let preview = audit::audit(&draft, &draft.review());
        assert_eq!(preview.date_changes, [0]);
        assert_eq!(preview.matched, 1);
        history::save(&conn, &draft).unwrap();
        let saved = history::recent(&conn, 1, Some(1), 10).unwrap().remove(0);
        assert_eq!(
            (saved.captured, saved.matched_then, saved.outstanding),
            (0, 1, 1)
        );
        assert!(!saved.changed);
        assert_eq!(saved.uncaptured.len(), 2);
        assert_eq!(saved.uncaptured[0].transaction.as_ref(), Some(&edited.id));
    }

    #[test]
    fn history_scopes_reverse_comparisons_and_excludes_repeated_rows_and_income() {
        use crate::import::audit::history::{self, Reason};
        let db = db();
        let draft = mapped(&db);
        let batch = confirm(&db, &draft).unwrap().unwrap();
        let mut manual = batch.entries()[0].clone();
        manual.id = "m".into();
        manual.source = Source::Manual;
        repository::save(&db, &manual).unwrap();
        let mut report = pair();
        report.rows[1].reference = Some("another".into());
        report.rows[1].amount = 1000;
        report.rows[1].kind = Kind::Income;
        report.rows[1].payment_method = Some("钱包".into());
        let mut repeat = report.rows[0].clone();
        repeat.line = Some(5);
        report.rows.push(repeat);
        report.candidates = 3;
        let mut file = create(&db, "compare.csv", report).unwrap();
        file.rules.remember_method(
            Provider::Alipay,
            "钱包",
            Account::parse("资产:钱包").unwrap(),
        );
        save(&db, &file).unwrap();
        history::save(&db, &file).unwrap();
        let reports = history::recent(&db, 4, None, 0).unwrap();
        assert_eq!(reports.len(), 2);
        let wallet = reports.iter().find(|r| r.account.name() == "钱包").unwrap();
        assert_eq!(
            (wallet.expenses, wallet.total, wallet.outstanding),
            (0, 1, 1)
        );
        let bank = reports.iter().find(|r| r.account.name() == "银行").unwrap();
        assert_eq!(
            (bank.expenses, bank.total, bank.captured, bank.outstanding),
            (1, 1, 0, 1)
        );
        assert!(!bank.changed);
        let expanded = history::recent(&db, 4, Some(bank.id), 1).unwrap();
        let detail = expanded.iter().find(|r| r.id == bank.id).unwrap();
        assert_eq!(detail.differences[0].reason, Reason::LedgerOnly);
        assert_eq!(
            detail.differences[0].transaction.as_ref(),
            Some(&batch.entries()[1].id)
        );
    }

    #[test]
    fn audit_is_directional_and_never_decides_to_post() {
        use crate::import::audit::{
            Clue, audit, explain, ledger_only, missing_rules, reverse_range,
        };
        let conn = db();
        let mut d = mapped(&conn);
        let rows = d.review();
        let day = rows[1].row.at.date();
        let bank = Account::parse("资产:银行").unwrap();
        let mut kept = rows[0].transaction.clone().unwrap();
        let mut extra = kept.clone();
        extra.source = Source::Statement {
            provider: "alipay".into(),
            id: "other".into(),
        };
        let period = (None, day);
        let reports = vec![d.parsed.as_ref().clone()];
        assert_eq!(missing_rules(&reports, &d.rules), (0, 1));
        assert_eq!(
            explain(&bank, period, -7800, &[], &reports, None, &d.rules).len(),
            1
        );
        assert!(explain(&bank, period, 7800, &[], &reports, None, &d.rules).is_empty());
        assert!(
            explain(
                &bank,
                (Some(kept.at.date()), day),
                -6800,
                &[],
                &reports,
                None,
                &d.rules
            )
            .is_empty()
        );
        d.journal = Arc::new(vec![kept.clone(), extra]);
        assert!(matches!(
            explain(&bank, period, 6800, &d.journal, &[], None, &d.rules).as_slice(),
            [Clue::Repeated(..)]
        ));
        assert!(explain(&bank, period, -6800, &d.journal, &reports, None, &d.rules).is_empty());
        let rows = d.review();
        let summary = audit(&d, &rows);
        assert_eq!((summary.matched, summary.compared), (1, 2));
        assert_eq!(summary.movement["CNY"], (-7800, -6800));
        assert_eq!(summary.expenses, [1]);
        assert_eq!(ledger_only(&d, &rows), [1]);
        kept.postings
            .iter_mut()
            .find(|p| p.account == bank)
            .unwrap()
            .account = Account::parse("资产:别的卡").unwrap();
        d.journal = Arc::new(vec![kept]);
        assert_eq!(audit(&d, &d.review()).account_changes, [0]);
        d.rules.methods.clear();
        assert!(reverse_range(&d, &d.review()).is_none());
        assert!(repository::transactions(&conn).unwrap().is_empty());
    }

    fn parsed_report(id: &str, version: &str) -> statement::Report {
        statement::Report {
            provider: Provider::Extension(
                statement::ExtensionProvider::new(id, "Sample reader".into(), version.into())
                    .unwrap(),
            ),
            rows: vec![statement::Row {
                line: Some(2),
                at: "2026-12-05T12:00:00".parse().unwrap(),
                has_time: true,
                description: "Lunch".into(),
                payee: Some("Lunch".into()),
                item: None,
                provider_type: None,
                payment_method: Some("Sample card".into()),
                amount: -1234,
                currency: "CNY".into(),
                kind: Kind::Expense,
                category_hint: Some("dining".into()),
                reference: Some("row-1".into()),
            }],
            issues: vec![statement::Issue {
                line: 3,
                code: statement::IssueCode::IgnoredStatus,
            }],
            candidates: 2,
        }
    }

    #[test]
    fn external_report_resumes_without_a_reader_and_keeps_namespace_across_versions() {
        let db = db();
        let bank = Account::parse("资产:建设银行").unwrap();
        let report = parsed_report("sample-bank", "1.0");
        let mut prepared =
            read_parsed("bank.csv", report.clone(), Rules::default(), Vec::new()).unwrap();
        prepared
            .draft
            .rules
            .remember_method(report.provider.clone(), "Sample card", bank.clone());
        keep_prepared(&db, &mut prepared).unwrap();
        let resumed = active(&db).unwrap().unwrap();
        assert!(
            serde_json::to_value(&resumed)
                .unwrap()
                .get("text")
                .is_none()
        );
        assert_eq!(*resumed.report(), report);
        assert_eq!(resumed.review()[0].status, Status::New);
        let receipt = confirm(&db, &resumed).unwrap().unwrap();
        let journal = repository::transactions(&db).unwrap();
        assert_eq!(journal[0].id, "ext:sample-bank:row-1");
        assert_eq!(journal[0].amount_in(&bank), -1234);
        let rules = repository::rules(&db).unwrap();
        assert_eq!(rules.methods["ext:sample-bank"]["Sample card"], bank);
        let new_version = read_parsed(
            "new.csv",
            parsed_report("sample-bank", "2.0"),
            rules.clone(),
            journal.clone(),
        )
        .unwrap();
        assert_eq!(new_version.rows[0].status, Status::Duplicate);
        let other = read_parsed(
            "other.csv",
            parsed_report("other-reader", "2.0"),
            rules,
            journal,
        )
        .unwrap();
        assert_eq!(other.rows[0].status, Status::NeedsAccount);
        undo(&db, &receipt).unwrap();
        assert!(repository::transactions(&db).unwrap().is_empty());
    }

    #[test]
    fn malformed_external_report_cannot_be_persisted_or_restored() {
        let db = db();
        let mut report = parsed_report("sample-bank", "1.0");
        report.rows[0].line = Some(3);
        assert!(read_parsed("bad.csv", report, Rules::default(), Vec::new()).is_err());
        let mut prepared = read_parsed(
            "bank.csv",
            parsed_report("sample-bank", "1.0"),
            Rules::default(),
            Vec::new(),
        )
        .unwrap();
        keep_prepared(&db, &mut prepared).unwrap();
        let mut stored = active(&db).unwrap().unwrap();
        Arc::make_mut(&mut stored.parsed).rows[0].amount = i64::MIN;
        assert!(save(&db, &stored).is_err());
        db.execute(
            "UPDATE finance_import_drafts SET body=?1",
            [serde_json::to_string(&stored).unwrap()],
        )
        .unwrap();
        assert!(validate(&db).is_err());
    }

    #[test]
    fn accepted_merchant_keeps_original_fingerprint_amount_and_category() {
        let db = db();
        let mut original = pair();
        original.rows[0].reference = None;
        let mut draft = create(&db, "no-id.csv", original.clone()).unwrap();
        let bank = Account::parse("资产:银行").unwrap();
        draft
            .rules
            .remember_method(Provider::Alipay, "银行卡", bank.clone());
        save(&db, &draft).unwrap();
        let before = draft.review()[0].clone();
        assert!(before.id.starts_with("fp:"));
        draft.payee_overrides.insert(0, "Standard merchant".into());
        save(&db, &draft).unwrap();
        let resumed = active(&db).unwrap().unwrap();
        let after = &resumed.review()[0];
        assert_eq!(after.id, before.id);
        assert_eq!(after.category, before.category);
        assert_eq!(after.row.amount, before.row.amount);
        assert_eq!(
            after.transaction.as_ref().unwrap().payee,
            "Standard merchant"
        );
        assert_eq!(after.transaction.as_ref().unwrap().amount_in(&bank), -6800);
        let receipt = confirm(&db, &resumed).unwrap().unwrap();
        assert_eq!(receipt.entries()[0].payee, "Standard merchant");
        let again = create(&db, "no-id.csv", original.clone()).unwrap();
        assert_eq!(again.review()[0].status, Status::Duplicate);
        let mut invalid = again.clone();
        invalid.payee_overrides.insert(99, "wrong row".into());
        assert!(save(&db, &invalid).is_err());
        invalid.payee_overrides.clear();
        invalid.payee_overrides.insert(0, "bad\nmerchant".into());
        assert!(save(&db, &invalid).is_err());
    }

    #[test]
    fn import_purposes_follow_confirmation_and_preserve_independently_created_accounts() {
        let db = db();

        let bank = Account::parse("资产:银行").unwrap();
        let unused = Account::parse("资产:未选对方").unwrap();
        let mut draft = mapped(&db);
        draft
            .pending_purposes
            .insert(bank.clone(), AccountPurpose::Wallet);
        draft
            .pending_purposes
            .insert(unused.clone(), AccountPurpose::Cash);
        draft.selected.insert(1, false);
        draft.corrections.insert(
            1,
            Correction {
                kind: Kind::TransferOut,
                category: defaults::other_expense(),
                other: Some(unused.clone()),
            },
        );
        save(&db, &draft).unwrap();
        assert_eq!(active(&db).unwrap(), Some(draft.clone()));
        assert!(!repository::accounts(&db).unwrap().contains(&bank));
        db.execute_batch("CREATE TRIGGER reject_import BEFORE INSERT ON finance_mapping_rules BEGIN SELECT RAISE(ABORT,'full'); END;").unwrap();
        assert!(confirm(&db, &draft).is_err());
        assert!(!repository::accounts(&db).unwrap().contains(&bank));
        assert_eq!(active(&db).unwrap(), Some(draft.clone()));
        db.execute_batch("DROP TRIGGER reject_import").unwrap();
        repository::create_account(&db, &bank).unwrap();
        repository::set_account_purpose(&db, &bank, Some(AccountPurpose::Bank)).unwrap();
        assert_eq!(confirm(&db, &draft).unwrap().unwrap().summary().count, 1);
        assert_eq!(
            repository::account_purposes(&db).unwrap().get(&bank),
            Some(&AccountPurpose::Bank)
        );
        assert!(!repository::accounts(&db).unwrap().contains(&unused));
    }

    #[test]
    fn disabling_a_payment_method_reopens_the_choice_in_live_and_prepared_statements() {
        let db = db();

        let bank = Account::parse("资产:银行").unwrap();
        let mut rules = Rules::default();
        rules.remember_method(Provider::Alipay, "银行卡", bank.clone());
        repository::save_rules(&db, &rules).unwrap();
        let mut pending = read_parsed("pending.csv", pair(), rules, Vec::new()).unwrap();
        let mut live = create(&db, "live.csv", pair()).unwrap();
        live.selected.insert(0, true);
        live.corrections.insert(
            1,
            Correction {
                kind: Kind::TransferIn,
                category: defaults::other_expense(),
                other: Some(bank.clone()),
            },
        );
        save(&db, &live).unwrap();
        let impact = live.archive_impact(&bank).unwrap();
        assert_eq!(impact.methods, live.rules.methods_for_account(&bank));
        assert_eq!(impact.corrections, [1]);
        assert_eq!(impact.deselected, [0]);
        assert_eq!(live, active(&db).unwrap().unwrap());
        repository::set_account_archived(&db, &bank, true).unwrap();
        assert!(repository::rules(&db).unwrap().methods.is_empty());
        let retained = active(&db).unwrap().unwrap();
        assert!(
            retained
                .review()
                .iter()
                .all(|r| r.status == Status::NeedsAccount)
        );
        assert!(retained.corrections[&1].other.is_none());
        assert!(retained.selected.is_empty());
        assert!(save(&db, &live).is_err());
        assert!(confirm(&db, &live).is_err());
        discard(&db).unwrap();
        keep_prepared(&db, &mut pending).unwrap();
        assert_eq!(active(&db).unwrap(), Some(pending.draft));
        assert!(
            pending
                .rows
                .iter()
                .all(|r| r.status == Status::NeedsAccount)
        );
        assert!(repository::transactions(&db).unwrap().is_empty());
    }
    #[test]
    fn draft_resume_commit_and_reimport_keep_identity() {
        let db = db();
        let d = mapped(&db);
        assert!(repository::transactions(&db).unwrap().is_empty());
        assert_eq!(repository::rules(&db).unwrap(), Rules::default());
        let resumed = active(&db).unwrap().unwrap();
        assert_eq!(resumed, d);
        assert_eq!(confirm(&db, &resumed).unwrap().unwrap().summary().count, 2);
        assert!(active(&db).unwrap().is_none());
        assert_eq!(repository::transactions(&db).unwrap().len(), 2);
        let mut again = create(&db, "a.csv", pair()).unwrap();
        assert!(again.review().iter().all(|c| c.status == Status::Duplicate));
        again.selected.insert(0, true);
        save(&db, &again).unwrap();
        assert!(confirm(&db, &again).is_err());
        assert_eq!(repository::transactions(&db).unwrap().len(), 2);
    }
    #[test]
    fn undo_import_is_atomic_and_preserves_later_records_accounts_and_rules() {
        let db = db();

        let mut d = mapped(&db);
        let bank = Account::parse("资产:银行").unwrap();
        d.pending_purposes
            .insert(bank.clone(), AccountPurpose::Bank);
        save(&db, &d).unwrap();
        let receipt = confirm(&db, &d).unwrap().unwrap();
        assert_eq!(
            receipt.summary().amounts[&crate::currency::Currency::CNY].spending,
            7800
        );
        let mut later = repository::transactions(&db).unwrap()[0].clone();
        later.id = "later".into();
        later.source = Source::Manual;
        repository::save(&db, &later).unwrap();
        let mut rules = repository::rules(&db).unwrap();
        rules.remember_payee("New payee", defaults::expense("购物"));
        repository::save_rules(&db, &rules).unwrap();
        let kept = repository::transactions(&db).unwrap();
        db.execute_batch("CREATE TRIGGER prevent_undo BEFORE DELETE ON finance_transactions WHEN OLD.id='alipay:trade-10' BEGIN SELECT RAISE(ABORT,'disk failure'); END;").unwrap();
        assert!(undo(&db, &receipt).is_err());
        assert_eq!(repository::transactions(&db).unwrap(), kept);
        db.execute_batch("DROP TRIGGER prevent_undo").unwrap();
        undo(&db, &receipt).unwrap();
        assert_eq!(repository::transactions(&db).unwrap(), vec![later]);
        assert_eq!(repository::rules(&db).unwrap(), rules);
        assert_eq!(
            repository::account_purposes(&db).unwrap().get(&bank),
            Some(&AccountPurpose::Bank)
        );
        assert!(undo(&db, &receipt).is_err());
        let again = create(&db, "same.csv", pair()).unwrap();
        assert_eq!(again.review()[0].status, Status::PossibleDuplicate);
        assert_eq!(again.review()[1].status, Status::New);
    }

    #[test]
    fn changed_import_row_prevents_undo_of_every_row() {
        let db = db();
        let d = mapped(&db);
        let receipt = confirm(&db, &d).unwrap().unwrap();
        let mut changed = repository::transactions(&db).unwrap()[1].clone();
        changed.note = "Edited after import".into();
        repository::save(&db, &changed).unwrap();
        let before = repository::transactions(&db).unwrap();
        assert!(matches!(undo(&db, &receipt), Err(Error::RecordChanged)));
        assert_eq!(repository::transactions(&db).unwrap(), before);
    }

    #[test]
    fn journal_rules_and_draft_rollback_as_one_batch() {
        let db = db();
        let d = mapped(&db);
        db.execute_batch("CREATE TRIGGER fail_second BEFORE INSERT ON finance_transactions WHEN NEW.id='alipay:trade-10' BEGIN SELECT RAISE(ABORT,'disk failure'); END;").unwrap();
        assert!(confirm(&db, &d).is_err());
        assert!(repository::transactions(&db).unwrap().is_empty());
        assert_eq!(repository::rules(&db).unwrap(), Rules::default());
        assert_eq!(active(&db).unwrap(), Some(d));
        assert!(repository::accounts(&db).unwrap().is_empty());
    }
    #[test]
    fn compact_review_migrates_an_open_statement_and_stays_independent_of_history_size() {
        let db = navi_storage::memory(&[
            include_str!("../schema.sql"),
            include_str!("../receipt_routes.sql"),
            include_str!("../refunds.sql"),
            include_str!("../spending_labels.sql"),
            include_str!("../occurrence.sql"),
        ])
        .unwrap();
        let mut draft = read_parsed("pending.csv", pair(), Rules::default(), vec![])
            .unwrap()
            .draft;
        draft.selected.insert(0, false);
        let empty_size = serde_json::to_vec(&draft).unwrap().len();
        let mut rules = Rules::default();
        rules.remember_method(
            Provider::Alipay,
            "银行卡",
            Account::parse("资产:银行").unwrap(),
        );
        let mut template = read_parsed("history.csv", pair(), rules, vec![])
            .unwrap()
            .rows[0]
            .transaction
            .take()
            .unwrap();
        template.source = Source::Manual;
        let tx = db.unchecked_transaction().unwrap();
        for i in 0..10_000 {
            template.id = format!("manual-{i}");
            repository::save_in_transaction(&tx, &template).unwrap();
        }
        tx.commit().unwrap();
        let mut old = serde_json::to_value(&draft).unwrap();
        old["journal"] = serde_json::to_value(repository::transactions(&db).unwrap()).unwrap();
        db.execute(
            "INSERT INTO finance_import_drafts VALUES(1,?1)",
            [old.to_string()],
        )
        .unwrap();
        db.execute_batch(include_str!("../compact_drafts.sql"))
            .unwrap();
        db.execute_batch(include_str!("../reconciliation.sql"))
            .unwrap();
        let resumed = active(&db).unwrap().unwrap();
        assert_eq!(resumed.journal.len(), 10_000);
        assert_eq!(resumed.selected, draft.selected);
        assert_eq!(resumed.parsed, draft.parsed);
        save(&db, &resumed).unwrap();
        let bytes: i64 = db
            .query_row(
                "SELECT length(CAST(body AS BLOB)) FROM finance_import_drafts",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(bytes, empty_size as i64);
        eprintln!(
            "Two-row draft, 10,000 transactions: {} bytes before migration, {bytes} after; empty history {empty_size}",
            old.to_string().len()
        );
    }

    #[test]
    fn resumed_review_rebuilds_history_and_expires_only_stale_approvals() {
        let db = db();
        let mut draft = mapped(&db);
        let mut entry = draft.review()[0].transaction.clone().unwrap();
        discard(&db).unwrap();
        entry.source = Source::Manual;
        entry.id = "previous".into();
        entry.note = "x".repeat(2048);
        repository::save(&db, &entry).unwrap();
        draft = mapped(&db);
        assert!(Arc::ptr_eq(&draft.journal, &draft.clone().journal));
        draft.selected.insert(0, true);
        draft.selected.insert(1, false);
        save(&db, &draft).unwrap();
        let body: String = db
            .query_row("SELECT body FROM finance_import_drafts", [], |r| r.get(0))
            .unwrap();
        assert!(!body.contains(&entry.note));
        assert!(
            serde_json::from_str::<serde_json::Value>(&body)
                .unwrap()
                .get("journal")
                .is_none()
        );
        assert_eq!(active(&db).unwrap().as_ref(), Some(&draft));
        entry.payee = "Updated".into();
        repository::save(&db, &entry).unwrap();
        assert_eq!(confirm(&db, &draft).unwrap(), None);
        let mut resumed = active(&db).unwrap().unwrap();
        assert_eq!(resumed.journal[0], entry);
        assert_eq!(resumed.review()[0].status, Status::PossibleDuplicate);
        assert!(!resumed.is_selected(0, &resumed.review()[0]));
        assert!(!resumed.is_selected(1, &resumed.review()[1]));
        resumed.selected.insert(0, true);
        save(&db, &resumed).unwrap();
        assert_eq!(confirm(&db, &resumed).unwrap().unwrap().entries().len(), 1);
    }

    #[test]
    fn concurrent_import_requires_fresh_review() {
        let db = db();
        let mut d = mapped(&db);
        let mut other = d.review()[0].transaction.clone().unwrap();
        other.id = "manual".into();
        other.source = Source::Manual;
        repository::save(&db, &other).unwrap();
        assert_eq!(confirm(&db, &d).unwrap(), None);
        assert_eq!(repository::transactions(&db).unwrap().len(), 1);
        d.selected.insert(0, true);
        d.refresh(&db).unwrap();
        save(&db, &d).unwrap();
        assert_eq!(d.review()[0].status, Status::PossibleDuplicate);
        assert!(!d.is_selected(0, &d.review()[0]));
        assert_eq!(confirm(&db, &d).unwrap().unwrap().summary().count, 1);
        assert_eq!(repository::transactions(&db).unwrap().len(), 2);
    }
    #[test]
    fn conflicting_order_numbers_block_both_lines_and_never_overwrite_the_ledger() {
        let db = db();
        let mut draft = mapped(&db);
        let mut report = pair();
        report.rows[1].reference = report.rows[0].reference.clone();
        let rows = draft.review_report(&report);
        assert!(
            rows.iter()
                .all(|c| c.status == Status::Conflict && !c.selected())
        );
        report.rows[1].amount = report.rows[0].amount;
        let rows = draft.review_report(&report);
        assert_eq!(rows[0].status, Status::New);
        assert_eq!(rows[1].exact, Some(crate::import::ExactMatch::File(0)));
        assert!(!draft.is_selected(1, &rows[1]));
        confirm(&db, &draft).unwrap().unwrap();
        report = pair();
        report.rows[0].amount -= 1;
        draft = create(&db, "later.csv", report).unwrap();
        let rows = draft.review();
        assert_eq!(rows[0].status, Status::Conflict);
        assert_eq!(rows[1].status, Status::Duplicate);
        assert!(matches!(
            rows[0].exact,
            Some(crate::import::ExactMatch::Journal(_))
        ));
        draft.selected.insert(0, true);
        save(&db, &draft).unwrap();
        assert!(confirm(&db, &draft).is_err());
        assert_eq!(repository::transactions(&db).unwrap().len(), 2);
    }

    #[test]
    fn repeated_purchases_only_suggest_consistent_categories_and_manual_money_is_not_reposted() {
        let db = db();
        let draft = mapped(&db);
        let row = &draft.parsed.rows[0];
        let mut t = draft.review()[0].transaction.clone().unwrap();
        t.source = Source::Manual;
        t.id = "manual".into();
        t.postings
            .iter_mut()
            .find(|p| p.account.is_cash())
            .unwrap()
            .account = Account::parse("资产:零钱").unwrap();
        let mut other = t.clone();
        other.id = "manual-2".into();
        let mut journal = vec![t, other];
        let candidate = crate::import::prepare(&pair(), &draft.rules, &journal).remove(0);
        assert_eq!(candidate.status, Status::PossibleDuplicate);
        assert!(!candidate.selected());
        assert_eq!(
            crate::import::suggested_category(&journal, row),
            Some(crate::import::CategorySuggestion {
                account: defaults::expense("餐饮"),
                purchases: 2,
                payment: Some(Account::parse("资产:零钱").unwrap()),
                includes_variants: false
            })
        );
        assert!(crate::import::remembered_category(&draft.rules, row).is_none());
        let mut variant = row.clone();
        variant.payee = Some(" Ｍｕｓｉｃ　Plus ".into());
        journal[0].payee = "Music Plus".into();
        journal[1].payee = "MUSIC  PLUS".into();
        let suggestion = crate::import::suggested_category(&journal, &variant).unwrap();
        assert!(suggestion.includes_variants);
        assert_eq!(suggestion.purchases, 2);
        assert!(crate::import::remembered_category(&draft.rules, &variant).is_none());
        journal[1].payee = "Music Plus 2".into();
        assert!(crate::import::suggested_category(&journal, &variant).is_none());
        journal[1].payee = "Music Plus".into();
        journal[0]
            .postings
            .iter_mut()
            .find(|p| !p.account.is_cash())
            .unwrap()
            .account = defaults::expense("购物");
        assert_eq!(crate::import::suggested_category(&journal, &variant), None);
    }

    #[test]
    fn partial_refund_links_are_checked_atomic_and_reversible() {
        use crate::import::refunds;
        let db = db();
        let d = mapped(&db);
        let purchase = confirm(&db, &d).unwrap().unwrap();
        let id = "alipay:trade-9";
        let mut report = pair();
        for (i, row) in report.rows.iter_mut().enumerate() {
            row.reference = Some(format!("refund-{i}"));
            row.kind = Kind::Refund;
            row.amount = 4000;
            row.payee = Some("餐厅".into());
        }
        let mut draft = create(&db, "refund.csv", report).unwrap();
        let rows = draft.review();
        assert_eq!(
            refunds::candidates(&draft, &rows, 0, refunds::returned(&db).unwrap())[0].id,
            id
        );
        for i in 0..2 {
            draft.refunds.insert(i, id.into());
            draft.corrections.insert(
                i,
                Correction {
                    kind: Kind::Refund,
                    category: defaults::expense("餐饮"),
                    other: None,
                },
            );
        }
        assert!(
            refunds::candidates(&draft, &draft.review(), 1, refunds::returned(&db).unwrap())
                .is_empty()
        );
        save(&db, &draft).unwrap();
        assert!(confirm(&db, &draft).is_err());
        assert!(refunds::links(&db, id).unwrap().is_empty());
        assert_eq!(repository::transactions(&db).unwrap().len(), 2);
        draft.selected.insert(1, false);
        save(&db, &draft).unwrap();
        let receipt = confirm(&db, &draft).unwrap().unwrap();
        assert_eq!(refunds::returned(&db).unwrap()[id], 4000);
        let mut invalid = receipt.entries[0].clone();
        for p in &mut invalid.postings {
            p.amount *= 2;
        }
        assert!(repository::save(&db, &invalid).is_err());
        assert_eq!(refunds::returned(&db).unwrap()[id], 4000);
        assert!(undo(&db, &purchase).is_err());
        let removed = repository::remove_confirmed(&db, &receipt.entries[0]).unwrap();
        assert!(refunds::links(&db, id).unwrap().is_empty());
        repository::restore_removed(&db, &removed).unwrap();
        assert_eq!(refunds::links(&db, id).unwrap().len(), 1);
        undo(&db, &receipt).unwrap();
        assert!(refunds::links(&db, id).unwrap().is_empty());
        undo(&db, &purchase).unwrap();
    }

    #[test]
    fn explicit_refund_reverses_expense_and_repayment_needs_counteraccount() {
        let db = db();
        let rows = vec![
            fixtures::row(
                3,
                "2026-07-02",
                "商户退款",
                6800,
                Kind::Refund,
                "招商银行信用卡(1234)",
            ),
            fixtures::row(
                4,
                "2026-07-03",
                "自动还款",
                10000,
                Kind::TransferIn,
                "招商银行信用卡(1234)",
            ),
            fixtures::row(
                5,
                "2026-07-04",
                "不明贷记",
                1000,
                Kind::NeedsDirection,
                "招商银行信用卡(1234)",
            ),
        ];
        let mut d = create(
            &db,
            "card.txt",
            fixtures::report(CanonicalSource::CmbCredit, rows),
        )
        .unwrap();
        let card = Account::parse("负债:信用卡").unwrap();
        d.rules.remember_method(
            Provider::CmbCreditCard,
            "招商银行信用卡(1234)",
            card.clone(),
        );
        let rows = d.review();
        assert_eq!(rows.len(), 3);
        let refund = rows[0].transaction.as_ref().unwrap();
        assert_eq!(refund.amount_in(&defaults::other_expense()), -6800);
        assert_eq!(refund.amount_in(&card), 6800);
        assert_eq!(rows[1].status, Status::NeedsAttention);
        assert!(rows[1].transaction.is_none());
        assert_eq!(rows[2].status, Status::NeedsAttention);
        d.corrections.insert(
            1,
            Correction {
                kind: Kind::TransferIn,
                category: defaults::other_expense(),
                other: Some(Account::parse("资产:银行").unwrap()),
            },
        );
        let t = d.review()[1].transaction.clone().unwrap();
        assert_eq!(t.amount_in(&card), 10000);
        assert!(
            t.postings
                .iter()
                .all(|p| p.account.kind() != AccountKind::Income
                    && p.account.kind() != AccountKind::Expenses)
        );
    }
    #[test]
    fn refunded_purchase_and_refund_pair_require_explicit_review_before_netting_zero() {
        let db = db();
        let mut buy = fixtures::row(
            3,
            "2026-07-02T19:30:00",
            "餐厅",
            -6800,
            Kind::NeedsDirection,
            "余额",
        );
        buy.reference = Some("buy".into());
        let mut refund =
            fixtures::row(4, "2026-07-03T19:30:00", "餐厅", 6800, Kind::Refund, "余额");
        refund.reference = Some("refund".into());
        let mut d = create(
            &db,
            "pair.csv",
            fixtures::report(CanonicalSource::Alipay, vec![buy, refund]),
        )
        .unwrap();
        let own = Account::parse("资产:支付宝").unwrap();
        d.rules
            .remember_method(Provider::Alipay, "余额", own.clone());
        let rows = d.review();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|c| c.status == Status::NeedsAttention));
        assert!(!d.is_selected(0, &rows[0]) && !d.is_selected(1, &rows[1]));
        for (i, kind) in [(0, Kind::Expense), (1, Kind::Refund)] {
            d.corrections.insert(
                i,
                Correction {
                    kind,
                    category: defaults::expense("餐饮"),
                    other: None,
                },
            );
        }
        d.refunds.insert(1, "alipay:buy".into());
        save(&db, &d).unwrap();
        assert_eq!(confirm(&db, &d).unwrap().unwrap().summary().count, 2);
        assert_eq!(
            crate::import::refunds::links(&db, "alipay:buy")
                .unwrap()
                .len(),
            1
        );
        let entries = repository::transactions(&db).unwrap();
        assert_eq!(journal::balances(&entries)[&own], 0);
        assert_eq!(journal::balances(&entries)[&defaults::expense("餐饮")], 0);
    }
    #[test]
    fn stale_refresh_preserves_concurrent_rules_and_local_pending_mapping() {
        let db = db();
        let mut d = mapped(&db);
        let mut concurrent = Rules::default();
        concurrent.remember_payee("Other payee", defaults::expense("购物"));
        repository::save_rules(&db, &concurrent).unwrap();
        assert_eq!(confirm(&db, &d).unwrap(), None);
        d.refresh(&db).unwrap();
        save(&db, &d).unwrap();
        assert_eq!(confirm(&db, &d).unwrap().unwrap().summary().count, 2);
        let rules = repository::rules(&db).unwrap();
        assert_eq!(rules.payees, concurrent.payees);
        assert!(rules.methods["alipay"].contains_key("银行卡"));
    }
    #[test]
    fn empty_parser_report_is_explicitly_rejected() {
        let db = db();
        assert!(
            create(
                &db,
                "a.csv",
                fixtures::report(CanonicalSource::Generic, vec![])
            )
            .is_err()
        );
        assert!(active(&db).unwrap().is_none());
    }
}
