#[cfg(test)]
pub(super) const SCHEMA: &str = concat!(include_str!("schema.sql"), include_str!("workspaces.sql"));

pub const TABLES: &[(&str, &str)] = &[
    ("assistant_threads", "id"),
    ("assistant_workspaces", "thread_id, body"),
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
    (
        "assistant_memory_versions",
        "memory_id, version, operation, schema_version, body",
    ),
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
