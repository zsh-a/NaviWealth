//! The app's SQLite database, `naviwealth-v1.sqlite` in its data directory.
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

const FILE: &str = "naviwealth-v1.sqlite";
pub(crate) fn disk_size(root: &Path) -> io::Result<u64> {
    let mut bytes = 0;
    for suffix in ["", "-wal", "-shm"] {
        let path = root.join(format!("{FILE}{suffix}"));
        if path.try_exists()? {
            bytes += fs::metadata(path)?.len();
        }
    }
    Ok(bytes)
}

mod migrations;
use migrations::*;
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
    let diagnostic =
        crate::infrastructure::diagnostics::Operation::start("database", "database.initialize");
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

pub(crate) async fn read<T: Send + 'static>(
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
#[cfg(test)]
pub(crate) fn memory_for_tests() -> Connection {
    navi_storage::memory(MIGRATIONS).unwrap()
}

pub fn catalog_seed() -> Option<String> {
    std::fs::read_to_string(data_dir()?.join("catalog-seed.ndjson")).ok()
}

pub(crate) fn migrate(connection: &mut Connection) -> Result<(), navi_storage::Error> {
    navi_storage::migrate(connection, MIGRATIONS)
}

/// The schema version this app writes: how many migrations exist.
pub const SCHEMA: u32 = MIGRATIONS.len() as u32;

/// What a backup carries and a restore replaces: each table and its columns.
const HEALTH_TABLES: &[(&str, &str)] = &[
    ("meals", "id, day, logged_at_ms, body"),
    ("weights", "day, kg, logged_at_ms, occurrence"),
    ("wearable_days", "source, day, body, fetched_at_ms"),
    ("saved_meals", "id, saved_at_ms, used_at_ms, body"),
    ("review_notes", "day, text, updated_at_ms"),
    ("body_metrics", "day, body, fetched_at_ms"),
    ("scale_measurements", "day, session_id, body"),
    ("scale_drafts", "session_id, body"),
];

const EXTENSION_TABLES: &[(&str, &str)] = &[
    ("ext_grants", "ext, permission, granted"),
    ("ext_state", "ext, enabled"),
    ("ext_packages", "ext, body"),
    ("ext_storage", "ext, body"),
    ("ext_audit", "ext, at, event"),
    ("ext_pair_grants", "reader, provider, body, granted"),
    ("ext_private_data", "ext, body"),
    ("ext_events", "id, ext, body"),
    ("ext_event_kinds", "ext, id, body"),
    ("ext_dismissals", "ext, key, at"),
    ("ext_import_hook_batches", "ext, receipt, body"),
];

/// Validate the exact table set that will be replaced, in dependency order.
fn restore_tables() -> &'static [(&'static str, &'static str)] {
    static TABLES: std::sync::OnceLock<Vec<(&str, &str)>> = std::sync::OnceLock::new();
    TABLES.get_or_init(|| {
        [
            HEALTH_TABLES,
            navi_finance::repository::TABLES,
            crate::features::assistant::persistence::TABLES,
            &[
                ("watchlist", "security, rank"),
                ("investment_notes", "id, security, day, price, body"),
                (
                    "reminders",
                    "id, rule, state, resume_on, muted_on, matched, created_at_ms",
                ),
                ("reminder_events", "reminder, at, state, text"),
                ("meal_confirmation_history", "day"),
                ("dining_bills", "transaction_id, diners, delivery"),
                ("meal_payments", "meal_id, transaction_id"),
                ("app_preferences", "id, body"),
                ("capture_drafts", "id, created_at_ms, body"),
                ("device_auto_record", "enabled"),
                ("device_receipt_routes", "trace_id, transaction_id"),
            ],
            EXTENSION_TABLES,
            &[
                ("attachments", "id, storage_key, media_type"),
                (
                    "record_attachments",
                    "kind, record_id, position, attachment_id",
                ),
            ],
        ]
        .concat()
    })
}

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

const SAFETY_DIR: &str = "safety-v1";

fn sweep_scratch(dir: &Path) {
    use super::backup::{PARTIAL, STAGED_MEDIA, temporary};

    // An app process using this directory may already be backing up or restoring.
    let Ok(_lock) = scratch_lock(dir) else {
        return;
    };
    let safety = dir.join(SAFETY_DIR);
    for folder in [dir, &safety] {
        let Ok(entries) = fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if temporary(&name, PARTIAL) || (folder == dir && is_scratch_name(&name)) {
                let _ = fs::remove_file(entry.path());
            } else if folder == dir && temporary(&name, STAGED_MEDIA) {
                let _ = fs::remove_dir_all(entry.path());
            }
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

pub(crate) fn scratch_dir() -> PathBuf {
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
const PRIVATE_TABLES: &[&str] = &[
    "scale_drafts",
    "weight_revisions",
    "device_auto_record",
    "device_receipt_routes",
];

mod snapshot;
pub(crate) use snapshot::*;

mod restore;
pub(crate) use restore::*;
mod photos;
use photos::*;
mod extensions;
use extensions::*;
mod validation;
use validation::*;
/// Runs `f` on the open database; `None` before [`open`].
pub fn with<R>(f: impl FnOnce(&Connection) -> R) -> Option<R> {
    let connection = db().with_untracked(|db| db.0.clone())?;
    Some(f(&connection))
}

#[cfg(test)]
mod tests;
