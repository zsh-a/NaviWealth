CREATE TABLE finance_budget (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    monthly_minor INTEGER NOT NULL CHECK (typeof(monthly_minor) = 'integer' AND monthly_minor BETWEEN 1 AND 10000000000)
);

CREATE TABLE finance_accounts (name TEXT PRIMARY KEY NOT NULL, purpose TEXT
    CHECK (purpose IN ('cash','bank','wallet','brokerage','credit','loan')));

CREATE TABLE finance_transactions (
    id TEXT PRIMARY KEY NOT NULL CHECK(length(trim(id)) > 0),
    at TEXT NOT NULL,
    payee TEXT NOT NULL,
    note TEXT NOT NULL,
    source TEXT NOT NULL,
    source_provider TEXT,
    source_id TEXT,
    CHECK ((source_provider IS NULL) = (source_id IS NULL)),
    UNIQUE (source_provider, source_id)
);

CREATE TABLE finance_postings (
    transaction_id TEXT NOT NULL REFERENCES finance_transactions(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK(position >= 0),
    account TEXT NOT NULL REFERENCES finance_accounts(name),
    amount INTEGER NOT NULL CHECK(typeof(amount) = 'integer' AND amount != 0),
    PRIMARY KEY (transaction_id, position)
);

CREATE TABLE finance_mapping_rules (
    kind TEXT NOT NULL CHECK(kind IN ('method', 'payee')),
    provider TEXT NOT NULL,
    pattern TEXT NOT NULL,
    account TEXT NOT NULL REFERENCES finance_accounts(name),
    PRIMARY KEY (kind, provider, pattern)
);

CREATE TABLE finance_balance_checks (
    id TEXT PRIMARY KEY NOT NULL,
    account TEXT NOT NULL REFERENCES finance_accounts(name),
    day TEXT NOT NULL,
    actual INTEGER NOT NULL CHECK(typeof(actual) = 'integer'),
    checked_at TEXT NOT NULL
);

CREATE TABLE finance_securities(id TEXT PRIMARY KEY NOT NULL,name TEXT NOT NULL,name_key TEXT NOT NULL UNIQUE,account TEXT NOT NULL UNIQUE REFERENCES finance_accounts(name));

CREATE TABLE finance_trades(id TEXT PRIMARY KEY NOT NULL,security TEXT NOT NULL REFERENCES finance_securities(id),at TEXT NOT NULL,kind TEXT NOT NULL,
quantity INTEGER NOT NULL CHECK(typeof(quantity)='integer'),price INTEGER NOT NULL CHECK(typeof(price)='integer'),amount INTEGER NOT NULL CHECK(typeof(amount)='integer'),fee INTEGER NOT NULL CHECK(typeof(fee)='integer'),cash TEXT REFERENCES finance_accounts(name));

CREATE TABLE finance_quotes(security TEXT NOT NULL REFERENCES finance_securities(id),day TEXT NOT NULL,price INTEGER NOT NULL CHECK(typeof(price)='integer'),PRIMARY KEY(security,day));

CREATE TABLE finance_import_drafts(singleton INTEGER PRIMARY KEY CHECK(singleton = 1), body TEXT NOT NULL);

CREATE TABLE finance_security_bindings(security TEXT PRIMARY KEY NOT NULL REFERENCES finance_securities(id),market TEXT NOT NULL,symbol TEXT NOT NULL,currency TEXT NOT NULL);

CREATE TABLE securities_catalog(singleton INTEGER PRIMARY KEY CHECK(singleton=1),version TEXT NOT NULL,checksum TEXT NOT NULL,body BLOB NOT NULL);

CREATE TABLE finance_market_quotes(security TEXT NOT NULL REFERENCES finance_securities(id),symbol TEXT NOT NULL,currency TEXT NOT NULL,provider TEXT NOT NULL,price INTEGER NOT NULL CHECK(typeof(price)='integer' AND price>0),observed_at TEXT NOT NULL,fetched_at TEXT NOT NULL,previous_close_only INTEGER NOT NULL,day TEXT NOT NULL,PRIMARY KEY(security,day));

CREATE TABLE finance_fx_rates(currency TEXT NOT NULL, day TEXT NOT NULL, rate INTEGER NOT NULL CHECK(rate > 0), source TEXT NOT NULL, PRIMARY KEY(currency,day));

CREATE TABLE finance_daily_bars(revision INTEGER PRIMARY KEY,market TEXT NOT NULL,symbol TEXT NOT NULL,currency TEXT NOT NULL,provider TEXT NOT NULL,day TEXT NOT NULL,open INTEGER NOT NULL CHECK(open>0),high INTEGER NOT NULL CHECK(high>=open AND high>=close),low INTEGER NOT NULL CHECK(low>0 AND low<=open AND low<=close),close INTEGER NOT NULL CHECK(close>0),volume INTEGER CHECK(volume>=0),fetched_at TEXT NOT NULL,received_at TEXT NOT NULL);

CREATE TABLE finance_price_audit(id INTEGER PRIMARY KEY,kind TEXT NOT NULL,item_key TEXT NOT NULL,day TEXT NOT NULL,body TEXT NOT NULL,received_at TEXT NOT NULL);

CREATE TABLE finance_valuation_snapshots(id INTEGER PRIMARY KEY AUTOINCREMENT,day TEXT NOT NULL,captured_at TEXT NOT NULL,body TEXT NOT NULL);

CREATE TABLE finance_archived_accounts (
    account TEXT PRIMARY KEY NOT NULL REFERENCES finance_accounts(name)
);

CREATE TABLE finance_receipt_queue (
    ordinal INTEGER PRIMARY KEY,
    provider TEXT NOT NULL,
    reference TEXT NOT NULL,
    body TEXT NOT NULL, trace_id TEXT
    CHECK(trace_id IS NULL OR (length(trace_id)=32 AND trace_id NOT GLOB '*[^0-9a-f]*')),
    UNIQUE(provider, reference)
);

CREATE TABLE finance_receipt_links (
    transaction_id TEXT NOT NULL REFERENCES finance_transactions(id) ON DELETE CASCADE,
    provider TEXT NOT NULL,
    reference TEXT NOT NULL,
    body TEXT NOT NULL,
    PRIMARY KEY(provider,reference)
);

CREATE INDEX finance_transactions_by_at ON finance_transactions(at, id);

CREATE INDEX finance_postings_by_account ON finance_postings(account);

CREATE INDEX finance_trades_by_security ON finance_trades(security,at,id);

CREATE INDEX finance_daily_bars_identity ON finance_daily_bars(market,symbol,currency,provider,day,fetched_at,revision);

CREATE INDEX finance_snapshot_by_time ON finance_valuation_snapshots(rtrim(captured_at,'Z') DESC, id DESC, captured_at, json_extract(body,'$.net'),json_extract(body,'$.missing'));

CREATE INDEX finance_snapshot_by_day ON finance_valuation_snapshots(day,id DESC,
    CASE WHEN json_array_length(body,'$.missing')=0 THEN json_extract(body,'$.net') END);

CREATE INDEX finance_receipt_links_by_transaction ON finance_receipt_links(transaction_id);
