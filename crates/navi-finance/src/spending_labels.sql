ALTER TABLE finance_transactions ADD COLUMN expense_type TEXT NOT NULL DEFAULT 'routine'
    CHECK(expense_type IN ('routine','fixed','one_off'));
ALTER TABLE finance_transactions ADD COLUMN category_corrected INTEGER NOT NULL DEFAULT 0
    CHECK(category_corrected IN (0,1));
