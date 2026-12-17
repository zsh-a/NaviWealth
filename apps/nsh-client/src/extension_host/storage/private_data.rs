//! Host-owned persistence for a package's declared private tables. One SQLite
//! row holds its complete bounded namespace, including its effective schema.
//! The same transaction publishes a new namespace and its action receipt.
use navi_extensions::{MAX_PRIVATE_BYTES, Package, PrivateDatabase, PrivateSchema};
use rusqlite::{Connection, OptionalExtension, params};

use crate::extension_host::{append_audit, with_db};

fn read(c: &Connection, id: &str) -> Result<Option<PrivateDatabase>, String> {
    let body: Option<String> = c
        .query_row(
            "SELECT body FROM ext_private_data WHERE ext=?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    body.map(|body| {
        if body.len() > MAX_PRIVATE_BYTES {
            return Err("Private data exceeds its namespace quota".into());
        }
        let data: PrivateDatabase = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        data.check()?;
        Ok(data)
    })
    .transpose()
}

fn write(c: &Connection, id: &str, data: &PrivateDatabase) -> rusqlite::Result<()> {
    let body = serde_json::to_string(data).map_err(|_| rusqlite::Error::InvalidQuery)?;
    c.execute(
        "INSERT INTO ext_private_data(ext,body) VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET body=excluded.body",
        params![id, body],
    )?;
    Ok(())
}

fn next_schema(
    c: &Connection,
    id: &str,
    previous: Option<&Package>,
    schema: Option<&PrivateSchema>,
) -> Result<Option<PrivateDatabase>, String> {
    let stored = read(c, id)?;
    // A disabled APK fallback does not own a removed override's tables.
    if let Some(previous) = previous.filter(|p| !crate::extension_host::access::bundled(p)) {
        match (&stored, &previous.manifest.private_data) {
            (None, None) => {}
            (Some(data), Some(schema)) if data.schema.definition_eq(schema) => {}
            _ => return Err("Private data does not match the installed schema".into()),
        }
    }
    match (stored, schema) {
        (None, None) => Ok(None),
        (None, Some(schema)) => PrivateDatabase::new(schema.clone()).map(Some),
        (Some(_), None) => Err("The package would remove its retained private schema".into()),
        (Some(data), Some(schema)) => data.migrate(schema).map(Some),
    }
}

/// Review checks compatibility without executing package code on owner data.
/// The migration is recomputed inside the install transaction on confirmation.
pub(in crate::extension_host) fn compatible(
    id: &str,
    previous: Option<&Package>,
    schema: Option<&PrivateSchema>,
) -> Result<(), String> {
    crate::extension_host::db::with(|c| next_schema(c, id, previous, schema).map(drop))
        .ok_or("database unavailable")?
}

/// The caller owns the package/grant transaction. In particular, startup
/// never migrates a namespace or executes a package handler implicitly.
pub(in crate::extension_host) fn install(
    c: &Connection,
    id: &str,
    previous: Option<&Package>,
    schema: Option<&PrivateSchema>,
) -> Result<(), String> {
    if let Some(data) = next_schema(c, id, previous, schema)? {
        write(c, id, &data).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(in crate::extension_host) fn load(
    id: &str,
    schema: &PrivateSchema,
) -> Result<PrivateDatabase, String> {
    crate::extension_host::db::with(|c| {
        let data = read(c, id)?.ok_or("Missing private database")?;
        if !data.schema.definition_eq(schema) {
            return Err("Private data schema does not match active package".into());
        }
        Ok(data)
    })
    .ok_or("database unavailable")?
}

pub(in crate::extension_host) fn commit(
    id: &str,
    expected: &PrivateDatabase,
    next: &PrivateDatabase,
) -> Result<(), String> {
    commit_with_audit(id, expected, next, "action-ran")
}

pub(in crate::extension_host) fn commit_with_audit(
    id: &str,
    expected: &PrivateDatabase,
    next: &PrivateDatabase,
    event: &'static str,
) -> Result<(), String> {
    next.check()?;
    if !expected.schema.definition_eq(&next.schema) {
        return Err("Runtime transaction cannot change the private schema".into());
    }
    crate::extension_host::db::with(|c| {
        let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
        if read(&tx, id)?.as_ref() != Some(expected) {
            return Err("Private database changed; retry from the current view".into());
        }
        write(&tx, id, next).map_err(|e| e.to_string())?;
        append_audit(&tx, id, event).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    })
    .ok_or("database unavailable")?
}

pub(in crate::extension_host) fn bytes(id: &str) -> usize {
    with_db(|c| {
        c.query_row(
            "SELECT length(CAST(body AS BLOB)) FROM ext_private_data WHERE ext=?1",
            [id],
            |r| r.get::<_, i64>(0),
        )
        .optional()
    })
    .ok()
    .flatten()
    .and_then(|bytes| usize::try_from(bytes).ok())
    .unwrap_or(0)
}

pub(in crate::extension_host) fn counts(id: &str) -> Vec<(String, usize)> {
    crate::extension_host::db::with(|c| {
        read(c, id)
            .ok()
            .flatten()
            .map(|data| {
                data.tables
                    .into_iter()
                    .map(|(name, rows)| (name, rows.len()))
                    .collect()
            })
            .unwrap_or_default()
    })
    .unwrap_or_default()
}
