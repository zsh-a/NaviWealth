-- Keep the byte ledger exact, including multi-byte titles and prompts.
CREATE TEMP TRIGGER composer_size AFTER UPDATE OF body ON assistant_composers BEGIN
    UPDATE assistant_sessions SET stored_bytes = stored_bytes
        + length(CAST(NEW.body AS BLOB)) - length(CAST(OLD.body AS BLOB))
    WHERE id=NEW.session_id;
END;
CREATE TEMP TRIGGER message_size AFTER UPDATE OF body ON assistant_messages BEGIN
    UPDATE assistant_sessions SET stored_bytes = stored_bytes
        + length(CAST(NEW.body AS BLOB)) - length(CAST(OLD.body AS BLOB))
    WHERE id=NEW.session_id;
END;

-- Preserve the array order (including the Today pin). Historical title-only
-- messages cannot identify a specific version, so do not guess their origins.
UPDATE assistant_composers SET body=json_set(body, '$.workspace.skills', json((
    SELECT json_group_array(json_set(value,'$.id',lower(hex(randomblob(16)))))
    FROM json_each(body,'$.workspace.skills')
))) WHERE json_array_length(body,'$.workspace.skills')>0;

-- An existing revision preview remains actionable only if its exact
-- before-image and version are still present in this workspace.
UPDATE assistant_messages AS m SET body=json_remove(json_set(body,
    '$.exhibit.SkillChange.source',json_object(
        'version',json_extract(body,'$.exhibit.SkillChange.version'),
        'id',coalesce((
            SELECT json_extract(s.value,'$.id')
            FROM assistant_composers c, json_each(c.body,'$.workspace.skills') s
            WHERE c.session_id=m.session_id
              AND json_extract(s.value,'$.scope.title')=json_extract(m.body,'$.exhibit.SkillChange.before.scope.title')
              AND json_extract(s.value,'$.prompt')=json_extract(m.body,'$.exhibit.SkillChange.before.prompt')
              AND coalesce(json_extract(s.value,'$.version'),1)=json_extract(m.body,'$.exhibit.SkillChange.version')
        ),lower(hex(randomblob(16))))
    )), '$.exhibit.SkillChange.version')
WHERE json_type(body,'$.exhibit.SkillChange')='object';

-- The old category-only receipt held raw transactions and unqualified IDs.
-- Transform the snapshot and selection together, without touching the ledger.
UPDATE assistant_messages SET body=json_set(body,
    '$.exhibit.Edit.rows', json((
        SELECT json_group_array(json_object(
            'before',json_object('Transaction',json(value)),
            'patch',json_object('kind','transaction','id',json_extract(value,'$.id'),
                                'category',json_extract(body,'$.exhibit.Edit.category'))
        )) FROM json_each(body,'$.exhibit.Edit.rows')
    )),
    '$.exhibit.Edit.committed', json(CASE WHEN json_type(body,'$.exhibit.Edit.committed')='array' THEN (
        SELECT json_group_array('transaction:'||value) FROM json_each(body,'$.exhibit.Edit.committed')
    ) END)
) WHERE json_type(body,'$.exhibit.Edit.category')='text'
    AND json_type(body,'$.exhibit.Edit.rows')='array'
    AND coalesce(json_type(body,'$.exhibit.Edit.committed'),'null') IN ('null','array');
UPDATE assistant_messages SET body=json_remove(body,'$.exhibit.Edit.category')
WHERE json_type(body,'$.exhibit.Edit.category') IN ('text','null');

DROP TRIGGER message_size;
DROP TRIGGER composer_size;
