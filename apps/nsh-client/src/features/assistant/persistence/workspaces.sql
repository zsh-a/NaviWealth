-- Thread state survives provider rollovers. Only the head was authoritative;
-- references, queued messages and the unsent skill belong to their segment.
CREATE TABLE assistant_workspaces (
    thread_id TEXT PRIMARY KEY NOT NULL REFERENCES assistant_threads(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    stored_bytes INTEGER GENERATED ALWAYS AS (length(CAST(body AS BLOB))) STORED
);

INSERT INTO assistant_workspaces(thread_id,body)
SELECT s.thread_id, json_remove(c.body->'$.workspace',
    '$.outbox','$.named','$.references','$.lens','$.skill_scope')
FROM assistant_thread_segments s JOIN assistant_composers c ON c.session_id=s.session_id
WHERE json_type(c.body,'$.workspace')='object' AND s.ordinal=(
    SELECT MAX(ordinal) FROM assistant_thread_segments WHERE thread_id=s.thread_id
);

UPDATE assistant_workspaces SET body=json_set(body,'$.today_skill',
    json_extract(body,'$.skills[' || json_extract(body,'$.today_skill') || '].id'))
WHERE json_type(body,'$.today_skill')='integer';

CREATE TEMP TRIGGER composer_size AFTER UPDATE OF body ON assistant_composers BEGIN
    UPDATE assistant_sessions SET stored_bytes = stored_bytes
        + length(CAST(NEW.body AS BLOB)) - length(CAST(OLD.body AS BLOB))
    WHERE id=NEW.session_id;
END;
UPDATE assistant_composers SET body=json_remove(json_set(body,'$.context',
    json_remove(body->'$.workspace', '$.pause_memory','$.plan','$.routines','$.skills',
                '$.today_view','$.today_skill')), '$.workspace')
WHERE json_type(body,'$.workspace')='object';
DROP TRIGGER composer_size;

CREATE TEMP TRIGGER message_size AFTER UPDATE OF body ON assistant_messages BEGIN
    UPDATE assistant_sessions SET stored_bytes = stored_bytes
        + length(CAST(NEW.body AS BLOB)) - length(CAST(OLD.body AS BLOB))
    WHERE id=NEW.session_id;
END;
UPDATE assistant_messages SET body=json_remove(json_set(body,'$.exhibit.Edit.receipt',
    json(CASE
        WHEN json_type(body,'$.exhibit.Edit.undone_at_ms')='integer'
          THEN json_object('state','undone','at_ms',body->'$.exhibit.Edit.undone_at_ms',
                           'selected',body->'$.exhibit.Edit.committed')
        WHEN json_type(body,'$.exhibit.Edit.committed')='null' THEN json_object('state','pending')
        WHEN json_array_length(body,'$.exhibit.Edit.committed')=0 THEN json_object('state','dismissed')
        ELSE json_object('state','completed','selected',body->'$.exhibit.Edit.committed')
    END)), '$.exhibit.Edit.committed','$.exhibit.Edit.undone_at_ms')
WHERE json_type(body,'$.exhibit.Edit')='object';
DROP TRIGGER message_size;

-- Find edits and skill runs without reading every message in the archive.
CREATE INDEX assistant_edit_states ON assistant_messages(
    json_extract(body,'$.exhibit.Edit.receipt.state'), session_id
) WHERE json_type(body,'$.exhibit.Edit')='object';

CREATE INDEX assistant_skill_runs ON assistant_messages(
    json_extract(body,'$.skill_scope.source.id'), session_id, position DESC
) WHERE json_extract(body,'$.skill_scope.source.id') IS NOT NULL;

CREATE VIEW assistant_edit_receipts AS
SELECT session_id AS segment_id, json_extract(body,'$.id') AS message_id,
       json_extract(body,'$.text') AS label,
       json_extract(body,'$.exhibit.Edit.receipt.state') AS status
FROM assistant_messages WHERE json_type(body,'$.exhibit.Edit')='object';
