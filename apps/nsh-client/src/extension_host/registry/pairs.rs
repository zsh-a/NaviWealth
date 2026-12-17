//! Owner-approved reads between two extension namespaces. The declaration
//! and exact pair decision are stored together; storage is never shared.
use crate::{
    extension_host::{
        append_audit, audit_changed, clear, forget_inputs, get, installed, revise,
        storage::{events, publications},
        with_db,
    },
    infrastructure::clock,
};
use navi_extensions::{
    Dependency, EventInput, Fact, Manifest, Permission, Scope, SharedInput, SharedKind,
    check_dependency_graph,
};
use navi_health::meal::Day;
use nsh_core::prelude::*;
use rusqlite::{OptionalExtension, params};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairDecision {
    pub reader: String,
    pub dependency: Dependency,
    pub granted: bool,
}

pub(in crate::extension_host) fn decision(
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
pub(in crate::extension_host) fn decisions_in(
    c: &rusqlite::Connection,
    manifest: &Manifest,
) -> rusqlite::Result<Vec<(Dependency, bool)>> {
    manifest
        .dependencies
        .iter()
        .map(|dep| Ok((dep.clone(), decision(c, &manifest.id, dep)?)))
        .collect()
}
#[derive(Clone, Default)]
struct PairRevision(u64);

pub(in crate::extension_host) fn decisions(manifest: &Manifest) -> Vec<(Dependency, bool)> {
    if manifest.dependencies.is_empty() {
        return Vec::new();
    }
    global::<PairRevision>().with(|_| ());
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
pub(in crate::extension_host) fn store_decisions(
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
    global::<PairRevision>().update(|revision| revision.0 += 1);
    audit_changed();
    Ok(())
}
pub(in crate::extension_host) fn invalidate_reader(id: &str) {
    revise(id);
    forget_inputs(id);
    clear(id);
}
pub(in crate::extension_host) fn check_candidate(manifest: &Manifest) -> Result<(), String> {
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
pub(in crate::extension_host) fn snapshot(
    manifest: &Manifest,
    scope: &Scope,
) -> Option<Vec<SharedInput>> {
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
            let provider = get(&dep.provider).filter(|ext| ext.enabled)?;
            if !crate::extension_host::capabilities::services::available(&dep, &provider) {
                return None;
            }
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
                let mut available = publications::published_facts(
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
                // A selected nonfinance detail receives named shared kinds,
                // not the provider's event history. The exact selected event
                // travels separately through RecordInput with its pair grant.
                let all = if scope.is_nonfinance_record() {
                    None
                } else {
                    Some(events::visible_snapshot())
                };
                dep.record_kinds
                    .iter()
                    .map(|id| {
                        let kind = kinds.iter().find(|kind| &kind.kind.id == id)?.kind.clone();
                        let rows = all
                            .iter()
                            .flat_map(|snapshot| snapshot.iter())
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
                            .take(4097)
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

#[cfg(test)]
mod projection_tests {
    use super::*;
    use crate::{extension_host::inputs as ext_inputs, infrastructure::database as db};
    use navi_extensions::{EventValue, Package, RecordInput, RecordKind, StoredEvent, ValueSpec};
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;
    use std::rc::Rc;

    #[component]
    fn SelectedEventProbe() -> impl IntoElement {
        db::open().unwrap();
        let provider = Package::from_source_json(br#"{
            "manifest":{"id":"provider","name":"Provider","version":"1.0.0","api":"4","slots":["record-details"],
                "permissions":["write-events"],"owner_defined_kinds":true,"inputs":{"events_days":1},
                "record_kinds":[{"id":"water","name":"Current water","value":{"type":"quantity","unit":"cups","step":1}}]},
            "script":"export function Contribution() {}"}"#).unwrap();
        let reader = Package::from_source_json(br#"{
            "manifest":{"id":"reader","name":"Reader","version":"1.0.0","api":"4","slots":["record-details"],
                "display":{"icon":"heart","keywords":["wellness"]},
                "permissions":["write-events","read-finance"],"inputs":{"events_days":1,"transactions_days":1},
                "record_kinds":[{"id":"other","name":"Other","value":{"type":"occurrence"}}],
                "dependencies":[{"provider":"provider","record_kinds":["water"],"events_days":1}]},
            "script":"export function Contribution() {}"}"#).unwrap();
        let extension = |package: Package| crate::extension_host::Extension {
            granted: package.manifest.permissions.clone(),
            package: Rc::new(package),
            enabled: true,
        };
        crate::extension_host::registry().set(crate::extension_host::Registry(vec![
            extension(provider.clone()),
            extension(reader.clone()),
        ]));
        let today = clock::today();
        use crate::extension_host::{
            queries::query_sources, storage::publications::storage_changed,
        };
        let sources = query_sources::package_sources(&get("reader").unwrap());
        let domain = query_sources::revision(sources);
        let stamp = || query_sources::stamp(&reader.manifest, sources, domain);
        let display = crate::extension_host::registry::store::display(&reader.manifest);
        assert_eq!(display.icon, Some(navi_extensions::ExtensionIcon::Heart));
        assert_eq!(display.keywords, ["wellness"]);
        let original = stamp();
        storage_changed("unrelated");
        assert_eq!(stamp(), original);
        storage_changed("reader");
        let local = stamp();
        assert!(local.0 > original.0);
        assert_eq!(local.1, original.1);
        storage_changed("provider");
        assert_eq!(stamp().0, local.0);
        assert!(stamp().1 > local.1);
        let old_kind = RecordKind {
            id: "water".into(),
            name: "Original water".into(),
            value: ValueSpec::Quantity {
                unit: "cups".into(),
                step: 1,
            },
            pinned: true,
        };
        let other_kind = RecordKind {
            id: "other".into(),
            name: "Other".into(),
            value: ValueSpec::Occurrence,
            pinned: true,
        };
        let custom = RecordKind {
            id: "owner-111111111111111111111111".into(),
            name: "Owner kind".into(),
            value: ValueSpec::Occurrence,
            pinned: false,
        };
        let first = "1".repeat(32);
        let second = "2".repeat(32);
        let old = "3".repeat(32);
        let future = "4".repeat(32);
        let custom_id = "5".repeat(32);
        let own = "6".repeat(32);
        let dep = reader.manifest.dependencies[0].clone();
        with_db(|c| {
            store_decisions(c, "reader", &[(dep.clone(), true)])?;
            c.execute(
                "INSERT INTO ext_event_kinds VALUES('provider',?1,?2)",
                params![
                    custom.id,
                    serde_json::to_string(&navi_extensions::OwnerKind {
                        kind: custom.clone(),
                        archived: false,
                        custom: true
                    })
                    .unwrap()
                ],
            )?;
            for (id, owner, day, kind, value) in [
                (
                    &first,
                    "provider",
                    today,
                    &old_kind,
                    EventValue::Quantity(2),
                ),
                (
                    &second,
                    "provider",
                    today,
                    &old_kind,
                    EventValue::Quantity(4),
                ),
                (
                    &old,
                    "provider",
                    today.plus_days(-1),
                    &old_kind,
                    EventValue::Quantity(3),
                ),
                (
                    &future,
                    "provider",
                    today.plus_days(1),
                    &old_kind,
                    EventValue::Quantity(1),
                ),
                (
                    &custom_id,
                    "provider",
                    today,
                    &custom,
                    EventValue::Occurrence,
                ),
                (&own, "reader", today, &other_kind, EventValue::Occurrence),
            ] {
                let event = StoredEvent {
                    id: id.clone(),
                    extension_id: owner.into(),
                    extension_name: owner.into(),
                    kind: kind.clone(),
                    day: day.to_string(),
                    at_ms: 1000,
                    value,
                };
                c.execute(
                    "INSERT INTO ext_events VALUES(?1,?2,?3)",
                    params![id, owner, serde_json::to_string(&event).unwrap()],
                )?;
            }
            Ok(())
        })
        .unwrap();
        events::load().unwrap();
        let own_scope = |id: &str| Scope::Event {
            owner: "provider".into(),
            id: id.into(),
        };
        let scoped = own_scope(&first);
        let all = snapshot(&reader.manifest, &Scope::Today).unwrap();
        assert_eq!(all[0].records[0].events.len(), 2);
        let series = snapshot(&reader.manifest, &scoped).unwrap();
        assert_eq!(series[0].records[0].kind.name, "Current water");
        assert!(series[0].records[0].events.is_empty());
        for scope in [
            Scope::Meal { id: "meal".into() },
            Scope::Body {
                day: today.to_string(),
            },
            Scope::Garmin {
                day: today.to_string(),
            },
        ] {
            assert!(
                snapshot(&reader.manifest, &scope).unwrap()[0].records[0]
                    .events
                    .is_empty()
            );
        }
        let selected = ext_inputs::build(
            &reader.manifest,
            &reader.manifest.permissions,
            scoped.clone(),
        );
        assert!(
            selected.events.is_none()
                && selected.transactions.is_none()
                && selected.health.is_none()
        );
        let Some(RecordInput::Event {
            id,
            owner,
            day,
            kind,
            value,
            ..
        }) = selected.record
        else {
            panic!("missing selected event")
        };
        assert_eq!(id, first);
        assert_eq!(owner, "provider");
        assert_eq!(day, today.to_string());
        assert_eq!(
            kind, old_kind,
            "use the immutable stored label, not renamed definition"
        );
        assert_eq!(value, EventValue::Quantity(2));
        // A pair's one-day declaration means today only; the owner's own
        // legacy event read window includes yesterday.
        for id in [&old, &future, &custom_id] {
            assert!(
                ext_inputs::build(
                    &reader.manifest,
                    &reader.manifest.permissions,
                    own_scope(id)
                )
                .record
                .is_none()
            );
        }
        assert!(
            ext_inputs::build(&provider.manifest, &[], own_scope(&old))
                .record
                .is_some()
        );
        assert!(
            ext_inputs::build(&provider.manifest, &[], own_scope(&custom_id))
                .record
                .is_some()
        );
        assert!(
            ext_inputs::build(&provider.manifest, &[], own_scope(&future))
                .record
                .is_none()
        );
        assert!(
            ext_inputs::build(
                &reader.manifest,
                &reader.manifest.permissions,
                Scope::Event {
                    owner: "reader".into(),
                    id: first.clone()
                }
            )
            .record
            .is_none()
        );

        set_pair_granted("reader", &dep, false).unwrap();
        assert!(snapshot(&reader.manifest, &scoped).is_none());
        assert!(
            ext_inputs::build(
                &reader.manifest,
                &reader.manifest.permissions,
                scoped.clone()
            )
            .record
            .is_none()
        );
        set_pair_granted("reader", &dep, true).unwrap();
        crate::extension_host::registry().update(|r| r.0[0].enabled = false);
        assert!(
            ext_inputs::build(&reader.manifest, &reader.manifest.permissions, scoped)
                .record
                .is_none()
        );
        text("Selected event projection checked")
    }

    #[test]
    fn selected_event_has_exact_pair_scope_and_immutable_kind() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<SelectedEventProbe>())).unwrap();
        app.wait_for("Selected event projection checked").unwrap();
    }
}
