-- A review owns the proposed rows, never another copy of the ledger.
-- Invalidate approval of possible duplicates and refund links when the
-- evidence changes while a draft is closed. Rollback also rolls this back.
ALTER TABLE finance_import_drafts ADD COLUMN needs_review INTEGER NOT NULL
    DEFAULT 0 CHECK(needs_review IN (0,1));
UPDATE finance_import_drafts SET body=json_remove(body, '$.journal'), needs_review=1;

CREATE TRIGGER import_after_insert AFTER INSERT ON finance_transactions BEGIN
    UPDATE finance_import_drafts SET needs_review=1 WHERE needs_review=0;
END;
CREATE TRIGGER import_after_update AFTER UPDATE ON finance_transactions BEGIN
    UPDATE finance_import_drafts SET needs_review=1 WHERE needs_review=0;
END;
CREATE TRIGGER import_after_delete AFTER DELETE ON finance_transactions BEGIN
    UPDATE finance_import_drafts SET needs_review=1 WHERE needs_review=0;
END;
-- Account renames change the postings in place.
CREATE TRIGGER import_after_posting_change AFTER UPDATE ON finance_postings BEGIN
    UPDATE finance_import_drafts SET needs_review=1 WHERE needs_review=0;
END;
