CREATE TABLE ext_grants (ext TEXT NOT NULL, permission TEXT NOT NULL, granted INTEGER NOT NULL, PRIMARY KEY (ext, permission));

CREATE TABLE ext_state (ext TEXT PRIMARY KEY, enabled INTEGER NOT NULL);

CREATE TABLE ext_packages (ext TEXT PRIMARY KEY NOT NULL, body TEXT NOT NULL);

CREATE TABLE ext_storage (ext TEXT PRIMARY KEY NOT NULL, body TEXT NOT NULL);

CREATE TABLE ext_audit (ext TEXT NOT NULL, at INTEGER NOT NULL, event TEXT NOT NULL);

CREATE TABLE ext_events (id TEXT PRIMARY KEY NOT NULL, ext TEXT NOT NULL, body TEXT NOT NULL);

CREATE TABLE ext_event_kinds (ext TEXT NOT NULL, id TEXT NOT NULL, body TEXT NOT NULL, PRIMARY KEY(ext,id));

CREATE TABLE ext_dismissals (ext TEXT NOT NULL, key TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(ext,key));

CREATE TABLE ext_pair_grants (reader TEXT NOT NULL, provider TEXT NOT NULL, body TEXT NOT NULL, granted INTEGER NOT NULL, PRIMARY KEY(reader,provider));

CREATE TABLE ext_import_hook_batches (ext TEXT NOT NULL, receipt TEXT NOT NULL, body TEXT NOT NULL, PRIMARY KEY(ext,receipt));

CREATE TABLE ext_private_data (ext TEXT PRIMARY KEY NOT NULL, body TEXT NOT NULL);

CREATE TABLE ext_event_clock (id INTEGER PRIMARY KEY CHECK(id=1), day TEXT NOT NULL);

CREATE INDEX ext_events_by_owner ON ext_events(ext);

CREATE TRIGGER ext_hook_tx_deleted AFTER DELETE ON finance_transactions BEGIN
      DELETE FROM ext_import_hook_batches WHERE EXISTS(SELECT 1 FROM json_each(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.rows') AS item WHERE json_extract(CASE WHEN item.type='object' THEN item.value ELSE '{}' END,'$.id')=OLD.id);
    END;

CREATE TRIGGER ext_hook_tx_edited AFTER UPDATE ON finance_transactions BEGIN
      DELETE FROM ext_import_hook_batches WHERE EXISTS(SELECT 1 FROM json_each(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.rows') AS item WHERE json_extract(CASE WHEN item.type='object' THEN item.value ELSE '{}' END,'$.id')=OLD.id);
    END;

CREATE TRIGGER ext_hook_posting_deleted AFTER DELETE ON finance_postings BEGIN
      DELETE FROM ext_import_hook_batches WHERE EXISTS(SELECT 1 FROM json_each(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.rows') AS item WHERE json_extract(CASE WHEN item.type='object' THEN item.value ELSE '{}' END,'$.id')=OLD.transaction_id);
    END;

CREATE TRIGGER ext_hook_posting_edited AFTER UPDATE ON finance_postings BEGIN
      DELETE FROM ext_import_hook_batches WHERE EXISTS(SELECT 1 FROM json_each(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.rows') AS item WHERE json_extract(CASE WHEN item.type='object' THEN item.value ELSE '{}' END,'$.id')=OLD.transaction_id);
    END;
