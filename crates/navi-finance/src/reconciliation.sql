ALTER TABLE finance_receipt_queue ADD COLUMN image TEXT;
ALTER TABLE finance_receipt_queue ADD COLUMN ocr_flags INTEGER NOT NULL DEFAULT 0;

-- File reviews can be much larger than the owner's choices. Never rewrite
-- the source rows just to change a selection or mapping.
ALTER TABLE finance_import_drafts ADD COLUMN source_key INTEGER NOT NULL DEFAULT 0;
CREATE TABLE finance_import_edits(
    singleton INTEGER PRIMARY KEY REFERENCES finance_import_drafts(singleton) ON DELETE CASCADE,
    decisions TEXT NOT NULL
);
CREATE TRIGGER reset_import_edits AFTER UPDATE OF body ON finance_import_drafts BEGIN
    DELETE FROM finance_import_edits WHERE singleton=NEW.singleton;
END;

-- A confirmed complete export is independent of the open review. Its
-- historical evidence survives later edits and deletions in the journal.
CREATE TABLE finance_reconciliations(
    id INTEGER PRIMARY KEY,
    provider TEXT NOT NULL,
    account TEXT NOT NULL,
    first_day TEXT NOT NULL,
    last_day TEXT NOT NULL,
    checked INTEGER NOT NULL DEFAULT(unixepoch()) CHECK(checked>=0),
    body TEXT NOT NULL
);
