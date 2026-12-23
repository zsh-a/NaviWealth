CREATE TABLE meals (
       id TEXT PRIMARY KEY NOT NULL,
       day TEXT NOT NULL,
       logged_at_ms INTEGER NOT NULL,
       body TEXT NOT NULL
    );

CREATE TABLE weights (
       day TEXT PRIMARY KEY NOT NULL,
       kg REAL NOT NULL,
       logged_at_ms INTEGER NOT NULL
    );

CREATE TABLE saved_meals (
       id TEXT PRIMARY KEY NOT NULL,
       saved_at_ms INTEGER NOT NULL,
       used_at_ms INTEGER NOT NULL,
       body TEXT NOT NULL
    );

CREATE TABLE body_metrics (
       day TEXT PRIMARY KEY NOT NULL,
       body TEXT NOT NULL,
       fetched_at_ms INTEGER NOT NULL
    );

CREATE TABLE scale_measurements (
       day TEXT PRIMARY KEY NOT NULL,
       session_id TEXT UNIQUE NOT NULL,
       body TEXT NOT NULL
    );

CREATE TABLE scale_drafts (session_id TEXT PRIMARY KEY NOT NULL, body TEXT NOT NULL);

CREATE TABLE weight_revisions (day TEXT PRIMARY KEY NOT NULL, revision INTEGER NOT NULL CHECK(revision >= 0));

CREATE TABLE wearable_days (
       source TEXT NOT NULL,
       day TEXT NOT NULL,
       body TEXT NOT NULL,
       fetched_at_ms INTEGER NOT NULL,
       PRIMARY KEY(source,day)
    );

CREATE INDEX meals_by_day ON meals (day, logged_at_ms);

CREATE TRIGGER weight_insert_revision AFTER INSERT ON weights BEGIN
     INSERT INTO weight_revisions VALUES(NEW.day,1) ON CONFLICT(day) DO UPDATE SET revision=revision+1;
    END;

CREATE TRIGGER weight_update_revision AFTER UPDATE ON weights BEGIN
     INSERT INTO weight_revisions VALUES(NEW.day,1) ON CONFLICT(day) DO UPDATE SET revision=revision+1;
    END;

CREATE TRIGGER weight_delete_revision AFTER DELETE ON weights BEGIN
     INSERT INTO weight_revisions VALUES(OLD.day,1) ON CONFLICT(day) DO UPDATE SET revision=revision+1;
    END;

CREATE TRIGGER metrics_insert_revision AFTER INSERT ON body_metrics BEGIN
     INSERT INTO weight_revisions VALUES(NEW.day,1) ON CONFLICT(day) DO UPDATE SET revision=revision+1;
    END;

CREATE TRIGGER metrics_update_revision AFTER UPDATE ON body_metrics BEGIN
     INSERT INTO weight_revisions VALUES(NEW.day,1) ON CONFLICT(day) DO UPDATE SET revision=revision+1;
    END;

CREATE TRIGGER metrics_delete_revision AFTER DELETE ON body_metrics BEGIN
     INSERT INTO weight_revisions VALUES(OLD.day,1) ON CONFLICT(day) DO UPDATE SET revision=revision+1;
    END;
