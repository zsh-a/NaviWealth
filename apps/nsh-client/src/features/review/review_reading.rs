//! Review readings (V5): one explicit, stoppable model call per period over its summary facts,
//! never individual records or photos. There is no rule-written fallback; without a model the
//! status names the cause and the fix. A finished reading is kept per period with the facts it
//! cited, so its figures stay the ones it was written about.

use std::{cell::RefCell, collections::HashMap};

use futures::future::{AbortHandle, Abortable};
use jiff::tz::TimeZone;
use navi_health::meal::Day;
use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    features::{
        models::vision,
        review::{reading as review_reading, reading::Reading},
        settings::preferences as settings,
    },
    infrastructure::{clock, database as db, tasks},
};

/// A figure the app computed: the model cites it by id and never writes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fact {
    pub id: String,
    pub label: String,
    pub value: String,
    /// How it was calculated, one line each.
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Idle,
    Running,
    Done {
        reading: Reading,
        facts: Vec<Fact>,
        by: String,
        generated_on: Day,
    },
    Failed {
        title: String,
        detail: String,
        code: String,
        /// No model account: the fix is setting one up.
        setup: bool,
    },
}

#[derive(Clone, Default, PartialEq)]
struct Readings(HashMap<String, Status>);

fn readings() -> Signal<Readings> {
    global::<Readings>()
}

/// A running Review call has a fixed owner-selected model target.
pub(crate) fn busy() -> bool {
    readings().with(|readings| {
        readings
            .0
            .values()
            .any(|status| matches!(status, Status::Running))
    })
}

/// Subscribe to committed state changes without copying its rows.
pub(crate) fn observe_changes() {
    readings().with(|_| ());
}

thread_local! {
    static RUNS: RefCell<HashMap<String, AbortHandle>> = RefCell::new(HashMap::new());
}

const TABLE: &str = "CREATE TABLE IF NOT EXISTS review_readings (period TEXT PRIMARY KEY, body TEXT NOT NULL, facts TEXT NOT NULL, by TEXT NOT NULL, created_at_ms INTEGER NOT NULL)";

fn stored(key: &str) -> Option<Status> {
    let zone = clock::zone();
    db::with(|c| stored_in(c, key, zone))?.ok().flatten()
}

/// Decode the selected persisted reading on a consistent storage worker.
fn stored_in(
    c: &rusqlite::Connection,
    key: &str,
    zone: TimeZone,
) -> rusqlite::Result<Option<Status>> {
    let mut q =
        c.prepare("SELECT body, facts, by, created_at_ms FROM review_readings WHERE period=?1")?;
    let mut rows = q.query([key])?;
    Ok(match rows.next()? {
        Some(row) => {
            let body: String = row.get(0)?;
            let facts: String = row.get(1)?;
            decoded(&body, &facts, row.get(2)?, row.get(3)?, zone)
        }
        None => None,
    })
}

fn cached(key: &str) -> Option<Status> {
    readings().with(|readings| readings.0.get(key).cloned())
}

fn decoded(
    body: &str,
    facts: &str,
    by: String,
    created_at_ms: i64,
    zone: TimeZone,
) -> Option<Status> {
    Some(Status::Done {
        reading: serde_json::from_str(body).ok()?,
        facts: serde_json::from_str(facts).ok()?,
        by,
        generated_on: Day(jiff::Timestamp::from_millisecond(created_at_ms)
            .ok()?
            .to_zoned_datetime(zone)
            .date()),
    })
}

#[cfg(test)]
pub(crate) fn cache_is_empty() -> bool {
    readings().with(|cached| cached.0.is_empty())
}

fn keep(key: &str, reading: &Reading, facts: &[Fact], by: &str, created_at_ms: i64) {
    let saved = db::with(|c| -> Result<(), String> {
        c.execute(TABLE, []).map_err(|e| e.to_string())?;
        c.execute(
            "INSERT INTO review_readings(period,body,facts,by,created_at_ms) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(period) DO UPDATE SET body=excluded.body,facts=excluded.facts,by=excluded.by,created_at_ms=excluded.created_at_ms",
            rusqlite::params![
                key,
                serde_json::to_string(reading).map_err(|e| e.to_string())?,
                serde_json::to_string(facts).map_err(|e| e.to_string())?,
                by,
                created_at_ms
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    });
    if let Some(Err(error)) = saved {
        log::warn!("review: could not keep the reading: {error}");
    }
}

fn set(key: &str, status: Status) {
    readings().update(|r| {
        r.0.insert(key.to_owned(), status);
    });
}

/// The reading for `key` (tracked); a kept reading loads on first use.
pub fn status(key: &str) -> Status {
    if let Some(status) = cached(key) {
        return effective(status, settings::ready_account().is_some());
    }
    let loaded = untracked(|| stored(key)).unwrap_or(Status::Idle);
    if loaded != Status::Idle {
        untracked(|| set(key, loaded.clone()));
    }
    effective(loaded, settings::ready_account().is_some())
}

/// Today and Review read one period without warming the reactive cache.
/// A missing table is normal before the first reading is saved.
pub(crate) async fn projected_status(key: String, model_ready: bool) -> Result<Status, String> {
    if let Some(status) = cached(&key) {
        return Ok(effective(status, model_ready));
    }
    let zone = clock::zone();
    db::read(move |c| {
        if !c
            .table_exists(None, "review_readings")
            .map_err(|e| e.to_string())?
        {
            return Ok(Status::Idle);
        }
        stored_in(c, &key, zone)
            .map(|row| row.unwrap_or(Status::Idle))
            .map_err(|e| e.to_string())
    })
    .await
}

/// A setup failure no longer describes the current situation after the
/// owner has configured a valid account. Both native and extension views
/// allow a new explicit Generate at that point.
fn effective(status: Status, ready: bool) -> Status {
    if ready && matches!(status, Status::Failed { setup: true, .. }) {
        Status::Idle
    } else {
        status
    }
}

fn no_model() -> Status {
    Status::Failed {
        title: crate::i18n::catalog::copy("No AI model configured", "尚未配置 AI 模型").into(),
        detail: crate::i18n::catalog::copy(
            "Set up an AI model for readings and questions.",
            "请先设置用于解读和提问的 AI 模型。",
        )
        .into(),
        code: "MODEL-NONE".into(),
        setup: true,
    }
}

/// Starts the reading of `key` (`period` names it for the model) over `facts`.
pub fn generate(key: String, period: String, facts: Vec<Fact>) {
    let Some(account) = settings::ready_account() else {
        set(&key, no_model());
        return;
    };
    let lang = crate::i18n::s().lang;
    let payload = serde_json::json!({
        "period": period,
        "facts": facts.iter().map(|f| serde_json::json!({"id":f.id,"label":f.label,"value":f.value})).collect::<Vec<_>>(),
    });
    let (abort, registration) = AbortHandle::new_pair();
    if let Some(older) = RUNS.with(|r| r.borrow_mut().insert(key.clone(), abort)) {
        older.abort();
    }
    set(&key, Status::Running);
    tasks::spawn_app(async move {
        let reply = Abortable::new(
            vision::read_review(
                account,
                review_reading::instructions(lang),
                payload.to_string(),
            ),
            registration,
        )
        .await;
        let Ok(reply) = reply else { return };
        RUNS.with(|r| r.borrow_mut().remove(&key));
        let ids: Vec<&str> = facts.iter().map(|f| f.id.as_str()).collect();
        let status = match reply {
            Ok((content, model)) => match review_reading::parse(&content, &ids) {
                Ok(reading) => {
                    let created_at_ms = clock::now_ms();
                    keep(&key, &reading, &facts, &model, created_at_ms);
                    Status::Done {
                        reading,
                        facts,
                        by: model,
                        generated_on: clock::day_of(created_at_ms),
                    }
                }
                Err(invalid) => Status::Failed {
                    title: crate::i18n::catalog::copy(
                        "The reading could not be used",
                        "这次解读无法使用",
                    )
                    .into(),
                    detail: crate::i18n::catalog::copy(
                        "The model's answer did not follow the rules: figures must come from your records. Generate it again.",
                        "模型的回答没有遵守规则：数字必须来自你的记录。请重新生成。",
                    )
                    .into(),
                    code: invalid.code().into(),
                    setup: false,
                },
            },
            Err(failure) => {
                let (title, detail) =
                    crate::i18n::model_failure::failure_copy(crate::i18n::s(), &failure);
                Status::Failed {
                    title: title.into(),
                    detail,
                    code: crate::i18n::model_failure::diagnostic_code(&failure),
                    setup: false,
                }
            }
        };
        set(&key, status);
    });
}

/// Stops a running reading; nothing is kept and the period returns to its previous reading.
pub fn stop(key: &str) {
    if let Some(handle) = RUNS.with(|r| r.borrow_mut().remove(key)) {
        handle.abort();
    }
    let previous = untracked(|| stored(key)).unwrap_or(Status::Idle);
    set(key, previous);
}
