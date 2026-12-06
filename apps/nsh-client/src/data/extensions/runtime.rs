//! Foreground contribution snapshots. One queued invocation per slot/scope,
//! and at most one running invocation per package; only accepted outputs can
//! replace private storage. A later snapshot or lifecycle invalidates the old
//! result before it becomes visible.
use super::{
    activity_changed, audit, clock, disable, get, host, installed, pairs, revision, save_storage,
    storage, tasks, with_db,
};
use crate::{data::ext_inputs, domain::meal::Day};
use navi_extensions::{
    ExtError, Fact, Inputs, Outputs, Permission, Scope, SharedInput, Slot, Suggestion, View,
};
use nsh_core::prelude::*;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    rc::Rc,
};

#[derive(Clone, PartialEq)]
struct RunKey {
    inputs: Inputs,
    grants: Vec<Permission>,
}
#[derive(Clone)]
struct Work {
    id: String,
    slot: Slot,
    key: RunKey,
    lifecycle: (u64, u64),
    ticket: u64,
    mount: Option<MountedSlot>,
}
#[derive(Default)]
struct Queue {
    latest: HashMap<(String, Slot), Work>,
    pending: VecDeque<Work>,
    running: HashMap<String, u64>,
}
thread_local! {
    static QUEUE: RefCell<Queue> = RefCell::new(Queue::default());
    static TICKET: Cell<u64> = const { Cell::new(0) };
}
#[derive(Clone, Default, PartialEq)]
struct Results(Vec<(String, Slot, Scope, Outputs)>);
fn results() -> Signal<Results> {
    global::<Results>()
}
/// One UI owner of a scoped foreground invocation. The owner may survive a
/// native sheet's exit animation; active() is the requested selection, not
/// whether its old view still exists. Only this lease may release its runs.
#[derive(Clone)]
pub struct MountedSlot(Rc<MountState>);
struct MountState {
    id: u64,
    scope: Rc<dyn Fn() -> Scope>,
    active: Rc<dyn Fn() -> bool>,
    live: Cell<bool>,
    results: Signal<Results>,
}

impl MountedSlot {
    pub fn new(scope: impl Fn() -> Scope + 'static, active: impl Fn() -> bool + 'static) -> Self {
        Self(Rc::new(MountState {
            id: next_ticket(),
            scope: Rc::new(scope),
            active: Rc::new(active),
            live: Cell::new(true),
            results: results(),
        }))
    }

    fn active(&self) -> bool {
        self.0.live.get() && (self.0.active)()
    }

    fn matches(&self, scope: &Scope) -> bool {
        self.active() && &(self.0.scope)() == scope
    }

    pub fn owns(&self, id: &str, slot: Slot, scope: &Scope) -> bool {
        self.matches(scope)
            && QUEUE.with(|q| {
                q.borrow()
                    .latest
                    .get(&(id.to_owned(), slot))
                    .is_some_and(|work| {
                        work.mount
                            .as_ref()
                            .is_some_and(|mount| mount.0.id == self.0.id)
                    })
            })
    }

    pub fn refresh(&self, slot: Slot, only: Option<&str>) {
        if self.active() {
            request(slot, (self.0.scope)(), only, Some(self.clone()));
        } else {
            self.release();
        }
    }

    pub fn dispose(&self) {
        self.0.live.set(false);
        self.release();
    }

    fn release(&self) {
        // No lookup through the disposing UI owner's context: capture the
        // root result signal while mounted, and tolerate root disposal.
        untracked(|| {
            let released = QUEUE.with(|q| {
                let mut q = q.borrow_mut();
                let owned = |work: &Work| {
                    work.mount
                        .as_ref()
                        .is_some_and(|mount| mount.0.id == self.0.id)
                };
                let keys = q
                    .latest
                    .iter()
                    .filter(|(_, work)| owned(work))
                    .map(|(key, _)| key.clone())
                    .collect::<Vec<_>>();
                q.latest.retain(|_, work| !owned(work));
                q.pending.retain(|work| !owned(work));
                keys
            });
            if !released.is_empty()
                && let Some(mut current) = self.0.results.try_get()
            {
                current
                    .0
                    .retain(|(id, slot, _, _)| !released.contains(&(id.clone(), *slot)));
                self.0.results.try_set(current);
            }
        });
    }
}

fn next_ticket() -> u64 {
    TICKET.with(|t| {
        let next = t.get() + 1;
        t.set(next);
        next
    })
}
pub(super) fn forget_inputs(id: &str) {
    QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        q.latest.retain(|(owner, _), _| owner != id);
        q.pending.retain(|w| w.id != id);
    });
}
pub(super) fn clear(id: &str) {
    results().update(|r| r.0.retain(|(owner, _, _, _)| owner != id));
}
pub(super) fn reset() {
    QUEUE.with(|q| *q.borrow_mut() = Queue::default());
    results().set(Results::default());
}

pub fn request_slot(slot: Slot, scope: Scope, only: Option<&str>) {
    request(slot, scope, only, None);
}

fn request(slot: Slot, scope: Scope, only: Option<&str>, mount: Option<MountedSlot>) {
    for ext in installed() {
        if !ext.enabled
            || !ext.ready
            || !ext.manifest().slots.contains(&slot)
            || only.is_some_and(|id| id != ext.manifest().id)
        {
            continue;
        }
        let id = ext.manifest().id.clone();
        let Some(shared) = pairs::snapshot(ext.manifest(), &scope) else {
            suspend_slot(&id, slot);
            continue;
        };
        let mut inputs = ext_inputs::build(ext.manifest(), &ext.granted, scope.clone());
        inputs.shared = shared;
        // A RecordDetails declaration predates typed health/event details.
        // Do not run an unrelated finance-only script on a redacted object.
        // New scopes require a real, exact authorized selected record.
        if scope.is_nonfinance_record() && inputs.record.is_none() {
            suspend_slot(&id, slot);
            continue;
        }
        let key = RunKey {
            inputs,
            grants: ext.granted,
        };
        untracked(|| enqueue(id, slot, key, mount.clone()));
    }
}
fn suspend_slot(id: &str, slot: Slot) {
    untracked(|| {
        QUEUE.with(|q| {
            let mut q = q.borrow_mut();
            q.latest.remove(&(id.to_owned(), slot));
            q.pending.retain(|w| w.id != id || w.slot != slot);
        });
        if results()
            .with_untracked(|r| r.0.iter().any(|(owner, s, _, _)| owner == id && *s == slot))
        {
            results().update(|r| r.0.retain(|(owner, s, _, _)| owner != id || *s != slot));
        }
    });
}
fn enqueue(id: String, slot: Slot, key: RunKey, mount: Option<MountedSlot>) {
    let changed = QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        let identity = (id.clone(), slot);
        if q.latest.get(&identity).is_some_and(|w| {
            w.key == key
                && w.lifecycle == revision(&id)
                && w.mount.as_ref().map(|m| m.0.id) == mount.as_ref().map(|m| m.0.id)
        }) {
            return false;
        }
        let work = Work {
            id: id.clone(),
            slot,
            key,
            lifecycle: revision(&id),
            ticket: next_ticket(),
            mount,
        };
        q.latest.insert(identity, work.clone());
        q.pending.retain(|w| w.id != id || w.slot != slot);
        q.pending.push_back(work);
        true
    });
    if changed {
        results().update(|r| r.0.retain(|(owner, s, _, _)| owner != &id || *s != slot));
        dispatch(&id);
    }
}
fn valid(work: &Work) -> bool {
    revision(&work.id) == work.lifecycle
        && work
            .mount
            .as_ref()
            .is_none_or(|mount| mount.matches(&work.key.inputs.scope))
        && QUEUE.with(|q| {
            q.borrow()
                .latest
                .get(&(work.id.clone(), work.slot))
                .is_some_and(|w| w.ticket == work.ticket)
        })
        && untracked(|| {
            get(&work.id).is_some_and(|ext| ext.enabled && ext.ready && matches_current(&ext, work))
        })
}
fn matches_current(ext: &super::Extension, work: &Work) -> bool {
    if ext.granted != work.key.grants {
        return false;
    }
    let Some(shared) = pairs::snapshot(ext.manifest(), &work.key.inputs.scope) else {
        return false;
    };
    let mut inputs = ext_inputs::build(ext.manifest(), &ext.granted, work.key.inputs.scope.clone());
    inputs.shared = shared;
    inputs == work.key.inputs
}
fn dispatch(id: &str) {
    let next = QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        if q.running.contains_key(id) {
            return None;
        }
        let index = q.pending.iter().position(|w| w.id == id)?;
        let work = q.pending.remove(index)?;
        q.running.insert(id.into(), work.ticket);
        Some(work)
    });
    let Some(work) = next else {
        return;
    };
    if !valid(&work) {
        finish(&work);
        return;
    }
    let Ok(private) = storage(id) else {
        audit(id, "storage-failed");
        finish(&work);
        return;
    };
    let mut inputs = work.key.inputs.clone();
    inputs.storage = private;
    let shared_grants = untracked(|| {
        get(id)
            .map(|ext| {
                pairs::decisions(ext.manifest())
                    .into_iter()
                    .filter(|(_, on)| *on)
                    .map(|(dep, _)| dep.provider)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });
    let reply = host().run_scoped(
        id,
        work.slot.entry(),
        inputs,
        &work.key.grants,
        &shared_grants,
    );
    tasks::spawn_app(async move {
        let reply = reply.await;
        if valid(&work) {
            match reply {
                Some(Ok(outputs)) => {
                    let persisted = outputs
                        .storage
                        .as_ref()
                        .is_none_or(|value| save_storage(&work.id, value).is_ok());
                    if persisted {
                        results().update(|r| {
                            r.0.retain(|(id, s, _, _)| id != &work.id || *s != work.slot);
                            r.0.push((
                                work.id.clone(),
                                work.slot,
                                work.key.inputs.scope.clone(),
                                outputs,
                            ));
                        });
                        audit(&work.id, "ran");
                    } else {
                        audit(&work.id, "storage-failed");
                    }
                }
                Some(Err(ExtError::Disabled)) => {
                    let _ = disable(&work.id);
                    audit(&work.id, "runtime-disabled");
                }
                Some(Err(ExtError::DependencyUnavailable)) => {}
                _ => audit(&work.id, "run-failed"),
            }
        }
        finish(&work);
    });
}
fn finish(work: &Work) {
    QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        if q.running.get(&work.id) == Some(&work.ticket) {
            q.running.remove(&work.id);
        }
    });
    dispatch(&work.id);
    activity_changed();
}

/// The currently accepted scoped result identity, used by host controls.
pub fn accepted_ticket(id: &str, slot: Slot, scope: &Scope) -> Option<u64> {
    let work = QUEUE.with(|q| q.borrow().latest.get(&(id.to_owned(), slot)).cloned())?;
    if &work.key.inputs.scope != scope
        || !valid(&work)
        || !results().with(|r| {
            r.0.iter()
                .any(|(owner, s, context, _)| owner == id && *s == slot && context == scope)
        })
    {
        return None;
    }
    Some(work.ticket)
}
pub fn storage_changed(id: &str) {
    let mut contexts = QUEUE.with(|q| {
        q.borrow()
            .latest
            .values()
            .filter(|w| w.id == id)
            .map(|w| {
                (
                    w.ticket,
                    w.slot,
                    w.key.inputs.scope.clone(),
                    w.mount.clone(),
                )
            })
            .collect::<Vec<_>>()
    });
    contexts.sort_by_key(|(ticket, _, _, _)| *ticket);
    forget_inputs(id);
    clear(id);
    for (_, slot, scope, mount) in contexts {
        if mount.as_ref().is_none_or(|mount| mount.matches(&scope)) {
            untracked(|| request(slot, scope, Some(id), mount));
        }
    }
    activity_changed();
}
/// Provider facts only: never read another scope or an old dependency input.
pub(super) fn published_facts(id: &str, scope: &Scope, expected: &[SharedInput]) -> Vec<Fact> {
    published_facts_checked(id, scope, expected).unwrap_or_default()
}

pub(super) fn published_facts_checked(
    id: &str,
    scope: &Scope,
    expected: &[SharedInput],
) -> Option<Vec<Fact>> {
    let slot = if matches!(scope, Scope::Review { .. }) {
        Slot::ReviewSections
    } else {
        Slot::TodayCards
    };
    let work = QUEUE.with(|q| q.borrow().latest.get(&(id.to_owned(), slot)).cloned());
    let ext = get(id)?;
    let mut inputs = ext_inputs::build(ext.manifest(), &ext.granted, scope.clone());
    inputs.shared = expected.to_vec();
    if work.as_ref().is_none_or(|work| {
        work.key.inputs != inputs
            || work.key.grants != ext.granted
            || revision(id) != work.lifecycle
    }) {
        return None;
    }
    results().with(|r| {
        r.0.iter()
            .find(|(owner, s, context, _)| owner == id && *s == slot && context == scope)
            .map(|(_, _, _, out)| out.facts.clone())
    })
}
fn visible(ext: &super::Extension, slot: Slot, scope: &Scope) -> bool {
    let id = &ext.manifest().id;
    let work = QUEUE.with(|q| q.borrow().latest.get(&(id.clone(), slot)).cloned());
    work.is_some_and(|work| {
        &work.key.inputs.scope == scope
            && work.mount.as_ref().is_none_or(|mount| mount.matches(scope))
            && revision(id) == work.lifecycle
            && matches_current(ext, &work)
    })
}

pub fn scoped_views(slot: Slot, scope: &Scope, only: Option<&str>) -> Vec<(String, String, View)> {
    let results = results().get();
    installed()
        .into_iter()
        .filter(|e| {
            e.enabled
                && e.ready
                && only.is_none_or(|id| id == e.manifest().id)
                && visible(e, slot, scope)
        })
        .flat_map(|ext| {
            let id = &ext.manifest().id;
            let name = &ext.manifest().name;
            results
                .0
                .iter()
                .find(|(owner, s, context, _)| owner == id && *s == slot && context == scope)
                .into_iter()
                .flat_map(|(_, _, _, out)| {
                    out.views
                        .iter()
                        .map(|v| (id.clone(), name.clone(), v.view.clone()))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
fn facts_for(scope: Option<&Scope>) -> Vec<(String, String, Fact)> {
    let results = results().get();
    let mut result = Vec::new();
    for ext in installed()
        .into_iter()
        .filter(|e| e.enabled && e.ready && e.granted.contains(&Permission::PublishFacts))
    {
        let id = &ext.manifest().id;
        let name = &ext.manifest().name;
        // Selected-period output wins over a general Today fact with the same identity.
        let mut own = Vec::<Fact>::new();
        for slot in [Slot::TodayCards, Slot::ReviewSections] {
            for (_, _, _, out) in results.0.iter().filter(|(owner, s, context, _)| {
                owner == id
                    && *s == slot
                    && (slot == Slot::TodayCards || scope.is_none_or(|wanted| wanted == context))
                    && visible(&ext, slot, context)
            }) {
                for f in &out.facts {
                    own.retain(|old| old.id != f.id);
                    own.push(f.clone());
                }
            }
        }
        result.extend(own.into_iter().map(|f| (id.clone(), name.clone(), f)));
    }
    result
}
pub fn facts() -> Vec<(String, String, Fact)> {
    facts_for(None)
}
pub fn facts_for_period(from: Day, to: Day) -> Vec<(String, String, Fact)> {
    let scope = Scope::Review {
        from: from.to_string(),
        to: to.to_string(),
    };
    request_slot(Slot::ReviewSections, scope.clone(), None);
    facts_for(Some(&scope))
}
/// A reading waits until each granted provider has settled for the selected
/// range; a successful empty result and a failed provider both settle.
pub fn review_pending(from: Day, to: Day) -> bool {
    let scope = Scope::Review {
        from: from.to_string(),
        to: to.to_string(),
    };
    global::<super::Activity>().get();
    request_slot(Slot::TodayCards, Scope::Today, None);
    request_slot(Slot::ReviewSections, scope.clone(), None);
    installed()
        .into_iter()
        .filter(|ext| ext.enabled && ext.granted.contains(&Permission::PublishFacts))
        .any(|ext| {
            let id = &ext.manifest().id;
            [Slot::TodayCards, Slot::ReviewSections]
                .into_iter()
                .filter(|slot| ext.manifest().slots.contains(slot))
                .any(|slot| {
                    if !ext.ready {
                        return true;
                    }
                    if pairs::snapshot(
                        ext.manifest(),
                        if slot == Slot::TodayCards {
                            &Scope::Today
                        } else {
                            &scope
                        },
                    )
                    .is_none()
                    {
                        return false;
                    }
                    QUEUE.with(|q| {
                        let q = q.borrow();
                        q.latest.get(&(id.clone(), slot)).is_none_or(|work| {
                            q.running.get(id) == Some(&work.ticket)
                                || q.pending.iter().any(|queued| queued.ticket == work.ticket)
                        })
                    })
                })
        })
}
pub fn suggestions() -> Vec<(String, String, Suggestion)> {
    let results = results().get();
    global::<super::Activity>().with(|_| ());
    let Ok(dismissed) = with_db(|c| {
        let mut q = c.prepare("SELECT ext,key FROM ext_dismissals")?;
        q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<std::collections::HashSet<_>>>()
    }) else {
        return Vec::new();
    };
    installed()
        .into_iter()
        .filter(|e| e.enabled && e.ready && visible(e, Slot::TodaySuggestions, &Scope::Today))
        .flat_map(|ext| {
            let id = &ext.manifest().id;
            let name = &ext.manifest().name;
            results
                .0
                .iter()
                .find(|(owner, s, _, _)| owner == id && *s == Slot::TodaySuggestions)
                .into_iter()
                .flat_map(|(_, _, _, o)| {
                    o.suggestions
                        .iter()
                        .filter(|s| !dismissed.contains(&(id.clone(), s.key.clone())))
                        .map(|s| (id.clone(), name.clone(), s.clone()))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
pub fn dismiss_suggestion(id: &str, key: &str) -> Result<(), String> {
    if !untracked(suggestions)
        .iter()
        .any(|(owner, _, item)| owner == id && item.key == key)
    {
        return Err("Suggestion is no longer available".into());
    }
    with_db(|c| {
        let tx = c.unchecked_transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO ext_dismissals VALUES(?1,?2,?3)",
            rusqlite::params![id, key, clock::now_ms()],
        )?;
        tx.execute("DELETE FROM ext_dismissals WHERE ext=?1 AND rowid NOT IN (SELECT rowid FROM ext_dismissals WHERE ext=?1 ORDER BY rowid DESC LIMIT 128)",[id])?;
        super::append_audit(&tx, id, "suggestion-dismissed")?;
        tx.commit()
    })?;
    activity_changed();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_extensions::Package;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;
    use std::rc::Rc;

    #[component]
    fn GuardProbe() -> impl IntoElement {
        super::super::db::open().unwrap();
        reset();
        let provider=Package::parse(br#"{"manifest":{"id":"provider","name":"Provider","version":"1","api":"1","slots":[],"permissions":["write-events"],"record_kinds":[{"id":"water","name":"Water","value":{"type":"occurrence"}}]},"script":""}"#).unwrap();
        let reader=Package::parse(br#"{"manifest":{"id":"reader","name":"Reader","version":"1","api":"1","slots":["today-cards"],"dependencies":[{"provider":"provider","record_kinds":["water"],"events_days":1}]},"script":"function today(){return {}}"}"#).unwrap();
        let dep = reader.manifest.dependencies[0].clone();
        let extension = |package: Package| super::super::Extension {
            granted: package.manifest.permissions.clone(),
            package: Rc::new(package),
            enabled: true,
            ready: true,
            check_failed: false,
        };
        super::super::registry().set(super::super::Registry(vec![
            extension(provider),
            extension(reader.clone()),
        ]));
        with_db(|c| pairs::store_decisions(c, "reader", &[(dep.clone(), true)])).unwrap();
        let mut inputs = ext_inputs::build(&reader.manifest, &[], Scope::Today);
        inputs.shared = pairs::snapshot(&reader.manifest, &Scope::Today).unwrap();
        let work = Work {
            id: "reader".into(),
            slot: Slot::TodayCards,
            key: RunKey {
                inputs,
                grants: Vec::new(),
            },
            lifecycle: revision("reader"),
            ticket: next_ticket(),
            mount: None,
        };
        QUEUE.with(|q| {
            q.borrow_mut()
                .latest
                .insert(("reader".into(), Slot::TodayCards), work.clone());
        });
        assert!(valid(&work));
        // An in-flight result is rechecked against durable access even if
        // a reactive effect has not yet advanced its work ticket.
        with_db(|c| {
            c.execute(
                "UPDATE ext_pair_grants SET granted=0 WHERE reader='reader'",
                [],
            )
            .map(drop)
        })
        .unwrap();
        assert!(!valid(&work));
        assert_eq!(revision("reader"), work.lifecycle);
        with_db(|c| {
            c.execute(
                "UPDATE ext_pair_grants SET granted=1 WHERE reader='reader'",
                [],
            )
            .map(drop)
        })
        .unwrap();
        assert!(valid(&work));
        super::super::registry().update(|r| r.0[0].enabled = false);
        assert!(!valid(&work));
        text("Stale pair output rejected")
    }

    async fn settled(id: &str) {
        for _ in 0..100 {
            if !QUEUE.with(|q| q.borrow().running.contains_key(id)) {
                return;
            }
            timer(std::time::Duration::from_millis(10)).await;
        }
        panic!("extension run did not settle");
    }

    #[component]
    fn MountProbe() -> impl IntoElement {
        super::super::db::open().unwrap();
        reset();
        tasks::mark_root();
        let status = signal("Waiting");
        let active = signal(true);
        let scope = signal(Scope::Settings);
        spawn(async move {
            let package = Package::parse(br#"{"manifest":{"id":"mount-probe","name":"Mount probe","version":"1","api":"1","slots":["settings"]},"script":"function settings(){return {views:[{slot:'settings',view:{type:'text',text:'Accepted result'}}],storage:{kept:true}};}"}"#).unwrap();
            super::super::activate(package.clone()).await.unwrap();
            super::super::registry().set(super::super::Registry(vec![super::super::Extension {
                package: Rc::new(package),
                enabled: true,
                ready: true,
                granted: vec![],
                check_failed: false,
            }]));
            let first = MountedSlot::new(move || scope.get(), move || active.get());
            first.refresh(Slot::Settings, None);
            let old = QUEUE.with(|q| {
                q.borrow()
                    .latest
                    .get(&("mount-probe".into(), Slot::Settings))
                    .unwrap()
                    .clone()
            });
            assert!(valid(&old));
            // Change selection before the reactive release runs: the actual
            // host reply is already queued, but neither storage nor view may
            // survive a covered/closed owner.
            scope.set(Scope::Page);
            assert!(!valid(&old));
            scope.set(Scope::Settings);
            active.set(false);
            assert!(!valid(&old));
            settled("mount-probe").await;
            assert!(storage("mount-probe").unwrap().is_empty());
            assert!(scoped_views(Slot::Settings, &Scope::Settings, None).is_empty());

            // Even if a new owner requests the identical scope before old
            // native cleanup, the old lease must not release the new ticket.
            let second = MountedSlot::new(|| Scope::Settings, || true);
            second.refresh(Slot::Settings, None);
            first.dispose();
            assert!(second.owns("mount-probe", Slot::Settings, &Scope::Settings));
            settled("mount-probe").await;
            assert_eq!(
                storage("mount-probe").unwrap().get("kept"),
                Some(&serde_json::json!(true))
            );
            assert_eq!(
                scoped_views(Slot::Settings, &Scope::Settings, None).len(),
                1
            );
            second.dispose();
            assert!(scoped_views(Slot::Settings, &Scope::Settings, None).is_empty());
            status.set("Mounted scope lifecycle checked");
        });
        text(move || status.get())
    }

    #[test]
    fn closing_a_mount_discards_real_late_storage_and_preserves_new_owner() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<MountProbe>())).unwrap();
        app.wait_for("Mounted scope lifecycle checked").unwrap();
    }

    #[test]
    fn a_pending_reader_cannot_accept_a_result_after_pair_or_provider_revocation() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<GuardProbe>())).unwrap();
        app.wait_for("Stale pair output rejected").unwrap();
    }
}
