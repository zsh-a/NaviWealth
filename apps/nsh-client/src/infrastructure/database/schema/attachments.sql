-- A file may be referenced by several records. Positions are local to a record.
CREATE TABLE attachments (
    id INTEGER PRIMARY KEY,
    storage_key TEXT NOT NULL UNIQUE,
    media_type TEXT NOT NULL CHECK(media_type='image')
);
CREATE TABLE record_attachments (
    kind TEXT NOT NULL,
    record_id TEXT NOT NULL,
    position INTEGER NOT NULL CHECK(position>=0),
    attachment_id INTEGER NOT NULL REFERENCES attachments(id),
    PRIMARY KEY(kind,record_id,position),
    UNIQUE(kind,record_id,attachment_id)
);
CREATE INDEX attachment_owners ON record_attachments(attachment_id);
CREATE TRIGGER release_attachment AFTER DELETE ON record_attachments
WHEN NOT EXISTS(SELECT 1 FROM record_attachments WHERE attachment_id=OLD.attachment_id)
BEGIN
    DELETE FROM attachments WHERE id=OLD.attachment_id;
END;

-- Keep the primary meal image as a cover projection for favorites and meal editors.
INSERT INTO attachments(storage_key,media_type)
SELECT DISTINCT json_extract(body,'$.photo'),'image' FROM meals WHERE json_extract(body,'$.photo') IS NOT NULL;
INSERT INTO record_attachments
SELECT 'meal',m.id,0,a.id FROM meals m JOIN attachments a ON a.storage_key=json_extract(m.body,'$.photo');

CREATE VIEW attachment_targets(kind,record_id,day) AS
SELECT 'transaction', id, substr(at,1,10) FROM finance_transactions
UNION ALL SELECT 'meal',id,day FROM meals
UNION ALL SELECT 'weight',day,day FROM weights
UNION ALL SELECT 'event',id,json_extract(body,'$.day') FROM ext_events
UNION ALL SELECT 'garmin',source||':'||day,day FROM wearable_days;
CREATE TRIGGER detach_transaction AFTER DELETE ON finance_transactions BEGIN
    DELETE FROM record_attachments WHERE kind='transaction' AND record_id=OLD.id;
END;
CREATE TRIGGER detach_meal AFTER DELETE ON meals BEGIN
    DELETE FROM record_attachments WHERE kind='meal' AND record_id=OLD.id;
END;
CREATE TRIGGER detach_event AFTER DELETE ON ext_events BEGIN
    DELETE FROM record_attachments WHERE kind='event' AND record_id=OLD.id;
END;
CREATE TRIGGER detach_weight AFTER DELETE ON weights BEGIN
    DELETE FROM record_attachments WHERE kind='weight' AND record_id=OLD.day;
END;
CREATE TRIGGER detach_garmin AFTER DELETE ON wearable_days BEGIN
    DELETE FROM record_attachments WHERE kind='garmin' AND record_id=OLD.source||':'||OLD.day;
END;
