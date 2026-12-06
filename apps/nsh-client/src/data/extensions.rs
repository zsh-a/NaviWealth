//! App extensions (roadmap R4, behind the `extensions` feature): installed packages and their
//! grants, mirrored in signals, and the latest outputs of each extension.
//!
//! An enabled extension reruns whenever its grant-filtered snapshot changes: the snapshot is
//! built inside an effect, so reading the ledger tracks it, and the run happens on the extension
//! host's thread. Only the newest run's result is kept; a failure clears that extension's
//! contributions instead of affecting the page. Grants persist in the `ext_grants` table: a new
//! extension starts with its manifest's permissions; the owner's revocations survive restarts.

use std::{cell::RefCell, collections::HashMap, sync::OnceLock};

use navi_extensions::{Fact, Host, Limits, Manifest, Outputs, Permission, Slot, View, examples};
use nsh_core::prelude::*;

use super::{db, ext_inputs};

/// An installed extension and what the owner granted it.
#[derive(Clone, PartialEq)]
pub struct Extension {
    pub manifest: Manifest,
    pub enabled: bool,
    pub granted: Vec<Permission>,
}

#[derive(Clone, Default, PartialEq)]
struct Registry(Vec<Extension>);

#[derive(Clone, Default, PartialEq)]
struct Results(Vec<(String, Outputs)>);

fn registry() -> Signal<Registry> {
    global::<Registry>()
}

fn results() -> Signal<Results> {
    global::<Results>()
}

fn host() -> &'static Host {
    static HOST: OnceLock<Host> = OnceLock::new();
    HOST.get_or_init(|| Host::start(Limits::default()))
}

thread_local! {
    /// The newest run per extension; an older reply arriving late is dropped.
    static LATEST: RefCell<HashMap<String, u64>> = RefCell::new(HashMap::new());
}

/// The entry function an extension implements for `slot`.
fn entry(slot: Slot) -> &'static str {
    match slot {
        Slot::TodayCards => "today",
    }
}

/// Installs the built-in extensions and keeps their outputs current; the root calls it once,
/// after the ledger is loaded.
pub fn load() {
    let package = examples::SUBSCRIPTIONS;
    let manifest = match Manifest::parse(package.manifest) {
        Ok(manifest) => manifest,
        Err(error) => {
            log::error!("extensions: built-in package is invalid: {error}");
            return;
        }
    };
    // The host serves jobs in order, so runs sent after this install see the installed script.
    let installed = host().install(manifest.clone(), package.script.into());
    spawn(async move {
        if let Some(Err(error)) = installed.await {
            log::error!("extensions: cannot install a built-in package: {error}");
        }
    });
    let granted = stored_grants(&manifest);
    let enabled = stored_enabled(&manifest.id);
    registry().set(Registry(vec![Extension {
        granted,
        manifest,
        enabled,
    }]));
    effect(move || {
        for ext in registry().get().0 {
            let id = ext.manifest.id.clone();
            if !ext.enabled {
                untracked(|| clear(&id));
                continue;
            }
            for slot in ext.manifest.slots.clone() {
                let inputs = ext_inputs::build(&ext.manifest, &ext.granted);
                let reply = host().run(&id, entry(slot), inputs, &ext.granted);
                let run = LATEST.with(|l| {
                    let mut l = l.borrow_mut();
                    let n = l.entry(id.clone()).or_default();
                    *n += 1;
                    *n
                });
                let id = id.clone();
                spawn(async move {
                    let reply = reply.await;
                    if LATEST.with(|l| l.borrow().get(&id) != Some(&run)) {
                        return;
                    }
                    match reply {
                        Some(Ok(outputs)) => keep(&id, outputs),
                        Some(Err(error)) => {
                            log::warn!("extensions: {id} produced nothing: {error}");
                            clear(&id);
                        }
                        None => clear(&id),
                    }
                });
            }
        }
    });
}

fn keep(id: &str, outputs: Outputs) {
    results().update(|r| {
        r.0.retain(|(x, _)| x != id);
        r.0.push((id.to_owned(), outputs));
    });
}

fn clear(id: &str) {
    if results().with(|r| r.0.iter().any(|(x, _)| x == id)) {
        results().update(|r| r.0.retain(|(x, _)| x != id));
    }
}

/// The views extensions contributed to `slot`, with the contributing extension's name, in
/// install order (tracked).
pub fn views(slot: Slot) -> Vec<(String, View)> {
    let installed = registry().get().0;
    results().with(|r| {
        installed
            .iter()
            .filter(|ext| ext.enabled)
            .filter_map(|ext| {
                r.0.iter()
                    .find(|(id, _)| *id == ext.manifest.id)
                    .map(|(_, out)| (ext, out))
            })
            .flat_map(|(ext, out)| {
                out.views
                    .iter()
                    .filter(|v| v.slot == slot)
                    .map(|v| (ext.manifest.name.clone(), v.view.clone()))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

const GRANTS_TABLE: &str = "CREATE TABLE IF NOT EXISTS ext_grants (ext TEXT NOT NULL, permission TEXT NOT NULL, granted INTEGER NOT NULL, PRIMARY KEY (ext, permission))";

fn permission_key(p: Permission) -> &'static str {
    match p {
        Permission::ReadFinance => "read-finance",
        Permission::PublishFacts => "publish-facts",
    }
}

/// The stored grants of `manifest`'s extension; permissions never decided default to granted.
fn stored_grants(manifest: &Manifest) -> Vec<Permission> {
    let decided = db::with(|c| -> rusqlite::Result<Vec<(String, bool)>> {
        c.execute(GRANTS_TABLE, [])?;
        let mut q = c.prepare("SELECT permission, granted FROM ext_grants WHERE ext = ?1")?;
        let rows = q.query_map([&manifest.id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?))
        })?;
        Ok(rows.flatten().collect())
    })
    .and_then(|r| {
        r.map_err(|e| log::error!("extensions: cannot read grants: {e}"))
            .ok()
    })
    .unwrap_or_default();
    manifest
        .permissions
        .iter()
        .copied()
        .filter(|p| {
            decided
                .iter()
                .find(|(k, _)| k == permission_key(*p))
                .is_none_or(|(_, on)| *on)
        })
        .collect()
}

/// The installed extensions with their state (tracked).
pub fn installed() -> Vec<Extension> {
    registry().get().0
}

/// The facts enabled extensions published under a granted `PublishFacts`, with the publishing
/// extension's id and name (tracked).
pub fn facts() -> Vec<(String, String, Fact)> {
    let installed = registry().get().0;
    results().with(|r| {
        installed
            .iter()
            .filter(|ext| ext.enabled && ext.granted.contains(&Permission::PublishFacts))
            .filter_map(|ext| {
                r.0.iter()
                    .find(|(id, _)| *id == ext.manifest.id)
                    .map(|(_, out)| (ext, out))
            })
            .flat_map(|(ext, out)| {
                out.facts
                    .iter()
                    .map(|f| {
                        (
                            ext.manifest.id.clone(),
                            ext.manifest.name.clone(),
                            f.clone(),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

const STATE_TABLE: &str =
    "CREATE TABLE IF NOT EXISTS ext_state (ext TEXT PRIMARY KEY, enabled INTEGER NOT NULL)";

fn stored_enabled(id: &str) -> bool {
    db::with(|c| -> rusqlite::Result<Option<bool>> {
        c.execute(STATE_TABLE, [])?;
        c.query_row("SELECT enabled FROM ext_state WHERE ext=?1", [id], |r| {
            r.get(0)
        })
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            e => Err(e),
        })
    })
    .and_then(Result::ok)
    .flatten()
    .unwrap_or(true)
}

/// Turns extension `id` on or off; off, its contributions leave at once and it never runs.
pub fn set_enabled(id: &str, enabled: bool) -> Result<(), String> {
    let same = registry().with_untracked(|r| {
        r.0.iter()
            .any(|e| e.manifest.id == id && e.enabled == enabled)
    });
    if same {
        return Ok(());
    }
    db::with(|c| -> rusqlite::Result<()> {
        c.execute(STATE_TABLE, [])?;
        c.execute(
            "INSERT INTO ext_state(ext,enabled) VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET enabled=excluded.enabled",
            rusqlite::params![id, enabled],
        )?;
        Ok(())
    })
    .ok_or("database unavailable")?
    .map_err(|e| e.to_string())?;
    registry().update(|r| {
        for ext in r.0.iter_mut().filter(|e| e.manifest.id == id) {
            ext.enabled = enabled;
        }
    });
    Ok(())
}

/// Grants or revokes `permission` for extension `id`; the next run sees only what is granted.
pub fn set_granted(id: &str, permission: Permission, granted: bool) -> Result<(), String> {
    let same = registry().with_untracked(|r| {
        r.0.iter()
            .any(|e| e.manifest.id == id && e.granted.contains(&permission) == granted)
    });
    if same {
        return Ok(());
    }
    db::with(|c| -> rusqlite::Result<()> {
        c.execute(GRANTS_TABLE, [])?;
        c.execute(
            "INSERT INTO ext_grants(ext,permission,granted) VALUES(?1,?2,?3) ON CONFLICT(ext,permission) DO UPDATE SET granted=excluded.granted",
            rusqlite::params![id, permission_key(permission), granted],
        )?;
        Ok(())
    })
    .ok_or("database unavailable")?
    .map_err(|e| e.to_string())?;
    registry().update(|r| {
        for ext in r.0.iter_mut().filter(|e| e.manifest.id == id) {
            ext.granted.retain(|p| *p != permission);
            if granted && ext.manifest.permissions.contains(&permission) {
                ext.granted.push(permission);
            }
        }
    });
    Ok(())
}
