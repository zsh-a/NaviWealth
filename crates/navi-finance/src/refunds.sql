-- The original and the refund remain independently dated ledger entries.
CREATE TABLE finance_refunds (
    refund_id TEXT PRIMARY KEY NOT NULL REFERENCES finance_transactions(id) ON DELETE CASCADE,
    purchase_id TEXT NOT NULL REFERENCES finance_transactions(id) ON DELETE CASCADE,
    CHECK (purchase_id != refund_id)
);
CREATE INDEX finance_refunds_by_purchase ON finance_refunds(purchase_id);
