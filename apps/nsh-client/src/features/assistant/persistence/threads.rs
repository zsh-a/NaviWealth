//! Logical conversations outlive their bounded provider-context segments.
//! Membership is durable and ordered independently of per-segment activity.

use super::*;
use normalized::{atomic, header_row, parse_status, write_all};

pub const MAIN_THREAD_ID: &str = "assistant:main";

/// Main always exists, even on a fresh phone with no physical session yet.
/// Old conversations retain all their normalized rows. The most recently
/// updated session becomes Main; each other session starts its own topic.
pub const THREAD_SCHEMA: &str = "
CREATE TABLE assistant_threads (
    id TEXT PRIMARY KEY NOT NULL
);
CREATE TABLE assistant_thread_segments (
    thread_id TEXT NOT NULL REFERENCES assistant_threads(id) ON DELETE CASCADE,
    session_id TEXT PRIMARY KEY NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
    UNIQUE(thread_id,ordinal)
);
INSERT INTO assistant_threads VALUES('assistant:main');
INSERT INTO assistant_threads
SELECT 'topic:' || id FROM assistant_sessions
WHERE id IS NOT (SELECT id FROM assistant_sessions ORDER BY updated_at_ms DESC,id LIMIT 1);
INSERT INTO assistant_thread_segments
SELECT CASE WHEN id=(SELECT id FROM assistant_sessions ORDER BY updated_at_ms DESC,id LIMIT 1)
    THEN 'assistant:main' ELSE 'topic:' || id END,id,0
FROM assistant_sessions;
";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadSummary {
    pub id: String,
    pub title: String,
    pub main: bool,
    pub updated_at_ms: i64,
    pub status: Status,
    pub active_segment: Option<String>,
    pub pending_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub thread_id: String,
    pub segment_id: String,
    pub message_id: String,
    pub role: Role,
    pub text: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingItem {
    pub thread_id: String,
    pub segment_id: String,
    pub id: String,
    pub title: String,
}

fn topic_id(session_id: &str) -> String {
    format!("topic:{session_id}")
}

fn valid_thread_id(id: &str) -> bool {
    id == MAIN_THREAD_ID || id.strip_prefix("topic:").is_some_and(valid_id)
}

fn thread_exists(connection: &Connection, id: &str) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM assistant_threads WHERE id=?1)",
            [id],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())
}

pub fn thread_for_session(
    connection: &Connection,
    session_id: &str,
) -> Result<Option<String>, String> {
    connection
        .query_row(
            "SELECT thread_id FROM assistant_thread_segments WHERE session_id=?1",
            [session_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())
}

pub fn thread_segments(
    connection: &Connection,
    thread_id: &str,
) -> Result<Vec<SessionHeader>, String> {
    let mut query = connection
        .prepare(
            "SELECT s.id,s.title,s.created_at_ms,s.updated_at_ms,s.status,s.stored_bytes
             FROM assistant_thread_segments m JOIN assistant_sessions s ON s.id=m.session_id
             WHERE m.thread_id=?1 ORDER BY m.ordinal",
        )
        .map_err(|e| e.to_string())?;
    query
        .query_map([thread_id], header_row)
        .map_err(|e| e.to_string())?
        .map(|row| {
            let header = row.map_err(|e| e.to_string())?;
            header.check()?;
            Ok(header)
        })
        .collect()
}

/// Appending and writing the session are one transaction, including when a
/// caller has already opened its own transaction for the previous composer.
pub fn append_segment(
    connection: &Connection,
    thread_id: &str,
    segment: &Session,
) -> Result<(), String> {
    atomic(connection, || {
        if !thread_exists(connection, thread_id)? {
            return Err("Assistant thread was deleted".into());
        }
        let ordinal: Option<i64> = connection
            .query_row(
                "SELECT MAX(ordinal) FROM assistant_thread_segments WHERE thread_id=?1",
                [thread_id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        let ordinal = match ordinal {
            Some(value) => value
                .checked_add(1)
                .ok_or("Assistant segment limit exceeded")?,
            None => 0,
        };
        write_all(connection, segment, true)?;
        connection
            .execute(
                "INSERT INTO assistant_thread_segments(thread_id,session_id,ordinal) VALUES(?1,?2,?3)",
                params![thread_id, segment.id, ordinal],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

pub fn create_topic(connection: &Connection, segment: &Session) -> Result<String, String> {
    let id = topic_id(&segment.id);
    atomic(connection, || {
        if !valid_thread_id(&id) {
            return Err("Invalid assistant thread identifier".into());
        }
        connection
            .execute("INSERT INTO assistant_threads(id) VALUES(?1)", [&id])
            .map_err(|e| e.to_string())?;
        append_segment(connection, &id, segment)?;
        Ok(id)
    })
}

/// Internal callers that produce complete standalone sessions still receive
/// a valid logical owner. The first segment fills Main; later sessions are
/// explicit topics unless the caller appends to an existing thread.
pub fn create_session(connection: &Connection, segment: &Session) -> Result<(), String> {
    atomic(connection, || {
        let main_empty: bool = connection
            .query_row(
                "SELECT NOT EXISTS(SELECT 1 FROM assistant_thread_segments WHERE thread_id=?1)",
                [MAIN_THREAD_ID],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if main_empty {
            append_segment(connection, MAIN_THREAD_ID, segment)
        } else {
            create_topic(connection, segment).map(|_| ())
        }
    })
}

pub fn delete_thread(connection: &Connection, thread_id: &str) -> Result<(), String> {
    if thread_id == MAIN_THREAD_ID {
        return Err("Main conversation cannot be deleted".into());
    }
    atomic(connection, || {
        for segment in thread_segments(connection, thread_id)? {
            super::delete_session(connection, &segment.id)?;
        }
        connection
            .execute("DELETE FROM assistant_threads WHERE id=?1", [thread_id])
            .map_err(|e| e.to_string())?;
        Ok(())
    })
}

// Indexed joins start from the small set of durable unresolved drafts.
// Shared references in one logical thread count once. This CTE is used by
// both the inexpensive badge counts and the full pending card projection.
// CROSS JOIN keeps the draft IDs outermost; unary + removes the column's
// TEXT affinity so SQLite can seek its untyped JSON expression index.
const PENDING_REFS: &str = "
WITH refs AS (
    SELECT m.session_id,d.id FROM capture_drafts d
        CROSS JOIN assistant_messages m INDEXED BY assistant_messages_capture
        ON json_extract(m.body,'$.capture_id')=+d.id
    UNION
    SELECT c.session_id,d.id FROM capture_drafts d
        CROSS JOIN assistant_composers c INDEXED BY assistant_composers_capture
        ON json_extract(c.body,'$.editing_capture')=+d.id
), captures AS (
    SELECT m.thread_id,m.session_id,r.id,
        ROW_NUMBER() OVER(PARTITION BY m.thread_id,r.id ORDER BY m.ordinal DESC) AS rank
    FROM refs r JOIN assistant_thread_segments m ON m.session_id=r.session_id
), edits AS (
    SELECT t.thread_id,a.segment_id AS session_id,a.message_id AS id,a.label
    FROM assistant_artifacts a JOIN assistant_tasks t ON t.id=a.task_id
    JOIN assistant_messages m ON m.session_id=a.segment_id AND json_extract(m.body,'$.id')=a.message_id
    WHERE a.kind='response' AND json_type(m.body,'$.exhibit.Edit.committed')='null'
), unsent AS (
    SELECT m.thread_id,m.session_id,c.body
    FROM assistant_composers c
    JOIN assistant_thread_segments m ON m.session_id=c.session_id
    WHERE trim(json_extract(c.body,'$.text'))<>'' OR json_array_length(c.body,'$.attachments')>0
       OR json_array_length(c.body,'$.workspace.outbox')>0
)";

/// Pending approvals, unresolved durable record drafts and unsent composer
/// drafts are separate actionable items. Text-only snippets never authorize
/// business writes; each item retains its actual owning segment and ID.
pub fn pending_items(connection: &Connection) -> Result<Vec<PendingItem>, String> {
    let sql = format!(
        "{PENDING_REFS}, items AS (
        SELECT m.thread_id,m.session_id,json_extract(p.body,'$.id') AS id,
            COALESCE(NULLIF(trim(CASE json_extract(p.body,'$.kind.kind')
                WHEN 'memory' THEN json_extract(p.body,'$.kind.text')
                WHEN 'capture' THEN json_extract(p.body,'$.kind.text')
                WHEN 'questions' THEN json_extract(p.body,'$.kind.request.questions[0].text')
                WHEN 'records' THEN json_extract(p.body,'$.kind.proposal.text')
                WHEN 'extension' THEN json_extract(p.body,'$.kind.proposal.package.manifest.name')
                END),''),s.title) AS title,s.updated_at_ms AS updated
        FROM assistant_proposals p
        JOIN assistant_thread_segments m ON m.session_id=p.session_id
        JOIN assistant_sessions s ON s.id=p.session_id
        UNION ALL
        SELECT c.thread_id,c.session_id,c.id,
            COALESCE(NULLIF(trim(json_extract(d.body,'$.input')),''),s.title),s.updated_at_ms
        FROM captures c JOIN capture_drafts d ON d.id=c.id
        JOIN assistant_sessions s ON s.id=c.session_id WHERE c.rank=1
        UNION ALL
        SELECT e.thread_id,e.session_id,e.id,e.label,s.updated_at_ms
        FROM edits e JOIN assistant_sessions s ON s.id=e.session_id
        UNION ALL
        SELECT u.thread_id,u.session_id,u.session_id,
            COALESCE(NULLIF(trim(json_extract(u.body,'$.text')),''),s.title),s.updated_at_ms
        FROM unsent u JOIN assistant_sessions s ON s.id=u.session_id
    ) SELECT thread_id,session_id,id,substr(title,1,160) FROM items
       ORDER BY updated DESC,thread_id,session_id,id"
    );
    let mut query = connection.prepare(&sql).map_err(|e| e.to_string())?;
    query
        .query_map([], |row| {
            Ok(PendingItem {
                thread_id: row.get(0)?,
                segment_id: row.get(1)?,
                id: row.get(2)?,
                title: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

/// Aggregate headers and counts without materializing every segment or
/// pending title. Model checkpoints can refresh these badges without
/// reading provider history or parsing the display transcript.
pub fn threads(connection: &Connection) -> Result<Vec<ThreadSummary>, String> {
    let sql = format!(
        "{PENDING_REFS}, counts AS (
        SELECT thread_id,COUNT(*) AS pending FROM (
            SELECT m.thread_id FROM assistant_proposals p
                JOIN assistant_thread_segments m ON m.session_id=p.session_id
            UNION ALL SELECT thread_id FROM captures WHERE rank=1
            UNION ALL SELECT thread_id FROM edits
            UNION ALL SELECT thread_id FROM unsent
        ) GROUP BY thread_id
    ), bounds AS (
        SELECT m.thread_id,MIN(m.ordinal) AS first,MAX(m.ordinal) AS head,
            MAX(s.updated_at_ms) AS updated,MAX(s.status='running') AS running
        FROM assistant_thread_segments m JOIN assistant_sessions s ON s.id=m.session_id
        GROUP BY m.thread_id
    ) SELECT t.id,f.title,h.id,h.status,COALESCE(b.updated,0),COALESCE(b.running,0),
             COALESCE(c.pending,0)
      FROM assistant_threads t LEFT JOIN bounds b ON b.thread_id=t.id
      LEFT JOIN assistant_thread_segments fm ON fm.thread_id=t.id AND fm.ordinal=b.first
      LEFT JOIN assistant_sessions f ON f.id=fm.session_id
      LEFT JOIN assistant_thread_segments hm ON hm.thread_id=t.id AND hm.ordinal=b.head
      LEFT JOIN assistant_sessions h ON h.id=hm.session_id
      LEFT JOIN counts c ON c.thread_id=t.id
      ORDER BY (t.id=?1) DESC,b.updated DESC,t.id"
    );
    let mut query = connection.prepare(&sql).map_err(|e| e.to_string())?;
    query
        .query_map([MAIN_THREAD_ID], |row| {
            let id: String = row.get(0)?;
            let main = id == MAIN_THREAD_ID;
            let title = if main {
                "Main".into()
            } else {
                row.get::<_, Option<String>>(1)?
                    .ok_or(rusqlite::Error::InvalidQuery)?
            };
            let status = if row.get::<_, bool>(5)? {
                Status::Running
            } else {
                row.get::<_, Option<String>>(3)?
                    .map(|s| parse_status(&s))
                    .transpose()?
                    .unwrap_or_default()
            };
            Ok(ThreadSummary {
                id,
                title,
                main,
                status,
                active_segment: row.get(2)?,
                updated_at_ms: row.get(4)?,
                pending_count: usize::try_from(row.get::<_, i64>(6)?)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?,
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

/// Literal substring search over owner-visible transcript text. SQLite scans
/// the bounded message inventory; provider/tool history is never searched.
pub fn search_messages(connection: &Connection, query: &str) -> Result<Vec<SearchHit>, String> {
    search(connection, None, query)
}

/// The owner can browse the full timeline. A service sees only the continuous
/// span authorized for the receiving segment.
struct Span<'a> {
    thread: &'a str,
    first: i64,
    current: i64,
}

fn destination_span<'a>(
    db: &Connection,
    thread: &'a str,
    segment: &str,
    target: &str,
) -> Result<Span<'a>, String> {
    let current: i64 = db
        .query_row(
            "SELECT ordinal FROM assistant_thread_segments WHERE thread_id=?1 AND session_id=?2",
            params![thread, segment],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    let mut first = current;
    if current > 0 {
        let mut query=db.prepare(
            "SELECT m.ordinal,json_extract(r.body,'$.model_target') FROM assistant_thread_segments m
            JOIN assistant_runs r ON r.session_id=m.session_id
            WHERE m.thread_id=?1 AND m.ordinal<?2 ORDER BY m.ordinal DESC"
        ).map_err(|e|e.to_string())?;
        let rows = query
            .query_map(params![thread, current], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (ordinal, source) = row.map_err(|e| e.to_string())?;
            if !source
                .as_deref()
                .is_some_and(|src| crate::features::assistant::access::can_read(target, src))
            {
                break;
            }
            first = ordinal;
        }
    }
    Ok(Span {
        thread,
        first,
        current,
    })
}

pub fn search_thread_messages(
    connection: &Connection,
    segment: &str,
    query: &str,
) -> Result<Vec<SearchHit>, String> {
    let (thread, target): (String, Option<String>) = connection.query_row(
        "SELECT m.thread_id,json_extract(r.body,'$.model_target') FROM assistant_thread_segments m
        JOIN assistant_runs r ON m.session_id=r.session_id WHERE m.session_id=?1",
        [segment], |r| Ok((r.get(0)?, r.get(1)?))
    ).map_err(|e| e.to_string())?;
    let Some(target) = target else {
        return Ok(Vec::new());
    };
    search(
        connection,
        Some(destination_span(connection, &thread, segment, &target)?),
        query,
    )
}

fn search(
    connection: &Connection,
    span: Option<Span<'_>>,
    query: &str,
) -> Result<Vec<SearchHit>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    if query.chars().take(501).count() > 500 {
        return Err("Assistant search query is too long".into());
    }
    let (thread_id, first, current) = span.map_or((None, 0, i64::MAX), |s| {
        (Some(s.thread), s.first, s.current)
    });
    let sql = "WITH candidates AS (
            SELECT m.thread_id,m.session_id,m.ordinal,r.position,
                json_extract(r.body,'$.id') AS message_id,
                json_extract(r.body,'$.text') AS text,
                COALESCE(json_extract(r.body,'$.role'),'user') AS role,
                COALESCE(json_extract(r.body,'$.created_at_ms'),0) AS created,
                instr(lower(json_extract(r.body,'$.text')),lower(?1)) AS match_at
            FROM assistant_messages r JOIN assistant_thread_segments m ON m.session_id=r.session_id
            WHERE (?2 IS NULL OR m.thread_id=?2) AND m.ordinal BETWEEN ?3 AND ?4
        ), hits AS (
            SELECT *,MAX(1,match_at-48) AS snippet_start
            FROM candidates WHERE match_at>0
            ORDER BY created DESC,thread_id,ordinal DESC,position DESC LIMIT 100
        ) SELECT thread_id,session_id,message_id,
            (CASE WHEN snippet_start>1 THEN '…' ELSE '' END)
            || substr(text,snippet_start,length(?1)+96)
            || (CASE WHEN snippet_start+length(?1)+96<=length(text) THEN '…' ELSE '' END),
            created,role FROM hits
            ORDER BY created DESC,thread_id,ordinal DESC,position DESC";
    let mut statement = connection.prepare(sql).map_err(|e| e.to_string())?;
    statement
        .query_map(params![query, thread_id, first, current], |row| {
            Ok(SearchHit {
                thread_id: row.get(0)?,
                segment_id: row.get(1)?,
                message_id: row.get(2)?,
                text: row.get(3)?,
                created_at_ms: row.get(4)?,
                role: match row.get::<_, String>(5)?.as_str() {
                    "user" => Role::User,
                    "assistant" => Role::Assistant,
                    "tool" => Role::Tool,
                    _ => return Err(rusqlite::Error::InvalidQuery),
                },
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}

/// Resume the first uncovered archive after the most recent checked
/// summary. Load at most one native transcript, never the entire thread.
pub fn earlier_context(
    connection: &Connection,
    thread: &str,
    segment: &str,
    target: &str,
) -> Result<navi_assistant::EarlierContext, String> {
    let span = destination_span(connection, thread, segment, target)?;
    let mut context = navi_assistant::EarlierContext::default();
    if span.first == span.current {
        return Ok(context);
    }
    let mut query = connection
        .prepare(
            "SELECT m.session_id,json_extract(r.body,'$.context_summary.text'),
                COALESCE(json_extract(r.body,'$.context_summary.covered_messages'),0),
                CASE WHEN json_extract(r.body,'$.model_target')=?4 THEN
                    (SELECT count(*) FROM assistant_history h WHERE h.session_id=m.session_id)
                END
         FROM assistant_thread_segments m JOIN assistant_runs r ON r.session_id=m.session_id
         WHERE m.thread_id=?1 AND m.ordinal >= ?2 AND m.ordinal < ?3
         ORDER BY m.ordinal DESC",
        )
        .map_err(|e| e.to_string())?;
    let mut pending = None;
    let mut native = true;
    let rows = query
        .query_map(params![thread, span.first, span.current, target], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, u32>(2)?,
                row.get::<_, Option<u32>>(3)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (id, summary, covered, total) = row.map_err(|e| e.to_string())?;
        // Only contiguous turns of this exact model can enter native compaction.
        // Other allowed destinations contribute inert summaries and excerpts.
        native &= total.is_some();
        if native && total.is_some_and(|count| count > covered) {
            pending = Some((id, covered));
        }
        if summary.is_some() {
            context.summary = summary;
            break;
        }
    }
    if let Some((id, covered)) = pending {
        let archived = session(connection, &id)?.ok_or("session_missing")?;
        context.segment_id = id;
        context.covered = covered as usize;
        context.history = archived.history;
    }
    Ok(context)
}

pub fn recent_transcript(
    connection: &Connection,
    thread_id: &str,
    before_segment_id: &str,
    target: &str,
    limit: usize,
) -> Result<Vec<Message>, String> {
    let span = destination_span(connection, thread_id, before_segment_id, target)?;
    let mut query = connection
        .prepare(
            "SELECT r.body FROM assistant_messages r
         JOIN assistant_thread_segments m ON m.session_id=r.session_id
         WHERE m.thread_id=?1 AND m.ordinal>=?2 AND m.ordinal<?3
         ORDER BY m.ordinal DESC,r.position DESC LIMIT ?4",
        )
        .map_err(|e| e.to_string())?;
    let mut messages = query
        .query_map(
            params![thread_id, span.first, span.current, limit.min(80) as i64],
            |row| row.get::<_, String>(0),
        )
        .map_err(|e| e.to_string())?
        .map(|body| {
            let body = body.map_err(|e| e.to_string())?;
            if body.len() > MAX_SESSION_BYTES {
                return Err("Assistant message is too large".into());
            }
            serde_json::from_str(&body).map_err(|e| e.to_string())
        })
        .collect::<Result<Vec<Message>, String>>()?;
    messages.reverse();
    Ok(messages)
}

#[derive(Debug, Clone, PartialEq)]
pub struct HistoryRow {
    pub segment_id: String,
    pub position: usize,
    pub message: Message,
}

/// Page only durable display rows before the cursor in the same logical
/// thread. A missing position means the whole cursor segment is excluded.
pub fn history_before(
    connection: &Connection,
    segment_id: &str,
    position: Option<usize>,
    limit: usize,
) -> Result<Vec<HistoryRow>, String> {
    let position = position
        .map(|p| i64::try_from(p).map_err(|_| "Invalid assistant history cursor"))
        .transpose()?;
    let mut query=connection.prepare(
        "WITH cursor AS (SELECT thread_id,ordinal FROM assistant_thread_segments WHERE session_id=?1)
         SELECT m.session_id,r.position,r.body,s.updated_at_ms
         FROM cursor c JOIN assistant_thread_segments m ON m.thread_id=c.thread_id
         JOIN assistant_messages r ON r.session_id=m.session_id
         JOIN assistant_sessions s ON s.id=m.session_id
         WHERE m.ordinal<c.ordinal OR (m.ordinal=c.ordinal AND ?2 IS NOT NULL AND r.position<?2)
         ORDER BY m.ordinal DESC,r.position DESC LIMIT ?3"
    ).map_err(|e|e.to_string())?;
    let mut rows = query
        .query_map(
            params![segment_id, position, limit.min(100) as i64],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            },
        )
        .map_err(|e| e.to_string())?
        .map(|row| {
            let (segment_id, position, body, updated) = row.map_err(|e| e.to_string())?;
            if !valid_id(&segment_id)
                || !(0..MAX_MESSAGES as i64).contains(&position)
                || body.len() > MAX_SESSION_BYTES
            {
                return Err("Invalid assistant history row".into());
            }
            let message: Message = serde_json::from_str(&body).map_err(|e| e.to_string())?;
            if !valid_message_shape(&message) || message.created_at_ms > updated {
                return Err("Invalid assistant history message".into());
            }
            Ok(HistoryRow {
                segment_id,
                position: position as usize,
                message,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    rows.reverse();
    Ok(rows)
}

/// The table lists alone cannot protect a forged backup schema without its
/// original constraints. Check membership, ownership and order explicitly.
pub(super) fn validate_thread_inventory(connection: &Connection) -> Result<(), String> {
    let malformed: bool = connection.query_row(
        "SELECT
           (SELECT COUNT(*) FROM assistant_threads WHERE id='assistant:main')<>1
           OR (SELECT COUNT(*) FROM assistant_threads)>?1
           OR EXISTS(SELECT 1 FROM assistant_threads GROUP BY id HAVING COUNT(*)<>1)
           OR EXISTS(SELECT 1 FROM assistant_threads t WHERE t.id<>'assistant:main'
                    AND NOT EXISTS(SELECT 1 FROM assistant_thread_segments m WHERE m.thread_id=t.id))
           OR EXISTS(SELECT 1 FROM assistant_sessions s WHERE
                    (SELECT COUNT(*) FROM assistant_thread_segments m WHERE m.session_id=s.id)<>1)
           OR EXISTS(SELECT 1 FROM assistant_thread_segments m
                     LEFT JOIN assistant_threads t ON t.id=m.thread_id
                     LEFT JOIN assistant_sessions s ON s.id=m.session_id
                     WHERE s.id IS NULL OR t.id IS NULL OR typeof(m.ordinal)<>'integer' OR m.ordinal<0)
           OR EXISTS(SELECT 1 FROM assistant_thread_segments GROUP BY thread_id,ordinal HAVING COUNT(*)<>1)",
        [MAX_SESSIONS + 1],
        |row| row.get(0),
    ).map_err(|e| e.to_string())?;
    if malformed {
        return Err("Invalid assistant thread membership".into());
    }
    let mut query = connection
        .prepare("SELECT id FROM assistant_threads")
        .map_err(|e| e.to_string())?;
    for id in query
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?
    {
        if !valid_thread_id(&id.map_err(|e| e.to_string())?) {
            return Err("Invalid assistant thread identifier".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPTURE_SCHEMA: &str = "CREATE TABLE capture_drafts(id TEXT PRIMARY KEY NOT NULL,created_at_ms INTEGER,body TEXT);";

    fn connection() -> Connection {
        navi_storage::memory(&[
            SCHEMA,
            NORMALIZED_SCHEMA,
            MEMORY_SCHEMA,
            CAPTURE_SCHEMA,
            THREAD_SCHEMA,
            TASK_SCHEMA,
        ])
        .unwrap()
    }

    fn segment(id: &str, time: i64, text: &str) -> Session {
        Session {
            id: id.into(),
            title: text.into(),
            model_target: Some("local".into()),
            created_at_ms: time,
            updated_at_ms: time,
            messages: vec![Message {
                id: format!("message-{id}"),
                role: Role::User,
                text: text.into(),
                created_at_ms: time,
                ..Message::default()
            }],
            ..Session::default()
        }
    }

    #[test]
    fn migration_keeps_latest_as_main_and_all_historical_rows() {
        let mut connection =
            navi_storage::memory(&[SCHEMA, NORMALIZED_SCHEMA, MEMORY_SCHEMA, CAPTURE_SCHEMA])
                .unwrap();
        let mut older = segment("older", 1, "Earlier subject");
        older.pending.push(PendingAction {
            id: "memory-proposal".into(),
            kind: PendingKind::Memory {
                rule: None,
                text: "Check the receipt".into(),
            },
        });
        let mut newer = segment("recent", 4, "Recent conversation");
        newer.composer = "Partly typed message".into();
        let memory = Memory {
            rule: None,
            preference: false,
            revision: "fixture".into(),
            valid_from: "1970-01-01".parse().unwrap(),
            id: "owner-memory".into(),
            text: "Approved memory".into(),
            thread: None,
            through: None,
            source_session: Some(older.id.clone()),
            updated_at_ms: 7,
        };
        write_all(&connection, &older, true).unwrap();
        write_all(&connection, &newer, true).unwrap();
        append_memory(
            &connection,
            None,
            &memory,
            crate::features::assistant::memory::model::Operation::Create,
        )
        .unwrap();
        navi_storage::migrate(
            &mut connection,
            &[
                SCHEMA,
                NORMALIZED_SCHEMA,
                MEMORY_SCHEMA,
                CAPTURE_SCHEMA,
                THREAD_SCHEMA,
                TASK_SCHEMA,
            ],
        )
        .unwrap();

        assert_eq!(
            thread_for_session(&connection, &newer.id)
                .unwrap()
                .as_deref(),
            Some(MAIN_THREAD_ID)
        );
        assert_eq!(
            thread_for_session(&connection, &older.id)
                .unwrap()
                .as_deref(),
            Some("topic:older")
        );
        let index = threads(&connection).unwrap();
        assert_eq!(index.len(), 2);
        assert!(index[0].main);
        assert_eq!(index[0].pending_count, 1);
        assert_eq!(index[1].title, older.title);
        assert_eq!(index[1].pending_count, 1);
        assert_eq!(session(&connection, &older.id).unwrap(), Some(older));
        assert_eq!(session(&connection, &newer.id).unwrap(), Some(newer));
        assert_eq!(memories(&connection).unwrap(), [memory]);
        validate(&connection).unwrap();
    }

    #[test]
    fn first_session_and_nested_append_are_atomic_and_permanent_main_is_not_deletable() {
        let connection = connection();
        let empty = threads(&connection).unwrap();
        assert_eq!(empty.len(), 1);
        assert!(empty[0].main);
        assert!(empty[0].active_segment.is_none());
        let first = segment("first", 1, "Main starting message");
        create_session(&connection, &first).unwrap();
        let mut next = segment("second", 2, "New bounded context");
        let tx = connection.unchecked_transaction().unwrap();
        append_segment(&tx, MAIN_THREAD_ID, &next).unwrap();
        assert_eq!(thread_segments(&tx, MAIN_THREAD_ID).unwrap().len(), 2);
        tx.rollback().unwrap();
        assert!(session(&connection, &next.id).unwrap().is_none());
        assert_eq!(
            thread_segments(&connection, MAIN_THREAD_ID).unwrap().len(),
            1
        );
        next.title.clear();
        assert!(append_segment(&connection, MAIN_THREAD_ID, &next).is_err());
        next.title = "New bounded context".into();
        append_segment(&connection, MAIN_THREAD_ID, &next).unwrap();
        assert!(delete_thread(&connection, MAIN_THREAD_ID).is_err());
        let headers = thread_segments(&connection, MAIN_THREAD_ID).unwrap();
        assert_eq!(
            headers.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(),
            ["first", "second"]
        );
        assert_eq!(
            threads(&connection).unwrap()[0].active_segment.as_deref(),
            Some("second")
        );
        let previous =
            recent_transcript(&connection, MAIN_THREAD_ID, &next.id, "local", 20).unwrap();
        assert_eq!(previous, first.messages);
        assert!(
            recent_transcript(&connection, MAIN_THREAD_ID, &first.id, "local", 20)
                .unwrap()
                .is_empty()
        );
        let topic = create_topic(&connection, &segment("topic1", 3, "A topic")).unwrap();
        assert_eq!(topic, "topic:topic1");
        delete_thread(&connection, &topic).unwrap();
        assert_eq!(threads(&connection).unwrap().len(), 1);
        validate(&connection).unwrap();
    }

    #[test]
    fn pending_counts_are_exact_across_segments_and_search_scope_applies_before_limit() {
        let connection = connection();
        let mut first = segment("first", 1, "needle");
        first.composer = "Unsent thought".into();
        first.pending.push(PendingAction {
            id: "memory".into(),
            kind: PendingKind::Memory {
                rule: None,
                text: "Review preference".into(),
            },
        });
        first.messages[0].capture_id = Some("capture-1".into());
        create_session(&connection, &first).unwrap();
        let mut next = segment("second", 2, "Later context");
        next.messages[0].capture_id = Some("capture-1".into());
        append_segment(&connection, MAIN_THREAD_ID, &next).unwrap();
        let draft = Draft {
            id: "capture-1".into(),
            created_at_ms: 1,
            input: "Lunch".into(),
            correction: String::new(),
            photo: None,
            attachments: Vec::new(),
            answers: Vec::new(),
            records: Vec::new(),
            evidence: Vec::new(),
            question: String::new(),
            transcript: Vec::new(),
            status: crate::features::capture::model::Status::Editing,
            model: String::new(),
            extension_origin: None,
            legacy_meal: None,
        };
        connection
            .execute(
                "INSERT INTO capture_drafts VALUES(?1,?2,?3)",
                params![
                    draft.id,
                    draft.created_at_ms,
                    serde_json::to_string(&draft).unwrap()
                ],
            )
            .unwrap();
        let pending = pending_items(&connection).unwrap();
        assert_eq!(pending.len(), 3);
        assert!(
            pending
                .iter()
                .any(|p| p.id == "capture-1" && p.segment_id == "second")
        );
        assert!(
            pending
                .iter()
                .any(|p| p.id == "first" && p.title == "Unsent thought")
        );
        assert_eq!(
            threads(&connection).unwrap()[0].pending_count,
            pending.len()
        );

        let mut other = segment("other", 200, "Noise topic");
        other.messages = (0..101)
            .map(|i| Message {
                id: format!("noise-{i}"),
                role: Role::User,
                text: format!("needle {i}"),
                created_at_ms: i + 10,
                ..Message::default()
            })
            .collect();
        create_topic(&connection, &other).unwrap();
        assert_eq!(search_messages(&connection, "needle").unwrap().len(), 100);
        let hits = search_thread_messages(&connection, &next.id, "Needle").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].segment_id, first.id);
        assert_eq!(hits[0].message_id, first.messages[0].id);
        assert!(search_messages(&connection, "%").unwrap().is_empty());
        validate_conversation_drafts(&connection).unwrap();
    }

    #[test]
    fn search_returns_a_bounded_excerpt_at_the_actual_unicode_match() {
        let connection = connection();
        let phrase = "账".repeat(500);
        let mut original = segment("main-first", 1, "Long message");
        original.messages[0].text = format!("{}{}{}", "前".repeat(1000), phrase, "后".repeat(1000));
        create_session(&connection, &original).unwrap();
        let hits = search_messages(&connection, &phrase).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].message_id, original.messages[0].id);
        assert!(hits[0].text.contains(&phrase));
        assert!(hits[0].text.starts_with('…') && hits[0].text.ends_with('…'));
        assert!(hits[0].text.chars().count() <= 598);
        assert!(search_messages(&connection, &(phrase + "账")).is_err());
    }

    #[test]
    fn membership_validation_rejects_unowned_segments_and_empty_topics() {
        let connection = connection();
        let first = segment("first", 1, "Start");
        create_session(&connection, &first).unwrap();
        connection
            .execute("DELETE FROM assistant_thread_segments", [])
            .unwrap();
        assert!(validate(&connection).is_err());
        connection
            .execute(
                "INSERT INTO assistant_thread_segments VALUES(?1,?2,0)",
                params![MAIN_THREAD_ID, first.id],
            )
            .unwrap();
        connection
            .execute("INSERT INTO assistant_threads VALUES('topic:empty')", [])
            .unwrap();
        assert!(validate(&connection).is_err());
    }
}
