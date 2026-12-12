use super::*;
/// Health-only backups (schema 1–6) replace Health records and preserve the
/// current ledger. Backups from schema 7 onward replace both domains. The
/// whole replacement is atomic and validated before touching current rows.
pub(crate) struct PreparedRestore {
    source: Scratch,
    tables: Vec<(&'static str, &'static str)>,
}

pub(crate) async fn prepare_replace(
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

pub(crate) fn replace_prepared(prepared: PreparedRestore) -> Result<(), RestoreError> {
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

pub(super) fn contents_of(c: &Connection) -> rusqlite::Result<Contents> {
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

pub(super) fn inspect_on(
    current: &Connection,
    dir: &Path,
    file: &[u8],
) -> Result<Contents, RestoreError> {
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
pub(super) fn restore_file(connection: &Connection, path: &Path) -> Result<(), RestoreError> {
    restore_file_with_photos(connection, path, &Default::default())
}

pub(super) fn restore_file_with_photos(
    connection: &Connection,
    path: &Path,
    photos: &std::collections::HashMap<String, String>,
) -> Result<(), RestoreError> {
    let tables = prepare_source(connection, path, photos)?;
    replace_tables(connection, path, &tables)
}

pub(super) fn prepare_source(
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
        crate::features::assistant::persistence::discard_incompatible_extension_proposals(
            &restored,
        )
        .map_err(|_| RestoreError::Unreadable)?;
    }
    crate::features::assistant::persistence::prune_unlinked_drafts(&restored)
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
    crate::features::assistant::persistence::recover(&restored)
        .map_err(|_| RestoreError::Unreadable)?;
    drop(restored);
    let mut tables = HEALTH_TABLES.to_vec();
    tables.push(("scale_drafts", "session_id, body"));
    if version >= 7 {
        tables.extend_from_slice(navi_finance::repository::TABLES);
    }
    // Backups made before the assistant existed preserve today's conversations
    // and memories, like old health-only backups preserve the current ledger.
    if version >= 22 {
        tables.extend_from_slice(crate::features::assistant::persistence::TABLES);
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

pub(super) fn replace_tables(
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
