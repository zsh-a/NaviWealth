//! Signed app-bundled defaults follow app releases without replacing
//! owner-installed revisions or expanding their authority.
use navi_extensions::{Package, examples};
use rusqlite::{Connection, OptionalExtension, params};

fn bundled(id: &str) -> bool {
    crate::data::extensions::providers::ProviderKey::ALL
        .into_iter()
        .any(|key| key.is_core() && key.default_id() == id)
}

/// The provenance row is only present for packages deliberately installed from
/// the app's bundle. Manual revisions and rollback remove it.
pub(super) fn validate(connection: &Connection) -> rusqlite::Result<()> {
    let mut query = connection.prepare(
        "SELECT b.ext,b.root,p.body FROM ext_bundled b LEFT JOIN ext_packages p ON p.ext=b.ext",
    )?;
    for row in query.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
        ))
    })? {
        let (id, root, body) = row?;
        if !bundled(&id)
            || !body.is_some_and(|body| {
                Package::parse_revision(body.as_bytes(), &id, None)
                    .is_ok_and(|package| package.root() == root)
            })
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
    }
    Ok(())
}

pub(super) fn upgrade(connection: &Connection) -> rusqlite::Result<()> {
    let tx = connection.unchecked_transaction()?;
    for bytes in examples::BUILT_INS {
        let next = Package::parse(bytes).map_err(|_| rusqlite::Error::InvalidQuery)?;
        let id = &next.manifest.id;
        let active = tx
            .query_row("SELECT body FROM ext_packages WHERE ext=?1", [id], |row| {
                row.get::<_, Option<String>>(0)
            })
            .optional()?;
        let root = tx
            .query_row("SELECT root FROM ext_bundled WHERE ext=?1", [id], |row| {
                row.get::<_, String>(0)
            })
            .optional()?;
        // During the one-way signed package cutover, a previously active
        // core slot has state but no package row. Explicit uninstall markers
        // remain present and are never silently reinstated.
        if active.is_none()
            && tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM ext_state WHERE ext=?1)",
                [id],
                |row| row.get::<_, bool>(0),
            )?
        {
            let body = next.encode().map_err(|_| rusqlite::Error::InvalidQuery)?;
            tx.execute("INSERT INTO ext_packages VALUES(?1,?2)", params![id, body])?;
            tx.execute(
                "INSERT INTO ext_bundled VALUES(?1,?2)",
                params![id, next.root()],
            )?;
            // Former grants do not authorize new code beyond the canonical
            // provider's ordinary local read scope. Explicit denials remain.
            let provider = crate::data::extensions::providers::ProviderKey::ALL
                .into_iter()
                .find(|key| key.default_id() == id)
                .ok_or(rusqlite::Error::InvalidQuery)?;
            for permission in &next.manifest.permissions {
                if !provider.default_grants().contains(permission) {
                    tx.execute(
                        "INSERT INTO ext_grants VALUES(?1,?2,0) ON CONFLICT(ext,permission) DO UPDATE SET granted=0",
                        params![id, permission.key()],
                    )?;
                }
            }
            continue;
        }
        let (Some(Some(body)), Some(root)) = (active, root) else {
            continue;
        };
        let Ok(current) = Package::parse_revision(body.as_bytes(), id, None) else {
            continue;
        };
        if current.root() != root {
            continue;
        }
        let current_version = semver::Version::parse(&current.manifest.version).ok();
        let next_version = semver::Version::parse(&next.manifest.version).ok();
        if current_version.is_none() || next_version <= current_version {
            continue;
        }
        let mut manifest = current.manifest.clone();
        manifest.version.clone_from(&next.manifest.version);
        // Any changed domain contract requires ordinary owner review.
        if manifest != next.manifest {
            continue;
        }
        let archived = tx
            .query_row(
                "SELECT body FROM ext_versions WHERE ext=?1 AND version=?2",
                params![id, next.manifest.version],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        if archived
            .as_ref()
            .is_some_and(|body| Package::decode(body).ok().as_ref() != Some(&next))
        {
            continue;
        }
        tx.execute(
            "INSERT INTO ext_versions(ext,version,body,archived_at_ms) VALUES(?1,?2,?3,?4)",
            params![
                id,
                current.manifest.version,
                body,
                jiff::Timestamp::now().as_millisecond()
            ],
        )?;
        tx.execute(
            "DELETE FROM ext_versions WHERE ext=?1 AND version=?2",
            params![id, next.manifest.version],
        )?;
        let body = next.encode().map_err(|_| rusqlite::Error::InvalidQuery)?;
        tx.execute(
            "UPDATE ext_packages SET body=?2 WHERE ext=?1",
            params![id, body],
        )?;
        tx.execute(
            "UPDATE ext_bundled SET root=?2 WHERE ext=?1",
            params![id, next.root()],
        )?;
        log::info!(
            "updated signed bundled extension {id} to {}",
            next.manifest.version
        );
    }
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cutover_replaces_core_code_and_retains_optional_data_and_uninstall_markers() {
        let db = navi_storage::memory(&super::super::MIGRATIONS[..58]).unwrap();
        db.execute_batch(
            "INSERT INTO ext_packages VALUES('today-overview','{}'),('records-overview',NULL),('custom','{}');
             INSERT INTO ext_state VALUES('today-overview',1),('records-overview',0),('custom',1);
             INSERT INTO ext_grants VALUES('today-overview','read-today',0),('today-overview','model-tasks',1);
             INSERT INTO ext_storage VALUES('custom','{\"kept\":true}');
             INSERT INTO ext_versions VALUES('custom','1','{}',1);",
        ).unwrap();
        let mut db = db;
        super::super::migrate(&mut db).unwrap();
        upgrade(&db).unwrap();
        let body: String = db
            .query_row(
                "SELECT body FROM ext_packages WHERE ext='today-overview'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let package = Package::decode(&body).unwrap();
        assert_eq!(package.bytes(), examples::TODAY_OVERVIEW);
        let root: String = db
            .query_row(
                "SELECT root FROM ext_bundled WHERE ext='today-overview'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(root, package.root());
        assert!(
            db.query_row(
                "SELECT body IS NULL FROM ext_packages WHERE ext='records-overview'",
                [],
                |row| row.get::<_, bool>(0)
            )
            .unwrap()
        );
        assert!(
            db.query_row(
                "SELECT body IS NULL FROM ext_packages WHERE ext='custom'",
                [],
                |row| row.get::<_, bool>(0)
            )
            .unwrap()
        );
        assert!(
            !db.query_row(
                "SELECT enabled FROM ext_state WHERE ext='custom'",
                [],
                |row| row.get::<_, bool>(0)
            )
            .unwrap()
        );
        assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='today-overview' AND permission='model-tasks'", [], |row| row.get::<_, bool>(0)).unwrap());
        assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='today-overview' AND permission='read-today'", [], |row| row.get::<_, bool>(0)).unwrap());
        assert_eq!(
            db.query_row(
                "SELECT body FROM ext_storage WHERE ext='custom'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            r#"{"kept":true}"#
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM ext_versions", [], |row| row
                .get::<_, u32>(0))
                .unwrap(),
            0
        );
        validate(&db).unwrap();
    }

    #[test]
    fn only_bundled_provenance_with_an_unchanged_contract_follows_app_releases() {
        let db = navi_storage::memory(super::super::MIGRATIONS).unwrap();
        let next = Package::parse(examples::TODAY_OVERVIEW).unwrap();
        let mut manifest = next.manifest.clone();
        manifest.version = "0.0.1".into();
        let old = Package::from_source(manifest, next.script.clone()).unwrap();
        let body = old.encode().unwrap();
        db.execute(
            "INSERT INTO ext_packages VALUES('today-overview',?1)",
            [&body],
        )
        .unwrap();
        db.execute_batch("INSERT INTO ext_state VALUES('today-overview',1); INSERT INTO ext_grants VALUES('today-overview','read-today',0);").unwrap();
        let active = || {
            db.query_row(
                "SELECT body FROM ext_packages WHERE ext='today-overview'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap()
        };
        upgrade(&db).unwrap();
        assert_eq!(active(), body);
        db.execute(
            "INSERT INTO ext_bundled VALUES('today-overview',?1)",
            [old.root()],
        )
        .unwrap();
        upgrade(&db).unwrap();
        assert_eq!(Package::decode(&active()).unwrap(), next);
        let archived: String = db
            .query_row(
                "SELECT body FROM ext_versions WHERE ext='today-overview' AND version='0.0.1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(archived, body);
        assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='today-overview' AND permission='read-today'", [], |row| row.get::<_, bool>(0)).unwrap());
        validate(&db).unwrap();
    }
}
