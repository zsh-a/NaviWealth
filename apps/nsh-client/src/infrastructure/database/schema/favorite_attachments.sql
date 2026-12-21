-- Move the remaining embedded covers into the ordered attachment model.
INSERT OR IGNORE INTO attachments(storage_key,media_type)
SELECT DISTINCT json_extract(body,'$.photo'),'image' FROM saved_meals WHERE json_extract(body,'$.photo') IS NOT NULL;
INSERT INTO record_attachments
SELECT 'favorite',m.id,0,a.id FROM saved_meals m JOIN attachments a ON a.storage_key=json_extract(m.body,'$.photo');
-- A meal logged from a favorite in v13 may have only the embedded cover.
INSERT OR IGNORE INTO attachments(storage_key,media_type)
SELECT DISTINCT json_extract(body,'$.photo'),'image' FROM meals m
WHERE json_extract(body,'$.photo') IS NOT NULL
AND NOT EXISTS (SELECT 1 FROM record_attachments WHERE kind='meal' AND record_id=m.id);
INSERT OR IGNORE INTO record_attachments
SELECT 'meal',m.id,0,a.id FROM meals m JOIN attachments a ON a.storage_key=json_extract(m.body,'$.photo');
UPDATE saved_meals SET body=json_remove(body,'$.photo') WHERE json_type(body,'$.photo') IS NOT NULL;
UPDATE meals SET body=json_remove(body,'$.photo') WHERE json_type(body,'$.photo') IS NOT NULL;

DROP VIEW attachment_targets;
CREATE VIEW attachment_targets(kind,record_id,day) AS
SELECT 'transaction', id, substr(at,1,10) FROM finance_transactions
UNION ALL SELECT 'meal',id,day FROM meals
UNION ALL SELECT 'weight',day,day FROM weights
UNION ALL SELECT 'event',id,json_extract(body,'$.day') FROM ext_events
UNION ALL SELECT 'garmin',source||':'||day,day FROM wearable_days
UNION ALL SELECT 'favorite',id,date(used_at_ms/1000,'unixepoch') FROM saved_meals;
CREATE TRIGGER detach_favorite AFTER DELETE ON saved_meals BEGIN
    DELETE FROM record_attachments WHERE kind='favorite' AND record_id=OLD.id;
END;
