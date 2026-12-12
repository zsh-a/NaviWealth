use super::*;
/// Old backups still restore ordinary extension state. Whole namespaces
/// introduced by the newer event/owner-kind schema are merged on scratch.
pub(super) fn preserve_event_namespaces(
    current: &Connection,
    restored: &Connection,
    version: u32,
) -> rusqlite::Result<()> {
    let mut ids = std::collections::BTreeSet::<String>::new();
    if version == 28 {
        let mut records = current.prepare("SELECT DISTINCT ext FROM ext_events")?;
        for id in records.query_map([], |r| r.get::<_, String>(0))? {
            ids.insert(id?);
        }
    }
    let mut kinds = current.prepare("SELECT DISTINCT ext FROM ext_event_kinds")?;
    for id in kinds.query_map([], |r| r.get::<_, String>(0))? {
        ids.insert(id?);
    }
    let mut packages = current.prepare("SELECT ext,body FROM ext_packages")?;
    for row in packages.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
    })? {
        let (id, body) = row?;
        if (version == 28 && id == "events" && body.is_none())
            || body.as_deref().is_some_and(|body| {
                navi_extensions::Package::parse_revision(body.as_bytes(), &id, None).is_ok_and(
                    |package| {
                        package.manifest.owner_defined_kinds
                            || (version == 28 && !package.manifest.record_kinds.is_empty())
                    },
                )
            })
        {
            ids.insert(id);
        }
    }
    let tx = restored.unchecked_transaction()?;
    // All table and column names are the fixed migration inventory; owner
    // namespace values and copied cells are always bound parameters.
    copy_extension_namespaces(
        current,
        &tx,
        &ids,
        &[EXTENSION_TABLES, &[EVENT_TABLE, OWNER_KIND_TABLE]].concat(),
    )?;
    tx.commit()
}

pub(super) fn copy_extension_namespaces(
    current: &Connection,
    tx: &Connection,
    ids: &std::collections::BTreeSet<String>,
    tables: &[(&str, &str)],
) -> rusqlite::Result<()> {
    use rusqlite::types::Value;
    for id in ids {
        for (table, columns) in tables {
            let mut query =
                current.prepare(&format!("SELECT {columns} FROM {table} WHERE ext=?1"))?;
            let width = query.column_count();
            let rows = query.query_map([&id], |r| {
                (0..width)
                    .map(|i| r.get::<_, Value>(i))
                    .collect::<rusqlite::Result<Vec<_>>>()
            })?;
            tx.execute(&format!("DELETE FROM {table} WHERE ext=?1"), [&id])?;
            let insert = format!(
                "INSERT INTO {table}({columns}) VALUES({})",
                vec!["?"; width].join(",")
            );
            for row in rows {
                tx.execute(&insert, rusqlite::params_from_iter(row?))?;
            }
        }
    }
    Ok(())
}

/// Backups made before pair grants existed cannot re-enable an earlier
/// provider or replace a reader's declared scope. Keep these entire linked
/// namespaces and decisions while restoring all unrelated data normally.
pub(super) fn preserve_pair_namespaces(
    current: &Connection,
    restored: &Connection,
    version: u32,
) -> rusqlite::Result<()> {
    let mut query = current.prepare("SELECT reader,provider,body,granted FROM ext_pair_grants")?;
    let rows = query
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, bool>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let ids = rows
        .iter()
        .flat_map(|(reader, provider, _, _)| [reader.clone(), provider.clone()])
        .collect::<std::collections::BTreeSet<_>>();
    let mut tables = EXTENSION_TABLES.to_vec();
    tables.extend([EVENT_TABLE, OWNER_KIND_TABLE]);
    if version >= 30 {
        tables.push(VERSION_TABLE);
    }
    if version >= 31 {
        tables.push(DISMISSAL_TABLE);
    }
    let tx = restored.unchecked_transaction()?;
    copy_extension_namespaces(current, &tx, &ids, &tables)?;
    tx.execute("DELETE FROM ext_pair_grants", [])?;
    for row in rows {
        tx.execute(
            "INSERT INTO ext_pair_grants VALUES(?1,?2,?3,?4)",
            rusqlite::params![row.0, row.1, row.2, row.3],
        )?;
    }
    tx.commit()
}

/// A pre-private-data backup cannot describe newer typed namespaces. Retain
/// those packages and their complete data/history, rather than restoring code
/// that would no longer understand the live schema. Inbound choices in the
/// backup remain valid only when the provider still exists.
pub(super) fn preserve_private_namespaces(
    current: &Connection,
    restored: &Connection,
) -> rusqlite::Result<()> {
    let mut q = current.prepare("SELECT ext FROM ext_private_data")?;
    let ids = q
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<std::collections::BTreeSet<_>>>()?;
    let tx = restored.unchecked_transaction()?;
    let mut tables = EXTENSION_TABLES.to_vec();
    tables.extend([
        EVENT_TABLE,
        OWNER_KIND_TABLE,
        VERSION_TABLE,
        DISMISSAL_TABLE,
        PRIVATE_DATA_TABLE,
    ]);
    copy_extension_namespaces(current, &tx, &ids, &tables)?;
    for id in &ids {
        tx.execute("DELETE FROM ext_pair_grants WHERE reader=?1", [id])?;
        let mut q =
            current.prepare("SELECT provider,body,granted FROM ext_pair_grants WHERE reader=?1")?;
        for row in q.query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, bool>(2)?,
            ))
        })? {
            let (provider, body, granted) = row?;
            tx.execute(
                "INSERT INTO ext_pair_grants VALUES(?1,?2,?3,?4)",
                rusqlite::params![id, provider, body, granted],
            )?;
        }
        // Old receipt-bound effects cannot be replayed with a retained package.
        tx.execute("DELETE FROM ext_import_hook_batches WHERE ext=?1", [id])?;
    }
    // A retained tombstone or a dependency absent from the old backup must
    // suspend the grant just as normal uninstall does. Never grant anew.
    tx.execute("UPDATE ext_pair_grants SET granted=0 WHERE granted=1 AND NOT EXISTS(SELECT 1 FROM ext_packages WHERE ext=provider AND body IS NOT NULL)", [])?;
    tx.commit()
}

/// Preserve reviewed revisions through pre-v30 restores. If an older backup
/// selects a former current version, retain the revision it replaces and
/// remove the selected exact revision from the archive. A conflicting reused
/// version label is never silently overwritten.
pub(super) fn preserve_extension_versions(
    current: &Connection,
    restored: &Connection,
) -> rusqlite::Result<()> {
    use navi_extensions::Package;
    use rusqlite::OptionalExtension;
    fn packages(c: &Connection) -> rusqlite::Result<std::collections::BTreeMap<String, Package>> {
        let mut q = c.prepare("SELECT ext,body FROM ext_packages WHERE body IS NOT NULL")?;
        let mut result = std::collections::BTreeMap::new();
        for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (id, body) = row?;
            let package = Package::parse_revision(body.as_bytes(), &id, None)
                .map_err(|_| rusqlite::Error::InvalidQuery)?;
            result.insert(id, package);
        }
        Ok(result)
    }
    let previous = packages(current)?;
    let selected = packages(restored)?;
    let tx = restored.unchecked_transaction()?;
    let mut history =
        current.prepare("SELECT ext,version,body,archived_at_ms FROM ext_versions")?;
    for row in history.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
        ))
    })? {
        let (id, version, body, at) = row?;
        tx.execute(
            "INSERT INTO ext_versions VALUES(?1,?2,?3,?4)",
            rusqlite::params![id, version, body, at],
        )?;
    }
    for (id, package) in &previous {
        if selected
            .get(id)
            .is_some_and(|next| next.manifest.version == package.manifest.version)
        {
            if selected.get(id) != Some(package) {
                return Err(rusqlite::Error::InvalidQuery);
            }
            continue;
        }
        let body = package
            .encode()
            .map_err(|_| rusqlite::Error::InvalidQuery)?;
        tx.execute(
            "INSERT INTO ext_versions VALUES(?1,?2,?3,?4)",
            rusqlite::params![
                id,
                package.manifest.version,
                body,
                jiff::Timestamp::now().as_millisecond()
            ],
        )?;
    }
    for (id, package) in &selected {
        let archived: Option<String> = tx
            .query_row(
                "SELECT body FROM ext_versions WHERE ext=?1 AND version=?2",
                rusqlite::params![id, package.manifest.version],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(body) = archived {
            let prior =
                Package::parse_revision(body.as_bytes(), id, Some(&package.manifest.version))
                    .map_err(|_| rusqlite::Error::InvalidQuery)?;
            if prior != *package {
                return Err(rusqlite::Error::InvalidQuery);
            }
            tx.execute(
                "DELETE FROM ext_versions WHERE ext=?1 AND version=?2",
                rusqlite::params![id, package.manifest.version],
            )?;
        }
    }
    tx.commit()
}
