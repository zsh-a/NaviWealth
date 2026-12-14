//! The current view is read-only. A transaction appends one full snapshot
//! per confirmed change; only permanent forgetting deletes a stream.
use super::*;
use crate::features::assistant::memory::model::{Operation, Version};

const MAX_MEMORY_BYTES: usize = 16 * 1024;
const MAX_MEMORIES: i64 = 1_000;

fn validate_memory(memory: &Memory) -> Result<(), String> {
    if !valid_id(&memory.id)
        || memory
            .rule
            .as_ref()
            .is_some_and(|r| !memory.preference || !r.valid())
        || !valid_id(&memory.revision)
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

fn decode(body: String) -> Result<Memory, String> {
    if body.len() > MAX_MEMORY_BYTES {
        return Err("Assistant memory is too large".into());
    }
    let m: Memory = serde_json::from_str(&body).map_err(|_| "Invalid assistant memory")?;
    validate_memory(&m)?;
    Ok(m)
}

pub fn memories(c: &Connection) -> Result<Vec<Memory>, String> {
    read_heads(
        c,
        "SELECT body FROM assistant_memories ORDER BY updated_at_ms DESC, id LIMIT ?1",
    )
}

pub fn revoked_memories(c: &Connection) -> Result<Vec<Memory>, String> {
    read_heads(
        c,
        "SELECT body FROM assistant_memory_versions v
        WHERE operation='revoke' AND version=(
            SELECT max(version) FROM assistant_memory_versions WHERE memory_id=v.memory_id)
        ORDER BY recorded_at_ms DESC, memory_id LIMIT ?1",
    )
}

fn read_heads(c: &Connection, sql: &str) -> Result<Vec<Memory>, String> {
    let mut query = c.prepare(sql).map_err(|e| e.to_string())?;
    let rows = query
        .query_map([MAX_MEMORIES + 1], |row| row.get(0))
        .map_err(|e| e.to_string())?;
    let mut result = Vec::new();
    for row in rows {
        result.push(decode(row.map_err(|e| e.to_string())?)?);
        if result.len() > MAX_MEMORIES as usize {
            return Err("Too many assistant memories".into());
        }
    }
    Ok(result)
}

pub(crate) fn memory_history(c: &Connection, id: &str) -> Result<Vec<Version>, String> {
    let mut q = c
        .prepare(
            "SELECT version, operation, body FROM assistant_memory_versions
        WHERE memory_id=?1 ORDER BY version DESC",
        )
        .map_err(|e| e.to_string())?;
    q.query_map([id], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?)))
        .map_err(|e| e.to_string())?
        .map(|row| {
            let (number, name, body) = row.map_err(|e| e.to_string())?;
            Ok(Version {
                number,
                operation: Operation::parse(&name)?,
                memory: decode(body)?,
            })
        })
        .collect()
}

pub(crate) fn check_head(c: &Connection, expected: &Memory) -> Result<(i64, Operation), String> {
    let head = c
        .query_row(
            "SELECT version, operation, body FROM assistant_memory_versions
        WHERE memory_id=?1 ORDER BY version DESC LIMIT 1",
            [&expected.id],
            |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)),
        )
        .optional()
        .map_err(|_| "assistant_storage")?;
    if let Some((version, name, body)) = head
        && decode(body)? == *expected
    {
        return Ok((version, Operation::parse(&name)?));
    }
    Err("memory_changed".into())
}

fn allowed(previous: Option<Operation>, next: Operation) -> bool {
    match previous {
        None => next == Operation::Create,
        Some(Operation::Revoke) => next == Operation::Restore,
        Some(_) => next != Operation::Create,
    }
}

/// The caller owns the transaction, including consumption of the proposal.
pub(crate) fn append_memory(
    c: &Connection,
    previous: Option<&Memory>,
    next: &Memory,
    op: Operation,
) -> Result<(), String> {
    validate_memory(next)?;
    let (number, last) = if let Some(old) = previous {
        let (n, last) = check_head(c, old)?;
        if old.id != next.id || old.updated_at_ms > next.updated_at_ms {
            return Err("Inconsistent memory revision".into());
        }
        (n + 1, Some(last))
    } else {
        let count: i64 = c
            .query_row(
                "SELECT count(DISTINCT memory_id) FROM assistant_memory_versions",
                [],
                |r| r.get(0),
            )
            .map_err(|_| "assistant_storage")?;
        if count >= MAX_MEMORIES {
            return Err("memory_limit".into());
        }
        (1, None)
    };
    if !allowed(last, op) {
        return Err("Invalid memory transition".into());
    }
    let body = encode(next, MAX_MEMORY_BYTES)?;
    c.execute(
        "INSERT INTO assistant_memory_versions(memory_id,version,operation,schema_version,body)
        VALUES(?1,?2,?3,1,?4)",
        params![next.id, number, op.name(), body],
    )
    .map_err(|_| "assistant_storage")?;
    Ok(())
}

pub(crate) fn forget_memory(c: &Connection, expected: &Memory) -> Result<(), String> {
    check_head(c, expected)?;
    c.execute(
        "DELETE FROM assistant_memory_versions WHERE memory_id=?1",
        [&expected.id],
    )
    .map_err(|_| "assistant_storage")?;
    Ok(())
}

/// Stream over every snapshot, including superseded and revoked ones. Never
/// rely on a backup's view, generated columns or constraints for validation.
pub(super) fn validate_versions(c: &Connection) -> Result<(), String> {
    let mut q = c
        .prepare(
            "SELECT memory_id, version, operation, schema_version,
        CASE WHEN length(CAST(body AS BLOB))<=?1 THEN body END
        FROM assistant_memory_versions ORDER BY memory_id, version",
        )
        .map_err(|e| e.to_string())?;
    let rows = q
        .query_map([MAX_MEMORY_BYTES as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get(4)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut count = 0;
    let mut prev: Option<Version> = None;
    for row in rows {
        let (id, number, name, schema, body) = row.map_err(|e| e.to_string())?;
        let memory = decode(body)?;
        let operation = Operation::parse(&name)?;
        let last = prev.as_ref().filter(|v| v.memory.id == id);
        if last.is_none() {
            count += 1;
        }
        if schema != 1
            || id != memory.id
            || count > MAX_MEMORIES
            || number != last.map_or(1, |v| v.number + 1)
            || !allowed(last.map(|v| v.operation), operation)
            || last.is_some_and(|v| v.memory.updated_at_ms > memory.updated_at_ms)
        {
            return Err("Inconsistent memory history".into());
        }
        prev = Some(Version {
            number,
            operation,
            memory,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::assistant::memory::as_of;

    #[test]
    fn revisions_distinguish_effective_time_recording_time_and_revocation() {
        let c = navi_storage::memory(&[SCHEMA, MEMORY_SCHEMA]).unwrap();
        let snapshot = |n, text: &str, day: &str| Memory {
            id: "coffee".into(),
            revision: format!("r{n}"),
            updated_at_ms: n,
            valid_from: day.parse().unwrap(),
            text: text.into(),
            rule: None,
            preference: false,
            source_session: None,
            thread: None,
            through: None,
        };
        let a = snapshot(1, "300", "2026-01-01");
        let b = snapshot(2, "200", "2026-03-01");
        let fixed = snapshot(3, "250", "2026-03-01");
        let off = snapshot(4, "250", "2026-05-01");
        let back = snapshot(5, "300", "2026-06-01");
        append_memory(&c, None, &a, Operation::Create).unwrap();
        append_memory(&c, Some(&a), &b, Operation::Revise).unwrap();
        assert!(append_memory(&c, Some(&a), &fixed, Operation::Correct).is_err());
        assert!(forget_memory(&c, &a).is_err());
        append_memory(&c, Some(&b), &fixed, Operation::Correct).unwrap();
        append_memory(&c, Some(&fixed), &off, Operation::Revoke).unwrap();
        assert!(memories(&c).unwrap().is_empty());
        assert_eq!(revoked_memories(&c).unwrap(), std::slice::from_ref(&off));
        assert!(append_memory(&c, Some(&off), &back, Operation::Revise).is_err());
        append_memory(&c, Some(&off), &back, Operation::Restore).unwrap();
        validate_versions(&c).unwrap();
        assert_eq!(memories(&c).unwrap(), std::slice::from_ref(&back));
        assert!(revoked_memories(&c).unwrap().is_empty());
        let rows = memory_history(&c, &a.id).unwrap();
        let at = |date: &str, known| {
            as_of(&rows, date.parse().unwrap(), known).map(|v| v.memory.text.as_str())
        };
        assert_eq!(at("2025-12-31", 5), None);
        assert_eq!(at("2026-02-01", 5), Some("300"));
        assert_eq!(at("2026-03-01", 2), Some("200"));
        assert_eq!(at("2026-03-01", 5), Some("250"));
        assert_eq!(at("2026-05-01", 5), None);
        assert_eq!(at("2026-06-01", 5), Some("300"));
        forget_memory(&c, &back).unwrap();
        assert!(memory_history(&c, &a.id).unwrap().is_empty());
    }
}
