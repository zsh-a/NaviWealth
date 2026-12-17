//! Resolve one active revision per namespace. Built-ins live only in the APK.
//! SQLite stores reviewed overrides and independent enable/grant decisions.
use crate::extension_host::access;
use navi_extensions::{Package, Permission, examples};
use rusqlite::{Connection, OptionalExtension, Transaction};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

pub(crate) fn bundled() -> Result<&'static [Package], String> {
    static PACKAGES: OnceLock<Result<Vec<Package>, String>> = OnceLock::new();
    PACKAGES
        .get_or_init(|| {
            examples::BUILT_INS
                .iter()
                .map(|bytes| Package::parse(bytes))
                .collect()
        })
        .as_deref()
        .map_err(Clone::clone)
}

pub(crate) fn builtin(id: &str) -> Option<&'static Package> {
    bundled().ok()?.iter().find(|p| p.manifest.id == id)
}

pub(in crate::extension_host) fn current(
    c: &Connection,
    id: &str,
) -> rusqlite::Result<Option<Package>> {
    let body: Option<String> = c
        .query_row("SELECT body FROM ext_packages WHERE ext=?1", [id], |r| {
            r.get(0)
        })
        .optional()?;
    match body {
        Some(body) => Package::decode_for(&body, id)
            .map(Some)
            .map_err(|_| rusqlite::Error::InvalidQuery),
        None => Ok(builtin(id).cloned()),
    }
}

pub(in crate::extension_host) struct Installed {
    pub package: Package,
    pub enabled: bool,
    pub granted: Vec<Permission>,
}

pub(in crate::extension_host) type Loaded = Vec<Installed>;

pub(in crate::extension_host) fn load(connection: &Connection) -> Result<Loaded, String> {
    let mut packages = bundled()?
        .iter()
        .map(|p| (p.manifest.id.clone(), p.clone()))
        .collect::<BTreeMap<_, _>>();
    let read = || -> rusqlite::Result<Loaded> {
        let tx = connection.unchecked_transaction()?;
        read_installed(&tx, |package| {
            packages.insert(package.manifest.id.clone(), package);
        })?;
        let mut choices = BTreeMap::new();
        let mut granted = BTreeSet::new();
        {
            let mut q = tx.prepare("SELECT ext,enabled FROM ext_state")?;
            for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))? {
                let (id, enabled) = row?;
                choices.insert(id, enabled);
            }
            let mut q = tx.prepare("SELECT ext,permission FROM ext_grants WHERE granted=1")?;
            for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
                granted.insert(row?);
            }
        }
        tx.commit()?;
        Ok(packages
            .into_iter()
            .map(|(id, package)| {
                let enabled = choices
                    .get(&id)
                    .copied()
                    .unwrap_or_else(|| access::bundled(&package));
                let granted = package
                    .manifest
                    .permissions
                    .iter()
                    .copied()
                    .filter(|p| {
                        access::inherent(&package, *p)
                            || granted.contains(&(id.clone(), p.key().to_owned()))
                    })
                    .collect();
                Installed {
                    package,
                    enabled,
                    granted,
                }
            })
            .collect())
    };
    read().map_err(|e| e.to_string())
}

/// Remove executable state together. Owner records and private tables survive
/// unless the owner separately chooses to erase them on uninstall.
pub(in crate::extension_host) fn remove_installation(
    tx: &Transaction<'_>,
    id: &str,
) -> rusqlite::Result<()> {
    crate::features::health::measurements::discard_source_drafts(tx, id)?;
    tx.execute("DELETE FROM ext_packages WHERE ext=?1", [id])?;
    tx.execute("DELETE FROM ext_state WHERE ext=?1", [id])?;
    if builtin(id).is_some() {
        tx.execute("INSERT INTO ext_state VALUES(?1,0)", [id])?;
    }
    tx.execute("DELETE FROM ext_grants WHERE ext=?1", [id])?;
    tx.execute("DELETE FROM ext_import_hook_batches WHERE ext=?1", [id])?;
    tx.execute("DELETE FROM ext_pair_grants WHERE reader=?1", [id])?;
    tx.execute(
        "UPDATE ext_pair_grants SET granted=0 WHERE provider=?1",
        [id],
    )?;
    Ok(())
}

/// Startup repairs the registry before publishing it. Export applies the same
/// policy to its isolated copy, never to the live database or a restore input.
pub(crate) fn read_installed(
    tx: &Transaction<'_>,
    mut accept: impl FnMut(Package),
) -> rusqlite::Result<()> {
    let mut invalid = Vec::new();
    {
        let mut q = tx.prepare("SELECT ext,body FROM ext_packages")?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let body = row.get_ref(1)?;
            match body
                .as_str()
                .ok()
                .and_then(|s| Package::decode_for(s, &id).ok())
            {
                Some(package) => accept(package),
                None => invalid.push(id),
            }
        }
    }
    for id in invalid {
        remove_installation(tx, &id)?;
        crate::extension_host::append_audit(tx, &id, "invalid-package-removed")?;
    }
    Ok(())
}
