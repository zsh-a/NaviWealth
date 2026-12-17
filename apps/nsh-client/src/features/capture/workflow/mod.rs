//! Durable multimodal drafts. Recognition never writes records; confirmation
//! commits the entire batch and consumes its draft in one SQLite transaction.
mod batch;
use crate::{
    features::{
        capture::model::{Draft, MAX_ATTACHMENTS, PROMPT_VERSION, Record, Status, Turn},
        finance::ledger as finance,
        health::{meals, weights},
    },
    infrastructure::{clock, database as db},
};
pub(crate) use batch::saved_security_id;
pub use batch::{
    CaptureIssue, CaptureUndo, book_balance, price_security_name, record_issue,
    trade_security_name, undo,
};
use navi_finance::journal::{Entry, Source};
use nsh_core::prelude::*;
use rusqlite::params;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Clone, Default, PartialEq)]
struct Drafts(Vec<Draft>);
fn state() -> Signal<Drafts> {
    global::<Drafts>()
}

/// Subscribe to committed state changes without copying its rows.
pub(crate) fn observe_changes() {
    state().with(|_| ());
}
static NEXT: AtomicU64 = AtomicU64::new(0);

pub fn new() -> Draft {
    Draft {
        id: format!(
            "capture-{}-{}",
            clock::now_ms(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ),
        created_at_ms: clock::now_ms(),
        input: String::new(),
        correction: String::new(),
        attachments: Vec::new(),
        answers: Vec::new(),
        records: Vec::new(),
        evidence: Vec::new(),
        transcript: Vec::new(),
        status: Status::Editing,
        model: String::new(),
        extension_origin: None,
    }
}

pub fn load() -> Result<(), String> {
    let list = db::with(read_drafts).ok_or("database unavailable")??;
    state().set(Drafts(list));
    Ok(())
}

pub(crate) async fn load_async() -> Result<(), String> {
    let list = db::read(read_drafts).await?;
    state().set(Drafts(list));
    Ok(())
}

fn read_drafts(c: &rusqlite::Connection) -> Result<Vec<Draft>, String> {
    let mut query = c
        .prepare("SELECT body FROM capture_drafts ORDER BY created_at_ms DESC")
        .map_err(|e| e.to_string())?;
    let rows = query
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    let mut list = Vec::new();
    for row in rows {
        let mut draft: Draft = serde_json::from_str::<Draft>(&row.map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        if draft.status == Status::Analyzing {
            draft.status = Status::Failed;
        }
        list.push(draft);
    }
    Ok(list)
}

/// Read a narrow draft projection without copying unsent input or transcripts.
pub(crate) fn project<T>(f: impl FnOnce(&[Draft]) -> T) -> T {
    state().with(|s| f(&s.0))
}

pub fn all() -> Vec<Draft> {
    state().with(|s| s.0.clone())
}

/// Refresh after an app-level transaction changes references in saved drafts.
pub(crate) fn replace_mirror(drafts: Vec<Draft>) {
    state().set(Drafts(drafts));
}
pub fn get(id: &str) -> Option<Draft> {
    state().with(|s| s.0.iter().find(|d| d.id == id).cloned())
}
pub fn photo_names() -> HashSet<String> {
    state().with(|s| s.0.iter().flat_map(Draft::image_names).collect())
}

pub fn put(draft: Draft) -> Result<(), String> {
    if draft.image_names().len() > MAX_ATTACHMENTS {
        return Err("too many images".into());
    }
    let body = serde_json::to_string(&draft).map_err(|e| e.to_string())?;
    db::with(|c| c.execute("INSERT INTO capture_drafts(id,created_at_ms,body) VALUES (?1,?2,?3) ON CONFLICT(id) DO UPDATE SET body=excluded.body",
        params![draft.id,draft.created_at_ms,body])).ok_or("database unavailable")?.map_err(|e| e.to_string())?;
    state().update(|s| {
        s.0.retain(|d| d.id != draft.id);
        s.0.insert(0, draft);
    });
    Ok(())
}

/// Undo a local edit only while the entire persisted draft still matches it.
pub fn restore_edit(expected: &Draft, previous: &Draft) -> Result<(), String> {
    use crate::i18n::catalog::copy;
    if expected.id != previous.id {
        return Err("draft_identity_changed".into());
    }
    db::with(|c| -> Result<(), String> {
        let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
        let current = tx
            .query_row(
                "SELECT body FROM capture_drafts WHERE id=?1",
                [&expected.id],
                |r| r.get::<_, String>(0),
            )
            .ok()
            .and_then(|body| serde_json::from_str::<Draft>(&body).ok());
        if current.as_ref() != Some(expected) {
            return Err(copy(
                "The draft changed. Your newer changes were kept.",
                "草稿已变更，已保留较新的修改。",
            )
            .into());
        }
        let body = serde_json::to_string(previous).map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE capture_drafts SET body=?2 WHERE id=?1",
            params![previous.id, body],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    })
    .ok_or("database unavailable")??;
    state().update(|s| {
        if let Some(draft) = s.0.iter_mut().find(|d| d.id == previous.id) {
            *draft = previous.clone();
        }
    });
    Ok(())
}

pub(crate) fn record_id(batch: &str, index: usize) -> String {
    format!("{batch}-{index}")
}

fn entry(draft: &Draft, index: usize, day: navi_health::meal::Day) -> Entry {
    Entry {
        id: record_id(&draft.id, index),
        at: day
            .0
            .to_datetime(clock::zoned(draft.created_at_ms).datetime().time()),
        payee: String::new(),
        note: String::new(),
        source: draft.extension_origin.as_ref().map_or_else(
            || Source::Recognition {
                model: draft.model.clone(),
                prompt_version: PROMPT_VERSION.into(),
            },
            |origin| Source::Extension {
                id: origin.id.clone(),
                version: origin.version.clone(),
            },
        ),
    }
}

/// An answered tool call still needs a validated final model reply. In
/// particular, "keep previous result" after a failed continuation cannot
/// accidentally confirm records from before the pending decision.
pub fn awaiting_tool_resolution(draft: &Draft) -> bool {
    draft
        .transcript
        .iter()
        .rev()
        .find_map(|turn| match turn {
            Turn::AskUser { .. } => Some(true),
            Turn::Assistant { .. } => Some(false),
            Turn::Owner { .. } | Turn::ToolAnswer { .. } => None,
        })
        .unwrap_or(false)
}

pub(crate) use batch::accepts_account;

thread_local! {
    /// The records a correction replaced, per draft, for the card's before-and-after.
    static PREVIOUS: RefCell<HashMap<String, Vec<Record>>> = RefCell::new(HashMap::new());
}

/// Keeps `records` as what the next revision of `id` replaces (empty drafts have nothing).
pub fn remember_previous(id: &str, records: &[Record]) {
    if !records.is_empty() {
        PREVIOUS.with(|p| p.borrow_mut().insert(id.to_owned(), records.to_vec()));
    }
}

/// The record at `index` before the latest correction of `id`, if there was one.
pub fn previous(id: &str, index: usize) -> Option<Record> {
    PREVIOUS.with(|p| p.borrow().get(id).and_then(|r| r.get(index).cloned()))
}

pub fn ready(draft: &Draft) -> bool {
    draft.status == Status::Ready
        && draft.correction.trim().is_empty()
        && !draft.has_staged_images()
        && draft.answers.is_empty()
        && draft.pending_ask_user().is_none()
        && !awaiting_tool_resolution(draft)
        && draft.pending_questions().is_empty()
        && crate::features::capture::capture_evidence::accounts_approved(
            draft,
            &finance::active_accounts(),
        )
        && !draft.records.is_empty()
        && draft
            .records
            .iter()
            .enumerate()
            .all(|(i, r)| record_ready(draft, i, r))
}

fn record_ready(draft: &Draft, i: usize, r: &Record) -> bool {
    match r {
        Record::Money { day, draft: money } => {
            money.valid()
                && record_issue(draft, i).is_none()
                && money.transaction(entry(draft, i, *day), day.0).is_ok()
        }
        Record::Meal {
            estimate,
            source_image,
            ..
        } => {
            draft.meal_photo(*source_image).is_ok()
                && !estimate.foods.is_empty()
                && estimate.foods.iter().all(|f| f.validate().is_ok())
        }
        Record::Weight { kg, .. } => navi_health::weight::records::valid_kg(*kg),
        Record::Price { price, .. } => *price >= 0 && record_issue(draft, i).is_none(),
        Record::Note { text, .. } => {
            crate::features::review::notes::valid(text) && record_issue(draft, i).is_none()
        }
        _ => record_issue(draft, i).is_none(),
    }
}

/// Display the same domain failures that actually prevent batch confirmation.
pub(crate) fn attention_rows(
    draft: &Draft,
    requested: Option<navi_health::meal::Day>,
) -> Vec<usize> {
    if draft.records.len() < 2 {
        return Vec::new();
    }
    let accounts = finance::active_accounts();
    draft
        .records
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            (draft.conflicting_day(i, requested).is_some()
                || !record_ready(draft, i, r)
                || !crate::features::capture::capture_evidence::row_accounts_approved(
                    draft, i, &accounts,
                ))
            .then_some(i + 1)
        })
        .collect()
}

pub fn confirm_review(draft: &Draft) -> Result<CaptureUndo, String> {
    if !ready(draft) {
        return Err("draft is not ready".into());
    }
    let id = draft.id.as_str();
    let mut undo = db::with(|c| batch::commit(c, draft)).ok_or("database unavailable")??;
    batch(|| {
        state().update(|s| s.0.retain(|d| d.id != id));
        if let Err(error) = remember_preferences(draft, &undo) {
            // The SQLite rows are committed. Don't claim or undo a budget
            // change that the preferences store rejected.
            undo.budget = None;
            crate::features::settings::preferences::notify_save_failure(error);
        }
        undo.reflect(true);
    });
    {
        use navi_extensions::{ConfirmedRecordKind as Kind, HoldingChange};
        let kinds = draft
            .records
            .iter()
            .filter(|record| !matches!(record, Record::Budget { .. }) || undo.budget.is_some())
            .map(|record| match record {
                Record::Money { .. } => Kind::Transaction,
                Record::Meal { .. } => Kind::Meal,
                Record::Weight { .. } => Kind::Weight,
                Record::Trade { .. } => Kind::Trade,
                Record::Balance { .. } => Kind::Balance,
                Record::Price { .. } => Kind::Price,
                Record::Note { .. } => Kind::Note,
                Record::Account { .. } => Kind::Account,
                Record::Budget { .. } => Kind::Budget,
            })
            .collect::<Vec<_>>();
        let has_trade = kinds.contains(&Kind::Trade);
        let receipt = undo.clone();
        let count = kinds.len();
        crate::extension_host::runtime::emissions::records(kinds, count, move || {
            receipt.still_saved()
        });
        if has_trade {
            let receipt = undo.clone();
            crate::extension_host::runtime::emissions::holding(HoldingChange::Add, move || {
                receipt.still_saved()
            });
        }
    }
    Ok(undo)
}

fn remember_preferences(draft: &Draft, undo: &CaptureUndo) -> Result<(), String> {
    let mut money = draft
        .records
        .iter()
        .filter_map(|record| match record {
            Record::Money { draft, .. } => Some(draft),
            _ => None,
        })
        .peekable();
    if money.peek().is_none() && undo.budget.is_none() {
        return Ok(());
    }
    crate::features::settings::preferences::edit(|s| {
        if let Some((_, after)) = undo.budget {
            s.monthly_budget_minor = after;
        }
        for money in money {
            s.ledger.own = money.account.as_ref().map(ToString::to_string);
            match money.kind {
                navi_finance::recognition::Kind::Expense => {
                    s.ledger.expense = money.category.as_ref().map(ToString::to_string)
                }
                navi_finance::recognition::Kind::Income => {
                    s.ledger.income = money.category.as_ref().map(ToString::to_string)
                }
                navi_finance::recognition::Kind::Transfer => {
                    s.ledger.other = money.other_account.as_ref().map(ToString::to_string)
                }
            }
        }
    })
}
