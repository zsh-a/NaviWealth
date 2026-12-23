use super::*;
use crate::app::stores::STORES;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SnapshotError {
    Storage,
    Invalid,
}

pub(crate) async fn export_snapshot(
    include_photos: bool,
) -> Result<(Vec<u8>, HashSet<String>), SnapshotError> {
    let dir = scratch_dir();
    read_task(move |c| {
        let temp = Scratch::new(&dir, "snapshot").map_err(|_| SnapshotError::Storage)?;
        let copy = snapshot_copy(c, &temp.path)?;
        let names = if include_photos {
            photo_names(&copy).map_err(|_| SnapshotError::Invalid)?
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

#[cfg(test)]
pub(super) fn snapshot_file(
    connection: &Connection,
    path: &Path,
) -> Result<Vec<u8>, SnapshotError> {
    drop(snapshot_copy(connection, path)?);
    std::fs::read(path).map_err(|_| SnapshotError::Storage)
}

pub(super) fn snapshot_copy(
    connection: &Connection,
    path: &Path,
) -> Result<Connection, SnapshotError> {
    // Prepare the copy directly rather than first reading its entire file.
    connection
        .execute("VACUUM INTO ?1", [path.to_string_lossy()])
        .map_err(|_| SnapshotError::Storage)?;
    let copy = Connection::open(path).map_err(|_| SnapshotError::Storage)?;
    let dropped = STORES
        .iter()
        .flat_map(|s| s.tables)
        .filter(|table| table.omit_from_export())
        .map(|table| table.name);
    for table in dropped {
        copy.execute(&format!("DELETE FROM {table}"), [])
            .map_err(|_| SnapshotError::Storage)?;
    }
    store::each(&copy, |store| store.trim).map_err(|_| SnapshotError::Invalid)?;
    store::each(&copy, |store| store.export).map_err(|_| SnapshotError::Invalid)?;
    copy.execute("VACUUM", [])
        .map_err(|_| SnapshotError::Storage)?;
    // Check the final portable copy, never the writer. Cache removal and
    // package repair must finish before checking references and domain rules.
    let ok: String = copy
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|_| SnapshotError::Storage)?;
    let orphan: bool = copy
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check)",
            [],
            |row| row.get(0),
        )
        .map_err(|_| SnapshotError::Storage)?;
    if ok != "ok" || orphan {
        return Err(SnapshotError::Invalid);
    }
    store::validate(&copy).map_err(|_| SnapshotError::Invalid)?;
    Ok(copy)
}
