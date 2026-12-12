//! The app's SQLite database, `naviwealth.sqlite` in its data directory.
//! The file sits in the app's private storage, which Android encrypts at
//! rest; the database itself is not encrypted (Personal Local Scope). Hosts that keep
//! no files for the app (headless tests without a data directory) get an
//! in-memory database instead.
//!
//! Schema changes are appended to [`MIGRATIONS`]; `PRAGMA user_version`
//! records how many have run, and each runs in its own transaction.

use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
    rc::Rc,
};

use nsh_core::prelude::*;
use rusqlite::Connection;

mod bundled_defaults;

const FILE: &str = "naviwealth.sqlite";
const SIGNED_EXTENSIONS_SCHEMA: u32 = 59;

/// Every schema change, in order. Never edit one that has shipped.
const MIGRATIONS: &[&str] = &[
    // 1: confirmed meals, one JSON body per meal (`domain::meal`).
    "CREATE TABLE meals (
        id TEXT PRIMARY KEY NOT NULL,
        day TEXT NOT NULL,
        logged_at_ms INTEGER NOT NULL,
        body TEXT NOT NULL
    );
    CREATE INDEX meals_by_day ON meals (day, logged_at_ms);",
    // 2: body weight, one entry per day (`domain::weight`).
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
    // 4: favorites, one JSON body each (`domain::favorite`).
    "CREATE TABLE saved_meals (
        id TEXT PRIMARY KEY NOT NULL,
        saved_at_ms INTEGER NOT NULL,
        used_at_ms INTEGER NOT NULL,
        body TEXT NOT NULL
    );",
    // 5: recognition drafts (`domain::legacy_meal`); not in backups.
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
    super::assistant_store::SCHEMA,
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
    super::assistant_store::NORMALIZED_SCHEMA,
    // 57: permanent logical conversations and ordered bounded context segments.
    super::assistant_store::THREAD_SCHEMA,
    // 58: logical tasks, owner turns, distinct attempts and exact artifact references.
    super::assistant_store::TASK_SCHEMA,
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
];

#[derive(Clone, Default)]
struct Db(Option<Rc<Connection>>, Option<PathBuf>);

impl PartialEq for Db {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

fn db() -> Signal<Db> {
    global::<Db>()
}

/// Synchronous opening for small in-memory probes and unit fixtures.
#[cfg(test)]
pub fn open() -> Result<(), String> {
    if db().with_untracked(|db| db.0.is_some()) {
        return Ok(());
    }
    let dir = data_dir();
    let connection = prepare(dir.as_deref())?;
    publish_connection(connection, dir.as_deref());
    Ok(())
}

fn prepare(dir: Option<&Path>) -> Result<Connection, String> {
    let connection = match dir {
        Some(dir) => {
            sweep_scratch(dir);
            open_file(dir)
        }
        None => navi_storage::memory(MIGRATIONS),
    }
    .map_err(|error| error.to_string())?;
    bundled_defaults::upgrade(&connection).map_err(|error| error.to_string())?;
    super::assistant_store::discard_incompatible_extension_proposals(&connection)?;
    Ok(connection)
}

fn publish_connection(connection: Connection, dir: Option<&Path>) {
    db().set(Db(Some(Rc::new(connection)), dir.map(|dir| dir.join(FILE))));
}

/// Open, migrate and validate the initial snapshot on a worker, before the
/// engine ever observes the connection. The single primary connection then
/// moves to the owner thread for explicit confirmation transactions.
pub(crate) async fn initialize<T: Send + 'static>(
    load: impl FnOnce(&Connection) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    if db().with_untracked(|db| db.0.is_some()) {
        return with(load).ok_or("database unavailable")?;
    }
    let diagnostic = super::diagnostics::Operation::start("database", "database.initialize");
    let dir = data_dir();
    let worker_dir = dir.clone();
    let prepared = blocking(move || {
        let connection = prepare(worker_dir.as_deref())?;
        let snapshot = load(&connection)?;
        Ok::<_, String>((connection, snapshot))
    })
    .await;
    let (connection, snapshot) = match prepared {
        Ok(Ok(result)) => result,
        Ok(Err(error)) => {
            diagnostic.finish_as("failed", "database.init_failed");
            return Err(error);
        }
        Err(error) => {
            diagnostic.finish_as("failed", "database.worker_failed");
            return Err(error.to_string());
        }
    };
    publish_connection(connection, dir.as_deref());
    diagnostic.finish("success");
    Ok(snapshot)
}

/// A heavy read runs independently of the primary writer under SQLite WAL.
/// The worker has no application signals, and the connection cannot mutate
/// the live database. In-memory headless probes have no separate disk file.
async fn read_task<T: Send + 'static>(
    job: impl FnOnce(&Connection) -> T + Send + 'static,
) -> Result<T, String> {
    let (open, path) = db().with_untracked(|db| (db.0.is_some(), db.1.clone()));
    if !open {
        return Err("database unavailable".into());
    }
    match path {
        None => with(job).ok_or("database unavailable".into()),
        Some(path) => blocking(move || {
            let c = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(|e| e.to_string())?;
            c.busy_timeout(std::time::Duration::from_secs(5))
                .map_err(|e| e.to_string())?;
            Ok(job(&c))
        })
        .await
        .map_err(|e| e.to_string())?,
    }
}

pub(super) async fn read<T: Send + 'static>(
    job: impl FnOnce(&Connection) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    read_task(move |c| consistent_read(c, job)).await?
}

fn consistent_read<T>(
    connection: &Connection,
    job: impl FnOnce(&Connection) -> Result<T, String>,
) -> Result<T, String> {
    // Hold the first observed WAL revision across every SELECT in the job.
    // VACUUM-based exports deliberately use read_task directly instead.
    let transaction = connection
        .unchecked_transaction()
        .map_err(|e| e.to_string())?;
    let result = job(&transaction)?;
    transaction.commit().map_err(|e| e.to_string())?;
    Ok(result)
}

fn open_file(dir: &Path) -> Result<Connection, navi_storage::Error> {
    navi_storage::open(&dir.join(FILE), MIGRATIONS)
}

/// A seed catalog beside the database, installed once when none is stored.
/// The offline bootstrap for tests and manual recovery; a downloaded
/// release replaces it afterwards.
pub fn catalog_seed() -> Option<String> {
    std::fs::read_to_string(data_dir()?.join("catalog-seed.ndjson")).ok()
}

pub(super) fn migrate(connection: &mut Connection) -> Result<(), navi_storage::Error> {
    navi_storage::migrate(connection, MIGRATIONS)
}

/// The schema version this app writes: how many migrations exist.
pub const SCHEMA: u32 = MIGRATIONS.len() as u32;

/// What a backup carries and a restore replaces: each table and its columns.
const HEALTH_TABLES: &[(&str, &str)] = &[
    ("meals", "id, day, logged_at_ms, body"),
    ("weights", "day, kg, logged_at_ms"),
    ("wearable_days", "source, day, body, fetched_at_ms"),
    ("saved_meals", "id, saved_at_ms, used_at_ms, body"),
    ("review_notes", "day, text, updated_at_ms"),
    ("body_metrics", "day, body, fetched_at_ms"),
    ("scale_measurements", "day, session_id, body"),
];

const EXTENSION_TABLES: &[(&str, &str)] = &[
    ("ext_grants", "ext, permission, granted"),
    ("ext_state", "ext, enabled"),
    ("ext_packages", "ext, body"),
    ("ext_bundled", "ext, root"),
    ("ext_storage", "ext, body"),
    ("ext_audit", "ext, at, event"),
];
const EVENT_TABLE: (&str, &str) = ("ext_events", "id, ext, body");
const VERSION_TABLE: (&str, &str) = ("ext_versions", "ext, version, body, archived_at_ms");
const OWNER_KIND_TABLE: (&str, &str) = ("ext_event_kinds", "ext, id, body");
const DISMISSAL_TABLE: (&str, &str) = ("ext_dismissals", "ext, key, at");
const PAIR_TABLE: (&str, &str) = ("ext_pair_grants", "reader, provider, body, granted");
const HOOK_TABLE: (&str, &str) = ("ext_import_hook_batches", "ext, receipt, body");
const PRIVATE_DATA_TABLE: (&str, &str) = ("ext_private_data", "ext, body");

/// Why a restore was refused; nothing changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestoreError {
    /// The file is not a readable database of this app.
    Unreadable,
    /// It was written by a newer version of the app.
    Newer,
    /// The device could not write.
    Storage,
}

const SCRATCH_SIDECARS: &[&str] = &["", "-wal", "-shm", "-journal"];

fn scratch_lock(dir: &Path) -> io::Result<File> {
    fs::create_dir_all(dir)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(".naviwealth-backup.lock"))?;
    lock.try_lock()?;
    Ok(lock)
}

/// Decrypted snapshots and restores used these names in earlier releases too.
fn is_scratch_name(name: &str) -> bool {
    let Some((pid, suffix)) = name
        .strip_prefix("snapshot-")
        .or_else(|| name.strip_prefix("restore-"))
        .and_then(|name| name.split_once(".sqlite"))
    else {
        return false;
    };
    !pid.is_empty()
        && pid.bytes().all(|b| b.is_ascii_digit())
        && pid.parse::<u32>().is_ok()
        && SCRATCH_SIDECARS.contains(&suffix)
}

fn sweep_scratch(dir: &Path) {
    // An app process using this directory may already be backing up or restoring.
    let Ok(_lock) = scratch_lock(dir) else {
        return;
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_str().is_some_and(is_scratch_name) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

struct Scratch {
    path: PathBuf,
    _lock: File,
}

impl Scratch {
    fn new(dir: &Path, name: &str) -> io::Result<Self> {
        let lock = scratch_lock(dir)?;
        let scratch = Self {
            path: dir.join(format!("{name}-{}.sqlite", std::process::id())),
            _lock: lock,
        };
        scratch.remove_files();
        Ok(scratch)
    }

    fn remove_files(&self) {
        for suffix in SCRATCH_SIDECARS {
            let mut path = self.path.as_os_str().to_owned();
            path.push(suffix);
            let _ = fs::remove_file(path);
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        self.remove_files();
    }
}

fn scratch_dir() -> PathBuf {
    data_dir().unwrap_or_else(|| std::env::temp_dir().join("naviwealth-backup"))
}

/// Provider quotes, daily bars and the public catalog can be fetched again.
/// Manual prices, valuations, FX rates and the owner's security bindings
/// travel with the backup.
const PUBLIC_CACHES: &[&str] = &[
    "finance_market_quotes",
    "finance_daily_bars",
    "securities_catalog",
];

/// Device-local recognition evidence and concurrency guards are not records.
/// Statement import reviews keep their existing finance backup contract.
const PRIVATE_TABLES: &[&str] = &["meal_drafts", "scale_drafts", "weight_revisions"];

/// A consistent copy of the whole database, as file bytes, with public
/// caches emptied and their pages reclaimed.
pub async fn snapshot() -> Result<Vec<u8>, String> {
    let dir = scratch_dir();
    read_task(move |c| {
        let temp = Scratch::new(&dir, "snapshot").map_err(|e| e.to_string())?;
        snapshot_file(c, &temp.path)
    })
    .await?
}

/// Normal exports must be accepted by the current package gate. The raw
/// pre-restore safety copy deliberately keeps even incompatible package bytes.
#[derive(Debug)]
pub(super) enum SnapshotError {
    Storage,
    IncompatibleExtensions,
}

pub(super) async fn export_snapshot(
    include_photos: bool,
) -> Result<(Vec<u8>, HashSet<String>), SnapshotError> {
    let dir = scratch_dir();
    read_task(move |c| {
        let temp = Scratch::new(&dir, "snapshot").map_err(|_| SnapshotError::Storage)?;
        let copy = snapshot_copy(c, &temp.path).map_err(|_| SnapshotError::Storage)?;
        if !valid_package_bodies(&copy).map_err(|_| SnapshotError::Storage)? {
            return Err(SnapshotError::IncompatibleExtensions);
        }
        let names = if include_photos {
            snapshot_photo_names(&copy).map_err(|_| SnapshotError::Storage)?
        } else {
            HashSet::new()
        };
        drop(copy);
        let bytes = std::fs::read(&temp.path).map_err(|_| SnapshotError::Storage)?;
        Ok((bytes, names))
    })
    .await
    .map_err(|_| SnapshotError::Storage)?
}

fn snapshot_photo_names(copy: &Connection) -> Result<HashSet<String>, String> {
    let mut names = super::assistant_store::photo_names(copy)?;
    names.extend(
        navi_health::store::meals(copy)
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter_map(|meal| meal.photo),
    );
    names.extend(
        navi_health::store::favorites(copy)
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter_map(|favorite| favorite.photo),
    );
    Ok(names)
}

fn valid_package_bodies(connection: &Connection) -> rusqlite::Result<bool> {
    let mut query = connection.prepare(
        "SELECT ext,body,NULL FROM ext_packages WHERE body IS NOT NULL
         UNION ALL SELECT ext,body,version FROM ext_versions",
    )?;
    let rows = query.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    })?;
    for row in rows {
        let (id, body, version) = row?;
        if navi_extensions::Package::parse_revision(body.as_bytes(), &id, version.as_deref())
            .is_err()
        {
            return Ok(false);
        }
    }
    Ok(true)
}

fn snapshot_file(connection: &Connection, path: &Path) -> Result<Vec<u8>, String> {
    drop(snapshot_copy(connection, path)?);
    std::fs::read(path).map_err(|error| error.to_string())
}

fn snapshot_copy(connection: &Connection, path: &Path) -> Result<Connection, String> {
    // Prepare the copy directly rather than first reading its entire file.
    connection
        .execute("VACUUM INTO ?1", [path.to_string_lossy()])
        .map_err(|error| error.to_string())?;
    let copy = Connection::open(path).map_err(|error| error.to_string())?;
    for table in PUBLIC_CACHES.iter().chain(PRIVATE_TABLES) {
        copy.execute(&format!("DELETE FROM {table}"), [])
            .map_err(|error| error.to_string())?;
    }
    super::assistant_store::prune_unlinked_drafts(&copy)?;
    super::assistant_store::validate_conversation_drafts(&copy)?;
    copy.execute("VACUUM", [])
        .map_err(|error| error.to_string())?;
    Ok(copy)
}

/// Health-only backups (schema 1–6) replace Health records and preserve the
/// current ledger. Backups from schema 7 onward replace both domains. The
/// whole replacement is atomic and validated before touching current rows.
pub(super) struct PreparedRestore {
    source: Scratch,
    tables: Vec<(&'static str, &'static str)>,
}

pub(super) async fn prepare_replace(
    file: Vec<u8>,
    photos: std::collections::HashMap<String, String>,
) -> Result<PreparedRestore, RestoreError> {
    let dir = scratch_dir();
    read_task(move |current| {
        let source = Scratch::new(&dir, "restore").map_err(|_| RestoreError::Storage)?;
        fs::write(&source.path, file).map_err(|_| RestoreError::Storage)?;
        let tables = prepare_source(current, &source.path, &photos)?;
        Ok(PreparedRestore { source, tables })
    })
    .await
    .map_err(|_| RestoreError::Storage)?
}

pub(super) fn replace_prepared(prepared: PreparedRestore) -> Result<(), RestoreError> {
    with(|c| replace_tables(c, &prepared.source.path, &prepared.tables))
        .unwrap_or(Err(RestoreError::Storage))
}

/// What a database holds, for a restore's impact: counts the owner recognizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Contents {
    pub accounts: i64,
    pub transactions: i64,
    pub meals: i64,
    pub weights: i64,
    pub conversations: i64,
}

fn contents_of(c: &Connection) -> rusqlite::Result<Contents> {
    let count = |table: &str| -> rusqlite::Result<i64> {
        let exists: bool = c.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
            [table],
            |r| r.get(0),
        )?;
        if !exists {
            return Ok(0);
        }
        c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
    };
    // The permanent, empty Main shell is not user data; bounded context
    // rollovers must not inflate the restore preview's conversation count.
    let threaded: bool = c.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='assistant_threads')",
        [],
        |row| row.get(0),
    )?;
    let conversations = if threaded {
        c.query_row(
            "SELECT COUNT(*) FROM assistant_threads t WHERE EXISTS(
                SELECT 1 FROM assistant_thread_segments m WHERE m.thread_id=t.id)",
            [],
            |row| row.get(0),
        )?
    } else {
        count("assistant_sessions")?
    };
    Ok(Contents {
        accounts: count("finance_accounts")?,
        transactions: count("finance_transactions")?,
        meals: count("meals")?,
        weights: count("weights")?,
        conversations,
    })
}

/// What the device holds now.
pub fn current_contents() -> Option<Contents> {
    with(|c| contents_of(c).ok()).flatten()
}

/// Dry run the actual replacement on a disposable SQLite copy of the current
/// database. This exercises migration, integrity, version, merges and destination
/// constraints without attaching or writing the incoming backup to live data.
pub async fn inspect(file: Vec<u8>) -> Result<(Vec<u8>, Contents), RestoreError> {
    let dir = scratch_dir();
    read_task(move |current| {
        let contents = inspect_on(current, &dir, &file)?;
        Ok((file, contents))
    })
    .await
    .map_err(|_| RestoreError::Storage)?
}

fn inspect_on(current: &Connection, dir: &Path, file: &[u8]) -> Result<Contents, RestoreError> {
    let source = Scratch::new(dir, "restore").map_err(|_| RestoreError::Storage)?;
    fs::write(&source.path, file).map_err(|_| RestoreError::Storage)?;
    // The paired scratch uses the same process/file lock. Both names are
    // recognized by the startup sweeper after an interrupted verification.
    let candidate = Scratch {
        path: source
            .path
            .with_file_name(format!("snapshot-{}.sqlite", std::process::id())),
        _lock: source
            ._lock
            .try_clone()
            .map_err(|_| RestoreError::Storage)?,
    };
    candidate.remove_files();
    current
        .execute("VACUUM INTO ?1", [candidate.path.to_string_lossy()])
        .map_err(|_| RestoreError::Storage)?;
    let destination = Connection::open(&candidate.path).map_err(|_| RestoreError::Storage)?;
    restore_file_with_photos(&destination, &source.path, &Default::default())?;
    contents_of(&destination).map_err(|_| RestoreError::Storage)
}

/// Where the safety copy taken before a restore is kept: the app's private storage.
pub fn safety_dir() -> PathBuf {
    data_dir()
        .unwrap_or_else(|| std::env::temp_dir().join("naviwealth-backup"))
        .join("safety")
}

#[cfg(test)]
fn restore_file(connection: &Connection, path: &Path) -> Result<(), RestoreError> {
    restore_file_with_photos(connection, path, &Default::default())
}

fn restore_file_with_photos(
    connection: &Connection,
    path: &Path,
    photos: &std::collections::HashMap<String, String>,
) -> Result<(), RestoreError> {
    let tables = prepare_source(connection, path, photos)?;
    replace_tables(connection, path, &tables)
}

fn prepare_source(
    connection: &Connection,
    path: &Path,
    photos: &std::collections::HashMap<String, String>,
) -> Result<Vec<(&'static str, &'static str)>, RestoreError> {
    let mut restored = Connection::open(path).map_err(|_| RestoreError::Unreadable)?;
    restored
        .pragma_update(None, "trusted_schema", false)
        .map_err(|_| RestoreError::Unreadable)?;
    let ok: String = restored
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|_| RestoreError::Unreadable)?;
    let version: u32 = restored
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(|_| RestoreError::Unreadable)?;
    if ok != "ok" || version == 0 {
        return Err(RestoreError::Unreadable);
    }
    if version > SCHEMA {
        return Err(RestoreError::Newer);
    }
    migrate(&mut restored).map_err(|_| RestoreError::Unreadable)?;
    bundled_defaults::upgrade(&restored).map_err(|_| RestoreError::Unreadable)?;
    if version < SIGNED_EXTENSIONS_SCHEMA {
        super::assistant_store::discard_incompatible_extension_proposals(&restored)
            .map_err(|_| RestoreError::Unreadable)?;
    }
    super::assistant_store::prune_unlinked_drafts(&restored)
        .map_err(|_| RestoreError::Unreadable)?;
    validate_restored(&restored).map_err(|_| RestoreError::Unreadable)?;
    if (28..30).contains(&version) {
        // Older extension backups do not carry every current namespace:
        // retain event/owner-kind configuration and version history that
        // their schema could not represent, before atomic replacement.
        preserve_event_namespaces(connection, &restored, version)
            .map_err(|_| RestoreError::Storage)?;
    }
    if (28..32).contains(&version) {
        preserve_pair_namespaces(connection, &restored, version)
            .map_err(|_| RestoreError::Unreadable)?;
    }
    if (28..30).contains(&version) {
        preserve_extension_versions(connection, &restored).map_err(|_| RestoreError::Unreadable)?;
    }
    if (28..34).contains(&version) {
        preserve_private_namespaces(connection, &restored).map_err(|_| RestoreError::Unreadable)?;
        validate_extensions(&restored).map_err(|_| RestoreError::Unreadable)?;
    }
    remap_photos(&restored, photos).map_err(|_| RestoreError::Unreadable)?;
    // Scale review drafts are never imported. Clearing the source first lets the
    // normal table replacement invalidate current drafts in the same transaction.
    restored
        .execute("DELETE FROM scale_drafts", [])
        .map_err(|_| RestoreError::Unreadable)?;
    // A restored run is an interrupted conversation, never authorization to
    // execute tools. Keep this normalization in the source copy so replacement
    // remains atomic with all business records.
    super::assistant_store::recover(&restored).map_err(|_| RestoreError::Unreadable)?;
    drop(restored);
    let mut tables = HEALTH_TABLES.to_vec();
    tables.push(("scale_drafts", "session_id, body"));
    if version >= 7 {
        tables.extend_from_slice(navi_finance::repository::TABLES);
    }
    // Backups made before the assistant existed preserve today's conversations
    // and memories, like old health-only backups preserve the current ledger.
    if version >= 22 {
        tables.extend_from_slice(super::assistant_store::TABLES);
        tables.push(("capture_drafts", "id, created_at_ms, body"));
    }
    if version >= 28 {
        tables.extend_from_slice(EXTENSION_TABLES);
        tables.push(VERSION_TABLE);
        tables.push(PAIR_TABLE);
        tables.push(PRIVATE_DATA_TABLE);
    }
    if version >= 29 {
        tables.push(EVENT_TABLE);
    }
    if version >= 30 {
        tables.push(OWNER_KIND_TABLE);
    }
    if version >= 31 {
        tables.push(DISMISSAL_TABLE);
    }
    // Older snapshots cannot identify pending receipt-bound hook candidates.
    // Clear them on every restore unless the verified source contains them.
    tables.push(HOOK_TABLE);
    Ok(tables)
}

fn replace_tables(
    connection: &Connection,
    path: &Path,
    tables: &[(&str, &str)],
) -> Result<(), RestoreError> {
    navi_storage::replace_tables(connection, path, tables).map_err(|error| {
        let failure = match error {
            navi_storage::Error::Sql(rusqlite::Error::SqliteFailure(error, _))
                if error.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                RestoreError::Unreadable
            }
            _ => RestoreError::Storage,
        };
        // The preview's isolated dry-run also uses this path, before a
        // confirmed restore operation exists. Retain its typed dev signal.
        log::error!("db: restore replacement failed ({failure:?})");
        failure
    })
}

/// Old backups still restore ordinary extension state. Whole namespaces
/// introduced by the newer event/owner-kind schema are merged on scratch.
fn preserve_event_namespaces(
    current: &Connection,
    restored: &Connection,
    version: u32,
) -> rusqlite::Result<()> {
    let mut ids = std::collections::BTreeSet::<String>::new();
    if version == 28 {
        let mut records = current.prepare("SELECT DISTINCT ext FROM ext_events")?;
        for id in records.query_map([], |r| r.get::<_, String>(0))? {
            ids.insert(id?);
        }
    }
    let mut kinds = current.prepare("SELECT DISTINCT ext FROM ext_event_kinds")?;
    for id in kinds.query_map([], |r| r.get::<_, String>(0))? {
        ids.insert(id?);
    }
    let mut packages = current.prepare("SELECT ext,body FROM ext_packages")?;
    for row in packages.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
    })? {
        let (id, body) = row?;
        if (version == 28 && id == "events" && body.is_none())
            || body.as_deref().is_some_and(|body| {
                navi_extensions::Package::parse_revision(body.as_bytes(), &id, None).is_ok_and(
                    |package| {
                        package.manifest.owner_defined_kinds
                            || (version == 28 && !package.manifest.record_kinds.is_empty())
                    },
                )
            })
        {
            ids.insert(id);
        }
    }
    let tx = restored.unchecked_transaction()?;
    // All table and column names are the fixed migration inventory; owner
    // namespace values and copied cells are always bound parameters.
    copy_extension_namespaces(
        current,
        &tx,
        &ids,
        &[EXTENSION_TABLES, &[EVENT_TABLE, OWNER_KIND_TABLE]].concat(),
    )?;
    tx.commit()
}

fn copy_extension_namespaces(
    current: &Connection,
    tx: &Connection,
    ids: &std::collections::BTreeSet<String>,
    tables: &[(&str, &str)],
) -> rusqlite::Result<()> {
    use rusqlite::types::Value;
    for id in ids {
        for (table, columns) in tables {
            let mut query =
                current.prepare(&format!("SELECT {columns} FROM {table} WHERE ext=?1"))?;
            let width = query.column_count();
            let rows = query.query_map([&id], |r| {
                (0..width)
                    .map(|i| r.get::<_, Value>(i))
                    .collect::<rusqlite::Result<Vec<_>>>()
            })?;
            tx.execute(&format!("DELETE FROM {table} WHERE ext=?1"), [&id])?;
            let insert = format!(
                "INSERT INTO {table}({columns}) VALUES({})",
                vec!["?"; width].join(",")
            );
            for row in rows {
                tx.execute(&insert, rusqlite::params_from_iter(row?))?;
            }
        }
    }
    Ok(())
}

/// Backups made before pair grants existed cannot re-enable an earlier
/// provider or replace a reader's declared scope. Keep these entire linked
/// namespaces and decisions while restoring all unrelated data normally.
fn preserve_pair_namespaces(
    current: &Connection,
    restored: &Connection,
    version: u32,
) -> rusqlite::Result<()> {
    let mut query = current.prepare("SELECT reader,provider,body,granted FROM ext_pair_grants")?;
    let rows = query
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let ids = rows
        .iter()
        .flat_map(|(reader, provider, _, _)| [reader.clone(), provider.clone()])
        .collect::<std::collections::BTreeSet<_>>();
    let mut tables = EXTENSION_TABLES.to_vec();
    tables.extend([EVENT_TABLE, OWNER_KIND_TABLE]);
    if version >= 30 {
        tables.push(VERSION_TABLE);
    }
    if version >= 31 {
        tables.push(DISMISSAL_TABLE);
    }
    let tx = restored.unchecked_transaction()?;
    copy_extension_namespaces(current, &tx, &ids, &tables)?;
    tx.execute("DELETE FROM ext_pair_grants", [])?;
    for row in rows {
        tx.execute(
            "INSERT INTO ext_pair_grants VALUES(?1,?2,?3,?4)",
            rusqlite::params![row.0, row.1, row.2, row.3],
        )?;
    }
    tx.commit()
}

/// A pre-private-data backup cannot describe newer typed namespaces. Retain
/// those packages and their complete data/history, rather than restoring code
/// that would no longer understand the live schema. Inbound choices in the
/// backup remain valid only when the provider still exists.
fn preserve_private_namespaces(
    current: &Connection,
    restored: &Connection,
) -> rusqlite::Result<()> {
    let mut q = current.prepare("SELECT ext FROM ext_private_data")?;
    let ids = q
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<std::collections::BTreeSet<_>>>()?;
    let tx = restored.unchecked_transaction()?;
    let mut tables = EXTENSION_TABLES.to_vec();
    tables.extend([
        EVENT_TABLE,
        OWNER_KIND_TABLE,
        VERSION_TABLE,
        DISMISSAL_TABLE,
        PRIVATE_DATA_TABLE,
    ]);
    copy_extension_namespaces(current, &tx, &ids, &tables)?;
    for id in &ids {
        tx.execute("DELETE FROM ext_pair_grants WHERE reader=?1", [id])?;
        let mut q =
            current.prepare("SELECT provider,body,granted FROM ext_pair_grants WHERE reader=?1")?;
        for row in q.query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
            ))
        })? {
            let (provider, body, granted) = row?;
            tx.execute(
                "INSERT INTO ext_pair_grants VALUES(?1,?2,?3,?4)",
                rusqlite::params![id, provider, body, granted],
            )?;
        }
        // Old receipt-bound effects cannot be replayed with a retained package.
        tx.execute("DELETE FROM ext_import_hook_batches WHERE ext=?1", [id])?;
    }
    // A retained tombstone or a dependency absent from the old backup must
    // suspend the grant just as normal uninstall does. Never grant anew.
    tx.execute("UPDATE ext_pair_grants SET granted=0 WHERE granted=1 AND NOT EXISTS(SELECT 1 FROM ext_packages WHERE ext=provider AND body IS NOT NULL)", [])?;
    tx.commit()
}

/// Preserve reviewed revisions through pre-v30 restores. If an older backup
/// selects a former current version, retain the revision it replaces and
/// remove the selected exact revision from the archive. A conflicting reused
/// version label is never silently overwritten.
fn preserve_extension_versions(
    current: &Connection,
    restored: &Connection,
) -> rusqlite::Result<()> {
    use navi_extensions::Package;
    use rusqlite::OptionalExtension;
    fn packages(c: &Connection) -> rusqlite::Result<std::collections::BTreeMap<String, Package>> {
        let mut q = c.prepare("SELECT ext,body FROM ext_packages WHERE body IS NOT NULL")?;
        let mut result = std::collections::BTreeMap::new();
        for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, body) = row?;
            let package = Package::parse_revision(body.as_bytes(), &id, None)
                .map_err(|_| rusqlite::Error::InvalidQuery)?;
            result.insert(id, package);
        }
        Ok(result)
    }
    let previous = packages(current)?;
    let selected = packages(restored)?;
    let tx = restored.unchecked_transaction()?;
    let mut history =
        current.prepare("SELECT ext,version,body,archived_at_ms FROM ext_versions")?;
    for row in history.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
        ))
    })? {
        let (id, version, body, at) = row?;
        tx.execute(
            "INSERT INTO ext_versions VALUES(?1,?2,?3,?4)",
            rusqlite::params![id, version, body, at],
        )?;
    }
    for (id, package) in &previous {
        if selected
            .get(id)
            .is_some_and(|next| next.manifest.version == package.manifest.version)
        {
            if selected.get(id) != Some(package) {
                return Err(rusqlite::Error::InvalidQuery);
            }
            continue;
        }
        let body = package
            .encode()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        tx.execute(
            "INSERT INTO ext_versions VALUES(?1,?2,?3,?4)",
            rusqlite::params![
                id,
                package.manifest.version,
                body,
                jiff::Timestamp::now().as_millisecond()
            ],
        )?;
    }
    for (id, package) in &selected {
        let archived: Option<String> = tx
            .query_row(
                "SELECT body FROM ext_versions WHERE ext=?1 AND version=?2",
                rusqlite::params![id, package.manifest.version],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(body) = archived {
            let prior =
                Package::parse_revision(body.as_bytes(), id, Some(&package.manifest.version))
                    .map_err(|_| rusqlite::Error::InvalidQuery)?;
            if prior != *package {
                return Err(rusqlite::Error::InvalidQuery);
            }
            tx.execute(
                "DELETE FROM ext_versions WHERE ext=?1 AND version=?2",
                rusqlite::params![id, package.manifest.version],
            )?;
        }
    }
    tx.commit()
}

/// Photo names are storage references, not meal identities. Repoint only the
/// validated source copy before its rows enter the destination transaction.
fn remap_photos(
    connection: &Connection,
    names: &std::collections::HashMap<String, String>,
) -> Result<(), String> {
    // An absent incoming image must not accidentally resolve to an unrelated
    // file already on this device. Keep its slot but use a fresh unavailable ref.
    let mut conversation_names = names.clone();
    for name in super::assistant_store::photo_names(connection)? {
        if let std::collections::hash_map::Entry::Vacant(entry) = conversation_names.entry(name) {
            use base64::Engine as _;
            let mut random = [0u8; 16];
            getrandom::fill(&mut random).map_err(|e| e.to_string())?;
            entry.insert(format!(
                "unavailable-{}.jpg",
                base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random)
            ));
        }
    }
    super::assistant_store::remap_photos(connection, &conversation_names)?;
    for table in ["meals", "saved_meals"] {
        let mut statement = connection
            .prepare(&format!("SELECT id, body FROM {table}"))
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (id, body) = row.map_err(|e| e.to_string())?;
            let mut body: serde_json::Value =
                serde_json::from_str(&body).map_err(|e| e.to_string())?;
            if let Some(name) = body["photo"].as_str().and_then(|name| names.get(name)) {
                body["photo"] = name.clone().into();
                connection
                    .execute(
                        &format!("UPDATE {table} SET body=?1 WHERE id=?2"),
                        rusqlite::params![body.to_string(), id],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

/// Reject malformed records before replacing anything, using the same health
/// contracts as normal loading and confirmed writes.
fn validate_extensions(connection: &Connection) -> Result<(), String> {
    let check = || -> rusqlite::Result<()> {
        use navi_extensions::{
            MAX_STORAGE, OwnerKind, Package, StoredEvent, is_owner_kind_id, valid_extension_id,
        };
        let mut manifests = std::collections::HashMap::new();
        let mut namespace_ids = std::collections::HashSet::new();
        let mut q = connection.prepare("SELECT ext, body FROM ext_packages")?;
        for row in q.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })? {
            let (id, body) = row?;
            if !valid_extension_id(&id) || !namespace_ids.insert(id.clone()) {
                return Err(rusqlite::Error::InvalidQuery);
            }
            if let Some(body) = body {
                let package = Package::parse_revision(body.as_bytes(), &id, None)
                    .map_err(|_| rusqlite::Error::InvalidQuery)?;
                manifests.insert(id, package.manifest);
            }
        }
        bundled_defaults::validate(connection)?;
        navi_extensions::check_dependency_graph(manifests.values())
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        let mut private_schemas = std::collections::HashMap::new();
        let mut private = connection.prepare("SELECT ext,body FROM ext_private_data")?;
        for row in
            private.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        {
            let (id, body) = row?;
            if !namespace_ids.contains(&id) || body.len() > navi_extensions::MAX_PRIVATE_BYTES {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let data: navi_extensions::PrivateDatabase =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            data.check().map_err(|_| rusqlite::Error::InvalidQuery)?;
            if manifests.get(&id).is_some_and(|manifest| {
                manifest
                    .private_data
                    .as_ref()
                    .is_none_or(|schema| !data.schema.definition_eq(schema))
            }) || private_schemas.insert(id, data.schema).is_some()
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        if manifests.iter().any(|(id, manifest)| {
            manifest.private_data.is_some() != private_schemas.contains_key(id)
        }) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let mut pairs =
            connection.prepare("SELECT reader,provider,body,granted FROM ext_pair_grants")?;
        let mut pair_count = 0usize;
        let mut pair_ids = std::collections::HashSet::new();
        for row in pairs.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })? {
            let (reader, provider, body, granted) = row?;
            let dep: navi_extensions::Dependency =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            if dep.provider != provider
                || !matches!(granted, 0 | 1)
                || dep.check(&reader).is_err()
                || manifests
                    .get(&reader)
                    .is_none_or(|manifest| !manifest.dependencies.contains(&dep))
                || (granted == 1 && !manifests.contains_key(&provider))
                || !pair_ids.insert((reader, provider))
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
            pair_count += 1;
        }
        if pair_count
            != manifests
                .values()
                .map(|manifest| manifest.dependencies.len())
                .sum::<usize>()
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let hook_count: i64 =
            connection.query_row("SELECT count(*) FROM ext_import_hook_batches", [], |r| {
                r.get(0)
            })?;
        if hook_count > 0 {
            let journal = navi_finance::repository::transactions(connection)
                .map_err(|_| rusqlite::Error::InvalidQuery)?;
            let mut hook_batches =
                connection.prepare("SELECT ext,receipt,body FROM ext_import_hook_batches")?;
            let mut counts = std::collections::HashMap::<String, usize>::new();
            let mut seen = std::collections::HashSet::new();
            for row in hook_batches.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })? {
                let (ext, receipt, body) = row?;
                if !valid_extension_id(&ext)
                    || !navi_extensions::valid_hook_receipt(&receipt)
                    || body.len() > navi_extensions::MAX_HOOK_BATCH_BYTES
                    || !seen.insert((ext.clone(), receipt))
                {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                let batch: navi_extensions::StoredHookBatch =
                    serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
                batch.check().map_err(|_| rusqlite::Error::InvalidQuery)?;
                let count = counts.entry(ext.clone()).or_default();
                *count += 1;
                let active:bool=connection.query_row("SELECT EXISTS(SELECT 1 FROM ext_state WHERE ext=?1 AND enabled=1) AND EXISTS(SELECT 1 FROM ext_grants WHERE ext=?1 AND permission='read-finance' AND granted=1) AND EXISTS(SELECT 1 FROM ext_grants WHERE ext=?1 AND permission='import-hook' AND granted=1)",[&ext],|r|r.get(0))?;
                if *count > navi_extensions::MAX_HOOK_BATCHES
                    || !active
                    || manifests
                        .get(&ext)
                        .is_none_or(|m| !m.import_committed || m.version != batch.version)
                    || !super::ext_hook_contract::current_rows(&journal, &batch.rows)
                {
                    return Err(rusqlite::Error::InvalidQuery);
                }
            }
        }
        let mut q = connection.prepare("SELECT ext,body FROM ext_storage")?;
        for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, body) = row?;
            if !valid_extension_id(&id)
                || body.len() > MAX_STORAGE
                || serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&body)
                    .is_err()
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let invalid: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM ext_state WHERE enabled NOT IN (0,1) OR enabled IS NULL)
                 OR EXISTS(SELECT 1 FROM ext_grants WHERE granted NOT IN (0,1) OR granted IS NULL OR permission IS NULL)
                 OR EXISTS(SELECT ext FROM ext_audit GROUP BY ext HAVING count(*) > 20)
                 OR EXISTS(SELECT ext FROM ext_event_kinds GROUP BY ext HAVING count(*) > 24)",
            [], |r| r.get(0))?;
        if invalid {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let mut permissions = connection.prepare("SELECT DISTINCT permission FROM ext_grants")?;
        for key in permissions.query_map([], |r| r.get::<_, String>(0))? {
            if serde_json::from_value::<navi_extensions::Permission>(serde_json::Value::String(
                key?,
            ))
            .is_err()
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut namespaces = connection.prepare(
            "SELECT ext FROM ext_state UNION SELECT ext FROM ext_grants UNION SELECT ext FROM ext_audit",
        )?;
        for id in namespaces.query_map([], |r| r.get::<_, String>(0))? {
            if !valid_extension_id(&id?) {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut audit = connection.prepare("SELECT at,event FROM ext_audit")?;
        for row in audit.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (at, event) = row?;
            if at < 0
                || !matches!(
                    event.as_str(),
                    "contract-passed"
                        | "contract-failed"
                        | "ran"
                        | "action-ran"
                        | "effect-failed"
                        | "effect-limit"
                        | "storage-failed"
                        | "private-data-failed"
                        | "runtime-disabled"
                        | "run-failed"
                        | "enabled"
                        | "disabled"
                        | "grant-added"
                        | "grant-revoked"
                        | "installed"
                        | "uninstalled"
                        | "event-recorded"
                        | "event-removed"
                        | "event-restored"
                        | "updated"
                        | "rolled-back"
                        | "event-kind-added"
                        | "event-kind-updated"
                        | "suggestion-dismissed"
                        | "statement-parsed"
                        | "statement-parse-failed"
                        | "pair-granted"
                        | "pair-revoked"
                        | "control-changed"
                        | "source-task-requested"
                        | "source-task-cancelled"
                        | "source-task-discarded"
                        | "source-task-failed"
                        | "source-task-completed"
                        | "file-task-requested"
                        | "file-task-cancelled"
                        | "file-task-discarded"
                        | "file-task-failed"
                        | "file-task-completed"
                        | "model-task-requested"
                        | "model-task-cancelled"
                        | "model-task-discarded"
                        | "model-task-failed"
                        | "model-task-completed"
                        | "model-review-requested"
                        | "model-review-discarded"
                        | "model-review-failed"
                        | "model-review-completed"
                        | "service-ran"
                        | "service-failed"
                        | "foreground-ran"
                        | "foreground-failed"
                        | "foreground-dismissed"
                        | "foreground-applied"
                        | "import-hook-ran"
                        | "import-hook-failed"
                        | "import-hook-updated"
                        | "import-hook-ignored"
                        | "statement-enriched"
                        | "statement-enrichment-failed"
                        | "statement-enrichment-applied"
                        | "assistant-tool-requested"
                        | "assistant-tool-ran"
                        | "assistant-tool-failed"
                        | "assistant-tool-discarded"
                )
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let too_many: bool = connection.query_row(
            "SELECT EXISTS(SELECT ext FROM ext_dismissals GROUP BY ext HAVING count(*)>128)",
            [],
            |r| r.get(0),
        )?;
        if too_many {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let mut dismissals = connection.prepare("SELECT ext,key,at FROM ext_dismissals")?;
        for row in dismissals.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })? {
            let (ext, key, at) = row?;
            if !valid_extension_id(&ext)
                || key.is_empty()
                || key.len() > 120
                || key.chars().any(char::is_control)
                || at < 0
                || jiff::Timestamp::from_millisecond(at).is_err()
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut retained_private = std::collections::HashSet::new();
        let mut versions =
            connection.prepare("SELECT ext,version,body,archived_at_ms FROM ext_versions")?;
        let mut seen = std::collections::HashSet::new();
        for row in versions.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })? {
            let (ext, version, body, at) = row?;
            let package = Package::parse_revision(body.as_bytes(), &ext, Some(&version))
                .map_err(|_| rusqlite::Error::InvalidQuery)?;
            if !manifests.contains_key(&ext)
                && private_schemas.get(&ext).is_some_and(|schema| {
                    package
                        .manifest
                        .private_data
                        .as_ref()
                        .is_some_and(|candidate| schema.definition_eq(candidate))
                })
            {
                retained_private.insert(ext.clone());
            }
            if at < 0
                || jiff::Timestamp::from_millisecond(at).is_err()
                || manifests.get(&ext).is_some_and(|m| m.version == version)
                || !seen.insert((ext, version))
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        if private_schemas
            .keys()
            .any(|id| !manifests.contains_key(id) && !retained_private.contains(id))
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let mut kinds = connection.prepare("SELECT ext,id,body FROM ext_event_kinds")?;
        let mut owner_kinds = std::collections::HashMap::new();
        let mut counts = std::collections::HashMap::<String, (usize, usize)>::new();
        for row in kinds.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (ext, id, body) = row?;
            if !valid_extension_id(&ext) || body.len() > 8192 {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let kind: OwnerKind =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            kind.check().map_err(|_| rusqlite::Error::InvalidQuery)?;
            if kind.kind.id != id
                || manifests.get(&ext).is_some_and(|manifest| {
                    manifest
                        .record_kinds
                        .iter()
                        .any(|k| k.id == id && k.value != kind.kind.value)
                })
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let count = counts.entry(ext.clone()).or_default();
            if kind.custom {
                count.0 += 1;
            } else {
                count.1 += 1;
            }
            if count.0 > 12 || count.1 > 12 || owner_kinds.insert((ext, id), kind).is_some() {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut records = connection.prepare("SELECT id,ext,body FROM ext_events")?;
        for row in records.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (id, ext, body) = row?;
            if body.len() > 8192 {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let event: StoredEvent =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            event.check().map_err(|_| rusqlite::Error::InvalidQuery)?;
            let owner = owner_kinds.get(&(ext.clone(), event.kind.id.clone()));
            if event.id != id
                || event.extension_id != ext
                || event.day.parse::<crate::domain::meal::Day>().is_err()
                || jiff::Timestamp::from_millisecond(event.at_ms).is_err()
                || manifests.get(&ext).is_some_and(|manifest| {
                    manifest
                        .record_kinds
                        .iter()
                        .any(|k| k.id == event.kind.id && k.value != event.kind.value)
                })
                || owner.is_some_and(|kind| kind.kind.value != event.kind.value)
                || (is_owner_kind_id(&event.kind.id) && owner.is_none())
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        Ok(())
    };
    check().map_err(|e| e.to_string())
}

fn validate_restored(connection: &Connection) -> Result<(), String> {
    use crate::domain::weight::valid_kg;
    for (table, columns) in HEALTH_TABLES
        .iter()
        .chain(navi_finance::repository::TABLES)
        .chain(super::assistant_store::TABLES)
        .chain(&[("capture_drafts", "id, created_at_ms, body")])
        .chain(EXTENSION_TABLES)
        .chain(&[EVENT_TABLE, VERSION_TABLE, OWNER_KIND_TABLE])
    {
        let kind: String = connection
            .query_row(
                "SELECT type FROM sqlite_schema WHERE name = ?1",
                [table],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if kind != "table" {
            return Err("expected a table".into());
        }
        connection
            .prepare(&format!("SELECT {columns} FROM {table} LIMIT 0"))
            .map_err(|e| e.to_string())?;
    }
    validate_extensions(connection)?;
    let read = || -> rusqlite::Result<()> {
        let mut statement = connection.prepare("SELECT day, kg, logged_at_ms FROM weights")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, f64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (day, kg, _) = row?;
            if day.parse::<crate::domain::meal::Day>().is_err() || !valid_kg(kg) {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut statement =
            connection.prepare("SELECT source, day, body, fetched_at_ms FROM wearable_days")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;
        for row in rows {
            let (source, day, body, _) = row?;
            let value: navi_health::wearable::WearableDay =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            if !super::wearable::valid_source(&source)
                || !day
                    .parse::<crate::domain::meal::Day>()
                    .is_ok_and(|parsed| parsed.to_string() == day)
                || value.day != day
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut statement = connection.prepare("SELECT day, body FROM body_metrics")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (day, body) = row?;
            let value: navi_health::bodycomp::BodyMetrics =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            if day.parse::<crate::domain::meal::Day>().is_err() || !value.valid() {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut statement = connection.prepare("SELECT day, text FROM review_notes")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (day, text) = row?;
            if day.parse::<crate::domain::meal::Day>().is_err() || !crate::data::notes::valid(&text)
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        Ok(())
    };
    read().map_err(|e| e.to_string())?;
    navi_health::store::validate(connection).map_err(|e| e.to_string())?;
    super::measurements::validate_saved(connection)?;
    super::assistant_store::validate(connection)?;
    super::assistant_store::validate_conversation_drafts(connection)?;
    navi_finance::repository::validate(connection).map_err(|e| e.to_string())
}

/// Runs `f` on the open database; `None` before [`open`].
pub fn with<R>(f: impl FnOnce(&Connection) -> R) -> Option<R> {
    let connection = db().with_untracked(|db| db.0.clone())?;
    Some(f(&connection))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_statement_backup_retains_raw_draft_and_rejects_invalid_shape_atomically() {
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let raw = serde_json::json!({"name":"retained.csv","text":"original statement\nfirst row", "rules": {"methods":{},"payees":{}}, "baseline_rules": {"methods":{},"payees":{}}, "journal":[], "selected":{"0":true}, "corrections":{}}).to_string();
        source
            .execute("INSERT INTO finance_import_drafts VALUES(1,?1)", [&raw])
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy.sqlite");
        snapshot_file(&source, &path).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&target, &path).unwrap();
        let read = |c: &Connection| -> String {
            c.query_row(
                "SELECT body FROM finance_import_drafts WHERE singleton=1",
                [],
                |row| row.get(0),
            )
            .unwrap()
        };
        assert_eq!(read(&target), raw);
        assert!(matches!(
            navi_finance::import::store::load(&target).unwrap(),
            Some(navi_finance::import::store::StoredDraft::Legacy(_))
        ));
        for invalid in [
            raw.replace("\"0\":true", "\"999\":true"),
            raw.replace("\"corrections\":{}", "\"corrections\":true"),
            raw.replace("\"rules\":{\"methods\":{},\"payees\":{}}", "\"rules\":{}"),
        ] {
            let corrupt = Connection::open(&path).unwrap();
            corrupt
                .execute("UPDATE finance_import_drafts SET body=?1", [&invalid])
                .unwrap();
            drop(corrupt);
            assert!(restore_file(&target, &path).is_err());
            assert_eq!(read(&target), raw);
        }
    }

    #[test]
    fn pending_payment_receipt_batch_roundtrips_and_malformed_evidence_cannot_restore() {
        use navi_finance::{
            import::{receipts, store},
            statement::{self, CanonicalSource, Provider},
        };
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let report = statement::Report {
            provider: Provider::Extension(
                statement::ExtensionProvider::canonical(
                    "statement-importers",
                    "Statements".into(),
                    "1.1.0".into(),
                    CanonicalSource::Wechat,
                )
                .unwrap(),
            ),
            rows: vec![statement::Row {
                line: Some(1),
                at: "2026-12-08T12:10:03".parse().unwrap(),
                has_time: true,
                description: "示例餐厅".into(),
                payee: Some("示例餐厅".into()),
                item: Some("午餐".into()),
                provider_type: Some("商户消费".into()),
                payment_method: Some("零钱".into()),
                amount: -3850,
                currency: "CNY".into(),
                kind: statement::Kind::Expense,
                category_hint: None,
                reference: Some("sample-one".into()),
            }],
            issues: Vec::new(),
            candidates: 1,
        };
        let trace = "1234567890abcdef1234567890abcdef";
        receipts::enqueue_traced(&source, &report, Some(trace)).unwrap();
        let mut prepared = store::prepare_receipts(&source).unwrap().unwrap();
        store::keep_prepared(&source, &mut prepared).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("receipts.sqlite");
        snapshot_file(&source, &path).unwrap();
        restore_file(&target, &path).unwrap();
        assert_eq!(receipts::count(&target).unwrap(), 1);
        assert_eq!(store::active(&target).unwrap(), Some(prepared.draft));
        assert_eq!(
            receipts::trace_ids(&target, &report.provider, &report.rows).unwrap(),
            [trace]
        );
        let legacy_path = dir.path().join("receipts-v63.sqlite");
        let legacy = navi_storage::memory(&MIGRATIONS[..63]).unwrap();
        legacy
            .execute(
                "INSERT INTO finance_receipt_queue(provider,reference,body) VALUES(?1,?2,?3)",
                navi_storage::sqlite::params![
                    report.provider.key(),
                    report.rows[0].reference,
                    serde_json::to_string(&report).unwrap()
                ],
            )
            .unwrap();
        snapshot_file(&legacy, &legacy_path).unwrap();
        let legacy_target = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&legacy_target, &legacy_path).unwrap();
        assert_eq!(receipts::count(&legacy_target).unwrap(), 1);
        assert!(
            receipts::trace_ids(&legacy_target, &report.provider, &report.rows)
                .unwrap()
                .is_empty()
        );
        let corrupt = Connection::open(&path).unwrap();
        corrupt
            .pragma_update(None, "ignore_check_constraints", true)
            .unwrap();
        corrupt
            .execute(
                "UPDATE finance_receipt_queue SET trace_id='private reference'",
                [],
            )
            .unwrap();
        drop(corrupt);
        assert!(restore_file(&target, &path).is_err());
        assert_eq!(
            receipts::trace_ids(&target, &report.provider, &report.rows).unwrap(),
            [trace]
        );
        let corrupt = Connection::open(&path).unwrap();
        corrupt
            .execute("UPDATE finance_receipt_queue SET trace_id=?1", [trace])
            .unwrap();
        corrupt
            .execute("UPDATE finance_receipt_queue SET reference='different'", [])
            .unwrap();
        drop(corrupt);
        assert!(restore_file(&target, &path).is_err());
        assert_eq!(receipts::count(&target).unwrap(), 1);
    }

    fn signed(source: &str) -> String {
        navi_extensions::Package::from_source_json(source.as_bytes())
            .unwrap()
            .encode()
            .unwrap()
    }

    #[test]
    fn readonly_worker_keeps_one_revision_across_queries() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wal.sqlite");
        let writer = navi_storage::open(&path, &["CREATE TABLE records(value INTEGER);"]).unwrap();
        writer.execute("INSERT INTO records VALUES(1)", []).unwrap();
        let reader =
            Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let value = |c: &Connection| {
            c.query_row("SELECT value FROM records", [], |r| r.get::<_, i64>(0))
                .unwrap()
        };
        consistent_read(&reader, |c| {
            assert_eq!(value(c), 1);
            writer.execute("UPDATE records SET value=2", []).unwrap();
            assert_eq!(value(c), 1);
            assert!(c.execute("DELETE FROM records", []).is_err());
            Ok(())
        })
        .unwrap();
        assert_eq!(value(&reader), 2);
    }

    #[test]
    fn typed_extension_namespaces_restore_atomically_and_survive_older_backups() {
        use navi_extensions::{Package, PrivateDatabase, PrivateOperation};
        let package = Package::from_source_json(br#"{"manifest":{"id":"typed-data","name":"Typed data","version":"1","api":"3","slots":["extension-page"],"private_data":{"version":1,"tables":[{"name":"items","fields":[{"name":"title","type":"text"}],"indexes":[]}]}},"script":"export function Page(){return null;}"}"#).unwrap();
        let data = PrivateDatabase::new(package.manifest.private_data.clone().unwrap()).unwrap()
            .transact(&[serde_json::from_value::<PrivateOperation>(serde_json::json!({"type":"insert","table":"items","row":{"id":"one","values":{"title":"Kept item"}}})).unwrap()]).unwrap();
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        source
            .execute(
                "INSERT INTO ext_packages VALUES('typed-data',?1)",
                [package.encode().unwrap()],
            )
            .unwrap();
        source
            .execute("INSERT INTO ext_state VALUES('typed-data',0)", [])
            .unwrap();
        source.execute_batch("INSERT INTO ext_audit VALUES('typed-data',1,'action-ran'); INSERT INTO ext_audit VALUES('typed-data',2,'effect-failed'); INSERT INTO ext_audit VALUES('typed-data',3,'private-data-failed'); INSERT INTO ext_audit VALUES('typed-data',4,'foreground-applied'); INSERT INTO ext_event_clock VALUES(1,'2026-11-30');").unwrap();
        source
            .execute(
                "INSERT INTO ext_private_data VALUES('typed-data',?1)",
                [serde_json::to_string(&data).unwrap()],
            )
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("private.sqlite");
        snapshot_file(&source, &path).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        target
            .execute("INSERT INTO ext_event_clock VALUES(1,'2026-12-07')", [])
            .unwrap();
        restore_file(&target, &path).unwrap();
        assert_eq!(
            target
                .query_row("SELECT day FROM ext_event_clock WHERE id=1", [], |r| r
                    .get::<_, String>(
                    0
                ))
                .unwrap(),
            "2026-12-07"
        );
        let kept = |c: &Connection| -> PrivateDatabase {
            let body: String = c
                .query_row(
                    "SELECT body FROM ext_private_data WHERE ext='typed-data'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            serde_json::from_str(&body).unwrap()
        };
        assert_eq!(kept(&target), data);
        let corrupt = Connection::open(&path).unwrap();
        // A valid JSON value is not a valid typed namespace.
        corrupt
            .execute("UPDATE ext_private_data SET body='{}'", [])
            .unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(kept(&target), data);
        corrupt.execute("DELETE FROM ext_private_data", []).unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(kept(&target), data);
        drop(corrupt);

        let old = navi_storage::memory(&MIGRATIONS[..33]).unwrap();
        let legacy = signed(
            r#"{"manifest":{"id":"typed-data","name":"Old package","version":"0","api":"3","slots":["extension-page"]},"script":"export function Page(){return null;}"}"#,
        );
        old.execute("INSERT INTO ext_packages VALUES('typed-data',?1)", [legacy])
            .unwrap();
        old.execute("INSERT INTO ext_state VALUES('typed-data',1)", [])
            .unwrap();
        old.execute(
            r#"INSERT INTO ext_storage VALUES('unrelated','{"kept":1}')"#,
            [],
        )
        .unwrap();
        let older = dir.path().join("old.sqlite");
        navi_storage::snapshot(&old, &older).unwrap();
        restore_file(&target, &older).unwrap();
        assert_eq!(kept(&target), data);
        assert_eq!(
            target
                .query_row(
                    "SELECT body FROM ext_packages WHERE ext='typed-data'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            package.encode().unwrap()
        );
        assert!(
            !target
                .query_row(
                    "SELECT enabled FROM ext_state WHERE ext='typed-data'",
                    [],
                    |r| r.get::<_, bool>(0)
                )
                .unwrap()
        );
        assert_eq!(
            target
                .query_row(
                    "SELECT body FROM ext_storage WHERE ext='unrelated'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            r#"{"kept":1}"#
        );

        // The owner may keep an uninstalled namespace. Its archived reviewed
        // package must still describe the retained schema in a backup.
        target
            .execute(
                "INSERT INTO ext_versions VALUES('typed-data','1',?1,4)",
                [package.encode().unwrap()],
            )
            .unwrap();
        target.execute_batch("UPDATE ext_packages SET body=NULL WHERE ext='typed-data'; DELETE FROM ext_state WHERE ext='typed-data';").unwrap();
        let retained = dir.path().join("retained.sqlite");
        snapshot_file(&target, &retained).unwrap();
        let reloaded = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&reloaded, &retained).unwrap();
        assert_eq!(kept(&reloaded), data);
        assert!(
            reloaded
                .query_row(
                    "SELECT body IS NULL FROM ext_packages WHERE ext='typed-data'",
                    [],
                    |r| r.get::<_, bool>(0)
                )
                .unwrap()
        );
        Connection::open(&retained)
            .unwrap()
            .execute("DELETE FROM ext_versions WHERE ext='typed-data'", [])
            .unwrap();
        assert_eq!(
            restore_file(&reloaded, &retained),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(kept(&reloaded), data);
    }

    #[test]
    fn selected_review_provider_package_and_grant_restore_without_runtime() {
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        let package = navi_extensions::Package::parse(include_bytes!(
            "../../../../crates/navi-extensions/examples/review-overview.nshpkg"
        ))
        .unwrap();
        assert!(
            package
                .manifest
                .inputs
                .review
                .as_ref()
                .unwrap()
                .finance_details
        );
        assert!(
            package
                .manifest
                .inputs
                .review
                .as_ref()
                .unwrap()
                .health_details
        );
        let review = package.manifest.inputs.review.as_ref().unwrap();
        assert!(review.event_details && review.event_associations && review.reading_details);
        let encoded = package.encode().unwrap();
        source
            .execute(
                "INSERT INTO ext_packages VALUES('review-overview',?1)",
                [&encoded],
            )
            .unwrap();
        source
            .execute_batch(
                "INSERT INTO ext_state VALUES('review-overview',1);
             INSERT INTO ext_grants VALUES('review-overview','read-review',1);",
            )
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("review-provider.sqlite");
        snapshot_file(&source, &path).unwrap();
        restore_file(&target, &path).unwrap();

        let restored = || {
            target
                .query_row(
                    "SELECT body FROM ext_packages WHERE ext='review-overview'",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .unwrap()
        };
        assert_eq!(restored(), encoded);
        let granted: bool = target.query_row(
            "SELECT granted FROM ext_grants WHERE ext='review-overview' AND permission='read-review'", [], |r|r.get(0)
        ).unwrap();
        assert!(granted);
        let damaged = Connection::open(&path).unwrap();
        damaged.execute("UPDATE ext_packages SET body=json_set(body,'$.manifest.inputs.review.max_back',121)", []).unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(restored(), encoded);
        // A detailed finance declaration cannot be restored under a
        // different section, even when runtime execution is disabled.
        damaged.execute(
            "UPDATE ext_packages SET body=json_set(?1,'$.manifest.inputs.review.sections',json('[\"health\"]'))",
            [&encoded],
        ).unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(restored(), encoded);
        damaged.execute(
            "UPDATE ext_packages SET body=json_set(?1,'$.manifest.inputs.review.sections',json('[\"finance\"]'))",
            [&encoded],
        ).unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(restored(), encoded);
        damaged.execute(
            "UPDATE ext_packages SET body=json_set(?1,'$.manifest.inputs.review.sections',json('[\"finance\",\"events\",\"notes\"]'),'$.manifest.inputs.review.health_details',json('false'))",
            [&encoded],
        ).unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(restored(), encoded);
        damaged.execute(
            "UPDATE ext_packages SET body=json_set(?1,'$.manifest.inputs.review.sections',json('[\"finance\",\"health\",\"notes\"]'),'$.manifest.inputs.review.event_details',json('false'),'$.manifest.inputs.review.event_associations',json('false'))",
            [&encoded],
        ).unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(restored(), encoded);
        assert!(target.query_row(
            "SELECT granted FROM ext_grants WHERE ext='review-overview' AND permission='read-review'", [], |r|r.get::<_, bool>(0)
        ).unwrap());
    }

    #[test]
    fn records_index_and_semantic_entry_restore_without_runtime() {
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        let package =
            navi_extensions::Package::parse(navi_extensions::examples::RECORDS_OVERVIEW).unwrap();
        assert!(package.manifest.inputs.records.as_ref().unwrap().day_index);
        assert_eq!(
            package
                .manifest
                .entry_point(navi_extensions::EntryPointKind::RecordsDay),
            Some("record-day")
        );
        let encoded = package.encode().unwrap();
        source
            .execute(
                "INSERT INTO ext_packages VALUES('records-overview',?1)",
                [&encoded],
            )
            .unwrap();
        source.execute_batch("INSERT INTO ext_state VALUES('records-overview',1); INSERT INTO ext_grants VALUES('records-overview','read-records',1);").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("records-provider.sqlite");
        snapshot_file(&source, &path).unwrap();
        restore_file(&target, &path).unwrap();
        let restored = || {
            target
                .query_row(
                    "SELECT body FROM ext_packages WHERE ext='records-overview'",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .unwrap()
        };
        assert_eq!(restored(), encoded);
        let damaged = Connection::open(&path).unwrap();
        for invalid in [
            "$.manifest.inputs.records.day_index",
            "$.manifest.entry_points[0].route",
        ] {
            let value = if invalid.ends_with("day_index") {
                serde_json::json!(false)
            } else {
                serde_json::json!("undeclared-route")
            };
            damaged
                .execute(
                    "UPDATE ext_packages SET body=json_set(?1,?2,json(?3))",
                    rusqlite::params![encoded, invalid, value.to_string()],
                )
                .unwrap();
            assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
            assert_eq!(restored(), encoded);
        }
        assert!(target.query_row("SELECT granted FROM ext_grants WHERE ext='records-overview' AND permission='read-records'",[],|row|row.get::<_,bool>(0)).unwrap());
    }

    #[test]
    fn grouped_asset_provider_restores_its_declared_route_and_read_grants() {
        use navi_extensions::{
            EntryPointKind, Package, PageTab, Permission, examples::ASSET_OVERVIEW,
        };
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        let package = Package::parse(ASSET_OVERVIEW).unwrap();
        assert_eq!(package.manifest.page_tab, Some(PageTab::Assets));
        assert!(
            package
                .manifest
                .permissions
                .contains(&Permission::ReadPortfolio)
        );
        assert!(
            package
                .manifest
                .routes
                .iter()
                .any(|route| route.id == "allocation")
        );
        assert_eq!(
            package.manifest.entry_point(EntryPointKind::AccountDetail),
            Some("account")
        );
        assert!(
            package
                .manifest
                .permissions
                .contains(&Permission::ReadAccountDetails)
        );
        assert_eq!(
            package.manifest.entry_point(EntryPointKind::HoldingDetail),
            Some("holding")
        );
        assert!(
            package
                .manifest
                .permissions
                .contains(&Permission::ReadHoldingDetails)
        );
        assert_eq!(
            package
                .manifest
                .entry_point(EntryPointKind::ArchivedAccounts),
            Some("archived-accounts")
        );
        assert_eq!(
            package.manifest.entry_point(EntryPointKind::ClosedHoldings),
            Some("closed-holdings")
        );
        let encoded = package.encode().unwrap();
        source
            .execute(
                "INSERT INTO ext_packages VALUES('asset-overview',?1)",
                [&encoded],
            )
            .unwrap();
        source.execute_batch("INSERT INTO ext_state VALUES('asset-overview',1); INSERT INTO ext_grants VALUES('asset-overview','read-portfolio',1),('asset-overview','read-account-details',0),('asset-overview','read-holding-details',1);").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("assets-provider.sqlite");
        snapshot_file(&source, &path).unwrap();
        restore_file(&target, &path).unwrap();
        let restored: String = target
            .query_row(
                "SELECT body FROM ext_packages WHERE ext='asset-overview'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(restored, encoded);
        for (permission, granted) in [
            ("read-portfolio", true),
            ("read-account-details", false),
            ("read-holding-details", true),
        ] {
            assert_eq!(target.query_row("SELECT granted FROM ext_grants WHERE ext='asset-overview' AND permission=?1", [permission], |row| row.get::<_, bool>(0)).unwrap(), granted);
        }
    }

    #[test]
    fn standalone_feature_providers_restore_their_entries_and_grants() {
        use navi_extensions::{EntryPointKind, Package, Permission, examples};
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        let providers = [
            (
                examples::VALUATION_MAINTENANCE,
                EntryPointKind::ValuationMaintenance,
                "valuation",
                Permission::ReadValuationRecords,
            ),
            (
                examples::GARMIN_HEALTH,
                EntryPointKind::GarminDay,
                "day",
                Permission::ReadHealthSeries,
            ),
        ];
        let mut expected = Vec::new();
        for (bytes, kind, route, permission) in providers {
            let package = Package::parse(bytes).unwrap();
            assert_eq!(package.manifest.page_tab, None);
            assert_eq!(package.manifest.entry_point(kind), Some(route));
            assert!(package.manifest.permissions.contains(&permission));
            if kind == EntryPointKind::ValuationMaintenance {
                assert_eq!(
                    package.manifest.entry_point(EntryPointKind::HistoricalRate),
                    Some("historical-rate")
                );
            }
            let id = package.manifest.id.clone();
            let encoded = package.encode().unwrap();
            source
                .execute(
                    "INSERT INTO ext_packages VALUES(?1,?2)",
                    rusqlite::params![id, encoded],
                )
                .unwrap();
            source
                .execute("INSERT INTO ext_state VALUES(?1,1)", [&id])
                .unwrap();
            source
                .execute(
                    "INSERT INTO ext_grants VALUES(?1,?2,1)",
                    rusqlite::params![id, permission.key()],
                )
                .unwrap();
            expected.push((id, encoded, permission));
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("standalone-providers.sqlite");
        snapshot_file(&source, &path).unwrap();
        restore_file(&target, &path).unwrap();
        for (id, encoded, permission) in expected {
            let restored: String = target
                .query_row("SELECT body FROM ext_packages WHERE ext=?1", [&id], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(restored, encoded);
            assert!(
                target
                    .query_row(
                        "SELECT granted FROM ext_grants WHERE ext=?1 AND permission=?2",
                        rusqlite::params![id, permission.key()],
                        |row| row.get::<_, bool>(0)
                    )
                    .unwrap()
            );
        }
    }

    #[test]
    fn today_provider_and_independent_read_grants_restore_without_runtime() {
        use navi_extensions::{Package, PageTab, Permission, examples::TODAY_OVERVIEW};
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        let package = Package::parse(TODAY_OVERVIEW).unwrap();
        assert_eq!(package.manifest.page_tab, Some(PageTab::Today));
        assert!(
            package
                .manifest
                .permissions
                .contains(&Permission::ReadToday)
        );
        assert_eq!(package.manifest.inputs.records.as_ref().unwrap().days, 1);
        let encoded = package.encode().unwrap();
        source
            .execute(
                "INSERT INTO ext_packages VALUES('today-overview',?1)",
                [&encoded],
            )
            .unwrap();
        source.execute_batch("INSERT INTO ext_state VALUES('today-overview',1); INSERT INTO ext_grants VALUES('today-overview','read-today',1),('today-overview','read-records',0);").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("today-provider.sqlite");
        snapshot_file(&source, &path).unwrap();
        restore_file(&target, &path).unwrap();
        let restored: String = target
            .query_row(
                "SELECT body FROM ext_packages WHERE ext='today-overview'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(restored, encoded);
        for (permission, granted) in [("read-today", true), ("read-records", false)] {
            assert_eq!(target.query_row("SELECT granted FROM ext_grants WHERE ext='today-overview' AND permission=?1", [permission], |row| row.get::<_, bool>(0)).unwrap(), granted);
        }
    }

    #[test]
    fn source_task_contract_and_metadata_restore_without_runtime() {
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        let package = navi_extensions::Package::from_source_json(include_bytes!(
            "../../tests/fixtures/extensions/source-task-probe.json"
        ))
        .unwrap();
        let encoded = package.encode().unwrap();
        source
            .execute(
                "INSERT INTO ext_packages VALUES('source-task-probe',?1)",
                [&encoded],
            )
            .unwrap();
        source
            .execute_batch(
                "INSERT INTO ext_state VALUES('source-task-probe',1);
             INSERT INTO ext_grants VALUES('source-task-probe','source-tasks',1);
             INSERT INTO ext_audit VALUES('source-task-probe',1,'source-task-requested');
             INSERT INTO ext_audit VALUES('source-task-probe',2,'source-task-completed');",
            )
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("source-task.sqlite");
        snapshot_file(&source, &path).unwrap();
        restore_file(&target, &path).unwrap();

        let restored_package = || {
            target
                .query_row(
                    "SELECT body FROM ext_packages WHERE ext='source-task-probe'",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .unwrap()
        };
        assert_eq!(restored_package(), encoded);
        let granted: bool = target.query_row(
            "SELECT granted FROM ext_grants WHERE ext='source-task-probe' AND permission='source-tasks'", [], |r|r.get(0)
        ).unwrap();
        assert!(granted);
        let audit: i64 = target
            .query_row(
                "SELECT count(*) FROM ext_audit WHERE ext='source-task-probe'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(audit, 2);
        let storage: i64 = target
            .query_row(
                "SELECT count(*) FROM ext_storage WHERE ext='source-task-probe'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(storage, 0);

        let damaged = Connection::open(&path).unwrap();
        damaged.execute("UPDATE ext_packages SET body=json_set(body,'$.manifest.source_tasks[0].source','custom-url')", []).unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(restored_package(), encoded);
    }

    #[test]
    fn file_task_contract_and_metadata_restore_without_runtime() {
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        let package = navi_extensions::Package::from_source_json(include_bytes!(
            "../../tests/fixtures/extensions/file-task-probe.json"
        ))
        .unwrap();
        let encoded = package.encode().unwrap();
        source
            .execute(
                "INSERT INTO ext_packages VALUES('file-task-probe',?1)",
                [&encoded],
            )
            .unwrap();
        source
            .execute_batch(
                "INSERT INTO ext_state VALUES('file-task-probe',1);
             INSERT INTO ext_grants VALUES('file-task-probe','file-tasks',1);
             INSERT INTO ext_audit VALUES('file-task-probe',1,'file-task-requested');
             INSERT INTO ext_audit VALUES('file-task-probe',2,'file-task-completed');",
            )
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("file-task.sqlite");
        snapshot_file(&source, &path).unwrap();
        restore_file(&target, &path).unwrap();

        let restored_package = || {
            target
                .query_row(
                    "SELECT body FROM ext_packages WHERE ext='file-task-probe'",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .unwrap()
        };
        assert_eq!(restored_package(), encoded);
        let granted: bool = target.query_row(
            "SELECT granted FROM ext_grants WHERE ext='file-task-probe' AND permission='file-tasks'", [], |r|r.get(0)
        ).unwrap();
        assert!(granted);
        let audit: i64 = target
            .query_row(
                "SELECT count(*) FROM ext_audit WHERE ext='file-task-probe'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(audit, 2);
        let storage: i64 = target
            .query_row(
                "SELECT count(*) FROM ext_storage WHERE ext='file-task-probe'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(storage, 0);

        let damaged = Connection::open(&path).unwrap();
        damaged.execute("UPDATE ext_packages SET body=json_set(body,'$.manifest.file_tasks[0].max_bytes',65537)", []).unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(restored_package(), encoded);
    }

    #[test]
    fn extension_backup_roundtrip_and_invalid_storage_are_atomic() {
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let body = signed(
            r#"{"manifest":{"id":"plugin","name":"Example","version":"1.0.0","api":"3","slots":["today-cards"]},"script":"export function Contribution(){return null;}"}"#,
        );
        source
            .execute("INSERT INTO ext_packages VALUES('plugin',?1)", [&body])
            .unwrap();
        source
            .execute_batch(
                "INSERT INTO ext_state VALUES('plugin',1);
            INSERT INTO ext_storage VALUES('plugin','{\"counter\":4}');
            INSERT INTO ext_audit VALUES('plugin',1,'installed');",
            )
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("extensions.sqlite");
        snapshot_file(&source, &path).unwrap();
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&current, &path).unwrap();
        let storage = |connection: &Connection| {
            connection
                .query_row("SELECT body FROM ext_storage WHERE ext='plugin'", [], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap()
        };
        assert_eq!(storage(&current), r#"{"counter":4}"#);
        assert_eq!(
            current
                .query_row(
                    "SELECT body FROM ext_packages WHERE ext='plugin'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            body
        );

        let corrupt = Connection::open(&path).unwrap();
        corrupt
            .execute("UPDATE ext_storage SET body='[]'", [])
            .unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(storage(&current), r#"{"counter":4}"#);
        corrupt
            .execute_batch("UPDATE ext_storage SET body='{}'; UPDATE ext_packages SET body=json_set(body,'$.manifest.api','unsupported');")
            .unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(storage(&current), r#"{"counter":4}"#);
        corrupt
            .execute("UPDATE ext_packages SET body=?1", [&body])
            .unwrap();
        // Reject malformed stored signed records and tampered signed bytes atomically.
        for damage in [
            "UPDATE ext_packages SET body=json_remove(body,'$.root')",
            "UPDATE ext_packages SET body=json_remove(body,'$.package')",
            "UPDATE ext_packages SET body=json_set(body,'$.root','invalid')",
            "UPDATE ext_packages SET body=json_set(body,'$.package',substr(json_extract(body,'$.package'),1,length(json_extract(body,'$.package'))-4))",
            "UPDATE ext_packages SET body=json_set(body,'$.unexpected',json('[]'))",
        ] {
            corrupt.execute_batch(damage).unwrap();
            assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
            assert_eq!(storage(&current), r#"{"counter":4}"#);
            corrupt
                .execute("UPDATE ext_packages SET body=?1", [&body])
                .unwrap();
        }
        for (damage, repair) in [
            (
                "UPDATE ext_grants SET ext='../bad'",
                "DELETE FROM ext_grants",
            ),
            (
                "UPDATE ext_state SET ext='../bad'",
                "UPDATE ext_state SET ext='plugin'",
            ),
            (
                "UPDATE ext_audit SET ext='../bad'",
                "UPDATE ext_audit SET ext='plugin'",
            ),
            (
                "UPDATE ext_audit SET event='unknown'",
                "UPDATE ext_audit SET event='installed'",
            ),
        ] {
            // The grant table is empty in the primary fixture; a valid spare
            // grant demonstrates the pre-v28 grant path and its namespace.
            if damage.contains("ext_grants") {
                corrupt
                    .execute("INSERT INTO ext_grants VALUES('subs','read-finance',0)", [])
                    .unwrap();
            }
            corrupt.execute_batch(damage).unwrap();
            assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
            assert_eq!(storage(&current), r#"{"counter":4}"#);
            corrupt.execute_batch(repair).unwrap();
        }
        corrupt
            .execute_batch(
                "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM n WHERE x<20)
             INSERT INTO ext_audit SELECT 'plugin',x,'ran' FROM n;",
            )
            .unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(storage(&current), r#"{"counter":4}"#);
    }

    #[test]
    fn event_backups_preserve_typed_values_and_refuse_reinterpretation() {
        use navi_extensions::{EventValue, Manifest, RecordKind, StoredEvent, ValueSpec};
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let event = StoredEvent {
            id: "a".repeat(32),
            extension_id: "events".into(),
            extension_name: "General events".into(),
            kind: RecordKind {
                id: "coffee".into(),
                name: "Coffee".into(),
                value: ValueSpec::Quantity {
                    unit: "cups".into(),
                    step: 1,
                },
                pinned: true,
            },
            day: "2026-12-05".into(),
            at_ms: 1_796_083_200_000,
            value: EventValue::Quantity(2),
        };
        let body = serde_json::to_string(&event).unwrap();
        source
            .execute(
                "INSERT INTO ext_events VALUES(?1,?2,?3)",
                rusqlite::params![event.id, event.extension_id, body],
            )
            .unwrap();
        // A retained event stays valid when its package is uninstalled.
        source
            .execute("INSERT INTO ext_packages VALUES('events',NULL)", [])
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("events.sqlite");
        snapshot_file(&source, &path).unwrap();
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&current, &path).unwrap();
        let current_event = || {
            current
                .query_row("SELECT body FROM ext_events", [], |r| r.get::<_, String>(0))
                .unwrap()
        };
        assert_eq!(current_event(), body);

        let corrupt = Connection::open(&path).unwrap();
        corrupt
            .execute(
                "UPDATE ext_events SET body=json_set(body,'$.value.value',0)",
                [],
            )
            .unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(current_event(), body);
        corrupt
            .execute("UPDATE ext_events SET body=?1", [&body])
            .unwrap();
        // An active manifest cannot give the same kind id a different unit.
        let manifest = Manifest::parse(r#"{"id":"events","name":"Events","version":"1","api":"3","slots":[],"permissions":["write-events"],"record_kinds":[{"id":"coffee","name":"Coffee","value":{"type":"quantity","unit":"ml","step":1}}]}"#).unwrap();
        let package = navi_extensions::Package::from_source(manifest, String::new())
            .unwrap()
            .encode()
            .unwrap();
        corrupt
            .execute("UPDATE ext_packages SET body=?1", [&package])
            .unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(current_event(), body);
        // A pre-event backup does not erase records it never carried.
        let old = navi_storage::memory(&MIGRATIONS[..28]).unwrap();
        let old_path = dir.path().join("pre-events.sqlite");
        navi_storage::snapshot(&old, &old_path).unwrap();
        restore_file(&current, &old_path).unwrap();
        assert_eq!(current_event(), body);
        let marker: Option<String> = current
            .query_row(
                "SELECT body FROM ext_packages WHERE ext='events'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            marker, None,
            "an older backup must not reinstall a removed built-in"
        );
    }

    #[test]
    fn schema28_restore_keeps_new_event_namespaces_and_owner_grants_without_records() {
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        let package = navi_extensions::Package::parse(navi_extensions::examples::GENERAL_EVENTS)
            .unwrap()
            .encode()
            .unwrap();
        current
            .execute("INSERT INTO ext_packages VALUES('events',?1)", [&package])
            .unwrap();
        current
            .execute_batch(
                "INSERT INTO ext_state VALUES('events',0);
            INSERT INTO ext_grants VALUES('events','write-events',0);
            INSERT INTO ext_grants VALUES('events','publish-facts',0);
            INSERT INTO ext_storage VALUES('events','{\"kept\":true}');
            INSERT INTO ext_audit VALUES('events',1,'disabled');",
            )
            .unwrap();

        let old = navi_storage::memory(&MIGRATIONS[..28]).unwrap();
        let old_source = r#"{"manifest":{"id":"other","name":"Old extension","version":"1","api":"3","slots":["today-cards"]},"script":"export function Contribution(){return null;}"}"#;
        let old_package = signed(old_source);
        old.execute(
            "INSERT INTO ext_packages VALUES('other',?1)",
            [&old_package],
        )
        .unwrap();
        old.execute("INSERT INTO ext_state VALUES('other',1)", [])
            .unwrap();
        let old_same_id = signed(&old_source.replace("\"other\"", "\"events\""));
        old.execute(
            "INSERT INTO ext_packages VALUES('events',?1)",
            [&old_same_id],
        )
        .unwrap();
        old.execute_batch(
            "INSERT INTO ext_state VALUES('events',1);
            INSERT INTO ext_grants VALUES('events','publish-facts',1);",
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("schema28.sqlite");
        navi_storage::snapshot(&old, &path).unwrap();
        restore_file(&current, &path).unwrap();
        assert_eq!(
            current
                .query_row(
                    "SELECT body FROM ext_packages WHERE ext='events'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            package
        );
        assert!(
            !current
                .query_row(
                    "SELECT enabled FROM ext_state WHERE ext='events'",
                    [],
                    |r| r.get::<_, bool>(0)
                )
                .unwrap()
        );
        assert_eq!(
            current
                .query_row(
                    "SELECT count(*) FROM ext_grants WHERE ext='events' AND granted=0",
                    [],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            2
        );
        assert_eq!(
            current
                .query_row("SELECT body FROM ext_storage WHERE ext='events'", [], |r| r
                    .get::<_, String>(0))
                .unwrap(),
            r#"{"kept":true}"#
        );
        assert_eq!(
            current
                .query_row("SELECT event FROM ext_audit WHERE ext='events'", [], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap(),
            "disabled"
        );
        assert_eq!(
            current
                .query_row("SELECT body FROM ext_packages WHERE ext='other'", [], |r| r
                    .get::<_, String>(0))
                .unwrap(),
            old_package
        );
    }

    #[test]
    fn extension_version_backup_roundtrip_and_older_restore_keep_revision_history() {
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        let source = r#"{"manifest":{"id":"plugin","name":"Example","version":"1","api":"3","slots":["today-cards"]},"script":"export function Contribution(){return null;}"}"#;
        let v1 = signed(source);
        let v2_source = source.replace("\"version\":\"1\"", "\"version\":\"2\"");
        let v2 = signed(&v2_source);
        current
            .execute("INSERT INTO ext_packages VALUES('plugin',?1)", [&v2])
            .unwrap();
        current
            .execute("INSERT INTO ext_versions VALUES('plugin','1',?1,1)", [&v1])
            .unwrap();
        current
            .execute(
                "INSERT INTO ext_storage VALUES('plugin','{\"kept\":true}')",
                [],
            )
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("schema30.sqlite");
        snapshot_file(&current, &path).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&target, &path).unwrap();
        let versions = |db: &Connection| {
            let body: String = db
                .query_row(
                    "SELECT body FROM ext_packages WHERE ext='plugin'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            let active = navi_extensions::Package::decode(&body)
                .unwrap()
                .manifest
                .version;
            let archived: String = db
                .query_row(
                    "SELECT version FROM ext_versions WHERE ext='plugin'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            (active, archived)
        };
        assert_eq!(versions(&target), ("2".into(), "1".into()));
        let corrupt = Connection::open(&path).unwrap();
        // Body/identity mismatch and active revision duplicated in archive.
        corrupt
            .execute("UPDATE ext_versions SET version='3'", [])
            .unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        corrupt
            .execute("UPDATE ext_versions SET version='2',body=?1", [&v2])
            .unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(versions(&target), ("2".into(), "1".into()));

        let old = navi_storage::memory(&MIGRATIONS[..29]).unwrap();
        old.execute("INSERT INTO ext_packages VALUES('plugin',?1)", [&v1])
            .unwrap();
        let old_path = dir.path().join("schema29.sqlite");
        navi_storage::snapshot(&old, &old_path).unwrap();
        restore_file(&target, &old_path).unwrap();
        assert_eq!(versions(&target), ("1".into(), "2".into()));
        // A different package reusing a known revision's label cannot erase it.
        old.execute(
            "UPDATE ext_packages SET body=?1",
            [signed(&v2_source.replace(
                "return null;",
                "return 'Changed contribution';",
            ))],
        )
        .unwrap();
        let conflict_path = dir.path().join("conflict29.sqlite");
        navi_storage::snapshot(&old, &conflict_path).unwrap();
        assert_eq!(
            restore_file(&target, &conflict_path),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(versions(&target), ("1".into(), "2".into()));
    }

    #[test]
    fn owner_kind_backups_keep_namespaces_and_require_exact_stored_type() {
        use navi_extensions::{EventValue, OwnerKind, RecordKind, StoredEvent, ValueSpec};
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let kind = RecordKind {
            id: format!("owner-{}", "a".repeat(24)),
            name: "Personal marker".into(),
            value: ValueSpec::Occurrence,
            pinned: false,
        };
        let definition = OwnerKind {
            kind: kind.clone(),
            archived: true,
            custom: true,
        };
        let definition_body = serde_json::to_string(&definition).unwrap();
        source
            .execute(
                "INSERT INTO ext_event_kinds VALUES('events',?1,?2)",
                rusqlite::params![kind.id, definition_body],
            )
            .unwrap();
        source.execute_batch("INSERT INTO ext_packages VALUES('events',NULL); INSERT INTO ext_state VALUES('events',0); INSERT INTO ext_grants VALUES('events','write-events',0);").unwrap();
        let event = StoredEvent {
            id: "a".repeat(32),
            extension_id: "events".into(),
            extension_name: "Events".into(),
            kind: kind.clone(),
            day: "2026-12-05".into(),
            at_ms: 1_796_083_200_000,
            value: EventValue::Occurrence,
        };
        let event_body = serde_json::to_string(&event).unwrap();
        source
            .execute(
                "INSERT INTO ext_events VALUES(?1,'events',?2)",
                rusqlite::params![event.id, event_body],
            )
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("owners.sqlite");
        snapshot_file(&source, &path).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&target, &path).unwrap();
        let kept = |db: &Connection| {
            db.query_row(
                "SELECT body FROM ext_event_kinds WHERE ext='events'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap()
        };
        assert_eq!(kept(&target), definition_body);

        let corrupt = Connection::open(&path).unwrap();
        corrupt.execute("DELETE FROM ext_event_kinds", []).unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        let mut damaged = definition.clone();
        damaged.kind.value = ValueSpec::Scale;
        corrupt
            .execute(
                "INSERT INTO ext_event_kinds VALUES('events',?1,?2)",
                rusqlite::params![kind.id, serde_json::to_string(&damaged).unwrap()],
            )
            .unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(kept(&target), definition_body);

        let old = navi_storage::memory(&MIGRATIONS[..29]).unwrap();
        old.execute_batch("INSERT INTO ext_packages VALUES('events',NULL); INSERT INTO ext_state VALUES('events',1); INSERT INTO ext_grants VALUES('events','write-events',1);").unwrap();
        let old_path = dir.path().join("old-owner.sqlite");
        navi_storage::snapshot(&old, &old_path).unwrap();
        restore_file(&target, &old_path).unwrap();
        assert_eq!(kept(&target), definition_body);
        assert_eq!(
            target
                .query_row(
                    "SELECT body FROM ext_events WHERE ext='events'",
                    [],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
            event_body
        );
        assert!(
            !target
                .query_row(
                    "SELECT enabled FROM ext_state WHERE ext='events'",
                    [],
                    |row| row.get::<_, bool>(0)
                )
                .unwrap()
        );
        assert!(
            !target
                .query_row(
                    "SELECT granted FROM ext_grants WHERE ext='events'",
                    [],
                    |row| row.get::<_, bool>(0)
                )
                .unwrap()
        );
    }

    #[test]
    fn suggestion_dismissal_is_restored_atomically_and_older_backups_keep_it() {
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        source
            .execute(
                "INSERT INTO ext_dismissals VALUES('subs','renewal:2026-12-05',1)",
                [],
            )
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dismissals.sqlite");
        snapshot_file(&source, &path).unwrap();
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&current, &path).unwrap();
        let dismissal = || {
            current
                .query_row("SELECT key FROM ext_dismissals WHERE ext='subs'", [], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap()
        };
        assert_eq!(dismissal(), "renewal:2026-12-05");
        let corrupt = Connection::open(&path).unwrap();
        corrupt
            .execute("UPDATE ext_dismissals SET key=''", [])
            .unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(dismissal(), "renewal:2026-12-05");
        let old = navi_storage::memory(&MIGRATIONS[..30]).unwrap();
        let old_path = dir.path().join("old30.sqlite");
        navi_storage::snapshot(&old, &old_path).unwrap();
        restore_file(&current, &old_path).unwrap();
        assert_eq!(dismissal(), "renewal:2026-12-05");
    }

    #[test]
    fn service_pair_backup_carries_exact_contract_and_refuses_tampered_scope() {
        use serde_json::json;
        let contract = json!({"id":"count","version":"1.0.0","label":"Count","input":[],"output":[{"name":"count","type":"integer"}]});
        let provider = json!({"manifest":{"id":"provider","name":"Provider","version":"1","api":"3","slots":[],"permissions":["publish-services"],"services":[contract.clone()]},"script":"export function callService(){return {count:1}}"});
        let dep = json!({"provider":"provider","services":[contract.clone()]});
        let reader = json!({"manifest":{"id":"reader","name":"Reader","version":"1","api":"3","slots":["extension-page"],"dependencies":[dep.clone()]},"script":"export function Page(){return null;}"});
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        source
            .execute(
                "INSERT INTO ext_packages VALUES('provider',?1),('reader',?2)",
                rusqlite::params![signed(&provider.to_string()), signed(&reader.to_string())],
            )
            .unwrap();
        source
            .execute(
                "INSERT INTO ext_pair_grants VALUES('reader','provider',?1,1)",
                [dep.to_string()],
            )
            .unwrap();
        source.execute_batch("INSERT INTO ext_state VALUES('provider',1),('reader',1); INSERT INTO ext_grants VALUES('provider','publish-services',0); INSERT INTO ext_audit VALUES('provider',1,'service-ran'); INSERT INTO ext_audit VALUES('provider',2,'service-failed');").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("services.sqlite");
        snapshot_file(&source, &path).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&target, &path).unwrap();
        let pair = |c: &Connection| -> (String, bool, bool) {
            c.query_row("SELECT body, granted, (SELECT granted FROM ext_grants WHERE ext='provider' AND permission='publish-services') FROM ext_pair_grants WHERE reader='reader' AND provider='provider'",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap()
        };
        let original = pair(&target);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&original.0).unwrap(),
            dep
        );
        assert!(original.1);
        assert!(!original.2);
        // A dormant exact pair remains harmless while the provider's publish
        // permission is revoked; a changed contract cannot silently widen it.
        let mut changed = dep.clone();
        changed["services"][0]["version"] = json!("2.0.0");
        Connection::open(&path)
            .unwrap()
            .execute("UPDATE ext_pair_grants SET body=?1", [changed.to_string()])
            .unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(pair(&target), original);
    }

    #[test]
    fn pair_backups_validate_exact_declarations_and_keep_new_namespaces_on_old_restore() {
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        let provider = signed(
            r#"{"manifest":{"id":"provider","name":"Provider","version":"1","api":"3","slots":["today-cards"],"permissions":["publish-facts"]},"script":"export function Contribution(){return null;} export function readFacts(){return [];}"}"#,
        );
        let reader = signed(
            r#"{"manifest":{"id":"reader","name":"Reader","version":"2","api":"3","slots":["today-cards"],"dependencies":[{"provider":"provider","facts":["total"]}]},"script":"export function Contribution(){return null;}"}"#,
        );
        current
            .execute(
                "INSERT INTO ext_packages VALUES('provider',?1),('reader',?2)",
                rusqlite::params![&provider, &reader],
            )
            .unwrap();
        let dep = r#"{"provider":"provider","facts":["total"]}"#;
        current
            .execute(
                "INSERT INTO ext_pair_grants VALUES('reader','provider',?1,0)",
                [dep],
            )
            .unwrap();
        current.execute_batch("INSERT INTO ext_state VALUES('provider',0),('reader',1); INSERT INTO ext_storage VALUES('reader','{\"kept\":true}'); INSERT INTO ext_grants VALUES('provider','publish-facts',0);").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pairs.sqlite");
        snapshot_file(&current, &path).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&target, &path).unwrap();
        let kept = |db: &Connection| -> (bool, bool, String) {
            (
                db.query_row(
                    "SELECT granted FROM ext_pair_grants WHERE reader='reader'",
                    [],
                    |r| r.get(0),
                )
                .unwrap(),
                db.query_row(
                    "SELECT enabled FROM ext_state WHERE ext='provider'",
                    [],
                    |r| r.get(0),
                )
                .unwrap(),
                db.query_row("SELECT body FROM ext_storage WHERE ext='reader'", [], |r| {
                    r.get(0)
                })
                .unwrap(),
            )
        };
        assert_eq!(kept(&target), (false, false, r#"{"kept":true}"#.into()));
        let damaged = Connection::open(&path).unwrap();
        damaged
            .execute(
                "UPDATE ext_pair_grants SET body=?1",
                [r#"{"provider":"provider","facts":["other"]}"#],
            )
            .unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));
        assert_eq!(kept(&target), kept(&current));
        damaged
            .execute("UPDATE ext_pair_grants SET body=?1,granted=2", [dep])
            .unwrap();
        assert_eq!(restore_file(&target, &path), Err(RestoreError::Unreadable));

        let old = navi_storage::memory(&MIGRATIONS[..31]).unwrap();
        old.execute(
            "INSERT INTO ext_packages VALUES('provider',?1)",
            [&provider],
        )
        .unwrap();
        old.execute_batch("INSERT INTO ext_state VALUES('provider',1); INSERT INTO ext_grants VALUES('provider','publish-facts',1); INSERT INTO ext_storage VALUES('reader','{}');").unwrap();
        let old_path = dir.path().join("old31.sqlite");
        navi_storage::snapshot(&old, &old_path).unwrap();
        restore_file(&target, &old_path).unwrap();
        assert_eq!(kept(&target), kept(&current));
        assert_eq!(
            target
                .query_row(
                    "SELECT body FROM ext_packages WHERE ext='reader'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
            reader
        );
        assert!(!target.query_row("SELECT granted FROM ext_grants WHERE ext='provider' AND permission='publish-facts'",[],|r|r.get::<_,bool>(0)).unwrap());
    }

    #[test]
    fn hook_candidates_restore_only_with_exact_statement_rows_and_delete_atomically() {
        use navi_extensions::{ControlValue, HookSuggestion, StorageChange, StoredHookBatch};
        use navi_finance::{
            account::{Account, defaults},
            journal::{self, Entry, Source},
            repository,
        };
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let day = "2026-12-05".parse::<jiff::civil::Date>().unwrap();
        let transaction = journal::spend(
            Entry {
                id: "hook-row".into(),
                at: day.at(12, 0, 0, 0),
                payee: "Shop".into(),
                note: String::new(),
                source: Source::Statement {
                    provider: "ccb".into(),
                    id: "receipt-1".into(),
                },
            },
            &Account::parse("资产:Card").unwrap(),
            &defaults::other_expense(),
            1200,
        )
        .unwrap();
        repository::save(&source, &transaction).unwrap();
        let row = super::super::ext_hook_contract::exact_row(&transaction).unwrap();
        let receipt = "a".repeat(32);
        let package=signed(&serde_json::json!({"manifest":{"id":"hook","name":"Hook","version":"1","api":"3","slots":[],"permissions":["read-finance","import-hook"],"inputs":{"transactions_days":90},"import_committed":true},"script":"export function onImportCommitted(input){return {}}"}).to_string());
        source
            .execute("INSERT INTO ext_packages VALUES('hook',?1)", [package])
            .unwrap();
        source.execute_batch("INSERT INTO ext_state VALUES('hook',1); INSERT INTO ext_grants VALUES('hook','read-finance',1),('hook','import-hook',1);").unwrap();
        let batch = StoredHookBatch {
            version: "1".into(),
            rows: vec![row],
            suggestions: vec![HookSuggestion {
                key: "change".into(),
                title: "Change account?".into(),
                subtitle: "Only private data".into(),
                patch: vec![StorageChange {
                    key: "account".into(),
                    expected: None,
                    value: ControlValue::Text("Card".into()),
                }],
            }],
        };
        let body = serde_json::to_string(&batch).unwrap();
        source
            .execute(
                "INSERT INTO ext_import_hook_batches VALUES('hook',?1,?2)",
                rusqlite::params![receipt, body],
            )
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("hooks.sqlite");
        snapshot_file(&source, &path).unwrap();
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        current
            .pragma_update(None, "trusted_schema", false)
            .unwrap();
        restore_file(&current, &path).unwrap();
        let count = || {
            current
                .query_row("SELECT count(*) FROM ext_import_hook_batches", [], |r| {
                    r.get::<_, i64>(0)
                })
                .unwrap()
        };
        assert_eq!(count(), 1);
        let corrupt = Connection::open(&path).unwrap();
        corrupt
            .execute(
                "UPDATE ext_import_hook_batches SET body=json_set(body,'$.rows[0].minor',-1)",
                [],
            )
            .unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(count(), 1);
        repository::remove(&current, &transaction.id).unwrap();
        assert_eq!(count(), 0);
        // A valid source can restore the dormant proposal, but older data
        // cannot resurrect pending receipt-bound suggestions.
        let path = dir.path().join("valid-hooks.sqlite");
        snapshot_file(&source, &path).unwrap();
        restore_file(&current, &path).unwrap();
        assert_eq!(count(), 1);
        let old = navi_storage::memory(&MIGRATIONS[..32]).unwrap();
        let old_path = dir.path().join("old32.sqlite");
        navi_storage::snapshot(&old, &old_path).unwrap();
        restore_file(&current, &old_path).unwrap();
        assert_eq!(count(), 0);
    }

    fn assistant_session(id: &str) -> super::super::assistant_store::Session {
        use super::super::assistant_store::{
            Message, PendingAction, PendingKind, Role, Session, Status,
        };
        Session {
            id: id.into(),
            title: "Weekly review".into(),
            created_at_ms: 1,
            updated_at_ms: 2,
            messages: vec![Message {
                id: "user-1".into(),
                role: Role::User,
                text: "Remember I prefer vegetarian meals".into(),
                ..Message::default()
            }],
            history: vec![
                serde_json::json!({"kind":"user","role":"user","content":"Review","timestamp":1}),
            ],
            context_summary: None,
            status: Status::Running,
            model_target: Some("openai|example.invalid|model".into()),
            pending: vec![PendingAction {
                id: "proposal-1".into(),
                kind: PendingKind::Memory {
                    rule: None,
                    text: "Prefers vegetarian meals".into(),
                },
            }],
            action_outcomes: Vec::new(),
            ..Session::default()
        }
    }

    #[test]
    fn assistant_thread_restore_keeps_membership_order_and_rejects_unowned_segments() {
        use super::super::assistant_store as assistant;
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let destination = navi_storage::memory(MIGRATIONS).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("thread-backup.sqlite");
        let mut first = assistant_session("main-old");
        first.status = assistant::Status::Idle;
        let mut next = assistant_session("main-new");
        next.status = assistant::Status::Idle;
        next.created_at_ms = 3;
        next.updated_at_ms = 4;
        let mut topic = assistant_session("topic-segment");
        topic.status = assistant::Status::Idle;
        assistant::create_session(&source, &first).unwrap();
        assistant::append_segment(&source, assistant::MAIN_THREAD_ID, &next).unwrap();
        let topic_id = assistant::create_topic(&source, &topic).unwrap();
        let expected = assistant::threads(&source).unwrap();
        assert_eq!(contents_of(&source).unwrap().conversations, 2);
        snapshot_file(&source, &path).unwrap();
        restore_file(&destination, &path).unwrap();
        assert_eq!(assistant::threads(&destination).unwrap(), expected);
        assert_eq!(contents_of(&destination).unwrap().conversations, 2);
        assert_eq!(
            assistant::thread_segments(&destination, assistant::MAIN_THREAD_ID)
                .unwrap()
                .into_iter()
                .map(|h| h.id)
                .collect::<Vec<_>>(),
            [first.id.clone(), next.id.clone()]
        );
        assert_eq!(
            assistant::thread_for_session(&destination, &topic.id).unwrap(),
            Some(topic_id)
        );

        source
            .execute(
                "DELETE FROM assistant_thread_segments WHERE session_id=?1",
                [&next.id],
            )
            .unwrap();
        assert!(snapshot_file(&source, &dir.path().join("rejected.sqlite")).is_err());
        let broken = dir.path().join("unowned-segment.sqlite");
        navi_storage::snapshot(&source, &broken).unwrap();
        assert_eq!(
            restore_file(&destination, &broken),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(assistant::threads(&destination).unwrap(), expected);
        assert_eq!(
            assistant::session(&destination, &next.id).unwrap(),
            Some(next)
        );
    }

    #[test]
    fn assistant_task_restore_retains_attempts_artifacts_and_rejects_forged_source() {
        use super::super::assistant_store as assistant;
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let destination = navi_storage::memory(MIGRATIONS).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("task-backup.sqlite");
        let mut chat = assistant_session("task-segment");
        chat.status = assistant::Status::Idle;
        assistant::create_session(&source, &chat).unwrap();
        let task = assistant::start_run(
            &source,
            &assistant::RunStart {
                task_id: "backup-task".into(),
                thread_id: assistant::MAIN_THREAD_ID.into(),
                segment_id: chat.id.clone(),
                turn_id: chat.messages[0].id.clone(),
                run_id: "backup-run".into(),
                message_id: chat.messages[0].id.clone(),
                title: "Remember preference".into(),
                started_at_ms: 1,
                parent_task: None,
            },
        )
        .unwrap();
        assistant::register_artifact(
            &source,
            "backup-run",
            assistant::ArtifactKind::MemoryProposal,
            "proposal-1",
            "Remember preference",
            2,
        )
        .unwrap();
        assistant::finish_run(&source, "backup-run", assistant::RunStatus::Succeeded, 2).unwrap();
        chat.pending.clear();
        assistant::save_session(&source, &chat).unwrap();
        assistant::resolve_artifact(
            &source,
            &chat.id,
            "proposal-1",
            assistant::ArtifactStatus::Completed,
            3,
        )
        .unwrap();
        let expected = assistant::list_tasks_page(&source, None, 0, 10).unwrap();
        let artifacts = assistant::artifacts_for_task(&source, &task).unwrap();
        assert_eq!(artifacts[0].status, assistant::ArtifactStatus::Completed);
        snapshot_file(&source, &path).unwrap();
        restore_file(&destination, &path).unwrap();
        assert_eq!(
            assistant::list_tasks_page(&destination, None, 0, 10).unwrap(),
            expected
        );
        assert_eq!(
            assistant::artifacts_for_task(&destination, &task).unwrap(),
            artifacts
        );
        source
            .execute(
                "UPDATE assistant_artifacts SET message_id='forged-source'",
                [],
            )
            .unwrap();
        assert!(snapshot_file(&source, &dir.path().join("rejected-task.sqlite")).is_err());
        let corrupt = dir.path().join("corrupt-task.sqlite");
        navi_storage::snapshot(&source, &corrupt).unwrap();
        assert_eq!(
            restore_file(&destination, &corrupt),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(
            assistant::artifacts_for_task(&destination, &task).unwrap(),
            artifacts
        );
    }

    #[test]
    fn model_task_receipt_restore_is_typed_and_atomic_without_runtime() {
        use super::super::assistant_store::{self as store, Message, Role, Status};
        use crate::domain::{
            extension_model::ModelTaskReceipt, extension_proposal::ExtensionReceipt,
        };
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("receipt.sqlite");
        let task = serde_json::from_value(serde_json::json!({
            "id":"reflect","label":"Reflect","instructions":"Summarize.",
            "input":[{"name":"note","type":"text"}],
            "output":[{"name":"summary","type":"text"}],
            "max_output_tokens":128
        }))
        .unwrap();
        let mut chat = assistant_session("receipt-chat");
        chat.status = Status::Idle;
        chat.pending.clear();
        chat.messages.push(Message {
            id: "receipt".into(),
            role: Role::Tool,
            created_at_ms: 2,
            model_task_receipt: Some(ModelTaskReceipt {
                source: ExtensionReceipt {
                    id: "model-task-probe".into(),
                    name: "Review note".into(),
                    version: "1.0.0".into(),
                },
                task,
                input: serde_json::from_value(serde_json::json!({"note":"A day"})).unwrap(),
                value: serde_json::from_value(serde_json::json!({"summary":"A good day"})).unwrap(),
                model: "fixture".into(),
            }),
            ..Message::default()
        });
        store::create_session(&source, &chat).unwrap();
        snapshot_file(&source, &path).unwrap();
        restore_file(&target, &path).unwrap();
        let restored = store::session(&target, &chat.id).unwrap().unwrap();
        assert_eq!(
            restored.messages.last().unwrap().model_task_receipt,
            chat.messages.last().unwrap().model_task_receipt
        );
        let mut corrupt = serde_json::to_value(&restored).unwrap();
        corrupt["messages"][1]["model_task_receipt"]["value"]["summary"] = serde_json::json!(42);
        store::write_fixture_unchecked(&source, &corrupt).unwrap();
        let broken = dir.path().join("corrupt.sqlite");
        assert!(snapshot_file(&source, &dir.path().join("rejected.sqlite")).is_err());
        navi_storage::snapshot(&source, &broken).unwrap();
        assert!(restore_file(&target, &broken).is_err());
        assert_eq!(store::session(&target, &chat.id).unwrap(), Some(restored));
    }

    fn summarize_chat(chat: &mut super::super::assistant_store::Session) {
        chat.history.push(serde_json::json!({
            "kind":"assistant","role":"assistant","content":[{"type":"text","text":"Review this proposal"}],
            "api":"openai-completions","provider":"navi-owned","model":"fixture",
            "usage":{"input":0,"output":0,"cacheRead":0,"cacheWrite":0,"totalTokens":0,
                "cost":{"input":0.0,"output":0.0,"cacheRead":0.0,"cacheWrite":0.0,"total":0.0}},
            "stopReason":"stop","timestamp":2
        }));
        chat.context_summary = Some(
            navi_assistant::ContextSummary::new(
                &chat.history,
                2,
                "A vegetarian memory was proposed. The owner has not approved it.".into(),
            )
            .unwrap(),
        );
    }

    #[test]
    fn scratch_sweep_reclaims_interrupted_files_without_touching_active_or_unrelated_files() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "snapshot-123.sqlite",
            "snapshot-123.sqlite-wal",
            "restore-456.sqlite-shm",
            "restore-456.sqlite-journal",
            "snapshot-123.sqlite.keep",
            "restore-manual.sqlite",
            FILE,
        ] {
            fs::write(dir.path().join(name), b"fixture").unwrap();
        }
        let active = Scratch::new(dir.path(), "restore").unwrap();
        fs::write(&active.path, b"active").unwrap();
        let active_journal = active.path.with_extension("sqlite-journal");
        fs::write(&active_journal, b"active journal").unwrap();

        sweep_scratch(dir.path());
        assert!(active.path.exists());
        assert!(dir.path().join("snapshot-123.sqlite").exists());
        let active_path = active.path.clone();
        drop(active);
        assert!(!active_path.exists());
        assert!(!active_journal.exists());

        sweep_scratch(dir.path());
        for name in [
            "snapshot-123.sqlite",
            "snapshot-123.sqlite-wal",
            "restore-456.sqlite-shm",
            "restore-456.sqlite-journal",
        ] {
            assert!(!dir.path().join(name).exists(), "{name}");
        }
        for name in ["snapshot-123.sqlite.keep", "restore-manual.sqlite", FILE] {
            assert_eq!(
                fs::read(dir.path().join(name)).unwrap(),
                b"fixture",
                "{name}"
            );
        }
    }

    #[test]
    fn assistant_snapshot_restores_chats_and_memories_without_executing_proposals() {
        use super::super::assistant_store as assistant;
        let dir = tempfile::tempdir().unwrap();
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let mut chat = assistant_session("source-chat");
        summarize_chat(&mut chat);
        chat.workspace.pause_memory = true;
        use super::super::assistant::studio::{Dimension, Link, Plan};
        chat.workspace.plan = Some(Plan {
            title: "Weekly review".into(),
            steps: vec![Dimension::Category, Dimension::Sleep, Dimension::Merchant],
            period: "week".into(),
            currency: navi_finance::currency::Currency::CNY,
            spending: Default::default(),
            links: vec![Link {
                when: Default::default(),
                step: Dimension::Merchant,
                from: Dimension::Category,
            }],
            skipped: vec![],
            checkpoints: vec![
                serde_json::from_value(serde_json::json!({
                    "source":"category","leader":null,"revision":vec![1;32]
                }))
                .unwrap(),
            ],
            anchor: Some("2026-11-27".parse().unwrap()),
            done: 1,
        });

        chat.pending.push(assistant::PendingAction {
            id: "structured-proposal".into(),
            kind: assistant::PendingKind::Records {
                proposal: serde_json::json!({"text":"Record weight 71 kg", "records":[{
                    "kind":"weight","day":"2026-11-27","weight_kg":71.0,
                    "money":null,"meal":null,"slot":null,"trade":null,"balance":null,"price":null,"note":null
                }]}),
            },
        });
        assistant::create_session(&source, &chat).unwrap();
        let memory = assistant::Memory {
            rule: None,
            preference: true,
            revision: Some("memory-revision".into()),
            id: "memory-1".into(),
            text: "Vegetarian".into(),
            thread: Some(assistant::MAIN_THREAD_ID.into()),
            through: Some("2026-12-03".parse().unwrap()),
            source_session: Some(chat.id.clone()),
            updated_at_ms: 3,
        };
        assistant::save_memory(&source, &memory).unwrap();
        source
            .execute("INSERT INTO weights VALUES('2026-11-27',70.0,1)", [])
            .unwrap();
        let path = dir.path().join("snapshot.sqlite");
        snapshot_file(&source, &path).unwrap();
        assert_eq!(
            assistant::session(&source, &chat.id)
                .unwrap()
                .unwrap()
                .status,
            assistant::Status::Running
        );
        let destination = navi_storage::memory(MIGRATIONS).unwrap();
        assistant::create_session(&destination, &assistant_session("replaced-chat")).unwrap();
        restore_file(&destination, &path).unwrap();
        let mut expected = chat;
        expected.status = assistant::Status::Interrupted;
        assert_eq!(assistant::sessions(&destination).unwrap(), [expected]);
        assert_eq!(assistant::memories(&destination).unwrap(), [memory]);
        assert_eq!(
            destination
                .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
                .unwrap(),
            70.0
        );
    }

    #[test]
    fn schema_23_backup_without_summary_preserves_native_history_and_pending_proposals() {
        use super::super::assistant_store as assistant;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("schema23.sqlite");
        let source = navi_storage::open(&path, &MIGRATIONS[..23]).unwrap();
        let chat = assistant_session("older-chat");
        let mut old_body = serde_json::to_value(&chat).unwrap();
        old_body.as_object_mut().unwrap().remove("context_summary");
        source
            .execute(
                "INSERT INTO assistant_sessions(id,updated_at_ms,body) VALUES(?1,?2,?3)",
                rusqlite::params![chat.id, chat.updated_at_ms, old_body.to_string()],
            )
            .unwrap();
        drop(source);
        let destination = navi_storage::memory(MIGRATIONS).unwrap();
        assistant::create_session(&destination, &assistant_session("replaced-chat")).unwrap();
        restore_file(&destination, &path).unwrap();
        let mut expected = chat;
        expected.status = assistant::Status::Interrupted;
        assert_eq!(assistant::sessions(&destination).unwrap(), [expected]);
        assert!(assistant::memories(&destination).unwrap().is_empty());
        assert_eq!(
            destination
                .pragma_query_value::<u32, _>(None, "user_version", |r| r.get(0))
                .unwrap(),
            SCHEMA
        );
    }

    #[test]
    fn malformed_context_summary_backup_changes_neither_records_nor_conversations() {
        use super::super::assistant_store as assistant;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("invalid-summary.sqlite");
        let source = navi_storage::open(&path, MIGRATIONS).unwrap();
        let mut chat = assistant_session("summarized-chat");
        summarize_chat(&mut chat);
        assistant::create_session(&source, &chat).unwrap();
        source
            .execute("INSERT INTO weights VALUES('2026-11-27',70.0,1)", [])
            .unwrap();
        let destination = navi_storage::memory(MIGRATIONS).unwrap();
        let kept = assistant_session("kept-chat");
        assistant::create_session(&destination, &kept).unwrap();
        destination
            .execute("INSERT INTO weights VALUES('2026-11-27',80.0,1)", [])
            .unwrap();

        let original = serde_json::to_value(&chat).unwrap();
        let mut bad_digest = original.clone();
        bad_digest["context_summary"]["source_hash"] = serde_json::json!("0".repeat(64));
        let mut changed_prefix = original.clone();
        changed_prefix["history"][0]["content"] = serde_json::json!("Different request");
        let mut invalid_boundary = original.clone();
        invalid_boundary["context_summary"]["covered_messages"] = serde_json::json!(99);
        let mut oversized_summary = original.clone();
        oversized_summary["context_summary"]["text"] = serde_json::json!("界".repeat(4_001));
        let mut unknown_authority = original;
        unknown_authority["context_summary"]["approved"] = serde_json::json!(true);
        for invalid in [
            bad_digest,
            changed_prefix,
            invalid_boundary,
            oversized_summary,
            unknown_authority,
        ] {
            assistant::write_fixture_unchecked(&source, &invalid).unwrap();
            assert_eq!(
                restore_file(&destination, &path),
                Err(RestoreError::Unreadable)
            );
            assert_eq!(
                assistant::sessions(&destination).unwrap(),
                std::slice::from_ref(&kept)
            );
            assert_eq!(
                destination
                    .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
                    .unwrap(),
                80.0
            );
            assert!(assistant::memories(&destination).unwrap().is_empty());
        }
    }

    #[test]
    fn malformed_structured_proposal_restore_is_atomic() {
        use super::super::assistant_store as assistant;
        let dir = tempfile::tempdir().unwrap();
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        let mut corrupt = serde_json::to_value(assistant_session("bad-chat")).unwrap();
        corrupt["pending"][0]["kind"] = serde_json::json!({
            "kind":"records","proposal":{"text":"Weight","records":[{"kind":"weight","day":"2026-11-27","weight_kg":-1}]}
        });
        assistant::write_fixture_unchecked(&source, &corrupt).unwrap();
        let path = dir.path().join("bad.sqlite");
        // Use SQLite's snapshot without app validation to represent a corrupt backup.
        navi_storage::snapshot(&source, &path).unwrap();
        let destination = navi_storage::memory(MIGRATIONS).unwrap();
        let kept = assistant_session("kept-chat");
        assistant::create_session(&destination, &kept).unwrap();
        destination
            .execute("INSERT INTO weights VALUES('2026-11-27',70.0,1)", [])
            .unwrap();
        assert!(matches!(
            restore_file(&destination, &path),
            Err(RestoreError::Unreadable)
        ));
        assert_eq!(assistant::sessions(&destination).unwrap(), [kept]);
        assert_eq!(
            destination
                .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
                .unwrap(),
            70.0
        );
    }

    #[test]
    fn pre_assistant_backup_preserves_conversations_and_memories() {
        use super::super::assistant_store as assistant;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("schema21.sqlite");
        let source = navi_storage::open(&path, &MIGRATIONS[..21]).unwrap();
        source
            .execute("INSERT INTO weights VALUES('2026-11-27',70.0,1)", [])
            .unwrap();
        drop(source);
        let destination = navi_storage::memory(MIGRATIONS).unwrap();
        let chat = assistant_session("kept-chat");
        assert_eq!(contents_of(&destination).unwrap().conversations, 0);
        assistant::create_session(&destination, &chat).unwrap();
        let next = assistant_session("kept-context");
        assistant::append_segment(&destination, assistant::MAIN_THREAD_ID, &next).unwrap();
        let topic = assistant_session("kept-topic");
        assistant::create_topic(&destination, &topic).unwrap();
        let expected = assistant::threads(&destination).unwrap();
        assert_eq!(contents_of(&destination).unwrap().conversations, 2);
        let memory = assistant::Memory {
            rule: None,
            preference: false,
            revision: None,
            id: "kept-memory".into(),
            text: "Vegetarian".into(),
            thread: None,
            through: None,
            source_session: None,
            updated_at_ms: 3,
        };
        assistant::save_memory(&destination, &memory).unwrap();
        restore_file(&destination, &path).unwrap();
        assert_eq!(assistant::threads(&destination).unwrap(), expected);
        assert_eq!(contents_of(&destination).unwrap().conversations, 2);
        for segment in [chat, next, topic] {
            assert_eq!(
                assistant::session(&destination, &segment.id).unwrap(),
                Some(segment)
            );
        }
        assert_eq!(assistant::memories(&destination).unwrap(), [memory]);
    }

    #[test]
    fn corrupt_assistant_backup_changes_neither_business_data_nor_chat() {
        use super::super::assistant_store as assistant;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("corrupt.sqlite");
        let source = navi_storage::open(&path, MIGRATIONS).unwrap();
        assistant::create_session(&source, &assistant_session("backup-chat")).unwrap();
        source
            .execute("INSERT INTO weights VALUES('2026-11-27',70.0,1)", [])
            .unwrap();
        let mut corrupt = serde_json::to_value(assistant_session("backup-chat")).unwrap();
        corrupt["pending"][0]["kind"]["text"] = serde_json::json!("");
        assistant::write_fixture_unchecked(&source, &corrupt).unwrap();
        let destination = navi_storage::memory(MIGRATIONS).unwrap();
        let chat = assistant_session("kept-chat");
        assistant::create_session(&destination, &chat).unwrap();
        destination
            .execute("INSERT INTO weights VALUES('2026-11-27',80.0,1)", [])
            .unwrap();
        assert_eq!(
            restore_file(&destination, &path),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(assistant::sessions(&destination).unwrap(), [chat]);
        assert_eq!(
            destination
                .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
                .unwrap(),
            80.0
        );
        corrupt["pending"][0]["kind"]["text"] = serde_json::json!("Vegetarian");
        corrupt["history"][0]["kind"] = serde_json::json!("invalid-message");
        assistant::write_fixture_unchecked(&source, &corrupt).unwrap();
        assert_eq!(
            restore_file(&destination, &path),
            Err(RestoreError::Unreadable),
            "malformed provider replay history is rejected before any replacement"
        );
        assert_eq!(
            assistant::sessions(&destination).unwrap()[0].id,
            "kept-chat"
        );
        assert_eq!(
            destination
                .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
                .unwrap(),
            80.0
        );
    }

    fn spending(id: &str, amount: i64) -> navi_finance::journal::Transaction {
        use navi_finance::{
            account::{Account, defaults},
            journal::{self, Entry, Source},
        };
        journal::spend(
            Entry {
                id: id.into(),
                at: jiff::civil::date(2026, 11, 14).at(12, 0, 0, 0),
                payee: "Lunch".into(),
                note: String::new(),
                source: Source::Manual,
            },
            &Account::parse("资产:现金").unwrap(),
            &defaults::expense("餐饮"),
            amount,
        )
        .unwrap()
    }

    #[test]
    fn health_only_restore_preserves_the_current_ledger() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("health.sqlite");
        let old = navi_storage::open(&source, &MIGRATIONS[..6]).unwrap();
        old.execute("INSERT INTO weights VALUES ('2026-11-14', 70.0, 1)", [])
            .unwrap();
        drop(old);
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        navi_finance::repository::save(&current, &spending("current", 3150)).unwrap();
        current
            .execute("INSERT INTO weights VALUES ('2026-11-14', 80.0, 1)", [])
            .unwrap();
        restore_file(&current, &source).unwrap();
        assert_eq!(
            navi_finance::repository::transactions(&current).unwrap(),
            [spending("current", 3150)]
        );
        assert_eq!(
            current
                .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
                .unwrap(),
            70.0
        );
    }

    #[test]
    fn schema20_keeps_archived_accounts_unclassified_on_upgrade() {
        use navi_finance::repository;
        let mut db = navi_storage::memory(&MIGRATIONS[..20]).unwrap();
        let entry = spending("legacy", 100);
        let own = &entry.own_postings().next().unwrap().account;
        repository::save(&db, &entry).unwrap();
        repository::set_account_archived(&db, own, true).unwrap();
        migrate(&mut db).unwrap();
        assert!(repository::account_purposes(&db).unwrap().is_empty());
        assert_eq!(
            repository::archived_accounts(&db).unwrap().as_slice(),
            std::slice::from_ref(own)
        );
        assert_eq!(repository::transactions(&db).unwrap(), [entry]);
    }

    #[test]
    fn legacy_accounts_and_explicit_purposes_roundtrip_with_archives_and_history() {
        use navi_finance::{account::AccountPurpose, repository};
        let dir = tempfile::tempdir().unwrap();
        let old_source = dir.path().join("schema19.sqlite");
        let entry = spending("old", 3150);
        let own = entry.own_postings().next().unwrap().account.clone();
        let old = navi_storage::open(&old_source, &MIGRATIONS[..19]).unwrap();
        repository::save(&old, &entry).unwrap();
        drop(old);
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&current, &old_source).unwrap();
        assert!(repository::archived_accounts(&current).unwrap().is_empty());
        assert!(repository::account_purposes(&current).unwrap().is_empty());
        repository::set_account_purpose(&current, &own, Some(AccountPurpose::Wallet)).unwrap();
        repository::set_account_archived(&current, &own, true).unwrap();

        let backup = dir.path().join("archive.sqlite");
        snapshot_file(&current, &backup).unwrap();
        repository::set_account_archived(&current, &own, false).unwrap();
        repository::set_account_purpose(&current, &own, Some(AccountPurpose::Bank)).unwrap();
        restore_file(&current, &backup).unwrap();
        assert_eq!(
            repository::account_purposes(&current).unwrap()[&own],
            AccountPurpose::Wallet
        );
        assert_eq!(
            repository::archived_accounts(&current).unwrap().as_slice(),
            std::slice::from_ref(&own)
        );
        assert_eq!(
            repository::transactions(&current).unwrap().as_slice(),
            std::slice::from_ref(&entry)
        );

        let invalid = Connection::open(&backup).unwrap();
        invalid
            .execute(
                "UPDATE finance_accounts SET purpose='loan' WHERE name=?1",
                [own.as_str()],
            )
            .unwrap();
        assert_eq!(
            restore_file(&current, &backup),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(
            repository::account_purposes(&current).unwrap()[&own],
            AccountPurpose::Wallet
        );
        invalid
            .execute(
                "UPDATE finance_accounts SET purpose='wallet' WHERE name=?1",
                [own.as_str()],
            )
            .unwrap();
        let category = entry
            .postings
            .iter()
            .find(|p| !p.account.is_cash())
            .unwrap();
        invalid
            .execute(
                "UPDATE finance_archived_accounts SET account=?1",
                [category.account.as_str()],
            )
            .unwrap();
        drop(invalid);
        assert_eq!(
            restore_file(&current, &backup),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(repository::archived_accounts(&current).unwrap(), [own]);
        assert_eq!(repository::transactions(&current).unwrap(), [entry]);
    }

    #[test]
    fn financial_restore_replaces_both_domains_and_rejects_unbalanced_backup() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("both.sqlite");
        let backup = navi_storage::open(&source, MIGRATIONS).unwrap();
        navi_finance::repository::save(&backup, &spending("backup", 4150)).unwrap();
        let check = navi_finance::repository::BalanceCheck {
            id: "verified".into(),
            account: spending("backup", 4150)
                .own_postings()
                .next()
                .unwrap()
                .account
                .clone(),
            day: jiff::civil::date(2026, 11, 14),
            actual: -4150,
            checked_at: jiff::civil::date(2026, 11, 14).at(16, 0, 0, 0),
        };
        navi_finance::repository::confirm_balance(&backup, &check, -4150).unwrap();
        backup
            .execute("INSERT INTO weights VALUES ('2026-11-14', 70.0, 1)", [])
            .unwrap();
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        navi_finance::repository::save(&current, &spending("current", 3150)).unwrap();
        current
            .execute("INSERT INTO weights VALUES ('2026-11-14', 80.0, 1)", [])
            .unwrap();
        backup
            .execute("UPDATE finance_postings SET amount=1 WHERE position=0", [])
            .unwrap();
        assert_eq!(
            restore_file(&current, &source),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(
            navi_finance::repository::transactions(&current).unwrap(),
            [spending("current", 3150)]
        );
        assert_eq!(
            current
                .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
                .unwrap(),
            80.0
        );
        navi_finance::repository::save(&backup, &spending("backup", 4150)).unwrap();
        drop(backup);
        restore_file(&current, &source).unwrap();
        assert_eq!(
            navi_finance::repository::balance_checks(&current).unwrap(),
            vec![check]
        );
        assert_eq!(
            navi_finance::repository::transactions(&current).unwrap(),
            [spending("backup", 4150)]
        );
        assert_eq!(
            current
                .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
                .unwrap(),
            70.0
        );
    }

    #[test]
    fn holdings_restore_keeps_prices_and_rejects_trade_ledger_mismatch() {
        use navi_finance::{
            holdings::{Kind, Quote, Security, Trade, store},
            repository,
        };
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("holdings.sqlite");
        let backup = navi_storage::open(&source, MIGRATIONS).unwrap();
        let day = jiff::civil::date(2026, 11, 15);
        let security = Security::new("etf", "ETF").unwrap();
        store::add_trade(
            &backup,
            Some(&security),
            &Trade {
                id: "opening".into(),
                security: security.id.clone(),
                at: day.at(12, 0, 0, 0),
                kind: Kind::Opening,
                quantity: 100_000_000,
                price: 4_000_000,
                amount: 0,
                fee: 0,
                cash: None,
            },
            day,
        )
        .unwrap();
        let expected = store::set_quote(
            &backup,
            &Quote {
                security: security.id.clone(),
                day,
                price: 5_000_000,
            },
            day,
        )
        .unwrap();
        let binding = navi_finance::catalog::SecurityBinding {
            security: security.id.clone(),
            market: "cn_a".into(),
            symbol: "510300".into(),
            currency: "CNY".into(),
        };
        navi_finance::catalog::bind(&backup, &binding).unwrap();
        let quote = navi_finance::market::MarketQuote {
            security: security.id.clone(),
            symbol: "510300.SH".into(),
            currency: "CNY".into(),
            provider: "tencent".into(),
            price: 6_000_000,
            observed_at: "2026-11-13T07:00:00Z".parse().unwrap(),
            fetched_at: "2026-11-13T07:01:00Z".parse().unwrap(),
            previous_close_only: false,
        };
        navi_finance::market::save(&backup, &quote, jiff::Timestamp::now()).unwrap();
        let rate = navi_finance::currency::FxRate {
            currency: navi_finance::currency::Currency::USD,
            day,
            rate: 7_000_000,
            source: "manual".into(),
        };
        navi_finance::currency::save_rate(&backup, &rate).unwrap();
        let report = navi_finance::statement::Report {
            provider: navi_finance::statement::Provider::Extension(
                navi_finance::statement::ExtensionProvider::canonical(
                    "statement-importers",
                    "Statements".into(),
                    "1.3.0".into(),
                    navi_finance::statement::CanonicalSource::CmbCredit,
                )
                .unwrap(),
            ),
            rows: vec![navi_finance::statement::Row {
                line: Some(3),
                at: "2026-07-02T00:00:00".parse().unwrap(),
                has_time: false,
                description: "晚餐".into(),
                payee: Some("晚餐".into()),
                item: None,
                provider_type: None,
                payment_method: Some("招商银行信用卡(1234)".into()),
                amount: -6800,
                currency: "CNY".into(),
                kind: navi_finance::statement::Kind::Expense,
                category_hint: None,
                reference: None,
            }],
            issues: Vec::new(),
            candidates: 1,
        };
        let mut prepared = navi_finance::import::store::read_parsed(
            "card.txt",
            report,
            repository::rules(&backup).unwrap(),
            repository::transactions(&backup).unwrap(),
        )
        .unwrap();
        navi_finance::import::store::keep_prepared(&backup, &mut prepared).unwrap();
        let import = prepared.draft;
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&current, &source).unwrap();
        assert_eq!(
            navi_finance::currency::rates(&current).unwrap().as_slice(),
            std::slice::from_ref(&rate)
        );
        assert_eq!(
            navi_finance::catalog::bindings(&current).unwrap(),
            [binding]
        );
        assert_eq!(
            navi_finance::market::load(&current).unwrap().as_slice(),
            std::slice::from_ref(&quote)
        );
        assert_eq!(
            navi_finance::import::store::active(&current).unwrap(),
            Some(import)
        );
        assert_eq!(store::load(&current).unwrap(), expected.book);
        assert_eq!(
            repository::transactions(&current).unwrap(),
            expected.entries
        );
        assert_eq!(
            expected.book.overview(&expected.entries, day).unwrap().net,
            50000
        );
        backup
            .execute("UPDATE finance_fx_rates SET currency='EUR'", [])
            .unwrap();
        assert_eq!(
            restore_file(&current, &source),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(navi_finance::currency::rates(&current).unwrap(), [rate]);
        backup
            .execute("UPDATE finance_fx_rates SET currency='USD'", [])
            .unwrap();
        backup
            .execute("UPDATE finance_market_quotes SET currency='USD'", [])
            .unwrap();
        assert_eq!(
            restore_file(&current, &source),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(navi_finance::market::load(&current).unwrap(), [quote]);
        backup
            .execute("UPDATE finance_market_quotes SET currency='CNY'", [])
            .unwrap();
        backup
            .execute("UPDATE finance_trades SET quantity=200000000", [])
            .unwrap();
        assert_eq!(
            restore_file(&current, &source),
            Err(RestoreError::Unreadable)
        );
        assert_eq!(store::load(&current).unwrap(), expected.book);
        assert_eq!(
            repository::transactions(&current).unwrap(),
            expected.entries
        );
    }

    fn seed_legacy_prices(c: &Connection) -> navi_finance::catalog::SecurityBinding {
        use navi_finance::{
            catalog, currency,
            holdings::{Kind, Quote, Security, Trade, store},
            market,
        };
        let day = jiff::civil::date(2026, 11, 1);
        let security = Security::new("history-etf", "History ETF").unwrap();
        store::add_trade(
            c,
            Some(&security),
            &Trade {
                id: "history-opening".into(),
                security: security.id.clone(),
                at: day.at(12, 0, 0, 0),
                kind: Kind::Opening,
                quantity: 100_000_000,
                price: 4_000_000,
                amount: 0,
                fee: 0,
                cash: None,
            },
            day,
        )
        .unwrap();
        let binding = catalog::SecurityBinding {
            security: security.id.clone(),
            market: "cn_a".into(),
            symbol: "510300".into(),
            currency: "CNY".into(),
        };
        catalog::bind(c, &binding).unwrap();
        store::set_quote(
            c,
            &Quote {
                security: security.id.clone(),
                day,
                price: 4_500_000,
            },
            day,
        )
        .unwrap();
        currency::save_rate(
            c,
            &currency::FxRate {
                currency: currency::Currency::USD,
                day,
                rate: 7_100_000,
                source: "manual".into(),
            },
        )
        .unwrap();
        market::save(
            c,
            &market::MarketQuote {
                security: security.id,
                symbol: "510300.SH".into(),
                currency: "CNY".into(),
                provider: "tencent".into(),
                price: 5_000_000,
                observed_at: "2026-11-02T07:00:00Z".parse().unwrap(),
                fetched_at: "2026-11-02T07:01:00Z".parse().unwrap(),
                previous_close_only: false,
            },
            jiff::Timestamp::now(),
        )
        .unwrap();
        binding
    }

    /// Exact persisted rows catch accidental audit generation, ID changes and body rewriting.
    fn finance_rows(c: &Connection) -> Vec<(&'static str, Vec<Vec<rusqlite::types::Value>>)> {
        navi_finance::repository::TABLES
            .iter()
            .map(|&(table, columns)| {
                let mut q = c
                    .prepare(&format!("SELECT {columns} FROM {table} ORDER BY {columns}"))
                    .unwrap();
                let width = q.column_count();
                let rows = q
                    .query_map([], |r| (0..width).map(|i| r.get(i)).collect())
                    .unwrap()
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap();
                (table, rows)
            })
            .collect()
    }

    #[test]
    fn schema14_price_baselines_migrate_once_and_history_restores_exactly() {
        use navi_finance::{history, valuation};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy14.sqlite");
        let mut old = navi_storage::open(&path, &MIGRATIONS[..14]).unwrap();
        let binding = seed_legacy_prices(&old);
        migrate(&mut old).unwrap();
        let baseline = history::audit(&old).unwrap();
        assert_eq!(baseline.len(), 3);
        for kind in ["manual_quote", "fx_rate", "market_quote"] {
            let row = baseline.iter().find(|r| r.kind == kind).unwrap();
            let body: serde_json::Value = serde_json::from_str(&row.body).unwrap();
            assert_eq!(body["baseline"], true);
        }
        let after_migration = finance_rows(&old);
        migrate(&mut old).unwrap();
        assert_eq!(finance_rows(&old), after_migration);
        let now = jiff::Timestamp::now();
        let mut bar = history::DailyBar {
            market: binding.market.clone(),
            symbol: "510300.SH".into(),
            currency: binding.currency.clone(),
            provider: "tencent_raw".into(),
            day: jiff::civil::date(2026, 11, 3),
            open: 4_900_000,
            high: 5_200_000,
            low: 4_800_000,
            close: 5_100_000,
            volume: Some(12345),
            fetched_at: "2026-11-04T01:00:00Z".parse().unwrap(),
        };
        history::save_bars(&old, &binding, &[bar.clone()], now).unwrap();
        bar.close = 5_200_000;
        bar.fetched_at = "2026-11-05T01:00:00Z".parse().unwrap();
        history::save_bars(&old, &binding, &[bar], now).unwrap();
        let today = now.to_zoned_datetime(jiff::tz::TimeZone::UTC).date();
        valuation::record_current(&old, today, now).unwrap();
        let expected = finance_rows(&old);
        let source = dir.path().join("snapshot16.sqlite");
        std::fs::write(
            &source,
            navi_storage::snapshot(&old, &dir.path().join("copy.sqlite")).unwrap(),
        )
        .unwrap();
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        navi_finance::repository::save(&current, &spending("replaced", 3150)).unwrap();
        restore_file(&current, &source).unwrap();
        assert_eq!(finance_rows(&current), expected);
        // Corrupt each immutable record family independently. Failed restore keeps every
        // existing ledger, price revision and observation unchanged.
        for (i, sql) in [
            "UPDATE finance_price_audit SET item_key='wrong' WHERE kind='manual_quote'",
            "UPDATE finance_daily_bars SET received_at='2020-01-01T00:00:00Z'",
            "UPDATE finance_valuation_snapshots SET body=json_set(body,'$.net',123)",
        ]
        .into_iter()
        .enumerate()
        {
            let corrupt = dir.path().join(format!("corrupt-{i}.sqlite"));
            std::fs::copy(&source, &corrupt).unwrap();
            let bad = Connection::open(&corrupt).unwrap();
            bad.execute_batch(sql).unwrap();
            drop(bad);
            assert_eq!(
                restore_file(&current, &corrupt),
                Err(RestoreError::Unreadable)
            );
            assert_eq!(finance_rows(&current), expected);
        }
    }

    #[test]
    fn snapshots_empty_public_caches_and_keep_the_records() {
        // Leave a full day before now: the fixture fetches the bar at 01:00
        // on the following day, which must not be in the future before 01:00 UTC.
        // Quotes and bars only make sense on trading days.
        let mut day = jiff::Timestamp::now()
            .to_zoned_datetime(jiff::tz::TimeZone::UTC)
            .date()
            .checked_sub(jiff::Span::new().days(2))
            .unwrap();
        while matches!(
            day.weekday(),
            jiff::civil::Weekday::Saturday | jiff::civil::Weekday::Sunday
        ) {
            day = day.checked_sub(jiff::Span::new().days(1)).unwrap();
        }
        let connection = navi_storage::memory(MIGRATIONS).unwrap();
        connection
            .execute(
                "INSERT INTO finance_accounts (name) VALUES ('资产:现金'),('资产:持仓·sec1')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO finance_securities (id,name,name_key,account) VALUES ('sec1','ETF','etf','资产:持仓·sec1')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO finance_quotes (security,day,price) VALUES ('sec1', ?1, 4500000)",
                [day.to_string()],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO finance_security_bindings (security,market,symbol,currency) VALUES ('sec1','cn_a','510300','CNY')",
                [],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO finance_market_quotes (security,symbol,currency,provider,price,observed_at,fetched_at,previous_close_only,day)
                 VALUES ('sec1','510300.SH','CNY','tencent',5000000,?1,?1,0,?2)",
                rusqlite::params![format!("{day}T07:00:00Z"), day.to_string()],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO finance_daily_bars (market,symbol,currency,provider,day,open,high,low,close,volume,fetched_at,received_at)
                 VALUES ('cn_a','510300.SH','CNY','tencent_raw',?1,4900000,5200000,4800000,5100000,12345,?2,?2)",
                rusqlite::params![
                    day.to_string(),
                    format!(
                        "{}T01:00:00Z",
                        day.checked_add(jiff::Span::new().days(1)).unwrap()
                    )
                ],
            )
            .unwrap();
        match navi_finance::repository::validate(&connection) {
            Ok(()) => {}
            Err(error) => panic!("seed is invalid: {error}"),
        }
        let catalog =
            include_str!("../../../../tool/asset_catalog/tests/fixtures/catalog-sample.ndjson");
        navi_finance::catalog::install(&connection, catalog).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("copy.sqlite");
        snapshot_file(&connection, &path).unwrap();
        let copy = Connection::open(&path).unwrap();
        let count = |table: &str| -> i64 {
            copy.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
        };
        assert_eq!(
            count("finance_market_quotes"),
            0,
            "market quotes are caches"
        );
        assert_eq!(count("finance_daily_bars"), 0, "daily bars are caches");
        assert_eq!(count("securities_catalog"), 0, "the catalog is a cache");
        assert_eq!(
            count("finance_security_bindings"),
            1,
            "owner-selected bindings are records"
        );
        assert_eq!(count("finance_quotes"), 1, "manual prices are records");
        drop(copy);
        restore_file(&connection, &path).unwrap();
        let installed = navi_finance::catalog::current(&connection)
            .unwrap()
            .unwrap();
        assert_eq!(installed.header.count, 45);
    }

    #[test]
    fn measurement_migration_retires_unowned_reviews_but_preserves_exact_saved_history() {
        let mut c = navi_storage::memory(&MIGRATIONS[..61]).unwrap();
        let day = "2026-11-18";
        let id = "1".repeat(32);
        let token = "2".repeat(32);
        let measurement: serde_json::Value = serde_json::from_str(
            r#"{"weight_grams":58050,"resistance_ohm":517.0,"raw_impedances":[517.0,472.0],"metrics":{"body_fat_percent":11.8,"muscle_percent":83.7,"water_percent":61.7,"resistance_ohm":517.0,"model":"segal_3a_male_lt20"},"profile":{"height_cm":170,"age_years":23,"sex":"male"},"algorithm_version":"afu_wl_scale27_bia_v1"}"#
        ).unwrap();
        let metrics = measurement["metrics"].to_string();
        let historic = serde_json::json!({"preview": {
            "session_id":id, "token":token, "day":day, "measured_at_ms":1,
            "device":{"id":"old-device","name":"Old device"},
            "measurement":measurement, "existing_kg":null
        },"confirmed_at_ms":2})
        .to_string();
        c.execute("INSERT INTO weights VALUES(?1,58.1,1)", [day])
            .unwrap();
        c.execute(
            "INSERT INTO body_metrics VALUES(?1,?2,1)",
            rusqlite::params![day, metrics],
        )
        .unwrap();
        c.execute(
            "INSERT INTO scale_measurements VALUES(?1,?2,?3)",
            rusqlite::params![day, id, historic],
        )
        .unwrap();
        c.execute(
            "INSERT INTO scale_drafts VALUES('old-review',?1)",
            [serde_json::json!({"preview":{"session_id":"old-review"},"revision":0}).to_string()],
        )
        .unwrap();

        migrate(&mut c).unwrap();
        assert_eq!(
            c.query_row("SELECT count(*) FROM scale_drafts", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            c.query_row(
                "SELECT body FROM scale_measurements WHERE day=?1",
                [day],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            historic
        );
        assert!(super::super::measurements::validate_saved(&c).is_ok());
    }

    #[test]
    fn scale_backup_excludes_reviews_restores_provenance_and_rejects_tampering() {
        use navi_health::{
            bodycomp::Sex,
            measurement::{Measurement, UserProfile},
        };
        let c = navi_storage::memory(MIGRATIONS).unwrap();
        let measurement = Measurement::from_evidence(
            58_050,
            Some(517.0),
            &UserProfile {
                height_cm: 170,
                age_years: 23,
                sex: Sex::Male,
            },
            navi_health::bodycomp::Algorithm::Segal,
        )
        .unwrap();
        let preview = super::super::measurements::Preview {
            source: super::super::measurements::Source::default(),
            session_id: "1".repeat(32),
            token: "2".repeat(32),
            day: "2026-11-18".parse().unwrap(),
            measured_at_ms: 1,
            device: super::super::measurements::Device {
                id: "device".into(),
                name: "AFU-WL".into(),
            },
            measurement,
            existing_kg: None,
        };
        c.execute("INSERT INTO weights VALUES('2026-11-18',58.1,1)", [])
            .unwrap();
        let body = serde_json::to_string(preview.measurement.metrics.as_ref().unwrap()).unwrap();
        c.execute(
            "INSERT INTO body_metrics VALUES('2026-11-18',?1,1)",
            [&body],
        )
        .unwrap();
        let body = serde_json::json!({"preview":preview,"confirmed_at_ms":2}).to_string();
        c.execute(
            "INSERT INTO scale_measurements VALUES('2026-11-18',?1,?2)",
            rusqlite::params![preview.session_id, body],
        )
        .unwrap();
        c.execute(
            "INSERT INTO scale_drafts VALUES('private-review','private-token')",
            [],
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scale.sqlite");
        snapshot_file(&c, &path).unwrap();
        let copy = Connection::open(&path).unwrap();
        assert_eq!(
            copy.query_row("SELECT count(*) FROM scale_drafts", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            copy.query_row("SELECT count(*) FROM weight_revisions", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            c.query_row("SELECT count(*) FROM scale_drafts", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1,
            "snapshot leaves current review untouched"
        );
        assert!(validate_restored(&copy).is_ok());
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        current
            .execute(
                "INSERT INTO scale_drafts VALUES('current-review','current-token')",
                [],
            )
            .unwrap();
        restore_file(&current, &path).unwrap();
        assert_eq!(
            current
                .query_row("SELECT count(*) FROM scale_measurements", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            current
                .query_row("SELECT count(*) FROM scale_drafts", [], |r| r
                    .get::<_, i64>(0))
                .unwrap(),
            0,
            "restore invalidates old reviews atomically"
        );
        copy.execute("UPDATE weights SET kg=80.0", []).unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(
            current
                .query_row("SELECT kg FROM weights", [], |r| r.get::<_, f64>(0))
                .unwrap(),
            58.1
        );
    }

    #[test]
    fn migrations_run_once_and_record_the_version() {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection).unwrap();
        migrate(&mut connection).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version as usize, MIGRATIONS.len());
        connection
            .execute(
                "INSERT INTO meals (id, day, logged_at_ms, body) VALUES ('a', '2026-11-13', 1, '{}')",
                [],
            )
            .unwrap();
    }

    #[test]
    fn wearable_source_migration_preserves_history_and_retires_vendor_authority() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy.sqlite");
        let mut legacy = navi_storage::open(&path, &MIGRATIONS[..60]).unwrap();
        let body = r#"{"day":"2026-11-13","sleep_seconds":26000,"steps":8400}"#;
        legacy
            .execute("INSERT INTO garmin_days VALUES('2026-11-13',?1,42)", [body])
            .unwrap();
        legacy
            .execute_batch(
                "INSERT INTO ext_packages VALUES('garmin-health','retired package');
                 INSERT INTO ext_state VALUES('garmin-health',1);
                 INSERT INTO ext_grants VALUES('garmin-health','manage-garmin',1);
                 INSERT INTO ext_storage VALUES('garmin-health','{\"kept\":true}');",
            )
            .unwrap();
        let check = |connection: &Connection| {
            let row: (String, String, i64) = connection
                .query_row(
                    "SELECT source,body,fetched_at_ms FROM wearable_days",
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .unwrap();
            assert_eq!(row, ("garmin-health".into(), body.into(), 42));
            assert!(
                connection
                    .query_row(
                        "SELECT body IS NULL FROM ext_packages WHERE ext='garmin-health'",
                        [],
                        |row| row.get::<_, bool>(0)
                    )
                    .unwrap()
            );
            assert_eq!(
                connection
                    .query_row(
                        "SELECT enabled FROM ext_state WHERE ext='garmin-health'",
                        [],
                        |row| row.get::<_, i64>(0)
                    )
                    .unwrap(),
                0
            );
            assert_eq!(
                connection
                    .query_row(
                        "SELECT count(*) FROM ext_grants WHERE ext='garmin-health'",
                        [],
                        |row| row.get::<_, i64>(0)
                    )
                    .unwrap(),
                0
            );
            assert_eq!(
                connection
                    .query_row(
                        "SELECT body FROM ext_storage WHERE ext='garmin-health'",
                        [],
                        |row| row.get::<_, String>(0)
                    )
                    .unwrap(),
                r#"{"kept":true}"#
            );
        };
        let target = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&target, &path).unwrap();
        check(&target);
        migrate(&mut legacy).unwrap();
        check(&legacy);
        legacy
            .execute(
                "INSERT INTO wearable_days VALUES('second-source','2026-11-13',?1,43)",
                [body],
            )
            .unwrap();
        assert_eq!(
            legacy
                .query_row(
                    "SELECT count(*) FROM wearable_days WHERE day='2026-11-13'",
                    [],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            2
        );
    }

    #[test]
    fn a_file_database_keeps_rows_across_opens() {
        let dir = tempfile::tempdir().unwrap();
        open_file(dir.path())
            .unwrap()
            .execute(
                "INSERT INTO meals (id, day, logged_at_ms, body) VALUES ('a', '2026-11-13', 1, '{}')",
                [],
            )
            .unwrap();
        let count: i64 = open_file(dir.path())
            .unwrap()
            .query_row("SELECT COUNT(*) FROM meals", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn a_restore_checks_favorites_too() {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection).unwrap();
        let food = r#"{"id":1,"name":"Oats","grams":50.0,"per_100g":{"kcal":380.0,"protein":13.0,"carbs":67.0,"fat":7.0},"source":{"kind":"manual"}}"#;
        let body = format!(r#"{{"id":"f1","foods":[{food}],"saved_at_ms":1,"used_at_ms":1}}"#);
        connection
            .execute(
                "INSERT INTO saved_meals (id, saved_at_ms, used_at_ms, body) VALUES ('f1', 1, 1, ?1)",
                [&body],
            )
            .unwrap();
        assert_eq!(validate_restored(&connection), Ok(()));
        connection
            .execute(
                "UPDATE saved_meals SET body = '{\"id\":\"f1\",\"foods\":[],\"saved_at_ms\":1,\"used_at_ms\":1}'",
                [],
            )
            .unwrap();
        assert!(
            validate_restored(&connection).is_err(),
            "a favorite without foods"
        );
    }
    fn seed_conversation_capture(connection: &Connection) {
        use super::super::assistant_store as store;
        use crate::domain::capture::{Draft, Status, Turn};
        let mut chat = assistant_session("unified");
        chat.composer = "Continue this meal".into();
        chat.attachments = vec!["unsent.jpg".into()];
        chat.editing_capture = Some("review-1".into());
        chat.messages[0].capture_id = Some("review-1".into());
        chat.messages[0].images = vec!["meal.jpg".into()];
        chat.messages[0].request_images = vec!["meal.jpg".into(), "carried.jpg".into()];
        store::create_session(connection, &chat).unwrap();
        let draft = Draft {
            id: "review-1".into(),
            created_at_ms: 1,
            input: "Lunch".into(),
            correction: "A little less rice".into(),
            photo: None,
            attachments: vec!["unsent.jpg".into()],
            answers: Vec::new(),
            records: vec![crate::domain::capture::Record::Weight {
                day: "2026-11-28".parse().unwrap(),
                kg: 65.0,
            }],
            evidence: Vec::new(),
            question: String::new(),
            transcript: vec![Turn::Owner {
                text: "Lunch".into(),
                photo: false,
                images: vec!["meal.jpg".into()],
            }],
            status: Status::Analyzing,
            model: "fixture".into(),
            extension_origin: None,
            legacy_meal: None,
        };
        connection
            .execute(
                "INSERT INTO capture_drafts VALUES(?1,?2,?3)",
                rusqlite::params![
                    draft.id,
                    draft.created_at_ms,
                    serde_json::to_string(&draft).unwrap()
                ],
            )
            .unwrap();
    }

    #[test]
    fn unified_backup_keeps_linked_reviews_and_remaps_every_image_reference() {
        use super::super::assistant_store as store;
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        seed_conversation_capture(&source);
        // Old unlinked transient data stays private even when malformed.
        source
            .execute(
                "INSERT INTO capture_drafts VALUES('private',1,'not-json')",
                [],
            )
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("unified.sqlite");
        snapshot_file(&source, &path).unwrap();
        let copy = Connection::open(&path).unwrap();
        assert_eq!(
            copy.query_row("SELECT count(*) FROM capture_drafts", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            source
                .query_row("SELECT count(*) FROM capture_drafts", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            2
        );
        assert_eq!(
            store::photo_names(&copy).unwrap(),
            ["meal.jpg".into(), "unsent.jpg".into(), "carried.jpg".into()]
                .into_iter()
                .collect()
        );
        drop(copy);
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        current
            .execute("INSERT INTO capture_drafts VALUES('replaced',1,'{}')", [])
            .unwrap();
        restore_file_with_photos(
            &current,
            &path,
            &[
                ("meal.jpg".into(), "restored-meal.jpg".into()),
                ("carried.jpg".into(), "restored-carried.jpg".into()),
                ("unsent.jpg".into(), "unsent.jpg".into()),
            ]
            .into_iter()
            .collect(),
        )
        .unwrap();
        let chat = store::session(&current, "unified").unwrap().unwrap();
        assert_eq!(chat.status, store::Status::Interrupted);
        assert_eq!(chat.composer, "Continue this meal");
        assert_eq!(chat.messages[0].images, ["restored-meal.jpg"]);
        assert_eq!(
            chat.messages[0].request_images,
            ["restored-meal.jpg", "restored-carried.jpg"]
        );
        assert_eq!(chat.attachments, ["unsent.jpg"]);
        let draft: crate::domain::capture::Draft = serde_json::from_str(
            &current
                .query_row("SELECT body FROM capture_drafts", [], |row| {
                    row.get::<_, String>(0)
                })
                .unwrap(),
        )
        .unwrap();
        assert_eq!(draft.status, crate::domain::capture::Status::Editing);
        assert_eq!(draft.sent_images(), ["restored-meal.jpg"]);
        assert_eq!(draft.attachments, ["unsent.jpg"]);
        store::validate_conversation_drafts(&current).unwrap();
        assert_eq!(
            current
                .query_row("SELECT count(*) FROM weights", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            0,
            "restored drafts never write business records"
        );
    }

    #[test]
    fn missing_conversation_photos_never_reuse_unrelated_local_names() {
        use super::super::assistant_store as store;
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        seed_conversation_capture(&source);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("missing-photos.sqlite");
        snapshot_file(&source, &path).unwrap();
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        restore_file(&current, &path).unwrap();
        let chat = store::session(&current, "unified").unwrap().unwrap();
        assert!(chat.messages[0].images[0].starts_with("unavailable-"));
        assert!(chat.attachments[0].starts_with("unavailable-"));
        assert_ne!(chat.messages[0].images, chat.attachments);
        assert!(
            chat.messages[0]
                .request_images
                .iter()
                .all(|name| name.starts_with("unavailable-"))
        );
        assert_eq!(
            chat.messages[0].request_images[0],
            chat.messages[0].images[0]
        );
        assert_eq!(
            store::photo_names(&current).unwrap().len(),
            3,
            "shared references keep one remapping per absent image"
        );
        store::validate_conversation_drafts(&current).unwrap();
    }

    #[test]
    fn malformed_or_missing_linked_review_refuses_restore_before_replacing_data() {
        use super::super::assistant_store as store;
        let source = navi_storage::memory(MIGRATIONS).unwrap();
        seed_conversation_capture(&source);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("invalid-review.sqlite");
        snapshot_file(&source, &path).unwrap();
        let corrupt = Connection::open(&path).unwrap();
        corrupt.execute("UPDATE capture_drafts SET body=json_set(body,'$.attachments',json('[\"../secret.jpg\"]'))", []).unwrap();
        let current = navi_storage::memory(MIGRATIONS).unwrap();
        store::create_session(&current, &assistant_session("keep-me")).unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(store::sessions(&current).unwrap()[0].id, "keep-me");
        corrupt.execute("DELETE FROM capture_drafts", []).unwrap();
        assert_eq!(restore_file(&current, &path), Err(RestoreError::Unreadable));
        assert_eq!(store::sessions(&current).unwrap()[0].id, "keep-me");
    }
}
