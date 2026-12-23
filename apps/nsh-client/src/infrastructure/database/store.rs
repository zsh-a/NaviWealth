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
    /// Parents precede children within and between stores.
    pub tables: &'static [navi_storage::TableSpec],
    /// Drops unfinished rows from a copy, both before sealing and on restore.
    pub trim: Check,
    /// Refuses a copy holding rows the module could not have written.
    pub validate: Check,
    /// Makes a copy portable before it is sealed.
    pub export: Check,
    /// Adapts a validated backup to this phone's database before it replaces it.
    pub restore: fn(&Connection, &Connection, RestoreSettings) -> Result<(), String>,
    pub photos: Option<PhotoLinks>,
}

/// A photo owner must support both inventory and collision-safe rewriting.
#[derive(Clone, Copy)]
pub(crate) struct PhotoLinks {
    pub names: fn(&Connection) -> Result<HashSet<String>, String>,
    pub rename: fn(&Connection, &HashMap<String, String>) -> Result<(), String>,
}

fn photo_owners() -> impl Iterator<Item = PhotoLinks> {
    STORES.iter().filter_map(|store| store.photos)
}

impl Store {
    pub const fn new(tables: &'static [navi_storage::TableSpec]) -> Self {
        Self {
            tables,
            trim: |_| Ok(()),
            validate: |_| Ok(()),
            export: |_| Ok(()),
            restore: |_, _, _| Ok(()),
            photos: None,
        }
    }
}

/// Every replaced table in dependency order.
pub(super) fn tables() -> Vec<(&'static str, &'static str)> {
    STORES
        .iter()
        .flat_map(|s| s.tables)
        .filter_map(|table| table.replacement())
        .collect()
}

pub(super) fn each(connection: &Connection, step: fn(&Store) -> Check) -> Result<(), String> {
    STORES.iter().try_for_each(|store| step(store)(connection))
}

/// Every photo a saved row refers to. An unreadable reference is an error, so
/// its file is never mistaken for an orphan.
pub(crate) fn photo_names(connection: &Connection) -> Result<HashSet<String>, String> {
    let mut names = HashSet::new();
    for owner in photo_owners() {
        names.extend((owner.names)(connection)?);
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
    let mut inventories = Vec::new();
    for owner in photo_owners() {
        let inventory = (owner.names)(connection)?;
        for name in &inventory {
            if mapping.contains_key(name) {
                continue;
            }
            if let Some(replacement) = names.get(name) {
                if name != replacement {
                    mapping.insert(name.clone(), replacement.clone());
                }
            } else {
                use base64::Engine as _;
                let mut random = [0u8; 16];
                getrandom::fill(&mut random).map_err(|e| e.to_string())?;
                let id = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random);
                mapping.insert(name.clone(), format!("unavailable-{id}.jpg"));
                missing += 1;
            }
        }
        inventories.push((owner, inventory));
    }
    if mapping.is_empty() {
        return Ok(0);
    }
    for (owner, inventory) in inventories {
        (owner.rename)(connection, &mapping)?;
        let expected: HashSet<_> = inventory
            .into_iter()
            .map(|name| mapping.get(&name).cloned().unwrap_or(name))
            .collect();
        if (owner.names)(connection)? != expected {
            return Err("incomplete photo remapping".into());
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
