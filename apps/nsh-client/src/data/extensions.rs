//! Installed extension packages, explicit grants, sandbox contract checks and foreground outputs.
//! Only sample data is used before installation; the committed registry drives live runs.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use navi_extensions::{
    ExtError, Host, Limits, Manifest, Package, Permission, Scope, Slot, examples,
};
use nsh_core::prelude::*;
use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value};

use super::{clock, db, tasks};

mod assistant_tool;
pub use assistant_tool::RegisteredTools;
mod consent;
mod controls;
mod effects;
pub(crate) use effects::selected_review_scope;
pub(crate) mod emissions;
mod enrich;
mod event_review;
pub(crate) mod foreground;
pub use enrich::{EnrichmentCard, apply_enrichment, enrich_available, enrich_row};
mod events;
pub(crate) mod file_tasks;
mod hooks;
pub(crate) mod model_tasks;
pub(crate) mod source_tasks;
pub(crate) use hooks::{after_commit, cancel_undo};
pub use hooks::{hook_suggestions, resolve_hook};
mod export;
pub use export::{Delivered, ExportMode, export};
pub(crate) mod native_pages;
mod pairs;
mod private_data;
pub mod providers;
mod runtime;
mod services;
mod versions;
pub use controls::{ControlTarget, set_control};
pub use event_review::{event_review_snapshot, review_event};
pub(crate) use events::selected_event;
pub use events::{
    EventRecord, EventStat, MountedKind, add_owner_kind, can_manage_kinds, event_facts, events,
    events_on, headache_sleep_observation, log_event, managed_kinds, package_kinds, record_count,
    remove_event, restore_event, review_stats, update_owner_kind, writable_kinds,
};
pub use pairs::{
    PairDecision, dependencies_available, incoming as incoming_pairs, outgoing as outgoing_pairs,
    set_pair_granted,
};
pub use runtime::{
    ActionOwner, ActionTarget, MountedSlot, PageStatus, accepted_ticket, dismiss_suggestion, facts,
    facts_for_period, page_status, request_slot, retry_page, review_pending, run_action,
    scoped_views, suggestions,
};
pub(crate) use runtime::{ReadingFactState, reading_fact_state};
use runtime::{clear, forget_inputs};
pub use versions::{
    Prepared, ReviewMode, bundled_update, commit, commit_pairs, commit_with_pairs, history,
    prepare, prepare_bundled, prepare_bundled_recovery, prepare_rollback, recoverable_packages,
};

#[derive(Clone, PartialEq)]
pub struct Extension {
    package: Rc<Package>,
    pub enabled: bool,
    pub ready: bool,
    pub granted: Vec<Permission>,
    pub check_failed: bool,
}

impl Extension {
    pub fn manifest(&self) -> &Manifest {
        &self.package.manifest
    }

    pub(crate) fn matches_bundled_module(&self) -> bool {
        BUNDLED_PACKAGES
            .with(|packages| packages.get(&self.manifest().id) == Some(self.package.as_ref()))
    }

    pub fn is_native_module(&self) -> bool {
        self.package.is_native_module()
    }

    pub(crate) fn uses_native_page(&self) -> bool {
        self.is_native_module()
            || (matches!(
                self.manifest().id.as_str(),
                "today-overview"
                    | "records-overview"
                    | "asset-overview"
                    | "review-overview"
                    | "asset-history"
                    | "recorded-net-worth"
                    | "valuation-maintenance"
            ) && self.matches_bundled_module())
    }
}

#[derive(Clone, Default, PartialEq)]
struct Registry(Vec<Extension>);
#[derive(Clone, Default, PartialEq)]
struct Activity(u64);

fn registry() -> Signal<Registry> {
    global::<Registry>()
}
fn host() -> Host {
    HOST.with(Clone::clone)
}

thread_local! {
    static BUNDLED_PACKAGES: HashMap<String, Package> = examples::BUILT_INS
        .iter()
        .map(|bytes| {
            let package = Package::parse(bytes).expect("built-in package");
            (package.manifest.id.clone(), package)
        })
        .collect();
    static HOST: Host = Host::start(Limits::default());
    static EPOCH: Cell<u64> = const { Cell::new(0) };
    static LATEST: RefCell<HashMap<String, u64>> = RefCell::new(HashMap::new());
    static LIFECYCLE: RefCell<HashMap<String, u64>> = RefCell::new(HashMap::new());
}

fn invalidate(id: &str) -> u64 {
    LATEST.with(|l| {
        let mut l = l.borrow_mut();
        let n = l.entry(id.into()).or_default();
        *n += 1;
        *n
    })
}
fn current(id: &str, run: u64) -> bool {
    LATEST.with(|l| l.borrow().get(id) == Some(&run))
}
fn revision(id: &str) -> (u64, u64) {
    (
        EPOCH.with(Cell::get),
        LIFECYCLE.with(|revisions| revisions.borrow().get(id).copied().unwrap_or_default()),
    )
}
fn revise(id: &str) {
    native_pages::forget_pending(id);
    LIFECYCLE.with(|revisions| {
        *revisions.borrow_mut().entry(id.into()).or_default() += 1;
    });
}

fn with_db<T>(f: impl FnOnce(&rusqlite::Connection) -> rusqlite::Result<T>) -> Result<T, String> {
    db::with(f)
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())
}

/// Native external tasks share the same exclusive owner-interaction gate.
pub(crate) fn external_busy() -> bool {
    model_tasks::busy() || file_tasks::busy() || source_tasks::busy()
}

/// These capabilities reach a new owner-selected boundary, so even a fresh
/// package review requires an individual switch before granting access.
pub fn default_install_grant(permission: Permission) -> bool {
    !matches!(
        permission,
        Permission::AssistantTools
            | Permission::ImportHook
            | Permission::EnrichStatement
            | Permission::ReadHealthSeries
            | Permission::ReadHealthRecords
            | Permission::ProposeRecords
            | Permission::ReadPortfolio
            | Permission::ReadAccountDetails
            | Permission::ReadHoldingDetails
            | Permission::ReadValuationRecords
            | Permission::ReadValuationSnapshots
            | Permission::ReadAssetHistory
            | Permission::ReadPortfolioHistory
            | Permission::ReadRecords
            | Permission::ReadReview
            | Permission::ReadToday
            | Permission::ObserveEvents
            | Permission::PublishServices
            | Permission::ModelTasks
            | Permission::FileTasks
            | Permission::SourceTasks
            | Permission::ModelCalls
    )
}

fn initial_bundled_grant(id: &str, permission: Permission) -> bool {
    if let Some(provider) = providers::ProviderKey::ALL
        .into_iter()
        .find(|provider| provider.default_id() == id)
    {
        provider.default_grants().contains(&permission)
    } else {
        default_install_grant(permission)
            && !matches!(permission, Permission::ReadHealth | Permission::ModelCalls)
    }
}

/// Built-in packages ship once. Only a fresh, app-bundled default provider
/// receives its explicit local read grants; existing decisions are retained.
/// A null body is an explicit uninstall marker, so removing a package does
/// not bring it back on every restart.
fn stored() -> Result<Vec<Extension>, String> {
    let packages = examples::BUILT_INS
        .into_iter()
        .map(|p| {
            let package = Package::parse(p).expect("built-in package");
            let encoded = package.encode()?;
            Ok((package, encoded))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let rows = with_db(|c| {
        let tx = c.unchecked_transaction()?;
        for (package, encoded) in packages {
            let id = &package.manifest.id;
            if tx.execute(
                "INSERT OR IGNORE INTO ext_packages(ext,body) VALUES(?1,?2)",
                params![id, encoded],
            )? > 0
            {
                private_data::install(&tx, id, None, package.manifest.private_data.as_ref())
                    .map_err(|_| rusqlite::Error::InvalidQuery)?;
                for p in &package.manifest.permissions {
                    tx.execute(
                        "INSERT OR IGNORE INTO ext_grants VALUES(?1,?2,?3)",
                        params![id, p.key(), initial_bundled_grant(id, *p)],
                    )?;
                }
                tx.execute("INSERT OR IGNORE INTO ext_state VALUES(?1,1)", [id])?;
            }
        }
        tx.commit()?;
        let mut q =
            c.prepare("SELECT ext,body FROM ext_packages WHERE body IS NOT NULL ORDER BY rowid")?;
        q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()
    })?;
    let mut installed = Vec::new();
    for (id, body) in rows {
        let package = match Package::parse_revision(body.as_bytes(), &id, None) {
            Ok(p) => p,
            _ => {
                log::warn!("extensions: stored package is incompatible or invalid");
                continue;
            }
        };
        let granted = with_db(|c| {
            let mut q =
                c.prepare("SELECT permission FROM ext_grants WHERE ext=?1 AND granted=1")?;
            q.query_map([&id], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })?;
        let grants = package
            .manifest
            .permissions
            .iter()
            .copied()
            .filter(|p| granted.iter().any(|g| g == p.key()))
            .collect();
        let enabled = with_db(|c| {
            c.query_row("SELECT enabled FROM ext_state WHERE ext=?1", [&id], |r| {
                r.get::<_, bool>(0)
            })
            .optional()
        })?
        .unwrap_or(false);
        installed.push(Extension {
            package: Rc::new(package),
            enabled,
            ready: false,
            granted: grants,
            check_failed: false,
        });
    }
    Ok(installed)
}

async fn activate(package: Package) -> Result<(), String> {
    host()
        .activate(package)
        .await
        .ok_or("extension host stopped")?
        .map_err(|_| "extension contract check failed")?;
    Ok(())
}

/// Once a restore commits, old packages must stop before the new ledger is
/// published to its tracked views. A failed post-restore UI load leaves them off.
pub fn suspend_for_restore() {
    native_pages::clear_pending();
    model_tasks::discard();
    file_tasks::discard();
    source_tasks::discard();
    EPOCH.with(|epoch| epoch.set(epoch.get() + 1));
    runtime::reset();
    foreground::reset();
    for ext in untracked(installed) {
        let id = &ext.manifest().id;
        invalidate(id);
        host().remove(id);
    }
    registry().set(Registry::default());
    events::clear();
}

/// Reload after restoration without creating a second foreground effect.
pub fn reload() {
    suspend_for_restore();
    if let Err(error) = events::load() {
        log::warn!("extensions: cannot load event records: {error}");
    }
    let extensions = match stored() {
        Ok(v) => v,
        Err(_) => {
            log::error!("extensions: cannot load local packages");
            Vec::new()
        }
    };
    registry().set(Registry(extensions.clone()));
    for ext in extensions {
        let id = ext.manifest().id.clone();
        let generation = invalidate(&id);
        if !ext.enabled {
            continue;
        }
        tasks::spawn_app(async move {
            let checked = activate((*ext.package).clone()).await.is_ok();
            if !current(&id, generation) {
                return;
            }
            if !checked {
                let _ = persist_enabled(&id, false);
            }
            registry().update(|r| {
                if let Some(ext) = r.0.iter_mut().find(|e| e.manifest().id == id) {
                    ext.ready = checked;
                    ext.enabled = checked;
                    ext.check_failed = !checked;
                }
            });
            audit(
                &id,
                if checked {
                    "contract-passed"
                } else {
                    "contract-failed"
                },
            );
        });
    }
}

/// The app root calls this once after the ledger is loaded.
pub fn load() {
    reload();
    emissions::observe();
    tasks::spawn_app(export::sweep_exports());
    effect(move || {
        request_slot(Slot::TodayCards, Scope::Today, None);
        request_slot(Slot::TodaySuggestions, Scope::Today, None);
    });
}

pub fn installed() -> Vec<Extension> {
    registry().get().0
}
pub fn get(id: &str) -> Option<Extension> {
    installed().into_iter().find(|e| e.manifest().id == id)
}
pub fn package_for_review(id: &str) -> Option<Package> {
    get(id).map(|ext| (*ext.package).clone())
}

/// Enabled, granted statement parser choices; picking a file is separate.
pub fn importers() -> Vec<Extension> {
    installed()
        .into_iter()
        .filter(|e| {
            e.enabled
                && e.ready
                && e.granted.contains(&Permission::ImportFile)
                && e.manifest().importer.is_some()
        })
        .collect()
}
pub async fn parse_statement(
    id: &str,
    expected_version: &str,
    file: navi_extensions::ImportFile,
) -> Result<navi_extensions::ImportReport, String> {
    let ext = untracked(importers)
        .into_iter()
        .find(|e| e.manifest().id == id && e.manifest().version == expected_version)
        .ok_or("Statement importer is unavailable or its permission was revoked")?;
    let before = revision(id);
    let report = host()
        .parse_statement(id, file, &ext.granted)
        .await
        .ok_or("extension host stopped")?;
    if revision(id) != before {
        return Err("Statement importer changed; pick the file again".into());
    }
    match report {
        Ok(report) => {
            audit(id, "statement-parsed");
            Ok(report)
        }
        Err(error) => {
            if matches!(error, ExtError::Disabled) {
                let _ = disable(id);
            }
            audit(id, "statement-parse-failed");
            Err(error.to_string())
        }
    }
}

fn persist_enabled(id: &str, enabled: bool) -> Result<(), String> {
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        tx.execute("INSERT INTO ext_state VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET enabled=excluded.enabled", params![id, enabled])?;
        if !enabled {
            tx.execute("DELETE FROM ext_import_hook_batches WHERE ext=?1", [id])?;
        }
        tx.commit()
    })
}
fn disable(id: &str) -> Result<(), String> {
    persist_enabled(id, false)?;
    revise(id);
    forget_inputs(id);
    invalidate(id);
    clear(id);
    host().remove(id);
    registry().update(|r| {
        if let Some(ext) = r.0.iter_mut().find(|e| e.manifest().id == id) {
            ext.enabled = false;
            ext.ready = false;
        }
    });
    Ok(())
}
pub async fn set_enabled(id: &str, enabled: bool) -> Result<(), String> {
    let ext = untracked(|| get(id)).ok_or("extension not installed")?;
    if ext.enabled == enabled {
        return Ok(());
    }
    if !enabled {
        disable(id)?;
        audit(id, "disabled");
        return Ok(());
    }
    let generation = invalidate(id);
    activate((*ext.package).clone()).await?;
    if !current(id, generation) {
        return Err("extension state changed; try again".into());
    }
    persist_enabled(id, true)?;
    revise(id);
    registry().update(|r| {
        if let Some(ext) = r.0.iter_mut().find(|e| e.manifest().id == id) {
            ext.enabled = true;
            ext.ready = true;
            ext.check_failed = false;
        }
    });
    audit(id, "enabled");
    Ok(())
}

pub fn set_granted(id: &str, permission: Permission, granted: bool) -> Result<(), String> {
    let ext = untracked(|| get(id)).ok_or("extension not installed")?;
    if !ext.manifest().permissions.contains(&permission) {
        return Err("undeclared permission".into());
    }
    if ext.granted.contains(&permission) == granted {
        return Ok(());
    }
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        tx.execute("INSERT INTO ext_grants VALUES(?1,?2,?3) ON CONFLICT(ext,permission) DO UPDATE SET granted=excluded.granted", params![id, permission.key(), granted])?;
        if !granted && matches!(permission, Permission::ImportHook | Permission::ReadFinance) {
            tx.execute("DELETE FROM ext_import_hook_batches WHERE ext=?1", [id])?;
        }
        tx.commit()
    })?;
    revise(id);
    // Drop already rendered content as well as any in-flight pre-revocation result.
    if ext.ready {
        invalidate(id);
    }
    forget_inputs(id);
    clear(id);
    registry().update(|r| {
        if let Some(ext) = r.0.iter_mut().find(|e| e.manifest().id == id) {
            ext.granted.retain(|p| *p != permission);
            if granted {
                ext.granted.push(permission);
            }
        }
    });
    audit(
        id,
        if granted {
            "grant-added"
        } else {
            "grant-revoked"
        },
    );
    Ok(())
}

pub fn uninstall(id: &str, keep_data: bool) -> Result<(), String> {
    let extension = untracked(|| get(id)).ok_or("extension not installed")?;
    let readers = untracked(|| pairs::incoming(id))
        .into_iter()
        .map(|pair| pair.reader)
        .collect::<Vec<_>>();
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        if keep_data {
            versions::archive(&tx, &extension.package)?;
            append_audit(&tx, id, "uninstalled")?;
        } else {
            tx.execute("DELETE FROM ext_versions WHERE ext=?1", [id])?;
        }
        tx.execute("UPDATE ext_packages SET body=NULL WHERE ext=?1", [id])?;
        tx.execute("DELETE FROM ext_state WHERE ext=?1", [id])?;
        tx.execute("DELETE FROM ext_grants WHERE ext=?1", [id])?;
        tx.execute("DELETE FROM ext_import_hook_batches WHERE ext=?1", [id])?;
        tx.execute("DELETE FROM ext_pair_grants WHERE reader=?1", [id])?;
        tx.execute(
            "UPDATE ext_pair_grants SET granted=0 WHERE provider=?1",
            [id],
        )?;
        if !keep_data {
            tx.execute("DELETE FROM ext_storage WHERE ext=?1", [id])?;
            tx.execute("DELETE FROM ext_private_data WHERE ext=?1", [id])?;
            tx.execute("DELETE FROM ext_audit WHERE ext=?1", [id])?;
            tx.execute("DELETE FROM ext_events WHERE ext=?1", [id])?;
            tx.execute("DELETE FROM ext_event_kinds WHERE ext=?1", [id])?;
            tx.execute("DELETE FROM ext_dismissals WHERE ext=?1", [id])?;
        }
        tx.commit()
    })?;
    revise(id);
    for reader in readers {
        pairs::invalidate_reader(&reader);
    }
    invalidate(id);
    forget_inputs(id);
    clear(id);
    host().remove(id);
    registry().update(|r| r.0.retain(|e| e.manifest().id != id));
    events::invalidate_namespace(id);
    if !keep_data {
        events::forget(id);
    }
    activity_changed();
    Ok(())
}

fn storage(id: &str) -> Result<Map<String, Value>, String> {
    let body: Option<String> = with_db(|c| {
        c.query_row("SELECT body FROM ext_storage WHERE ext=?1", [id], |r| {
            r.get(0)
        })
        .optional()
    })?;
    body.map(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
        .unwrap_or_else(|| Ok(Map::new()))
}
fn save_storage(id: &str, storage: &Map<String, Value>) -> Result<(), String> {
    let body = serde_json::to_string(storage).map_err(|e| e.to_string())?;
    with_db(|c| {
        c.execute("INSERT INTO ext_storage VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET body=excluded.body", params![id,body]).map(drop)
    })
}
pub fn storage_bytes(id: &str) -> usize {
    global::<Activity>().with(|_| ());
    storage(id)
        .ok()
        .and_then(|s| serde_json::to_vec(&s).ok())
        .map_or(0, |s| s.len())
        + events::storage_bytes(id)
        + private_data::bytes(id)
}

pub fn private_table_counts(id: &str) -> Vec<(String, usize)> {
    global::<Activity>().with(|_| ());
    private_data::counts(id)
}

fn append_audit(c: &rusqlite::Connection, id: &str, event: &'static str) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO ext_audit(ext,at,event) VALUES(?1,?2,?3)",
        params![id, clock::now_ms(), event],
    )?;
    c.execute("DELETE FROM ext_audit WHERE ext=?1 AND rowid NOT IN (SELECT rowid FROM ext_audit WHERE ext=?1 ORDER BY rowid DESC LIMIT 20)", [id])?;
    Ok(())
}
fn activity_changed() {
    global::<Activity>().update(|v| v.0 += 1);
}
fn audit(id: &str, event: &'static str) {
    if with_db(|c| {
        let tx = c.unchecked_transaction()?;
        append_audit(&tx, id, event)?;
        tx.commit()
    })
    .is_ok()
    {
        activity_changed();
    }
}
pub fn recent(id: &str) -> Vec<(i64, String)> {
    global::<Activity>().with(|_| ());
    with_db(|c| {
        let mut q =
            c.prepare("SELECT at,event FROM ext_audit WHERE ext=?1 ORDER BY rowid DESC LIMIT 4")?;
        q.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap_or_default()
}
