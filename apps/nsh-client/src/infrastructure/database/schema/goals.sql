-- One owner's goals outlive their originating thread. The revision also
-- serves as the receipt for an edit made without a conversation.
CREATE TABLE personal_goal_versions (
    goal_id TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    body TEXT NOT NULL,
    PRIMARY KEY (goal_id, revision)
) WITHOUT ROWID;

DROP VIEW assistant_edit_receipts;
CREATE VIEW assistant_edit_receipts AS
SELECT session_id AS segment_id, json_extract(body,'$.id') AS message_id,
       json_extract(body,'$.text') AS label,
       coalesce(json_extract(body,'$.exhibit.Edit.receipt.state'),
                json_extract(body,'$.exhibit.Reminder.receipt'),
                json_extract(body,'$.exhibit.Goals.receipt')) AS status
FROM assistant_messages
WHERE json_type(body,'$.exhibit.Edit')='object'
   OR json_type(body,'$.exhibit.Reminder')='object'
   OR json_type(body,'$.exhibit.Goals')='object';
