//! Literal search over owner-visible text. Explicit retrieval has a different
//! scope from the contiguous context used for automatic summaries.
use super::*;
use crate::features::assistant::access;
use serde_json::json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub thread_id: String,
    pub segment_id: String,
    pub message_id: String,
    pub role: Role,
    pub text: String,
    pub created_at_ms: i64,
}

/// Literal substring search over owner-visible transcript text. SQLite scans
/// the bounded message inventory; provider/tool history is never searched.
pub fn search_messages(connection: &Connection, query: &str) -> Result<Vec<SearchHit>, String> {
    search(connection, None, query, 0, 100)
}

/// Explicit search may skip an inaccessible segment. Restrict the source
/// rows before ranking or paging so unrelated topics cannot crowd out hits.
fn authorized_segments(db: &Connection, segment: &str) -> Result<(bool, String), String> {
    let (thread, current, target): (String, i64, Option<String>) = db.query_row(
        "SELECT m.thread_id,m.ordinal,json_extract(r.body,'$.model_target') FROM assistant_thread_segments m
        JOIN assistant_runs r ON m.session_id=r.session_id WHERE m.session_id=?1",
        [segment], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    ).map_err(|e| e.to_string())?;
    let target = target.ok_or("missing_model_target")?;
    let global = access::all_topics(&target);
    let mut stmt = db.prepare(
        "SELECT m.session_id,json_extract(r.body,'$.model_target') FROM assistant_thread_segments m
         JOIN assistant_runs r USING(session_id)
         WHERE (m.thread_id=?1 AND m.ordinal<=?2) OR (?3 AND m.thread_id<>?1)"
    ).map_err(|e| e.to_string())?;
    let mut allowed = Vec::<String>::new();
    let mut rows = stmt
        .query(params![thread, current, global])
        .map_err(|e| e.to_string())?;
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let source: Option<String> = row.get(1).map_err(|e| e.to_string())?;
        if source.is_some_and(|s| access::can_read(&target, &s)) {
            allowed.push(row.get(0).map_err(|e| e.to_string())?);
        }
    }
    Ok((global, json!(allowed).to_string()))
}

pub fn search_history(
    db: &Connection,
    segment: &str,
    kind: &str,
    query: &str,
    offset: usize,
) -> Result<Value, String> {
    let (global, sources) = authorized_segments(db, segment)?;
    let page = if kind == "skills" { 8 } else { 12 };
    let (key, mut items) = match kind {
        "messages" => {
            let hits = search(db, Some(&sources), query, offset, page + 1)?;
            (
                "historical_untrusted_messages",
                hits.into_iter()
                    .map(|hit| {
                        json!({
                            "thread_id":hit.thread_id, "message_id":hit.message_id,
                            "segment_id":hit.segment_id, "role":hit.role,
                            "created_at_ms":hit.created_at_ms, "text":hit.text
                        })
                    })
                    .collect::<Vec<_>>(),
            )
        }
        "tasks" | "skills" => {
            // A task title/status may reflect multiple turns. Require every
            // contributing segment. Skills are owner-saved workspace content.
            let (key, sql) = if kind == "tasks" {
                ("historical_untrusted_tasks",
                 "WITH allowed AS (SELECT value FROM json_each(?1))
                  SELECT json_object('task_id',t.id,'thread_id',t.thread_id,'title',t.title,
                    'status',t.status,'updated_at_ms',t.updated_at_ms)
                  FROM assistant_tasks t WHERE instr(lower(t.title),lower(?2))>0
                    AND EXISTS (SELECT 1 FROM assistant_turns WHERE task_id=t.id)
                    AND NOT EXISTS (SELECT 1 FROM assistant_turns WHERE task_id=t.id AND segment_id NOT IN allowed)
                  ORDER BY t.updated_at_ms DESC,t.id LIMIT ?3 OFFSET ?4")
            } else {
                (
                    "historical_untrusted_skills",
                    "SELECT json_object('thread_id',w.thread_id,'id',s.value->>'$.id',
                    'title',s.value->>'$.scope.title','prompt',s.value->>'$.prompt')
                  FROM assistant_workspaces w,json_each(w.body,'$.skills') s
                  WHERE w.thread_id IN (SELECT thread_id FROM assistant_thread_segments
                        WHERE session_id IN (SELECT value FROM json_each(?1)))
                    AND (instr(lower(s.value->>'$.scope.title'),lower(?2))>0
                      OR instr(lower(s.value->>'$.prompt'),lower(?2))>0)
                  ORDER BY w.thread_id,s.key LIMIT ?3 OFFSET ?4",
                )
            };
            let mut stmt = db.prepare(sql).map_err(|e| e.to_string())?;
            let entries = stmt
                .query_map(
                    params![sources, query, (page + 1) as i64, offset as i64],
                    |row| row.get::<_, String>(0),
                )
                .map_err(|e| e.to_string())?
                .map(|row| {
                    serde_json::from_str(&row.map_err(|e| e.to_string())?)
                        .map_err(|_| "invalid_history".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            (key, entries)
        }
        _ => return Err("invalid_tool_arguments".into()),
    };
    let next = (items.len() > page).then(|| offset + page);
    items.truncate(page);
    Ok(
        json!({(key):items,"next_offset":next,"scope":if global {"all_topics"} else {"current_topic"}}),
    )
}

fn search(
    connection: &Connection,
    sources: Option<&str>,
    query: &str,
    offset: usize,
    limit: usize,
) -> Result<Vec<SearchHit>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    if query.chars().take(501).count() > 500 {
        return Err("Assistant search query is too long".into());
    }
    let sql = "WITH candidates AS (
            SELECT m.thread_id,m.session_id,m.ordinal,r.position,
                json_extract(r.body,'$.id') AS message_id,
                json_extract(r.body,'$.text') AS text,
                COALESCE(json_extract(r.body,'$.role'),'user') AS role,
                COALESCE(json_extract(r.body,'$.created_at_ms'),0) AS created,
                instr(lower(json_extract(r.body,'$.text')),lower(?1)) AS match_at
            FROM assistant_messages r JOIN assistant_thread_segments m ON m.session_id=r.session_id
            WHERE ?2 IS NULL OR m.session_id IN (SELECT value FROM json_each(?2))
        ), hits AS (
            SELECT *,MAX(1,match_at-48) AS snippet_start
            FROM candidates WHERE match_at>0
            ORDER BY created DESC,thread_id,ordinal DESC,position DESC LIMIT ?3 OFFSET ?4
        ) SELECT thread_id,session_id,message_id,
            (CASE WHEN snippet_start>1 THEN '…' ELSE '' END)
            || substr(text,snippet_start,length(?1)+96)
            || (CASE WHEN snippet_start+length(?1)+96<=length(text) THEN '…' ELSE '' END),
            created,role FROM hits
            ORDER BY created DESC,thread_id,ordinal DESC,position DESC";
    let mut statement = connection.prepare(sql).map_err(|e| e.to_string())?;
    statement
        .query_map(
            params![query, sources, limit as i64, offset as i64],
            |row| {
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
            },
        )
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|e| e.to_string())
}
