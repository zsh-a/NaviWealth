//! The app's SQLite database, `naviwealth.sqlite` in its data directory.
//! The file sits in the app's private storage, which Android encrypts at
//! rest; the database itself is not encrypted (Personal Local Scope). Hosts that keep
//! no files for the app (headless tests without a data directory) get an
//! in-memory database instead.
//!
//! Schema changes are appended to [`MIGRATIONS`]; `PRAGMA user_version`
//! records how many have run, and each runs in its own transaction.

use std::{
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
    rc::Rc,
};

use nsh_core::prelude::*;
use rusqlite::Connection;

const FILE: &str = "naviwealth.sqlite";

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
    // 3: Garmin daily summaries, one JSON body per day (`navi_health::garmin`).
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
    // 5: recognition drafts (`domain::pending`); not in backups.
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
];

#[derive(Clone, Default)]
struct Db(Option<Rc<Connection>>);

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

/// Opens the database once per app; the root calls it before loading.
pub fn open() -> Result<(), String> {
    if db().with_untracked(|db| db.0.is_some()) {
        return Ok(());
    }
    let connection = match data_dir() {
        Some(dir) => {
            sweep_scratch(&dir);
            open_file(&dir)
        }
        None => navi_storage::memory(MIGRATIONS),
    }
    .map_err(|error| {
        log::error!("db: cannot open {FILE}: {error}");
        error.to_string()
    })?;
    db().set(Db(Some(Rc::new(connection))));
    Ok(())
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
    ("garmin_days", "day, body, fetched_at_ms"),
    ("saved_meals", "id, saved_at_ms, used_at_ms, body"),
    ("review_notes", "day, text, updated_at_ms"),
    ("body_metrics", "day, body, fetched_at_ms"),
    ("scale_measurements", "day, session_id, body"),
];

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

fn scratch(name: &str) -> io::Result<Scratch> {
    let dir = data_dir().unwrap_or_else(|| std::env::temp_dir().join("naviwealth-backup"));
    Scratch::new(&dir, name)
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
pub fn snapshot() -> Result<Vec<u8>, String> {
    let temp = scratch("snapshot").map_err(|error| error.to_string())?;
    with(|c| snapshot_file(c, &temp.path)).ok_or("the database is not open")?
}

fn snapshot_file(connection: &Connection, path: &Path) -> Result<Vec<u8>, String> {
    navi_storage::snapshot(connection, path).map_err(|error| error.to_string())?;
    let copy = Connection::open(path).map_err(|error| error.to_string())?;
    for table in PUBLIC_CACHES.iter().chain(PRIVATE_TABLES) {
        copy.execute(&format!("DELETE FROM {table}"), [])
            .map_err(|error| error.to_string())?;
    }
    super::assistant_store::prune_unlinked_drafts(&copy)?;
    super::assistant_store::validate_conversation_drafts(&copy)?;
    copy.execute("VACUUM", [])
        .map_err(|error| error.to_string())?;
    drop(copy);
    std::fs::read(path).map_err(|error| error.to_string())
}

/// Health-only backups (schema 1–6) replace Health records and preserve the
/// current ledger. Backups from schema 7 onward replace both domains. The
/// whole replacement is atomic and validated before touching current rows.
pub fn replace_with(
    file: &[u8],
    photos: &std::collections::HashMap<String, String>,
) -> Result<(), RestoreError> {
    let temp = scratch("restore").map_err(|_| RestoreError::Storage)?;
    fs::write(&temp.path, file).map_err(|_| RestoreError::Storage)?;
    with(|c| restore_file_with_photos(c, &temp.path, photos)).unwrap_or(Err(RestoreError::Storage))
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
    Ok(Contents {
        accounts: count("finance_accounts")?,
        transactions: count("finance_transactions")?,
        meals: count("meals")?,
        weights: count("weights")?,
        conversations: count("assistant_sessions")?,
    })
}

/// What the device holds now.
pub fn current_contents() -> Option<Contents> {
    with(|c| contents_of(c).ok()).flatten()
}

/// A dry run of a restore: the backup database is checked, migrated and validated on a scratch
/// copy exactly as a restore would, and its contents counted. Nothing on the device changes.
pub fn inspect(file: &[u8]) -> Result<Contents, RestoreError> {
    let temp = scratch("restore").map_err(|_| RestoreError::Storage)?;
    fs::write(&temp.path, file).map_err(|_| RestoreError::Storage)?;
    let mut restored = Connection::open(&temp.path).map_err(|_| RestoreError::Unreadable)?;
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
    validate_restored(&restored).map_err(|_| RestoreError::Unreadable)?;
    contents_of(&restored).map_err(|_| RestoreError::Unreadable)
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
    super::assistant_store::prune_unlinked_drafts(&restored)
        .map_err(|_| RestoreError::Unreadable)?;
    validate_restored(&restored).map_err(|_| RestoreError::Unreadable)?;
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
    navi_storage::replace_tables(connection, path, &tables).map_err(|error| {
        log::error!("db: restore failed: {error}");
        match error {
            navi_storage::Error::Sql(rusqlite::Error::SqliteFailure(error, _))
                if error.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                RestoreError::Unreadable
            }
            _ => RestoreError::Storage,
        }
    })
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
fn validate_restored(connection: &Connection) -> Result<(), String> {
    use crate::domain::weight::valid_kg;
    for (table, columns) in HEALTH_TABLES
        .iter()
        .chain(navi_finance::repository::TABLES)
        .chain(super::assistant_store::TABLES)
        .chain(&[("capture_drafts", "id, created_at_ms, body")])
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
            connection.prepare("SELECT day, body, fetched_at_ms FROM garmin_days")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (day, body, _) = row?;
            let value: navi_health::garmin::GarminDay =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            if day.parse::<crate::domain::meal::Day>().is_err() || value.day != day {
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
    super::scale::validate_saved(connection)?;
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
                    text: "Prefers vegetarian meals".into(),
                },
            }],
            action_outcomes: Vec::new(),
            ..Session::default()
        }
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
            id: "memory-1".into(),
            text: "Vegetarian".into(),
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
            source
                .execute(
                    "UPDATE assistant_sessions SET body=?1",
                    [invalid.to_string()],
                )
                .unwrap();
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
        assistant::create_session(&source, &assistant_session("bad-chat")).unwrap();
        source.execute("UPDATE assistant_sessions SET body=json_set(body, '$.pending[0].kind', json(?1))", [
            r#"{"kind":"records","proposal":{"text":"Weight","records":[{"kind":"weight","day":"2026-11-27","weight_kg":-1}]}}"#
        ]).unwrap();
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
        assistant::create_session(&destination, &chat).unwrap();
        let memory = assistant::Memory {
            id: "kept-memory".into(),
            text: "Vegetarian".into(),
            source_session: None,
            updated_at_ms: 3,
        };
        assistant::save_memory(&destination, &memory).unwrap();
        restore_file(&destination, &path).unwrap();
        assert_eq!(assistant::sessions(&destination).unwrap(), [chat]);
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
        source
            .execute(
                "UPDATE assistant_sessions SET body=json_set(body,'$.pending[0].kind.text','')",
                [],
            )
            .unwrap();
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
        source
            .execute(
                "UPDATE assistant_sessions SET body=json_set(body,'$.pending[0].kind.text','Vegetarian','$.history[0].kind','invalid-message')",
                [],
            )
            .unwrap();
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
        let import = navi_finance::import::store::create(
            &backup,
            "card.txt",
            "招商银行信用卡对账单 2026年07月\n交易明细\n07/02 07/03 晚餐 68.00 1234 68.00\n"
                .as_bytes(),
        )
        .unwrap();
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
    fn scale_backup_excludes_reviews_restores_provenance_and_rejects_tampering() {
        use navi_health::{
            bodycomp::Sex,
            scale::{Session, UserProfile},
        };
        let c = navi_storage::memory(MIGRATIONS).unwrap();
        let mut session = Session::new(UserProfile {
            height_cm: 170,
            age_years: 23,
            sex: Sex::Male,
        })
        .unwrap();
        let packet = |s: &str| -> Vec<u8> {
            (0..s.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                .collect()
        };
        session
            .feed(&packet("AC298068E2C2020005400000000000000029D511"))
            .unwrap();
        let measurement = session
            .feed(&packet("AC290200020501D8018068E2C20000000029D60E"))
            .unwrap()
            .unwrap();
        let preview = super::super::scale::Preview {
            session_id: "1".repeat(32),
            token: "2".repeat(32),
            day: "2026-11-18".parse().unwrap(),
            measured_at_ms: 1,
            device: super::super::scale::Device {
                id: "device".into(),
                name: "AFU-WL".into(),
            },
            measurement,
            existing_kg: None,
        };
        c.execute("INSERT INTO weights VALUES('2026-11-18',58.1,1)", [])
            .unwrap();
        let body = serde_json::to_string(preview.measurement.metrics.as_ref().unwrap()).unwrap();
        c.execute("INSERT INTO body_metrics VALUES('2026-11-18',?1,1)", [body])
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
