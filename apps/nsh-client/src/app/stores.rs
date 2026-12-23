//! The one list of modules that keep rows in the database, parents first.
use crate::{extension_host, features, infrastructure::database::Store};

pub(crate) const STORES: &[Store] = &[
    features::health::STORE,
    features::finance::STORE,
    features::assistant::persistence::STORE,
    features::finance::RESEARCH,
    features::review::notes::STORE,
    features::reminders::STORE,
    features::dining::STORE,
    features::settings::preferences::STORE,
    features::capture::workflow::STORE,
    features::import::statement_import::STORE,
    extension_host::storage::STORE,
    features::records::attachments::STORE,
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// A table no module claims would silently be missing from every backup.
    #[test]
    fn every_table_has_one_owner_and_a_decision_about_backups() {
        let connection = crate::infrastructure::database::memory_for_tests();
        let existing: HashSet<String> = connection
            .prepare(
                "SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            )
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let mut owned = HashSet::new();
        for store in STORES {
            let mut mine: HashSet<&str> = store.tables.iter().map(|(table, _)| *table).collect();
            assert_eq!(mine.len(), store.tables.len(), "a table is listed twice");
            mine.extend(store.device_only.iter().chain(store.caches));
            for table in mine {
                assert!(owned.insert(table.to_owned()), "{table} has two owners");
            }
        }
        assert_eq!(owned, existing);
    }
}
