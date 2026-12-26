//! One cancellable model call per period. A saved reading always travels
//! with the facts it cited, even when the underlying records change.

pub(crate) mod context;
pub(crate) mod facts;
pub(crate) mod response;
pub(crate) mod storage;

use navi_assistant::recognition::LlmRequest;
use response::Reading;
use std::{cell::RefCell, collections::HashMap};

use futures::future::{AbortHandle, Abortable};
use navi_health::meal::Day;
use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    features::{
        models::{calls, failure::ModelFailure, profile::ModelAccount},
        settings::preferences as settings,
    },
    infrastructure::{clock, database as db, tasks},
};

/// A figure the app computed: the model cites it by id and never writes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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

/// The replaced ledger owns all subsequent replies, including cache hits.
pub(crate) fn clear_after_restore() {
    RUNS.with(|runs| {
        for (_, handle) in runs.borrow_mut().drain() {
            handle.abort();
        }
    });
    readings().set(Readings::default());
}

fn stored(key: &str) -> Status {
    let zone = clock::zone();
    match db::with(|c| storage::read(c, key, zone)) {
        Some(Ok(status)) => status,
        _ => storage_failure(),
    }
}

fn cached(key: &str) -> Option<Status> {
    readings().with(|readings| readings.0.get(key).cloned())
}

fn storage_failure() -> Status {
    Status::Failed {
        title: crate::i18n::catalog::copy("Reading unavailable", "解读暂不可用").into(),
        detail: crate::i18n::catalog::copy(
            "Could not access saved readings. Check device storage before retrying.",
            "无法读写已保存的解读，请检查设备存储空间后重试。",
        )
        .into(),
        code: "READING-STORAGE".into(),
        setup: false,
    }
}

#[cfg(test)]
pub(crate) fn cache_is_empty() -> bool {
    readings().with(|cached| cached.0.is_empty())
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
    let loaded = untracked(|| stored(key));
    if loaded != Status::Idle {
        untracked(|| set(key, loaded.clone()));
    }
    effective(loaded, settings::ready_account().is_some())
}

/// Today and Review read one period without warming the reactive cache.
pub(crate) async fn projected_status(key: String, model_ready: bool) -> Result<Status, String> {
    if let Some(status) = cached(&key) {
        return Ok(effective(status, model_ready));
    }
    let zone = clock::zone();
    db::read(move |c| storage::read(c, &key, zone)).await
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

/// Both a selected period and a selected event request this structured reply.
pub(crate) async fn request(
    account: ModelAccount,
    system: String,
    user: String,
) -> Result<(String, String), ModelFailure> {
    let request = LlmRequest {
        system: Some(system),
        user,
        max_output_tokens: calls::SINGLE_CALL_OUTPUT_TOKENS,
        response_schema: Some(response::schema()),
    };
    let reply = calls::complete(account, request, "assistant.review").await?;
    Ok((reply.content, reply.model.chars().take(200).collect()))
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
            request(account, response::instructions(lang), payload.to_string()),
            registration,
        )
        .await;
        let Ok(reply) = reply else { return };
        RUNS.with(|r| r.borrow_mut().remove(&key));
        let ids: Vec<&str> = facts.iter().map(|f| f.id.as_str()).collect();
        let status = match reply {
            Ok((content, model)) => match response::parse(&content, &ids) {
                Ok(reading) => {
                    let created_at_ms = clock::now_ms();
                    match storage::save(&key, &reading, &facts, &model, created_at_ms) {
                        Ok(()) => Status::Done {
                            reading,
                            facts,
                            by: model,
                            generated_on: clock::day_of(created_at_ms),
                        },
                        Err(_) => storage_failure(),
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
    let previous = untracked(|| stored(key));
    set(key, previous);
}
