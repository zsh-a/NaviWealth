//! Owner-approved reads between two extension namespaces. The declaration
//! and exact pair decision are stored together; storage is never shared.
use super::{
    Activity, activity_changed, append_audit, clear, events, forget_inputs, get, installed, revise,
    runtime, with_db,
};
use crate::{data::clock, domain::meal::Day};
use navi_extensions::{
    Dependency, EventInput, Fact, Manifest, Permission, Scope, SharedInput, SharedKind,
    check_dependency_graph,
};
use nsh_core::prelude::*;
use rusqlite::{OptionalExtension, params};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairDecision {
    pub reader: String,
    pub dependency: Dependency,
    pub granted: bool,
}

pub(super) fn decision(
    c: &rusqlite::Connection,
    reader: &str,
    dep: &Dependency,
) -> rusqlite::Result<bool> {
    let row: Option<(String, bool)> = c
        .query_row(
            "SELECT body,granted FROM ext_pair_grants WHERE reader=?1 AND provider=?2",
            params![reader, dep.provider],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(row.is_some_and(|(body, granted)| {
        granted && serde_json::from_str::<Dependency>(&body).is_ok_and(|saved| saved == *dep)
    }))
}
pub(super) fn decisions_in(
    c: &rusqlite::Connection,
    manifest: &Manifest,
) -> rusqlite::Result<Vec<(Dependency, bool)>> {
    manifest
        .dependencies
        .iter()
        .map(|dep| Ok((dep.clone(), decision(c, &manifest.id, dep)?)))
        .collect()
}
pub(super) fn decisions(manifest: &Manifest) -> Vec<(Dependency, bool)> {
    global::<Activity>().get();
    with_db(|c| decisions_in(c, manifest)).unwrap_or_else(|_| {
        manifest
            .dependencies
            .iter()
            .cloned()
            .map(|d| (d, false))
            .collect()
    })
}
pub fn outgoing(id: &str) -> Vec<PairDecision> {
    get(id)
        .map(|ext| {
            decisions(ext.manifest())
                .into_iter()
                .map(|(dependency, granted)| PairDecision {
                    reader: id.into(),
                    dependency,
                    granted,
                })
                .collect()
        })
        .unwrap_or_default()
}
pub fn incoming(id: &str) -> Vec<PairDecision> {
    installed()
        .into_iter()
        .flat_map(|ext| outgoing(&ext.manifest().id))
        .filter(|pair| pair.dependency.provider == id)
        .collect()
}
pub(super) fn store_decisions(
    c: &rusqlite::Connection,
    reader: &str,
    choices: &[(Dependency, bool)],
) -> rusqlite::Result<()> {
    c.execute("DELETE FROM ext_pair_grants WHERE reader=?1", [reader])?;
    for (dep, granted) in choices {
        let body = serde_json::to_string(dep).map_err(|_| rusqlite::Error::InvalidQuery)?;
        c.execute(
            "INSERT INTO ext_pair_grants VALUES(?1,?2,?3,?4)",
            params![reader, dep.provider, body, granted],
        )?;
    }
    Ok(())
}
pub fn set_pair_granted(reader: &str, dep: &Dependency, granted: bool) -> Result<(), String> {
    let ext = untracked(|| get(reader)).ok_or("Reader extension is not installed")?;
    if !ext.manifest().dependencies.contains(dep) {
        return Err("Dependency changed; review again".into());
    }
    if granted && untracked(|| get(&dep.provider)).is_none() {
        return Err("Install the provider before granting access".into());
    }
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        let body = serde_json::to_string(dep).map_err(|_| rusqlite::Error::InvalidQuery)?;
        tx.execute("INSERT INTO ext_pair_grants VALUES(?1,?2,?3,?4) ON CONFLICT(reader,provider) DO UPDATE SET body=excluded.body,granted=excluded.granted",params![reader,dep.provider,body,granted])?;
        append_audit(
            &tx,
            reader,
            if granted {
                "pair-granted"
            } else {
                "pair-revoked"
            },
        )?;
        append_audit(
            &tx,
            &dep.provider,
            if granted {
                "pair-granted"
            } else {
                "pair-revoked"
            },
        )?;
        tx.commit()
    })?;
    invalidate_reader(reader);
    activity_changed();
    Ok(())
}
pub(super) fn invalidate_reader(id: &str) {
    revise(id);
    forget_inputs(id);
    clear(id);
}
pub(super) fn check_candidate(manifest: &Manifest) -> Result<(), String> {
    let installed = untracked(installed);
    check_dependency_graph(
        installed
            .iter()
            .map(|ext| ext.manifest())
            .filter(|m| m.id != manifest.id)
            .chain([manifest]),
    )
}

/// Dependencies are required. A missing pair, provider, kind or requested
/// fact suspends the contribution without dispatching a script or providing
/// a partial snapshot. Recursive checks also suspend downstream readers.
pub(super) fn snapshot(manifest: &Manifest, scope: &Scope) -> Option<Vec<SharedInput>> {
    collect(manifest, scope, &mut Vec::new())
}
fn collect(
    manifest: &Manifest,
    scope: &Scope,
    visiting: &mut Vec<String>,
) -> Option<Vec<SharedInput>> {
    if visiting.contains(&manifest.id) || visiting.len() >= 32 {
        return None;
    }
    if manifest.dependencies.is_empty() {
        return Some(Vec::new());
    }
    visiting.push(manifest.id.clone());
    let result = (|| {
        let choices = decisions(manifest);
        let mut snapshots = Vec::new();
        for (dep, granted) in choices {
            if !granted {
                return None;
            }
            let provider = get(&dep.provider).filter(|ext| ext.enabled && ext.ready)?;
            let provider_shared = collect(provider.manifest(), scope, visiting)?;
            let facts = if dep.facts.is_empty() {
                Vec::new()
            } else {
                if !provider.granted.contains(&Permission::PublishFacts) {
                    return None;
                }
                let publication_scope = if matches!(scope, Scope::Review { .. })
                    && provider
                        .manifest()
                        .slots
                        .contains(&navi_extensions::Slot::ReviewSections)
                {
                    scope.clone()
                } else {
                    Scope::Today
                };
                let publication_shared = if &publication_scope == scope {
                    provider_shared.clone()
                } else {
                    collect(provider.manifest(), &publication_scope, visiting)?
                };
                let mut available = runtime::published_facts(
                    &dep.provider,
                    &publication_scope,
                    &publication_shared,
                );
                if let Scope::Review { from, to } = scope {
                    let from = from.parse::<Day>().ok()?;
                    let to = to.parse::<Day>().ok()?;
                    available.extend(
                        events::event_facts(from, to, to.days_since(from) < 7)
                            .into_iter()
                            .filter(|(id, _, _)| id == &dep.provider)
                            .map(|(_, _, f)| f),
                    );
                }
                dep.facts
                    .iter()
                    .map(|id| available.iter().find(|fact| &fact.id == id).cloned())
                    .collect::<Option<Vec<Fact>>>()?
            };
            let records = if let Some(days) = dep.events_days {
                let today = clock::today();
                let mut from = today.plus_days(1 - i32::from(days));
                let mut to = today;
                if let Scope::Review {
                    from: first,
                    to: last,
                } = scope
                {
                    from = from.max(first.parse().ok()?);
                    to = to.min(last.parse().ok()?);
                }
                let kinds = events::package_kinds(&dep.provider);
                let all = events::events();
                dep.record_kinds
                    .iter()
                    .map(|id| {
                        let kind = kinds.iter().find(|kind| &kind.kind.id == id)?.kind.clone();
                        let rows = all
                            .iter()
                            .filter(|event| {
                                event.extension_id == dep.provider
                                    && &event.kind_id == id
                                    && event.day >= from
                                    && event.day <= to
                                    && kind.value.accepts(event.value)
                            })
                            .map(|event| EventInput {
                                extension_id: event.extension_id.clone(),
                                kind_id: event.kind_id.clone(),
                                day: event.day.to_string(),
                                at_ms: event.at_ms,
                                value: event.value,
                            })
                            .collect::<Vec<_>>();
                        if rows.len() > 4096 {
                            return None;
                        }
                        Some(SharedKind { kind, events: rows })
                    })
                    .collect::<Option<Vec<_>>>()?
            } else {
                Vec::new()
            };
            snapshots.push(SharedInput {
                provider: dep.provider,
                version: provider.manifest().version.clone(),
                facts,
                records,
            });
        }
        Some(snapshots)
    })();
    visiting.pop();
    result
}

pub fn dependencies_available(id: &str) -> bool {
    let Some(ext) = get(id) else {
        return false;
    };
    // Detail status reports today's provider readiness; Review-specific facts
    // settle only in their selected period.
    snapshot(ext.manifest(), &Scope::Today).is_some()
}
