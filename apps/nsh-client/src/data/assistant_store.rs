//! Local assistant transcripts and owner-approved memories. They share the
//! application's SQLite transaction and encrypted backup boundary; credentials
//! are never part of these records. Persisted proposals remain unapproved
//! after restart and require a fresh, explicit action from the owner.

use std::collections::{HashMap, HashSet};

use crate::domain::backup_bundle::is_photo_name;
use crate::domain::capture::{AskAnswer, AskUser, Draft, MAX_ATTACHMENTS, MAX_INPUT, Record, Turn};
use crate::domain::meal::Day;

use navi_assistant::{AgentMessage, Content, StopReason};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SCHEMA: &str = "
CREATE TABLE assistant_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    body TEXT NOT NULL
);
CREATE INDEX assistant_sessions_updated ON assistant_sessions(updated_at_ms DESC, id);
CREATE TABLE assistant_memories (
    id TEXT PRIMARY KEY NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    body TEXT NOT NULL
);";

/// Split the legacy chat body once; all active readers and writers use the
/// normalized tables. Foreign-key deletion keeps session children atomic.
pub const NORMALIZED_SCHEMA: &str = "
ALTER TABLE assistant_sessions RENAME TO assistant_sessions_legacy;
DROP INDEX assistant_sessions_updated;
CREATE TABLE assistant_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL,
    title TEXT NOT NULL,
    status TEXT NOT NULL,
    stored_bytes INTEGER NOT NULL CHECK(stored_bytes >= 0)
);
CREATE INDEX assistant_sessions_updated ON assistant_sessions(updated_at_ms DESC, id);
CREATE TABLE assistant_composers (
    session_id TEXT NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    PRIMARY KEY(session_id)
);
CREATE TABLE assistant_runs (
    session_id TEXT NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    PRIMARY KEY(session_id)
);
CREATE TABLE assistant_messages (
    session_id TEXT NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK(position >= 0),
    body TEXT NOT NULL,
    PRIMARY KEY(session_id, position)
);
CREATE TABLE assistant_history (
    session_id TEXT NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK(position >= 0),
    body TEXT NOT NULL,
    PRIMARY KEY(session_id, position)
);
CREATE TABLE assistant_proposals (
    session_id TEXT NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK(position >= 0),
    body TEXT NOT NULL,
    PRIMARY KEY(session_id, position)
);
CREATE TABLE assistant_outcomes (
    session_id TEXT NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK(position >= 0),
    body TEXT NOT NULL,
    PRIMARY KEY(session_id, position)
);
CREATE TABLE assistant_record_actions (
    session_id TEXT NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK(position >= 0),
    body TEXT NOT NULL,
    PRIMARY KEY(session_id, position)
);
CREATE TABLE assistant_prior_attempts (
    session_id TEXT NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    message_id TEXT NOT NULL,
    body TEXT NOT NULL,
    PRIMARY KEY(session_id, message_id)
);
INSERT INTO assistant_sessions
SELECT CASE WHEN json_type(body)='object'
    AND json_extract(body,'$.id')=id
    AND json_extract(body,'$.updated_at_ms')=updated_at_ms
    AND json_type(body,'$.messages')='array'
    AND json_type(body,'$.history')='array'
    AND NOT EXISTS(SELECT 1 FROM json_each(body)
      WHERE key NOT IN ('id','title','created_at_ms','updated_at_ms','messages','history',
       'status','model_target','pending','action_outcomes','composer','attachments',
       'editing_capture','editing_extension','record_actions','prior_attempts','context_summary'))
    AND NOT EXISTS(SELECT 1 FROM json_each(body)
      WHERE key IN ('pending','action_outcomes','record_actions','attachments') AND type<>'array')
    AND NOT EXISTS(SELECT 1 FROM json_each(body)
      WHERE key IN ('prior_attempts') AND type<>'object')
    THEN id ELSE NULL END, updated_at_ms,
    json_extract(body,'$.created_at_ms'),json_extract(body,'$.title'),
    json_extract(body,'$.status'),0 FROM assistant_sessions_legacy;
INSERT INTO assistant_composers SELECT id,json_object(
    'text',COALESCE(json_extract(body,'$.composer'),''),
    'attachments',json(COALESCE(json_extract(body,'$.attachments'),'[]')),
    'editing_capture',json_extract(body,'$.editing_capture'),
    'editing_extension',json_extract(body,'$.editing_extension'))
FROM assistant_sessions_legacy;
INSERT INTO assistant_runs SELECT id,json_object(
    'model_target',json_extract(body,'$.model_target'),
    'context_summary',json(json_extract(body,'$.context_summary')))
FROM assistant_sessions_legacy;
INSERT INTO assistant_messages SELECT s.id,j.key,j.value
FROM assistant_sessions_legacy s,json_each(s.body,'$.messages') j;
INSERT INTO assistant_history SELECT s.id,j.key,j.value
FROM assistant_sessions_legacy s,json_each(s.body,'$.history') j;
INSERT INTO assistant_proposals SELECT s.id,j.key,j.value
FROM assistant_sessions_legacy s,json_each(s.body,'$.pending') j;
INSERT INTO assistant_outcomes SELECT s.id,j.key,j.value
FROM assistant_sessions_legacy s,json_each(s.body,'$.action_outcomes') j;
INSERT INTO assistant_record_actions SELECT s.id,j.key,j.value
FROM assistant_sessions_legacy s,json_each(s.body,'$.record_actions') j;
INSERT INTO assistant_prior_attempts SELECT s.id,j.key,j.value
FROM assistant_sessions_legacy s,json_each(s.body,'$.prior_attempts') j;
UPDATE assistant_sessions SET stored_bytes=length(CAST(id AS BLOB))+length(CAST(title AS BLOB))
+ COALESCE((SELECT SUM(length(CAST(body AS BLOB))) FROM assistant_composers WHERE session_id=assistant_sessions.id),0)
+ COALESCE((SELECT SUM(length(CAST(body AS BLOB))) FROM assistant_runs WHERE session_id=assistant_sessions.id),0)
+ COALESCE((SELECT SUM(length(CAST(body AS BLOB))) FROM assistant_messages WHERE session_id=assistant_sessions.id),0)
+ COALESCE((SELECT SUM(length(CAST(body AS BLOB))) FROM assistant_history WHERE session_id=assistant_sessions.id),0)
+ COALESCE((SELECT SUM(length(CAST(body AS BLOB))) FROM assistant_proposals WHERE session_id=assistant_sessions.id),0)
+ COALESCE((SELECT SUM(length(CAST(body AS BLOB))) FROM assistant_outcomes WHERE session_id=assistant_sessions.id),0)
+ COALESCE((SELECT SUM(length(CAST(body AS BLOB))) FROM assistant_record_actions WHERE session_id=assistant_sessions.id),0)
+ COALESCE((SELECT SUM(length(CAST(body AS BLOB))) FROM assistant_prior_attempts WHERE session_id=assistant_sessions.id),0);
CREATE INDEX assistant_messages_capture ON assistant_messages(json_extract(body,'$.capture_id'));
CREATE INDEX assistant_composers_capture ON assistant_composers(json_extract(body,'$.editing_capture'));
CREATE INDEX assistant_proposals_kind ON assistant_proposals(json_extract(body,'$.kind.kind'));
DROP TABLE assistant_sessions_legacy;
";

pub const TABLES: &[(&str, &str)] = &[
    ("assistant_threads", "id"),
    (
        "assistant_sessions",
        "id, updated_at_ms, created_at_ms, title, status, stored_bytes",
    ),
    ("assistant_thread_segments", "thread_id,session_id,ordinal"),
    ("assistant_composers", "session_id, body"),
    ("assistant_runs", "session_id, body"),
    ("assistant_messages", "session_id, position, body"),
    ("assistant_history", "session_id, position, body"),
    ("assistant_proposals", "session_id, position, body"),
    ("assistant_outcomes", "session_id, position, body"),
    ("assistant_record_actions", "session_id, position, body"),
    ("assistant_prior_attempts", "session_id, message_id, body"),
    ("assistant_memories", "id, updated_at_ms, body"),
    (
        "assistant_tasks",
        "id,thread_id,title,status,created_at_ms,updated_at_ms",
    ),
    ("assistant_turns", "segment_id,id,task_id,created_at_ms"),
    (
        "assistant_run_attempts",
        "id,segment_id,turn_id,message_id,ordinal,status,started_at_ms,finished_at_ms",
    ),
    (
        "assistant_artifacts",
        "id,task_id,run_id,segment_id,message_id,kind,source_id,label,created_at_ms,resolved_status",
    ),
];

const MAX_SESSION_BYTES: usize = 4 * 1024 * 1024;
// Bound the stored UTF-8 payload bytes independently of which session is loaded.
const MAX_SESSION_TOTAL_BYTES: i64 = 256 * 1024 * 1024;
const MAX_MEMORY_BYTES: usize = 16 * 1024;
const MAX_MESSAGES: usize = 2_000;
const MAX_TEXT_BYTES: usize = 64 * 1024;
const MAX_SESSIONS: i64 = 4096;
const MAX_MEMORIES: i64 = 1_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    #[default]
    User,
    Assistant,
    Tool,
}

/// Legacy schema-26 persisted summaries. Kept read-only for backward compatibility;
/// active builds derive `RunStep` directly from native `AgentMessage` history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ArchivedRunStep {
    Thinking(String),
    Tool { name: String, error: Option<String> },
    MoreStepsOmitted,
}

impl From<&ArchivedRunStep> for RunStep {
    fn from(step: &ArchivedRunStep) -> Self {
        match step {
            ArchivedRunStep::Thinking(text) => Self::Thinking(text.clone()),
            ArchivedRunStep::Tool { name, error } => {
                let phase = match error.as_deref() {
                    None => ToolPhase::Completed,
                    Some("tool_no_result") => ToolPhase::NoResult,
                    Some("tool_interrupted") => ToolPhase::Interrupted,
                    Some(_) => ToolPhase::Failed,
                };
                Self::Tool {
                    name: name.clone(),
                    call_id: String::new(),
                    phase,
                    error: error.clone(),
                }
            }
            ArchivedRunStep::MoreStepsOmitted => Self::MoreStepsOmitted,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundOutcome {
    Running,
    ToolUse,
    Stop,
    Length,
    Error,
    Aborted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolPhase {
    Running,
    Completed,
    Failed,
    Interrupted,
    NoResult,
}

/// Small, display-only execution-chain projections derived in memory from native
/// `AgentMessage` history and live events. Never serialized or sent to the model.
#[derive(Debug, Clone, PartialEq)]
pub enum RunStep {
    Outline(Vec<super::assistant::orchestration::Step>),
    Round {
        number: usize,
        outcome: RoundOutcome,
    },
    Thinking(String),
    Tool {
        name: String,
        call_id: String,
        phase: ToolPhase,
        error: Option<String>,
    },
    Reply {
        chars: usize,
    },
    MoreStepsOmitted,
}

const MAX_RUN_STEPS: usize = 32;
const MAX_THINKING_BYTES: usize = 2048;

fn push_step(steps: &mut Vec<RunStep>, step: RunStep) {
    if steps.len() < MAX_RUN_STEPS {
        steps.push(step);
    } else {
        steps[MAX_RUN_STEPS - 1] = RunStep::MoreStepsOmitted;
    }
}

pub(super) fn append_live_preview(
    steps: &mut Vec<RunStep>,
    settled_steps: usize,
    round: usize,
    blocks: &[Content],
    reply_chars: usize,
) {
    steps.truncate(settled_steps);
    push_step(
        steps,
        RunStep::Round {
            number: round,
            outcome: RoundOutcome::Running,
        },
    );
    append_visible_thinking(steps, blocks);
    if reply_chars > 0 {
        push_step(steps, RunStep::Reply { chars: reply_chars });
    }
}

pub(super) fn mark_tool_running(steps: &mut Vec<RunStep>, call_id: &str, tool_name: &str) {
    if !call_id.is_empty()
        && let Some(RunStep::Tool { phase, error, .. }) = steps
            .iter_mut()
            .rev()
            .find(|step| matches!(step, RunStep::Tool { call_id: id, .. } if id == call_id))
    {
        *phase = ToolPhase::Running;
        *error = None;
        return;
    }
    let name = if valid_id(tool_name) {
        tool_name.to_owned()
    } else {
        "unknown_tool".into()
    };
    let safe_id = if call_id.len() <= 256 && !call_id.chars().any(char::is_control) {
        call_id.to_owned()
    } else {
        String::new()
    };
    push_step(
        steps,
        RunStep::Tool {
            name,
            call_id: safe_id,
            phase: ToolPhase::Running,
            error: None,
        },
    );
}

pub(super) fn mark_tool_finished(steps: &mut [RunStep], call_id: &str, is_error: bool) {
    if call_id.is_empty() {
        return;
    }
    if let Some(RunStep::Tool { phase, .. }) = steps
        .iter_mut()
        .rev()
        .find(|step| matches!(step, RunStep::Tool { call_id: id, .. } if id == call_id))
    {
        *phase = if is_error {
            ToolPhase::Failed
        } else {
            ToolPhase::Completed
        };
    }
}

fn append_visible_thinking(steps: &mut Vec<RunStep>, blocks: &[Content]) {
    for block in blocks {
        if let Content::Thinking(block) = block
            && !block.redacted
        {
            let text = &block.thinking;
            let preview = if text.len() <= MAX_THINKING_BYTES {
                text.clone()
            } else {
                let end = text.floor_char_boundary(MAX_THINKING_BYTES - '…'.len_utf8());
                format!("{}…", &text[..end])
            };
            push_step(steps, RunStep::Thinking(preview));
        }
    }
}

// rpi schema diagnostics contain the full supplied arguments. Only a known
// cause crosses into the UI. The original tool result stays in native history.
fn error_code(content: &[Content]) -> &'static str {
    let Some(Content::Text(first)) = content.first() else {
        return "tool_failed";
    };
    if first.text == navi_assistant::INTERRUPTED_TOOL_RESULT {
        return "tool_interrupted";
    }
    if first.text.starts_with("schema error:") {
        return "invalid_tool_arguments";
    }
    match first.text.strip_prefix("tool error: ") {
        Some("capture_invalid_fields") => "capture_invalid_fields",
        Some("capture_invalid_text") => "capture_invalid_text",
        Some("capture_invalid_meal_slot") => "capture_invalid_meal_slot",
        Some("capture_invalid_meal_catalog") => "capture_invalid_meal_catalog",
        Some("capture_invalid_meal_nutrients") => "capture_invalid_meal_nutrients",
        Some("capture_invalid_meal_image") => "capture_invalid_meal_image",
        Some("capture_invalid_meal_empty") => "capture_invalid_meal_empty",
        Some("capture_invalid_meal_too_many_foods") => "capture_invalid_meal_too_many_foods",
        Some("capture_duplicate_records") => "capture_duplicate_records",
        Some("capture_invalid_records") => "capture_invalid_records",
        Some("draft_already_proposed") => "draft_already_proposed",
        Some("draft_images_not_in_request") => "draft_images_not_in_request",
        Some("draft_changed_review_again" | "draft_no_longer_pending" | "draft_not_in_request") => {
            "draft_changed"
        }
        Some("too_many_proposals") => "too_many_proposals",
        Some("search_not_configured") => "search_not_configured",
        Some("invalid_tool_arguments" | "capture_invalid_questions") => "invalid_tool_arguments",
        _ => "tool_failed",
    }
}

fn native_steps(turn: &[Value]) -> Vec<RunStep> {
    let mut steps = Vec::new();
    // Start only at a known native user boundary. Imported display-only chats
    // lack this link and must never borrow details from another turn.
    if !turn.first().is_some_and(|entry| entry["kind"] == "user") {
        return steps;
    }
    let messages: Vec<_> = turn
        .iter()
        .skip(1)
        .take_while(|entry| entry["kind"] != "user")
        .filter_map(|entry| AgentMessage::deserialize(entry).ok())
        .collect();
    // rpi emits an assistant message followed by that message's tool results.
    // Each chunk corresponds to one real model round in the execution chain.
    let mut round = 0usize;
    for batch in messages.chunk_by(|_, next| matches!(next, AgentMessage::ToolResult(_))) {
        let [AgentMessage::Assistant(message), results @ ..] = batch else {
            continue;
        };
        round += 1;
        let outcome = match message.stop_reason {
            StopReason::ToolUse | StopReason::Deferred => RoundOutcome::ToolUse,
            StopReason::Stop => RoundOutcome::Stop,
            StopReason::Length => RoundOutcome::Length,
            StopReason::Error => RoundOutcome::Error,
            StopReason::Aborted => RoundOutcome::Aborted,
            StopReason::Pending => RoundOutcome::Running,
        };
        push_step(
            &mut steps,
            RunStep::Round {
                number: round,
                outcome,
            },
        );
        if matches!(steps.last(), Some(RunStep::MoreStepsOmitted)) {
            return steps;
        }
        for block in &message.content {
            if let Content::ToolCall(call) = block {
                let result = results.iter().find_map(|entry| match entry {
                    AgentMessage::ToolResult(result)
                        if result.tool_call_id == call.id && result.tool_name == call.name =>
                    {
                        Some(result)
                    }
                    _ => None,
                });
                let (phase, error) = match result {
                    None => (ToolPhase::NoResult, Some("tool_no_result")),
                    Some(result) if result.is_error => {
                        let code = error_code(&result.content);
                        let phase = if code == "tool_interrupted" {
                            ToolPhase::Interrupted
                        } else {
                            ToolPhase::Failed
                        };
                        (phase, Some(code))
                    }
                    Some(_) => (ToolPhase::Completed, None),
                };
                if call.name == super::assistant::orchestration::NAME
                    && phase == ToolPhase::Completed
                    && let Ok(items) = super::assistant::orchestration::parse(&call.arguments)
                {
                    push_step(&mut steps, RunStep::Outline(items));
                }
                let name = if valid_id(&call.name) {
                    call.name.clone()
                } else {
                    "unknown_tool".into()
                };
                let call_id = if call.id.len() <= 256 && !call.id.chars().any(char::is_control) {
                    call.id.clone()
                } else {
                    String::new()
                };
                push_step(
                    &mut steps,
                    RunStep::Tool {
                        name,
                        call_id,
                        phase,
                        error: error.map(str::to_owned),
                    },
                );
            } else {
                append_visible_thinking(&mut steps, std::slice::from_ref(block));
            }
            if matches!(steps.last(), Some(RunStep::MoreStepsOmitted)) {
                return steps;
            }
        }
        let reply_chars = Content::text_only(&message.content, "\n")
            .trim()
            .chars()
            .count();
        if reply_chars > 0 {
            push_step(&mut steps, RunStep::Reply { chars: reply_chars });
            if matches!(steps.last(), Some(RunStep::MoreStepsOmitted)) {
                return steps;
            }
        }
    }
    steps
}

fn valid_archived_step(step: &ArchivedRunStep) -> bool {
    match step {
        ArchivedRunStep::Thinking(text) => text.len() <= MAX_THINKING_BYTES,
        ArchivedRunStep::Tool { name, error } => {
            valid_id(name) && error.as_deref().is_none_or(valid_id)
        }
        ArchivedRunStep::MoreStepsOmitted => true,
    }
}

/// Aggregate, content-free counters from one completed run. A tool-only
/// turn has no first text delta, and not every provider reports usage.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunMetrics {
    pub requests: usize,
    pub tokens: Option<u64>,
    pub elapsed_ms: u64,
    pub first_text_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics: Option<RunMetrics>,
    /// In-memory NSH view of the native turn. Never written to SQLite or sent to the model.
    #[serde(skip)]
    pub run_steps: Vec<RunStep>,
    /// Compatibility for development builds which saved display summaries on messages.
    #[serde(default, rename = "run_steps", skip_serializing_if = "Vec::is_empty")]
    pub archived_steps: Vec<ArchivedRunStep>,
    pub id: String,
    pub role: Role,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lens: Option<super::assistant::studio::Lens>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recalled: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_context: Option<super::assistant::context::Selection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_scope: Option<super::assistant::studio::skills::Scope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exhibit: Option<Box<super::assistant::studio::Exhibit>>,
    /// Default for this owner turn, independent of when the message was sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record_day: Option<Day>,
    #[serde(default)]
    pub images: Vec<String>,
    /// Actual image inputs for retry, including context carried from earlier turns.
    #[serde(default)]
    pub request_images: Vec<String>,
    /// Native history length immediately before this submission; retry truncates here.
    #[serde(default)]
    pub history_start: Option<usize>,
    /// Capture proposals/revisions already applied for this submitted owner turn.
    #[serde(default)]
    pub record_targets: Vec<String>,
    #[serde(default)]
    pub capture_id: Option<String>,
    /// The owner-selected revision target for this sent turn, used on retry.
    #[serde(default)]
    pub editing_capture: Option<String>,
    /// Exact proposal selected for this submitted extension-revision turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editing_extension: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension_receipt: Option<crate::domain::extension_proposal::ExtensionReceipt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_review_receipt: Option<crate::domain::event_review::EventReviewReceipt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_task_receipt: Option<crate::domain::extension_model::ModelTaskReceipt>,
    #[serde(default)]
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Idle,
    Running,
    Interrupted,
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub messages: Vec<Message>,
    /// Provider-native history, including tool results. It is never interpreted
    /// as a pending instruction when loading or restoring a session.
    pub history: Vec<Value>,
    /// Retry moves the superseded native suffix here under its display message ID.
    /// Only `history` is ever submitted to the model.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub prior_attempts: HashMap<String, Vec<Value>>,
    /// A model-generated context aid bound to an exact prefix of `history`.
    /// It is never an approved memory, instruction, or action authorization.
    #[serde(default)]
    pub context_summary: Option<navi_assistant::ContextSummary>,
    pub status: Status,
    /// The configured model/protocol fingerprint. Never contains a secret.
    #[serde(default)]
    pub model_target: Option<String>,
    #[serde(default)]
    pub pending: Vec<PendingAction>,
    /// Bounded host-confirmed outcomes sent with a later prompt, so a model
    /// does not mistake a historical tool result for a still-pending proposal.
    #[serde(default)]
    pub action_outcomes: Vec<ActionOutcome>,
    /// Unsent content belongs to this conversation and survives navigation/restart.
    #[serde(default)]
    pub composer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composer_day: Option<Day>,
    #[serde(
        default,
        skip_serializing_if = "super::assistant::studio::Workspace::empty"
    )]
    pub workspace: super::assistant::studio::Workspace,
    #[serde(default)]
    pub attachments: Vec<String>,
    #[serde(default)]
    pub editing_capture: Option<String>,
    /// The extension card targeted by the unsent composer, not a model grant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editing_extension: Option<String>,
    /// Host-written receipts, separate from untrusted model/tool text.
    #[serde(default)]
    pub record_actions: Vec<RecordAction>,
}

impl Session {
    fn load_run_views(&mut self) {
        // Earlier releases recorded the retry marker but put the native
        // boundary only on its owner message. The latest attempt owns that turn.
        let mut owner_start = None;
        for message in &mut self.messages {
            if message.role == Role::User {
                owner_start = message.history_start;
            } else if message.role == Role::Tool
                && message.history_start.is_none()
                && matches!(
                    message.text.as_str(),
                    "Retrying the last message" | "正在重试上一条消息"
                )
            {
                message.history_start = owner_start;
            }
        }
        let mut end = self.history.len();
        for message in self.messages.iter_mut().rev() {
            let turn = message.history_start.and_then(|start| {
                let current = self.history.get(start..end);
                end = start;
                current
            });
            let source = self
                .prior_attempts
                .get(&message.id)
                .map(Vec::as_slice)
                .or(turn);
            message.run_steps = source.map(native_steps).unwrap_or_default();
            if message.run_steps.is_empty() {
                message.run_steps = message.archived_steps.iter().map(RunStep::from).collect();
            } else {
                message.archived_steps.clear();
            }
        }
    }

    pub(super) fn checkpoint(&mut self, history: Vec<Value>, attempt: &str) -> (usize, usize) {
        self.history = history;
        if let Some(message) = self.messages.iter_mut().rev().find(|m| m.id == attempt)
            && let Some(turn) = message
                .history_start
                .and_then(|start| self.history.get(start..))
        {
            message.run_steps = native_steps(turn);
            let rounds = message
                .run_steps
                .iter()
                .filter(|step| matches!(step, RunStep::Round { .. }))
                .count();
            return (message.run_steps.len(), rounds);
        }
        (0, 0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordStatus {
    Saved,
    Discarded,
    Undone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordAction {
    pub capture_id: String,
    pub status: RecordStatus,
    pub records: Vec<Record>,
    pub saved_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionOutcome {
    pub proposal_id: String,
    pub status: ActionStatus,
    pub capture_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionStatus {
    Confirmed,
    Dismissed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingAction {
    pub id: String,
    pub kind: PendingKind,
}

/// A closed set of defaults, not model-generated instructions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MemoryRule {
    ExcludeSpending { term: String },
    Brief,
    Detailed,
}
impl MemoryRule {
    pub fn valid(&self) -> bool {
        match self {
            Self::ExcludeSpending { term } => {
                !term.is_empty()
                    && term.trim() == term
                    && term.chars().count() <= 24
                    && !term.contains([',', '，'])
                    && !term.chars().any(char::is_control)
            }
            Self::Brief | Self::Detailed => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PendingKind {
    Questions {
        request: AskUser,
        #[serde(default)]
        answers: Vec<AskAnswer>,
    },
    Memory {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rule: Option<MemoryRule>,
    },
    /// Legacy text-only proposals remain readable in old chats and backups.
    Capture {
        text: String,
    },
    Records {
        proposal: Value,
    },
    Extension {
        proposal: Box<crate::domain::extension_proposal::ExtensionDraft>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Memory {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<MemoryRule>,
    /// The first version uses the memory ID. Edits invalidate prior retrieval
    /// receipts without retaining a second copy of the old text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    #[serde(default)]
    pub preference: bool,
    pub id: String,
    pub text: String,
    /// Provenance, not a foreign key: deleting a chat does not silently forget
    /// a separately approved fact. The owner can delete memories explicitly.
    pub source_session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<Day>,
    pub updated_at_ms: i64,
}

impl Memory {
    pub fn receipt_id(&self) -> &str {
        self.revision.as_deref().unwrap_or(&self.id)
    }
}

pub(super) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':'))
}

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
            Record::Weight { kg, .. } => crate::domain::weight::valid_kg(*kg),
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
            Record::Note { text, .. } => crate::domain::review::valid_note(text),
            Record::Account {
                account, purpose, ..
            } => account.is_cash() && account.kind() == purpose.kind(),
            Record::Budget { monthly, .. } => {
                monthly.is_none_or(crate::domain::capture::valid_budget)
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
                        crate::domain::record_proposal::parse(proposal).is_err()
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
    for (id, turn) in &session.prior_attempts {
        if !session.messages.iter().any(|m| {
            &m.id == id
                && (m.role == Role::User || (m.role == Role::Tool && m.history_start.is_some()))
        }) || !turn.first().is_some_and(|m| m["kind"] == "user")
            || turn[1..].iter().any(|m| m["kind"] == "user")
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
    let now = super::clock::now_ms();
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
        if draft.status == crate::domain::capture::Status::Analyzing {
            draft.status = crate::domain::capture::Status::Editing;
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
mod tests {
    use super::*;

    fn chat() -> Session {
        Session {
            id: "chat-1".into(),
            title: "Weekly review".into(),
            created_at_ms: 1,
            updated_at_ms: 2,
            messages: vec![Message {
                id: "message-1".into(),
                role: Role::User,
                text: "Review this week".into(),
                ..Message::default()
            }],
            history: vec![
                serde_json::json!({"kind":"user","role":"user","content":"Review this week","timestamp":1}),
            ],
            context_summary: None,
            status: Status::Running,
            model_target: None,
            pending: Vec::new(),
            action_outcomes: Vec::new(),
            ..Session::default()
        }
    }

    #[test]
    fn legacy_session_migrates_atomically_into_split_rows() {
        let mut connection = navi_storage::memory(&[SCHEMA]).unwrap();
        let mut original = chat();
        original.composer = "Unsent draft".into();
        original.attachments = vec!["seed.jpg".into()];
        connection
            .execute(
                "INSERT INTO assistant_sessions VALUES(?1,?2,?3)",
                params![
                    original.id,
                    original.updated_at_ms,
                    serde_json::to_string(&original).unwrap()
                ],
            )
            .unwrap();
        navi_storage::migrate(
            &mut connection,
            &[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA],
        )
        .unwrap();
        let kept = session(&connection, &original.id).unwrap().unwrap();
        assert_eq!(kept, original);
        assert!(
            connection
                .prepare("SELECT body FROM assistant_sessions")
                .is_err()
        );
        validate(&connection).unwrap();
    }

    #[test]
    fn typing_in_a_long_chat_only_writes_the_composer_and_small_header() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let mut original = chat();
        original.status = Status::Idle;
        original.messages = (0..2000)
            .map(|n| Message {
                id: format!("message-{n}"),
                role: Role::User,
                text: "retained content ".repeat(20),
                ..Default::default()
            })
            .collect();
        create_session(&connection, &original).unwrap();
        // The write must not touch, recreate or delete any transcript,
        // provider history, or pending proposal storage.
        for table in [
            "assistant_messages",
            "assistant_history",
            "assistant_runs",
            "assistant_proposals",
            "assistant_outcomes",
            "assistant_record_actions",
            "assistant_prior_attempts",
        ] {
            for action in ["INSERT", "UPDATE", "DELETE"] {
                connection
                    .execute_batch(&format!(
                        "CREATE TRIGGER reject_{table}_{action} BEFORE {action} ON {table}
                     BEGIN SELECT RAISE(ABORT,'unexpected transcript write'); END;"
                    ))
                    .unwrap();
            }
        }
        let mut draft = Composer::from_session(&original);
        for text in ["L", "Lu", "Lunch", "Lunch receipt"] {
            draft.text = text.into();
            save_composer(
                &connection,
                &original.id,
                &original.title,
                original.updated_at_ms,
                &draft,
            )
            .unwrap();
        }
        let kept = session(&connection, &original.id).unwrap().unwrap();
        assert_eq!(kept.messages, original.messages);
        assert_eq!(kept.history, original.history);
        assert_eq!(kept.composer, "Lunch receipt");
        assert_eq!(summaries(&connection).unwrap().len(), 1);
        validate(&connection).unwrap();
    }

    #[test]
    fn metadata_list_does_not_hydrate_inactive_transcripts() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let original = chat();
        create_session(&connection, &original).unwrap();
        let mut inactive = original.clone();
        inactive.id = "inactive-chat".into();
        inactive.status = Status::Idle;
        create_session(&connection, &inactive).unwrap();
        connection
            .execute(
                "UPDATE assistant_messages SET body='{}' WHERE session_id=?1",
                [&inactive.id],
            )
            .unwrap();
        assert_eq!(summaries(&connection).unwrap().len(), 2);
        assert!(session(&connection, &original.id).unwrap().is_some());
        assert!(session(&connection, &inactive.id).is_err());
        assert!(validate(&connection).is_err());
    }

    #[test]
    fn native_turn_views_keep_only_visible_thinking_and_bind_legacy_retries() {
        let mut session = summarized_chat();
        session.messages[0].history_start = Some(0);
        session.messages.push(Message {
            id: "retry".into(),
            role: Role::Tool,
            text: "正在重试上一条消息".into(),
            ..Message::default()
        });
        session.history[1]["content"] = serde_json::json!([
            {"type":"thinking","thinking":"餐食".repeat(800),"thinkingSignature":"opaque"},
            {"type":"thinking","redacted":true,"thinking":"private","thinkingSignature":"encrypted"}
        ]);
        session.load_run_views();
        assert!(session.messages[0].run_steps.is_empty());
        let [
            RunStep::Round {
                number: 1,
                outcome: RoundOutcome::Stop,
            },
            RunStep::Thinking(preview),
        ] = session.messages[1].run_steps.as_slice()
        else {
            panic!(
                "expected one round and one visible thinking block, got {:?}",
                session.messages[1].run_steps
            )
        };
        assert!(preview.len() <= MAX_THINKING_BYTES);
        assert!(
            "餐食"
                .repeat(800)
                .starts_with(preview.strip_suffix('…').unwrap())
        );
    }

    #[test]
    fn invalid_archived_attempts_are_rejected() {
        let mut session = chat();
        session
            .prior_attempts
            .insert("unknown".into(), session.history.clone());
        assert!(validate_session(&session).is_err());
        session.prior_attempts.clear();
        session
            .prior_attempts
            .insert("message-1".into(), vec![session.history[0].clone(); 2]);
        assert!(validate_session(&session).is_err());
    }

    #[test]
    fn restart_keeps_history_and_memory_without_resuming_work() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("assistant.sqlite");
        let first = navi_storage::open(
            &path,
            &[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA],
        )
        .unwrap();
        let chat = chat();
        create_session(&first, &chat).unwrap();
        let fact = Memory {
            rule: None,
            preference: false,
            revision: None,
            id: "memory-1".into(),
            text: "Prefer vegetarian meals".into(),
            thread: None,
            through: None,
            source_session: Some(chat.id.clone()),
            updated_at_ms: 3,
        };
        save_memory(&first, &fact).unwrap();
        drop(first);
        let second = navi_storage::open(
            &path,
            &[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA],
        )
        .unwrap();
        recover(&second).unwrap();
        let resumed = session(&second, &chat.id).unwrap().unwrap();
        assert_eq!(resumed.status, Status::Interrupted);
        assert_eq!(resumed.history, chat.history);
        assert_eq!(resumed.messages, chat.messages);
        assert_eq!(memories(&second).unwrap(), std::slice::from_ref(&fact));
        delete_session(&second, &chat.id).unwrap();
        assert!(save_session(&second, &chat).is_err());
        assert!(session(&second, &chat.id).unwrap().is_none());
        assert_eq!(memories(&second).unwrap(), [fact]);
        delete_memory(&second, "memory-1").unwrap();
        assert!(memories(&second).unwrap().is_empty());
    }

    fn summarized_chat() -> Session {
        let mut chat = chat();
        chat.history.push(serde_json::json!({
            "kind":"assistant","role":"assistant","content":[{"type":"text","text":"Review is ready"}],
            "api":"openai-completions","provider":"navi-owned","model":"fixture",
            "usage":{"input":0,"output":0,"cacheRead":0,"cacheWrite":0,"totalTokens":0,
                "cost":{"input":0.0,"output":0.0,"cacheRead":0.0,"cacheWrite":0.0,"total":0.0}},
            "stopReason":"stop","timestamp":2
        }));
        chat.context_summary = Some(
            navi_assistant::ContextSummary::new(
                &chat.history,
                2,
                "The user requested a weekly review. No memory or record was confirmed.".into(),
            )
            .unwrap(),
        );
        chat
    }

    #[test]
    fn context_summary_survives_restart_without_replacing_history_or_becoming_memory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("assistant.sqlite");
        let first = navi_storage::open(
            &path,
            &[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA],
        )
        .unwrap();
        let mut chat = summarized_chat();
        chat.pending.push(PendingAction {
            id: "unapproved-memory".into(),
            kind: PendingKind::Memory {
                rule: None,
                text: "Prefers vegetarian meals".into(),
            },
        });
        create_session(&first, &chat).unwrap();
        drop(first);
        let second = navi_storage::open(
            &path,
            &[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA],
        )
        .unwrap();
        recover(&second).unwrap();
        let kept = session(&second, &chat.id).unwrap().unwrap();
        assert_eq!(kept.status, Status::Interrupted);
        assert_eq!(kept.context_summary, chat.context_summary);
        assert_eq!(kept.history, chat.history);
        assert_eq!(kept.pending, chat.pending);
        assert!(memories(&second).unwrap().is_empty());
        // A newly submitted turn preserves the verified prefix and its summary.
        let mut continued = kept.clone();
        continued.history.push(serde_json::json!({
            "kind":"user","role":"user","content":"What about last month?","timestamp":3
        }));
        continued.updated_at_ms += 1;
        save_session(&second, &continued).unwrap();
        assert_eq!(session(&second, &chat.id).unwrap().unwrap(), continued);
    }

    #[test]
    fn context_summary_validation_rejects_stale_prefix_bounds_and_malformed_bodies() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let original = summarized_chat();
        create_session(&connection, &original).unwrap();
        let mut changed_prefix = original.clone();
        changed_prefix.history[0]["content"] = serde_json::json!("A different request");
        let mut invalid_boundary = original.clone();
        invalid_boundary
            .context_summary
            .as_mut()
            .unwrap()
            .covered_messages = 1;
        let mut invalid_hash = original.clone();
        invalid_hash.context_summary.as_mut().unwrap().source_hash = "0".repeat(64);
        let mut invalid_text = original.clone();
        invalid_text.context_summary.as_mut().unwrap().text = " ".into();
        let mut oversized_text = original.clone();
        oversized_text.context_summary.as_mut().unwrap().text = "界".repeat(4_001);
        for invalid in [
            changed_prefix,
            invalid_boundary,
            invalid_hash,
            invalid_text,
            oversized_text,
        ] {
            assert!(save_session(&connection, &invalid).is_err());
            assert_eq!(
                session(&connection, &original.id).unwrap().unwrap(),
                original
            );
        }
        let mut malformed = serde_json::to_value(&original).unwrap();
        malformed["context_summary"]["approved"] = serde_json::json!(true);
        write_fixture_unchecked(&connection, &malformed).unwrap();
        assert!(validate(&connection).is_err());
        assert!(recover(&connection).is_err());
    }

    #[test]
    fn older_checkpoints_and_invalid_records_are_rejected() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let mut chat = chat();
        create_session(&connection, &chat).unwrap();
        chat.updated_at_ms = 1;
        chat.messages.clear();
        assert!(save_session(&connection, &chat).is_err());
        assert_eq!(sessions(&connection).unwrap()[0].messages.len(), 1);
        connection
            .execute("UPDATE assistant_runs SET body='{}'", [])
            .unwrap();
        assert!(recover(&connection).is_err());
        assert!(validate(&connection).is_err());
    }

    #[test]
    fn recovery_is_atomic_if_another_session_is_corrupt() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        create_session(&connection, &chat()).unwrap();
        connection
            .execute(
                "INSERT INTO assistant_sessions VALUES('bad',0,0,'Bad','idle',0)",
                [],
            )
            .unwrap();
        assert!(recover(&connection).is_err());
        assert_eq!(
            session(&connection, "chat-1").unwrap().unwrap().status,
            Status::Running
        );
    }

    #[test]
    fn pending_proposals_remain_unapproved_and_invalid_shapes_are_refused() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let mut session = chat();
        session.pending.push(PendingAction {
            id: "proposal-1".into(),
            kind: PendingKind::Memory {
                rule: None,
                text: "Prefers vegetarian meals".into(),
            },
        });
        create_session(&connection, &session).unwrap();
        recover(&connection).unwrap();
        assert_eq!(sessions(&connection).unwrap()[0].pending, session.pending);
        assert!(memories(&connection).unwrap().is_empty());
        session.pending.push(session.pending[0].clone());
        assert!(save_session(&connection, &session).is_err());
        session.pending.pop();
        session.pending[0].kind = PendingKind::Capture { text: " ".into() };
        assert!(save_session(&connection, &session).is_err());
    }

    #[test]
    fn extension_proposals_and_receipts_are_schema_valid_even_without_runtime() {
        use crate::domain::extension_proposal::{ExtensionDraft, ExtensionReceipt};
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let mut original = chat();
        let package = navi_extensions::Package::from_source_json(include_bytes!(
            "../../tests/fixtures/extensions/event-contribution-probe.json"
        ))
        .unwrap();
        original.pending.push(PendingAction {
            id: "extension-proposal".into(),
            kind: PendingKind::Extension {
                proposal: Box::new(ExtensionDraft {
                    summary: "Track check-ins".into(),
                    package,
                }),
            },
        });
        original.messages.push(Message {
            id: "extension-receipt".into(),
            role: Role::Tool,
            created_at_ms: 2,
            extension_receipt: Some(ExtensionReceipt {
                id: "older-extension".into(),
                name: "Older extension".into(),
                version: "1.0.0".into(),
            }),
            ..Default::default()
        });
        create_session(&connection, &original).unwrap();
        recover(&connection).unwrap();
        validate(&connection).unwrap();
        let kept = session(&connection, &original.id).unwrap().unwrap();
        assert_eq!(kept.status, Status::Interrupted);
        assert_eq!(kept.pending, original.pending);
        assert_eq!(
            kept.messages.last().unwrap().extension_receipt,
            original.messages.last().unwrap().extension_receipt
        );
        discard_incompatible_extension_proposals(&connection).unwrap();
        assert_eq!(
            session(&connection, &kept.id).unwrap().unwrap().pending,
            kept.pending
        );
        let mut malformed = serde_json::to_value(&kept).unwrap();
        malformed["pending"][0]["kind"]["proposal"]["package"]["package"] =
            serde_json::json!("Y29ycnVwdCBzaWduZWQgYnl0ZXM=");
        write_fixture_unchecked(&connection, &malformed).unwrap();
        assert!(validate(&connection).is_err());

        let mut obsolete = serde_json::to_value(&kept).unwrap();
        obsolete["pending"][0]["kind"]["proposal"]["package"] = serde_json::json!({
            "format": 2,
            "manifest": {"id":"event-contribution-probe","name":"Event contribution probe","version":"1.0.0","api":"3","slots":[]},
            "script":"",
            "contracts":[]
        });
        let mut signed = serde_json::to_value(&kept.pending[0]).unwrap();
        signed["id"] = serde_json::json!("valid-signed-proposal");
        obsolete["pending"].as_array_mut().unwrap().extend([
            serde_json::json!({"id":"memo","kind":{"kind":"memory","text":"Keep me"}}),
            signed,
        ]);
        obsolete["editing_extension"] = serde_json::json!("extension-proposal");
        obsolete["composer"] = serde_json::json!("Unsent revision text");
        write_fixture_unchecked(&connection, &obsolete).unwrap();
        assert!(validate(&connection).is_err(), "backup gate is strict");
        discard_incompatible_extension_proposals(&connection).unwrap();
        let recovered = session(&connection, &kept.id).unwrap().unwrap();
        assert_eq!(recovered.messages, kept.messages);
        assert_eq!(recovered.pending.len(), 2);
        assert_eq!(recovered.pending[0].id, "memo");
        assert_eq!(recovered.pending[1].id, "valid-signed-proposal");
        assert_eq!(recovered.pending[1].kind, kept.pending[0].kind);
        assert!(recovered.editing_extension.is_none());
        assert_eq!(recovered.composer, "Unsent revision text");
    }

    #[test]
    fn failed_confirmation_rolls_back_memory_and_preserves_proposal() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let mut chat = chat();
        let action = PendingAction {
            id: "proposal-1".into(),
            kind: PendingKind::Memory {
                rule: None,
                text: "Vegetarian".into(),
            },
        };
        chat.pending.push(action);
        create_session(&connection, &chat).unwrap();
        {
            let transaction = connection.unchecked_transaction().unwrap();
            save_memory(
                &transaction,
                &Memory {
                    rule: None,
                    preference: false,
                    revision: None,
                    id: "proposal-1".into(),
                    text: "Vegetarian".into(),
                    thread: None,
                    through: None,
                    source_session: Some(chat.id.clone()),
                    updated_at_ms: 3,
                },
            )
            .unwrap();
            let mut invalid = chat.clone();
            invalid.pending.clear();
            invalid.updated_at_ms = 0;
            assert!(save_session(&transaction, &invalid).is_err());
        }
        assert!(memories(&connection).unwrap().is_empty());
        assert_eq!(sessions(&connection).unwrap(), [chat]);
    }

    #[test]
    fn completed_proposal_outcomes_survive_restart_and_cannot_also_be_pending() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let mut chat = chat();
        chat.action_outcomes.push(ActionOutcome {
            proposal_id: "confirmed-1".into(),
            status: ActionStatus::Confirmed,
            capture_id: Some("capture-1".into()),
        });
        create_session(&connection, &chat).unwrap();
        recover(&connection).unwrap();
        assert_eq!(
            sessions(&connection).unwrap()[0].action_outcomes,
            chat.action_outcomes
        );
        chat.pending.push(PendingAction {
            id: "confirmed-1".into(),
            kind: PendingKind::Capture {
                text: "Lunch 20 CNY".into(),
            },
        });
        assert!(save_session(&connection, &chat).is_err());
    }

    #[test]
    fn aggregate_limit_is_checked_before_loading_or_appending_history() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        create_session(&connection, &chat()).unwrap();
        // Size inspection happens inside SQLite, before Rust allocates or parses
        // these intentionally invalid bodies from an untrusted source database.
        let oversized_segments = MAX_SESSION_TOTAL_BYTES / MAX_SESSION_BYTES as i64 + 1;
        connection
            .execute(
                "WITH RECURSIVE ids(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM ids WHERE i<?1)
             INSERT INTO assistant_sessions SELECT 'oversize-'||i,0,0,'Large','idle',?2 FROM ids",
                params![oversized_segments, MAX_SESSION_BYTES as i64],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO assistant_thread_segments
             SELECT ?1,id,CAST(substr(id,10) AS INTEGER)
             FROM assistant_sessions WHERE id LIKE 'oversize-%'",
                [MAIN_THREAD_ID],
            )
            .unwrap();
        assert_eq!(
            sessions(&connection).unwrap_err(),
            "Assistant conversation storage limit exceeded"
        );
        let mut another = chat();
        another.id = "new-chat".into();
        assert!(create_session(&connection, &another).is_err());
        assert!(session(&connection, &another.id).unwrap().is_none());
        let mut update = chat();
        update.title = "Changed title".into();
        assert!(save_session(&connection, &update).is_err());
        assert_eq!(
            session(&connection, "chat-1").unwrap().unwrap().title,
            "Weekly review"
        );

        // A long inventory of tiny headers must also fail its independent
        // context-count limit before attempting to hydrate invalid bodies.
        connection
            .execute(
                "DELETE FROM assistant_sessions WHERE id LIKE 'oversize-%'",
                [],
            )
            .unwrap();
        connection
            .execute(
                "WITH RECURSIVE ids(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM ids WHERE i<?1)
             INSERT INTO assistant_sessions SELECT 'oversize-'||i,0,0,'Small','idle',0 FROM ids",
                [MAX_SESSIONS],
            )
            .unwrap();
        assert_eq!(
            sessions(&connection).unwrap_err(),
            "Assistant conversation storage limit exceeded"
        );
    }
    #[test]
    fn legacy_sessions_default_composer_images_and_receipts() {
        let mut value = serde_json::to_value(chat()).unwrap();
        for name in [
            "composer",
            "attachments",
            "editing_capture",
            "record_actions",
        ] {
            value.as_object_mut().unwrap().remove(name);
        }
        for name in [
            "images",
            "request_images",
            "history_start",
            "record_targets",
            "capture_id",
            "editing_capture",
            "created_at_ms",
        ] {
            value["messages"][0].as_object_mut().unwrap().remove(name);
        }
        let legacy: Session = serde_json::from_value(value).unwrap();
        validate_session(&legacy).unwrap();
        assert!(legacy.composer.is_empty());
        assert!(legacy.attachments.is_empty());
        assert!(legacy.record_actions.is_empty());
        assert!(legacy.messages[0].images.is_empty());
        assert!(legacy.messages[0].request_images.is_empty());
        assert!(legacy.messages[0].history_start.is_none());
        assert!(legacy.messages[0].record_targets.is_empty());
    }

    #[test]
    fn unsent_content_survives_recovery_and_photo_paths_are_validated() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let mut chat = chat();
        chat.composer = "Tomorrow's lunch".into();
        chat.attachments = vec!["composed.jpg".into()];
        chat.messages[0].images = vec!["sent.jpg".into()];
        chat.messages[0].request_images = vec!["sent.jpg".into(), "carried.jpg".into()];
        create_session(&connection, &chat).unwrap();
        recover(&connection).unwrap();
        let restored = session(&connection, &chat.id).unwrap().unwrap();
        assert_eq!(restored.composer, chat.composer);
        assert_eq!(restored.attachments, chat.attachments);
        assert_eq!(restored.messages, chat.messages);
        chat.messages[0].request_images.push("../secret.jpg".into());
        assert!(save_session(&connection, &chat).is_err());
        chat.messages[0].request_images.pop();
        chat.attachments = vec!["../secret.jpg".into()];
        assert!(save_session(&connection, &chat).is_err());
        chat.attachments = vec!["sent.jpg".into(); 2];
        assert!(save_session(&connection, &chat).is_err());
    }

    #[test]
    fn capture_receipts_commit_with_business_writes_and_terminal_states_are_guarded() {
        let connection = navi_storage::memory(&[
            SCHEMA,
            NORMALIZED_SCHEMA,
            THREAD_SCHEMA,
            TASK_SCHEMA,
            "CREATE TABLE capture_drafts(id TEXT PRIMARY KEY,created_at_ms INTEGER,body TEXT);
             CREATE TABLE records(id TEXT PRIMARY KEY);",
        ])
        .unwrap();
        let mut chat = chat();
        chat.messages[0].capture_id = Some("capture-1".into());
        chat.editing_capture = Some("capture-1".into());
        create_session(&connection, &chat).unwrap();
        // Receipts and Undo must not write existing display or provider
        // history, even within a larger business transaction.
        for table in ["assistant_messages", "assistant_history", "assistant_runs"] {
            for operation in ["INSERT", "UPDATE", "DELETE"] {
                connection
                    .execute_batch(&format!(
                        "CREATE TRIGGER reject_{table}_{operation} BEFORE {operation} ON {table}
                     BEGIN SELECT RAISE(ABORT,'unexpected transcript write'); END;"
                    ))
                    .unwrap();
            }
        }
        let record = Record::Note {
            day: "2026-11-28".parse().unwrap(),
            text: "Lunch".into(),
        };
        {
            let transaction = connection.unchecked_transaction().unwrap();
            transaction
                .execute("INSERT INTO records VALUES('capture-1')", [])
                .unwrap();
            record_capture_outcome(
                &transaction,
                "capture-1",
                std::slice::from_ref(&record),
                RecordStatus::Saved,
            )
            .unwrap();
            assert_eq!(
                session(&transaction, &chat.id)
                    .unwrap()
                    .unwrap()
                    .record_actions
                    .len(),
                1
            );
            // Simulate a later business validation/write failure.
        }
        assert_eq!(session(&connection, &chat.id).unwrap().unwrap(), chat);
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM records", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
        {
            let transaction = connection.unchecked_transaction().unwrap();
            transaction
                .execute("INSERT INTO records VALUES('capture-1')", [])
                .unwrap();
            record_capture_outcome(
                &transaction,
                "capture-1",
                std::slice::from_ref(&record),
                RecordStatus::Saved,
            )
            .unwrap();
            transaction.commit().unwrap();
        }
        record_capture_outcome(
            &connection,
            "capture-1",
            std::slice::from_ref(&record),
            RecordStatus::Saved,
        )
        .unwrap();
        let saved = session(&connection, &chat.id).unwrap().unwrap();
        assert!(saved.editing_capture.is_none());
        assert_eq!(saved.record_actions.len(), 1);
        assert_eq!(
            saved.record_actions[0].records,
            std::slice::from_ref(&record)
        );
        assert!(
            record_capture_outcome(&connection, "capture-1", &[], RecordStatus::Discarded).is_err()
        );
        record_capture_outcome(&connection, "capture-1", &[], RecordStatus::Undone).unwrap();
        let undone = session(&connection, &chat.id).unwrap().unwrap();
        assert_eq!(undone.record_actions[0].status, RecordStatus::Undone);
        assert_eq!(undone.record_actions[0].records, [record]);
        assert!(
            record_capture_outcome(
                &connection,
                "capture-1",
                &undone.record_actions[0].records,
                RecordStatus::Saved
            )
            .is_err()
        );
        for table in ["assistant_messages", "assistant_history", "assistant_runs"] {
            for operation in ["INSERT", "UPDATE", "DELETE"] {
                connection
                    .execute_batch(&format!("DROP TRIGGER reject_{table}_{operation}"))
                    .unwrap();
            }
        }
        delete_session(&connection, &chat.id).unwrap();
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM records", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn deleting_chat_removes_only_unshared_capture_drafts() {
        let connection = navi_storage::memory(&[
            SCHEMA,
            NORMALIZED_SCHEMA,
            THREAD_SCHEMA,
            TASK_SCHEMA,
            "CREATE TABLE capture_drafts(id TEXT PRIMARY KEY,created_at_ms INTEGER,body TEXT);",
        ])
        .unwrap();
        let mut first = chat();
        first.messages[0].capture_id = Some("shared".into());
        first.editing_capture = Some("private".into());
        create_session(&connection, &first).unwrap();
        let mut second = chat();
        second.id = "chat-2".into();
        second.messages[0].capture_id = Some("shared".into());
        create_session(&connection, &second).unwrap();
        connection.execute("INSERT INTO capture_drafts VALUES('shared',0,'{}'),('private',0,'{}'),('unrelated',0,'{}')", []).unwrap();
        delete_session(&connection, &first.id).unwrap();
        assert_eq!(
            connection
                .query_row("SELECT count(*) FROM capture_drafts", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            2
        );
        delete_session(&connection, &second.id).unwrap();
        assert_eq!(
            connection
                .query_row("SELECT id FROM capture_drafts", [], |row| row
                    .get::<_, String>(0))
                .unwrap(),
            "unrelated"
        );
    }

    #[test]
    fn staged_question_answers_are_durable_and_reject_stale_option_ids() {
        let input = serde_json::json!({"questions":[{"id":"q1","text":"Which meal?","reason":"Choose a slot","required":true,
            "options":[{"id":"lunch","label":"Lunch","description":"Midday meal"}]}]});
        let request = AskUser::parse("local-question", &input,
            serde_json::json!([{"type":"tool_use","id":"local-question","name":"ask_user","input":input}])).unwrap();
        let mut chat = chat();
        chat.pending.push(PendingAction {
            id: "question-action".into(),
            kind: PendingKind::Questions {
                request,
                answers: Vec::new(),
            },
        });
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        create_session(&connection, &chat).unwrap();
        let PendingKind::Questions { answers, .. } = &mut chat.pending[0].kind else {
            unreachable!()
        };
        answers.push(AskAnswer {
            question_id: "q1".into(),
            option_id: Some("lunch".into()),
            text: String::new(),
        });
        save_session(&connection, &chat).unwrap();
        recover(&connection).unwrap();
        assert_eq!(
            session(&connection, &chat.id).unwrap().unwrap().pending,
            chat.pending
        );
        let PendingKind::Questions { answers, .. } = &mut chat.pending[0].kind else {
            unreachable!()
        };
        answers[0].option_id = Some("dinner".into());
        assert!(save_session(&connection, &chat).is_err());
    }
    #[test]
    fn incomplete_review_can_be_discarded_without_weakening_saved_receipts() {
        use navi_finance::{currency::Currency, holdings::Kind};
        let incomplete = Record::Trade {
            day: "2026-11-28".parse().unwrap(),
            security: "fund".into(),
            currency: Currency::CNY,
            kind: Kind::Dividend,
            quantity: 0,
            price: 0,
            amount: 10,
            fee: 20,
            cash: None,
        };
        assert!(valid_records(std::slice::from_ref(&incomplete), false));
        assert!(!valid_records(std::slice::from_ref(&incomplete), true));
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let mut chat = chat();
        chat.messages[0].capture_id = Some("incomplete".into());
        create_session(&connection, &chat).unwrap();
        assert!(
            record_capture_outcome(
                &connection,
                "incomplete",
                std::slice::from_ref(&incomplete),
                RecordStatus::Saved
            )
            .is_err()
        );
        record_capture_outcome(
            &connection,
            "incomplete",
            &[incomplete],
            RecordStatus::Discarded,
        )
        .unwrap();
        assert_eq!(
            session(&connection, &chat.id)
                .unwrap()
                .unwrap()
                .record_actions[0]
                .status,
            RecordStatus::Discarded
        );
    }
    #[test]
    fn retry_history_boundary_must_exist_in_the_saved_native_history() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let mut chat = chat();
        chat.messages[0].history_start = Some(chat.history.len());
        create_session(&connection, &chat).unwrap();
        assert_eq!(session(&connection, &chat.id).unwrap().unwrap(), chat);
        for invalid in [chat.history.len() + 1, MAX_MESSAGES + 1] {
            chat.messages[0].history_start = Some(invalid);
            assert!(save_session(&connection, &chat).is_err());
        }
        chat.messages[0].history_start = Some(0);
        save_session(&connection, &chat).unwrap();
    }
    #[test]
    fn applied_record_targets_are_bounded_unique_historical_references() {
        let connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, THREAD_SCHEMA, TASK_SCHEMA]).unwrap();
        let mut chat = chat();
        chat.messages[0].record_targets = vec!["completed-capture".into()];
        create_session(&connection, &chat).unwrap();
        assert_eq!(session(&connection, &chat.id).unwrap().unwrap(), chat);
        // Historical markers do not require a still-live draft or business record.
        assert!(linked_capture_ids(&connection).unwrap().is_empty());
        for invalid in [
            vec!["duplicate".into(); 2],
            vec!["../invalid".into()],
            (0..9).map(|index| format!("capture-{index}")).collect(),
        ] {
            chat.messages[0].record_targets = invalid;
            assert!(save_session(&connection, &chat).is_err());
        }
    }
}
