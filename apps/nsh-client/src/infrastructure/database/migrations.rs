/// Every schema change, in order. Never edit one that has shipped.
pub(super) const MIGRATIONS: &[&str] = &[
    // 1: confirmed meals, one JSON body per meal (`navi_health::meal`).
    "CREATE TABLE meals (
        id TEXT PRIMARY KEY NOT NULL,
        day TEXT NOT NULL,
        logged_at_ms INTEGER NOT NULL,
        body TEXT NOT NULL
    );
    CREATE INDEX meals_by_day ON meals (day, logged_at_ms);",
    // 2: body weight, one entry per day (`navi_health::weight`).
    "CREATE TABLE weights (
        day TEXT PRIMARY KEY NOT NULL,
        kg REAL NOT NULL,
        logged_at_ms INTEGER NOT NULL
    );",
    // 3: historical Garmin daily summaries, migrated to wearable_days in 61.
    "CREATE TABLE garmin_days (
        day TEXT PRIMARY KEY NOT NULL,
        body TEXT NOT NULL,
        fetched_at_ms INTEGER NOT NULL
    );",
    // 4: favorites, one JSON body each (`navi_health::favorite`).
    "CREATE TABLE saved_meals (
        id TEXT PRIMARY KEY NOT NULL,
        saved_at_ms INTEGER NOT NULL,
        used_at_ms INTEGER NOT NULL,
        body TEXT NOT NULL
    );",
    // 5: recognition drafts (`features::capture::legacy_meal`); not in backups.
    "CREATE TABLE meal_drafts (
        id TEXT PRIMARY KEY NOT NULL,
        created_at_ms INTEGER NOT NULL,
        body TEXT NOT NULL
    );",
    // 6: the owner's review notes, one line per day (`data::notes`).
    "CREATE TABLE review_notes (
        day TEXT PRIMARY KEY NOT NULL,
        text TEXT NOT NULL,
        updated_at_ms INTEGER NOT NULL
    );",
    // 7: the confirmed double-entry ledger and remembered import rules.
    navi_finance::repository::SCHEMA,
    // 8: text/image recognition drafts, consumed atomically on confirmation.
    "CREATE TABLE capture_drafts (id TEXT PRIMARY KEY NOT NULL, created_at_ms INTEGER NOT NULL, body TEXT NOT NULL);",
    // 9: confirmed balance observations, including zero-difference checks.
    navi_finance::repository::BALANCE_SCHEMA,
    // 10: securities, exact trades and dated manual prices.
    navi_finance::holdings::store::SCHEMA,
    // 11: resumable statement review.
    navi_finance::import::store::SCHEMA,
    // 12: explicit security bindings and verified catalog cache.
    navi_finance::catalog::SCHEMA,
    // 13: dated public quotes, separate from manual prices.
    navi_finance::market::SCHEMA,
    // 14: dated currency conversion rates, with explicit provenance.
    navi_finance::currency::SCHEMA,
    // 15: immutable daily bars and price revisions.
    navi_finance::history::SCHEMA,
    // 16: immutable observed valuations.
    navi_finance::valuation::SCHEMA,
    // 17: estimated body composition, one JSON body per day
    // (`navi_health::bodycomp`); the scale link arrives with NSH Bluetooth.
    "CREATE TABLE body_metrics (
        day TEXT PRIMARY KEY NOT NULL,
        body TEXT NOT NULL,
        fetched_at_ms INTEGER NOT NULL
    );",
    // 18: confirmed scale provenance, private review drafts and local stale-write guards.
    "CREATE TABLE scale_measurements (
        day TEXT PRIMARY KEY NOT NULL,
        session_id TEXT UNIQUE NOT NULL,
        body TEXT NOT NULL
    );
    CREATE TABLE scale_drafts (session_id TEXT PRIMARY KEY NOT NULL, body TEXT NOT NULL);
    CREATE TABLE weight_revisions (day TEXT PRIMARY KEY NOT NULL, revision INTEGER NOT NULL CHECK(revision >= 0));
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
    END;",
    // 19: indexed daily lookup and chronological snapshot pagination.
    navi_finance::valuation::HISTORY_INDEXES,
    // 20: disabled own accounts keep all of their historical postings.
    navi_finance::repository::ARCHIVE_SCHEMA,
    // 21: explicit purposes for own accounts. Existing accounts retain NULL.
    navi_finance::repository::PURPOSE_SCHEMA,
    // 22: durable assistant conversations and owner-approved cross-task memories.
    crate::features::assistant::persistence::SCHEMA,
    // 23: session JSON can contain structured record proposals. No table shape
    // changes; the version prevents older apps from opening incompatible bodies.
    "SELECT 1;",
    // 24: sessions can carry a validated context summary bound to a transcript
    // prefix. Older apps must reject these bodies before loading or restore.
    "SELECT 1;",
    // 25: unified conversations own unsent content, image references, capture
    // reviews and durable record receipts. Linked drafts now travel in backups.
    "SELECT 1;",
    // 26: optional display summaries from earlier conversation builds.
    "SELECT 1;",
    // 27: retry can keep its superseded native turn outside model replay.
    "SELECT 1;",
    // 28: reviewed extension packages, grants, private state and bounded audit.
    // The experimental feature previously created its grant and state tables
    // on first use; retain those rows when upgrading.
    "CREATE TABLE IF NOT EXISTS ext_grants (ext TEXT NOT NULL, permission TEXT NOT NULL, granted INTEGER NOT NULL, PRIMARY KEY (ext, permission));
     CREATE TABLE IF NOT EXISTS ext_state (ext TEXT PRIMARY KEY, enabled INTEGER NOT NULL);
     CREATE TABLE ext_packages (ext TEXT PRIMARY KEY NOT NULL, body TEXT);
     CREATE TABLE ext_storage (ext TEXT PRIMARY KEY NOT NULL, body TEXT NOT NULL);
     CREATE TABLE ext_audit (ext TEXT NOT NULL, at INTEGER NOT NULL, event TEXT NOT NULL);",
    // 29: declarative extension-owned records, including the original typed
    // kind with its value and local date.
    "CREATE TABLE ext_events (id TEXT PRIMARY KEY NOT NULL, ext TEXT NOT NULL, body TEXT NOT NULL);
     CREATE INDEX ext_events_by_owner ON ext_events(ext);",
    // 30: immutable reviewed package history, and host-owned event kind
    // configuration separate from script-writable namespace storage.
    "CREATE TABLE ext_versions (ext TEXT NOT NULL, version TEXT NOT NULL, body TEXT NOT NULL, archived_at_ms INTEGER NOT NULL, PRIMARY KEY(ext,version));
     CREATE TABLE ext_event_kinds (ext TEXT NOT NULL, id TEXT NOT NULL, body TEXT NOT NULL, PRIMARY KEY(ext,id));",
    // 31: host-owned suggestion dismissals; also gates typed assistant
    // extension proposals/receipts and externally parsed import drafts.
    "CREATE TABLE ext_dismissals (ext TEXT NOT NULL, key TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY(ext,key));",
    // 32: exact reader/provider grants and typed event review/control packages.
    "CREATE TABLE ext_pair_grants (reader TEXT NOT NULL, provider TEXT NOT NULL, body TEXT NOT NULL, granted INTEGER NOT NULL, PRIMARY KEY(reader,provider));",
    // 33: inert import-hook suggestions and typed non-view capabilities.
    // Exact committed-row identity must disappear atomically with an Undo
    // or a later ledger edit, even before the reactive UI refreshes.
    "CREATE TABLE ext_import_hook_batches (ext TEXT NOT NULL, receipt TEXT NOT NULL, body TEXT NOT NULL, PRIMARY KEY(ext,receipt));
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
     END;",
    // 34: typed extension-private namespaces and their effective schema.
    "CREATE TABLE ext_private_data (ext TEXT PRIMARY KEY NOT NULL, body TEXT NOT NULL);",
    // 35: device-local foreground period cursor; never replayed by restore.
    "CREATE TABLE ext_event_clock (id INTEGER PRIMARY KEY CHECK(id=1), day TEXT NOT NULL);",
    // 36: service declarations, exact contract pair grants and sample-checked
    // provider packages are new persisted wire contracts (no new tables).
    "SELECT 1;",
    // 37: declared AI tasks and typed model receipts in conversations.
    "SELECT 1;",
    // 38: declared owner-picked file tasks and metadata-only audit events.
    "SELECT 1;",
    // 39: declared read-only source tasks and metadata-only audit events.
    "SELECT 1;",
    // 40: selected-period Review capability and declared sections.
    "SELECT 1;",
    // 41: Review detail projections and owner-action chart/record commands.
    "SELECT 1;",
    // 42: explicitly authorized paged Review finance details and object actions.
    "SELECT 1;",
    // 43: explicitly authorized Review body trends and scoped device workflow.
    "SELECT 1;",
    // 44: explicitly authorized Review event details, associations and composition.
    "SELECT 1;",
    // 45: explicitly authorized fact-filled Review reading and dated note actions.
    "SELECT 1;",
    // 46: explicitly authorized Records day index, pending drafts, utilities and semantic entry.
    "SELECT 1;",
    // 47: fixed-scope Today overview and owner-triggered native workflows.
    "SELECT 1;",
    // 48: grouped portfolio pages and exact allocation projections.
    "SELECT 1;",
    // 49: exact account detail entry, record/check history and native editor tasks.
    "SELECT 1;",
    // 50: exact holding detail entry, price/trade history and native holding tasks.
    "SELECT 1;",
    // 51: standalone valuation maintenance provider and exact saved observation history.
    "SELECT 1;",
    // 52: independent recorded net-worth snapshot provider and read grant.
    "SELECT 1;",
    // 53: exact historical rate entry in the valuation feature family.
    "SELECT 1;",
    // 54: full asset-history provider and archive feature routes.
    "SELECT 1;",
    // 55: strict format-1 extension package bodies and proposal contracts.
    "SELECT 1;",
    // 56: normalized conversation rows, independent composer and execution state.
    crate::features::assistant::persistence::NORMALIZED_SCHEMA,
    // 57: permanent logical conversations and ordered bounded context segments.
    crate::features::assistant::persistence::THREAD_SCHEMA,
    // 58: logical tasks, owner turns, distinct attempts and exact artifact references.
    crate::features::assistant::persistence::TASK_SCHEMA,
    // 59: unsigned extension installers are retired. Keep namespaces and
    // business records; an optional extension must be installed afresh.
    // Active core slots are repopulated from the signed app bundle.
    "CREATE TABLE ext_bundled (ext TEXT PRIMARY KEY NOT NULL, root TEXT NOT NULL);
     INSERT OR IGNORE INTO ext_state(ext,enabled)
       SELECT ext,0 FROM ext_packages WHERE body IS NOT NULL;
     DELETE FROM ext_packages
       WHERE body IS NOT NULL AND ext IN ('today-overview','records-overview','asset-overview','review-overview','valuation-maintenance')
       AND json_type(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.package') IS NOT 'text'
       AND ext NOT IN (SELECT ext FROM ext_private_data)
       AND ext NOT IN (SELECT ext FROM ext_events)
       AND ext NOT IN (SELECT ext FROM ext_event_kinds);
     UPDATE ext_state SET enabled=0 WHERE ext IN (
       SELECT ext FROM ext_packages WHERE body IS NOT NULL
       AND json_type(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.package') IS NOT 'text');
     UPDATE ext_packages SET body=NULL WHERE body IS NOT NULL
       AND json_type(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.package') IS NOT 'text';
     DELETE FROM ext_versions
       WHERE json_type(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.package') IS NOT 'text';
     DELETE FROM ext_pair_grants WHERE reader NOT IN (SELECT ext FROM ext_packages WHERE body IS NOT NULL);
     UPDATE ext_pair_grants SET granted=0 WHERE provider NOT IN (SELECT ext FROM ext_packages WHERE body IS NOT NULL);
     DELETE FROM ext_import_hook_batches WHERE ext NOT IN (SELECT ext FROM ext_packages WHERE body IS NOT NULL);",
    // 60: typed statement reports retain canonical source; new agent contexts
    // extend the serialized package manifest. Older apps cannot read these.
    "SELECT 1;",
    // 61: keep original measurements under their provider namespace. Retire
    // incompatible vendor-management packages and their grants without deleting
    // private namespaces or domain records. Reinstall requires a fresh review
    // of the generic integration's network and observation-write permissions.
    "CREATE TABLE wearable_days (
        source TEXT NOT NULL,
        day TEXT NOT NULL,
        body TEXT NOT NULL,
        fetched_at_ms INTEGER NOT NULL,
        PRIMARY KEY(source,day)
    );
    INSERT INTO wearable_days(source,day,body,fetched_at_ms)
        SELECT 'garmin-health',day,body,fetched_at_ms FROM garmin_days;
    DROP TABLE garmin_days;
    CREATE TEMP TABLE retired_integrations AS
        SELECT ext FROM ext_grants WHERE permission='manage-garmin'
        UNION SELECT ext FROM ext_packages WHERE ext='garmin-health';
    INSERT OR IGNORE INTO ext_packages(ext,body)
        SELECT ext,NULL FROM retired_integrations;
    INSERT OR IGNORE INTO ext_state(ext,enabled)
        SELECT ext,0 FROM retired_integrations;
    UPDATE ext_packages SET body=NULL WHERE ext IN (SELECT ext FROM retired_integrations);
    UPDATE ext_state SET enabled=0 WHERE ext IN (SELECT ext FROM retired_integrations);
    DELETE FROM ext_versions WHERE ext IN (SELECT ext FROM retired_integrations);
    DELETE FROM ext_bundled WHERE ext IN (SELECT ext FROM retired_integrations);
    DELETE FROM ext_pair_grants WHERE reader IN (SELECT ext FROM retired_integrations);
    UPDATE ext_pair_grants SET granted=0 WHERE provider IN (SELECT ext FROM retired_integrations);
    DELETE FROM ext_import_hook_batches WHERE ext IN (SELECT ext FROM retired_integrations);
    DELETE FROM ext_grants WHERE ext IN (SELECT ext FROM retired_integrations);
    DROP TABLE retired_integrations;",
    // 62: Old private reviews did not identify a permitted measurement
    // extension. Keep their confirmed history, but never transfer an
    // unconfirmed write authority to a newly installed provider.
    "DELETE FROM scale_drafts WHERE
       json_type(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.preview.source.extension') IS NOT 'text'
       OR json_type(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.preview.source.version') IS NOT 'text';",
    // 63: explicitly provided payment receipts awaiting batch confirmation.
    navi_finance::import::receipts::SCHEMA,
    // 64: opaque diagnostic correlation for pending receipts.
    navi_finance::import::receipts::TRACE_SCHEMA,
    // 65: native history is the only source for assistant run details.
    crate::features::assistant::persistence::ATTEMPT_METADATA_SCHEMA,
    // 66: owner-approved memory streams and their current projection.
    crate::features::assistant::persistence::MEMORY_SCHEMA,
    // 67: other normalized receipts explicitly linked to a single payment.
    navi_finance::import::receipts::LINK_SCHEMA,
];
