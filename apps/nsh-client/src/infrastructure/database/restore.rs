use super::*;
use crate::features::settings::preferences::{self, RestoreSettings};
use navi_storage::Replacement;
/// Only a fully validated current-generation snapshot can replace the live tables.
pub(crate) struct PreparedRestore {
    source: Scratch,
}

pub(crate) async fn prepare_replace(
    file: Vec<u8>,
    photos: std::collections::HashMap<String, String>,
    restore_settings: RestoreSettings,
) -> Result<PreparedRestore, RestoreError> {
    let dir = scratch_dir();
    read_task(move |current| {
        let source = Scratch::new(&dir, "restore").map_err(|_| RestoreError::Storage)?;
        fs::write(&source.path, file).map_err(|_| RestoreError::Storage)?;
        prepare_source(&source.path, &photos, current, restore_settings)?;
        Ok(PreparedRestore { source })
    })
    .await
    .map_err(|_| RestoreError::Storage)?
}

pub(crate) fn replace_prepared(prepared: PreparedRestore) -> Result<Replacement, RestoreError> {
    with(|c| replace_tables(c, &prepared.source.path)).unwrap_or(Err(RestoreError::Storage))
}

/// What a database holds, for a restore's impact: counts the owner recognizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Contents {
    pub accounts: i64,
    pub transactions: i64,
    pub meals: i64,
    pub weights: i64,
    pub conversations: i64,
    pub events: i64,
    pub memories: i64,
    pub packages: i64,
    pub models: i64,
    pub settings: bool,
}

pub(super) fn contents_of(c: &Connection) -> Result<Contents, RestoreError> {
    // Income, expense and equity accounts are ledger categories, not money held or owed.
    let accounts = navi_finance::repository::accounts(c)
        .map_err(|_| RestoreError::Storage)?
        .iter()
        .filter(|account| account.kind().is_own())
        .count() as i64;
    let count = |table: &str| -> Result<i64, RestoreError> {
        c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .map_err(|_| RestoreError::Storage)
    };
    let conversations = c
        .query_row(
            "SELECT COUNT(DISTINCT thread_id) FROM assistant_thread_segments",
            [],
            |r| r.get(0),
        )
        .map_err(|_| RestoreError::Storage)?;
    let settings = preferences::read(c).map_err(|_| RestoreError::Unreadable)?;
    Ok(Contents {
        models: settings.as_ref().map_or(0, |s| s.model_count()),
        settings: settings.is_some(),
        accounts,
        transactions: count("finance_transactions")?,
        meals: count("meals")?,
        weights: count("weights")?,
        conversations,
        events: count("ext_events")?,
        memories: count("assistant_memories")?,
        packages: count("ext_packages")?,
    })
}

/// Dry run the actual replacement on a disposable SQLite copy of the current
/// database. This exercises migration, integrity, version, merges and destination
/// constraints without attaching or writing the incoming backup to live data.
pub async fn inspect(
    file: Vec<u8>,
    photos: std::collections::HashMap<String, String>,
) -> Result<(Vec<u8>, Contents, Contents, usize), RestoreError> {
    let dir = scratch_dir();
    read_task(move |current| {
        let before = contents_of(current)?;
        let (after, missing) = inspect_on(current, &dir, &file, &photos)?;
        Ok((file, before, after, missing))
    })
    .await
    .map_err(|_| RestoreError::Storage)?
}

fn inspect_on(
    current: &Connection,
    dir: &Path,
    file: &[u8],
    photos: &std::collections::HashMap<String, String>,
) -> Result<(Contents, usize), RestoreError> {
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
    let (missing, settings) = restore_file_with_photos(&destination, &source.path, photos)?;
    let mut after = contents_of(&destination)?;
    after.settings = settings;
    if !settings {
        after.models = 0;
    }
    Ok((after, missing))
}

/// Where the safety copy taken before a restore is kept: the app's private storage.
pub fn safety_dir() -> PathBuf {
    data_dir()
        .unwrap_or_else(|| std::env::temp_dir().join("naviwealth-backup"))
        .join(super::SAFETY_DIR)
}

#[cfg(test)]
pub(super) fn restore_file(connection: &Connection, path: &Path) -> Result<(), RestoreError> {
    restore_file_with_photos(connection, path, &Default::default()).map(drop)
}

pub(super) fn restore_file_with_photos(
    connection: &Connection,
    path: &Path,
    photos: &std::collections::HashMap<String, String>,
) -> Result<(usize, bool), RestoreError> {
    let impact = prepare_source(path, photos, connection, RestoreSettings::Import)?;
    if replace_tables(connection, path)? == Replacement::Reopen {
        return Err(RestoreError::Storage);
    }
    Ok(impact)
}

fn prepare_source(
    path: &Path,
    photos: &std::collections::HashMap<String, String>,
    current: &Connection,
    restore_settings: RestoreSettings,
) -> Result<(usize, bool), RestoreError> {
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
    crate::features::assistant::persistence::prune_unlinked_drafts(&restored)
        .map_err(|_| RestoreError::Unreadable)?;
    validate_restored(&restored).map_err(|_| RestoreError::Unreadable)?;
    let settings = preferences::prepare_restore(&restored, current, restore_settings)
        .map_err(|_| RestoreError::Unreadable)?;
    let missing = remap_photos(&restored, photos).map_err(|_| RestoreError::Unreadable)?;
    // The live grant is reset by the same transaction that replaces the ledger.
    restored
        .execute_batch("DELETE FROM device_auto_record; DELETE FROM device_receipt_routes;")
        .map_err(|_| RestoreError::Unreadable)?;
    // Scale review drafts are never imported. Clearing the source first lets the
    // normal table replacement invalidate current drafts in the same transaction.
    restored
        .execute("DELETE FROM scale_drafts", [])
        .map_err(|_| RestoreError::Unreadable)?;
    // A restored run is an interrupted conversation, never authorization to
    // execute tools. Keep this normalization in the source copy so replacement
    // remains atomic with all business records.
    crate::features::assistant::persistence::recover(&restored)
        .map_err(|_| RestoreError::Unreadable)?;
    Ok((missing, settings))
}

fn replace_tables(connection: &Connection, path: &Path) -> Result<Replacement, RestoreError> {
    navi_storage::replace_tables(connection, path, restore_tables()).map_err(|error| {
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
