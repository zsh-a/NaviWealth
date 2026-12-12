use super::*;
/// Photo names are storage references, not meal identities. Repoint only the
/// validated source copy before its rows enter the destination transaction.
pub(super) fn remap_photos(
    connection: &Connection,
    names: &std::collections::HashMap<String, String>,
) -> Result<(), String> {
    // An absent incoming image must not accidentally resolve to an unrelated
    // file already on this device. Keep its slot but use a fresh unavailable ref.
    let mut conversation_names = names.clone();
    for name in crate::features::assistant::persistence::photo_names(connection)? {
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
    crate::features::assistant::persistence::remap_photos(connection, &conversation_names)?;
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
