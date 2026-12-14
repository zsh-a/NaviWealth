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

/// Normalize old display metadata once. The byte ledger tracks serialized
/// bytes, not characters. Preserve any pre-existing mismatch for validation.
pub const ATTEMPT_METADATA_SCHEMA: &str = "
CREATE TEMP TRIGGER assistant_message_size_delta AFTER UPDATE OF body ON assistant_messages
BEGIN
    UPDATE assistant_sessions SET stored_bytes=stored_bytes
        +length(CAST(NEW.body AS BLOB))-length(CAST(OLD.body AS BLOB))
        WHERE id=NEW.session_id;
END;

-- Cached display summaries are not provider history.
UPDATE assistant_messages SET body=json_remove(body,'$.run_steps')
    WHERE json_type(body,'$.run_steps')='array';

UPDATE assistant_messages SET body=json_set(body,'$.request_images',json_extract(body,'$.images'))
    WHERE json_extract(body,'$.role')='user'
      AND json_type(body,'$.history_start')='integer'
      AND json_array_length(body,'$.images')>0
      AND COALESCE(json_array_length(body,'$.request_images'),0)=0;

-- Retry attempts already identify their owning turn. Do not match prose.
UPDATE assistant_messages AS retry
SET body=json_set(retry.body,'$.history_start',json_extract(owner.body,'$.history_start'))
FROM assistant_run_attempts AS a
JOIN assistant_messages AS owner ON owner.session_id=a.segment_id
    AND json_extract(owner.body,'$.id')=a.turn_id
WHERE a.ordinal>0 AND retry.session_id=a.segment_id
    AND json_extract(retry.body,'$.id')=a.message_id
    AND json_extract(retry.body,'$.history_start') IS NULL
    AND json_type(owner.body,'$.history_start')='integer';

DROP TRIGGER assistant_message_size_delta;";

/// Keep identity, time and provenance in the snapshot. Generated columns
/// expose them to SQLite without a second independently writable copy.
pub const MEMORY_SCHEMA: &str = "
CREATE TABLE assistant_memory_versions (
    memory_id TEXT NOT NULL,
    version INTEGER NOT NULL CHECK(version > 0),
    operation TEXT NOT NULL CHECK(operation IN ('create','revise','correct','revoke','restore')),
    schema_version INTEGER NOT NULL CHECK(schema_version = 1),
    body TEXT NOT NULL CHECK(json_extract(body,'$.id') IS memory_id),
    revision_id TEXT GENERATED ALWAYS AS (json_extract(body,'$.revision')) NOT NULL UNIQUE,
    recorded_at_ms INTEGER GENERATED ALWAYS AS (json_extract(body,'$.updated_at_ms')) NOT NULL,
    valid_from TEXT GENERATED ALWAYS AS (json_extract(body,'$.valid_from')) NOT NULL,
    source_session TEXT GENERATED ALWAYS AS (json_extract(body,'$.source_session')),
    PRIMARY KEY(memory_id,version)
) WITHOUT ROWID;
INSERT INTO assistant_memory_versions(memory_id,version,operation,schema_version,body)
SELECT id,1,'create',1,json_set(body,
    '$.revision',COALESCE(json_extract(body,'$.revision'),id),
    '$.valid_from',date(updated_at_ms / 1000,'unixepoch','localtime'))
FROM assistant_memories;
DROP TABLE assistant_memories;
CREATE VIEW assistant_memories AS
SELECT v.memory_id AS id, v.recorded_at_ms AS updated_at_ms, v.body
FROM assistant_memory_versions v
WHERE v.operation != 'revoke' AND v.version = (
    SELECT MAX(version) FROM assistant_memory_versions WHERE memory_id = v.memory_id
);";
