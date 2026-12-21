use super::*;
/// Photo names are storage references, not meal identities. Repoint only the
/// validated source copy before its rows enter the destination transaction.
pub(super) fn remap_photos(
    connection: &Connection,
    names: &std::collections::HashMap<String, String>,
) -> Result<usize, String> {
    // An absent incoming image must not accidentally resolve to an unrelated
    // file already on this device. Keep its slot but use a fresh unavailable ref.
    let mut mapping = std::collections::HashMap::new();
    let mut missing = 0;
    for name in snapshot_photo_names(connection)? {
        if let Some(replacement) = names.get(&name) {
            if &name != replacement {
                mapping.insert(name, replacement.clone());
            }
        } else {
            use base64::Engine as _;
            let mut random = [0u8; 16];
            getrandom::fill(&mut random).map_err(|e| e.to_string())?;
            let id = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random);
            mapping.insert(name, format!("unavailable-{id}.jpg"));
            missing += 1;
        }
    }
    if mapping.is_empty() {
        return Ok(0);
    }
    crate::features::assistant::persistence::remap_photos(connection, &mapping)?;
    navi_finance::import::receipts::ocr::remap_photos(connection, &mapping)
        .map_err(|e| e.to_string())?;
    // Move through temporary keys so even a swap cannot violate uniqueness.
    let tx = connection
        .unchecked_transaction()
        .map_err(|e| e.to_string())?;
    for (old, new) in &mapping {
        tx.execute(
            "UPDATE attachments SET storage_key='/'||?1 WHERE storage_key=?2",
            rusqlite::params![new, old],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.execute("UPDATE attachments SET storage_key=substr(storage_key,2) WHERE substr(storage_key,1,1)='/'",[]).map_err(|e|e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    for table in ["meals", "saved_meals"] {
        let mut statement = connection
            .prepare(&format!("SELECT id, json_extract(body, '$.photo') FROM {table} WHERE json_extract(body, '$.photo') IS NOT NULL"))
            .map_err(|e| e.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (id, photo) = row.map_err(|e| e.to_string())?;
            if let Some(name) = mapping.get(&photo) {
                connection
                    .execute(
                        &format!(
                            "UPDATE {table} SET body=json_set(body, '$.photo', ?1) WHERE id=?2"
                        ),
                        rusqlite::params![name, id],
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(missing)
}
