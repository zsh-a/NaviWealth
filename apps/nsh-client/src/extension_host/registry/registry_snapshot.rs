//! Resolve one active revision per namespace. Built-ins live only in the APK.
//! SQLite stores reviewed overrides and independent enable/grant decisions.
use crate::extension_host::access;
use navi_extensions::{Package, Permission, examples};
use rusqlite::{Connection, OptionalExtension};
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
            let mut q = tx.prepare("SELECT ext,body FROM ext_packages")?;
            let mut rows = q.query([])?;
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let body: String = row.get(1)?;
                match Package::decode_for(&body, &id) {
                    Ok(package) => {
                        packages.insert(id, package);
                    }
                    Err(_) => {
                        log::warn!("extensions: refusing invalid local package");
                        choices.insert(id, false);
                    }
                }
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
