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

/// Normal exports must be accepted by the current package gate. The raw
/// pre-restore safety copy deliberately keeps even incompatible package bytes.
#[derive(Debug)]
pub(crate) enum SnapshotError {
    Storage,
    IncompatibleExtensions,
}

pub(crate) async fn export_snapshot(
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

pub(super) fn valid_package_bodies(connection: &Connection) -> rusqlite::Result<bool> {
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

pub(super) fn snapshot_file(connection: &Connection, path: &Path) -> Result<Vec<u8>, String> {
    drop(snapshot_copy(connection, path)?);
    std::fs::read(path).map_err(|error| error.to_string())
}

pub(super) fn snapshot_copy(connection: &Connection, path: &Path) -> Result<Connection, String> {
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
    copy.execute("VACUUM", [])
        .map_err(|error| error.to_string())?;
    Ok(copy)
}
