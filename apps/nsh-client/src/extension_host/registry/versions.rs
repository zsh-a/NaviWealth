//! Review a single replacement and atomically publish it with its access choices.
use crate::{
    extension_host::{
        Extension, access, activity_changed, append_audit, clear, forget_inputs, get, registry,
        registry::{pairs, registry_snapshot},
        revise, revision,
        storage::events,
    },
    infrastructure::diagnostics::Operation,
};
use navi_extensions::{Dependency, Manifest, Package, Permission};
use nsh_core::prelude::*;
use rusqlite::{OptionalExtension, params};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewMode {
    Install,
    Update,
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
}

/// Increasing the window or adding a data category is a new authorization,
/// even if the capability name exists in the old manifest. Narrowing retains
/// the owner's previous choice.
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

pub async fn prepare_package(package: Package) -> Result<Prepared, String> {
    let id = &package.manifest.id;
    let previous = baseline(id);
    let mode = if let Some(old) = &previous {
        if !navi_extensions::newer(&package.manifest.version, &old.package.manifest.version)? {
            return Err("This extension is already at this version or newer".into());
        }
        ReviewMode::Update
    } else {
        ReviewMode::Install
    };
    let token = revision(id);
    events::compatible(&package.manifest)?;
    pairs::check_candidate(&package.manifest)?;
    crate::extension_host::storage::private_data::compatible(
        id,
        previous.as_ref().map(|old| old.package.as_ref()),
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
    };
    if !prepared.still_current() {
        return Err("Extension changed; review again".into());
    }
    Ok(prepared)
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
    let body = if access::bundled(&package) {
        None
    } else {
        Some(package.encode()?)
    };
    let written = crate::extension_host::db::with(|c| -> rusqlite::Result<T> {
        let tx = c.unchecked_transaction()?;
        let actual = registry_snapshot::current(&tx, &id)?;
        if actual.as_ref() != prepared.previous.as_ref().map(|old| old.package.as_ref()) {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if let Some(old) = &prepared.previous {
            let enabled: bool = tx
                .query_row("SELECT enabled FROM ext_state WHERE ext=?1", [&id], |r| {
                    r.get(0)
                })
                .optional()?
                .unwrap_or_else(||access::bundled(&old.package));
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
        crate::extension_host::storage::private_data::install(&tx, &id, actual.as_ref(), package.manifest.private_data.as_ref())
            .map_err(|message| rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other(message))))?;
        crate::features::health::measurements::discard_source_drafts(&tx, &id)?;
        if let Some(body) = body {
            tx.execute("INSERT INTO ext_packages VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET body=excluded.body",params![id,body])?;
        } else {
            tx.execute("DELETE FROM ext_packages WHERE ext=?1", [&id])?;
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
        append_audit(
            &tx,
            &id,
            match prepared.mode {
                ReviewMode::Install => "installed",
                ReviewMode::Update => "updated",
            },
        )?;
        let completion = finish(&tx)?;
        tx.commit()?;
        Ok(completion)
    }).ok_or("database unavailable")?;
    let completion = written.map_err(|error| match error {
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
        let original = Manifest::parse(r#"{"id":"review-reader","name":"Review reader","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["read-review"],"inputs":{"review":{"max_back":12,"sections":["finance"]}}}"#).unwrap();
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
        let original = Manifest::parse(r#"{"id":"source-example","name":"Source example","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["source-tasks"],"source_tasks":[{"id":"search","label":"Find public references","source":"public-search"}]}"#).unwrap();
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
        let original = Manifest::parse(r#"{"id":"device","name":"Device","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["use-ble","write-measurement-drafts"],"ble":{"profiles":[{"id":"device","service":"00000001-0000-1000-8000-00805f9b34fb","write":"00000002-0000-1000-8000-00805f9b34fb","notify":"00000003-0000-1000-8000-00805f9b34fb","name_prefixes":["Device"]}]}}"#).unwrap();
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
        let original = Manifest::parse(r#"{"id":"file-example","name":"File example","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["file-tasks"],"file_tasks":[{"id":"note","label":"Read note","extensions":["txt"],"max_bytes":8192}]}"#).unwrap();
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
        let original = Manifest::parse(r#"{"id":"agent-test","name":"Agent","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["assistant-tools","read-today","model-tasks"],"agent_contexts":[{"id":"day","label":"Day","kind":"today-summary"}],"model_tasks":[{"id":"reflect","label":"Reflect","instructions":"Summarize.","input":[],"output":[{"name":"summary","type":"text"}],"max_output_tokens":128}]}"#).unwrap();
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
        let original = Manifest::parse(r#"{"id":"model-test","name":"Model","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["model-tasks"],"model_tasks":[{"id":"reflect","label":"Reflect","instructions":"Summarize.","input":[{"name":"note","type":"text"}],"output":[{"name":"summary","type":"text"}],"max_output_tokens":128}]}"#).unwrap();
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
        let narrow = Manifest::parse(r#"{"id":"provider","name":"Provider","version":"1.0.0","api":"4","slots":[],"permissions":["publish-services"],"services":[{"id":"count","version":"1.0.0","label":"Count","input":[],"output":[{"name":"count","type":"integer"}]}]}"#).unwrap();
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
        let narrow = Manifest::parse(r#"{"id":"observer","name":"Observer","version":"1.0.0","api":"4","slots":[],"permissions":["observe-events"],"subscriptions":["record-confirmed"]}"#).unwrap();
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
        let narrow = Manifest::parse(r#"{"id":"records-reader","name":"Records","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["read-records"],"inputs":{"records":{"days":30,"kinds":["meal"]}}}"#).unwrap();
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
        let narrow = Manifest::parse(r#"{"id":"history","name":"History","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["read-portfolio-history"],"inputs":{"portfolio_history_days":30}}"#).unwrap();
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
        let budget = Manifest::parse(r#"{"id":"scoped-draft","name":"Scoped draft","version":"1.0.0","api":"4","slots":["today-cards"],"permissions":["propose-records"],"draft_kinds":["budget"]}"#).unwrap();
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
