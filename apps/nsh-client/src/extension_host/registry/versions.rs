//! Reviewed package revisions. The current body and its archived siblings are
//! switched atomically; data and permission decisions are not version snapshots.

use crate::{
    extension_host::{
        Extension, access, activity_changed, append_audit, clear, forget_inputs, get, registry,
        registry::{
            pairs, registry_snapshot,
            registry_snapshot::{Index, RevisionIndex},
        },
        revise, revision,
        storage::events,
        with_db,
    },
    infrastructure::{clock, diagnostics::Operation},
};
use navi_extensions::{Dependency, Manifest, Package, Permission};
use nsh_core::prelude::*;
use rusqlite::{OptionalExtension, params};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewMode {
    Install,
    Update,
    Rollback,
}

#[derive(Clone, PartialEq)]
struct Baseline {
    package: Rc<Package>,
    enabled: bool,
    granted: Vec<Permission>,
    pair_choices: Vec<(Dependency, bool)>,
}
fn baseline(id: &str) -> Option<Baseline> {
    untracked(|| {
        get(id).map(|ext| Baseline {
            pair_choices: pairs::decisions(ext.manifest()),
            package: ext.package,
            enabled: ext.enabled,
            granted: ext.granted,
        })
    })
}

#[derive(Clone, PartialEq)]
pub struct Prepared {
    package: Package,
    mode: ReviewMode,
    previous: Option<Baseline>,
    token: (u64, u64),
    recovery: Option<IncompatibleRevisions>,
}

/// Invalid bodies remain inert in SQLite. A reviewed reinstall can replace
/// them, but must not infer any authorization from an unreadable manifest.
#[derive(Clone, PartialEq)]
struct IncompatibleRevisions {
    active: Option<String>,
    archived: Vec<(String, String)>,
}

fn incompatible_revisions(
    c: &rusqlite::Connection,
    id: &str,
) -> rusqlite::Result<Option<IncompatibleRevisions>> {
    let active: Option<(Option<String>, Option<String>)> = c
        .query_row("SELECT p.body,b.root FROM ext_packages p LEFT JOIN ext_bundled b ON p.ext=b.ext WHERE p.ext=?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let active = active.and_then(|(body, root)| {
        body.filter(|body| registry_snapshot::decode_active(body, id, root.as_deref()).is_err())
    });
    let mut q = c.prepare("SELECT version,body FROM ext_versions WHERE ext=?1 ORDER BY version")?;
    let archived = q
        .query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .filter(|(version, body)| {
            Package::parse_revision(body.as_bytes(), id, Some(version)).is_err()
        })
        .collect::<Vec<_>>();
    Ok((active.is_some() || !archived.is_empty())
        .then_some(IncompatibleRevisions { active, archived }))
}

/// Increasing the window or adding a data category is a new authorization,
/// even if the capability name exists in the old manifest. Narrowing retains
/// the owner's previous choice; rolling back to a wider version does not.
pub(crate) fn retains_grant(old: &Manifest, new: &Manifest, permission: Permission) -> bool {
    if !old.permissions.contains(&permission) {
        return false;
    }
    match permission {
        Permission::AssistantTools => {
            new.tools.iter().all(|tool| old.tools.contains(tool))
                && new
                    .agent_contexts
                    .iter()
                    .all(|context| old.agent_contexts.contains(context))
                && new
                    .model_tasks
                    .iter()
                    .filter(|task| task.agent)
                    .all(|task| old.model_tasks.contains(task))
        }
        Permission::ReadFinance => new.inputs.transactions_days <= old.inputs.transactions_days,
        Permission::ModelTasks => new
            .model_tasks
            .iter()
            .all(|task| old.model_tasks.contains(task)),
        Permission::FileTasks => new
            .file_tasks
            .iter()
            .all(|task| old.file_tasks.contains(task)),
        Permission::SourceTasks => new
            .source_tasks
            .iter()
            .all(|task| old.source_tasks.contains(task)),
        Permission::ModelCalls => old.event_review == new.event_review,
        Permission::PublishServices => new
            .services
            .iter()
            .all(|service| old.services.contains(service)),
        Permission::ObserveEvents => new
            .subscriptions
            .iter()
            .all(|kind| old.subscriptions.contains(kind)),
        Permission::ProposeRecords => new
            .draft_kinds
            .iter()
            .all(|kind| old.draft_kinds.contains(kind)),
        Permission::ReadPortfolioHistory => match (
            old.inputs.portfolio_history_days,
            new.inputs.portfolio_history_days,
        ) {
            (Some(old), Some(new)) => new <= old,
            _ => false,
        },
        Permission::ReadReview => match (&old.inputs.review, &new.inputs.review) {
            (Some(old), Some(new)) => {
                new.max_back <= old.max_back
                    && (!new.finance_details || old.finance_details)
                    && (!new.health_details || old.health_details)
                    && (!new.event_details || old.event_details)
                    && (!new.event_associations || old.event_associations)
                    && (!new.reading_details || old.reading_details)
                    && new
                        .sections
                        .iter()
                        .all(|section| old.sections.contains(section))
            }
            _ => false,
        },
        Permission::ReadRecords => match (&old.inputs.records, &new.inputs.records) {
            (Some(old), Some(new)) => {
                new.days <= old.days
                    && (!new.day_index || old.day_index)
                    && new.kinds.iter().all(|kind| old.kinds.contains(kind))
            }
            _ => false,
        },
        Permission::UseBle => match (&old.ble, &new.ble) {
            (Some(old), Some(new)) => new
                .profiles
                .iter()
                .all(|profile| old.profiles.contains(profile)),
            _ => false,
        },
        Permission::RunIntegration | Permission::WriteHealthObservations => {
            old.integration == new.integration
        }
        Permission::ReadHealthSeries => match (&old.inputs.health, &new.inputs.health) {
            (Some(old), Some(new)) => {
                new.days <= old.days && new.series.iter().all(|kind| old.series.contains(kind))
            }
            _ => false,
        },
        Permission::ReadHealthRecords => {
            match (&old.inputs.health_records, &new.inputs.health_records) {
                (Some(old), Some(new)) => {
                    new.days <= old.days && new.kinds.iter().all(|kind| old.kinds.contains(kind))
                }
                _ => false,
            }
        }
        _ => true,
    }
}

impl Prepared {
    pub fn package(&self) -> &Package {
        &self.package
    }
    pub fn replacing_incompatible(&self) -> bool {
        self.recovery.is_some()
    }
    pub fn mode(&self) -> ReviewMode {
        self.mode
    }
    pub fn previous_version(&self) -> Option<&str> {
        self.previous
            .as_ref()
            .map(|p| p.package.manifest.version.as_str())
    }
    pub fn simple_update(&self) -> bool {
        self.mode == ReviewMode::Update
            && self.previous.as_ref().is_some_and(|old| {
                let prev = &old.package.manifest;
                let next = &self.package.manifest;
                old.package.root() == self.package.root()
                    && prev.private_data == next.private_data
                    && prev.record_kinds == next.record_kinds
                    && prev.owner_defined_kinds == next.owner_defined_kinds
                    && prev.dependencies == next.dependencies
                    && prev.slots == next.slots
                    && self.added_permissions().is_empty()
            })
    }

    pub fn added_permissions(&self) -> Vec<Permission> {
        self.package()
            .manifest
            .permissions
            .iter()
            .copied()
            .filter(|p| !access::inherent(self.package(), *p))
            .filter(|p| {
                self.previous
                    .as_ref()
                    .is_none_or(|old| !access::retained(&old.package, self.package(), *p))
            })
            .collect()
    }
    pub fn retained_permissions(&self) -> Vec<(Permission, bool)> {
        let Some(old) = &self.previous else {
            return Vec::new();
        };
        self.package()
            .manifest
            .permissions
            .iter()
            .copied()
            .filter(|p| {
                !access::inherent(self.package(), *p)
                    && access::retained(&old.package, self.package(), *p)
            })
            .map(|p| (p, old.granted.contains(&p)))
            .collect()
    }
    pub fn removed_permissions(&self) -> Vec<Permission> {
        let Some(old) = &self.previous else {
            return Vec::new();
        };
        old.package
            .manifest
            .permissions
            .iter()
            .copied()
            .filter(|p| !access::inherent(&old.package, *p))
            .filter(|p| !self.package().manifest.permissions.contains(p))
            .collect()
    }
    pub fn added_pairs(&self) -> Vec<Dependency> {
        self.package()
            .manifest
            .dependencies
            .iter()
            .filter(|dep| {
                self.previous
                    .as_ref()
                    .is_none_or(|old| !old.package.manifest.dependencies.contains(dep))
            })
            .cloned()
            .collect()
    }
    pub fn retained_pairs(&self) -> Vec<(Dependency, bool)> {
        self.previous
            .as_ref()
            .map(|old| {
                old.pair_choices
                    .iter()
                    .filter(|(dep, _)| self.package().manifest.dependencies.contains(dep))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
    pub fn removed_pairs(&self) -> Vec<Dependency> {
        self.previous
            .as_ref()
            .map(|old| {
                old.package
                    .manifest
                    .dependencies
                    .iter()
                    .filter(|dep| !self.package().manifest.dependencies.contains(dep))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
    fn still_current(&self) -> bool {
        let id = &self.package().manifest.id;
        revision(id) == self.token && baseline(id) == self.previous
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionInfo {
    pub version: String,
    pub archived_at_ms: Option<i64>,
    pub retired: bool,
}
pub(in crate::extension_host) fn publish_index(index: Index) {
    global::<Index>().set(index);
}

pub(in crate::extension_host) fn replace_index(id: &str, revision: RevisionIndex) {
    global::<Index>().update(|index| {
        index.0.insert(id.to_owned(), revision);
    });
}

pub fn history(id: &str) -> Vec<VersionInfo> {
    let mut versions = get(id)
        .map(|ext| {
            vec![VersionInfo {
                version: ext.manifest().version.clone(),
                archived_at_ms: None,
                retired: false,
            }]
        })
        .unwrap_or_default();
    global::<Index>().with(|index| {
        if let Some(entry) = index.0.get(id) {
            versions.extend(entry.history.iter().cloned());
        }
    });
    versions
}
fn archived(id: &str, version: &str) -> Result<Option<Package>, String> {
    let body: Option<String> = with_db(|c| {
        c.query_row(
            "SELECT body FROM ext_versions WHERE ext=?1 AND version=?2",
            params![id, version],
            |r| r.get(0),
        )
        .optional()
    })?;
    body.map(|body| Package::parse_revision(body.as_bytes(), id, Some(version)))
        .transpose()
}

fn candidate_allowed(
    package: &Package,
    mode: ReviewMode,
    previous: Option<&Baseline>,
    recovery: Option<&IncompatibleRevisions>,
) -> Result<(), String> {
    registry_snapshot::check_runnable(package)?;
    let version = &package.manifest.version;
    if previous.is_some_and(|old| old.package.manifest.version == *version) {
        return Err("This version is already active".into());
    }
    let saved = if recovery.is_some_and(|old| old.archived.iter().any(|(v, _)| v == version)) {
        None
    } else {
        archived(&package.manifest.id, version)?
    };
    match mode {
        ReviewMode::Update if saved.is_some() => {
            Err("This version is already in history; use rollback".into())
        }
        ReviewMode::Rollback if saved.as_ref() != Some(package) => {
            Err("Archived version changed; review again".into())
        }
        ReviewMode::Install if saved.as_ref().is_some_and(|old| old != package) => {
            Err("This version label already belongs to different code".into())
        }
        _ => Ok(()),
    }
}

async fn review(package: Package, rollback: bool) -> Result<Prepared, String> {
    let id = &package.manifest.id;
    let previous = baseline(id);
    let mode = if rollback {
        if previous.is_none() {
            return Err("extension not installed".into());
        }
        ReviewMode::Rollback
    } else if previous.is_some() {
        ReviewMode::Update
    } else {
        ReviewMode::Install
    };
    let token = revision(id);
    let recovery = if mode == ReviewMode::Install {
        with_db(|c| incompatible_revisions(c, id))?
    } else {
        None
    };
    events::compatible(&package.manifest)?;
    pairs::check_candidate(&package.manifest)?;
    candidate_allowed(&package, mode, previous.as_ref(), recovery.as_ref())?;
    crate::extension_host::storage::private_data::compatible(
        id,
        previous.as_ref().map(|old| &old.package.manifest),
        package.manifest.private_data.as_ref(),
    )?;
    // Validate the exact package metadata without importing executable code.
    // The owner sees this revision before it can enter the active registry.
    package.encode()?;
    let prepared = Prepared {
        package,
        mode,
        previous,
        token,
        recovery,
    };
    if !prepared.still_current() {
        return Err("Extension changed; review again".into());
    }
    Ok(prepared)
}

pub async fn prepare_package(package: Package) -> Result<Prepared, String> {
    review(package, false).await
}
pub async fn prepare_rollback(id: &str, version: &str) -> Result<Prepared, String> {
    let package = archived(id, version)?.ok_or("Archived version not found")?;
    review(package, true).await
}

fn bundle(id: &str) -> Option<&'static registry_snapshot::Bundle> {
    registry_snapshot::bundled()
        .ok()?
        .iter()
        .find(|bundle| bundle.package.manifest.id == id)
}

fn bundled_candidate(id: &str) -> Option<&'static Package> {
    let current = get(id)?;
    let package = &bundle(id)?.package;
    let installed = semver::Version::parse(&current.manifest().version).ok()?;
    let offered = semver::Version::parse(&package.manifest.version).ok()?;
    if offered <= installed
        || global::<Index>().with(|index| {
            index.0.get(id).is_some_and(|entry| {
                entry
                    .history
                    .iter()
                    .any(|rev| rev.version == package.manifest.version)
            })
        })
    {
        return None;
    }
    Some(package)
}
pub fn bundled_update(id: &str) -> Option<String> {
    bundled_candidate(id).map(|p| p.manifest.version.clone())
}

/// Recovery inventory is classified on startup and reviewed mutations, never
/// by reading signed bodies in a Settings render.
pub(in crate::extension_host) fn recoverable_count() -> usize {
    global::<Index>().with(|index| index.0.values().filter(|entry| entry.recoverable).count())
}

pub fn recoverable_packages() -> Vec<(String, Option<String>)> {
    global::<Index>().with(|index| {
        index
            .0
            .iter()
            .filter(|(_, entry)| entry.recoverable)
            .map(|(id, _)| {
                (
                    id.clone(),
                    bundle(id).map(|bundle| bundle.package.manifest.name.clone()),
                )
            })
            .collect()
    })
}

pub async fn prepare_bundled_recovery(id: &str) -> Result<Prepared, String> {
    if !global::<Index>().with(|index| index.0.get(id).is_some_and(|entry| entry.recoverable)) {
        return Err("No recoverable built-in package".into());
    }
    let package = bundle(id)
        .ok_or("Built-in package unavailable")?
        .package
        .clone();
    review(package, false).await
}

pub async fn prepare_bundled(id: &str) -> Result<Prepared, String> {
    let package = bundled_candidate(id)
        .ok_or("No newer built-in version")?
        .clone();
    review(package, false).await
}

fn sql_package(
    body: Option<String>,
    id: &str,
    version: Option<&str>,
) -> rusqlite::Result<Option<Package>> {
    body.map(|body| {
        Package::parse_revision(body.as_bytes(), id, version)
            .map_err(|_| rusqlite::Error::InvalidQuery)
    })
    .transpose()
}
pub(in crate::extension_host) fn archive(
    c: &rusqlite::Connection,
    package: &Package,
) -> rusqlite::Result<()> {
    let body = package
        .encode()
        .map_err(|_| rusqlite::Error::InvalidQuery)?;
    c.execute(
        "INSERT INTO ext_versions(ext,version,body,archived_at_ms) VALUES(?1,?2,?3,?4)",
        params![
            package.manifest.id,
            package.manifest.version,
            body,
            clock::now_ms()
        ],
    )?;
    Ok(())
}

/// Commit only the exact reviewed package. Added permissions are selections
/// on this review, never copied from a superseded version's past grants.
pub async fn commit_pairs(
    prepared: Prepared,
    added_grants: Vec<Permission>,
    added_pairs: Vec<String>,
) -> Result<(), String> {
    commit_with_pairs(prepared, added_grants, added_pairs, |_| Ok(()), |_| {}).await
}

/// The conversation's exact pending package can be settled in the same
/// transaction as the installation. Other callers supply no completion.
pub async fn commit_with_pairs<T>(
    prepared: Prepared,
    added_grants: Vec<Permission>,
    added_pairs: Vec<String>,
    finish: impl FnOnce(&rusqlite::Connection) -> rusqlite::Result<T>,
    publish: impl FnOnce(T),
) -> Result<(), String> {
    let diagnostic = Operation::start("extensions", "extensions.package_commit");
    let result = commit_reviewed(prepared, added_grants, added_pairs, finish, publish).await;
    diagnostic.finish(if result.is_ok() { "success" } else { "failed" });
    result
}

async fn commit_reviewed<T>(
    prepared: Prepared,
    added_grants: Vec<Permission>,
    added_pairs: Vec<String>,
    finish: impl FnOnce(&rusqlite::Connection) -> rusqlite::Result<T>,
    publish: impl FnOnce(T),
) -> Result<(), String> {
    let package = prepared.package().clone();
    let id = package.manifest.id.clone();
    if !prepared.still_current() {
        return Err("Extension changed; review again".into());
    }
    events::compatible(&package.manifest)?;
    pairs::check_candidate(&package.manifest)?;
    candidate_allowed(
        &package,
        prepared.mode,
        prepared.previous.as_ref(),
        prepared.recovery.as_ref(),
    )?;
    let allowed = prepared.added_permissions();
    if added_grants
        .iter()
        .enumerate()
        .any(|(i, p)| !allowed.contains(p) || added_grants[..i].contains(p))
    {
        return Err("Invalid permission choices".into());
    }
    let retained = prepared.retained_permissions();
    let allowed_pairs = prepared.added_pairs();
    if added_pairs.iter().enumerate().any(|(i, id)| {
        !allowed_pairs.iter().any(|dep| &dep.provider == id)
            || added_pairs[..i].contains(id)
            || untracked(|| get(id)).is_none()
    }) {
        return Err("Invalid or unavailable dependency grant".into());
    }
    let retained_pairs = prepared.retained_pairs();
    let pair_choices = package
        .manifest
        .dependencies
        .iter()
        .cloned()
        .map(|dep| {
            let granted = added_pairs.contains(&dep.provider)
                || retained_pairs.iter().any(|(old, on)| old == &dep && *on);
            (dep, granted)
        })
        .collect::<Vec<_>>();
    let granted: Vec<_> = package
        .manifest
        .permissions
        .iter()
        .copied()
        .filter(|p| {
            access::inherent(&package, *p)
                || added_grants.contains(p)
                || retained.contains(&(*p, true))
        })
        .collect();
    let enabled = prepared.previous.as_ref().is_none_or(|old| old.enabled);
    let body = package.encode()?;
    // Do not publish the package until the durable transaction commits.
    let written = crate::extension_host::db::with(|c| -> rusqlite::Result<(T, RevisionIndex)> {
        let tx = c.unchecked_transaction()?;
        if prepared.mode == ReviewMode::Install && incompatible_revisions(&tx, &id)? != prepared.recovery {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let active = tx.query_row("SELECT body FROM ext_packages WHERE ext=?1", [&id], |r| {
            r.get::<_, Option<String>>(0)
        })
        .optional()?
        .flatten();
        let actual = if prepared.recovery.as_ref().is_some_and(|old| old.active.is_some() && old.active == active) {
            None
        } else {
            sql_package(active, &id, None)?
        };
        if actual.as_ref() != prepared.previous.as_ref().map(|old| old.package.as_ref()) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if let Some(old) = &prepared.previous {
            let enabled: bool = tx
                .query_row("SELECT enabled FROM ext_state WHERE ext=?1", [&id], |r| {
                    r.get(0)
                })
                .optional()?
                .unwrap_or(false);
            let mut q =
                tx.prepare("SELECT permission FROM ext_grants WHERE ext=?1 AND granted=1")?;
            let keys = q
                .query_map([&id], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if enabled != old.enabled
                || old
                    .package
                    .manifest
                    .permissions
                    .iter()
                    .any(|p| (access::inherent(&old.package,*p) || keys.iter().any(|k| k == p.key())) != old.granted.contains(p))
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
            if pairs::decisions_in(&tx,&old.package.manifest)?!=old.pair_choices{return Err(rusqlite::Error::InvalidQuery);}
        }
        // The owner reviewed the replacement and its loss of incompatible
        // revision history. Keep all valid archived packages and owned data.
        if let Some(recovery) = &prepared.recovery {
            for (version, _) in &recovery.archived {
                tx.execute("DELETE FROM ext_versions WHERE ext=?1 AND version=?2", params![id, version])?;
            }
        }
        let target = sql_package(
            tx.query_row(
                "SELECT body FROM ext_versions WHERE ext=?1 AND version=?2",
                params![id, package.manifest.version],
                |r| r.get(0),
            )
            .optional()?,
            &id,
            Some(&package.manifest.version),
        )?;
        match prepared.mode {
            ReviewMode::Update if target.is_some() => return Err(rusqlite::Error::InvalidQuery),
            ReviewMode::Rollback if target.as_ref() != Some(&package) => {
                return Err(rusqlite::Error::InvalidQuery);
            }
            ReviewMode::Install if target.as_ref().is_some_and(|old| old != &package) => {
                return Err(rusqlite::Error::InvalidQuery);
            }
            _ => {}
        }
        crate::extension_host::storage::private_data::install(&tx, &id, actual.as_ref().map(|old| &old.manifest), package.manifest.private_data.as_ref())
            .map_err(|message| rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other(message))))?;
        crate::features::health::measurements::discard_source_drafts(&tx, &id)?;
        if let Some(old) = &prepared.previous {
            archive(&tx, &old.package)?;
        } else if let Some(body) = prepared.recovery.as_ref().and_then(|old| old.active.as_ref())
            && let Ok(old) = Package::parse_revision(body.as_bytes(), &id, None)
            && registry_snapshot::retired_review(&old)
        {
            tx.execute("INSERT OR IGNORE INTO ext_versions(ext,version,body,archived_at_ms) VALUES(?1,?2,?3,?4)",
                params![id, old.manifest.version, body, clock::now_ms()])?;
        }
        if target.is_some() {
            tx.execute(
                "DELETE FROM ext_versions WHERE ext=?1 AND version=?2",
                params![id, package.manifest.version],
            )?;
        }
        tx.execute("INSERT INTO ext_packages VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET body=excluded.body",params![id,body])?;
        if prepared.mode != ReviewMode::Rollback && access::bundled(&package) {
            tx.execute("INSERT OR REPLACE INTO ext_bundled(ext,root) VALUES(?1,?2)", params![id, package.root()])?;
        } else {
            tx.execute("DELETE FROM ext_bundled WHERE ext=?1", [&id])?;
        }
        tx.execute("DELETE FROM ext_import_hook_batches WHERE ext=?1",[&id])?;
        tx.execute("INSERT INTO ext_state VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET enabled=excluded.enabled",params![id,enabled])?;
        tx.execute("DELETE FROM ext_grants WHERE ext=?1", [&id])?;
        for p in &package.manifest.permissions {
            tx.execute(
                "INSERT INTO ext_grants VALUES(?1,?2,?3)",
                params![id, p.key(), granted.contains(p)],
            )?;
        }
        pairs::store_decisions(&tx,&id,&pair_choices)?;
        if prepared.recovery.is_some() {
            // A replacement cannot prove continuity with the unreadable
            // provider. Readers must explicitly grant their pairs again.
            tx.execute("UPDATE ext_pair_grants SET granted=0 WHERE provider=?1", [&id])?;
        }
        append_audit(
            &tx,
            &id,
            match prepared.mode {
                ReviewMode::Install => "installed",
                ReviewMode::Update => "updated",
                ReviewMode::Rollback => "rolled-back",
            },
        )?;
        let completion = finish(&tx)?;
        let metadata = registry_snapshot::after_change(&tx, &id, true)?;
        tx.commit()?;
        Ok((completion, metadata))
    }).ok_or("database unavailable")?;
    let (completion, metadata) = written.map_err(|error| match error {
        rusqlite::Error::InvalidQuery => "Extension changed; review again".into(),
        other => other.to_string(),
    })?;

    revise(&id);
    forget_inputs(&id);
    clear(&id);
    let next = Extension {
        package: Rc::new(package),
        enabled,

        granted,
    };
    batch(|| {
        replace_index(&id, metadata);
        registry().update(|r| {
            if let Some(ext) = r.0.iter_mut().find(|ext| ext.manifest().id == id) {
                *ext = next;
            } else {
                r.0.push(next);
            }
        });
    });
    events::invalidate_namespace(&id);
    activity_changed();
    publish(completion);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_extensions::DraftKind;

    #[test]
    fn wider_review_periods_sections_or_detail_access_require_fresh_authorization() {
        let original = Manifest::parse(r#"{"id":"review-reader","name":"Review reader","version":"1","api":"3","slots":["extension-page"],"permissions":["read-review"],"inputs":{"review":{"max_back":12,"sections":["finance"]}}}"#).unwrap();
        assert!(!crate::extension_host::default_install_grant(
            Permission::ReadReview
        ));
        assert!(retains_grant(&original, &original, Permission::ReadReview));
        let mut wide = original.clone();
        wide.inputs.review.as_mut().unwrap().max_back = 24;
        assert!(!retains_grant(&original, &wide, Permission::ReadReview));
        assert!(retains_grant(&wide, &original, Permission::ReadReview));
        let mut more = original.clone();
        more.inputs
            .review
            .as_mut()
            .unwrap()
            .sections
            .push(navi_extensions::ReviewSection::Health);
        assert!(!retains_grant(&original, &more, Permission::ReadReview));
        assert!(retains_grant(&more, &original, Permission::ReadReview));
        let mut detail = original.clone();
        detail.inputs.review.as_mut().unwrap().finance_details = true;
        assert!(!retains_grant(&original, &detail, Permission::ReadReview));
        assert!(retains_grant(&detail, &original, Permission::ReadReview));
        assert!(retains_grant(&detail, &detail, Permission::ReadReview));
        let mut body = more.clone();
        body.inputs.review.as_mut().unwrap().health_details = true;
        assert!(!retains_grant(&more, &body, Permission::ReadReview));
        assert!(retains_grant(&body, &more, Permission::ReadReview));
        assert!(retains_grant(&body, &body, Permission::ReadReview));
        let mut events = more.clone();
        events
            .inputs
            .review
            .as_mut()
            .unwrap()
            .sections
            .push(navi_extensions::ReviewSection::Events);
        let mut event_detail = events.clone();
        event_detail.inputs.review.as_mut().unwrap().event_details = true;
        assert!(!retains_grant(
            &events,
            &event_detail,
            Permission::ReadReview
        ));
        assert!(retains_grant(
            &event_detail,
            &events,
            Permission::ReadReview
        ));
        let mut associations = event_detail.clone();
        associations
            .inputs
            .review
            .as_mut()
            .unwrap()
            .event_associations = true;
        assert!(!retains_grant(
            &event_detail,
            &associations,
            Permission::ReadReview
        ));
        assert!(retains_grant(
            &associations,
            &event_detail,
            Permission::ReadReview
        ));
        let mut reading = associations.clone();
        reading.inputs.review.as_mut().unwrap().reading_details = true;
        assert!(!retains_grant(
            &associations,
            &reading,
            Permission::ReadReview
        ));
        assert!(retains_grant(
            &reading,
            &associations,
            Permission::ReadReview
        ));
    }

    #[test]
    fn source_task_changes_require_fresh_authorization() {
        let original = Manifest::parse(r#"{"id":"source-example","name":"Source example","version":"1","api":"3","slots":["extension-page"],"permissions":["source-tasks"],"source_tasks":[{"id":"search","label":"Find public references","source":"public-search"}]}"#).unwrap();
        assert!(!crate::extension_host::default_install_grant(
            Permission::SourceTasks
        ));
        assert!(retains_grant(&original, &original, Permission::SourceTasks));

        let mut changed = original.clone();
        changed.source_tasks[0].label = "Changed purpose".into();
        assert!(!retains_grant(&original, &changed, Permission::SourceTasks));
        let mut added = original.clone();
        let mut task = original.source_tasks[0].clone();
        task.id = "other".into();
        added.source_tasks.push(task);
        assert!(!retains_grant(&original, &added, Permission::SourceTasks));
        assert!(retains_grant(&added, &original, Permission::SourceTasks));
    }

    #[test]
    fn bluetooth_profile_expansion_requires_a_new_grant() {
        let original = Manifest::parse(r#"{"id":"device","name":"Device","version":"1","api":"3","slots":["extension-page"],"permissions":["use-ble","write-measurement-drafts"],"ble":{"profiles":[{"id":"device","service":"00000001-0000-1000-8000-00805f9b34fb","write":"00000002-0000-1000-8000-00805f9b34fb","notify":"00000003-0000-1000-8000-00805f9b34fb","name_prefixes":["Device"]}]}}"#).unwrap();
        assert!(!crate::extension_host::default_install_grant(
            Permission::UseBle
        ));
        assert!(!crate::extension_host::default_install_grant(
            Permission::WriteMeasurementDrafts
        ));
        assert!(retains_grant(&original, &original, Permission::UseBle));
        let mut changed = original.clone();
        changed.ble.as_mut().unwrap().profiles[0]
            .name_prefixes
            .push("Other".into());
        assert!(!retains_grant(&original, &changed, Permission::UseBle));
        let mut expanded = original.clone();
        let spec = expanded.ble.as_mut().unwrap();
        let mut extra = spec.profiles[0].clone();
        extra.id = "additional".into();
        spec.profiles.push(extra);
        assert!(!retains_grant(&original, &expanded, Permission::UseBle));
        assert!(retains_grant(&expanded, &original, Permission::UseBle));
    }

    #[test]
    fn file_task_changes_require_fresh_authorization() {
        let original = Manifest::parse(r#"{"id":"file-example","name":"File example","version":"1","api":"3","slots":["extension-page"],"permissions":["file-tasks"],"file_tasks":[{"id":"note","label":"Read note","extensions":["txt"],"max_bytes":8192}]}"#).unwrap();
        assert!(!crate::extension_host::default_install_grant(
            Permission::FileTasks
        ));
        assert!(retains_grant(&original, &original, Permission::FileTasks));

        let mut changed = original.clone();
        changed.file_tasks[0].extensions.push("md".into());
        assert!(!retains_grant(&original, &changed, Permission::FileTasks));
        changed = original.clone();
        changed.file_tasks[0].max_bytes *= 2;
        assert!(!retains_grant(&original, &changed, Permission::FileTasks));

        let mut added = original.clone();
        let mut task = original.file_tasks[0].clone();
        task.id = "other".into();
        added.file_tasks.push(task);
        assert!(!retains_grant(&original, &added, Permission::FileTasks));
        assert!(retains_grant(&added, &original, Permission::FileTasks));
    }

    #[test]
    fn wider_agent_context_and_task_exposure_requires_fresh_grant() {
        let original = Manifest::parse(r#"{"id":"agent-test","name":"Agent","version":"1","api":"3","slots":["extension-page"],"permissions":["assistant-tools","read-today","model-tasks"],"agent_contexts":[{"id":"day","label":"Day","kind":"today-summary"}],"model_tasks":[{"id":"reflect","label":"Reflect","instructions":"Summarize.","input":[],"output":[{"name":"summary","type":"text"}],"max_output_tokens":128}]}"#).unwrap();
        let mut changed = original.clone();
        changed.model_tasks[0].agent = true;
        assert!(!retains_grant(
            &original,
            &changed,
            Permission::AssistantTools
        ));
        assert!(!retains_grant(&original, &changed, Permission::ModelTasks));
        assert!(retains_grant(
            &changed,
            &original,
            Permission::AssistantTools
        ));
        changed = original.clone();
        changed.agent_contexts[0].label = "Different context".into();
        assert!(!retains_grant(
            &original,
            &changed,
            Permission::AssistantTools
        ));
    }

    #[test]
    fn model_task_changes_require_fresh_authorization() {
        let original = Manifest::parse(r#"{"id":"model-test","name":"Model","version":"1","api":"3","slots":["extension-page"],"permissions":["model-tasks"],"model_tasks":[{"id":"reflect","label":"Reflect","instructions":"Summarize.","input":[{"name":"note","type":"text"}],"output":[{"name":"summary","type":"text"}],"max_output_tokens":128}]}"#).unwrap();
        assert!(!crate::extension_host::default_install_grant(
            Permission::ModelTasks
        ));
        assert!(!crate::extension_host::default_install_grant(
            Permission::ModelCalls
        ));
        assert!(retains_grant(&original, &original, Permission::ModelTasks));
        let mut changed = original.clone();
        changed.model_tasks[0].instructions = "New purpose".into();
        assert!(!retains_grant(&original, &changed, Permission::ModelTasks));
        let mut added = original.clone();
        let mut task = original.model_tasks[0].clone();
        task.id = "other".into();
        added.model_tasks.push(task);
        assert!(!retains_grant(&original, &added, Permission::ModelTasks));
        assert!(retains_grant(&added, &original, Permission::ModelTasks));
    }

    #[test]
    fn service_contract_changes_require_fresh_publishing_authorization() {
        let narrow = Manifest::parse(r#"{"id":"provider","name":"Provider","version":"1","api":"3","slots":[],"permissions":["publish-services"],"services":[{"id":"count","version":"1.0.0","label":"Count","input":[],"output":[{"name":"count","type":"integer"}]}]}"#).unwrap();
        let mut changed = narrow.clone();
        changed.services[0].version = "2.0.0".into();
        assert!(!crate::extension_host::default_install_grant(
            Permission::PublishServices
        ));
        assert!(retains_grant(&narrow, &narrow, Permission::PublishServices));
        assert!(!retains_grant(
            &narrow,
            &changed,
            Permission::PublishServices
        ));
        let mut wide = narrow.clone();
        let mut extra = narrow.services[0].clone();
        extra.id = "other".into();
        wide.services.push(extra);
        assert!(!retains_grant(&narrow, &wide, Permission::PublishServices));
        assert!(retains_grant(&wide, &narrow, Permission::PublishServices));
    }

    #[test]
    fn growing_foreground_subscriptions_requires_a_fresh_off_by_default_grant() {
        let narrow = Manifest::parse(r#"{"id":"observer","name":"Observer","version":"1","api":"3","slots":[],"permissions":["observe-events"],"subscriptions":["record-confirmed"]}"#).unwrap();
        let mut wide = narrow.clone();
        wide.subscriptions
            .push(navi_extensions::ForegroundEventKind::PageOpened);
        assert!(!crate::extension_host::default_install_grant(
            Permission::ObserveEvents
        ));
        assert!(!retains_grant(&narrow, &wide, Permission::ObserveEvents));
        assert!(retains_grant(&wide, &narrow, Permission::ObserveEvents));
    }

    #[test]
    fn widening_record_categories_or_window_requires_new_grant() {
        let narrow = Manifest::parse(r#"{"id":"records-reader","name":"Records","version":"1","api":"3","slots":["extension-page"],"permissions":["read-records"],"inputs":{"records":{"days":30,"kinds":["meal"]}}}"#).unwrap();
        let mut wide = narrow.clone();
        wide.inputs.records.as_mut().unwrap().days = 90;
        assert!(!crate::extension_host::default_install_grant(
            Permission::ReadRecords
        ));
        assert!(!retains_grant(&narrow, &wide, Permission::ReadRecords));
        wide.inputs.records.as_mut().unwrap().days = 30;
        wide.inputs
            .records
            .as_mut()
            .unwrap()
            .kinds
            .push(navi_extensions::RecordType::Event);
        assert!(!retains_grant(&narrow, &wide, Permission::ReadRecords));
        assert!(retains_grant(&wide, &narrow, Permission::ReadRecords));
        let mut indexed = narrow.clone();
        indexed.inputs.records.as_mut().unwrap().day_index = true;
        assert!(!retains_grant(&narrow, &indexed, Permission::ReadRecords));
        assert!(retains_grant(&indexed, &narrow, Permission::ReadRecords));
    }

    #[test]
    fn extending_portfolio_history_requires_a_fresh_grant() {
        let narrow = Manifest::parse(r#"{"id":"history","name":"History","version":"1","api":"3","slots":["extension-page"],"permissions":["read-portfolio-history"],"inputs":{"portfolio_history_days":30}}"#).unwrap();
        let mut wide = narrow.clone();
        wide.inputs.portfolio_history_days = Some(90);
        assert!(!crate::extension_host::default_install_grant(
            Permission::ReadPortfolioHistory
        ));
        assert!(retains_grant(
            &narrow,
            &narrow,
            Permission::ReadPortfolioHistory
        ));
        assert!(!retains_grant(
            &narrow,
            &wide,
            Permission::ReadPortfolioHistory
        ));
        assert!(retains_grant(
            &wide,
            &narrow,
            Permission::ReadPortfolioHistory
        ));
    }

    #[test]
    fn widening_or_changing_record_draft_kinds_requires_a_fresh_grant() {
        let budget = Manifest::parse(r#"{"id":"scoped-draft","name":"Scoped draft","version":"1","api":"3","slots":["today-cards"],"permissions":["propose-records"],"draft_kinds":["budget"]}"#).unwrap();
        let mut wider = budget.clone();
        wider.draft_kinds.push(DraftKind::Weight);
        assert!(retains_grant(&budget, &budget, Permission::ProposeRecords));
        assert!(!retains_grant(&budget, &wider, Permission::ProposeRecords));
        assert!(retains_grant(&wider, &budget, Permission::ProposeRecords));
        let mut replacement = budget.clone();
        replacement.draft_kinds = vec![DraftKind::Weight];
        assert!(!retains_grant(
            &budget,
            &replacement,
            Permission::ProposeRecords
        ));
        assert!(!retains_grant(
            &replacement,
            &budget,
            Permission::ProposeRecords
        ));
    }
}
