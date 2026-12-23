//! SQLite-backed import drafts; signals change only after successful writes.
pub(crate) mod automatic;
use crate::{
    features::finance::ledger as finance,
    infrastructure::{
        database::{self as db, Store},
        diagnostics,
    },
};
use navi_finance::{
    import::{
        Status, Summary, receipts,
        store::{self, Draft, Receipt},
    },
    repository,
    statement::{self, CanonicalSource, Provider},
};
use nsh_core::prelude::*;
use std::{collections::BTreeSet, sync::Arc};
/// The owner lets one phone save payments by itself, never the next one.
pub(crate) const STORE: Store = Store {
    device_only: &["device_auto_record"],
    ..Store::new(&[("device_auto_record", "enabled")])
};

/// The available statement reader choices. Automatic and the three explicit
/// source choices dispatch to the same signed offline package; all other
/// imports are opt-in file choices in their own parser namespaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reader {
    Automatic,
    Alipay,
    Wechat,
    Cmb,
    Ccb,
    Extension {
        id: String,
        name: String,
        version: String,
        suffixes: Vec<String>,
    },
}

impl Reader {
    pub fn suffixes(&self) -> Vec<String> {
        let formats = match self {
            Self::Automatic => &["csv", "xlsx", "txt"][..],
            Self::Alipay | Self::Ccb => &["csv"],
            Self::Wechat => &["xlsx", "csv"],
            Self::Cmb => &["txt"],
            Self::Extension { suffixes, .. } => return suffixes.clone(),
        };
        formats.iter().map(|suffix| (*suffix).to_owned()).collect()
    }

    /// Apply the reader's actual parser limit before the native picker reads bytes.
    pub fn max_file_bytes(&self) -> usize {
        match self {
            Self::Extension { .. } => navi_extensions::importer::MAX_IMPORT_FILE_BYTES + 3,
            _ => navi_finance::statement::MAX_FILE_BYTES,
        }
    }

    fn expected_source(&self) -> Option<navi_extensions::ImportSource> {
        use navi_extensions::ImportSource;
        match self {
            Self::Alipay => Some(ImportSource::Alipay),
            Self::Wechat => Some(ImportSource::Wechat),
            Self::Ccb => Some(ImportSource::Ccb),
            Self::Cmb => Some(ImportSource::CmbCredit),
            _ => None,
        }
    }

    fn is_canonical(&self) -> bool {
        !matches!(self, Self::Extension { .. })
    }
}

pub fn canonical_available() -> bool {
    crate::extension_host::canonical_statement_importer().is_some()
}

pub fn readers() -> Vec<Reader> {
    let mut readers = if canonical_available() {
        vec![
            Reader::Automatic,
            Reader::Alipay,
            Reader::Wechat,
            Reader::Cmb,
            Reader::Ccb,
        ]
    } else {
        Vec::new()
    };
    readers.extend(
        crate::extension_host::importers()
            .into_iter()
            .filter_map(|ext| {
                let manifest = ext.manifest();
                if manifest.id == crate::extension_host::registry::providers::STATEMENT_IMPORTERS {
                    return None;
                }
                Some(Reader::Extension {
                    id: manifest.id.clone(),
                    name: manifest.name.clone(),
                    version: manifest.version.clone(),
                    suffixes: manifest.importer.as_ref()?.extensions.clone(),
                })
            }),
    );
    readers
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OpenFailure {
    #[error("resume or discard the current import first")]
    Busy,
    #[error("unreadable statement file")]
    Unreadable,
    #[error("statement exceeds the reader size limit")]
    TooLarge,
    #[error("bundled statement importer is unavailable")]
    ImporterUnavailable,
    #[error("statement is not from the selected reader")]
    ReaderMismatch,
    #[error("the selected extension importer could not read the file")]
    ExtensionFailed,
    #[error("cannot store statement draft")]
    Storage,
}

#[derive(Clone, Default, PartialEq)]
enum State {
    #[default]
    Empty,
    Review {
        draft: Arc<Draft>,
        report: Arc<statement::Report>,
        rows: Arc<Vec<navi_finance::import::Candidate>>,
        selected: Summary,
        audit: Option<Arc<navi_finance::import::audit::Audit>>,
    },
}

// Both startup and restore build the same projection on the database thread.
fn prepare_review(draft: Draft) -> store::Prepared {
    let report = draft.report();
    let rows = draft.review_report(&report);
    store::Prepared {
        draft,
        report,
        rows,
    }
}
fn read_review(c: &rusqlite::Connection) -> Result<State, String> {
    store::active(c).map(State::new).map_err(|e| e.to_string())
}
impl State {
    fn new(draft: Option<Draft>) -> Self {
        draft.map_or(Self::Empty, |draft| Self::prepared(prepare_review(draft)))
    }
    fn prepared(review: store::Prepared) -> Self {
        Self::from_parts(
            Arc::new(review.draft),
            review.report,
            Arc::new(review.rows),
            None,
        )
    }
    fn from_parts(
        draft: Arc<Draft>,
        report: Arc<statement::Report>,
        rows: Arc<Vec<navi_finance::import::Candidate>>,
        cached_audit: Option<Arc<navi_finance::import::audit::Audit>>,
    ) -> Self {
        let audit = (!draft.receipt_batch).then(|| {
            cached_audit
                .unwrap_or_else(|| Arc::new(navi_finance::import::audit::audit(&draft, &rows)))
        });
        let selected = Summary::from_entries(
            rows.iter()
                .enumerate()
                .filter(|(i, c)| draft.is_selected(*i, c))
                .filter_map(|(_, c)| c.transaction.as_ref()),
        );
        Self::Review {
            draft,
            report,
            rows,
            selected,
            audit,
        }
    }
}
fn state() -> Signal<State> {
    global::<State>()
}
#[derive(Clone, Default, PartialEq)]
struct Generation(u64);

pub(crate) fn generation() -> u64 {
    global::<Generation>().with(|g| g.0)
}

pub(crate) fn save_reconciliation(draft: &Draft) -> Result<(), String> {
    db::with(|c| navi_finance::import::audit::history::save(c, draft))
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())
}

pub(crate) fn current_audit() -> Option<Arc<navi_finance::import::audit::Audit>> {
    state().with(|s| match s {
        State::Review { audit, .. } => audit.clone(),
        State::Empty => None,
    })
}

fn publish_state(next: State) {
    global::<Generation>().update(|g| g.0 += 1);
    state().set(next);
}
#[derive(Clone, Default, PartialEq)]
struct PendingReceipts(usize);

pub fn receipt_count() -> usize {
    global::<PendingReceipts>().with(|value| value.0)
}

pub(super) fn review_action(
    row: &navi_finance::import::Candidate,
    rules: &navi_finance::import::Rules,
    has_match: impl FnOnce() -> bool,
) -> Option<navi_extensions::ReceiptAction> {
    use navi_extensions::ReceiptAction;
    match row.status {
        Status::NeedsAccount if has_match() => Some(ReceiptAction::Duplicate),
        Status::NeedsAccount => Some(ReceiptAction::Account),
        Status::PossibleDuplicate => Some(ReceiptAction::Duplicate),
        Status::NeedsAttention | Status::Conflict => Some(ReceiptAction::Details),
        Status::New
            if row.row.kind == statement::Kind::Expense
                && navi_finance::import::remembered_category(rules, &row.row).is_none() =>
        {
            Some(ReceiptAction::Category)
        }
        _ => None,
    }
}

/// Preview without opening a draft or exposing payment evidence to extensions.
pub(crate) async fn receipt_action(
    count: u32,
    blocked: bool,
) -> Result<Option<navi_extensions::ReceiptAction>, String> {
    if count != 1 || blocked {
        return Ok(None);
    }
    if let Some(draft) = current() {
        if ocr_source(&draft).is_some_and(|source| source.needs_review()) {
            return Ok(Some(navi_extensions::ReceiptAction::Details));
        }
        return Ok(rows().first().and_then(|row| {
            review_action(row, &draft.rules, || {
                draft.payment_candidates(0).next().is_some()
            })
        }));
    }
    let journal = finance::transactions_snapshot();
    db::read(move |c| {
        let Some(report) = receipts::next_batch(c).map_err(|e| e.to_string())? else {
            return Ok(None);
        };
        if receipts::ocr::pending(c, &report)
            .map_err(|e| e.to_string())?
            .is_some_and(|source| source.needs_review())
        {
            return Ok(Some(navi_extensions::ReceiptAction::Details));
        }
        let rules = repository::rules(c).map_err(|e| e.to_string())?;
        let candidates = navi_finance::import::prepare(&report, &rules, &journal);
        Ok(candidates.first().and_then(|row| {
            review_action(row, &rules, || store::receipt_has_match(&report, &journal))
        }))
    })
    .await
}

/// A saved file import awaiting confirmation is one pending task, independent
/// of the queued individual payment receipts.
pub fn statement_pending() -> bool {
    current().is_some_and(|draft| !draft.receipt_batch)
}

fn publish_receipt_count(count: usize) {
    if untracked(receipt_count) != count {
        global::<PendingReceipts>().set(PendingReceipts(count));
        global::<Generation>().update(|g| g.0 += 1);
        if count == 0 {
            crate::platform::accessibility::clear_reminder();
        }
    }
}

fn refresh_receipts() -> Result<(), String> {
    let count = db::with(receipts::count)
        .ok_or("database unavailable")?
        .map_err(|error| error.to_string())?;
    publish_receipt_count(count);
    Ok(())
}
pub fn has_draft() -> bool {
    state().with(|s| !matches!(s, State::Empty))
}
pub fn current() -> Option<Arc<Draft>> {
    state().with(|s| match s {
        State::Review { draft, .. } => Some(draft.clone()),
        _ => None,
    })
}
pub fn report() -> Option<Arc<statement::Report>> {
    state().with(|s| match s {
        State::Review { report, .. } => Some(report.clone()),
        _ => None,
    })
}
pub fn rows() -> Arc<Vec<navi_finance::import::Candidate>> {
    state().with(|s| match s {
        State::Review { rows, .. } => rows.clone(),
        _ => Arc::default(),
    })
}
pub fn selected_summary() -> Summary {
    state().with(|s| match s {
        State::Review { selected, .. } => selected.clone(),
        _ => Summary::default(),
    })
}
pub fn load() -> Result<(), String> {
    let publish = db::with(read_snapshot).ok_or("database unavailable")??;
    publish();
    Ok(())
}
pub(crate) fn read_snapshot(c: &rusqlite::Connection) -> Result<impl FnOnce() + use<>, String> {
    let next = read_review(c)?;
    let count = receipts::count(c).map_err(|e| e.to_string())?;
    Ok(move || {
        publish_state(next);
        publish_receipt_count(count);
    })
}

pub(crate) fn publish_review(draft: Draft) {
    publish_state(State::new(Some(draft)));
}
pub async fn open_file(name: String, bytes: Vec<u8>) -> Result<(), OpenFailure> {
    // Only the exact bundled automatic reader receives an explicitly shared
    // statement. Arbitrary installed parsers never receive shared files.
    open_reader(Reader::Automatic, name, bytes).await
}

pub async fn open_reader(reader: Reader, name: String, bytes: Vec<u8>) -> Result<(), OpenFailure> {
    if untracked(has_draft) {
        return Err(OpenFailure::Busy);
    }
    let (report, lease) = parse_reader(reader, name.clone(), bytes).await?;
    // Snapshot the complete ledger and mapping rules off the event loop.
    let (rules, journal) = db::read(|c| {
        Ok((
            repository::rules(c).map_err(|e| e.to_string())?,
            repository::transactions(c).map_err(|e| e.to_string())?,
        ))
    })
    .await
    .map_err(|_| OpenFailure::Storage)?;
    let (send, receive) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let result = store::read_parsed(&name, report, rules, journal)
            .map_err(|_| OpenFailure::ExtensionFailed);
        let _ = send.send(result);
    });
    let mut prepared = receive.await.map_err(|_| OpenFailure::ExtensionFailed)??;
    if !lease.current() {
        return Err(OpenFailure::ExtensionFailed);
    }
    db::with(|c| store::keep_prepared(c, &mut prepared))
        .ok_or(OpenFailure::Storage)?
        .map_err(|_| {
            if untracked(has_draft) {
                OpenFailure::Busy
            } else {
                OpenFailure::Storage
            }
        })?;
    publish_state(State::prepared(prepared));
    Ok(())
}

/// Explicitly supplied receipt text uses the same signed parser, but may be
/// staged while an ordinary import is open. No records are written here.
pub async fn enqueue_receipt(text: &str) -> Result<bool, OpenFailure> {
    let trace = diagnostics::new_trace();
    enqueue(text, Some(&trace), Delivery::Shared).await
}

pub(crate) async fn enqueue_ocr(
    ocr: navi_ocr::Candidate,
    image: Vec<u8>,
    trace: Option<&str>,
) -> Result<bool, OpenFailure> {
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| OpenFailure::Storage)?;
    let stem = format!("receipt-{:032x}", u128::from_be_bytes(random));
    let source = receipts::ocr::Source {
        image: crate::infrastructure::photos::capture_name(&stem, &image),
        check_amount: ocr.check_amount,
        check_time: ocr.check_time,
        check_reference: ocr.check_reference,
    };
    enqueue(&ocr.text, trace, Delivery::Ocr(source, image)).await
}

pub(super) fn ocr_source(draft: &Draft) -> Option<receipts::ocr::Source> {
    if !draft.receipt_batch || draft.parsed.rows.len() != 1 {
        return None;
    }
    // A completed check can change the flags without changing parsed values.
    generation();
    db::with(|c| receipts::ocr::pending(c, &draft.parsed))?.ok()?
}

pub(super) fn correct_ocr(
    draft: &Draft,
    amount: &str,
    time: &str,
    reference: &str,
) -> Result<(), repository::Error> {
    let updated = db::with(|c| receipts::ocr::correct(c, draft, amount, time, reference))
        .ok_or(repository::Error::Missing)??;
    publish_review(updated);
    Ok(())
}

enum Delivery<'a> {
    Capture(&'a mut store::automatic::Captures),
    Shared,
    Ocr(receipts::ocr::Source, Vec<u8>),
}

async fn enqueue(
    text: &str,
    trace: Option<&str>,
    delivery: Delivery<'_>,
) -> Result<bool, OpenFailure> {
    let trace = trace.filter(|id| diagnostics::valid_trace(id));
    let parsed = parse_reader(
        Reader::Automatic,
        "payment-receipt.txt".into(),
        text.as_bytes().to_vec(),
    )
    .await
    .and_then(|(report, lease)| {
        if !lease.current() {
            Err(OpenFailure::ExtensionFailed)
        } else if report.rows.len() != 1 || !report.issues.is_empty() {
            Err(OpenFailure::Unreadable)
        } else {
            Ok((report, lease))
        }
    });
    if trace.is_some() {
        crate::infrastructure::diagnostics::emit(
            "payment.ingest",
            "parse.finished",
            if parsed.is_ok() { "success" } else { "failed" },
            parsed.is_err().then_some("parser_failed"),
            trace,
            None,
            None,
            None,
        );
    }
    let (report, _lease) = parsed?;
    let source = match report.provider.key() {
        "wechat" => Some("wechat"),
        "alipay" => Some("alipay"),
        "bank-sms" => Some("bank-sms"),
        _ => None,
    };
    let capture = matches!(delivery, Delivery::Capture(_));
    let inserted = db::with(|c| -> Result<_, repository::Error> {
        let added = match delivery {
            Delivery::Capture(batch) => batch.enqueue(c, report, trace)?,
            Delivery::Shared => receipts::enqueue_from(c, &report, trace, "shared")?,
            Delivery::Ocr(source, image) => {
                let tx = c.unchecked_transaction()?;
                let outcome = receipts::ocr::enqueue(&tx, &report, trace, &source)?;
                if outcome.inserted() {
                    crate::infrastructure::photos::keep(&source.image, &image)
                        .map_err(|_| repository::Error::Invalid("could not keep receipt image"))?;
                }
                tx.commit()?;
                outcome
            }
        };
        Ok((added, receipts::count(c)?))
    })
    .ok_or(OpenFailure::Storage)
    .and_then(|result| result.map_err(|_| OpenFailure::Storage));
    if trace.is_some() {
        match &inserted {
            Ok((
                receipts::EnqueueOutcome::Duplicate {
                    rule,
                    related_trace,
                },
                _,
            )) => {
                diagnostics::receipt_duplicate(trace, *rule, related_trace.as_deref(), source);
            }
            result => {
                let (outcome, reason) = if result.is_ok() {
                    ("success", None)
                } else {
                    ("failed", Some("enqueue_failed"))
                };
                diagnostics::emit(
                    "payment.ingest",
                    "queue.inserted",
                    outcome,
                    reason,
                    trace,
                    None,
                    None,
                    source,
                );
            }
        }
    }
    let (added, count) = inserted?;
    if !capture {
        publish_receipt_count(count);
    }
    Ok(added.inserted())
}

fn traces_for<'a>(
    provider: &Provider,
    rows: impl IntoIterator<Item = &'a statement::Row>,
) -> Vec<String> {
    // Diagnostics cannot interrupt the review if metadata is unavailable.
    db::with(|c| receipts::trace_ids(c, provider, rows))
        .and_then(Result::ok)
        .unwrap_or_default()
}

fn receipt_event<'a>(
    event: &'static str,
    outcome: &'static str,
    reason: Option<&'static str>,
    traces: impl IntoIterator<Item = &'a str>,
    known_receipt_review: bool,
) {
    let mut traces = traces.into_iter().peekable();
    if traces.peek().is_none() && known_receipt_review {
        diagnostics::emit(
            "payment.ingest",
            event,
            outcome,
            reason,
            None,
            None,
            None,
            None,
        );
    }
    for trace in traces {
        diagnostics::emit(
            "payment.ingest",
            event,
            outcome,
            reason,
            Some(trace),
            None,
            None,
            None,
        );
    }
}

/// Called by the mounted review page, once per receipt in its visible draft.
pub(crate) fn review_opened(report: &statement::Report, seen: &mut BTreeSet<String>) {
    for trace in traces_for(&report.provider, &report.rows) {
        if seen.insert(trace.clone()) {
            receipt_event("review.opened", "success", None, [trace.as_str()], false);
        }
    }
}

async fn prepare_receipt_review() -> Result<store::Prepared, String> {
    let result = db::read(|c| store::prepare_receipts(c, None).map_err(|error| error.to_string()))
        .await
        .and_then(|prepared| prepared.ok_or_else(|| "no pending receipts".into()));
    if result.is_err() {
        diagnostics::emit(
            "payment.ingest",
            "review.prepared",
            "failed",
            Some("review_failed"),
            None,
            None,
            None,
            None,
        );
    }
    result
}

fn publish_receipt_review(
    prepared: store::Prepared,
    saved: Result<(), String>,
    previous: Option<&statement::Report>,
) -> Result<(), String> {
    let rows: Vec<_> = prepared
        .report
        .rows
        .iter()
        .filter(|row| {
            saved.is_err()
                || !previous.is_some_and(|old| {
                    old.provider == prepared.report.provider
                        && old
                            .rows
                            .iter()
                            .any(|before| before.reference == row.reference)
                })
        })
        .collect();
    let traces = traces_for(&prepared.report.provider, rows.iter().copied());
    receipt_event(
        "review.prepared",
        if saved.is_ok() { "success" } else { "failed" },
        saved.is_err().then_some("review_failed"),
        traces.iter().map(String::as_str),
        !rows.is_empty(),
    );
    saved?;
    publish_state(State::prepared(prepared));
    Ok(())
}

fn replaceable(draft: &Draft) -> bool {
    draft.receipt_batch
        && draft.combine.is_none()
        && draft.selected.is_empty()
        && draft.corrections.is_empty()
        && draft.payee_overrides.is_empty()
        && draft.pending_purposes.is_empty()
        && draft.rules == draft.baseline_rules
}

#[derive(Debug, PartialEq)]
pub(crate) enum FocusError {
    Busy,
    Missing,
    Failed,
}

/// A targeted tap never advances the ordinary queue or discards edits.
pub(crate) async fn focus_receipt(trace: String) -> Result<usize, FocusError> {
    let existing = untracked(current);
    if let Some(draft) = existing.as_ref().filter(|d| !replaceable(d)) {
        if draft.receipt_batch {
            let (_, target) = db::with(|c| receipts::pending(c, &trace))
                .ok_or(FocusError::Failed)?
                .map_err(|_| FocusError::Failed)?
                .ok_or(FocusError::Missing)?;
            if draft.companions.contains(&target) {
                return Ok(0);
            }
            if draft.parsed.provider == target.provider
                && let Some(index) = draft
                    .parsed
                    .rows
                    .iter()
                    .position(|r| r.reference == target.rows[0].reference)
            {
                return Ok(index);
            }
        }
        return Err(FocusError::Busy);
    }
    let mut prepared =
        db::read(move |c| store::prepare_receipts(c, Some(&trace)).map_err(|e| e.to_string()))
            .await
            .map_err(|_| FocusError::Failed)?
            .ok_or(FocusError::Missing)?;
    let saved = db::with(|c| match existing.as_deref() {
        Some(old) => store::replace_prepared_receipts(c, &mut prepared, old),
        None => store::keep_prepared(c, &mut prepared),
    })
    .ok_or(FocusError::Failed)?
    .map_err(|e| e.to_string());
    publish_receipt_review(prepared, saved, None).map_err(|_| FocusError::Failed)?;
    Ok(0)
}

pub async fn open_receipt_batch() -> Result<(), String> {
    if untracked(has_draft) {
        return Err("resume current review first".into());
    }
    let mut prepared = prepare_receipt_review().await?;
    let saved = db::with(|c| store::keep_prepared(c, &mut prepared))
        .ok_or_else(|| "database unavailable".to_string())
        .and_then(|result| result.map_err(|error| error.to_string()));
    publish_receipt_review(prepared, saved, None)
}

/// Opens a fresh receipt batch, or refreshes an unmodified open receipt batch
/// when newer receipts have arrived in `finance_receipt_queue`.
pub async fn refresh_receipt_batch() -> Result<(), String> {
    if let Some(existing) = untracked(current) {
        if !replaceable(&existing) {
            receipt_event("review.prepared", "skipped", Some("review_busy"), [], true);
            return Ok(());
        }
        let current_len = untracked(report).map_or(0, |r| r.rows.len());
        let mut prepared = prepare_receipt_review().await?;
        if prepared.report.rows.len() <= current_len
            && prepared.report == existing.report()
            && prepared.draft.companions == existing.companions
        {
            return Ok(());
        }
        let saved = db::with(|c| store::replace_prepared_receipts(c, &mut prepared, &existing))
            .ok_or_else(|| "database unavailable".to_string())
            .and_then(|result| result.map_err(|error| error.to_string()));
        return publish_receipt_review(prepared, saved, Some(&existing.report()));
    }
    open_receipt_batch().await
}

async fn parse_reader(
    reader: Reader,
    name: String,
    bytes: Vec<u8>,
) -> Result<
    (
        statement::Report,
        crate::extension_host::StatementParserLease,
    ),
    OpenFailure,
> {
    if bytes.len() > reader.max_file_bytes() {
        return Err(OpenFailure::TooLarge);
    }
    let canonical = reader.is_canonical();
    let source = reader.expected_source();
    let (id, parser_name, version, suffixes) = match reader {
        Reader::Extension {
            id,
            name,
            version,
            suffixes,
        } => (id, name, version, suffixes),
        _ => {
            let owner = crate::extension_host::canonical_statement_importer()
                .ok_or(OpenFailure::ImporterUnavailable)?;
            let manifest = owner.manifest();
            (
                manifest.id.clone(),
                manifest.name.clone(),
                manifest.version.clone(),
                manifest
                    .importer
                    .as_ref()
                    .expect("canonical importer spec")
                    .extensions
                    .clone(),
            )
        }
    };
    let max_decoded = if canonical {
        navi_extensions::importer::BUNDLED_IMPORT_FILE_BYTES
    } else {
        navi_extensions::importer::MAX_IMPORT_FILE_BYTES
    };
    let file_name = name.clone();
    let (send, receive) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let result = if bytes.starts_with(b"%PDF") {
            Err(OpenFailure::Unreadable)
        } else {
            statement::decode_bounded(&bytes, max_decoded).map_err(|error| match error {
                statement::StatementError::TooLarge => OpenFailure::TooLarge,
                _ => OpenFailure::Unreadable,
            })
        }
        .and_then(|text| {
            let file = navi_extensions::ImportFile {
                name: file_name,
                text,
                source,
            };
            file.check_for(
                &navi_extensions::ImporterSpec {
                    extensions: suffixes,
                },
                canonical,
            )
            .map_err(|_| OpenFailure::Unreadable)?;
            Ok(file)
        });
        let _ = send.send(result);
    });
    let file = receive.await.map_err(|_| OpenFailure::ExtensionFailed)??;
    let (output, lease) = crate::extension_host::parse_statement(&id, &version, file, canonical)
        .await
        .map_err(|_| OpenFailure::ExtensionFailed)?;
    if source.is_some_and(|expected| Some(expected) != output.source) {
        return Err(OpenFailure::ReaderMismatch);
    }
    let (send, receive) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = send.send(external_report(&id, parser_name, version, output));
    });
    let report = receive.await.map_err(|_| OpenFailure::ExtensionFailed)??;
    Ok((report, lease))
}

fn external_report(
    id: &str,
    name: String,
    version: String,
    output: navi_extensions::ImportReport,
) -> Result<navi_finance::statement::Report, OpenFailure> {
    use navi_extensions::{ImportIssueCode, ImportKind, ImportSource};
    let parser = match output.source {
        Some(source) => statement::ExtensionProvider::canonical(
            id,
            name,
            version,
            match source {
                ImportSource::Alipay => CanonicalSource::Alipay,
                ImportSource::Wechat => CanonicalSource::Wechat,
                ImportSource::Ccb => CanonicalSource::Ccb,
                ImportSource::CmbCredit => CanonicalSource::CmbCredit,
                ImportSource::BankSms => CanonicalSource::BankSms,
                ImportSource::Generic => CanonicalSource::Generic,
            },
        ),
        None => statement::ExtensionProvider::new(id, name, version),
    }
    .map_err(|_| OpenFailure::ExtensionFailed)?;
    let mut rows = Vec::with_capacity(output.rows.len());
    for row in output.rows {
        let (at, has_time) = row.at().map_err(|_| OpenFailure::ExtensionFailed)?;
        let amount = row.amount().map_err(|_| OpenFailure::ExtensionFailed)?;
        let description = row.description.unwrap_or_else(|| {
            [&row.payee, &row.item, &row.payment_method]
                .into_iter()
                .filter_map(|part| part.as_deref())
                .collect::<Vec<_>>()
                .join(" · ")
        });
        rows.push(statement::Row {
            line: Some(row.line),
            at,
            has_time,
            amount,
            description: if description.is_empty() {
                "未命名交易".into()
            } else {
                description
            },
            currency: row.currency,
            payee: row.payee,
            item: row.item,
            payment_method: row.payment_method,
            provider_type: row.provider_type,
            reference: row.reference,
            category_hint: row.category_hint,
            kind: match row.kind {
                ImportKind::Expense => statement::Kind::Expense,
                ImportKind::Income => statement::Kind::Income,
                ImportKind::Refund => statement::Kind::Refund,
                ImportKind::TransferIn => statement::Kind::TransferIn,
                ImportKind::TransferOut => statement::Kind::TransferOut,
                ImportKind::NeedsDirection => statement::Kind::NeedsDirection,
            },
        });
    }
    let issues = output
        .issues
        .into_iter()
        .map(|issue| statement::Issue {
            line: issue.line,
            code: match issue.code {
                ImportIssueCode::InvalidDate => statement::IssueCode::InvalidDate,
                ImportIssueCode::IgnoredStatus => statement::IssueCode::IgnoredStatus,
                ImportIssueCode::UnsupportedDirection => statement::IssueCode::UnsupportedDirection,
                ImportIssueCode::InvalidAmount => statement::IssueCode::InvalidAmount,
                ImportIssueCode::ZeroAmount => statement::IssueCode::ZeroAmount,
                ImportIssueCode::MalformedRow => statement::IssueCode::MalformedRow,
            },
        })
        .collect();
    Ok(statement::Report {
        provider: Provider::Extension(parser),
        rows,
        issues,
        candidates: output.candidate_count,
    })
}

pub fn update(edit: impl FnOnce(&mut Draft)) -> Result<(), String> {
    let State::Review {
        draft: old,
        report,
        rows: previous,
        mut audit,
        ..
    } = state().get_untracked()
    else {
        return Err("no import draft".into());
    };
    let mut draft = (*old).clone();
    edit(&mut draft);
    if draft.combine == Some(true)
        && draft
            .corrections
            .get(&0)
            .is_some_and(|edit| edit.kind != statement::Kind::Expense)
    {
        draft.combine = None;
    }
    draft.prune_pending_purposes();
    let combined_changed = (old.combine == Some(true)) != (draft.combine == Some(true));
    let report = if combined_changed {
        draft.report()
    } else {
        report
    };
    let rows = if !combined_changed
        && old.rules == draft.rules
        && old.corrections == draft.corrections
        && old.payee_overrides == draft.payee_overrides
        && Arc::ptr_eq(&old.journal, &draft.journal)
    {
        if old.refunds != draft.refunds {
            audit = None;
        }
        previous
    } else {
        audit = None;
        let rows = draft.review_report(&report);
        // A new duplicate (or changed duplicate evidence) needs another
        // deliberate selection; a stored toggle must not silently override it.
        for (i, (before, after)) in previous.iter().zip(&rows).enumerate() {
            if !matches!(after.status, Status::New | Status::PossibleDuplicate)
                || (after.status == Status::PossibleDuplicate
                    && (before.status != after.status || before.transaction != after.transaction))
            {
                draft.selected.remove(&i);
            }
        }
        Arc::new(rows)
    };
    // Changing the purchase selection or payment account invalidates a link.
    // Never silently import the refund as a separate, unlinked correction.
    db::with(|c| {
        navi_finance::import::refunds::check_selection(c, &draft, &rows)
            .map_err(|_| "refund purchase changed".to_string())?;
        store::save_edit(c, &old, &draft).map_err(|e| e.to_string())
    })
    .ok_or("database unavailable")??;
    publish_state(State::from_parts(Arc::new(draft), report, rows, audit));
    Ok(())
}
pub fn discard() -> Result<(), String> {
    let review = untracked(current).filter(|draft| draft.receipt_batch);
    let attempted = review
        .as_ref()
        .map(|draft| {
            let report = draft.report();
            traces_for(&report.provider, &report.rows)
        })
        .unwrap_or_default();
    let result = db::with(store::discard_traced)
        .ok_or_else(|| "database unavailable".to_string())
        .and_then(|result| result.map_err(|error| error.to_string()));
    let discarded = result.inspect_err(|_| {
        receipt_event(
            "review.discarded",
            "failed",
            Some("discard_failed"),
            attempted.iter().map(String::as_str),
            review.is_some(),
        )
    })?;
    receipt_event(
        "review.discarded",
        "success",
        None,
        discarded.iter().map(String::as_str),
        review.is_some(),
    );
    publish_state(State::new(None));
    refresh_receipts()
}

fn refresh_review() -> Result<(), String> {
    let current = db::with(|c| -> Result<_, repository::Error> {
        let mut draft = store::active(c)?.ok_or(repository::Error::RecordChanged)?;
        draft.refresh(c)?;
        store::save(c, &draft)?;
        Ok(draft)
    })
    .ok_or("database unavailable")?
    .map_err(|e| e.to_string())?;
    publish_state(State::new(Some(current)));
    Ok(())
}

pub fn resolve_duplicate(
    expected: &Draft,
    index: usize,
    decision: store::Resolution,
) -> Result<Option<store::Resolved>, String> {
    let (resolved, remaining) =
        match db::with(|c| store::resolve_duplicate(c, expected, index, decision))
            .ok_or("database unavailable")?
        {
            Ok(result) => result,
            Err(repository::Error::RecordChanged) => {
                refresh_review()?;
                return Ok(None);
            }
            Err(error) => return Err(error.to_string()),
        };
    if expected.receipt_batch || resolved.trace_id().is_some() {
        let event = match decision {
            store::Resolution::Dismiss => "review.discarded",
            store::Resolution::Link => "review.linked",
        };
        receipt_event(event, "success", None, resolved.trace_id(), true);
    }
    publish_state(State::new(remaining));
    refresh_receipts()?;
    Ok(Some(resolved))
}

pub fn undo_resolution(resolved: &store::Resolved) -> Result<(), String> {
    db::with(|c| resolved.restore(c))
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())?;
    receipt_event(
        "queue.inserted",
        "success",
        None,
        resolved.trace_id(),
        false,
    );
    load()
}

/// A stale review is retained and refreshed; the owner must confirm again.
pub fn confirm(expected: &Draft) -> Result<Option<Receipt>, String> {
    let draft = untracked(current).ok_or("no import draft")?;
    if !std::ptr::eq(draft.as_ref(), expected) && draft.as_ref() != expected {
        if expected.receipt_batch {
            diagnostics::emit(
                "payment.ingest",
                "ledger.committed",
                "skipped",
                Some("review_stale"),
                None,
                None,
                None,
                None,
            );
        }
        return Ok(None);
    }
    let attempted = if draft.receipt_batch {
        let report = untracked(report).expect("receipt review has report");
        let rows = untracked(rows);
        traces_for(
            &report.provider,
            rows.iter()
                .enumerate()
                .filter(|(i, row)| draft.is_selected(*i, row))
                .map(|(_, row)| &row.row),
        )
    } else {
        Vec::new()
    };
    let corrected = if draft.receipt_batch
        && (!draft.corrections.is_empty() || !draft.payee_overrides.is_empty())
    {
        traces_for(
            &draft.parsed.provider,
            untracked(rows)
                .iter()
                .enumerate()
                .filter(|(i, row)| {
                    draft.is_selected(*i, row)
                        && (draft.corrections.contains_key(i)
                            || draft.payee_overrides.contains_key(i))
                })
                .map(|(_, row)| &row.row),
        )
    } else {
        Vec::new()
    };
    let result = db::with(|c| store::confirm(c, &draft))
        .ok_or_else(|| "database unavailable".to_string())
        .and_then(|result| result.map_err(|error| error.to_string()));
    let result = result.inspect_err(|_| {
        receipt_event(
            "ledger.committed",
            "failed",
            Some("commit_failed"),
            attempted.iter().map(String::as_str),
            draft.receipt_batch,
        );
    })?;
    if result.is_none() {
        receipt_event(
            "ledger.committed",
            "skipped",
            Some("review_stale"),
            attempted.iter().map(String::as_str),
            draft.receipt_batch,
        );
        refresh_review()?;
    } else if let Some(receipt) = result.as_ref() {
        receipt_event(
            "review.corrected",
            "success",
            None,
            corrected.iter().map(String::as_str),
            false,
        );
        reflect_commit(receipt, &draft.journal, draft.receipt_batch, false)?;
    }
    Ok(result)
}

pub(crate) enum ReceiptTarget {
    Pending,
    Recorded(String),
    Gone,
}

/// Diagnostics can lag a commit, dismissal or Undo. Resolve against the live ledger.
pub(crate) fn receipt_target(trace: &str) -> Option<ReceiptTarget> {
    db::with(|c| match receipts::pending(c, trace).ok()? {
        Some(_) => Some(ReceiptTarget::Pending),
        None => Some(
            receipts::recorded(c, trace)
                .ok()?
                .map_or(ReceiptTarget::Gone, ReceiptTarget::Recorded),
        ),
    })
    .flatten()
}

fn reflect_commit(
    receipt: &Receipt,
    journal: &[navi_finance::journal::Transaction],
    receipt_batch: bool,
    automatic: bool,
) -> Result<(), String> {
    receipt_event(
        "ledger.committed",
        "success",
        Some(if automatic {
            "auto_record"
        } else {
            "manual_record"
        }),
        receipt.trace_ids(),
        receipt_batch,
    );
    let (reflected, refreshed) = batch(|| {
        let refreshed = load();
        (finance::reflect_import(receipt.entries(), true), refreshed)
    });
    let success = reflected && refreshed.is_ok();
    receipt_event(
        "records.refreshed",
        if success { "success" } else { "failed" },
        (!success).then_some("refresh_failed"),
        receipt.trace_ids(),
        receipt_batch,
    );

    refreshed?;
    crate::extension_host::after_commit(receipt, journal);
    crate::extension_host::runtime::emissions::imported(receipt);
    Ok(())
}

/// Remove only the unchanged rows from this receipt. No preferences or
/// account definitions are reverted, even when later records use them.
pub fn undo(receipt: &Receipt) -> Result<(), String> {
    let undone = db::with(|c| -> Result<(), repository::Error> {
        let tx = c.unchecked_transaction()?;
        {
            let mut linked = tx.prepare_cached(
                "SELECT EXISTS(SELECT 1 FROM record_attachments
                 WHERE kind='transaction' AND record_id=?1)",
            )?;
            for entry in receipt.entries() {
                if linked.query_row([&entry.id], |r| r.get::<_, bool>(0))? {
                    return Err(repository::Error::RecordChanged);
                }
            }
        }
        store::undo_in_transaction(&tx, receipt)?;
        tx.commit()?;
        Ok(())
    })
    .ok_or_else(|| "database unavailable".to_string())
    .and_then(|result| result.map_err(|error| error.to_string()));
    receipt_event(
        "ledger.undone",
        if undone.is_ok() { "success" } else { "failed" },
        undone.is_err().then_some("undo_failed"),
        receipt.trace_ids(),
        false,
    );
    undone?;
    crate::extension_host::cancel_undo(receipt);
    let reflected = finance::reflect_import(receipt.entries(), false);
    let refreshed = load();
    let success = reflected && refreshed.is_ok();
    receipt_event(
        "records.refreshed",
        if success { "success" } else { "failed" },
        (!success).then_some("refresh_failed"),
        receipt.trace_ids(),
        false,
    );
    refreshed
}
