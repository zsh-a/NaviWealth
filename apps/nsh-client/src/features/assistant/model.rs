//! Conversation state and projections of provider history for the thread.
use crate::features::capture::model::{AskAnswer, AskUser, Record};
use navi_assistant::{AgentMessage, Content, StopReason};
use navi_health::meal::Day;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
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
    Outline(Vec<crate::features::assistant::orchestration::Step>),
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

pub(super) const MAX_RUN_STEPS: usize = 32;
pub(super) const MAX_THINKING_BYTES: usize = 2048;

fn push_step(steps: &mut Vec<RunStep>, step: RunStep) {
    if steps.len() < MAX_RUN_STEPS {
        steps.push(step);
    } else {
        steps[MAX_RUN_STEPS - 1] = RunStep::MoreStepsOmitted;
    }
}

pub(crate) fn append_live_preview(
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

pub(crate) fn mark_tool_running(steps: &mut Vec<RunStep>, call_id: &str, tool_name: &str) {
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

pub(crate) fn mark_tool_finished(steps: &mut [RunStep], call_id: &str, is_error: bool) {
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

/// A native user message after the initial prompt is part of this attempt
/// only when it matches a correction displayed within the same attempt.
pub(super) fn attempt_prefix<'a>(turn: &'a [Value], following: &[Message]) -> &'a [Value] {
    let mut corrections = following
        .iter()
        .take_while(|m| m.role != Role::User && m.history_start.is_none())
        .filter(|m| m.correction_for.is_some());
    for (i, entry) in turn.iter().enumerate().skip(1) {
        if entry["kind"] == "user"
            && !corrections
                .next()
                .is_some_and(|m| entry["content"].as_str() == Some(m.text.as_str()))
        {
            return &turn[..i];
        }
    }
    turn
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
                if call.name == crate::features::assistant::orchestration::NAME
                    && phase == ToolPhase::Completed
                    && let Ok(items) =
                        crate::features::assistant::orchestration::parse(&call.arguments)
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

pub(super) fn valid_archived_step(step: &ArchivedRunStep) -> bool {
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
    /// Display-only correction at its actual delivery boundary. The native
    /// history already contains the injection; only manual retries rebuild it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correction_for: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_note: Option<String>,
    #[serde(default)]
    pub folded: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<crate::features::assistant::studio::Lens>,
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
    pub lens: Option<crate::features::assistant::studio::Lens>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recalled: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_context: Option<crate::features::assistant::context::Selection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_scope: Option<crate::features::assistant::studio::skills::Scope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exhibit: Option<Box<crate::features::assistant::studio::Exhibit>>,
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
    pub extension_receipt:
        Option<crate::features::extensions::extension_proposal::ExtensionReceipt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_review_receipt: Option<crate::features::review::event_review::EventReviewReceipt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_task_receipt: Option<crate::features::extensions::extension_model::ModelTaskReceipt>,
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
        skip_serializing_if = "crate::features::assistant::studio::Workspace::empty"
    )]
    pub workspace: crate::features::assistant::studio::Workspace,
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
    pub(super) fn load_run_views(&mut self) {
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
        for i in (0..self.messages.len()).rev() {
            let (prior, following) = self.messages.split_at_mut(i + 1);
            let message = &mut prior[i];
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
            message.run_steps = source
                .map(|turn| native_steps(attempt_prefix(turn, following)))
                .unwrap_or_default();
            if message.run_steps.is_empty() {
                message.run_steps = message.archived_steps.iter().map(RunStep::from).collect();
            } else {
                message.archived_steps.clear();
            }
        }
    }

    pub(crate) fn checkpoint(&mut self, history: Vec<Value>, attempt: &str) -> (usize, usize) {
        self.history = history;
        if let Some(i) = self.messages.iter().rposition(|m| m.id == attempt)
            && let Some(turn) = self.messages[i]
                .history_start
                .and_then(|start| self.history.get(start..))
        {
            let (prior, following) = self.messages.split_at_mut(i + 1);
            let message = &mut prior[i];
            message.run_steps = native_steps(attempt_prefix(turn, following));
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
        proposal: Box<crate::features::extensions::extension_proposal::ExtensionDraft>,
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

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':'))
}
