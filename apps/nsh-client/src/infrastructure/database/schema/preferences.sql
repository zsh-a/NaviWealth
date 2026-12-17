-- Exactly one owner. Secrets and device authorizations never belong in this row.
CREATE TABLE app_preferences (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    body TEXT NOT NULL
);
