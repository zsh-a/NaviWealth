//! App extensions (roadmap R4, behind the `extensions` feature): installed packages and their
//! grants, mirrored in signals, and the latest outputs of each extension.
//!
//! An enabled extension reruns whenever its grant-filtered snapshot changes: the snapshot is
//! built inside an effect, so reading the ledger tracks it, and the run happens on the extension
//! host's thread. Only the newest run's result is kept; a failure clears that extension's
//! contributions instead of affecting the page. Grants persist in the `ext_grants` table: a new
//! extension starts with its manifest's permissions; the owner's revocations survive restarts.

use std::{cell::RefCell, collections::HashMap, sync::OnceLock};

use navi_extensions::{Host, Limits, Manifest, Outputs, Permission, Slot, View, examples};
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
    registry().set(Registry(vec![Extension {
        granted,
        manifest,
        enabled: true,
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
