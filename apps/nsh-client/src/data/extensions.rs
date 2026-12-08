//! Installed native packages, owner grants, lifecycle and capability registry.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use navi_extensions::{Manifest, Package, Permission, Scope, Slot, examples};
use nsh_core::prelude::*;
use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value};

use super::{clock, db, tasks};

mod assistant_tool;
pub use assistant_tool::RegisteredTools;
mod consent;
mod effects;
pub(crate) use effects::record_photo;
pub(crate) mod emissions;
mod enrich;
mod event_review;
pub(crate) mod foreground;
pub(crate) mod hardware;
pub(crate) mod integrations;
pub(crate) mod measurements;
mod native_tasks;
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
mod publications;
mod query_runtime;
mod query_sources;
mod services;
pub mod store;
mod versions;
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
pub(crate) use publications::{ReadingFactState, reading_fact_state};
use publications::{clear, forget_inputs};
pub use publications::{
    dismiss_suggestion, facts, facts_for_period, request_slot, review_pending, suggestions,
};
pub use versions::{
    Prepared, ReviewMode, bundled_update, commit, commit_pairs, commit_with_pairs, history,
    prepare_bundled, prepare_bundled_recovery, prepare_package, prepare_rollback,
    recoverable_packages,
};

/// Local civil marks for enabled event kinds without cloning event bodies.
pub(crate) fn event_days(
    from: crate::domain::meal::Day,
    to: crate::domain::meal::Day,
) -> impl Iterator<Item = crate::domain::meal::Day> {
    events::visible_snapshot()
        .iter()
        .map(|event| event.day)
        .filter(|&day| (from..=to).contains(&day))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
}

#[derive(Clone, PartialEq)]
pub struct Extension {
    package: Rc<Package>,
    pub enabled: bool,

    pub granted: Vec<Permission>,
}

impl Extension {
    pub fn manifest(&self) -> &Manifest {
        &self.package.manifest
    }
}

#[derive(Clone, Default, PartialEq)]
struct Registry(Vec<Extension>);
#[derive(Clone, Default, PartialEq)]
struct Activity(u64);
#[derive(Clone, Default, PartialEq)]
struct DataActivity(u64);

fn registry() -> Signal<Registry> {
    global::<Registry>()
}
thread_local! {
    static EPOCH: Cell<u64> = const { Cell::new(0) };
    static LIFECYCLE: RefCell<HashMap<String, u64>> = RefCell::new(HashMap::new());
}

fn revision(id: &str) -> (u64, u64) {
    (
        EPOCH.with(Cell::get),
        LIFECYCLE.with(|revisions| revisions.borrow().get(id).copied().unwrap_or_default()),
    )
}
fn revise(id: &str) {
    hardware::invalidate_owner(id);
    measurements::invalidate_owner(id);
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
            | Permission::RunIntegration
            | Permission::WriteHealthObservations
            | Permission::UseBle
            | Permission::WriteMeasurementDrafts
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
    providers::core_default_grants(id).is_some_and(|grants| grants.contains(&permission))
}

/// Core built-in packages ship once. Only a fresh, app-bundled default provider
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
                tx.execute(
                    "INSERT OR REPLACE INTO ext_bundled(ext,root) VALUES(?1,?2)",
                    params![id, package.root()],
                )?;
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

            granted: grants,
        });
    }
    Ok(installed)
}

/// Once a restore commits, old packages must stop before the new ledger is
/// published to its tracked views. A failed post-restore UI load leaves them off.
pub fn suspend_for_restore() {
    hardware::discard();
    native_pages::clear_pending();
    model_tasks::discard();
    file_tasks::discard();
    source_tasks::discard();
    EPOCH.with(|epoch| epoch.set(epoch.get() + 1));
    publications::reset();
    foreground::reset();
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
    registry().set(Registry(extensions));
}

/// The app root calls this once after the ledger is loaded.
pub fn load() {
    reload();
    hardware::watch();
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
    registry().with(|r| r.0.iter().find(|e| e.manifest().id == id).cloned())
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
                && e.granted.contains(&Permission::ImportFile)
                && e.manifest().importer.is_some()
        })
        .collect()
}
/// Only the exact installed bytes of the bundled parser may claim a canonical
/// statement source or use the bundled import limits. A same-ID file import
/// signed by a different root never gains this identity.
fn is_bundled_statement_importer(owner: &Extension) -> bool {
    owner.manifest().id == providers::STATEMENT_IMPORTERS
        && owner.package.bytes() == examples::STATEMENT_IMPORTERS
}

pub(super) fn canonical_statement_importer() -> Option<Extension> {
    importers().into_iter().find(is_bundled_statement_importer)
}

/// Keep the authorization revision through native review preparation too.
pub(super) struct StatementParserLease {
    id: String,
    revision: (u64, u64),
}

impl StatementParserLease {
    pub(super) fn current(&self) -> bool {
        revision(&self.id) == self.revision
    }
}

pub(super) async fn parse_statement(
    id: &str,
    expected_version: &str,
    file: navi_extensions::ImportFile,
    canonical: bool,
) -> Result<(navi_extensions::ImportReport, StatementParserLease), String> {
    let ext = untracked(importers)
        .into_iter()
        .find(|e| e.manifest().id == id && e.manifest().version == expected_version)
        .ok_or("Statement importer is unavailable or its permission was revoked")?;
    if canonical != is_bundled_statement_importer(&ext) {
        return Err("Statement importer no longer has the selected identity".into());
    }
    let before = revision(id);
    let report = async {
        let spec = ext
            .manifest()
            .importer
            .as_ref()
            .ok_or("importer unavailable")?;
        file.check_for(spec, canonical)?;
        let result = native_pages::call_handler(
            &ext,
            "parseStatement",
            serde_json::to_value(&file).map_err(|e| e.to_string())?,
        )
        .await?;
        // Validate the typed result and source-line evidence once, on a worker.
        let (send, receive) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let report = serde_json::from_value::<navi_extensions::ImportReport>(result)
                .map_err(|e| e.to_string())
                .and_then(|report| {
                    report.check_file_for(&file, canonical)?;
                    Ok(report)
                });
            let _ = send.send(report);
        });
        receive
            .await
            .map_err(|_| "statement validation was interrupted".to_owned())?
    }
    .await;
    if revision(id) != before {
        return Err("Statement importer changed; pick the file again".into());
    }
    match report {
        Ok(report) => {
            audit(id, "statement-parsed");
            Ok((
                report,
                StatementParserLease {
                    id: id.into(),
                    revision: before,
                },
            ))
        }
        Err(error) => {
            audit(id, "statement-parse-failed");
            Err(error)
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
    clear(id);
    registry().update(|r| {
        if let Some(ext) = r.0.iter_mut().find(|e| e.manifest().id == id) {
            ext.enabled = false;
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
    ext.package.encode()?;
    persist_enabled(id, true)?;
    revise(id);
    registry().update(|r| {
        if let Some(ext) = r.0.iter_mut().find(|e| e.manifest().id == id) {
            ext.enabled = true;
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
        crate::data::measurements::discard_source_drafts(&tx, id)?;
        if keep_data {
            versions::archive(&tx, &extension.package)?;
            append_audit(&tx, id, "uninstalled")?;
        } else {
            tx.execute("DELETE FROM ext_versions WHERE ext=?1", [id])?;
        }
        tx.execute("UPDATE ext_packages SET body=NULL WHERE ext=?1", [id])?;
        tx.execute("DELETE FROM ext_bundled WHERE ext=?1", [id])?;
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
    forget_inputs(id);
    clear(id);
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
pub(super) fn activity_changed_dependency() {
    global::<DataActivity>().with(|_| ());
}
fn activity_changed() {
    global::<Activity>().update(|v| v.0 += 1);
    global::<DataActivity>().update(|v| v.0 += 1);
}
fn audit(id: &str, event: &'static str) {
    if with_db(|c| {
        let tx = c.unchecked_transaction()?;
        append_audit(&tx, id, event)?;
        tx.commit()
    })
    .is_ok()
    {
        // An audit entry is not a change to any query's data. In particular,
        // a read-only service must not invalidate its own result on completion.
        global::<Activity>().update(|v| v.0 += 1);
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
