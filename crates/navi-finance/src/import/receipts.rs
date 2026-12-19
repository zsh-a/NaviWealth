//! Durable payment evidence. Enqueue never writes the ledger.
pub(crate) mod group;
pub mod ocr;
pub mod proof;
use crate::{
    account::Account,
    currency::Currency,
    repository::Error,
    statement::{CanonicalSource, Kind, Provider, Report},
};
pub use group::linked;
use navi_storage::sqlite::{Connection, OptionalExtension, params};

const MAX_PENDING: usize = 2048;
const BATCH_SIZE: usize = 100;
const RECENT_SECONDS: i64 = 10;

fn valid_trace(trace: &str) -> bool {
    trace.len() == 32
        && trace
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Evidence {
    pub report: Report,
    pub origin: String,
    pub trace_id: Option<String>,
    ocr: Option<ocr::Source>,
}

pub(super) fn identity(report: &Report) -> Result<(&str, &str), Error> {
    let identity = linked_identity(report)?;
    if !matches!(identity.0, "wechat" | "alipay" | "bank-sms") || report.rows[0].line != Some(1) {
        return Err(Error::Invalid("not a captured payment"));
    }
    Ok(identity)
}

// A statement line can become supporting evidence without changing its
// line number, provider provenance or the narrower capture input contract.
pub(super) fn linked_identity(report: &Report) -> Result<(&str, &str), Error> {
    report.check_external().map_err(Error::Invalid)?;
    if !matches!(&report.provider, Provider::Extension(parser)
        if matches!(parser.source, Some(CanonicalSource::Wechat | CanonicalSource::Alipay | CanonicalSource::BankSms | CanonicalSource::Ccb | CanonicalSource::CmbCredit)))
        || report.rows.len() != 1
        || !report.issues.is_empty()
    {
        return Err(Error::Invalid("not a single payment receipt"));
    }
    let row = &report.rows[0];
    if row.kind != Kind::Expense || row.currency != "CNY" || !row.has_time || row.amount >= 0 {
        return Err(Error::Invalid("invalid payment receipt"));
    }
    Ok((
        report.provider.key(),
        row.reference
            .as_deref()
            .ok_or(Error::Invalid("missing receipt reference"))?,
    ))
}

pub fn pending_reports(connection: &Connection) -> Result<Vec<Report>, Error> {
    let mut stmt = connection.prepare("SELECT body FROM finance_receipt_queue ORDER BY rowid")?;
    stmt.query_map([], |row| row.get::<_, String>(0))?
        .map(|s| {
            let report: Report = serde_json::from_str(&s?)?;
            identity(&report)?;
            Ok(report)
        })
        .collect()
}

pub fn count(connection: &Connection) -> Result<usize, Error> {
    let count: u32 =
        connection.query_row("SELECT count(*) FROM finance_receipt_queue", [], |r| {
            r.get(0)
        })?;
    Ok(count as usize)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateRule {
    Reference,
    RecentAmount,
}

impl DuplicateRule {
    pub fn code(self) -> &'static str {
        match self {
            Self::Reference => "reference",
            Self::RecentAmount => "recent_amount",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnqueueOutcome {
    Inserted,
    Duplicate {
        rule: DuplicateRule,
        related_trace: Option<String>,
    },
}

impl EnqueueOutcome {
    pub fn inserted(&self) -> bool {
        matches!(self, Self::Inserted)
    }
}

// Successful payment screens without an order number carry a local observation
// ID. Real order IDs remain authoritative; notices have their own review policy.
pub fn is_observation(provider: &str, reference: &str) -> bool {
    let prefix = match provider {
        "alipay" => "auto-ali-result-",
        "wechat" => "auto-wx-result-",
        _ => return false,
    };
    reference.starts_with(prefix)
}

/// Deduplicate observations before exposing them to an import review.
pub fn enqueue(connection: &Connection, report: &Report) -> Result<bool, Error> {
    Ok(enqueue_traced(connection, report, None)?.inserted())
}

pub fn enqueue_traced(
    connection: &Connection,
    report: &Report,
    trace_id: Option<&str>,
) -> Result<EnqueueOutcome, Error> {
    enqueue_from(connection, report, trace_id, "receipt")
}

pub fn enqueue_from(
    connection: &Connection,
    report: &Report,
    trace_id: Option<&str>,
    origin: &str,
) -> Result<EnqueueOutcome, Error> {
    enqueue_source(connection, report, trace_id, origin, None)
}

fn enqueue_source(
    connection: &Connection,
    report: &Report,
    trace_id: Option<&str>,
    origin: &str,
    ocr: Option<&ocr::Source>,
) -> Result<EnqueueOutcome, Error> {
    let outcome = enqueue_inner(connection, report, trace_id, origin, ocr, true)?;
    if !outcome.inserted() {
        proof::count_duplicate(connection)?;
    }
    Ok(outcome)
}

/// Undo restores the actual consumed evidence, not a new observation.
pub(super) fn restore(connection: &Connection, evidence: &Evidence) -> Result<(), Error> {
    enqueue_inner(
        connection,
        &evidence.report,
        evidence.trace_id.as_deref(),
        &evidence.origin,
        evidence.ocr.as_ref(),
        false,
    )?;
    Ok(())
}

fn enqueue_inner(
    connection: &Connection,
    report: &Report,
    trace_id: Option<&str>,
    origin: &str,
    ocr: Option<&ocr::Source>,
    check_recent: bool,
) -> Result<EnqueueOutcome, Error> {
    if trace_id.is_some_and(|id| !valid_trace(id)) {
        return Err(Error::Invalid("invalid receipt trace"));
    }
    let (provider, reference) = identity(report)?;
    let row = &report.rows[0];
    let body = serde_json::to_string(report)?;
    if body.len() > 16 * 1024 {
        return Err(Error::Invalid("payment receipt too large"));
    }
    if let Some(stored) = connection
        .query_row(
            "SELECT body FROM finance_receipt_links WHERE provider=?1 AND reference=?2",
            params![provider, reference],
            |row| row.get::<_, String>(0),
        )
        .optional()?
    {
        let linked: Report = serde_json::from_str(&stored)?;
        linked_identity(&linked)?;
        if linked.rows[0].amount == row.amount {
            return Ok(EnqueueOutcome::Duplicate {
                rule: DuplicateRule::Reference,
                related_trace: None,
            });
        }
        // A reused reference with a different amount must never auto-post.
        // Keep it for explicit conflict review below.
    }
    let mut kept = connection.prepare(
        "SELECT p.account FROM finance_transactions t JOIN finance_postings p ON p.transaction_id=t.id
         WHERE t.source_provider=?1 AND t.source_id=?2 AND p.amount=?3",
    )?;
    for account in kept.query_map(params![provider, reference, row.amount], |r| {
        r.get::<_, String>(0)
    })? {
        let account = Account::parse(&account?)
            .map_err(|_| Error::Invalid("invalid kept receipt account"))?;
        if account.currency() == Currency::CNY {
            return Ok(EnqueueOutcome::Duplicate {
                rule: DuplicateRule::Reference,
                related_trace: None,
            });
        }
    }
    let existing: Option<(String, Option<String>)> = connection
        .query_row(
            "SELECT body, trace_id FROM finance_receipt_queue WHERE provider=?1 AND reference=?2",
            params![provider, reference],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((body, related_trace)) = existing {
        let old: Report = serde_json::from_str(&body)?;
        return if old.rows == report.rows
            || (matches!(provider, "alipay" | "wechat")
                && !row.is_payment_notice()
                && old.rows[0].amount == row.amount)
        {
            Ok(EnqueueOutcome::Duplicate {
                rule: DuplicateRule::Reference,
                related_trace,
            })
        } else {
            Err(Error::Invalid("conflicting payment receipt"))
        };
    }
    // A real order number arriving after a transient screen is new
    // evidence, not a repeated observation. Keep it for comparison.
    if check_recent && is_observation(provider, reference) {
        let span = jiff::Span::new().seconds(RECENT_SECONDS);
        let start = row.at.saturating_sub(span);
        let end = row.at.saturating_add(span);
        let mut pending = connection.prepare(
            "SELECT reference, body, trace_id FROM finance_receipt_queue WHERE provider=?1 ORDER BY ordinal",
        )?;
        for candidate in pending.query_map([provider], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        })? {
            let (other_ref, body, related_trace) = candidate?;
            if other_ref.starts_with("notice-") {
                continue;
            }
            let old: Report = serde_json::from_str(&body)?;
            let other = &old.rows[0];
            if other.amount == row.amount && other.at > start && other.at < end {
                return Ok(EnqueueOutcome::Duplicate {
                    rule: DuplicateRule::RecentAmount,
                    related_trace,
                });
            }
        }
        let mut kept = connection.prepare(
            "SELECT t.source_id, p.account FROM finance_transactions t JOIN finance_postings p ON p.transaction_id=t.id
             WHERE t.source_provider=?1 AND p.amount=?2 AND t.at>?3 AND t.at<?4",
        )?;
        for candidate in kept.query_map(
            params![provider, row.amount, start.to_string(), end.to_string()],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )? {
            let (other_ref, account) = candidate?;
            if !other_ref.starts_with("notice-") {
                let account = Account::parse(&account)
                    .map_err(|_| Error::Invalid("invalid kept receipt account"))?;
                if account.kind().is_own() && account.currency() == Currency::CNY {
                    return Ok(EnqueueOutcome::Duplicate {
                        rule: DuplicateRule::RecentAmount,
                        related_trace: None,
                    });
                }
            }
        }
    }
    if count(connection)? >= MAX_PENDING {
        return Err(Error::Invalid("receipt queue full"));
    }
    connection.execute(
        "INSERT INTO finance_receipt_queue(provider, reference, body, trace_id,origin,image,ocr_flags) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![provider, reference, body, trace_id,origin,ocr.map(|source| source.image.as_str()),ocr.map_or(0, ocr::Source::flags)],
    )?;
    Ok(EnqueueOutcome::Inserted)
}

/// Only exact queue identities can open a review. Never guess by amount or time.
pub fn pending(c: &Connection, trace: &str) -> Result<Option<(i64, Report)>, Error> {
    let row = c
        .query_row(
            "SELECT ordinal, body FROM finance_receipt_queue WHERE trace_id=?1",
            [trace],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?;
    row.map(|(ordinal, body)| {
        let report = serde_json::from_str(&body)?;
        identity(&report)?;
        Ok((ordinal, report))
    })
    .transpose()
}

pub fn recorded(c: &Connection, trace: &str) -> Result<Option<String>, Error> {
    Ok(c.query_row(
        "SELECT transaction_id FROM device_receipt_routes WHERE trace_id=?1",
        [trace],
        |r| r.get(0),
    )
    .optional()?)
}

pub(super) fn route(c: &Connection, evidence: &Evidence, id: &str) -> Result<(), Error> {
    if let Some(trace) = &evidence.trace_id {
        c.execute(
            "INSERT OR REPLACE INTO device_receipt_routes(trace_id,transaction_id) VALUES(?1,?2)",
            params![trace, id],
        )?;
        c.execute("DELETE FROM device_receipt_routes WHERE rowid <= (SELECT rowid FROM device_receipt_routes ORDER BY rowid DESC LIMIT 1 OFFSET 100)", [])?;
    }
    Ok(())
}

/// Diagnostic IDs for the exact rows under review, regardless of row order.
/// Newly arrived receipts outside that snapshot are not included.
pub fn trace_ids<'a>(
    connection: &Connection,
    provider: &Provider,
    rows: impl IntoIterator<Item = &'a crate::statement::Row>,
) -> Result<Vec<String>, Error> {
    let mut query = connection
        .prepare("SELECT trace_id FROM finance_receipt_queue WHERE provider=?1 AND reference=?2")?;
    let mut traces = Vec::new();
    for row in rows {
        if let Some(reference) = &row.reference
            && let Some(Some(trace)) = query
                .query_row(params![provider.key(), reference], |r| {
                    r.get::<_, Option<String>>(0)
                })
                .optional()?
        {
            traces.push(trace);
        }
    }
    Ok(traces)
}

/// A stable batch from one source and parser revision. Newly supplied receipts
/// do not alter an open review and remain in the queue for the next batch.
pub fn next_batch(connection: &Connection) -> Result<Option<Report>, Error> {
    let mut query = connection
        .prepare("SELECT body, image IS NOT NULL FROM finance_receipt_queue ORDER BY ordinal")?;
    let mut result: Option<Report> = None;
    for item in query.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))? {
        let (body, image) = item?;
        // Never bury a shared image in a batch of checked text receipts.
        if image && result.is_some() {
            continue;
        }
        let mut receipt: Report = serde_json::from_str(&body)?;
        identity(&receipt)?;
        if let Some(batch) = &mut result {
            if batch.provider != receipt.provider {
                continue;
            }
            let mut row = receipt.rows.remove(0);
            row.line = Some(batch.rows.len() + 1);
            batch.rows.push(row);
            batch.candidates += 1;
            if batch.rows.len() == BATCH_SIZE {
                break;
            }
        } else {
            result = Some(receipt);
            if image {
                break;
            }
        }
    }
    Ok(result)
}

pub(super) fn validate_batch(connection: &Connection, report: &Report) -> Result<(), Error> {
    if report.rows.is_empty() || report.rows.len() > BATCH_SIZE {
        return Err(Error::Invalid("receipt batch size"));
    }
    let mut seen = std::collections::BTreeSet::new();
    for row in &report.rows {
        let reference = row
            .reference
            .as_deref()
            .ok_or(Error::Invalid("missing receipt reference"))?;
        if !seen.insert(reference) {
            return Err(Error::Invalid("duplicate receipt in batch"));
        }
        let (body,image): (String,bool) = connection.query_row(
            "SELECT body,image IS NOT NULL FROM finance_receipt_queue WHERE provider=?1 AND reference=?2",
            params![report.provider.key(), reference],
            |r| Ok((r.get(0)?,r.get(1)?)),
        )?;
        if image && report.rows.len() != 1 {
            return Err(Error::Invalid("review receipt images individually"));
        }
        let receipt: Report = serde_json::from_str(&body)?;
        identity(&receipt)?;
        let mut comparison = row.clone();
        comparison.line = receipt.rows[0].line;
        if receipt.provider != report.provider || comparison != receipt.rows[0] {
            return Err(Error::Invalid("receipt batch evidence mismatch"));
        }
    }
    Ok(())
}

/// Called only within the ledger confirmation transaction. Returns the exact
/// removed evidence so guarded Undo can restore it atomically.
pub(super) fn remove(
    connection: &Connection,
    provider: &str,
    reference: &str,
) -> Result<Option<Evidence>, Error> {
    let body = connection
        .query_row(
            "DELETE FROM finance_receipt_queue WHERE provider=?1 AND reference=?2 RETURNING body, trace_id, origin, image, ocr_flags",
            params![provider, reference],
            |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?, ocr::read(r.get(3)?,r.get(4)?))),
        )
        .optional()?;
    body.map(|(body, trace_id, origin, ocr)| {
        Ok(Evidence {
            origin,
            ocr,
            report: serde_json::from_str(&body)?,
            trace_id,
        })
    })
    .transpose()
}

/// A conflicting amount or day, or an unverified OCR reading, may refer
/// to a different purchase. Keep it pending even if a file reuses the ID.
pub(super) fn consume_matching(
    connection: &Connection,
    provider: &str,
    reference: &str,
    amount: i64,
    currency: &str,
    day: jiff::civil::Date,
) -> Result<Option<Evidence>, Error> {
    let body: Option<String> = connection
        .prepare_cached("SELECT body FROM finance_receipt_queue WHERE provider=?1 AND reference=?2 AND ocr_flags=0")?
        .query_row(params![provider, reference], |r| r.get(0))
        .optional()?;
    if let Some(body) = body {
        let receipt: Report = serde_json::from_str(&body)?;
        identity(&receipt)?;
        let row = &receipt.rows[0];
        if row.amount == amount && row.currency == currency && row.at.date() == day {
            return remove(connection, provider, reference);
        }
    }
    Ok(None)
}

pub fn validate(connection: &Connection) -> Result<(), Error> {
    group::validate(connection)?;
    ocr::validate(connection)?;
    if connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM finance_payment_proofs p
         LEFT JOIN finance_transactions t ON t.id=p.transaction_id
         WHERE t.source_provider IS NULL OR (p.channel='file' AND p.mode!='file')
            OR (p.mode='auto' AND p.channel NOT IN ('screen','notice','sms'))
            OR length(p.method)>16384)",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(Error::Invalid("invalid payment provenance"));
    }
    if count(connection)? > MAX_PENDING {
        return Err(Error::Invalid("receipt queue full"));
    }
    let mut query = connection.prepare(
        "SELECT ordinal, provider, reference, body, trace_id FROM finance_receipt_queue",
    )?;
    for row in query.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<String>>(4)?,
        ))
    })? {
        let (ordinal, provider, reference, body, trace_id) = row?;
        if ordinal <= 0 || body.len() > 16 * 1024 || trace_id.is_some_and(|id| !valid_trace(&id)) {
            return Err(Error::Invalid("invalid receipt queue row"));
        }
        let receipt: Report = serde_json::from_str(&body)?;
        if identity(&receipt)? != (provider.as_str(), reference.as_str()) {
            return Err(Error::Invalid("receipt identity mismatch"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{account::Account, import::store, repository, statement};

    fn db() -> Connection {
        navi_storage::memory(&[crate::SCHEMA]).unwrap()
    }

    fn receipt(source: CanonicalSource, reference: &str, amount: i64) -> Report {
        Report {
            provider: Provider::Extension(
                statement::ExtensionProvider::canonical(
                    "statement-importers",
                    "Statements".into(),
                    "1.1.0".into(),
                    source,
                )
                .unwrap(),
            ),
            rows: vec![statement::Row {
                line: Some(1),
                at: "2026-12-08T12:10:03".parse().unwrap(),
                has_time: true,
                description: "Lunch".into(),
                payee: Some("Lunch".into()),
                item: None,
                provider_type: Some("消费".into()),
                payment_method: Some("Wallet".into()),
                amount,
                currency: "CNY".into(),
                kind: Kind::Expense,
                category_hint: None,
                reference: Some(reference.into()),
            }],
            issues: vec![],
            candidates: 1,
        }
    }

    fn formal_statement(amount: i64) -> Report {
        let mut report = receipt(CanonicalSource::Wechat, "same", amount);
        let row = &mut report.rows[0];
        row.line = Some(3);
        row.description = "Lunch · 午餐 · 商户消费 · Wallet".into();
        row.item = Some("午餐".into());
        row.provider_type = Some("商户消费".into());
        report
    }

    fn sms(id: u8, amount: i64) -> Report {
        let reference = format!("sms-{id:032x}");
        let mut report = receipt(CanonicalSource::BankSms, &reference, amount);
        report.rows[0].payment_method = Some("招商银行信用卡(1234)".into());
        report
    }

    fn known_wallet(db: &Connection) {
        let mut rules = super::super::Rules::default();
        let wallet = Account::parse("资产:Wallet").unwrap();
        rules.remember_method(Provider::WechatPay, "Wallet", wallet.clone());
        rules.remember_method(Provider::WechatPay, "招商银行信用卡(1234)", wallet);
        rules.remember_payee("Lunch", crate::account::defaults::expense("餐饮"));
        repository::save_rules(db, &rules).unwrap();
    }

    // An existing single-provider draft from before grouped review must keep
    // its exact row indexes, corrections, duplicate guards and Undo behavior.
    fn open_provider_batch(db: &Connection) -> store::Draft {
        let mut prepared = store::read_parsed(
            "payment-receipts.txt",
            next_batch(db).unwrap().unwrap(),
            repository::rules(db).unwrap(),
            repository::transactions(db).unwrap(),
        )
        .unwrap();
        prepared.draft.receipt_batch = true;
        store::keep_prepared(db, &mut prepared).unwrap();
        prepared.draft
    }

    #[test]
    fn focused_review_keeps_related_evidence_but_never_falls_back_to_another_batch() {
        let db = db();
        let trace = "aaaabbbbccccdddd1111222233334444";
        let other = receipt(CanonicalSource::Alipay, "first", -1200);
        let target = receipt(CanonicalSource::Wechat, "second", -5000);
        enqueue(&db, &other).unwrap();
        enqueue_traced(&db, &target, Some(trace)).unwrap();
        let focus = || store::prepare_receipts(&db, Some(trace)).unwrap().unwrap();
        assert_eq!(*focus().report, target);
        assert!(
            store::prepare_receipts(&db, Some("absent"))
                .unwrap()
                .is_none()
        );
        let peer = sms(1, -5000);
        enqueue(&db, &peer).unwrap();
        assert_eq!(focus().draft.companions, [peer]);
        assert_eq!(next_batch(&db).unwrap(), Some(other));
    }

    #[test]
    fn late_evidence_is_linked_by_consent_and_reversible_without_reposting() {
        let db = db();
        known_wallet(&db);
        let screen = receipt(CanonicalSource::Wechat, "auto-wx-result-1", -3850);
        enqueue(&db, &screen).unwrap();
        let draft = store::open_receipts(&db).unwrap().unwrap().draft;
        let saved = store::confirm(&db, &draft).unwrap().unwrap();
        let entry = &saved.entries()[0];
        let trace = "aaaabbbbccccdddd1111222233334444";
        let mut bank = sms(8, -3850);
        bank.rows[0].payment_method = Some("招商银行信用卡(4444)".into());
        enqueue_traced(&db, &bank, Some(trace)).unwrap();
        let pending = store::open_receipts(&db).unwrap().unwrap().draft;
        assert_eq!(pending.payment_target(0), Some(entry));
        assert!(linked(&db, &entry.id).unwrap().is_empty());
        db.execute_batch("CREATE TRIGGER fail_link BEFORE INSERT ON finance_receipt_links BEGIN SELECT RAISE(ABORT,'full'); END;").unwrap();
        let link = || store::resolve_duplicate(&db, &pending, 0, store::Resolution::Link);
        assert!(link().is_err());
        assert_eq!(count(&db).unwrap(), 1);
        assert!(pending == store::active(&db).unwrap().unwrap());
        db.execute_batch("DROP TRIGGER fail_link").unwrap();
        let (undo, remaining) = link().unwrap();
        assert!(remaining.is_none());
        assert_eq!(recorded(&db, trace).unwrap(), Some(entry.id.clone()));
        assert_eq!(linked(&db, &entry.id).unwrap(), [bank.clone()]);
        assert!(!enqueue(&db, &bank).unwrap());
        assert!(store::undo(&db, &saved).is_err());
        undo.restore(&db).unwrap();
        assert!(undo.restore(&db).is_err());
        assert!(recorded(&db, trace).unwrap().is_none());
        assert_eq!(next_batch(&db).unwrap(), Some(bank));
        assert_eq!(repository::transactions(&db).unwrap(), saved.entries());
    }

    #[test]
    fn two_nearby_payments_never_offer_an_arbitrary_link() {
        let db = db();
        known_wallet(&db);
        for id in ["order-1", "order-2"] {
            enqueue(&db, &receipt(CanonicalSource::Wechat, id, -3850)).unwrap();
            let mut draft = store::open_receipts(&db).unwrap().unwrap().draft;
            draft.selected.insert(0, true);
            store::save(&db, &draft).unwrap();
            store::confirm(&db, &draft).unwrap().unwrap();
        }
        let bank = sms(8, -3850);
        enqueue(&db, &bank).unwrap();
        let draft = store::open_receipts(&db).unwrap().unwrap().draft;
        assert_eq!(draft.journal.len(), 2);
        assert_eq!(draft.payment_candidates(0).count(), 2);
        assert!(store::receipt_has_match(&bank, &draft.journal));
        assert!(draft.payment_target(0).is_none());
        assert!(store::resolve_duplicate(&db, &draft, 0, store::Resolution::Link).is_err());
        assert_eq!(next_batch(&db).unwrap(), Some(bank));
    }

    #[test]
    fn linked_statement_keeps_original_line_and_reimport_checks_amount() {
        use crate::import::Status;
        let db = db();
        known_wallet(&db);
        enqueue(
            &db,
            &receipt(CanonicalSource::Wechat, "auto-wx-result-2", -3850),
        )
        .unwrap();
        let draft = store::open_receipts(&db).unwrap().unwrap().draft;
        let saved = store::confirm(&db, &draft).unwrap().unwrap();
        let statement = formal_statement(-3850);
        let file = store::create_parsed(&db, "wechat", statement.clone()).unwrap();
        let (undo, remaining) =
            store::resolve_duplicate(&db, &file, 0, store::Resolution::Link).unwrap();
        assert_eq!(remaining.unwrap().review()[0].status, Status::Duplicate);
        assert_eq!(
            linked(&db, &saved.entries()[0].id).unwrap(),
            std::slice::from_ref(&statement)
        );
        validate(&db).unwrap();
        store::discard(&db).unwrap();
        let duplicate = store::create_parsed(&db, "wechat", statement).unwrap();
        assert_eq!(duplicate.review()[0].status, Status::Duplicate);
        assert!(store::confirm(&db, &duplicate).is_err());
        store::discard(&db).unwrap();
        let conflict = store::create_parsed(&db, "wechat", formal_statement(-3851)).unwrap();
        assert_eq!(conflict.review()[0].status, Status::Conflict);
        undo.restore(&db).unwrap();
        assert!(store::confirm(&db, &conflict).unwrap().is_none());
        assert_eq!(repository::transactions(&db).unwrap(), saved.entries());
    }

    #[test]
    fn grouped_receipts_require_a_decision_and_commit_and_undo_together() {
        let db = db();
        known_wallet(&db);
        let mut bank = sms(1, -3850);
        bank.rows[0].at = "2026-12-08T12:08:03".parse().unwrap();
        let payment = receipt(CanonicalSource::Wechat, "order", -3850);
        let trace = "11111111111111111111111111111111";
        enqueue_traced(&db, &bank, Some(trace)).unwrap();
        enqueue(&db, &payment).unwrap();
        let mut draft = store::open_receipts(&db).unwrap().unwrap().draft;
        assert_eq!(*draft.parsed, payment);
        assert_eq!(draft.companions, [bank.clone()]);
        assert!(!draft.is_selected(0, &draft.review()[0]));
        assert!(store::confirm(&db, &draft).is_err());
        draft.combine = Some(true);
        store::save(&db, &draft).unwrap();
        let other = receipt(CanonicalSource::Alipay, "later", -3850);
        enqueue(&db, &other).unwrap();
        db.execute_batch("CREATE TRIGGER fail_link BEFORE INSERT ON finance_receipt_links BEGIN SELECT RAISE(ABORT,'full'); END;").unwrap();
        assert!(store::confirm(&db, &draft).is_err());
        assert_eq!(count(&db).unwrap(), 3);
        assert!(repository::transactions(&db).unwrap().is_empty());
        db.execute_batch("DROP TRIGGER fail_link;").unwrap();
        let saved = store::confirm(&db, &draft).unwrap().unwrap();
        assert_eq!(saved.entries().len(), 1);
        assert_eq!(saved.trace_ids().collect::<Vec<_>>(), [trace]);
        assert_eq!(next_batch(&db).unwrap(), Some(other));
        let entry = &saved.entries()[0];
        assert_eq!(recorded(&db, trace).unwrap().as_ref(), Some(&entry.id));
        assert_eq!(linked(&db, &entry.id).unwrap(), [bank.clone()]);
        assert!(!enqueue(&db, &bank).unwrap());
        validate(&db).unwrap();
        store::undo(&db, &saved).unwrap();
        assert!(recorded(&db, trace).unwrap().is_none());
        assert!(linked(&db, &entry.id).unwrap().is_empty());
        assert_eq!(count(&db).unwrap(), 3);
        assert_eq!(trace_ids(&db, &bank.provider, &bank.rows).unwrap(), [trace]);
        assert!(repository::transactions(&db).unwrap().is_empty());
        assert!(
            store::open_receipts(&db)
                .unwrap()
                .unwrap()
                .draft
                .companions
                .is_empty()
        );
    }

    #[test]
    fn only_confirmed_groups_fill_missing_fields_without_rewriting_evidence() {
        let db = db();
        known_wallet(&db);
        let mut screen = receipt(CanonicalSource::Wechat, "order", -3850);
        screen.rows[0].payment_method = None;
        screen.rows[0].payee = None;
        let mut notice = receipt(
            CanonicalSource::Wechat,
            "notice-0123456789abcdef0123456789abcdef",
            -3850,
        );
        notice.rows[0].payment_method = None;
        let mut bank = sms(1, -3850);
        bank.rows[0].payee = None;
        bank.rows[0].description = "招商银行信用卡消费".into();
        for report in [&bank, &notice, &screen] {
            enqueue(&db, report).unwrap();
        }
        let mut draft = store::open_receipts(&db).unwrap().unwrap().draft;
        assert_eq!(*draft.report(), screen);
        draft.combine = Some(true);
        let combined = draft.review().remove(0);
        assert_eq!(combined.method, "招商银行信用卡(1234)");
        assert_eq!(combined.row.payee.as_deref(), Some("Lunch"));
        assert_eq!(combined.row.reference.as_deref(), Some("order"));
        assert_eq!(combined.status, crate::import::Status::New);
        draft.combine = Some(false);
        assert_eq!(*draft.report(), screen);
        draft.combine = Some(true);
        store::save(&db, &draft).unwrap();
        let resumed = store::active(&db).unwrap().unwrap();
        assert_eq!(*resumed.parsed, screen);
        assert_eq!(resumed.report(), draft.report());
        let saved = store::confirm(&db, &resumed).unwrap().unwrap();
        assert_eq!(saved.entries().len(), 1);
        assert_eq!(saved.entries()[0].payee, "Lunch");
        assert_eq!(count(&db).unwrap(), 0);
        store::undo(&db, &saved).unwrap();
        let (original, peers) = group::next(&db, None).unwrap().unwrap();
        assert_eq!(original, screen);
        assert_eq!(peers, [notice, bank]);
    }

    #[test]
    fn conflicting_companions_never_supply_a_guessed_method_or_merchant() {
        let mut screen = receipt(CanonicalSource::Wechat, "screen", -3850);
        screen.rows[0].payment_method = None;
        let mut notice = receipt(
            CanonicalSource::Wechat,
            "notice-0123456789abcdef0123456789abcdef",
            -3850,
        );
        notice.rows[0].payee = Some("Different".into());
        let mut projected = screen.clone();
        group::supplement(&mut projected, &[notice, sms(1, -3850)]);
        assert_eq!(projected, screen);
    }

    #[test]
    fn separate_choice_keeps_the_peer_and_out_of_window_receipts_never_group() {
        let db = db();
        known_wallet(&db);
        let mut far = sms(2, -3850);
        far.rows[0].at = "2026-12-08T12:12:04".parse().unwrap();
        enqueue(&db, &receipt(CanonicalSource::Wechat, "order", -3850)).unwrap();
        enqueue(&db, &far).unwrap();
        assert!(group::next(&db, None).unwrap().is_none());
        let bank = sms(1, -3850);
        enqueue(&db, &bank).unwrap();
        let mut draft = store::open_receipts(&db).unwrap().unwrap().draft;
        assert_eq!(draft.companions, [bank]);
        draft.combine = Some(false);
        store::save(&db, &draft).unwrap();
        let saved = store::confirm(&db, &draft).unwrap().unwrap();
        assert_eq!(saved.entries().len(), 1);
        assert_eq!(count(&db).unwrap(), 2);
        assert!(linked(&db, &saved.entries()[0].id).unwrap().is_empty());
    }

    #[test]
    fn automatic_requires_exact_rules_and_clear_evidence_across_channels() {
        let db = db();
        known_wallet(&db);
        let wx = |id, amount| receipt(CanonicalSource::Wechat, id, amount);
        enqueue(&db, &sms(1, -1100)).unwrap();
        let mut batch = store::automatic::Captures::default();
        let mut unknown = wx("unknown", -1500);
        unknown.rows[0].payee = None;
        let mut future = wx("future", -1800);
        future.rows[0].at = "2026-12-10T12:10:03".parse().unwrap();
        for (i, report) in [
            wx("pending-bank", -1100),
            sms(2, -1200),
            unknown,
            future,
            wx("mismatch", -1400),
            wx("eligible", -1600),
        ]
        .into_iter()
        .enumerate()
        {
            batch
                .enqueue(&db, report, Some(&format!("{i:032x}")))
                .unwrap();
        }
        assert!(batch.enqueue(&db, wx("mismatch", -1410), None).is_err());
        let today = "2026-12-08".parse().unwrap();
        use store::automatic::ReviewReason;
        let plan = batch.snapshot(&db).unwrap().prepare(&db, today).unwrap();
        let reasons: std::collections::BTreeMap<_, _> = plan.review.into_iter().collect();
        assert_eq!(reasons.len(), 5);
        assert_eq!(reasons[&format!("{:032x}", 0)], ReviewReason::Conflict);
        assert_eq!(reasons[&format!("{:032x}", 1)], ReviewReason::Method);
        assert_eq!(reasons[&format!("{:032x}", 2)], ReviewReason::Merchant);
        assert_eq!(reasons[&format!("{:032x}", 3)], ReviewReason::NotEligible);
        let ready = plan.ready.unwrap();
        let saved = ready.commit(&db).unwrap().unwrap();
        assert_eq!(saved.entries().len(), 1);
        assert_eq!(saved.entries()[0].id, "wechat:eligible");
        let proof = proof::get(&db, "wechat:eligible").unwrap().unwrap();
        assert_eq!(proof.mode, "auto");
        assert_eq!(proof.channel, "screen");
        assert_eq!(proof::activity(&db).unwrap().auto, 1);
        assert_eq!(
            recorded(&db, saved.trace_ids().next().unwrap())
                .unwrap()
                .as_deref(),
            Some("wechat:eligible")
        );
        assert_eq!(count(&db).unwrap(), 6);
        let mut later = store::automatic::Captures::default();
        later.enqueue(&db, wx("possible", -1600), None).unwrap();
        assert!(
            later
                .snapshot(&db)
                .unwrap()
                .prepare(&db, today)
                .unwrap()
                .ready
                .is_none()
        );
        store::undo(&db, &saved).unwrap();
        assert_eq!(count(&db).unwrap(), 8);
        assert!(repository::transactions(&db).unwrap().is_empty());
    }

    #[test]
    fn stale_or_failed_capture_never_partially_writes() {
        for stale in [true, false] {
            let db = db();
            known_wallet(&db);
            let mut batch = store::automatic::Captures::default();
            for (id, amount) in [("first", -1000), ("second", -1200)] {
                batch
                    .enqueue(&db, receipt(CanonicalSource::Wechat, id, amount), None)
                    .unwrap();
            }
            if !stale {
                db.execute_batch("CREATE TRIGGER fail_second BEFORE INSERT ON finance_transactions WHEN NEW.id='wechat:second' BEGIN SELECT RAISE(ABORT,'fail'); END;").unwrap();
            }
            let today = "2026-12-08".parse().unwrap();
            let ready = batch
                .snapshot(&db)
                .unwrap()
                .prepare(&db, today)
                .unwrap()
                .ready
                .unwrap();
            if stale {
                db.execute("DELETE FROM finance_mapping_rules", []).unwrap();
                assert!(ready.commit(&db).unwrap().is_none());
            } else {
                assert!(ready.commit(&db).is_err());
            }
            assert_eq!(count(&db).unwrap(), 2);
            assert!(repository::transactions(&db).unwrap().is_empty());
        }
    }

    #[test]
    fn bank_sms_accepts_only_normalized_local_purchase_evidence() {
        let db = db();
        let valid = sms(1, -8800);
        assert!(enqueue(&db, &valid).unwrap());
        assert!(!enqueue(&db, &valid).unwrap());
        assert!(enqueue(&db, &sms(1, -8900)).is_err());
        let invalid: [fn(&mut statement::Row); 7] = [
            |row: &mut statement::Row| row.payment_method = Some("未知银行信用卡(1234)".into()),
            |row| row.payment_method = Some("招商银行信用卡(12345)".into()),
            |row| row.reference = Some("provider-id".into()),
            |row| row.provider_type = Some("退款".into()),
            |row| row.currency = "USD".into(),
            |row| row.description = "Unrelated text".into(),
            |row| row.item = Some("raw message".into()),
        ];
        for bad in invalid {
            let mut malformed = sms(2, -8800);
            bad(&mut malformed.rows[0]);
            assert!(enqueue(&db, &malformed).is_err());
        }
        assert_eq!(count(&db).unwrap(), 1);
        validate(&db).unwrap();
    }

    #[test]
    fn separate_sms_receipts_require_review_and_later_match_kept_card_purchase() {
        use crate::import::Status;
        let db = db();
        let first = sms(1, -8800);
        let second = sms(2, -8800);
        enqueue(&db, &first).unwrap();
        enqueue(&db, &second).unwrap();
        let mut draft = store::open_receipts(&db).unwrap().unwrap().draft;
        draft.rules.remember_method(
            Provider::Alipay,
            "招行信用卡(1234)",
            Account::parse("负债:招行信用卡").unwrap(),
        );
        let rows = draft.review();
        assert!(rows.iter().all(|c| c.status == Status::PossibleDuplicate));
        assert!(rows.iter().all(|c| !c.selected()));
        assert_ne!(rows[0].id, rows[1].id);
        draft.selected.insert(0, true);
        store::save(&db, &draft).unwrap();
        let saved = store::confirm(&db, &draft).unwrap().unwrap();
        assert_eq!(saved.entries().len(), 1);
        assert_eq!(count(&db).unwrap(), 1);
        let later = store::open_receipts(&db).unwrap().unwrap();
        assert_eq!(later.rows[0].status, Status::PossibleDuplicate);
        assert!(repository::transactions(&db).unwrap().len() == 1);
        store::undo(&db, &saved).unwrap();
        assert_eq!(count(&db).unwrap(), 2);
    }

    #[test]
    fn payment_notice_and_screen_receipt_are_possible_duplicates_not_collapsed() {
        use crate::import::Status;
        let db = db();
        let mut screen = receipt(CanonicalSource::Alipay, "screen-001", -1850);
        screen.rows[0].payment_method = Some("招商银行信用卡(1234)".into());
        let mut notice = receipt(
            CanonicalSource::Alipay,
            "notice-0123456789abcdef0123456789abcdef",
            -1850,
        );
        notice.rows[0].payment_method = None;
        notice.rows[0].item = Some("通知时间（实际付款时间待核对）".into());
        notice.rows[0].at = "2026-12-09T00:00:01".parse().unwrap();
        assert!(notice.rows[0].is_payment_notice());
        assert!(enqueue(&db, &screen).unwrap());
        assert!(enqueue(&db, &notice).unwrap());
        assert!(!enqueue(&db, &notice).unwrap());
        assert!(enqueue(&db, &sms(3, -1850)).unwrap());
        let mut draft = open_provider_batch(&db);
        let account = Account::parse("负债:招商信用卡").unwrap();
        draft
            .rules
            .remember_method(Provider::Alipay, "招商银行信用卡(1234)", account.clone());
        draft
            .rules
            .remember_method(Provider::Alipay, "alipay", account);
        let rows = draft.review();
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .all(|row| row.status == Status::PossibleDuplicate && !row.selected())
        );
        draft.selected.insert(0, true);
        store::save(&db, &draft).unwrap();
        store::confirm(&db, &draft).unwrap().unwrap();
        let next = store::open_receipts(&db).unwrap().unwrap();
        assert_eq!(next.rows[0].status, Status::PossibleDuplicate);
        assert_eq!(repository::transactions(&db).unwrap().len(), 1);
        store::discard(&db).unwrap();
        let bank = store::open_receipts(&db).unwrap().unwrap();
        assert_eq!(bank.report.provider.key(), "bank-sms");
        assert_eq!(bank.rows[0].status, Status::PossibleDuplicate);
    }

    #[test]
    fn card_inference_survives_corrections_and_explicit_merchant_rules() {
        use crate::account::defaults;
        let db = db();
        let report = sms(4, -1850);
        enqueue(&db, &report).unwrap();
        let mut draft = store::open_receipts(&db).unwrap().unwrap().draft;
        let card = Account::parse("负债:信用卡").unwrap();
        draft
            .rules
            .remember_method(Provider::Alipay, "招行信用卡(1234)", card.clone());
        draft
            .rules
            .remember_payee("Lunch", defaults::expense("餐饮"));
        let entry = draft.review().pop().unwrap().transaction.unwrap();
        assert_eq!(entry.amount_in(&defaults::expense("餐饮")), 1850);
        draft.corrections.insert(
            0,
            store::Correction {
                kind: Kind::Expense,
                category: defaults::expense("购物"),
                other: None,
            },
        );
        store::save(&db, &draft).unwrap();
        let saved = store::confirm(&db, &draft).unwrap().unwrap();
        assert_eq!(saved.entries()[0].amount_in(&card), -1850);
        assert_eq!(
            saved.entries()[0].amount_in(&defaults::expense("购物")),
            1850
        );
        assert_eq!(saved.entries()[0].payee, "Lunch");
    }

    #[test]
    fn cross_account_evidence_requires_review_in_either_order_only_near_payment_time() {
        use crate::import::{Rules, Status, matching_kept, prepare};
        let mut rules = Rules::default();
        let mut bank = sms(1, -3850);
        let mut file = formal_statement(-3850);
        rules.remember_method(
            bank.provider.clone(),
            "招商银行信用卡(1234)",
            Account::parse("负债:信用卡").unwrap(),
        );
        rules.remember_method(
            file.provider.clone(),
            "Wallet",
            Account::parse("资产:零钱").unwrap(),
        );
        bank.rows[0].at = "2026-12-08T23:59:00".parse().unwrap();
        file.rows[0].at = "2026-12-09T00:01:00".parse().unwrap();
        for (first, later) in [(&bank, &file), (&file, &bank)] {
            let journal = [prepare(first, &rules, &[]).remove(0).transaction.unwrap()];
            let row = prepare(later, &rules, &journal).remove(0);
            assert_eq!(row.status, Status::PossibleDuplicate);
            assert!(!row.selected());
            assert_eq!(
                matching_kept(row.transaction.as_ref().unwrap(), &journal).next(),
                Some(&journal[0])
            );
        }
        let journal = [prepare(&bank, &rules, &[]).remove(0).transaction.unwrap()];
        file.rows[0].at = "2026-12-09T00:01:01".parse().unwrap();
        assert_eq!(prepare(&file, &rules, &journal)[0].status, Status::New);
        file.rows[0].at = bank.rows[0].at;
        file.rows[0].amount = -3851;
        assert_eq!(prepare(&file, &rules, &journal)[0].status, Status::New);
    }

    #[test]
    fn resolving_one_notice_preserves_other_edits_and_undo_restores_evidence() {
        use crate::import::Status;
        let db = db();
        let screen = receipt(CanonicalSource::Wechat, "order", -1850);
        let mut notice = receipt(
            CanonicalSource::Wechat,
            "notice-0123456789abcdef0123456789abcdef",
            -1850,
        );
        notice.rows[0].payment_method = None;
        notice.rows[0].item = Some("通知时间（实际付款时间待核对）".into());
        let trace = "22222222222222222222222222222222";
        enqueue(&db, &screen).unwrap();
        enqueue_traced(&db, &notice, Some(trace)).unwrap();
        enqueue(&db, &receipt(CanonicalSource::Wechat, "other", -1280)).unwrap();
        let mut draft = open_provider_batch(&db);
        draft.rules.remember_method(
            Provider::WechatPay,
            "Wallet",
            Account::parse("资产:钱包").unwrap(),
        );
        draft.rules.remember_method(
            Provider::WechatPay,
            "wechat",
            Account::parse("负债:信用卡").unwrap(),
        );
        draft.payee_overrides.insert(2, "Edited".into());
        draft.selected.insert(2, false);
        store::save(&db, &draft).unwrap();
        let rows = draft.review();
        assert!(
            rows[..2]
                .iter()
                .all(|row| row.status == Status::PossibleDuplicate && !row.selected())
        );
        assert!(store::resolve_duplicate(&db, &draft, 1, store::Resolution::Dismiss).is_err());
        draft.selected.insert(0, true);
        store::save(&db, &draft).unwrap();
        let saved = store::confirm(&db, &draft).unwrap().unwrap();
        let pending = store::active(&db).unwrap().unwrap();
        assert_eq!(pending.review()[0].status, Status::PossibleDuplicate);
        assert!(store::resolve_duplicate(&db, &draft, 1, store::Resolution::Dismiss).is_err());
        assert!(store::resolve_duplicate(&db, &pending, 1, store::Resolution::Dismiss).is_err());
        let (dismissed, remaining) =
            store::resolve_duplicate(&db, &pending, 0, store::Resolution::Dismiss).unwrap();
        let remaining = remaining.unwrap();
        assert_eq!(dismissed.trace_id(), Some(trace));
        assert_eq!(remaining.review()[0].row.payee.as_deref(), Some("Edited"));
        assert!(!remaining.is_selected(0, &remaining.review()[0]));
        assert_eq!(store::active(&db).unwrap(), Some(remaining));
        assert_eq!(repository::transactions(&db).unwrap(), saved.entries());
        assert_eq!(count(&db).unwrap(), 1);
        dismissed.restore(&db).unwrap();
        assert_eq!(
            trace_ids(&db, &notice.provider, &notice.rows).unwrap(),
            [trace]
        );
        store::undo(&db, &saved).unwrap();
        assert_eq!(count(&db).unwrap(), 3);
        assert!(store::active(&db).unwrap().unwrap().journal.is_empty());
        store::validate(&db).unwrap();
    }

    #[test]
    fn ocr_review_rechecks_identity_and_preserves_the_image_through_undo() {
        let db = db();
        known_wallet(&db);
        let source = ocr::Source {
            image: "local.png".into(),
            check_amount: true,
            check_time: false,
            check_reference: true,
        };
        let image = receipt(CanonicalSource::Wechat, "OCR-1", -3850);
        let ordinary = receipt(CanonicalSource::Wechat, "order-2", -4000);
        assert!(ocr::enqueue(&db, &image, None, &source).unwrap().inserted());
        assert!(enqueue(&db, &ordinary).unwrap());
        let draft = store::open_receipts(&db).unwrap().unwrap().draft;
        assert_eq!(*draft.parsed, image);
        assert!(matches!(
            store::confirm(&db, &draft),
            Err(Error::Invalid("check the receipt image first"))
        ));
        assert_eq!(ocr::pending(&db, &draft.parsed).unwrap(), Some(source));
        let correct = |amount, time, id| ocr::correct(&db, &draft, amount, time, id);
        let at = "2026-12-08 12:10:33";
        assert!(correct("38.505", at, "ocr-1").is_err());
        assert!(correct("38.80", "2026-02-31 12:10:33", "ocr-1").is_err());
        assert!(correct("38.80", at, "order-2").is_err());
        assert_eq!(store::active(&db).unwrap().unwrap(), draft);
        let fixed = correct("38.80", at, "ocr-1").unwrap();
        assert!(correct("70", at, "ocr-2").is_err());
        assert_eq!(store::active(&db).unwrap().unwrap(), fixed);
        assert!(repository::transactions(&db).unwrap().is_empty());
        assert_eq!(fixed.parsed.rows[0].amount, -3880);
        assert_eq!(fixed.parsed.rows[0].at.second(), 33);
        assert!(ocr::pending(&db, &draft.parsed).unwrap().is_none());
        ocr::remap_photos(&db, &[("local.png".into(), "restored.png".into())].into()).unwrap();
        let saved = store::confirm(&db, &fixed).unwrap().unwrap();
        assert_eq!(saved.entries()[0].id, "wechat:ocr-1");
        assert!(ocr::photo_names(&db).unwrap().is_empty());
        store::undo(&db, &saved).unwrap();
        let after = ocr::pending(&db, &fixed.parsed).unwrap().unwrap();
        assert_eq!(after.image, "restored.png");
        assert!(!after.check_amount && !after.check_reference);
        assert_eq!(next_batch(&db).unwrap(), Some(ordinary));
        validate(&db).unwrap();
        db.execute(
            "UPDATE finance_receipt_queue SET image='../bad.png' WHERE origin='ocr'",
            [],
        )
        .unwrap();
        assert!(validate(&db).is_err());
    }

    #[test]
    fn numbered_receipt_after_an_observation_can_anchor_four_sources_only_by_choice() {
        let db = db();
        known_wallet(&db);
        let observed = receipt(CanonicalSource::Wechat, "auto-wx-result-1234", -3850);
        let numbered = receipt(CanonicalSource::Wechat, "order-1234", -3850);
        let notice = receipt(
            CanonicalSource::Wechat,
            "notice-0123456789abcdef0123456789abcdef",
            -3850,
        );
        let bank = sms(1, -3850);
        for report in [&observed, &bank, &numbered, &notice] {
            assert!(enqueue(&db, report).unwrap());
        }
        let mut draft = store::open_receipts(&db).unwrap().unwrap().draft;
        assert_eq!(*draft.parsed, numbered);
        assert_eq!(draft.companions, [observed, notice, bank]);
        assert!(store::confirm(&db, &draft).is_err());
        draft.combine = Some(true);
        store::save(&db, &draft).unwrap();
        let saved = store::confirm(&db, &draft).unwrap().unwrap();
        assert_eq!(saved.entries().len(), 1);
        assert_eq!(saved.entries()[0].id, "wechat:order-1234");
        assert_eq!(
            linked(&db, &saved.entries()[0].id).unwrap(),
            draft.companions
        );
        store::undo(&db, &saved).unwrap();
        assert_eq!(count(&db).unwrap(), 4);
        assert!(
            enqueue(
                &db,
                &receipt(CanonicalSource::Wechat, "another-order", -3850)
            )
            .unwrap()
        );
        assert!(group::next(&db, None).unwrap().is_none());
    }

    #[test]
    fn correcting_ocr_rechecks_nearby_evidence_and_never_absorbs_an_ambiguous_pair() {
        let db = db();
        known_wallet(&db);
        let image = receipt(CanonicalSource::Wechat, "ocr-order", -3800);
        let source = ocr::Source {
            image: "local.png".into(),
            check_amount: true,
            check_time: false,
            check_reference: false,
        };
        ocr::enqueue(&db, &image, None, &source).unwrap();
        let first = sms(1, -3850);
        enqueue(&db, &first).unwrap();
        let draft = store::open_receipts(&db).unwrap().unwrap().draft;
        assert!(draft.companions.is_empty());
        let at = "2026-12-08 12:10:03";
        let matched = ocr::correct(&db, &draft, "38.50", at, "ocr-order").unwrap();
        assert_eq!(matched.companions, [first]);
        enqueue(&db, &sms(2, -3850)).unwrap();
        let refreshed = ocr::correct(&db, &matched, "38.50", at, "ocr-order-new").unwrap();
        assert!(refreshed.companions.is_empty());
        assert_eq!(count(&db).unwrap(), 3);
    }

    #[test]
    fn payment_results_keep_first_observation_instead_of_window_variants() {
        let db = db();
        let first = receipt(
            CanonicalSource::Alipay,
            "auto-ali-result-1796703003-2800",
            -2800,
        );
        let first_trace = "11111111111111111111111111111111";
        assert!(
            enqueue_traced(&db, &first, Some(first_trace))
                .unwrap()
                .inserted()
        );
        let mut changed = receipt(
            CanonicalSource::Alipay,
            "auto-ali-result-1796703007-2800",
            -2800,
        );
        changed.rows[0].at = "2026-12-08T12:10:07".parse().unwrap();
        changed.rows[0].payee = Some("Updated merchant".into());
        assert_eq!(
            enqueue_traced(&db, &changed, None).unwrap(),
            EnqueueOutcome::Duplicate {
                rule: DuplicateRule::RecentAmount,
                related_trace: Some(first_trace.into()),
            }
        );
        assert_eq!(next_batch(&db).unwrap(), Some(first.clone()));
        // An actual later purchase is not anchored to the rejected observation.
        changed.rows[0].at = "2026-12-08T12:10:13".parse().unwrap();
        changed.rows[0].reference = Some("auto-ali-result-1796703013-2800".into());
        assert!(enqueue(&db, &changed).unwrap());
        assert!(
            enqueue(
                &db,
                &receipt(
                    CanonicalSource::Alipay,
                    "auto-ali-result-1796703003-2900",
                    -2900
                )
            )
            .unwrap()
        );
        assert!(
            enqueue(
                &db,
                &receipt(
                    CanonicalSource::Wechat,
                    "auto-wx-result-1796703003-2800",
                    -2800
                )
            )
            .unwrap()
        );
        assert_eq!(count(&db).unwrap(), 4);
    }

    #[test]
    fn real_order_numbers_are_independent_and_notices_remain_reviewable() {
        let db = db();
        let first = receipt(CanonicalSource::Wechat, "order-one", -2800);
        assert!(enqueue(&db, &first).unwrap());
        let mut same_order = first.clone();
        same_order.rows[0].payee = Some("Updated merchant".into());
        assert!(!enqueue(&db, &same_order).unwrap());
        assert!(enqueue(&db, &receipt(CanonicalSource::Wechat, "order-two", -2800)).unwrap());
        assert!(
            !enqueue(
                &db,
                &receipt(
                    CanonicalSource::Wechat,
                    "auto-wx-result-1796703003-2800",
                    -2800
                )
            )
            .unwrap()
        );
        let mut notice = receipt(
            CanonicalSource::Wechat,
            "notice-0123456789abcdef0123456789abcdef",
            -2800,
        );
        notice.rows[0].payment_method = None;
        notice.rows[0].item = Some("通知时间（实际付款时间待核对）".into());
        assert!(enqueue(&db, &notice).unwrap());
        assert_eq!(count(&db).unwrap(), 3);
    }

    #[test]
    fn recently_confirmed_payment_result_is_not_queued_again() {
        let db = db();
        let first = receipt(
            CanonicalSource::Alipay,
            "auto-ali-result-1796703003-2800",
            -2800,
        );
        assert!(enqueue(&db, &first).unwrap());
        let mut draft = store::open_receipts(&db).unwrap().unwrap().draft;
        draft.rules.remember_method(
            first.provider.clone(),
            "Wallet",
            Account::parse("资产:零钱").unwrap(),
        );
        store::save(&db, &draft).unwrap();
        let saved = store::confirm(&db, &draft).unwrap().unwrap();
        assert_eq!(saved.entries().len(), 1);
        assert_eq!(count(&db).unwrap(), 0);
        let mut later = receipt(
            CanonicalSource::Alipay,
            "auto-ali-result-1796703007-2800",
            -2800,
        );
        later.rows[0].at = "2026-12-08T12:10:07".parse().unwrap();
        assert_eq!(
            enqueue_traced(&db, &later, None).unwrap(),
            EnqueueOutcome::Duplicate {
                rule: DuplicateRule::RecentAmount,
                related_trace: None,
            }
        );
        let mut notice = receipt(
            CanonicalSource::Alipay,
            "notice-0123456789abcdef0123456789abcdef",
            -2800,
        );
        notice.rows[0].payment_method = None;
        notice.rows[0].item = Some("通知时间（实际付款时间待核对）".into());
        assert!(enqueue(&db, &notice).unwrap());
        store::undo(&db, &saved).unwrap();
        assert_eq!(count(&db).unwrap(), 2);
        assert!(repository::transactions(&db).unwrap().is_empty());
    }

    #[test]
    fn pending_receipts_are_idempotent_and_review_is_a_frozen_snapshot() {
        let db = db();
        let first = receipt(CanonicalSource::Wechat, "one", -3850);
        assert!(enqueue(&db, &first).unwrap());
        assert!(!enqueue(&db, &first).unwrap());
        let conflicting = receipt(CanonicalSource::Wechat, "one", -3950);
        assert!(enqueue(&db, &conflicting).is_err());
        let second = receipt(CanonicalSource::Wechat, "two", -1250);
        enqueue(&db, &second).unwrap();
        enqueue(&db, &receipt(CanonicalSource::Alipay, "one", -650)).unwrap();
        let mut draft = store::open_receipts(&db).unwrap().unwrap().draft;
        assert_eq!(draft.report().rows.len(), 2);
        enqueue(&db, &receipt(CanonicalSource::Wechat, "three", -2400)).unwrap();
        assert_eq!(store::active(&db).unwrap().unwrap(), draft);
        assert_eq!(count(&db).unwrap(), 4);
        draft.rules.remember_method(
            first.provider.clone(),
            "Wallet",
            Account::parse("资产:零钱").unwrap(),
        );
        draft.selected.insert(1, false);
        store::save(&db, &draft).unwrap();
        let saved = store::confirm(&db, &draft).unwrap().unwrap();
        assert_eq!(saved.entries().len(), 1);
        assert_eq!(count(&db).unwrap(), 3);
        assert!(!enqueue(&db, &first).unwrap());
        store::undo(&db, &saved).unwrap();
        assert_eq!(count(&db).unwrap(), 4);
        assert!(repository::transactions(&db).unwrap().is_empty());
        validate(&db).unwrap();
        let next = store::open_receipts(&db).unwrap().unwrap();
        assert!(next.draft.receipt_batch);
        store::discard(&db).unwrap();
        assert_eq!(
            count(&db).unwrap(),
            1,
            "discard only clears the reviewed source batch"
        );
    }

    #[test]
    fn receipt_trace_survives_refresh_selection_undo_and_explicit_discard() {
        let db = db();
        let first = receipt(CanonicalSource::Wechat, "one", -3850);
        let second = receipt(CanonicalSource::Wechat, "two", -1250);
        let first_trace = "11111111111111111111111111111111";
        let second_trace = "22222222222222222222222222222222";
        assert!(enqueue_traced(&db, &first, Some("private reference")).is_err());
        assert!(
            enqueue_from(&db, &first, Some(first_trace), "ocr")
                .unwrap()
                .inserted()
        );
        // Duplicate capture does not replace the trace of evidence already in review.
        assert_eq!(
            enqueue_traced(&db, &first, Some(second_trace)).unwrap(),
            EnqueueOutcome::Duplicate {
                rule: DuplicateRule::Reference,
                related_trace: Some(first_trace.into())
            }
        );
        let original = store::open_receipts(&db).unwrap().unwrap().draft;
        assert!(
            enqueue_traced(&db, &second, Some(second_trace))
                .unwrap()
                .inserted()
        );
        let mut refreshed = store::prepare_receipts(&db, None).unwrap().unwrap();
        store::replace_prepared_receipts(&db, &mut refreshed, &original).unwrap();
        assert_eq!(count(&db).unwrap(), 2);
        assert_eq!(
            trace_ids(&db, &first.provider, &refreshed.report.rows).unwrap(),
            [first_trace, second_trace]
        );
        let mut draft = refreshed.draft;
        draft.rules.remember_method(
            first.provider.clone(),
            "Wallet",
            Account::parse("资产:零钱").unwrap(),
        );
        draft.selected.insert(1, false);
        store::save(&db, &draft).unwrap();
        let saved = store::confirm(&db, &draft).unwrap().unwrap();
        assert_eq!(saved.trace_ids().collect::<Vec<_>>(), [first_trace]);
        let entry = &saved.entries()[0];
        let stats = proof::activity(&db).unwrap();
        assert_eq!((stats.auto, stats.reviewed, stats.duplicates), (0, 1, 1));
        let original = proof::get(&db, &entry.id).unwrap().unwrap();
        assert_eq!(original.channel, "ocr");
        assert!(
            proof::method_entries(&db, "wechat", "Wallet")
                .unwrap()
                .contains(&entry.id)
        );
        assert!(
            proof::method_entries(&db, "alipay", "Wallet")
                .unwrap()
                .is_empty()
        );
        let removed = repository::remove_confirmed(&db, entry).unwrap();
        assert_eq!(proof::activity(&db).unwrap().reviewed, 0);
        repository::restore_removed(&db, &removed).unwrap();
        assert_eq!(proof::get(&db, &entry.id).unwrap(), Some(original));
        assert_eq!(
            trace_ids(&db, &first.provider, &draft.report().rows).unwrap(),
            [second_trace]
        );
        assert_eq!(repository::transactions(&db).unwrap().len(), 1);
        store::undo(&db, &saved).unwrap();
        assert_eq!(
            trace_ids(&db, &first.provider, &draft.report().rows).unwrap(),
            [first_trace, second_trace]
        );
        assert!(repository::transactions(&db).unwrap().is_empty());
        let reopened = store::open_receipts(&db).unwrap().unwrap();
        assert_eq!(reopened.report.rows.len(), 2);
        // Only an explicit discard consumes all receipts in the reviewed batch.
        let mut discarded = store::discard_traced(&db).unwrap();
        discarded.sort();
        assert_eq!(discarded, [first_trace, second_trace]);
        assert_eq!(count(&db).unwrap(), 0);
    }

    #[test]
    fn formal_statement_confirmation_consumes_matching_pending_evidence_and_undo_restores_it() {
        let db = db();
        let pending = receipt(CanonicalSource::Wechat, "same", -3850);
        let trace = "33333333333333333333333333333333";
        enqueue_traced(&db, &pending, Some(trace)).unwrap();
        let mut draft = store::create_parsed(&db, "wechat.csv", formal_statement(-3850)).unwrap();
        assert!(!draft.receipt_batch);
        draft.rules.remember_method(
            Provider::WechatPay,
            "Wallet",
            Account::parse("资产:零钱").unwrap(),
        );
        store::save(&db, &draft).unwrap();
        let receipt = store::confirm(&db, &draft).unwrap().unwrap();
        assert_eq!(receipt.trace_ids().collect::<Vec<_>>(), [trace]);
        assert_eq!(count(&db).unwrap(), 0);
        store::undo(&db, &receipt).unwrap();
        assert_eq!(count(&db).unwrap(), 1);
        assert_eq!(
            trace_ids(&db, &pending.provider, &pending.rows).unwrap(),
            [trace]
        );
    }

    #[test]
    fn a_differing_formal_amount_does_not_consume_evidence_or_create_another_entry() {
        let db = db();
        let observed = receipt(CanonicalSource::Wechat, "same", -3850);
        enqueue(&db, &observed).unwrap();
        let mut draft = store::create_parsed(&db, "wechat.csv", formal_statement(-3950)).unwrap();
        draft.rules.remember_method(
            Provider::WechatPay,
            "Wallet",
            Account::parse("资产:零钱").unwrap(),
        );
        store::save(&db, &draft).unwrap();
        store::confirm(&db, &draft).unwrap().unwrap();
        assert_eq!(count(&db).unwrap(), 1);
        assert!(
            !enqueue(&db, &observed).unwrap(),
            "repeated conflicting evidence is idempotent"
        );
        let next = store::open_receipts(&db).unwrap().unwrap();
        assert_eq!(next.rows[0].status, crate::import::Status::Conflict);
        assert_eq!(next.report.rows[0].amount, -3850);
        assert_eq!(repository::transactions(&db).unwrap().len(), 1);
    }
}
