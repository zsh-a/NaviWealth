CREATE TABLE assistant_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL,
    title TEXT NOT NULL,
    status TEXT NOT NULL,
    stored_bytes INTEGER NOT NULL CHECK(stored_bytes >= 0)
);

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

CREATE TABLE assistant_threads (
    id TEXT PRIMARY KEY NOT NULL
);

CREATE TABLE assistant_thread_segments (
    thread_id TEXT NOT NULL REFERENCES assistant_threads(id) ON DELETE CASCADE,
    session_id TEXT PRIMARY KEY NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
    UNIQUE(thread_id,ordinal)
);

CREATE TABLE assistant_tasks (
    id TEXT PRIMARY KEY NOT NULL,
    thread_id TEXT NOT NULL REFERENCES assistant_threads(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('running','succeeded','failed','interrupted','cancelled')),
    created_at_ms INTEGER NOT NULL CHECK(created_at_ms >= 0),
    updated_at_ms INTEGER NOT NULL CHECK(updated_at_ms >= created_at_ms)
);

CREATE TABLE assistant_turns (
    segment_id TEXT NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    id TEXT NOT NULL,
    task_id TEXT NOT NULL REFERENCES assistant_tasks(id) ON DELETE CASCADE,
    created_at_ms INTEGER NOT NULL CHECK(created_at_ms >= 0),
    PRIMARY KEY(segment_id,id)
);

CREATE TABLE assistant_run_attempts (
    id TEXT PRIMARY KEY NOT NULL,
    segment_id TEXT NOT NULL,
    turn_id TEXT NOT NULL,
    message_id TEXT NOT NULL,
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
    status TEXT NOT NULL CHECK(status IN ('running','succeeded','failed','interrupted','cancelled')),
    started_at_ms INTEGER NOT NULL CHECK(started_at_ms >= 0),
    finished_at_ms INTEGER CHECK(finished_at_ms >= started_at_ms),
    FOREIGN KEY(segment_id,turn_id) REFERENCES assistant_turns(segment_id,id) ON DELETE CASCADE,
    UNIQUE(segment_id,message_id),
    CHECK((status='running')=(finished_at_ms IS NULL))
);

CREATE TABLE assistant_artifacts (
    id TEXT PRIMARY KEY NOT NULL,
    task_id TEXT NOT NULL REFERENCES assistant_tasks(id) ON DELETE CASCADE,
    run_id TEXT NOT NULL REFERENCES assistant_run_attempts(id) ON DELETE CASCADE,
    segment_id TEXT NOT NULL REFERENCES assistant_sessions(id) ON DELETE CASCADE,
    message_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('question','memory_proposal','record_proposal','capture','extension_proposal','extension_receipt','event_review_receipt','model_task_receipt','response')),
    source_id TEXT NOT NULL,
    label TEXT NOT NULL,
    created_at_ms INTEGER NOT NULL CHECK(created_at_ms >= 0),
    resolved_status TEXT CHECK(resolved_status IN ('completed','dismissed','undone','unavailable')),
    UNIQUE(task_id,segment_id,kind,source_id)
);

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

CREATE INDEX assistant_sessions_updated ON assistant_sessions(updated_at_ms DESC, id);

CREATE INDEX assistant_messages_capture ON assistant_messages(json_extract(body,'$.capture_id'));

CREATE INDEX assistant_composers_capture ON assistant_composers(json_extract(body,'$.editing_capture'));

CREATE INDEX assistant_proposals_kind ON assistant_proposals(json_extract(body,'$.kind.kind'));

CREATE INDEX assistant_tasks_thread_updated ON assistant_tasks(thread_id,updated_at_ms DESC,id);

CREATE INDEX assistant_tasks_updated ON assistant_tasks(updated_at_ms DESC,id);

CREATE INDEX assistant_turns_task ON assistant_turns(task_id,created_at_ms);

CREATE INDEX assistant_run_attempts_turn ON assistant_run_attempts(segment_id,turn_id,started_at_ms);

CREATE INDEX assistant_artifacts_source ON assistant_artifacts(segment_id,source_id);

CREATE INDEX assistant_artifacts_task ON assistant_artifacts(task_id,created_at_ms,id);

CREATE INDEX assistant_messages_id ON assistant_messages(session_id,json_extract(body,'$.id'));

CREATE VIEW assistant_memories AS
SELECT v.memory_id AS id, v.recorded_at_ms AS updated_at_ms, v.body
FROM assistant_memory_versions v
WHERE v.operation != 'revoke' AND v.version = (
    SELECT MAX(version) FROM assistant_memory_versions WHERE memory_id = v.memory_id
);

INSERT INTO assistant_threads VALUES('assistant:main');
