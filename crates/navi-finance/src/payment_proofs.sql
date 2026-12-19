ALTER TABLE finance_receipt_queue ADD COLUMN origin TEXT NOT NULL DEFAULT 'receipt'
    CHECK(origin IN ('receipt','capture','ocr','shared'));

CREATE TABLE finance_payment_proofs(
    transaction_id TEXT PRIMARY KEY NOT NULL REFERENCES finance_transactions(id) ON DELETE CASCADE,
    channel TEXT NOT NULL CHECK(channel IN ('screen','notice','sms','ocr','shared','receipt','file')),
    mode TEXT NOT NULL CHECK(mode IN ('auto','review','file')),
    method TEXT NOT NULL,
    posted INTEGER NOT NULL DEFAULT(unixepoch()) CHECK(posted >= 0)
);
CREATE INDEX payment_proofs_posted ON finance_payment_proofs(posted);
CREATE TABLE finance_receipt_duplicates(
    day INTEGER PRIMARY KEY CHECK(day >= 0),
    hits INTEGER NOT NULL CHECK(hits > 0)
);
