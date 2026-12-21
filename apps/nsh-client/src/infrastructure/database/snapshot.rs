use super::*;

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
            snapshot_photo_names(&copy).map_err(|_| SnapshotError::Invalid)?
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

pub(super) fn snapshot_photo_names(copy: &Connection) -> Result<HashSet<String>, String> {
    let mut names = crate::features::assistant::persistence::photo_names(copy)?;
    names.extend(crate::features::records::attachments::names(copy)?);
    names
        .extend(navi_finance::import::receipts::ocr::photo_names(copy).map_err(|e| e.to_string())?);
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
    for table in PUBLIC_CACHES.iter().chain(PRIVATE_TABLES) {
        copy.execute(&format!("DELETE FROM {table}"), [])
            .map_err(|_| SnapshotError::Storage)?;
    }
    crate::features::assistant::persistence::prune_unlinked_drafts(&copy)
        .map_err(|_| SnapshotError::Invalid)?;
    {
        let tx = copy
            .unchecked_transaction()
            .map_err(|_| SnapshotError::Storage)?;
        crate::extension_host::registry::registry_snapshot::read_installed(&tx, drop)
            .map_err(|_| SnapshotError::Invalid)?;
        tx.commit().map_err(|_| SnapshotError::Storage)?;
    }
    crate::features::settings::preferences::prepare_export(&copy)
        .map_err(|_| SnapshotError::Invalid)?;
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
    validate_restored(&copy).map_err(|_| SnapshotError::Invalid)?;
    Ok(copy)
}
