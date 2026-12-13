//! Local assistant transcripts and owner-approved memories. They share the
//! application's SQLite transaction and encrypted backup boundary; credentials
//! are never part of these records. Persisted proposals remain unapproved
//! after restart and require a fresh, explicit action from the owner.

use std::collections::{HashMap, HashSet};

use crate::{
    features::capture::model::{AskUser, Draft, MAX_ATTACHMENTS, MAX_INPUT, Record, Turn},
    infrastructure::backup::bundle::is_photo_name,
};
use navi_health::meal::Day;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

mod schema;
pub(crate) use schema::*;
const MAX_SESSION_BYTES: usize = 4 * 1024 * 1024;
// Bound the stored UTF-8 payload bytes independently of which session is loaded.
const MAX_SESSION_TOTAL_BYTES: i64 = 256 * 1024 * 1024;
const MAX_MEMORY_BYTES: usize = 16 * 1024;
const MAX_MESSAGES: usize = 2_000;
const MAX_TEXT_BYTES: usize = 64 * 1024;
const MAX_SESSIONS: i64 = 4096;
const MAX_MEMORIES: i64 = 1_000;

pub(crate) use super::model::*;

fn valid_images(images: &[String]) -> bool {
    let mut seen = HashSet::new();
    images.len() <= MAX_ATTACHMENTS
        && images
            .iter()
            .all(|name| is_photo_name(name) && seen.insert(name))
}

fn valid_records(records: &[Record], confirmed: bool) -> bool {
    records.len() <= 10
        && records.iter().all(|record| match record {
            Record::Money { draft, .. } => draft.valid(),
            Record::Meal {
                estimate,
                source_image,
                ..
            } => {
                (!confirmed || !estimate.foods.is_empty())
                    && estimate.foods.len() <= 100
                    && estimate.foods.iter().all(|food| food.validate().is_ok())
                    && estimate
                        .title
                        .as_ref()
                        .is_none_or(|title| title.len() <= MAX_TEXT_BYTES)
                    && source_image.valid(MAX_ATTACHMENTS)
            }
            Record::Weight { kg, .. } => navi_health::weight::records::valid_kg(*kg),
            Record::Trade {
                security,
                kind,
                currency,
                quantity,
                price,
                amount,
                fee,
                cash,
                ..
            } => {
                use navi_finance::{account::AccountKind, holdings::Kind};
                !security.trim().is_empty()
                    && security.len() <= 512
                    && *fee >= 0
                    && (if *kind == Kind::Dividend {
                        *quantity == 0
                            && *price == 0
                            && if confirmed {
                                *amount > *fee
                            } else {
                                *amount >= 0
                            }
                    } else {
                        *quantity > 0 && *price > 0 && *amount == 0
                    })
                    && (*kind != Kind::Opening || (cash.is_none() && *fee == 0))
                    && cash.as_ref().is_none_or(|account| {
                        account.is_cash()
                            && account.kind() == AccountKind::Assets
                            && account.currency() == *currency
                    })
            }
            Record::Balance { account, .. } => account.is_cash(),
            Record::Price {
                security, price, ..
            } => !security.trim().is_empty() && security.len() <= 512 && *price >= 0,
            Record::Note { text, .. } => crate::features::review::notes::valid_note(text),
            Record::Account {
                account, purpose, ..
            } => account.is_cash() && account.kind() == purpose.kind(),
            Record::Budget { monthly, .. } => {
                monthly.is_none_or(crate::features::capture::model::valid_budget)
            }
        })
}

fn valid_message_shape(message: &Message) -> bool {
    !(!valid_id(&message.id)
        || message
            .turn_context
            .as_ref()
            .is_some_and(|v| message.role != Role::User || !v.valid())
        || message
            .skill_scope
            .as_ref()
            .is_some_and(|s| message.role != Role::User || !s.valid())
        || message.recalled.len() > 40
        || message.recalled.iter().any(|id| !valid_id(id))
        || message
            .lens
            .as_ref()
            .is_some_and(|v| message.role != Role::User || !v.valid())
        || message
            .exhibit
            .as_ref()
            .is_some_and(|v| message.role != Role::Tool || !v.valid())
        || (message.record_day.is_some() && message.role != Role::User)
        || message.correction_for.as_ref().is_some_and(|id| {
            message.role != Role::Tool
                || !valid_id(id)
                || message.text.trim().is_empty()
                || message.text.chars().count() > 8000
        })
        || message
            .failure_note
            .as_ref()
            .is_some_and(|v| v.len() > 2048)
        || (!message.references.is_empty()
            && (message.role != Role::User
                || message.references.len() > 4
                || message.references.iter().any(|l| !l.valid())))
        || message.text.len() > MAX_TEXT_BYTES
        || message.archived_steps.len() > MAX_RUN_STEPS
        || !message.archived_steps.iter().all(valid_archived_step)
        || !valid_images(&message.images)
        || !valid_images(&message.request_images)
        || message.record_targets.len() > 8
        || message.record_targets.iter().any(|id| !valid_id(id))
        || message.record_targets.iter().collect::<HashSet<_>>().len()
            != message.record_targets.len()
        || message
            .history_start
            .is_some_and(|start| start > MAX_MESSAGES)
        || message.capture_id.as_ref().is_some_and(|id| !valid_id(id))
        || message.extension_receipt.as_ref().is_some_and(|receipt| {
            message.role != Role::Tool || !receipt.check() || message.capture_id.is_some()
        })
        || message
            .event_review_receipt
            .as_ref()
            .is_some_and(|receipt| {
                message.role != Role::Tool
                    || receipt.reading().is_none()
                    || message.capture_id.is_some()
                    || message.extension_receipt.is_some()
                    || !message.text.is_empty()
                    || !message.images.is_empty()
            })
        || message.model_task_receipt.as_ref().is_some_and(|receipt| {
            message.role != Role::Tool
                || !receipt.check()
                || message.capture_id.is_some()
                || message.extension_receipt.is_some()
                || message.event_review_receipt.is_some()
                || !message.text.is_empty()
                || !message.images.is_empty()
                || !message.request_images.is_empty()
                || message.history_start.is_some()
                || !message.record_targets.is_empty()
                || message.editing_capture.is_some()
                || message.editing_extension.is_some()
                || !message.archived_steps.is_empty()
        })
        || message
            .editing_capture
            .as_ref()
            .is_some_and(|id| !valid_id(id))
        || message
            .editing_extension
            .as_ref()
            .is_some_and(|id| !valid_id(id) || message.role != Role::User)
        || message.created_at_ms < 0)
}

fn validate_session(session: &Session) -> Result<(), String> {
    let mut ids = HashSet::new();
    let mut outcome_ids = HashSet::new();
    let mut record_ids = HashSet::new();
    session.workspace.check()?;
    if !valid_id(&session.id)
        || session.title.trim().is_empty()
        || session.title.len() > 512
        || session.created_at_ms < 0
        || session.updated_at_ms < session.created_at_ms
        || session.composer.chars().count() > 8000
        || !valid_images(&session.attachments)
        || session
            .editing_capture
            .as_ref()
            .is_some_and(|id| !valid_id(id))
        || session.editing_extension.as_ref().is_some_and(|id| {
            session.composer.trim().is_empty()
                || !session.pending.iter().any(|action| {
                    &action.id == id && matches!(action.kind, PendingKind::Extension { .. })
                })
        })
        || session.record_actions.len() > MAX_MESSAGES
        || session.record_actions.iter().any(|action| {
            !valid_id(&action.capture_id)
                || !record_ids.insert(&action.capture_id)
                || action.saved_at_ms < 0
                || action.saved_at_ms > session.updated_at_ms
                || action.records.len() > 10
                || (action.status == RecordStatus::Saved && action.records.is_empty())
                || !valid_records(&action.records, action.status != RecordStatus::Discarded)
        })
        || session.messages.len() > MAX_MESSAGES
        || session.history.len() > MAX_MESSAGES
        || session.history.iter().any(|message| !message.is_object())
        || session
            .model_target
            .as_ref()
            .is_some_and(|target| target.is_empty() || target.len() > 2048)
        || session.pending.len() > 8
        || session.action_outcomes.len() > 32
        || session.action_outcomes.iter().any(|outcome| {
            !valid_id(&outcome.proposal_id)
                || !outcome_ids.insert(&outcome.proposal_id)
                || outcome
                    .capture_id
                    .as_ref()
                    .is_some_and(|id| !valid_id(id) || outcome.status != ActionStatus::Confirmed)
        })
        || session.pending.iter().any(|proposal| {
            !valid_id(&proposal.id)
                || !ids.insert(&proposal.id)
                || outcome_ids.contains(&proposal.id)
                || match &proposal.kind {
                    PendingKind::Questions { request, answers } => {
                        AskUser::parse(
                            &request.call_id,
                            &serde_json::json!({"questions": request.questions}),
                            request.blocks.clone(),
                        )
                        .is_err()
                            || request.validate_answers(answers, "staged", false).is_err()
                    }
                    PendingKind::Memory { text, rule } => {
                        text.trim().is_empty()
                            || text.len() > 4000
                            || rule.as_ref().is_some_and(|r| !r.valid())
                    }
                    PendingKind::Capture { text } => text.trim().is_empty() || text.len() > 4_000,
                    PendingKind::Records { proposal } => {
                        crate::features::capture::record_proposal::parse(proposal).is_err()
                    }
                    PendingKind::Extension { proposal } => proposal.check().is_err(),
                }
        })
        || session.messages.iter().any(|message| {
            !valid_message_shape(message)
                || !ids.insert(&message.id)
                || message
                    .history_start
                    .is_some_and(|start| start > session.history.len())
                || message.created_at_ms > session.updated_at_ms
        })
    {
        return Err("Invalid assistant session".into());
    }
    let mut owner = None;
    for m in &session.messages {
        if m.role == Role::User {
            owner = Some(&m.id);
        }
        if m.correction_for.is_some()
            && (m.correction_for.as_ref() != owner || m.history_start.is_some())
        {
            return Err("Invalid assistant correction".into());
        }
    }
    for (id, turn) in &session.prior_attempts {
        let Some(i) = session.messages.iter().position(|m| {
            &m.id == id
                && (m.role == Role::User || (m.role == Role::Tool && m.history_start.is_some()))
        }) else {
            return Err("Invalid archived assistant attempt".into());
        };
        if !turn.first().is_some_and(|m| m["kind"] == "user")
            || attempt_prefix(turn, &session.messages[i + 1..]).len() != turn.len()
        {
            return Err("Invalid archived assistant attempt".into());
        }
        navi_assistant::validate_history(turn)?;
    }
    navi_assistant::validate_history(&session.history)?;
    if let Some(summary) = &session.context_summary {
        navi_assistant::validate_context_summary(summary, &session.history)?;
    }
    Ok(())
}

fn validate_memory(memory: &Memory) -> Result<(), String> {
    if !valid_id(&memory.id)
        || memory
            .rule
            .as_ref()
            .is_some_and(|r| !memory.preference || !r.valid())
        || memory.revision.as_deref().is_some_and(|v| !valid_id(v))
        || memory.text.trim().is_empty()
        || memory.text.len() > 8 * 1024
        || memory
            .thread
            .as_ref()
            .is_some_and(|v| v.is_empty() || v.len() > 256)
        || memory.updated_at_ms < 0
        || memory
            .source_session
            .as_ref()
            .is_some_and(|id| !valid_id(id))
    {
        return Err("Invalid assistant memory".into());
    }
    Ok(())
}

fn encode<T: Serialize>(value: &T, limit: usize) -> Result<String, String> {
    let body = serde_json::to_string(value).map_err(|_| "Invalid assistant record")?;
    if body.len() > limit {
        return Err("Assistant record is too large".into());
    }
    Ok(body)
}

mod normalized;
mod tasks;
mod threads;
pub use normalized::*;
pub use tasks::*;
pub use threads::*;

fn decode_memory(id: String, updated_at_ms: i64, body: String) -> Result<Memory, String> {
    if body.len() > MAX_MEMORY_BYTES {
        return Err("Assistant memory is too large".into());
    }
    let memory: Memory = serde_json::from_str(&body).map_err(|_| "Invalid assistant memory")?;
    validate_memory(&memory)?;
    if memory.id != id || memory.updated_at_ms != updated_at_ms {
        return Err("Inconsistent assistant memory".into());
    }
    Ok(memory)
}

/// Newest first. The bounded record count also protects backup validation.
fn capture_ids(session: &Session) -> HashSet<String> {
    session
        .messages
        .iter()
        .filter_map(|message| message.capture_id.clone())
        .chain(session.editing_capture.clone())
        .collect()
}

pub fn linked_capture_ids(connection: &Connection) -> Result<HashSet<String>, String> {
    linked_capture_ids_indexed(connection)
}

/// Used within the capture business transaction, so a receipt cannot exist
/// without the write it describes. This function never commits independently.
pub fn record_capture_outcome(
    connection: &Connection,
    capture_id: &str,
    records: &[Record],
    status: RecordStatus,
) -> Result<(), String> {
    if !valid_id(capture_id) || !valid_records(records, status != RecordStatus::Discarded) {
        return Err("Invalid capture outcome".into());
    }
    let now = crate::infrastructure::clock::now_ms();
    for id in session_ids_for_capture(connection, capture_id)? {
        save_record_outcome(connection, &id, capture_id, records, status, now)?;
        let artifact_status = match status {
            RecordStatus::Saved => ArtifactStatus::Completed,
            RecordStatus::Discarded => ArtifactStatus::Dismissed,
            RecordStatus::Undone => ArtifactStatus::Undone,
        };
        resolve_artifact(connection, &id, capture_id, artifact_status, now)?;
    }
    Ok(())
}

pub fn delete_session(connection: &Connection, id: &str) -> Result<(), String> {
    normalized::atomic(connection, || {
        let Some(deleted) = session(connection, id)? else {
            return Ok(());
        };
        let thread = thread_for_session(connection, id)?;
        connection
            .execute("DELETE FROM assistant_sessions WHERE id=?1", [id])
            .map_err(|e| e.to_string())?;
        tasks::prune_empty_tasks(connection)?;
        if let Some(thread) = thread.filter(|id| id != MAIN_THREAD_ID) {
            connection
                .execute(
                    "DELETE FROM assistant_threads WHERE id=?1
                 AND NOT EXISTS(SELECT 1 FROM assistant_thread_segments WHERE thread_id=?1)",
                    [&thread],
                )
                .map_err(|e| e.to_string())?;
        }
        let candidates = capture_ids(&deleted);
        if !candidates.is_empty() {
            let remaining = linked_capture_ids(connection)?;
            for id in candidates.difference(&remaining) {
                connection
                    .execute("DELETE FROM capture_drafts WHERE id=?1", [id])
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })
}

/// Only conversation-owned drafts travel with conversations. Unrelated legacy
/// capture drafts remain device-local, including bodies an old app cannot parse.
pub fn prune_unlinked_drafts(connection: &Connection) -> Result<(), String> {
    let linked = linked_capture_ids(connection)?;
    let mut query = connection
        .prepare("SELECT id FROM capture_drafts")
        .map_err(|e| e.to_string())?;
    let ids = query
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    for id in ids {
        if !linked.contains(&id) {
            connection
                .execute("DELETE FROM capture_drafts WHERE id=?1", [id])
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn linked_drafts(connection: &Connection) -> Result<Vec<Draft>, String> {
    let mut drafts = Vec::new();
    for id in linked_capture_ids(connection)? {
        let row: Option<(i64, String)> = connection
            .query_row(
                "SELECT created_at_ms,body FROM capture_drafts WHERE id=?1",
                [&id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((created, body)) = row else {
            continue;
        };
        if body.len() > MAX_SESSION_BYTES {
            return Err("Capture draft is too large".into());
        }
        let draft: Draft = serde_json::from_str(&body).map_err(|_| "Invalid conversation draft")?;
        if draft.id != id
            || draft.created_at_ms != created
            || created < 0
            || !valid_id(&id)
            || draft.input.chars().count() > MAX_INPUT
            || draft.correction.chars().count() > MAX_INPUT
            || draft.question.len() > MAX_TEXT_BYTES
            || draft.model.len() > 2048
            || draft.extension_origin.as_ref().is_some_and(|origin| {
                !origin.check() || !draft.model.is_empty() || draft.legacy_meal.is_some()
            })
            || !valid_images(&draft.attachments)
            || !valid_images(&draft.image_names())
            || !valid_records(&draft.records, false)
            || draft.transcript.len() > MAX_MESSAGES
            || draft.answers.len() > 3
            || draft.evidence.len() > 10
        {
            return Err("Invalid conversation draft".into());
        }
        for turn in &draft.transcript {
            let valid = match turn {
                Turn::Owner { text, images, .. } | Turn::ToolAnswer { text, images, .. } => {
                    text.chars().count() <= MAX_INPUT && valid_images(images)
                }
                Turn::Assistant {
                    reply,
                    records,
                    questions,
                    ..
                } => reply.len() <= MAX_TEXT_BYTES && *records <= 10 && questions.len() <= 3,
                Turn::AskUser { request } => AskUser::parse(
                    &request.call_id,
                    &serde_json::json!({"questions": request.questions}),
                    request.blocks.clone(),
                )
                .is_ok(),
            };
            if !valid {
                return Err("Invalid conversation draft transcript".into());
            }
        }
        if draft.records.iter().any(|record| {
            matches!(record,
            Record::Meal { source_image, .. } if !source_image.valid(draft.sent_images().len()))
        }) {
            return Err("Invalid conversation draft image reference".into());
        }
        drafts.push(draft);
    }
    Ok(drafts)
}

pub fn validate_conversation_drafts(connection: &Connection) -> Result<(), String> {
    threads::validate_thread_inventory(connection)?;
    tasks::validate_task_inventory(connection)?;
    let drafts: HashSet<_> = linked_drafts(connection)?
        .into_iter()
        .map(|draft| draft.id)
        .collect();
    for header in summaries(connection)? {
        let session = session(connection, &header.id)?.ok_or("Missing assistant session")?;
        for id in capture_ids(&session) {
            let completed = session
                .record_actions
                .iter()
                .any(|action| action.capture_id == id);
            if !drafts.contains(&id) && !completed {
                return Err("Conversation draft is missing".into());
            }
            if drafts.contains(&id) && completed {
                return Err("Completed conversation still contains a draft".into());
            }
        }
    }
    Ok(())
}

/// All file references owned by a conversation, including unsent attachments.
pub fn photo_names(connection: &Connection) -> Result<HashSet<String>, String> {
    let mut names = photo_references(connection)?;
    for draft in linked_drafts(connection)? {
        names.extend(draft.image_names());
    }
    Ok(names)
}

/// Rewrite only file references, preserving source-image ordinals and review
/// state. Restoring never sends a model request or approves a draft.
pub fn remap_photos(
    connection: &Connection,
    names: &HashMap<String, String>,
) -> Result<(), String> {
    let remap = |name: &mut String| {
        if let Some(new) = names.get(name) {
            *name = new.clone();
        }
    };
    for header in summaries(connection)? {
        let mut session = session(connection, &header.id)?.ok_or("Missing assistant session")?;
        for name in &mut session.attachments {
            remap(name);
        }
        for message in &mut session.messages {
            for name in message.images.iter_mut().chain(&mut message.request_images) {
                remap(name);
            }
        }
        save_session(connection, &session)?;
    }
    for mut draft in linked_drafts(connection)? {
        if let Some(name) = &mut draft.photo {
            remap(name);
        }
        for name in &mut draft.attachments {
            remap(name);
        }
        for turn in &mut draft.transcript {
            if let Turn::Owner { images, .. } | Turn::ToolAnswer { images, .. } = turn {
                for name in images {
                    remap(name);
                }
            }
        }
        if draft.status == crate::features::capture::model::Status::Analyzing {
            draft.status = crate::features::capture::model::Status::Editing;
        }
        connection
            .execute(
                "UPDATE capture_drafts SET body=?1 WHERE id=?2",
                params![
                    serde_json::to_string(&draft).map_err(|e| e.to_string())?,
                    draft.id
                ],
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Recalled version IDs live with their turns. Removing a thread also
/// removes its usage history, without another index of personal facts.
pub fn memory_usage(connection: &Connection, version: &str) -> Result<(i64, Option<i64>), String> {
    connection
        .query_row(
            "SELECT count(*),max(json_extract(m.body,'$.created_at_ms'))
         FROM assistant_messages m WHERE EXISTS (
            SELECT 1 FROM json_each(m.body,'$.recalled') r WHERE r.value=?1
         )",
            [version],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| "assistant_storage".into())
}

pub fn memories(connection: &Connection) -> Result<Vec<Memory>, String> {
    let mut query = connection
        .prepare("SELECT id, updated_at_ms, body FROM assistant_memories ORDER BY updated_at_ms DESC, id LIMIT ?1")
        .map_err(|e| e.to_string())?;
    let rows = query
        .query_map([MAX_MEMORIES + 1], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .map_err(|e| e.to_string())?;
    let mut memories = Vec::new();
    for row in rows {
        let (id, updated, body) = row.map_err(|e| e.to_string())?;
        memories.push(decode_memory(id, updated, body)?);
        if memories.len() > MAX_MEMORIES as usize {
            return Err("Too many assistant memories".into());
        }
    }
    Ok(memories)
}

/// Called only for owner-confirmed additions or edits, never directly by an
/// LLM tool. A proposal belongs to transient host state until confirmation.
pub fn save_memory(connection: &Connection, memory: &Memory) -> Result<(), String> {
    validate_memory(memory)?;
    let body = encode(memory, MAX_MEMORY_BYTES)?;
    let changed = connection
        .execute(
            "INSERT INTO assistant_memories (id,updated_at_ms,body)
             SELECT ?1,?2,?3 WHERE EXISTS(SELECT 1 FROM assistant_memories WHERE id=?1)
               OR (SELECT COUNT(*) FROM assistant_memories) < ?4
             ON CONFLICT(id) DO UPDATE SET updated_at_ms=excluded.updated_at_ms,body=excluded.body
             WHERE assistant_memories.updated_at_ms<=excluded.updated_at_ms",
            params![memory.id, memory.updated_at_ms, body, MAX_MEMORIES],
        )
        .map_err(|e| e.to_string())?;
    if changed != 1 {
        return Err("Memory changed or the memory limit was reached".into());
    }
    Ok(())
}

pub fn delete_memory(connection: &Connection, id: &str) -> Result<(), String> {
    connection
        .execute("DELETE FROM assistant_memories WHERE id=?1", [id])
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Interrupted work needs an explicit next user message. Loading never
/// re-executes a model request, tool call, or approval.
pub fn recover(connection: &Connection) -> Result<(), String> {
    validate_inventory(connection)?;
    recover_running(connection)
}

/// Validate a source backup completely before its rows replace live data.
pub fn validate(connection: &Connection) -> Result<(), String> {
    let oversized: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM assistant_memories WHERE length(CAST(body AS BLOB)) > ?1)",
            [MAX_MEMORY_BYTES as i64],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    if oversized {
        return Err("Assistant memory is too large".into());
    }
    validate_inventory(connection)?;
    memories(connection)?;
    Ok(())
}

#[cfg(test)]
mod tests;
