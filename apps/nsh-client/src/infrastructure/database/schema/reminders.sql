CREATE TABLE reminders (
    id TEXT PRIMARY KEY NOT NULL,
    rule TEXT NOT NULL CHECK(json_valid(rule)),
    state TEXT NOT NULL CHECK(state IN ('on','paused','done')),
    resume_on TEXT,
    muted_on TEXT,
    matched INTEGER NOT NULL DEFAULT 0 CHECK(matched IN (0,1)),
    created_at_ms INTEGER NOT NULL
);
CREATE TABLE reminder_events (
    reminder TEXT NOT NULL REFERENCES reminders(id) ON DELETE CASCADE,
    at TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('planned','shown','missed','done')),
    text TEXT NOT NULL,
    PRIMARY KEY(reminder,at)
);

INSERT INTO reminders(id,rule,state,matched,created_at_ms)
SELECT 'alert-'||id,
    json_patch(json_object(
        'when',json_object('kind','change'),
        'condition',json_object('kind','compare',
            'op',CASE above WHEN 1 THEN 'gte' ELSE 'lte' END,
            'than',rtrim(rtrim(printf('%d.%06d',threshold/1000000,threshold%1000000),'0'),'.'),
            'value',json(CASE
                WHEN metric='wealth' THEN '{"source":"net_worth"}'
                WHEN metric='budget' THEN '{"source":"budget_used"}'
                WHEN metric='weight' THEN '{"source":"weight"}'
                WHEN metric='spending' THEN '{"source":"spending","measure":"sum","period":"month"}'
                WHEN metric IN ('USD','HKD') THEN json_object('source','rate','currency',metric)
                WHEN metric LIKE 'account:%' THEN json_object('source','balance','account',substr(metric,9))
                WHEN metric LIKE 'share:%' THEN json_object('source','share','security',substr(metric,7))
                ELSE json_object('source','price','security',substr(metric,7)) END))),
        json(CASE WHEN recurring THEN '{' ELSE '{"once":true' END
            ||CASE WHEN notify THEN '' WHEN recurring THEN '"silent":true' ELSE ',"silent":true' END||'}')),
    CASE WHEN fired IS NOT NULL AND NOT recurring THEN 'done' ELSE 'on' END,
    matched, 0
FROM condition_alerts;
INSERT INTO reminder_events(reminder,at,state,text)
SELECT 'alert-'||id,fired||'T00:00:00','shown','' FROM condition_alerts WHERE fired IS NOT NULL;
DROP TABLE condition_alerts;

-- Every card the owner decides on in place shares one receipt listing.
DROP VIEW assistant_edit_receipts;
CREATE VIEW assistant_edit_receipts AS
SELECT session_id AS segment_id, json_extract(body,'$.id') AS message_id,
       json_extract(body,'$.text') AS label,
       coalesce(json_extract(body,'$.exhibit.Edit.receipt.state'),
                json_extract(body,'$.exhibit.Reminder.receipt')) AS status
FROM assistant_messages
WHERE json_type(body,'$.exhibit.Edit')='object' OR json_type(body,'$.exhibit.Reminder')='object';
