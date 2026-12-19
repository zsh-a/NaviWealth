//! Independent task identities, owner turns, attempts and references to the
//! authoritative conversation artifacts. This inventory never grants an action
//! or replays a request.

use super::*;
use normalized::atomic;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStatus {
    Running,
    Succeeded,
    Failed,
    Interrupted,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Running,
    AwaitingInput,
    AwaitingConfirmation,
    Completed,
    Failed,
    Interrupted,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactKind {
    Question,
    MemoryProposal,
    RecordProposal,
    Capture,
    ExtensionProposal,
    ExtensionReceipt,
    EventReviewReceipt,
    ModelTaskReceipt,
    Response,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactStatus {
    Pending,
    Completed,
    Dismissed,
    Undone,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunStart {
    pub task_id: String,
    pub thread_id: String,
    pub segment_id: String,
    pub turn_id: String,
    pub run_id: String,
    pub message_id: String,
    pub title: String,
    pub started_at_ms: i64,
    pub parent_task: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskSummary {
    pub id: String,
    pub thread_id: String,
    pub title: String,
    pub status: TaskStatus,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub turn_count: usize,
    pub attempt_count: usize,
    pub pending_count: usize,
    pub segment_id: String,
    pub message_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskArtifact {
    pub id: String,
    pub task_id: String,
    pub thread_id: String,
    pub segment_id: String,
    pub message_id: String,
    pub source_id: String,
    pub label: String,
    pub kind: ArtifactKind,
    pub status: ArtifactStatus,
    pub created_at_ms: i64,
}

impl RunStatus {
    fn name(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Interrupted => "interrupted",
            Self::Cancelled => "cancelled",
        }
    }
    fn parse(name: &str) -> rusqlite::Result<Self> {
        match name {
            "running" => Ok(Self::Running),
            "succeeded" => Ok(Self::Succeeded),
            "failed" => Ok(Self::Failed),
            "interrupted" => Ok(Self::Interrupted),
            "cancelled" => Ok(Self::Cancelled),
            _ => Err(rusqlite::Error::InvalidQuery),
        }
    }
}

impl ArtifactKind {
    fn name(self) -> &'static str {
        match self {
            Self::Question => "question",
            Self::MemoryProposal => "memory_proposal",
            Self::RecordProposal => "record_proposal",
            Self::Capture => "capture",
            Self::ExtensionProposal => "extension_proposal",
            Self::ExtensionReceipt => "extension_receipt",
            Self::EventReviewReceipt => "event_review_receipt",
            Self::ModelTaskReceipt => "model_task_receipt",
            Self::Response => "response",
        }
    }
    fn parse(name: &str) -> rusqlite::Result<Self> {
        match name {
            "question" => Ok(Self::Question),
            "memory_proposal" => Ok(Self::MemoryProposal),
            "record_proposal" => Ok(Self::RecordProposal),
            "capture" => Ok(Self::Capture),
            "extension_proposal" => Ok(Self::ExtensionProposal),
            "extension_receipt" => Ok(Self::ExtensionReceipt),
            "event_review_receipt" => Ok(Self::EventReviewReceipt),
            "model_task_receipt" => Ok(Self::ModelTaskReceipt),
            "response" => Ok(Self::Response),
            _ => Err(rusqlite::Error::InvalidQuery),
        }
    }
    fn proposal_kinds(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Question => Some(("questions", "questions")),
            Self::MemoryProposal => Some(("memory", "memory")),
            Self::RecordProposal => Some(("records", "capture")),
            Self::ExtensionProposal => Some(("extension", "extension")),
            _ => None,
        }
    }
    fn receipt_path(self) -> Option<&'static str> {
        match self {
            Self::ExtensionReceipt => Some("$.extension_receipt"),
            Self::EventReviewReceipt => Some("$.event_review_receipt"),
            Self::ModelTaskReceipt => Some("$.model_task_receipt"),
            _ => None,
        }
    }
}

impl ArtifactStatus {
    fn name(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Completed => "completed",
            Self::Dismissed => "dismissed",
            Self::Undone => "undone",
            Self::Unavailable => "unavailable",
        }
    }
    fn parse(name: &str) -> rusqlite::Result<Self> {
        match name {
            "pending" => Ok(Self::Pending),
            "completed" => Ok(Self::Completed),
            "dismissed" => Ok(Self::Dismissed),
            "undone" => Ok(Self::Undone),
            "unavailable" => Ok(Self::Unavailable),
            _ => Err(rusqlite::Error::InvalidQuery),
        }
    }
}

fn bounded_label(label: &str, fallback: &str) -> String {
    let label = label.trim();
    let label = if label.is_empty() { fallback } else { label };
    label.chars().take(160).collect()
}

pub fn task_for_turn(
    connection: &Connection,
    segment: &str,
    turn: &str,
) -> Result<Option<String>, String> {
    connection
        .query_row(
            "SELECT task_id FROM assistant_turns WHERE segment_id=?1 AND id=?2",
            params![segment, turn],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())
}

fn message_role(
    connection: &Connection,
    segment: &str,
    message: &str,
) -> Result<Option<String>, String> {
    connection.query_row(
        "SELECT json_extract(body,'$.role') FROM assistant_messages WHERE session_id=?1 AND json_extract(body,'$.id')=?2",
        params![segment,message],|r|r.get(0)
    ).optional().map_err(|e|e.to_string())
}

/// Begin a distinct attempt on a real owner turn. Retrying keeps its task and
/// turn identity; explicit clarification/correction may attach a new turn to
/// a task only inside the same logical thread. Enclose this in the caller's
/// session-write transaction.
pub fn start_run(connection: &Connection, start: &RunStart) -> Result<String, String> {
    if !valid_id(&start.task_id)
        || !valid_id(&start.segment_id)
        || !valid_id(&start.turn_id)
        || !valid_id(&start.run_id)
        || !valid_id(&start.message_id)
        || start.started_at_ms < 0
    {
        return Err("Invalid assistant attempt".into());
    }
    atomic(connection, || {
        if thread_for_session(connection, &start.segment_id)?.as_deref()
            != Some(start.thread_id.as_str())
            || message_role(connection, &start.segment_id, &start.turn_id)?.as_deref()
                != Some("user")
            || message_role(connection, &start.segment_id, &start.message_id)?.is_none()
        {
            return Err("Assistant attempt has no owning turn".into());
        }
        let existing = task_for_turn(connection, &start.segment_id, &start.turn_id)?;
        let task = if let Some(task) = existing {
            if start.parent_task.as_ref().is_some_and(|id| id != &task) {
                return Err("Assistant turn already belongs to another task".into());
            }
            task
        } else if let Some(task) = &start.parent_task {
            let owner: Option<String> = connection
                .query_row(
                    "SELECT thread_id FROM assistant_tasks WHERE id=?1",
                    [task],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;
            if owner.as_deref() != Some(start.thread_id.as_str()) {
                return Err("Assistant task belongs to another thread".into());
            }
            connection
                .execute(
                    "INSERT INTO assistant_turns VALUES(?1,?2,?3,?4)",
                    params![start.segment_id, start.turn_id, task, start.started_at_ms],
                )
                .map_err(|e| e.to_string())?;
            task.clone()
        } else {
            let task = start.task_id.clone();
            let title = bounded_label(&start.title, "Task");
            connection
                .execute(
                    "INSERT INTO assistant_tasks VALUES(?1,?2,?3,'running',?4,?4)",
                    params![task, start.thread_id, title, start.started_at_ms],
                )
                .map_err(|e| e.to_string())?;
            connection
                .execute(
                    "INSERT INTO assistant_turns VALUES(?1,?2,?3,?4)",
                    params![start.segment_id, start.turn_id, task, start.started_at_ms],
                )
                .map_err(|e| e.to_string())?;
            task
        };
        let running:bool=connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM assistant_run_attempts r JOIN assistant_turns u
             ON u.segment_id=r.segment_id AND u.id=r.turn_id WHERE u.task_id=?1 AND r.status='running')",
            [&task],|r|r.get(0)).map_err(|e|e.to_string())?;
        if running {
            return Err("Assistant task is already running".into());
        }
        let ordinal: i64 = connection.query_row(
            "SELECT COALESCE(MAX(r.ordinal),-1)+1 FROM assistant_run_attempts r JOIN assistant_turns u
             ON u.segment_id=r.segment_id AND u.id=r.turn_id WHERE u.task_id=?1",
            [&task],|r|r.get(0)).map_err(|e|e.to_string())?;
        connection
            .execute(
                "INSERT INTO assistant_run_attempts VALUES(?1,?2,?3,?4,?5,'running',?6,NULL)",
                params![
                    start.run_id,
                    start.segment_id,
                    start.turn_id,
                    start.message_id,
                    ordinal,
                    start.started_at_ms
                ],
            )
            .map_err(|e| e.to_string())?;
        connection.execute("UPDATE assistant_tasks SET status='running',updated_at_ms=MAX(updated_at_ms,?2) WHERE id=?1",
            params![task,start.started_at_ms]).map_err(|e|e.to_string())?;
        Ok(task)
    })
}

pub fn finish_run(
    connection: &Connection,
    run_id: &str,
    status: RunStatus,
    now: i64,
) -> Result<(), String> {
    if status == RunStatus::Running {
        return Err("Assistant attempt must finish with a terminal status".into());
    }
    atomic(connection, || {
        let (task, previous, started): (String, String, i64) = connection
            .query_row(
                "SELECT u.task_id,r.status,r.started_at_ms FROM assistant_run_attempts r
             JOIN assistant_turns u ON u.segment_id=r.segment_id AND u.id=r.turn_id WHERE r.id=?1",
                [run_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| e.to_string())?;
        let previous = RunStatus::parse(&previous).map_err(|e| e.to_string())?;
        if previous != RunStatus::Running {
            return if previous == status {
                Ok(())
            } else {
                Err("Assistant attempt is already finished".into())
            };
        }
        if now < started {
            return Err("Invalid assistant attempt end time".into());
        }
        connection
            .execute(
                "UPDATE assistant_run_attempts SET status=?2,finished_at_ms=?3 WHERE id=?1",
                params![run_id, status.name(), now],
            )
            .map_err(|e| e.to_string())?;
        connection.execute("UPDATE assistant_tasks SET status=?2,updated_at_ms=MAX(updated_at_ms,?3) WHERE id=?1",
            params![task,status.name(),now]).map_err(|e|e.to_string())?;
        Ok(())
    })
}

fn source_message(
    connection: &Connection,
    segment: &str,
    kind: ArtifactKind,
    source: &str,
) -> Result<Option<String>, String> {
    if kind.proposal_kinds().is_some() {
        return Ok(None);
    }
    let result = if kind == ArtifactKind::Capture {
        connection
            .query_row(
                "SELECT json_extract(body,'$.id') FROM assistant_messages WHERE session_id=?1
          AND json_extract(body,'$.capture_id')=?2 ORDER BY position DESC LIMIT 1",
                params![segment, source],
                |r| r.get(0),
            )
            .optional()
    } else if let Some(path) = kind.receipt_path() {
        connection
            .query_row(
                "SELECT json_extract(body,'$.id') FROM assistant_messages WHERE session_id=?1
          AND json_extract(body,'$.id')=?2 AND json_extract(body,?3) IS NOT NULL",
                params![segment, source, path],
                |r| r.get(0),
            )
            .optional()
    } else {
        connection
            .query_row(
                "SELECT json_extract(body,'$.id') FROM assistant_messages WHERE session_id=?1
          AND json_extract(body,'$.id')=?2 AND (json_extract(body,'$.role')='assistant'
                 OR json_type(body,'$.exhibit')='object')
          AND (trim(json_extract(body,'$.text'))<>'' OR json_array_length(body,'$.images')>0)",
                params![segment, source],
                |r| r.get(0),
            )
            .optional()
    };
    result.map_err(|e| e.to_string())
}

fn pending_proposal(
    connection: &Connection,
    segment: &str,
    kind: ArtifactKind,
    source: &str,
) -> Result<bool, String> {
    let Some((first, second)) = kind.proposal_kinds() else {
        return Ok(false);
    };
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM assistant_proposals WHERE session_id=?1
       AND json_extract(body,'$.id')=?2 AND json_extract(body,'$.kind.kind') IN (?3,?4))",
            params![segment, source, first, second],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())
}

fn artifact_id(task: &str, segment: &str, kind: ArtifactKind, source: &str) -> String {
    format!(
        "artifact:{}:{task}:{}:{segment}:{}:{source}",
        task.len(),
        segment.len(),
        kind.name()
    )
}

/// Register a source reference on a currently running attempt. Shared source
/// references may belong to different tasks, but re-registration within one
/// task is idempotent and never copies the source's records or approvals.
pub fn register_artifact(
    connection: &Connection,
    run_id: &str,
    kind: ArtifactKind,
    source_id: &str,
    label: &str,
    now: i64,
) -> Result<(), String> {
    register(connection, run_id, kind, source_id, label, now, true)
}

fn register(
    connection: &Connection,
    run_id: &str,
    kind: ArtifactKind,
    source_id: &str,
    label: &str,
    now: i64,
    require_running: bool,
) -> Result<(), String> {
    if !valid_id(source_id) || now < 0 {
        return Err("Invalid assistant artifact".into());
    }
    atomic(connection, || {
        let (task,segment,activity,started):(String,String,String,i64)=connection.query_row(
            "SELECT u.task_id,r.segment_id,r.message_id,r.started_at_ms FROM assistant_run_attempts r
             JOIN assistant_turns u ON u.segment_id=r.segment_id AND u.id=r.turn_id
             WHERE r.id=?1 AND (NOT ?2 OR r.status='running')",
            params![run_id,require_running],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|e|e.to_string())?;
        if now < started {
            return Err("Invalid assistant artifact time".into());
        }
        let source_message = source_message(connection, &segment, kind, source_id)?;
        if kind.proposal_kinds().is_some() {
            if !pending_proposal(connection, &segment, kind, source_id)? {
                return Err("Assistant artifact proposal is missing".into());
            }
        } else if source_message.is_none() {
            return Err("Assistant artifact source message is missing".into());
        }
        let identity = artifact_id(&task, &segment, kind, source_id);
        connection
            .execute(
                "INSERT INTO assistant_artifacts VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,NULL)
             ON CONFLICT(task_id,segment_id,kind,source_id) DO NOTHING",
                params![
                    identity,
                    task,
                    run_id,
                    segment,
                    source_message.unwrap_or(activity),
                    kind.name(),
                    source_id,
                    bounded_label(label, "Task result"),
                    now
                ],
            )
            .map_err(|e| e.to_string())?;
        connection
            .execute(
                "UPDATE assistant_tasks SET updated_at_ms=MAX(updated_at_ms,?2) WHERE id=?1",
                params![task, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

/// A reviewed proposal can gain a real host receipt after its model run
/// finished. Attach the receipt to each real task that references the source.
pub fn register_followup_artifact(
    connection: &Connection,
    segment_id: &str,
    prior_source_id: &str,
    kind: ArtifactKind,
    new_source_id: &str,
    label: &str,
    now: i64,
) -> Result<(), String> {
    atomic(connection, || {
        let mut q=connection.prepare(
            "SELECT DISTINCT run_id FROM assistant_artifacts WHERE segment_id=?1 AND source_id=?2"
        ).map_err(|e|e.to_string())?;
        let runs = q
            .query_map(params![segment_id, prior_source_id], |r| {
                r.get::<_, String>(0)
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        drop(q);
        for run_id in runs {
            register(connection, &run_id, kind, new_source_id, label, now, false)?;
        }
        Ok(())
    })
}

pub fn task_for_artifact(
    connection: &Connection,
    segment_id: &str,
    source_id: &str,
) -> Result<Option<String>, String> {
    connection
        .query_row(
            "SELECT a.task_id FROM assistant_artifacts a JOIN assistant_tasks t ON t.id=a.task_id
         WHERE a.segment_id=?1 AND a.source_id=?2 ORDER BY t.created_at_ms DESC,t.id DESC LIMIT 1",
            params![segment_id, source_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())
}

/// Keep terminal proposal metadata after bounded outcomes are removed.
/// Capture state always follows the actual draft or saved/undone receipt.
pub fn resolve_artifact(
    connection: &Connection,
    segment_id: &str,
    source_id: &str,
    status: ArtifactStatus,
    now: i64,
) -> Result<(), String> {
    if now < 0 {
        return Err("Invalid assistant artifact resolution".into());
    }
    atomic(connection, || {
        if status != ArtifactStatus::Pending {
            connection.execute("UPDATE assistant_artifacts SET resolved_status=?3
            WHERE segment_id=?1 AND source_id=?2 AND kind IN ('question','memory_proposal','record_proposal','extension_proposal')",
            params![segment_id,source_id,status.name()]).map_err(|e|e.to_string())?;
        }
        touch_artifact_tasks(connection, segment_id, source_id, now)
    })
}

pub(crate) fn touch_artifact_tasks(
    connection: &Connection,
    segment_id: &str,
    source_id: &str,
    now: i64,
) -> Result<(), String> {
    connection
        .execute(
            "UPDATE assistant_tasks SET updated_at_ms=MAX(updated_at_ms,?3)
             WHERE id IN(SELECT task_id FROM assistant_artifacts WHERE segment_id=?1 AND source_id=?2)",
            params![segment_id, source_id, now],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn artifact_status(
    connection: &Connection,
    segment: &str,
    kind: ArtifactKind,
    source: &str,
    resolved: Option<&str>,
) -> Result<ArtifactStatus, String> {
    if kind == ArtifactKind::Response {
        let status = connection
            .query_row(
                "SELECT status FROM assistant_edit_receipts WHERE segment_id=?1 AND message_id=?2",
                params![segment, source],
                |r| ArtifactStatus::parse(&r.get::<_, String>(0)?),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(status) = status {
            return Ok(status);
        }
    }
    if kind == ArtifactKind::Capture {
        let draft: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM capture_drafts WHERE id=?1)",
                [source],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if draft {
            return Ok(ArtifactStatus::Pending);
        }
        let receipt: Option<String> = connection
            .query_row(
                "SELECT json_extract(body,'$.status') FROM assistant_record_actions
            WHERE session_id=?1 AND json_extract(body,'$.capture_id')=?2",
                params![segment, source],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        return Ok(match receipt.as_deref() {
            Some("saved") => ArtifactStatus::Completed,
            Some("discarded") => ArtifactStatus::Dismissed,
            Some("undone") => ArtifactStatus::Undone,
            _ => ArtifactStatus::Unavailable,
        });
    }
    if kind.proposal_kinds().is_some() {
        if pending_proposal(connection, segment, kind, source)? {
            return Ok(ArtifactStatus::Pending);
        }
        let outcome: Option<String> = connection
            .query_row(
                "SELECT json_extract(body,'$.status') FROM assistant_outcomes
            WHERE session_id=?1 AND json_extract(body,'$.proposal_id')=?2",
                params![segment, source],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        return match outcome.as_deref() {
            Some("confirmed") => Ok(ArtifactStatus::Completed),
            Some("dismissed") => Ok(ArtifactStatus::Dismissed),
            _ => resolved
                .map(ArtifactStatus::parse)
                .transpose()
                .map(|s| s.unwrap_or(ArtifactStatus::Unavailable))
                .map_err(|e| e.to_string()),
        };
    }
    Ok(
        if source_message(connection, segment, kind, source)?.is_some() {
            ArtifactStatus::Completed
        } else {
            ArtifactStatus::Unavailable
        },
    )
}

pub fn artifacts_for_task(
    connection: &Connection,
    task_id: &str,
) -> Result<Vec<TaskArtifact>, String> {
    let mut query=connection.prepare("SELECT a.id,t.thread_id,a.segment_id,a.message_id,a.kind,a.source_id,a.label,a.created_at_ms,a.resolved_status
        FROM assistant_artifacts a JOIN assistant_tasks t ON t.id=a.task_id WHERE a.task_id=?1 ORDER BY a.created_at_ms,a.id")
        .map_err(|e|e.to_string())?;
    query
        .query_map([task_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                ArtifactKind::parse(&row.get::<_, String>(4)?)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, i64>(7)?,
                row.get::<_, Option<String>>(8)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .map(|row| {
            let (
                id,
                thread_id,
                segment_id,
                message_id,
                kind,
                source_id,
                label,
                created_at_ms,
                resolved,
            ) = row.map_err(|e| e.to_string())?;
            let status = artifact_status(
                connection,
                &segment_id,
                kind,
                &source_id,
                resolved.as_deref(),
            )?;
            Ok(TaskArtifact {
                id,
                task_id: task_id.into(),
                thread_id,
                segment_id,
                message_id,
                source_id,
                label,
                kind,
                status,
                created_at_ms,
            })
        })
        .collect()
}

#[cfg(test)]
pub fn list_tasks(
    connection: &Connection,
    thread_id: Option<&str>,
    limit: usize,
) -> Result<Vec<TaskSummary>, String> {
    list_tasks_page(connection, thread_id, 0, limit)
}

pub fn list_tasks_page(
    connection: &Connection,
    thread_id: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<Vec<TaskSummary>, String> {
    let offset = i64::try_from(offset).map_err(|_| "Invalid assistant task page")?;
    let scope = if thread_id.is_some() {
        "t.thread_id=?1"
    } else {
        "?1 IS NULL"
    };
    let sql=format!("WITH selected AS (
        SELECT t.* FROM assistant_tasks t WHERE {scope}
        ORDER BY t.updated_at_ms DESC,t.id DESC LIMIT ?2 OFFSET ?3
    ), pending AS (
        SELECT a.task_id,COUNT(*) AS count,MAX(a.kind='question') AS question
        FROM assistant_artifacts a JOIN selected t ON t.id=a.task_id
        WHERE (a.kind='capture' AND EXISTS(SELECT 1 FROM capture_drafts d WHERE d.id=a.source_id))
          OR (a.kind='response' AND EXISTS(SELECT 1 FROM assistant_edit_receipts e
              WHERE e.segment_id=a.segment_id AND e.message_id=a.source_id AND e.status='pending'))
          OR (a.kind IN ('question','memory_proposal','record_proposal','extension_proposal')
              AND EXISTS(SELECT 1 FROM assistant_proposals p WHERE p.session_id=a.segment_id
              AND json_extract(p.body,'$.id')=a.source_id
              AND ((a.kind='question' AND json_extract(p.body,'$.kind.kind')='questions')
                OR (a.kind='memory_proposal' AND json_extract(p.body,'$.kind.kind')='memory')
                OR (a.kind='record_proposal' AND json_extract(p.body,'$.kind.kind') IN ('records','capture'))
                OR (a.kind='extension_proposal' AND json_extract(p.body,'$.kind.kind')='extension'))))
        GROUP BY a.task_id
    ) SELECT t.id,t.thread_id,t.title,t.status,t.created_at_ms,t.updated_at_ms,
        (SELECT COUNT(*) FROM assistant_turns u WHERE u.task_id=t.id),
        (SELECT COUNT(*) FROM assistant_run_attempts r JOIN assistant_turns u ON u.segment_id=r.segment_id AND u.id=r.turn_id WHERE u.task_id=t.id),
        (SELECT r.segment_id FROM assistant_run_attempts r JOIN assistant_turns u ON u.segment_id=r.segment_id AND u.id=r.turn_id WHERE u.task_id=t.id ORDER BY r.ordinal DESC LIMIT 1),
        (SELECT r.message_id FROM assistant_run_attempts r JOIN assistant_turns u ON u.segment_id=r.segment_id AND u.id=r.turn_id WHERE u.task_id=t.id ORDER BY r.ordinal DESC LIMIT 1),
        COALESCE(p.count,0),COALESCE(p.question,0)
        FROM selected t LEFT JOIN pending p ON p.task_id=t.id ORDER BY t.updated_at_ms DESC,t.id DESC");
    let mut query = connection.prepare(&sql).map_err(|e| e.to_string())?;
    query
        .query_map(params![thread_id, limit.min(100) as i64, offset], |r| {
            let run = RunStatus::parse(&r.get::<_, String>(3)?)?;
            let pending_count =
                usize::try_from(r.get::<_, i64>(10)?).map_err(|_| rusqlite::Error::InvalidQuery)?;
            let status = match run {
                RunStatus::Running => TaskStatus::Running,
                RunStatus::Succeeded if r.get::<_, bool>(11)? => TaskStatus::AwaitingInput,
                RunStatus::Succeeded if pending_count > 0 => TaskStatus::AwaitingConfirmation,
                RunStatus::Succeeded => TaskStatus::Completed,
                RunStatus::Failed => TaskStatus::Failed,
                RunStatus::Interrupted => TaskStatus::Interrupted,
                RunStatus::Cancelled => TaskStatus::Cancelled,
            };
            Ok(TaskSummary {
                id: r.get(0)?,
                thread_id: r.get(1)?,
                title: r.get(2)?,
                status,
                created_at_ms: r.get(4)?,
                updated_at_ms: r.get(5)?,
                turn_count: usize::try_from(r.get::<_, i64>(6)?)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
                attempt_count: usize::try_from(r.get::<_, i64>(7)?)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
                pending_count,
                segment_id: r.get(8)?,
                message_id: r.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

pub(super) fn recover_tasks(connection: &Connection, now: i64) -> Result<(), String> {
    atomic(connection, || {
        connection.execute("UPDATE assistant_tasks SET status='interrupted',updated_at_ms=MAX(updated_at_ms,?1) WHERE status='running'",[now]).map_err(|e|e.to_string())?;
        connection.execute("UPDATE assistant_run_attempts SET status='interrupted',finished_at_ms=MAX(started_at_ms,?1) WHERE status='running'",[now])
            .map_err(|e|e.to_string())?;
        Ok(())
    })
}

/// Deleting a physical context is an internal operation. Logical task rows
/// survive if another turn in the same topic still owns them.
pub(super) fn prune_empty_tasks(connection: &Connection) -> Result<(), String> {
    connection.execute(
        "DELETE FROM assistant_tasks WHERE NOT EXISTS(SELECT 1 FROM assistant_turns u WHERE u.task_id=assistant_tasks.id)",
        [],
    ).map_err(|e|e.to_string())?;
    connection
        .execute(
            "UPDATE assistant_tasks SET status=(SELECT r.status FROM assistant_run_attempts r
         JOIN assistant_turns u ON u.segment_id=r.segment_id AND u.id=r.turn_id
         WHERE u.task_id=assistant_tasks.id ORDER BY r.ordinal DESC LIMIT 1)",
            [],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn valid_metadata_id(id: &str, limit: usize) -> bool {
    !id.is_empty()
        && id.len() <= limit
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':'))
}

/// Backup validation checks actual membership and exact source rows, not
/// merely the presence of expected SQL column names. Raw historical/fixture
/// sessions may have no indexed task, but every indexed task must be valid.
pub(super) fn validate_task_inventory(connection: &Connection) -> Result<(), String> {
    let malformed:bool=connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM assistant_tasks t
           LEFT JOIN assistant_threads h ON h.id=t.thread_id
           WHERE h.id IS NULL OR t.status NOT IN ('running','succeeded','failed','interrupted','cancelled')
              OR typeof(t.created_at_ms)<>'integer' OR t.created_at_ms<0
              OR typeof(t.updated_at_ms)<>'integer' OR t.updated_at_ms<t.created_at_ms
              OR t.status IS NOT (SELECT r.status FROM assistant_run_attempts r
                 JOIN assistant_turns u ON u.segment_id=r.segment_id AND u.id=r.turn_id
                 WHERE u.task_id=t.id ORDER BY r.ordinal DESC LIMIT 1))
         OR EXISTS(SELECT 1 FROM assistant_turns u
           LEFT JOIN assistant_tasks t ON t.id=u.task_id
           LEFT JOIN assistant_thread_segments m ON m.session_id=u.segment_id
           WHERE t.id IS NULL OR m.thread_id IS NOT t.thread_id
              OR typeof(u.created_at_ms)<>'integer' OR u.created_at_ms<0
              OR NOT EXISTS(SELECT 1 FROM assistant_messages a WHERE a.session_id=u.segment_id
                 AND json_extract(a.body,'$.id')=+u.id AND json_extract(a.body,'$.role')='user')
              OR NOT EXISTS(SELECT 1 FROM assistant_run_attempts r WHERE r.segment_id=u.segment_id AND r.turn_id=u.id))
         OR EXISTS(SELECT 1 FROM assistant_run_attempts r
           LEFT JOIN assistant_turns u ON u.segment_id=r.segment_id AND u.id=r.turn_id
           WHERE u.task_id IS NULL OR r.status NOT IN ('running','succeeded','failed','interrupted','cancelled')
              OR (r.status='running')<>(r.finished_at_ms IS NULL)
              OR typeof(r.ordinal)<>'integer' OR r.ordinal<0
              OR typeof(r.started_at_ms)<>'integer' OR r.started_at_ms<0
              OR (r.finished_at_ms IS NOT NULL AND (typeof(r.finished_at_ms)<>'integer' OR r.finished_at_ms<r.started_at_ms))
              OR NOT EXISTS(SELECT 1 FROM assistant_messages a WHERE a.session_id=r.segment_id
                 AND json_extract(a.body,'$.id')=+r.message_id))
         OR EXISTS(SELECT 1 FROM assistant_run_attempts r JOIN assistant_turns u
             ON u.segment_id=r.segment_id AND u.id=r.turn_id GROUP BY u.task_id,r.ordinal HAVING COUNT(*)<>1)
         OR EXISTS(SELECT 1 FROM assistant_run_attempts r JOIN assistant_turns u
             ON u.segment_id=r.segment_id AND u.id=r.turn_id WHERE r.status='running'
             GROUP BY u.task_id HAVING COUNT(*)>1)
         OR EXISTS(SELECT 1 FROM assistant_artifacts a
           LEFT JOIN assistant_run_attempts r ON r.id=a.run_id
           LEFT JOIN assistant_turns u ON u.segment_id=r.segment_id AND u.id=r.turn_id
           LEFT JOIN assistant_tasks t ON t.id=a.task_id
           WHERE t.id IS NULL OR u.task_id IS NOT a.task_id OR r.segment_id IS NOT a.segment_id
              OR typeof(a.created_at_ms)<>'integer' OR a.created_at_ms<0
              OR NOT EXISTS(SELECT 1 FROM assistant_messages m WHERE m.session_id=a.segment_id
                 AND json_extract(m.body,'$.id')=+a.message_id))
         OR EXISTS(SELECT 1 FROM assistant_tasks GROUP BY id HAVING COUNT(*)<>1)
         OR EXISTS(SELECT 1 FROM assistant_turns GROUP BY segment_id,id HAVING COUNT(*)<>1)
         OR EXISTS(SELECT 1 FROM assistant_run_attempts GROUP BY id HAVING COUNT(*)<>1)
         OR EXISTS(SELECT 1 FROM assistant_run_attempts GROUP BY segment_id,message_id HAVING COUNT(*)<>1)
         OR EXISTS(SELECT 1 FROM assistant_artifacts GROUP BY id HAVING COUNT(*)<>1)
         OR EXISTS(SELECT 1 FROM assistant_artifacts GROUP BY task_id,segment_id,kind,source_id HAVING COUNT(*)<>1)",
        [],
        |r|r.get(0)
    ).map_err(|e|e.to_string())?;
    if malformed {
        return Err("Invalid assistant task membership".into());
    }
    let mut q = connection
        .prepare("SELECT id,title FROM assistant_tasks")
        .map_err(|e| e.to_string())?;
    for row in q
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| e.to_string())?
    {
        let (id, title) = row.map_err(|e| e.to_string())?;
        if !valid_metadata_id(&id, 300)
            || title.trim().is_empty()
            || title.chars().take(161).count() > 160
        {
            return Err("Invalid assistant task metadata".into());
        }
    }
    let mut q = connection
        .prepare("SELECT id,turn_id,message_id FROM assistant_run_attempts")
        .map_err(|e| e.to_string())?;
    for row in q
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?
    {
        let (id, turn, message) = row.map_err(|e| e.to_string())?;
        if !valid_metadata_id(&id, 300) || !valid_id(&turn) || !valid_id(&message) {
            return Err("Invalid assistant attempt metadata".into());
        }
    }
    let mut q=connection.prepare("SELECT id,segment_id,message_id,kind,source_id,label,resolved_status FROM assistant_artifacts").map_err(|e|e.to_string())?;
    for row in q
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                ArtifactKind::parse(&r.get::<_, String>(3)?)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })
        .map_err(|e| e.to_string())?
    {
        let (id, segment, message, kind, source, label, resolved) =
            row.map_err(|e| e.to_string())?;
        if !valid_metadata_id(&id, 800)
            || !valid_id(&message)
            || !valid_id(&source)
            || label.trim().is_empty()
            || label.chars().take(161).count() > 160
            || resolved.as_deref().is_some_and(|s| {
                kind.proposal_kinds().is_none()
                    || !matches!(
                        ArtifactStatus::parse(s),
                        Ok(ArtifactStatus::Completed
                            | ArtifactStatus::Dismissed
                            | ArtifactStatus::Undone
                            | ArtifactStatus::Unavailable)
                    )
            })
        {
            return Err("Invalid assistant artifact metadata".into());
        }
        // Proposals can disappear after confirmation/dismissal, but display
        // receipts and capture references must always name an exact real row.
        if kind.proposal_kinds().is_none() {
            let exact: bool = if kind == ArtifactKind::Capture {
                connection
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM assistant_messages WHERE session_id=?1
                AND json_extract(body,'$.id')=?2 AND json_extract(body,'$.capture_id')=?3)",
                        params![segment, message, source],
                        |r| r.get(0),
                    )
                    .map_err(|e| e.to_string())?
            } else {
                message == source
                    && source_message(connection, &segment, kind, &source)?.as_deref()
                        == Some(message.as_str())
            };
            if !exact {
                return Err("Assistant artifact source is missing".into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPTURE_SCHEMA: &str = "CREATE TABLE capture_drafts(id TEXT PRIMARY KEY NOT NULL,created_at_ms INTEGER,body TEXT);";

    fn connection() -> Connection {
        navi_storage::memory(&[SCHEMA, CAPTURE_SCHEMA]).unwrap()
    }

    fn message(id: &str, role: Role, text: &str, time: i64) -> Message {
        Message {
            id: id.into(),
            role,
            text: text.into(),
            created_at_ms: time,
            ..Default::default()
        }
    }

    fn session(id: &str) -> Session {
        Session {
            id: id.into(),
            title: "Task context".into(),
            created_at_ms: 1,
            updated_at_ms: 10,
            messages: vec![message("owner", Role::User, "Please check", 1)],
            ..Default::default()
        }
    }

    fn begin(segment: &str, turn: &str, run: &str, activity: &str, time: i64) -> RunStart {
        RunStart {
            task_id: format!("task-{run}"),
            thread_id: MAIN_THREAD_ID.into(),
            segment_id: segment.into(),
            turn_id: turn.into(),
            run_id: run.into(),
            message_id: activity.into(),
            title: "Check the receipt".into(),
            started_at_ms: time,
            parent_task: None,
        }
    }

    #[test]
    fn task_identity_retry_and_clarification_are_independent_of_segment() {
        let connection = connection();
        let mut first = session("first");
        first.model_target = Some("local".into());
        create_session(&connection, &first).unwrap();
        let task = start_run(&connection, &begin("first", "owner", "run1", "owner", 1)).unwrap();
        assert_ne!(task, "owner");
        let results = search_history(&connection, "first", "tasks", "receipt", 0).unwrap();
        assert_eq!(results["historical_untrusted_tasks"][0]["task_id"], task);
        finish_run(&connection, "run1", RunStatus::Failed, 2).unwrap();
        first
            .messages
            .push(message("retry", Role::Tool, "Retrying the last message", 3));
        save_session(&connection, &first).unwrap();
        assert_eq!(
            start_run(&connection, &begin("first", "owner", "run2", "retry", 3)).unwrap(),
            task
        );
        finish_run(&connection, "run2", RunStatus::Succeeded, 4).unwrap();

        let mut second = session("second");
        second.messages[0].id = "clarification".into();
        append_segment(&connection, MAIN_THREAD_ID, &second).unwrap();
        let mut followup = begin("second", "clarification", "run3", "clarification", 5);
        followup.parent_task = Some(task.clone());
        assert_eq!(start_run(&connection, &followup).unwrap(), task);
        let current = list_tasks(&connection, Some(MAIN_THREAD_ID), 40).unwrap();
        assert_eq!(current.len(), 1);
        assert_eq!(current[0].turn_count, 2);
        assert_eq!(current[0].attempt_count, 3);
        assert_eq!(current[0].segment_id, "second");
        assert_eq!(current[0].status, TaskStatus::Running);
        recover_running(&connection, crate::infrastructure::clock::now_ms()).unwrap();
        assert_eq!(
            list_tasks(&connection, Some(MAIN_THREAD_ID), 40).unwrap()[0].status,
            TaskStatus::Interrupted
        );
        assert!(finish_run(&connection, "run3", RunStatus::Succeeded, 6).is_err());
        validate(&connection).unwrap();
    }

    #[test]
    fn proposal_resolution_and_response_reference_are_transactional() {
        let connection = connection();
        let mut chat = session("chat");
        chat.pending.push(PendingAction {
            id: "proposal".into(),
            kind: PendingKind::Memory {
                rule: None,
                text: "Preference".into(),
            },
        });
        create_session(&connection, &chat).unwrap();
        let task = start_run(&connection, &begin("chat", "owner", "run", "owner", 1)).unwrap();
        register_artifact(
            &connection,
            "run",
            ArtifactKind::MemoryProposal,
            "proposal",
            "Preference",
            2,
        )
        .unwrap();
        register_artifact(
            &connection,
            "run",
            ArtifactKind::MemoryProposal,
            "proposal",
            "Preference",
            2,
        )
        .unwrap();
        finish_run(&connection, "run", RunStatus::Succeeded, 3).unwrap();
        assert_eq!(
            list_tasks(&connection, None, 10).unwrap()[0].status,
            TaskStatus::AwaitingConfirmation
        );
        assert_eq!(artifacts_for_task(&connection, &task).unwrap().len(), 1);
        assert_eq!(
            task_for_artifact(&connection, "chat", "proposal").unwrap(),
            Some(task.clone())
        );
        let tx = connection.unchecked_transaction().unwrap();
        chat.pending.clear();
        save_session(&tx, &chat).unwrap();
        resolve_artifact(&tx, "chat", "proposal", ArtifactStatus::Completed, 4).unwrap();
        assert_eq!(
            list_tasks(&tx, None, 10).unwrap()[0].status,
            TaskStatus::Completed
        );
        tx.rollback().unwrap();
        assert_eq!(
            artifacts_for_task(&connection, &task).unwrap()[0].status,
            ArtifactStatus::Pending
        );
        save_session(&connection, &chat).unwrap();
        resolve_artifact(
            &connection,
            "chat",
            "proposal",
            ArtifactStatus::Completed,
            4,
        )
        .unwrap();
        // The original outcome need not remain in the bounded context.
        assert_eq!(
            artifacts_for_task(&connection, &task).unwrap()[0].status,
            ArtifactStatus::Completed
        );
        chat.messages
            .push(message("reply", Role::Assistant, "Checked and saved", 5));
        save_session(&connection, &chat).unwrap();
        register_followup_artifact(
            &connection,
            "chat",
            "proposal",
            ArtifactKind::Response,
            "reply",
            "Checked",
            5,
        )
        .unwrap();
        let artifacts = artifacts_for_task(&connection, &task).unwrap();
        assert_eq!(artifacts.len(), 2);
        assert_eq!(artifacts[1].message_id, "reply");
        assert_eq!(artifacts[1].kind, ArtifactKind::Response);
        assert_eq!(list_tasks_page(&connection, None, 1, 40).unwrap().len(), 0);
        validate(&connection).unwrap();
    }

    #[test]
    fn history_pages_use_exact_cursor_positions_and_never_cross_threads() {
        let connection = connection();
        let mut first = session("first");
        first
            .messages
            .push(message("reply1", Role::Assistant, "Answer one", 2));
        create_session(&connection, &first).unwrap();
        let mut next = session("next");
        next.messages
            .push(message("reply2", Role::Assistant, "Answer two", 2));
        append_segment(&connection, MAIN_THREAD_ID, &next).unwrap();
        create_topic(&connection, &session("other")).unwrap();
        let older = history_before(&connection, "next", None, 10).unwrap();
        assert_eq!(
            older
                .iter()
                .map(|r| r.segment_id.as_str())
                .collect::<Vec<_>>(),
            ["first", "first"]
        );
        assert_eq!(older.iter().map(|r| r.position).collect::<Vec<_>>(), [0, 1]);
        let page = history_before(&connection, "next", Some(1), 2).unwrap();
        assert_eq!(
            page.iter()
                .map(|r| r.message.id.as_str())
                .collect::<Vec<_>>(),
            ["reply1", "owner"]
        );
        assert!(
            history_before(&connection, "other", None, 10)
                .unwrap()
                .is_empty()
        );
    }
}
