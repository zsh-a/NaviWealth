//! Normalized durable conversation storage. Hydrate one conversation only when
//! selected or otherwise needed. Small composer writes never read or rewrite
//! transcript/provider-history rows. All compound writes use a nested SQLite
//! savepoint, so callers can include receipts in their business transactions.

use super::*;
use serde::de::DeserializeOwned;

const ROW_TABLES: &[&str] = &[
    "assistant_composers",
    "assistant_runs",
    "assistant_messages",
    "assistant_history",
    "assistant_proposals",
    "assistant_outcomes",
    "assistant_record_actions",
    "assistant_prior_attempts",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionHeader {
    pub id: String,
    pub title: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub status: Status,
    bytes: i64,
}

impl SessionHeader {
    pub(super) fn check(&self) -> Result<(), String> {
        if !valid_id(&self.id)
            || self.title.trim().is_empty()
            || self.title.len() > 512
            || self.created_at_ms < 0
            || self.updated_at_ms < self.created_at_ms
            || !(0..=MAX_SESSION_BYTES as i64).contains(&self.bytes)
        {
            return Err("Invalid assistant session header".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Composer {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<Day>,
    #[serde(default)]
    pub workspace: crate::features::assistant::studio::Workspace,
    pub attachments: Vec<String>,
    pub editing_capture: Option<String>,
    pub editing_extension: Option<String>,
}

impl Composer {
    pub fn from_session(session: &Session) -> Self {
        Self {
            text: session.composer.clone(),
            day: session.composer_day,
            workspace: session.workspace.clone(),
            attachments: session.attachments.clone(),
            editing_capture: session.editing_capture.clone(),
            editing_extension: session.editing_extension.clone(),
        }
    }

    fn check(&self, connection: &Connection, id: &str) -> Result<(), String> {
        self.workspace.check()?;
        if self.text.chars().count() > 8000
            || !valid_images(&self.attachments)
            || self
                .editing_capture
                .as_ref()
                .is_some_and(|id| !valid_id(id))
        {
            return Err("Invalid assistant composer".into());
        }
        if let Some(target) = &self.editing_extension {
            let exists: bool = connection.query_row(
                "SELECT EXISTS(SELECT 1 FROM assistant_proposals WHERE session_id=?1
                    AND json_extract(body,'$.id')=?2 AND json_extract(body,'$.kind.kind')='extension')",
                params![id, target], |row| row.get(0),
            ).map_err(|e| e.to_string())?;
            if !exists || self.text.trim().is_empty() {
                return Err("Invalid assistant composer target".into());
            }
        }
        Ok(())
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RunMetadata {
    model_target: Option<String>,
    context_summary: Option<navi_assistant::ContextSummary>,
}

fn status_name(status: Status) -> &'static str {
    match status {
        Status::Idle => "idle",
        Status::Running => "running",
        Status::Interrupted => "interrupted",
        Status::Failed => "failed",
    }
}

pub(super) fn parse_status(status: &str) -> rusqlite::Result<Status> {
    match status {
        "idle" => Ok(Status::Idle),
        "running" => Ok(Status::Running),
        "interrupted" => Ok(Status::Interrupted),
        "failed" => Ok(Status::Failed),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}

pub(super) fn header_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionHeader> {
    let status = parse_status(row.get::<_, String>(4)?.as_str())?;
    Ok(SessionHeader {
        id: row.get(0)?,
        title: row.get(1)?,
        created_at_ms: row.get(2)?,
        updated_at_ms: row.get(3)?,
        status,
        bytes: row.get(5)?,
    })
}

const HEADER_SELECT: &str =
    "SELECT id,title,created_at_ms,updated_at_ms,status,stored_bytes FROM assistant_sessions";

fn header(connection: &Connection, id: &str) -> Result<Option<SessionHeader>, String> {
    let header = connection
        .query_row(
            format!("{HEADER_SELECT} WHERE id=?1").as_str(),
            [id],
            header_row,
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(header) = &header {
        header.check()?;
    }
    Ok(header)
}

/// Cheap aggregate check; unlike SUM(length(body)), it reads only small
/// metadata rows. Exact accounting is independently verified at backup/load.
fn usage(connection: &Connection) -> Result<(i64, i64), String> {
    let (count, bytes): (i64, i64) = connection
        .query_row(
            "SELECT COUNT(*),COALESCE(SUM(stored_bytes),0) FROM assistant_sessions",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    let malformed_header:bool=connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM assistant_sessions WHERE length(CAST(id AS BLOB))>128 OR length(CAST(title AS BLOB))>512)",
        [],|r|r.get(0)
    ).map_err(|e|e.to_string())?;
    if malformed_header || count > MAX_SESSIONS || !(0..=MAX_SESSION_TOTAL_BYTES).contains(&bytes) {
        return Err("Assistant conversation storage limit exceeded".into());
    }
    Ok((count, bytes))
}

pub(crate) fn summaries(connection: &Connection) -> Result<Vec<SessionHeader>, String> {
    usage(connection)?;
    let mut q = connection
        .prepare(&format!(
            "{HEADER_SELECT} ORDER BY updated_at_ms DESC,id LIMIT ?1"
        ))
        .map_err(|e| e.to_string())?;
    let rows = q
        .query_map([MAX_SESSIONS + 1], header_row)
        .map_err(|e| e.to_string())?;
    rows.map(|row| {
        let header = row.map_err(|e| e.to_string())?;
        header.check()?;
        Ok(header)
    })
    .collect()
}

/// Actual body sizes are computed inside SQLite before lifting potentially
/// corrupt imported payloads into Rust. The composer write path uses the
/// durable byte ledger instead, avoiding reads of every historical row.
fn actual_bytes(connection: &Connection, id: &str, title: &str) -> Result<i64, String> {
    let mut bytes = (id.len() + title.len()) as i64;
    for table in ROW_TABLES {
        let size: i64 = connection.query_row(
            &format!("SELECT COALESCE(SUM(length(CAST(body AS BLOB))),0) FROM {table} WHERE session_id=?1"),
            [id], |row| row.get(0),
        ).map_err(|e| e.to_string())?;
        bytes = bytes
            .checked_add(size)
            .ok_or("Assistant record is too large")?;
    }
    if bytes > MAX_SESSION_BYTES as i64 {
        return Err("Assistant record is too large".into());
    }
    Ok(bytes)
}

fn decode<T: DeserializeOwned>(body: &str) -> Result<T, String> {
    serde_json::from_str(body).map_err(|_| "Invalid assistant session".to_owned())
}

fn read_single<T: DeserializeOwned>(
    connection: &Connection,
    table: &str,
    id: &str,
) -> Result<T, String> {
    let body: String = connection
        .query_row(
            &format!("SELECT body FROM {table} WHERE session_id=?1"),
            [id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    decode(&body)
}

fn read_rows<T: DeserializeOwned>(
    connection: &Connection,
    table: &str,
    id: &str,
    limit: usize,
) -> Result<Vec<T>, String> {
    let mut query = connection
        .prepare(&format!(
            "SELECT position,body FROM {table} WHERE session_id=?1 ORDER BY position LIMIT ?2"
        ))
        .map_err(|e| e.to_string())?;
    let rows = query
        .query_map(params![id, (limit + 1) as i64], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut result = Vec::new();
    for row in rows {
        let (position, body) = row.map_err(|e| e.to_string())?;
        if position != result.len() as i64 || result.len() >= limit {
            return Err("Invalid assistant row order or count".into());
        }
        result.push(decode(&body)?);
    }
    Ok(result)
}

fn read_prior(connection: &Connection, id: &str) -> Result<HashMap<String, Vec<Value>>, String> {
    let oversized: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM assistant_prior_attempts WHERE session_id=?1 AND length(CAST(message_id AS BLOB))>128)",
        [id], |row| row.get(0),
    ).map_err(|e| e.to_string())?;
    if oversized {
        return Err("Invalid archived attempt ID".into());
    }
    let mut query = connection
        .prepare(
            "SELECT message_id,body FROM assistant_prior_attempts WHERE session_id=?1 LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = query
        .query_map(params![id, (MAX_MESSAGES + 1) as i64], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut result = HashMap::new();
    for row in rows {
        let (message_id, body) = row.map_err(|e| e.to_string())?;
        if result.len() >= MAX_MESSAGES {
            return Err("Too many archived attempts".into());
        }
        result.insert(message_id, decode(&body)?);
    }
    Ok(result)
}

fn hydrate(connection: &Connection, header: SessionHeader) -> Result<Session, String> {
    let id = header.id.as_str();
    if actual_bytes(connection, id, &header.title)? != header.bytes {
        return Err("Inconsistent assistant storage size".into());
    }
    let composer: Composer = read_single(connection, "assistant_composers", id)?;
    let run: RunMetadata = read_single(connection, "assistant_runs", id)?;
    let mut session = Session {
        messages: read_rows(connection, "assistant_messages", id, MAX_MESSAGES)?,
        history: read_rows(connection, "assistant_history", id, MAX_MESSAGES)?,
        pending: read_rows(connection, "assistant_proposals", id, 8)?,
        action_outcomes: read_rows(connection, "assistant_outcomes", id, 32)?,
        record_actions: read_rows(connection, "assistant_record_actions", id, MAX_MESSAGES)?,
        prior_attempts: read_prior(connection, id)?,
        id: header.id,
        title: header.title,
        created_at_ms: header.created_at_ms,
        updated_at_ms: header.updated_at_ms,
        status: header.status,
        model_target: run.model_target,
        context_summary: run.context_summary,
        composer: composer.text,
        composer_day: composer.day,
        workspace: composer.workspace,
        attachments: composer.attachments,
        editing_capture: composer.editing_capture,
        editing_extension: composer.editing_extension,
    };
    validate_session(&session)?;
    session.load_run_views();
    Ok(session)
}

pub fn session(connection: &Connection, id: &str) -> Result<Option<Session>, String> {
    header(connection, id)?
        .map(|header| hydrate(connection, header))
        .transpose()
}

/// Whole inventory is only used by explicit complete backup validation and
/// migration tests; the app's normal history list uses metadata.
#[cfg(test)]
pub fn sessions(connection: &Connection) -> Result<Vec<Session>, String> {
    summaries(connection)?
        .into_iter()
        .map(|header| hydrate(connection, header))
        .collect()
}

// Receipt writes often run inside a larger business transaction. A savepoint
// provides rollback at either nesting level without an independent commit.
pub(super) fn atomic<T>(
    connection: &Connection,
    f: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    connection
        .execute_batch("SAVEPOINT assistant_write")
        .map_err(|e| e.to_string())?;
    match f() {
        Ok(value) => {
            if let Err(error) = connection.execute_batch("RELEASE assistant_write") {
                let _ = connection
                    .execute_batch("ROLLBACK TO assistant_write; RELEASE assistant_write");
                return Err(error.to_string());
            }
            Ok(value)
        }
        Err(error) => {
            connection
                .execute_batch("ROLLBACK TO assistant_write; RELEASE assistant_write")
                .map_err(|e| e.to_string())?;
            Err(error)
        }
    }
}

fn write_single(connection: &Connection, table: &str, id: &str, body: &str) -> Result<(), String> {
    connection
        .execute(
            &format!(
                "INSERT INTO {table}(session_id,body) VALUES(?1,?2)
        ON CONFLICT(session_id) DO UPDATE SET body=excluded.body WHERE body<>excluded.body"
            ),
            params![id, body],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn write_rows<T: Serialize>(
    connection: &Connection,
    table: &str,
    id: &str,
    rows: &[T],
) -> Result<(), String> {
    // Bind a prepared statement once. Existing unchanged rows are left alone;
    // only genuinely edited or appended pieces enter the SQLite write set.
    let mut write = connection
        .prepare_cached(&format!(
        "INSERT INTO {table}(session_id,position,body) VALUES(?1,?2,?3)
        ON CONFLICT(session_id,position) DO UPDATE SET body=excluded.body WHERE body<>excluded.body"
    ))
        .map_err(|e| e.to_string())?;
    for (i, row) in rows.iter().enumerate() {
        let body = encode(row, MAX_SESSION_BYTES)?;
        write
            .execute(params![id, i as i64, body])
            .map_err(|e| e.to_string())?;
    }
    connection
        .execute(
            &format!("DELETE FROM {table} WHERE session_id=?1 AND position>=?2"),
            params![id, rows.len() as i64],
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn write_prior(
    connection: &Connection,
    id: &str,
    rows: &HashMap<String, Vec<Value>>,
) -> Result<(), String> {
    let mut keys = connection
        .prepare("SELECT message_id FROM assistant_prior_attempts WHERE session_id=?1")
        .map_err(|e| e.to_string())?;
    let old = keys
        .query_map([id], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())?;
    for key in old {
        if !rows.contains_key(&key) {
            connection
                .execute(
                    "DELETE FROM assistant_prior_attempts WHERE session_id=?1 AND message_id=?2",
                    params![id, key],
                )
                .map_err(|e| e.to_string())?;
        }
    }
    let mut write = connection.prepare_cached(
        "INSERT INTO assistant_prior_attempts(session_id,message_id,body) VALUES(?1,?2,?3)
         ON CONFLICT(session_id,message_id) DO UPDATE SET body=excluded.body WHERE body<>excluded.body"
    ).map_err(|e|e.to_string())?;
    for (key, row) in rows {
        write
            .execute(params![id, key, encode(row, MAX_SESSION_BYTES)?])
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn check_candidate_usage(bytes: i64, old: i64, total: i64) -> Result<(), String> {
    if bytes > MAX_SESSION_BYTES as i64
        || bytes < 0
        || total - old + bytes > MAX_SESSION_TOTAL_BYTES
    {
        return Err("Assistant conversation storage limit exceeded".into());
    }
    Ok(())
}

pub(super) fn write_all(
    connection: &Connection,
    session: &Session,
    create: bool,
) -> Result<(), String> {
    validate_session(session)?;
    atomic(connection, || {
        let (count, total) = usage(connection)?;
        let previous = header(connection, &session.id)?;
        let old = if create {
            if previous.is_some() || count >= MAX_SESSIONS {
                return Err("Delete an old conversation before creating another".into());
            }
            connection
                .execute(
                    "INSERT INTO assistant_sessions VALUES(?1,?2,?3,?4,?5,0)",
                    params![
                        session.id,
                        session.updated_at_ms,
                        session.created_at_ms,
                        session.title,
                        status_name(session.status)
                    ],
                )
                .map_err(|e| e.to_string())?;
            0
        } else {
            let previous = previous.ok_or("Assistant session was deleted")?;
            if previous.updated_at_ms > session.updated_at_ms
                || previous.created_at_ms != session.created_at_ms
            {
                return Err("Assistant session changed".into());
            }
            previous.bytes
        };
        let id = &session.id;
        write_single(
            connection,
            "assistant_composers",
            id,
            &encode(&Composer::from_session(session), MAX_SESSION_BYTES)?,
        )?;
        write_single(
            connection,
            "assistant_runs",
            id,
            &encode(
                &RunMetadata {
                    model_target: session.model_target.clone(),
                    context_summary: session.context_summary.clone(),
                },
                MAX_SESSION_BYTES,
            )?,
        )?;
        write_rows(connection, "assistant_messages", id, &session.messages)?;
        write_rows(connection, "assistant_history", id, &session.history)?;
        write_rows(connection, "assistant_proposals", id, &session.pending)?;
        write_rows(
            connection,
            "assistant_outcomes",
            id,
            &session.action_outcomes,
        )?;
        write_rows(
            connection,
            "assistant_record_actions",
            id,
            &session.record_actions,
        )?;
        write_prior(connection, id, &session.prior_attempts)?;
        let bytes = actual_bytes(connection, id, &session.title)?;
        check_candidate_usage(bytes, old, total)?;
        if !create {
            // Always update the parent row so stale timestamp protection and
            // receipt failure guards apply even to a same-timestamp save.
            connection.execute(
                "UPDATE assistant_sessions SET updated_at_ms=?2,title=?3,status=?4,stored_bytes=?5 WHERE id=?1",
                params![id,session.updated_at_ms,session.title,status_name(session.status),bytes],
            ).map_err(|e|e.to_string())?;
        } else {
            connection
                .execute(
                    "UPDATE assistant_sessions SET stored_bytes=?2 WHERE id=?1",
                    params![id, bytes],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    })
}

pub fn save_session(connection: &Connection, session: &Session) -> Result<(), String> {
    write_all(connection, session, false)
}

/// Fast durable typing/attachment path. The UI owns these small fields; it
/// need not clone or validate the message/history arrays to change a draft.
pub(crate) fn save_composer(
    connection: &Connection,
    id: &str,
    title: &str,
    updated_at_ms: i64,
    composer: &Composer,
) -> Result<(), String> {
    if title.trim().is_empty() || title.len() > 512 {
        return Err("Invalid assistant title".into());
    }
    composer.check(connection, id)?;
    let body = encode(composer, MAX_SESSION_BYTES)?;
    atomic(connection, || {
        let (_, total) = usage(connection)?;
        let old = header(connection, id)?.ok_or("Assistant session was deleted")?;
        if old.updated_at_ms > updated_at_ms {
            return Err("Assistant session changed".into());
        }
        let old_size: i64 = connection
            .query_row(
                "SELECT length(CAST(body AS BLOB)) FROM assistant_composers WHERE session_id=?1",
                [id],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        let bytes =
            old.bytes - old.title.len() as i64 - old_size + title.len() as i64 + body.len() as i64;
        check_candidate_usage(bytes, old.bytes, total)?;
        write_single(connection, "assistant_composers", id, &body)?;
        connection.execute("UPDATE assistant_sessions SET title=?2,updated_at_ms=?3,stored_bytes=?4 WHERE id=?1",
            params![id,title,updated_at_ms,bytes]).map_err(|e|e.to_string())?;
        Ok(())
    })
}

/// Read just the tapped receipt, without hydrating or selecting the old conversation.
pub(crate) fn record_action(
    connection: &Connection,
    segment: &str,
    capture_id: &str,
) -> Result<Option<RecordAction>, String> {
    let body: Option<String> = connection
        .query_row(
            "SELECT body FROM assistant_record_actions
             WHERE session_id=?1 AND json_extract(body,'$.capture_id')=?2",
            params![segment, capture_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    body.as_deref().map(decode).transpose()
}

/// A capture confirmation/Undo updates only the linked receipt and, when
/// applicable, clears that composer's revision target. It participates in the
/// caller's business transaction and never reads historical provider payloads.
pub(crate) fn save_record_outcome(
    connection: &Connection,
    id: &str,
    capture_id: &str,
    records: &[Record],
    status: RecordStatus,
    now: i64,
) -> Result<(), String> {
    atomic(connection, || {
        let (_, total) = usage(connection)?;
        let header = header(connection, id)?.ok_or("conversation_missing")?;
        let now = now.max(header.updated_at_ms);
        let actions: Vec<RecordAction> =
            read_rows(connection, "assistant_record_actions", id, MAX_MESSAGES)?;
        let (position, action, old_bytes) = if let Some(position) =
            actions.iter().position(|a| a.capture_id == capture_id)
        {
            let mut action = actions[position].clone();
            if action.status == status && (records.is_empty() || action.records == records) {
                return Ok(());
            }
            if action.status != RecordStatus::Saved
                || status != RecordStatus::Undone
                || (!records.is_empty() && action.records != records)
            {
                return Err("Capture already completed".into());
            }
            action.status = status;
            action.saved_at_ms = now;
            let old_bytes:i64=connection.query_row("SELECT length(CAST(body AS BLOB)) FROM assistant_record_actions WHERE session_id=?1 AND position=?2",params![id,position as i64],|r|r.get(0)).map_err(|e|e.to_string())?;
            (position, action, old_bytes)
        } else {
            if status == RecordStatus::Undone
                || (status == RecordStatus::Saved && records.is_empty())
            {
                return Err("Invalid capture outcome transition".into());
            }
            if actions.len() >= MAX_MESSAGES {
                return Err("Too many record receipts".into());
            }
            (
                actions.len(),
                RecordAction {
                    capture_id: capture_id.into(),
                    status,
                    records: records.to_vec(),
                    saved_at_ms: now,
                },
                0,
            )
        };
        let new_body = encode(&action, MAX_SESSION_BYTES)?;
        let mut bytes = header.bytes - old_bytes + new_body.len() as i64;
        let mut composer: Composer = read_single(connection, "assistant_composers", id)?;
        if composer.editing_capture.as_deref() == Some(capture_id) {
            let old_bytes:i64=connection.query_row("SELECT length(CAST(body AS BLOB)) FROM assistant_composers WHERE session_id=?1",[id],|r|r.get(0)).map_err(|e|e.to_string())?;
            composer.editing_capture = None;
            let body = encode(&composer, MAX_SESSION_BYTES)?;
            bytes = bytes - old_bytes + body.len() as i64;
            write_single(connection, "assistant_composers", id, &body)?;
        }
        check_candidate_usage(bytes, header.bytes, total)?;
        connection.execute("INSERT INTO assistant_record_actions(session_id,position,body) VALUES(?1,?2,?3) ON CONFLICT(session_id,position) DO UPDATE SET body=excluded.body",
            params![id,position as i64,new_body]).map_err(|e|e.to_string())?;
        connection
            .execute(
                "UPDATE assistant_sessions SET updated_at_ms=?2,stored_bytes=?3 WHERE id=?1",
                params![id, now, bytes],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub(crate) fn recover_running(connection: &Connection) -> Result<(), String> {
    let running = summaries(connection)?
        .into_iter()
        .filter(|h| h.status == Status::Running);
    atomic(connection, || {
        for header in running {
            let id = header.id.clone();
            hydrate(connection, header)?;
            connection
                .execute(
                    "UPDATE assistant_sessions SET status='interrupted' WHERE id=?1",
                    [&id],
                )
                .map_err(|e| e.to_string())?;
        }
        super::tasks::recover_tasks(connection)
    })
}

pub(crate) fn session_ids_for_capture(
    connection: &Connection,
    capture: &str,
) -> Result<Vec<String>, String> {
    let mut q=connection.prepare(
        "SELECT s.id FROM assistant_sessions s WHERE s.id IN (
             SELECT session_id FROM assistant_messages WHERE json_extract(body,'$.capture_id')=?1
             UNION SELECT session_id FROM assistant_composers WHERE json_extract(body,'$.editing_capture')=?1
          ) ORDER BY updated_at_ms DESC,s.id"
    ).map_err(|e|e.to_string())?;
    q.query_map([capture], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

pub(crate) fn linked_capture_ids_indexed(
    connection: &Connection,
) -> Result<HashSet<String>, String> {
    let mut q=connection.prepare(
        "SELECT json_extract(body,'$.capture_id') AS capture FROM assistant_messages WHERE capture IS NOT NULL
         UNION SELECT json_extract(body,'$.editing_capture') AS capture FROM assistant_composers WHERE capture IS NOT NULL"
    ).map_err(|e|e.to_string())?;
    q.query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .map(|id| {
            let id = id.map_err(|e| e.to_string())?;
            if !valid_id(&id) {
                return Err("Invalid capture reference".into());
            }
            Ok(id)
        })
        .collect()
}

pub(crate) fn session_ids_with_record_proposals(
    connection: &Connection,
) -> Result<Vec<String>, String> {
    let mut q=connection.prepare(
        "SELECT DISTINCT session_id FROM assistant_proposals WHERE json_extract(body,'$.kind.kind')='records'"
    ).map_err(|e|e.to_string())?;
    q.query_map([], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

pub(crate) fn photo_references(connection: &Connection) -> Result<HashSet<String>, String> {
    let mut q = connection
        .prepare(
            "SELECT j.value FROM assistant_composers c,json_each(c.body,'$.attachments') j
         UNION SELECT j.value FROM assistant_messages m,json_each(m.body,'$.images') j
         UNION SELECT j.value FROM assistant_messages m,json_each(m.body,'$.request_images') j",
        )
        .map_err(|e| e.to_string())?;
    q.query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .map(|name| {
            let name = name.map_err(|e| e.to_string())?;
            if !is_photo_name(&name) {
                return Err("Invalid assistant photo reference".into());
            }
            Ok(name)
        })
        .collect()
}

/// Remove retired package drafts by their own normalized rows, leaving the
/// composer text (but not its removed revision target) and transcript intact.
pub(crate) fn discard_incompatible_extension_proposals(
    connection: &Connection,
) -> Result<(), String> {
    atomic(connection, || {
        let ids = {
            let mut q=connection.prepare(
                "SELECT DISTINCT session_id FROM assistant_proposals WHERE json_extract(body,'$.kind.kind')='extension'
                 LIMIT ?1"
            ).map_err(|e|e.to_string())?;
            q.query_map([MAX_SESSIONS + 1], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|e| e.to_string())?
        };
        for id in ids {
            let mut pending: Vec<Value> = read_rows(connection, "assistant_proposals", &id, 8)?;
            let mut discarded = HashSet::new();
            pending.retain(|action| {
                let kind = &action["kind"];
                if kind["kind"] == "extension"
                    && serde_json::from_value::<navi_extensions::Package>(
                        kind["proposal"]["package"].clone(),
                    )
                    .is_err()
                    && let Some(id) = action["id"].as_str()
                {
                    discarded.insert(id.to_owned());
                    false
                } else {
                    true
                }
            });
            if discarded.is_empty() {
                continue;
            }
            let mut composer: Composer = read_single(connection, "assistant_composers", &id)?;
            if composer
                .editing_extension
                .as_ref()
                .is_some_and(|id| discarded.contains(id))
            {
                composer.editing_extension = None;
            }
            write_rows(connection, "assistant_proposals", &id, &pending)?;
            for source_id in discarded {
                super::tasks::resolve_artifact(
                    connection,
                    &id,
                    &source_id,
                    ArtifactStatus::Unavailable,
                    crate::infrastructure::clock::now_ms(),
                )?;
            }
            write_single(
                connection,
                "assistant_composers",
                &id,
                &encode(&composer, MAX_SESSION_BYTES)?,
            )?;
            let h = header(connection, &id)?.ok_or("Missing assistant session")?;
            let bytes = actual_bytes(connection, &id, &h.title)?;
            connection
                .execute(
                    "UPDATE assistant_sessions SET stored_bytes=?2 WHERE id=?1",
                    params![id, bytes],
                )
                .map_err(|e| e.to_string())?;
            session(connection, &id)?.ok_or("Missing assistant session")?;
            log::warn!("assistant: discarded incompatible pending extension package");
        }
        Ok(())
    })
}

/// Validate byte metadata and reject unknown/extra child rows before accepting
/// a backup. A forged size ledger cannot bypass the physical payload budget.
pub(crate) fn validate_inventory(connection: &Connection) -> Result<(), String> {
    super::threads::validate_thread_inventory(connection)?;
    super::tasks::validate_task_inventory(connection)?;
    for table in ROW_TABLES {
        let orphan:bool=connection.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {table} r LEFT JOIN assistant_sessions s ON s.id=r.session_id WHERE s.id IS NULL)"),
            [],|r|r.get(0)).map_err(|e|e.to_string())?;
        if orphan {
            return Err("Orphan assistant storage row".into());
        }
    }
    for header in summaries(connection)? {
        hydrate(connection, header)?;
    }
    Ok(())
}

/// Insert an intentionally malformed test fixture into the actual normalized
/// tables, bypassing typed validation while keeping the stored sizes honest.
#[cfg(test)]
pub(crate) fn write_fixture_unchecked(
    connection: &Connection,
    value: &Value,
) -> Result<(), String> {
    let id = value["id"].as_str().ok_or("fixture id")?;
    let title = value["title"].as_str().unwrap_or_default();
    atomic(connection, || {
        connection.execute(
            "INSERT INTO assistant_sessions VALUES(?1,?2,?3,?4,?5,0)
             ON CONFLICT(id) DO UPDATE SET updated_at_ms=excluded.updated_at_ms,created_at_ms=excluded.created_at_ms,title=excluded.title,status=excluded.status",
            params![id,value["updated_at_ms"].as_i64().unwrap_or_default(),value["created_at_ms"].as_i64().unwrap_or_default(),title,value["status"].as_str().unwrap_or_default()],
        ).map_err(|e|e.to_string())?;
        let composer = serde_json::json!({"text":value["composer"].as_str().unwrap_or_default(),"attachments":value["attachments"].as_array().cloned().unwrap_or_default(),"editing_capture":value["editing_capture"],"editing_extension":value["editing_extension"]});
        let run = serde_json::json!({"model_target":value["model_target"],"context_summary":value["context_summary"]});
        write_single(connection, "assistant_composers", id, &composer.to_string())?;
        write_single(connection, "assistant_runs", id, &run.to_string())?;
        for (table, key) in [
            ("assistant_messages", "messages"),
            ("assistant_history", "history"),
            ("assistant_proposals", "pending"),
            ("assistant_outcomes", "action_outcomes"),
            ("assistant_record_actions", "record_actions"),
        ] {
            write_rows(
                connection,
                table,
                id,
                value[key].as_array().map(Vec::as_slice).unwrap_or_default(),
            )?;
        }
        let prior = value["prior_attempts"]
            .as_object()
            .map(|p| {
                p.iter()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_array()?.clone())))
                    .collect()
            })
            .unwrap_or_default();
        write_prior(connection, id, &prior)?;
        let bytes = actual_bytes(connection, id, title)?;
        connection
            .execute(
                "UPDATE assistant_sessions SET stored_bytes=?2 WHERE id=?1",
                params![id, bytes],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}
