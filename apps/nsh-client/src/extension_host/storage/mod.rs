use navi_storage::{TablePolicy, TableSpec};
pub(crate) mod events;
pub(crate) mod private_data;
pub(crate) mod publications;
mod validation;

use crate::infrastructure::database::Store;

/// Installed packages, the owner's decisions about them and their records.
pub(crate) const STORE: Store = Store {
    validate: validation::validate,
    // Startup repairs the live registry the same way before publishing it.
    export: |copy| {
        let repair = || {
            let tx = copy.unchecked_transaction()?;
            super::registry::registry_snapshot::read_installed(&tx, drop)?;
            tx.commit()
        };
        repair().map_err(|e: rusqlite::Error| e.to_string())
    },
    ..Store::new(&[
        TableSpec::portable("ext_grants", "ext, permission, granted"),
        TableSpec::portable("ext_state", "ext, enabled"),
        TableSpec::portable("ext_packages", "ext, body"),
        TableSpec::portable("ext_storage", "ext, body"),
        TableSpec::portable("ext_audit", "ext, at, event"),
        TableSpec::portable("ext_pair_grants", "reader, provider, body, granted"),
        TableSpec::portable("ext_private_data", "ext, body"),
        TableSpec::portable("ext_events", "id, ext, body"),
        TableSpec::portable("ext_event_kinds", "ext, id, body"),
        TableSpec::portable("ext_dismissals", "ext, key, at"),
        TableSpec::portable("ext_import_hook_batches", "ext, receipt, body"),
        TableSpec {
            name: "ext_event_clock",
            policy: TablePolicy::KeepDevice,
        },
    ])
};
