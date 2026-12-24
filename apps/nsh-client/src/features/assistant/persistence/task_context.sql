-- Flatten skill titles in place, including the version history. Keep pin IDs,
-- revision IDs and array order. Provider history is not application state.
UPDATE assistant_workspaces AS w SET body=json_set(body,'$.skills',json((
    SELECT json_group_array(json_remove(json_set(s.value,
        '$.title',s.value->>'$.scope.title',
        '$.history',json((
            SELECT json_group_array(json_remove(json_set(v.value,
                '$.skill.title',v.value->>'$.skill.scope.title'),'$.skill.scope'))
            FROM json_each(s.value,'$.history') v
        ))), '$.scope'))
    FROM json_each(w.body,'$.skills') s
))) WHERE json_array_length(body,'$.skills')>0;

CREATE TEMP TRIGGER composer_size AFTER UPDATE OF body ON assistant_composers BEGIN
    UPDATE assistant_sessions SET stored_bytes = stored_bytes
        + length(CAST(NEW.body AS BLOB)) - length(CAST(OLD.body AS BLOB))
    WHERE id=NEW.session_id;
END;
-- Older sessions can store an explicit JSON null instead of omitting the key.
UPDATE assistant_composers SET body=json_remove(json_set(body,
    '$.context.skill',body->'$.context.skill_scope'),'$.context.skill_scope')
WHERE json_type(body,'$.context.skill_scope') IN ('object','null');
DROP TRIGGER composer_size;

DROP INDEX assistant_skill_runs;
CREATE TEMP TRIGGER message_size AFTER UPDATE OF body ON assistant_messages BEGIN
    UPDATE assistant_sessions SET stored_bytes = stored_bytes
        + length(CAST(NEW.body AS BLOB)) - length(CAST(OLD.body AS BLOB))
    WHERE id=NEW.session_id;
END;
UPDATE assistant_messages SET body=json_remove(json_set(body,
    '$.skill',body->'$.skill_scope'),'$.skill_scope')
WHERE json_type(body,'$.skill_scope') IN ('object','null');

-- null excludes all revisions on retries of turns that forbade lookup.
UPDATE assistant_messages SET body=json_remove(json_set(body,
    '$.turn_context.excluded',json(CASE WHEN body->>'$.turn_context.skip_search' THEN NULL
        ELSE coalesce(body->'$.turn_context.excluded','[]') END)), '$.turn_context.skip_search')
WHERE json_type(body,'$.turn_context')='object';

UPDATE assistant_messages SET body=json_remove(json_set(body,
    '$.exhibit.Skill.title',body->>'$.exhibit.Skill.scope.title'),'$.exhibit.Skill.scope')
WHERE json_type(body,'$.exhibit.Skill.scope')='object';

UPDATE assistant_messages SET body=json_remove(json_set(body,
    '$.exhibit.SkillChange.before.title',body->>'$.exhibit.SkillChange.before.scope.title'),'$.exhibit.SkillChange.before.scope')
WHERE json_type(body,'$.exhibit.SkillChange.before.scope')='object';

UPDATE assistant_messages SET body=json_remove(json_set(body,
    '$.exhibit.SkillChange.next.title',body->>'$.exhibit.SkillChange.next.scope.title'),'$.exhibit.SkillChange.next.scope')
WHERE json_type(body,'$.exhibit.SkillChange.next.scope')='object';

UPDATE assistant_messages SET body=json_remove(json_set(body,
    '$.exhibit.SkillChange.accepted.title',body->>'$.exhibit.SkillChange.accepted.scope.title'),'$.exhibit.SkillChange.accepted.scope')
WHERE json_type(body,'$.exhibit.SkillChange.accepted.scope')='object';

DROP TRIGGER message_size;
CREATE INDEX assistant_skill_runs ON assistant_messages(
    json_extract(body,'$.skill.source.id'), session_id, position DESC
) WHERE json_extract(body,'$.skill.source.id') IS NOT NULL;
