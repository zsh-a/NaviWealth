use super::*;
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

pub(crate) async fn export_snapshot(
    include_photos: bool,
) -> Result<(Vec<u8>, HashSet<String>), String> {
    let dir = scratch_dir();
    read_task(move |c| {
        let temp = Scratch::new(&dir, "snapshot").map_err(|e| e.to_string())?;
        let copy = snapshot_copy(c, &temp.path, SnapshotKind::Export)?;
        let names = if include_photos {
            snapshot_photo_names(&copy)?
        } else {
            HashSet::new()
        };
        drop(copy);
        let bytes = std::fs::read(&temp.path).map_err(|e| e.to_string())?;
        Ok((bytes, names))
    })
    .await?
}

pub(super) fn snapshot_photo_names(copy: &Connection) -> Result<HashSet<String>, String> {
    let mut names = crate::features::assistant::persistence::photo_names(copy)?;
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

pub(super) fn snapshot_file(connection: &Connection, path: &Path) -> Result<Vec<u8>, String> {
    drop(snapshot_copy(connection, path, SnapshotKind::Safety)?);
    std::fs::read(path).map_err(|error| error.to_string())
}

pub(super) enum SnapshotKind {
    Safety,
    Export,
}

pub(super) fn snapshot_copy(
    connection: &Connection,
    path: &Path,
    kind: SnapshotKind,
) -> Result<Connection, String> {
    // Prepare the copy directly rather than first reading its entire file.
    connection
        .execute("VACUUM INTO ?1", [path.to_string_lossy()])
        .map_err(|error| error.to_string())?;
    let copy = Connection::open(path).map_err(|error| error.to_string())?;
    for table in PUBLIC_CACHES.iter().chain(PRIVATE_TABLES) {
        copy.execute(&format!("DELETE FROM {table}"), [])
            .map_err(|error| error.to_string())?;
    }
    crate::features::assistant::persistence::prune_unlinked_drafts(&copy)?;
    crate::features::assistant::persistence::validate_conversation_drafts(&copy)?;
    if matches!(kind, SnapshotKind::Export) {
        let tx = copy.unchecked_transaction().map_err(|e| e.to_string())?;
        crate::extension_host::registry::registry_snapshot::read_installed(&tx, drop)
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
    }
    copy.execute("VACUUM", [])
        .map_err(|error| error.to_string())?;
    Ok(copy)
}
