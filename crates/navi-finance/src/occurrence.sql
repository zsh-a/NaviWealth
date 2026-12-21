ALTER TABLE finance_transactions ADD COLUMN original_at TEXT;
ALTER TABLE finance_transactions ADD COLUMN time_unknown INTEGER NOT NULL DEFAULT 0 CHECK(time_unknown IN (0,1));
