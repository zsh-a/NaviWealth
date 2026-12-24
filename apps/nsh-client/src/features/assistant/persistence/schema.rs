use navi_storage::TableSpec;
#[cfg(test)]
pub(super) const SCHEMA: &str = concat!(
    include_str!("schema.sql"),
    include_str!("workspaces.sql"),
    include_str!("task_context.sql")
);

pub const TABLES: &[TableSpec] = &[
    TableSpec::portable("assistant_threads", "id"),
    TableSpec::portable("assistant_workspaces", "thread_id, body"),
    TableSpec::portable(
        "assistant_sessions",
        "id, updated_at_ms, created_at_ms, title, status, stored_bytes",
    ),
    TableSpec::portable("assistant_thread_segments", "thread_id,session_id,ordinal"),
    TableSpec::portable("assistant_composers", "session_id, body"),
    TableSpec::portable("assistant_runs", "session_id, body"),
    TableSpec::portable("assistant_messages", "session_id, position, body"),
    TableSpec::portable("assistant_history", "session_id, position, body"),
    TableSpec::portable("assistant_proposals", "session_id, position, body"),
    TableSpec::portable("assistant_outcomes", "session_id, position, body"),
    TableSpec::portable("assistant_record_actions", "session_id, position, body"),
    TableSpec::portable("assistant_prior_attempts", "session_id, message_id, body"),
    TableSpec::portable(
        "assistant_memory_versions",
        "memory_id, version, operation, schema_version, body",
    ),
    TableSpec::portable(
        "assistant_tasks",
        "id,thread_id,title,status,created_at_ms,updated_at_ms",
    ),
    TableSpec::portable("assistant_turns", "segment_id,id,task_id,created_at_ms"),
    TableSpec::portable(
        "assistant_run_attempts",
        "id,segment_id,turn_id,message_id,ordinal,status,started_at_ms,finished_at_ms",
    ),
    TableSpec::portable(
        "assistant_artifacts",
        "id,task_id,run_id,segment_id,message_id,kind,source_id,label,created_at_ms,resolved_status",
    ),
];
