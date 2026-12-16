//! Verified executable revisions and compact management metadata. Package
//! bodies remain the durable signed source of truth; the index is derived
//! only after validating the loaded snapshot or committing a reviewed change.
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::OnceLock,
};

use navi_extensions::{Package, Permission, examples};
use rusqlite::{Connection, params};

use crate::extension_host::{
    access,
    registry::{providers, versions::VersionInfo},
    storage::private_data,
};

pub(crate) struct Bundle {
    pub package: Package,
    pub body: String,
}

/// These exact bytes are immutable for the lifetime of this executable. Every
/// bundled package is verified once and its stored envelope encoded once.
pub(crate) fn bundled() -> Result<&'static [Bundle], String> {
    static BUNDLES: OnceLock<Result<Vec<Bundle>, String>> = OnceLock::new();
    BUNDLES
        .get_or_init(|| {
            examples::BUILT_INS
                .iter()
                .map(|bytes| {
                    let package = Package::parse(bytes)?;
                    let body = package.encode()?;
                    Ok(Bundle { package, body })
                })
                .collect()
        })
        .as_deref()
        .map_err(Clone::clone)
}

/// Use previously verified immutable bundle bytes only for the identical
/// stored envelope. Every other persisted revision follows the signature and
/// row identity validation path.
pub(crate) fn decode(body: &str, id: &str) -> Result<Package, String> {
    if let Some(bundle) = bundled()?
        .iter()
        .find(|bundle| bundle.package.manifest.id == id && bundle.body == body)
    {
        return Ok(bundle.package.clone());
    }
    Package::parse_revision(body.as_bytes(), id, None)
}

// The native category command was retired in Review 2.1.21. Only the
// signed roots from prior shipped Review bundles identify those revisions;
// a custom same-id package need not use the retired command at all.
const REVIEW_ID: &str = "review-overview";
const RETIRED_REVIEW_ROOTS: &[&str] = &[
    "0u1TUaMaA2Nll6R23YmIPRvf6V9FqSp43gmgwYV33O0=",
    "cMwafpG4AV00B99qqY99oGHqbjmkTmfI4MBNd8CMXvc=",
    "TT8Tlw9Rztu7r4VK0ioNr45U6HKQ3mtiH8smUUSA9NU=",
    "wMU+5zgLUb2/ML5kKfO2mc1Aykiy6Tp3+L1L/0xeQro=",
    "opMDNNL8/R6q9RgsU9WUGMNpXrNRkrunvVZzl7dx3qw=",
    "6iSRQB4NIZe8bQspLytPzHycbr95fvj/bDwLmgjsCfc=",
    "fK1HAzqxt6zWMpgaUis5sX2BuCIW9N1zaQG9+QuuYqU=",
    "laDvm3pMYqPrWzvmH9QjF9zl32c+0HT9M7R4dYljVAc=",
    "OvFyKOpG8wpSPHW11jUREZyexzbgMiLhgUjE8DN0Mdk=",
    "zrP3ZwOYaihYNnitKT1usWUJaiBY8zpseQ9UoKVP8/Y=",
];

pub(crate) fn retired_review(package: &Package) -> bool {
    package.manifest.id == REVIEW_ID && RETIRED_REVIEW_ROOTS.contains(&package.root())
}

pub(in crate::extension_host) fn check_runnable(package: &Package) -> Result<(), String> {
    if retired_review(package) {
        return Err("This Review revision requires the retired native renderer; install the current version".into());
    }
    Ok(())
}

pub(in crate::extension_host) fn decode_active(
    body: &str,
    id: &str,
    bundled_root: Option<&str>,
) -> Result<Package, String> {
    let package = decode(body, id)?;
    check_runnable(&package)?;
    // A development bundle may not have a published root. An older revision
    // carrying bundled provenance still cannot activate on this host.
    if id == REVIEW_ID
        && bundled_root == Some(package.root())
        && semver::Version::parse(&package.manifest.version)
            .is_ok_and(|version| version < semver::Version::new(2, 1, 21))
    {
        return Err("Review requires the current built-in revision".into());
    }
    Ok(package)
}

fn retired_archive(id: &str, version: &str, body: Option<String>) -> bool {
    body.is_some_and(|body| {
        Package::parse_revision(body.as_bytes(), id, Some(version))
            .is_ok_and(|package| retired_review(&package))
    })
}

pub(in crate::extension_host) struct Installed {
    pub package: Package,
    pub enabled: bool,
    pub granted: Vec<Permission>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::extension_host) struct RevisionIndex {
    pub history: Vec<VersionInfo>,
    pub recoverable: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::extension_host) struct Index(pub BTreeMap<String, RevisionIndex>);

pub(in crate::extension_host) struct Loaded {
    pub installed: Vec<Installed>,
    pub index: Index,
}

fn seed(connection: &Connection) -> Result<(), String> {
    let result = || -> rusqlite::Result<()> {
        let existing = {
            let mut q = connection.prepare("SELECT ext FROM ext_packages")?;
            q.query_map([], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<BTreeSet<_>>>()?
        };
        let missing = bundled()
            .map_err(|_| rusqlite::Error::InvalidQuery)?
            .iter()
            .filter(|bundle| !existing.contains(&bundle.package.manifest.id))
            .collect::<Vec<_>>();
        if missing.is_empty() {
            return Ok(());
        }
        let tx = connection.unchecked_transaction()?;
        for bundle in missing {
            let package = &bundle.package;
            let id = &package.manifest.id;
            if tx.execute(
                "INSERT OR IGNORE INTO ext_packages(ext,body) VALUES(?1,?2)",
                params![id, bundle.body],
            )? == 0
            {
                continue;
            }
            private_data::install(&tx, id, None, package.manifest.private_data.as_ref())
                .map_err(|_| rusqlite::Error::InvalidQuery)?;
            for p in &package.manifest.permissions {
                tx.execute(
                    "INSERT OR IGNORE INTO ext_grants VALUES(?1,?2,?3)",
                    params![id, p.key(), access::inherent(package, *p)],
                )?;
            }
            tx.execute("INSERT OR IGNORE INTO ext_state VALUES(?1,1)", [id])?;
            tx.execute(
                "INSERT OR REPLACE INTO ext_bundled(ext,root) VALUES(?1,?2)",
                params![id, package.root()],
            )?;
        }
        tx.commit()
    };
    result().map_err(|err| err.to_string())
}

fn read_loaded(connection: &Connection) -> rusqlite::Result<Loaded> {
    let mut grants = HashMap::<String, BTreeSet<String>>::new();
    let mut q = connection.prepare("SELECT ext,permission FROM ext_grants WHERE granted=1")?;
    let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (id, key) = row?;
        grants.entry(id).or_default().insert(key);
    }

    let mut index = Index::default();
    let mut installed = Vec::new();
    let mut q = connection.prepare(
        "SELECT p.ext,p.body,COALESCE(s.enabled,0),b.root
         FROM ext_packages p LEFT JOIN ext_state s ON s.ext=p.ext
         LEFT JOIN ext_bundled b ON b.ext=p.ext ORDER BY p.rowid",
    )?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let body: Option<String> = row.get(1)?;
        let entry = index.0.entry(id.clone()).or_default();
        let Some(body) = body else {
            entry.recoverable = providers::is_core_package(&id);
            continue;
        };
        let bundled_root: Option<String> = row.get(3)?;
        let package = match decode_active(&body, &id, bundled_root.as_deref()) {
            Ok(p) => p,
            Err(_) => {
                entry.recoverable = true;
                log::warn!("extensions: stored package is incompatible or invalid");
                continue;
            }
        };
        let granted = package
            .manifest
            .permissions
            .iter()
            .copied()
            .filter(|p| {
                access::inherent(&package, *p)
                    || grants.get(&id).is_some_and(|keys| keys.contains(p.key()))
            })
            .collect();
        let enabled = row.get(2)?;
        installed.push(Installed {
            package,
            enabled,
            granted,
        });
    }

    let mut q = connection.prepare(
        "SELECT ext,version,archived_at_ms,CASE WHEN ext='review-overview' THEN body END FROM ext_versions ORDER BY ext,archived_at_ms DESC,version",
    )?;
    let rows = q.query_map([], |r| {
        let id: String = r.get(0)?;
        let version: String = r.get(1)?;
        let retired = retired_archive(&id, &version, r.get(3)?);
        Ok((
            id,
            VersionInfo {
                version,
                archived_at_ms: Some(r.get(2)?),
                retired,
            },
        ))
    })?;
    for row in rows {
        let (id, info) = row?;
        index.0.entry(id).or_default().history.push(info);
    }

    // Only inactive history can cause a recovery entry. Stream its signed
    // bodies once on startup; active archives remain inert until review.
    let mut q = connection.prepare(
        "SELECT ext,version,body FROM ext_versions AS archived
         WHERE NOT EXISTS (SELECT 1 FROM ext_packages AS active
              WHERE active.ext=archived.ext AND active.body IS NOT NULL)
         ORDER BY ext",
    )?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let entry = index.0.entry(id.clone()).or_default();
        if entry.recoverable {
            continue;
        }
        let version: String = row.get(1)?;
        let body: String = row.get(2)?;
        if Package::parse_revision(body.as_bytes(), &id, Some(&version)).is_err() {
            entry.recoverable = true;
        }
    }
    Ok(Loaded { installed, index })
}

pub(in crate::extension_host) fn load(connection: &Connection) -> Result<Loaded, String> {
    seed(connection)?;
    let tx = connection
        .unchecked_transaction()
        .map_err(|e| e.to_string())?;
    let loaded = read_loaded(&tx).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(loaded)
}

/// Read only the affected revision index after a reviewed mutation, in the
/// same transaction. Uninstall may reveal an incompatible archived package;
/// it is classified before publishing the new inactive state.
pub(in crate::extension_host) fn after_change(
    connection: &Connection,
    id: &str,
    active: bool,
) -> rusqlite::Result<RevisionIndex> {
    let mut q = connection.prepare(
        "SELECT version,archived_at_ms,CASE WHEN ext='review-overview' THEN body END FROM ext_versions WHERE ext=?1 ORDER BY archived_at_ms DESC,version",
    )?;
    let history = q
        .query_map([id], |r| {
            let version: String = r.get(0)?;
            let retired = retired_archive(id, &version, r.get(2)?);
            Ok(VersionInfo {
                version,
                archived_at_ms: Some(r.get(1)?),
                retired,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let recoverable = if active {
        false
    } else if providers::is_core_package(id) {
        true
    } else {
        let mut q = connection.prepare("SELECT version,body FROM ext_versions WHERE ext=?1")?;
        let mut rows = q.query([id])?;
        let mut invalid = false;
        while let Some(row) = rows.next()? {
            let version: String = row.get(0)?;
            let body: String = row.get(1)?;
            if Package::parse_revision(body.as_bytes(), id, Some(&version)).is_err() {
                invalid = true;
                break;
            }
        }
        invalid
    };
    Ok(RevisionIndex {
        history,
        recoverable,
    })
}

#[cfg(test)]
pub(crate) fn previous_review_fixture() -> Package {
    Package::parse_with_root(
        include_bytes!("../../../tests/fixtures/extensions/retired-review-v2.1.19.nshpkg"),
        RETIRED_REVIEW_ROOTS[0],
    )
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_extensions::examples;

    #[test]
    fn recovery_and_history_are_classified_without_exposing_incompatible_payloads() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE ext_packages(ext TEXT PRIMARY KEY, body TEXT);
             CREATE TABLE ext_grants(ext TEXT, permission TEXT, granted INTEGER);
             CREATE TABLE ext_state(ext TEXT PRIMARY KEY, enabled INTEGER);
             CREATE TABLE ext_bundled(ext TEXT PRIMARY KEY, root TEXT NOT NULL);
             CREATE TABLE ext_versions(ext TEXT, version TEXT, body TEXT, archived_at_ms INTEGER);",
        )
        .unwrap();
        let package = Package::parse(examples::GARMIN_HEALTH).unwrap();
        let id = &package.manifest.id;
        let body = package.encode().unwrap();
        c.execute("INSERT INTO ext_packages VALUES(?1,?2)", params![id, body])
            .unwrap();
        c.execute("INSERT INTO ext_state VALUES(?1,1)", [id])
            .unwrap();
        for permission in ["read-health-series", "write-measurement-drafts"] {
            c.execute(
                "INSERT INTO ext_grants VALUES(?1,?2,1)",
                params![id, permission],
            )
            .unwrap();
        }
        for (owner, body) in [
            ("today-overview", None),
            ("invalid-active", Some("{}")),
            ("removed", None),
        ] {
            c.execute(
                "INSERT INTO ext_packages VALUES(?1,?2)",
                params![owner, body],
            )
            .unwrap();
        }
        for (owner, version, archived_at) in [
            ("removed", "1", 42),
            ("invalid-active", "2", 13),
            (id.as_str(), "invalid-history", 9),
        ] {
            c.execute(
                "INSERT INTO ext_versions VALUES(?1,?2,?3,?4)",
                params![owner, version, "{}", archived_at],
            )
            .unwrap();
        }
        let loaded = read_loaded(&c).unwrap();
        assert_eq!(loaded.installed.len(), 1);
        assert_eq!(loaded.installed[0].package, package);
        assert!(loaded.installed[0].enabled);
        assert_eq!(loaded.installed[0].granted, [Permission::ReadHealthSeries]);
        assert!(loaded.index.0["today-overview"].recoverable);
        assert!(loaded.index.0["invalid-active"].recoverable);
        assert!(loaded.index.0["removed"].recoverable);
        assert!(!loaded.index.0[id].recoverable);
        assert_eq!(loaded.index.0[id].history[0].version, "invalid-history");
        assert_eq!(loaded.index.0[id].history[0].archived_at_ms, Some(9));
        // A reviewed uninstall reveals invalid archived bytes that were inert
        // while a valid active package existed.
        c.execute("UPDATE ext_packages SET body=NULL WHERE ext=?1", [id])
            .unwrap();
        assert!(after_change(&c, id, false).unwrap().recoverable);
        assert!(!after_change(&c, id, true).unwrap().recoverable);
        c.execute("DELETE FROM ext_versions WHERE ext=?1", [id])
            .unwrap();
        assert!(!after_change(&c, id, false).unwrap().recoverable);
    }

    #[test]
    fn retired_review_is_valid_history_but_never_runnable() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE ext_packages(ext TEXT PRIMARY KEY, body TEXT);
             CREATE TABLE ext_grants(ext TEXT, permission TEXT, granted INTEGER);
             CREATE TABLE ext_state(ext TEXT PRIMARY KEY, enabled INTEGER);
             CREATE TABLE ext_bundled(ext TEXT PRIMARY KEY, root TEXT NOT NULL);
             CREATE TABLE ext_versions(ext TEXT, version TEXT, body TEXT, archived_at_ms INTEGER);",
        )
        .unwrap();
        let old = previous_review_fixture();
        let id = &old.manifest.id;
        let body = old.encode().unwrap();
        assert_eq!(decode(&body, id).unwrap(), old);
        assert!(check_runnable(&old).is_err());
        c.execute("INSERT INTO ext_packages VALUES(?1,?2)", params![id, body])
            .unwrap();
        c.execute("INSERT INTO ext_state VALUES(?1,1)", [id])
            .unwrap();
        c.execute(
            "INSERT INTO ext_versions VALUES(?1,?2,?3,1)",
            params![id, old.manifest.version, body],
        )
        .unwrap();
        let loaded = read_loaded(&c).unwrap();
        assert!(loaded.installed.is_empty());
        assert!(loaded.index.0[id].recoverable);
        assert!(loaded.index.0[id].history[0].retired);
        assert!(after_change(&c, id, true).unwrap().history[0].retired);
        let current = Package::parse(examples::REVIEW_OVERVIEW).unwrap();
        let mut custom_manifest = current.manifest.clone();
        custom_manifest.version = "2.1.19".into();
        let custom = Package::from_source(custom_manifest, current.script).unwrap();
        assert!(check_runnable(&custom).is_ok());
        c.execute(
            "UPDATE ext_packages SET body=?2 WHERE ext=?1",
            params![id, custom.encode().unwrap()],
        )
        .unwrap();
        let loaded = read_loaded(&c).unwrap();
        assert_eq!(loaded.installed[0].package, custom);
        assert!(!loaded.index.0[id].recoverable);
    }

    #[test]
    fn bundled_cache_still_checks_exact_persisted_envelope_and_row_identity() {
        let bundles = bundled().unwrap();
        let bundle = &bundles[0];
        let id = &bundle.package.manifest.id;
        assert_eq!(decode(&bundle.body, id).unwrap(), bundle.package);
        assert!(decode(&bundle.body, "different-id").is_err());
        assert!(decode("{}", id).is_err());
    }
}
