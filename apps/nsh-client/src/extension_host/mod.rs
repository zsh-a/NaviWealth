//! Installed native packages, owner grants, lifecycle and capability registry.
pub(crate) mod access;
pub(crate) mod allocation_targets;
pub(crate) mod bridge;
pub(crate) mod capabilities;
mod effects;
pub(crate) mod export;
pub(crate) mod hook_contract;
pub(crate) mod inputs;
pub(crate) mod queries;
pub(crate) mod registry;
pub(crate) mod runtime;
pub(crate) mod storage;

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap},
    rc::Rc,
};

use navi_extensions::{Manifest, Package, Permission, Scope, Slot, examples};
use nsh_core::prelude::*;
use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value};

use crate::infrastructure::{clock, database as db, tasks};

use crate::extension_host::storage::publications::{clear, forget_inputs};
pub(crate) use crate::extension_host::{
    bridge::event_review::busy as event_review_busy,
    effects::{account_action, holding_action, record_photos},
    runtime::hooks::{HookCard, after_commit, cancel_undo},
    storage::{
        events::{has_visible_events, selected_event, writable_kind},
        publications::reading_fact_state,
    },
};
pub use crate::extension_host::{
    bridge::event_review::{event_review_snapshot, review_event},
    capabilities::{
        assistant_tool::RegisteredTools,
        enrich::{EnrichmentCard, apply_enrichment, enrich_available, enrich_row},
    },
    export::{Delivered, ExportMode, export},
    registry::{
        pairs::{
            PairDecision, dependencies_available, incoming as incoming_pairs,
            outgoing as outgoing_pairs, set_pair_granted,
        },
        versions::{Prepared, ReviewMode, commit_pairs, commit_with_pairs, prepare_package},
    },
    runtime::hooks::{hook_suggestions, resolve_hook},
    storage::{
        events::{
            EventRecord, MountedKind, add_owner_kind, can_manage_kinds, event_facts, events,
            events_on, managed_kinds, package_kinds, record_count, remove_event, restore_event,
            save_event, update_owner_kind, writable_kinds,
        },
        publications::{
            dismiss_suggestion, facts, facts_for_period, request_slot, review_pending, suggestions,
        },
    },
};

/// Counts use visible, confirmed events in the selected owner namespace only.
pub(crate) fn event_dates(
    extension: &str,
    tracker: &str,
    from: navi_health::meal::Day,
    to: navi_health::meal::Day,
) -> Vec<navi_health::meal::Day> {
    storage::events::visible_snapshot()
        .iter()
        .filter(|e| {
            e.extension_id == extension && e.kind_id == tracker && (from..=to).contains(&e.day)
        })
        .map(|e| e.day)
        .collect()
}

/// Local civil marks for enabled event kinds without cloning event bodies.
pub(crate) fn event_days(
    from: navi_health::meal::Day,
    to: navi_health::meal::Day,
) -> impl Iterator<Item = navi_health::meal::Day> {
    crate::extension_host::storage::events::visible_snapshot()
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
    pub fn choices(&self) -> Vec<Permission> {
        self.manifest()
            .permissions
            .iter()
            .copied()
            .filter(|p| !access::inherent(&self.package, *p))
            .collect()
    }

    pub fn bundled(&self) -> bool {
        access::bundled(&self.package)
    }

    pub fn manifest(&self) -> &Manifest {
        &self.package.manifest
    }
}

#[derive(Clone, Default, PartialEq)]
struct Registry(Vec<Extension>);
/// A display-only projection of exact dependency readiness. Command and
/// query authorization still check their own current scope.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct ManagementStatus {
    pub installed: usize,
    pub running: BTreeSet<String>,
}

struct Management(Memo<ManagementStatus>);

impl Default for Management {
    fn default() -> Self {
        Self(computed(|| {
            let installed = installed();
            let running = installed
                .iter()
                .filter(|owner| {
                    owner.enabled
                        && crate::extension_host::registry::pairs::dependencies_available(
                            &owner.manifest().id,
                        )
                })
                .map(|owner| owner.manifest().id.clone())
                .collect();
            ManagementStatus {
                installed: installed.len(),
                running,
            }
        }))
    }
}

pub(crate) fn management_status() -> ManagementStatus {
    global::<Management>().with_untracked(|m| m.0).get()
}

pub(crate) fn management_running(id: &str) -> bool {
    global::<Management>()
        .with_untracked(|m| m.0)
        .with(|status| status.running.contains(id))
}

#[derive(Clone, Default, PartialEq)]
struct Activity(u64);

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
    crate::extension_host::bridge::hardware::invalidate_owner(id);
    crate::extension_host::bridge::measurements::invalidate_owner(id);
    crate::extension_host::bridge::native_pages::forget_pending(id);
    LIFECYCLE.with(|revisions| {
        *revisions.borrow_mut().entry(id.into()).or_default() += 1;
    });
    queries::query_sources::changed(id);
}

fn with_db<T>(f: impl FnOnce(&rusqlite::Connection) -> rusqlite::Result<T>) -> Result<T, String> {
    db::with(f)
        .ok_or("database unavailable")?
        .map_err(|e| e.to_string())
}

/// Native external tasks share the same exclusive owner-interaction gate.
pub(crate) fn external_busy() -> bool {
    crate::extension_host::capabilities::model_tasks::busy()
        || crate::extension_host::capabilities::file_tasks::busy()
        || crate::extension_host::capabilities::source_tasks::busy()
}

/// Preselect only whole groups of these scopes on first installation.
pub fn default_install_grant(permission: Permission) -> bool {
    matches!(
        permission,
        Permission::PublishFacts
            | Permission::ImportFile
            | Permission::ReadFinance
            | Permission::ReadHealth
            | Permission::ReadHoldings
    )
}

/// Manual updates may re-use only the installed key for the same extension.
pub fn parse_import(bytes: &[u8]) -> Result<Package, String> {
    Package::parse(bytes).or_else(|error| {
        untracked(installed)
            .into_iter()
            .find_map(|ext| {
                Package::parse_with_root(bytes, ext.package.root())
                    .ok()
                    .filter(|verified| verified.manifest.id == ext.manifest().id)
            })
            .ok_or(error)
    })
}

fn extensions_from(
    loaded: Vec<crate::extension_host::registry::registry_snapshot::Installed>,
) -> Vec<Extension> {
    loaded
        .into_iter()
        .map(|row| Extension {
            package: Rc::new(row.package),
            enabled: row.enabled,
            granted: row.granted,
        })
        .collect()
}

fn publish_registry(loaded: crate::extension_host::registry::registry_snapshot::Loaded) {
    registry().set(Registry(extensions_from(loaded)));
}

#[cfg(test)]
fn stored() -> Result<Vec<Extension>, String> {
    let loaded = db::with(crate::extension_host::registry::registry_snapshot::load)
        .ok_or("database unavailable")??;
    Ok(extensions_from(loaded))
}

pub(crate) struct Startup {
    registry: Result<crate::extension_host::registry::registry_snapshot::Loaded, String>,
    events: Result<crate::extension_host::storage::events::Loaded, String>,
}

/// Seed the built-ins and validate stored signed revisions on the startup
/// worker, not the engine. Event rows are decoded in the same worker.
pub(crate) fn read_startup(connection: &rusqlite::Connection) -> Startup {
    Startup {
        events: crate::extension_host::storage::events::read_loaded(connection),
        registry: crate::extension_host::registry::registry_snapshot::load(connection),
    }
}

fn publish_startup(startup: Startup) {
    batch(|| {
        match startup.events {
            Ok(loaded) => crate::extension_host::storage::events::publish_loaded(loaded),
            Err(error) => log::warn!("extensions: cannot load event records: {error}"),
        }
        match startup.registry {
            Ok(loaded) => publish_registry(loaded),
            Err(error) => log::error!("extensions: cannot load local packages: {error}"),
        }
    });
}

/// Once a restore commits, old packages must stop before the new ledger is
/// published to its tracked views. A failed post-restore UI load leaves them off.
pub fn suspend_for_restore() {
    crate::extension_host::bridge::hardware::discard();
    crate::extension_host::bridge::native_pages::clear_pending();
    crate::extension_host::capabilities::model_tasks::discard();
    crate::extension_host::capabilities::file_tasks::discard();
    crate::extension_host::capabilities::source_tasks::discard();
    EPOCH.with(|epoch| epoch.set(epoch.get() + 1));
    crate::extension_host::storage::publications::reset();
    crate::extension_host::runtime::foreground::reset();
    batch(|| {
        registry().set(Registry::default());
        crate::extension_host::storage::events::clear();
    });
}

/// The old registry has already been suspended at the commit boundary.
pub(crate) fn resume_after_restore() -> Result<(), String> {
    let startup = db::with(read_startup).ok_or("database unavailable")?;
    let events = startup.events?;
    let packages = startup.registry?;
    crate::extension_host::storage::events::publish_loaded(events);
    publish_registry(packages);
    Ok(())
}

#[cfg(any(test, not(any(target_os = "android", target_os = "ios"))))]
/// Reload after restoration without creating a second foreground effect.
pub fn reload() {
    suspend_for_restore();
    if let Some(startup) = db::with(read_startup) {
        publish_startup(startup);
    }
}

#[cfg(test)]
pub fn load() {
    reload();
    observe();
}

/// Adopt an already validated initial snapshot, then install foreground observers.
pub(crate) fn load_startup(startup: Startup) {
    suspend_for_restore();
    publish_startup(startup);
    observe();
}

fn observe() {
    crate::extension_host::bridge::hardware::watch();
    crate::extension_host::runtime::emissions::observe();
    tasks::spawn_app(crate::extension_host::export::sweep_exports());
    effect(move || {
        request_slot(Slot::TodayCards, Scope::Today, None);
        request_slot(Slot::TodaySuggestions, Scope::Today, None);
    });
}

/// Skip empty contribution hosts without cloning the installed packages.
/// The bridge still checks grants and scope for every actual contribution.
pub(crate) fn has_enabled_slot(slot: Slot) -> bool {
    registry().with(|r| {
        r.0.iter()
            .any(|ext| ext.enabled && ext.manifest().slots.contains(&slot))
    })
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
    owner.manifest().id == crate::extension_host::registry::providers::STATEMENT_IMPORTERS
        && owner.package.bytes() == examples::STATEMENT_IMPORTERS
}

pub(crate) fn canonical_statement_importer() -> Option<Extension> {
    importers().into_iter().find(is_bundled_statement_importer)
}

/// Keep the authorization revision through native review preparation too.
pub(crate) struct StatementParserLease {
    id: String,
    revision: (u64, u64),
}

impl StatementParserLease {
    pub(crate) fn current(&self) -> bool {
        revision(&self.id) == self.revision
    }
}

pub(crate) async fn parse_statement(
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
        let result = crate::extension_host::bridge::native_pages::call_handler(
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
    // Registry packages are immutable signed revisions validated at load or
    // reviewed commit. Enabling does not deserialize the same bytes again.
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

/// Grant a reviewed capability atomically, even if it spans several host checks.
pub(crate) fn set_access(
    expected: &Extension,
    access: access::Access,
    granted: bool,
) -> Result<(), String> {
    set_grants(expected, &access.scopes(&expected.choices()), granted)
}

pub fn set_grants(
    expected: &Extension,
    permissions: &[Permission],
    granted: bool,
) -> Result<(), String> {
    let id = expected.manifest().id.as_str();
    let ext = untracked(|| get(id)).ok_or("extension not installed")?;
    if !Rc::ptr_eq(&ext.package, &expected.package)
        || ext.granted != expected.granted
        || ext.enabled != expected.enabled
    {
        return Err("extension changed".into());
    }
    let choices = ext.choices();
    if permissions.is_empty() || !permissions.iter().all(|p| choices.contains(p)) {
        return Err("permission is not configurable".into());
    }
    if permissions
        .iter()
        .all(|p| ext.granted.contains(p) == granted)
    {
        return Ok(());
    }
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        for permission in permissions {
            tx.execute("INSERT INTO ext_grants VALUES(?1,?2,?3) ON CONFLICT(ext,permission) DO UPDATE SET granted=excluded.granted", params![id, permission.key(), granted])?;
        }
        if !granted
            && permissions
                .iter()
                .any(|p| matches!(p, Permission::ImportHook | Permission::ReadFinance))
        {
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
            ext.granted.retain(|p| !permissions.contains(p));
            if granted {
                ext.granted.extend_from_slice(permissions);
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
    let readers = untracked(|| crate::extension_host::registry::pairs::incoming(id))
        .into_iter()
        .map(|pair| pair.reader)
        .collect::<Vec<_>>();
    let builtin = registry::registry_snapshot::builtin(id);
    if extension.bundled() {
        return Err("Disable built-in extensions instead".into());
    }
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        registry::registry_snapshot::remove_installation(&tx, id)?;
        if keep_data {
            append_audit(&tx, id, "uninstalled")?;
        }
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
        crate::extension_host::registry::pairs::invalidate_reader(&reader);
    }
    forget_inputs(id);
    clear(id);
    registry().update(|r| {
        r.0.retain(|e| e.manifest().id != id);
        if let Some(package) = builtin {
            let granted = package
                .manifest
                .permissions
                .iter()
                .copied()
                .filter(|p| access::inherent(package, *p))
                .collect();
            r.0.push(Extension {
                package: Rc::new(package.clone()),
                enabled: false,
                granted,
            });
        }
    });
    crate::extension_host::storage::events::invalidate_namespace(id);
    if !keep_data {
        crate::extension_host::storage::events::forget(id);
    }
    audit_changed();
    Ok(())
}

fn storage(id: &str) -> Result<Map<String, Value>, String> {
    db::with(|c| storage_in(c, id)).ok_or("database unavailable")?
}
fn storage_in(c: &rusqlite::Connection, id: &str) -> Result<Map<String, Value>, String> {
    let body: Option<String> = c
        .query_row("SELECT body FROM ext_storage WHERE ext=?1", [id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|e| e.to_string())?;
    body.map(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
        .unwrap_or_else(|| Ok(Map::new()))
}
pub fn storage_bytes(id: &str) -> usize {
    global::<Activity>().with(|_| ());
    storage(id)
        .ok()
        .and_then(|s| serde_json::to_vec(&s).ok())
        .map_or(0, |s| s.len())
        + crate::extension_host::storage::events::storage_bytes(id)
        + crate::extension_host::storage::private_data::bytes(id)
}

pub fn private_table_counts(id: &str) -> Vec<(String, usize)> {
    global::<Activity>().with(|_| ());
    crate::extension_host::storage::private_data::counts(id)
}

fn append_audit(c: &rusqlite::Connection, id: &str, event: &'static str) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO ext_audit(ext,at,event) VALUES(?1,?2,?3)",
        params![id, clock::now_ms(), event],
    )?;
    c.execute("DELETE FROM ext_audit WHERE ext=?1 AND rowid NOT IN (SELECT rowid FROM ext_audit WHERE ext=?1 ORDER BY rowid DESC LIMIT 20)", [id])?;
    Ok(())
}
fn audit_changed() {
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
        // An audit entry is not a change to any query's data. In particular,
        // a read-only service must not invalidate its own result on completion.
        audit_changed();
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
