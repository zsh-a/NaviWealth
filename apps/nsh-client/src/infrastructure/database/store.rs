//! What each module tells the database about its own rows. Backup, restore and
//! photo cleanup walk [`STORES`] and never name a module, so a new table only
//! needs an entry in its owner's [`Store`].

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;

use super::RestoreSettings;
use crate::app::stores::STORES;

pub(crate) type Check = fn(&Connection) -> Result<(), String>;

#[derive(Clone, Copy)]
pub(crate) struct Store {
    /// Tables a backup carries and a restore replaces, with their columns.
    /// Parents come before children, here and between stores.
    pub tables: &'static [(&'static str, &'static str)],
    /// Rows that belong to this phone. Backups leave them out and a restore
    /// clears those listed in `tables`.
    pub device_only: &'static [&'static str],
    /// Rows a provider can send again. Backups leave them out.
    pub caches: &'static [&'static str],
    /// Drops unfinished rows from a copy, both before sealing and on restore.
    pub trim: Check,
    /// Refuses a copy holding rows the module could not have written.
    pub validate: Check,
    /// Makes a copy portable before it is sealed.
    pub export: Check,
    /// Adapts a validated backup to this phone's database before it replaces it.
    pub restore: fn(&Connection, &Connection, RestoreSettings) -> Result<(), String>,
    /// File names of the photos these rows refer to.
    pub photos: fn(&Connection) -> Result<HashSet<String>, String>,
    /// Points those rows at renamed files.
    pub rename_photos: fn(&Connection, &HashMap<String, String>) -> Result<(), String>,
}

impl Store {
    pub const fn new(tables: &'static [(&'static str, &'static str)]) -> Self {
        Self {
            tables,
            device_only: &[],
            caches: &[],
            trim: |_| Ok(()),
            validate: |_| Ok(()),
            export: |_| Ok(()),
            restore: |_, _, _| Ok(()),
            photos: |_| Ok(HashSet::new()),
            rename_photos: |_, _| Ok(()),
        }
    }
}

/// Every replaced table in dependency order.
pub(super) fn tables() -> Vec<(&'static str, &'static str)> {
    STORES.iter().flat_map(|s| s.tables).copied().collect()
}

pub(super) fn each(connection: &Connection, step: fn(&Store) -> Check) -> Result<(), String> {
    STORES.iter().try_for_each(|store| step(store)(connection))
}

/// Every photo a saved row refers to. An unreadable reference is an error, so
/// its file is never mistaken for an orphan.
pub(crate) fn photo_names(connection: &Connection) -> Result<HashSet<String>, String> {
    let mut names = HashSet::new();
    for store in STORES {
        names.extend((store.photos)(connection)?);
    }
    Ok(names)
}

/// Repoints the validated source copy before its rows enter the destination
/// transaction, and counts the photos that did not arrive.
pub(super) fn remap_photos(
    connection: &Connection,
    names: &HashMap<String, String>,
) -> Result<usize, String> {
    // An absent incoming image must not accidentally resolve to an unrelated
    // file already on this device. Keep its slot but use a fresh unavailable ref.
    let mut mapping = HashMap::new();
    let mut missing = 0;
    for name in photo_names(connection)? {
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
    if !mapping.is_empty() {
        for store in STORES {
            (store.rename_photos)(connection, &mapping)?;
        }
    }
    Ok(missing)
}

/// The exact tables that will be replaced must exist with their columns, and
/// every module must accept its rows.
pub(super) fn validate(connection: &Connection) -> Result<(), String> {
    for (table, columns) in tables() {
        let kind: String = connection
            .query_row(
                "SELECT type FROM sqlite_schema WHERE name = ?1",
                [table],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if kind != "table" {
            return Err("expected a table".into());
        }
        connection
            .prepare(&format!("SELECT {columns} FROM {table} LIMIT 0"))
            .map_err(|e| e.to_string())?;
    }
    each(connection, |store| store.validate)
}
