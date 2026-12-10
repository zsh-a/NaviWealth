//! Durable, owner-supplied payment receipts awaiting the ordinary import review.
//! Receipts are evidence, not ledger entries; only import confirmation writes money.
use crate::{
    account::Account,
    currency::Currency,
    repository::Error,
    statement::{CanonicalSource, Kind, Provider, Report},
};
use navi_storage::sqlite::{Connection, OptionalExtension, params};

pub const SCHEMA: &str = "CREATE TABLE finance_receipt_queue (
    ordinal INTEGER PRIMARY KEY,
    provider TEXT NOT NULL,
    reference TEXT NOT NULL,
    body TEXT NOT NULL,
    UNIQUE(provider, reference)
);";

/// Opaque, optional diagnostic correlation, separate from payment evidence.
pub const TRACE_SCHEMA: &str = "ALTER TABLE finance_receipt_queue ADD COLUMN trace_id TEXT
    CHECK(trace_id IS NULL OR (length(trace_id)=32 AND trace_id NOT GLOB '*[^0-9a-f]*'));";

const MAX_PENDING: usize = 2048;
const BATCH_SIZE: usize = 100;

fn valid_trace(trace: &str) -> bool {
    trace.len() == 32
        && trace
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Evidence {
    pub report: Report,
    pub trace_id: Option<String>,
}

fn identity(report: &Report) -> Result<(&str, &str), Error> {
    report.check_external().map_err(Error::Invalid)?;
    if !matches!(&report.provider, Provider::Extension(parser)
        if matches!(parser.source, Some(CanonicalSource::Wechat | CanonicalSource::Alipay | CanonicalSource::BankSms)))
        || report.rows.len() != 1
        || !report.issues.is_empty()
    {
        return Err(Error::Invalid("not a single payment receipt"));
    }
    let row = &report.rows[0];
    if row.kind != Kind::Expense || row.currency != "CNY" || !row.has_time || row.line != Some(1) {
        return Err(Error::Invalid("invalid payment receipt"));
    }
    Ok((
        report.provider.key(),
        row.reference
            .as_deref()
            .ok_or(Error::Invalid("missing receipt reference"))?,
    ))
}

pub fn count(connection: &Connection) -> Result<usize, Error> {
    let count: u32 =
        connection.query_row("SELECT count(*) FROM finance_receipt_queue", [], |r| {
            r.get(0)
        })?;
    Ok(count as usize)
}

/// An exact already-reviewed identity is a no-op; conflicting pending evidence
/// is rejected so the owner can resolve it through the existing capture path.
pub fn enqueue(connection: &Connection, report: &Report) -> Result<bool, Error> {
    enqueue_traced(connection, report, None)
}

pub fn enqueue_traced(
    connection: &Connection,
    report: &Report,
    trace_id: Option<&str>,
) -> Result<bool, Error> {
    if trace_id.is_some_and(|id| !valid_trace(id)) {
        return Err(Error::Invalid("invalid receipt trace"));
    }
    let (provider, reference) = identity(report)?;
    let body = serde_json::to_string(report)?;
    if body.len() > 16 * 1024 {
        return Err(Error::Invalid("payment receipt too large"));
    }
    let mut kept = connection.prepare(
        "SELECT p.account FROM finance_transactions t JOIN finance_postings p ON p.transaction_id=t.id
         WHERE t.source_provider=?1 AND t.source_id=?2 AND p.amount=?3",
    )?;
    for row in kept.query_map(params![provider, reference, report.rows[0].amount], |r| {
        r.get::<_, String>(0)
    })? {
        let account =
            Account::parse(&row?).map_err(|_| Error::Invalid("invalid kept receipt account"))?;
        if account.currency() == Currency::CNY {
            return Ok(false);
        }
    }
    let existing: Option<String> = connection
        .query_row(
            "SELECT body FROM finance_receipt_queue WHERE provider=?1 AND reference=?2",
            params![provider, reference],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(body) = existing {
        let old: Report = serde_json::from_str(&body)?;
        return if old.rows == report.rows {
            Ok(false)
        } else {
            Err(Error::Invalid("conflicting payment receipt"))
        };
    }
    if count(connection)? >= MAX_PENDING {
        return Err(Error::Invalid("receipt queue full"));
    }
    connection.execute(
        "INSERT INTO finance_receipt_queue(provider, reference, body, trace_id) VALUES(?1,?2,?3,?4)",
        params![provider, reference, body, trace_id],
    )?;
    Ok(true)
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
    let mut query =
        connection.prepare("SELECT body FROM finance_receipt_queue ORDER BY ordinal")?;
    let mut result: Option<Report> = None;
    for body in query.query_map([], |r| r.get::<_, String>(0))? {
        let mut receipt: Report = serde_json::from_str(&body?)?;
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
        let body: String = connection.query_row(
            "SELECT body FROM finance_receipt_queue WHERE provider=?1 AND reference=?2",
            params![report.provider.key(), reference],
            |r| r.get(0),
        )?;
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
    if !connection.table_exists(None, "finance_receipt_queue")? {
        return Ok(None);
    }
    let body: Option<(String, Option<String>)> = connection
        .query_row(
            "DELETE FROM finance_receipt_queue WHERE provider=?1 AND reference=?2 RETURNING body, trace_id",
            params![provider, reference],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    body.map(|(body, trace_id)| {
        Ok(Evidence {
            report: serde_json::from_str(&body)?,
            trace_id,
        })
    })
    .transpose()
}

/// An identical source reference with a different amount needs another look,
/// not silent removal. Keep that receipt in the pending queue for review.
pub(super) fn consume_matching(
    connection: &Connection,
    provider: &str,
    reference: &str,
    amount: i64,
    currency: &str,
) -> Result<Option<Evidence>, Error> {
    if !connection.table_exists(None, "finance_receipt_queue")? {
        return Ok(None);
    }
    let body: Option<String> = connection
        .query_row(
            "SELECT body FROM finance_receipt_queue WHERE provider=?1 AND reference=?2",
            params![provider, reference],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(body) = body {
        let receipt: Report = serde_json::from_str(&body)?;
        identity(&receipt)?;
        if receipt.rows[0].amount == amount && receipt.rows[0].currency == currency {
            return remove(connection, provider, reference);
        }
    }
    Ok(None)
}

pub fn validate(connection: &Connection) -> Result<(), Error> {
    if !connection.table_exists(None, "finance_receipt_queue")? {
        return Ok(());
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
        navi_storage::memory(&[repository::SCHEMA, store::SCHEMA, SCHEMA, TRACE_SCHEMA]).unwrap()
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
        let mut draft = store::open_receipts(&db).unwrap().unwrap().draft;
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
        assert!(enqueue_traced(&db, &first, Some(first_trace)).unwrap());
        // Duplicate capture does not replace the trace of evidence already in review.
        assert!(!enqueue_traced(&db, &first, Some(second_trace)).unwrap());
        let original = store::open_receipts(&db).unwrap().unwrap().draft;
        assert!(enqueue_traced(&db, &second, Some(second_trace)).unwrap());
        let mut refreshed = store::prepare_receipts(&db).unwrap().unwrap();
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
        assert_eq!(next.rows[0].status, crate::import::Status::Duplicate);
        assert_eq!(next.report.rows[0].amount, -3850);
        assert_eq!(repository::transactions(&db).unwrap().len(), 1);
    }
}
