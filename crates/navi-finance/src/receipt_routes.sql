-- Device-only links for the most recent payment outcomes. Not part of a backup.
CREATE TABLE device_receipt_routes (
    trace_id TEXT NOT NULL PRIMARY KEY,
    transaction_id TEXT NOT NULL REFERENCES finance_transactions(id) ON DELETE CASCADE
);
CREATE INDEX finance_queue_trace ON finance_receipt_queue(trace_id) WHERE trace_id IS NOT NULL;
