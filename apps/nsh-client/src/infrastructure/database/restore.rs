use super::*;
use crate::app::stores::STORES;
use navi_storage::Replacement;
/// Which personal settings survive a restore.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum RestoreSettings {
    Keep,
    Import,
    ImportExceptWebDav,
}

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

/// A disposable replacement: what `contents` finds in the current database and
/// in the restored one, and what the backup itself brought.
pub(crate) struct Rehearsal<T> {
    pub file: Vec<u8>,
    pub before: T,
    pub after: T,
    pub missing: usize,
    pub settings: bool,
}

/// Dry run the actual replacement on a disposable SQLite copy of the current
/// database. This exercises migration, integrity, version, merges and destination
/// constraints without attaching or writing the incoming backup to live data.
pub(crate) async fn inspect<T: Send + 'static>(
    file: Vec<u8>,
    photos: std::collections::HashMap<String, String>,
    contents: fn(&Connection) -> Result<T, RestoreError>,
) -> Result<Rehearsal<T>, RestoreError> {
    let dir = scratch_dir();
    read_task(move |current| {
        let before = contents(current)?;
        let (after, (missing, settings)) = inspect_on(current, &dir, &file, &photos, contents)?;
        Ok(Rehearsal {
            file,
            before,
            after,
            missing,
            settings,
        })
    })
    .await
    .map_err(|_| RestoreError::Storage)?
}

fn inspect_on<T>(
    current: &Connection,
    dir: &Path,
    file: &[u8],
    photos: &std::collections::HashMap<String, String>,
    contents: fn(&Connection) -> Result<T, RestoreError>,
) -> Result<(T, (usize, bool)), RestoreError> {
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
    let impact = restore_file_with_photos(&destination, &source.path, photos)?;
    Ok((contents(&destination)?, impact))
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
    store::each(&restored, |store| store.trim).map_err(|_| RestoreError::Unreadable)?;
    store::validate(&restored).map_err(|_| RestoreError::Unreadable)?;
    let settings = restored
        .query_row("SELECT EXISTS(SELECT 1 FROM app_preferences)", [], |r| {
            r.get(0)
        })
        .map_err(|_| RestoreError::Unreadable)?;
    let missing = store::remap_photos(&restored, photos).map_err(|_| RestoreError::Unreadable)?;
    for store in STORES {
        // Clearing the source first lets the normal table replacement reset
        // this phone's grants, links and drafts in the same transaction.
        for spec in store.tables.iter().filter(|spec| spec.device_only()) {
            let table = spec.name;
            restored
                .execute(&format!("DELETE FROM {table}"), [])
                .map_err(|_| RestoreError::Unreadable)?;
        }
        (store.restore)(&restored, current, restore_settings)
            .map_err(|_| RestoreError::Unreadable)?;
    }
    Ok((missing, settings))
}

fn replace_tables(connection: &Connection, path: &Path) -> Result<Replacement, RestoreError> {
    navi_storage::replace_tables(connection, path, &store::tables()).map_err(|error| {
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
