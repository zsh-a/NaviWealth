CREATE TABLE review_notes (
       day TEXT PRIMARY KEY NOT NULL,
       text TEXT NOT NULL,
       updated_at_ms INTEGER NOT NULL
    );

CREATE TABLE capture_drafts (id TEXT PRIMARY KEY NOT NULL, created_at_ms INTEGER NOT NULL, body TEXT NOT NULL);

-- Device authority, never transported. Restore replaces this with an empty table.
CREATE TABLE device_auto_record (enabled INTEGER PRIMARY KEY CHECK (enabled = 1));
