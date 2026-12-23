pub(crate) mod events;
pub(crate) mod private_data;
pub(crate) mod publications;
mod validation;

use crate::infrastructure::database::Store;

/// Installed packages, the owner's decisions about them and their records.
pub(crate) const STORE: Store = Store {
    // The last day this phone announced to extensions.
    device_only: &["ext_event_clock"],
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
        ("ext_grants", "ext, permission, granted"),
        ("ext_state", "ext, enabled"),
        ("ext_packages", "ext, body"),
        ("ext_storage", "ext, body"),
        ("ext_audit", "ext, at, event"),
        ("ext_pair_grants", "reader, provider, body, granted"),
        ("ext_private_data", "ext, body"),
        ("ext_events", "id, ext, body"),
        ("ext_event_kinds", "ext, id, body"),
        ("ext_dismissals", "ext, key, at"),
        ("ext_import_hook_batches", "ext, receipt, body"),
    ])
};
