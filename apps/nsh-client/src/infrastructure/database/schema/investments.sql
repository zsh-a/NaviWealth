CREATE TABLE watchlist (
    security TEXT PRIMARY KEY NOT NULL REFERENCES finance_securities(id),
    rank INTEGER NOT NULL
);
CREATE TABLE investment_notes (
    id TEXT PRIMARY KEY NOT NULL,
    security TEXT NOT NULL REFERENCES finance_securities(id),
    day TEXT NOT NULL,
    price INTEGER,
    body TEXT NOT NULL CHECK(length(trim(body))>0)
);
CREATE INDEX notes_by_security ON investment_notes(security,day);
DROP VIEW attachment_targets;
CREATE VIEW attachment_targets(kind,record_id,day) AS
SELECT 'transaction', id, substr(at,1,10) FROM finance_transactions
UNION ALL SELECT 'meal',id,day FROM meals
UNION ALL SELECT 'weight',day,day FROM weights
UNION ALL SELECT 'event',id,json_extract(body,'$.day') FROM ext_events
UNION ALL SELECT 'garmin',source||':'||day,day FROM wearable_days
UNION ALL SELECT 'favorite',id,date(used_at_ms/1000,'unixepoch') FROM saved_meals
UNION ALL SELECT 'investment',id,day FROM investment_notes;
CREATE TRIGGER detach_investment AFTER DELETE ON investment_notes BEGIN
    DELETE FROM record_attachments WHERE kind='investment' AND record_id=OLD.id;
END;

CREATE TABLE condition_alerts (
    id INTEGER PRIMARY KEY,
    metric TEXT NOT NULL,
    threshold INTEGER NOT NULL CHECK(threshold>0),
    above INTEGER NOT NULL CHECK(above IN (0,1)),
    recurring INTEGER NOT NULL CHECK(recurring IN (0,1)),
    notify INTEGER NOT NULL CHECK(notify IN (0,1)),
    matched INTEGER NOT NULL DEFAULT 0,
    fired TEXT,
    UNIQUE(metric,threshold,above)
);
