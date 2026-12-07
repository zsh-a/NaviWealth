//! Foreground contribution snapshots. One queued invocation per slot/scope,
//! and at most one running invocation per package; only accepted outputs can
//! replace private storage. A later snapshot or lifecycle invalidates the old
//! result before it becomes visible.
use super::{
    activity_changed, audit, clock, disable, effects, file_tasks, get, host, installed,
    model_tasks, pairs, revision, save_storage, services, source_tasks, storage, tasks, with_db,
};
use crate::{data::ext_inputs, domain::meal::Day};
use navi_extensions::{
    Control, ControlValue, Effect, ExtError, Fact, Inputs, Interaction, Outputs, Permission,
    PrivateDatabase, Scope, SharedInput, Slot, Suggestion, View,
};
use nsh_core::prelude::*;
use serde_json::{Map, Value};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    rc::Rc,
};

#[derive(Clone, PartialEq)]
struct RunKey {
    inputs: Inputs,
    grants: Vec<Permission>,
    native: NativeInputs,
    private: Result<Option<Rc<PrivateDatabase>>, String>,
    services: Result<Vec<services::ProviderSnapshot>, String>,
}
/// Native query dependencies are independent of the projected JS input.
/// Retaining Rc snapshots is cheap and catches category-only edits, net-zero
/// splits, price/FX updates and account state changes before accepting a result.
#[derive(Clone, Default, PartialEq)]
struct NativeInputs {
    ledger: Option<Rc<Vec<navi_finance::journal::Transaction>>>,
    portfolio: Option<PortfolioInputs>,
    valuation: Option<effects::ValuationFreshness>,
    historical_rates: Option<Rc<Vec<navi_finance::currency::FxRate>>>,
    valuation_snapshots: Option<u64>,
    records: Option<Rc<effects::RecordSnapshot>>,
    review: Option<Rc<effects::ReviewSnapshot>>,
    today: Option<Rc<navi_extensions::TodaySummary>>,
}
#[derive(Clone, PartialEq)]
struct PortfolioInputs {
    quote_refresh: navi_extensions::PortfolioQuoteRefresh,
    price_provenance_revision: u64,
    market_days: crate::data::clock::MarketDays,
    bindings: Vec<navi_finance::catalog::SecurityBinding>,
    accounts: Rc<Vec<navi_finance::account::Account>>,
    archived: Rc<Vec<navi_finance::account::Account>>,
    purposes: Rc<
        std::collections::BTreeMap<
            navi_finance::account::Account,
            navi_finance::account::AccountPurpose,
        >,
    >,
    checks: Rc<Vec<navi_finance::repository::BalanceCheck>>,
    holdings: Rc<navi_finance::holdings::Book>,
    rates: Rc<Vec<navi_finance::currency::FxRate>>,
}
#[derive(Clone)]
struct Work {
    id: String,
    slot: Slot,
    key: RunKey,
    lifecycle: (u64, u64),
    ticket: u64,
    mount: Option<MountedSlot>,
    action: Option<ActionRun>,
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
struct Results(Vec<(String, Slot, Scope, Accepted)>);
#[derive(Clone, PartialEq)]
struct Accepted {
    ticket: u64,
    outputs: Outputs,
    storage: Map<String, Value>,
    action_failed: bool,
    action_error: Option<String>,
}
fn results() -> Signal<Results> {
    global::<Results>()
}
#[derive(Clone, Default, PartialEq)]
struct QueueState(u64);
fn queue_changed() {
    global::<QueueState>().update(|state| state.0 += 1);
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
    // A covered page keeps its own state for Back, but not its execution lease.
    // A changed scope or disposed/replaced mount never inherits this data.
    observed_scope: RefCell<Option<Scope>>,
    state: RefCell<HashMap<(String, Slot), MountData>>,
}
struct MountData {
    lifecycle: (u64, u64),
    dependencies: Vec<(String, String)>,
    value: Map<String, Value>,
}

impl MountedSlot {
    pub fn new(scope: impl Fn() -> Scope + 'static, active: impl Fn() -> bool + 'static) -> Self {
        Self(Rc::new(MountState {
            id: next_ticket(),
            scope: Rc::new(scope),
            active: Rc::new(active),
            live: Cell::new(true),
            results: results(),
            observed_scope: RefCell::new(None),
            state: RefCell::new(HashMap::new()),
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
        let scope = (self.0.scope)();
        if self.0.observed_scope.borrow().as_ref() != Some(&scope) {
            self.0.state.borrow_mut().clear();
            self.0.observed_scope.replace(Some(scope.clone()));
        }
        if self.active() {
            request(slot, scope, only, Some(self.clone()));
        } else {
            self.release();
        }
    }

    pub fn dispose(&self) {
        self.0.live.set(false);
        self.0.state.borrow_mut().clear();
        self.release();
    }

    fn state(&self, work: &Work) -> Map<String, Value> {
        if !matches!(work.slot, Slot::Settings | Slot::ExtensionPage) {
            return Map::new();
        }
        self.0
            .state
            .borrow()
            .get(&(work.id.clone(), work.slot))
            .filter(|data| {
                data.lifecycle == work.lifecycle
                    && data
                        .dependencies
                        .iter()
                        .map(|(id, version)| (id, version))
                        .eq(work
                            .key
                            .inputs
                            .shared
                            .iter()
                            .map(|input| (&input.provider, &input.version)))
            })
            .map(|data| data.value.clone())
            .unwrap_or_default()
    }

    fn remember(&self, work: &Work, state: Map<String, Value>) {
        if matches!(work.slot, Slot::Settings | Slot::ExtensionPage)
            && self.matches(&work.key.inputs.scope)
        {
            self.0.state.borrow_mut().insert(
                (work.id.clone(), work.slot),
                MountData {
                    lifecycle: work.lifecycle,
                    dependencies: work
                        .key
                        .inputs
                        .shared
                        .iter()
                        .map(|input| (input.provider.clone(), input.version.clone()))
                        .collect(),
                    value: state,
                },
            );
        }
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

/// UI authorization separate from the host-owned Today/Review fact requests.
/// Each action must still belong to the visible owner throughout its run.
#[derive(Clone)]
pub struct ActionOwner(Rc<ActionOwnerState>);
struct ActionOwnerState {
    live: Cell<bool>,
    epoch: Cell<u64>,
    observed: RefCell<Option<Scope>>,
    active: Rc<dyn Fn() -> bool>,
    scope: Rc<dyn Fn() -> Scope>,
}
impl ActionOwner {
    pub fn new(scope: impl Fn() -> Scope + 'static, active: impl Fn() -> bool + 'static) -> Self {
        Self(Rc::new(ActionOwnerState {
            live: Cell::new(true),
            epoch: Cell::new(0),
            observed: RefCell::new(None),
            active: Rc::new(active),
            scope: Rc::new(scope),
        }))
    }
    pub fn watch(&self) {
        if !self.0.live.get() {
            return;
        }
        let current = (self.0.active)().then(|| (self.0.scope)());
        if current != *self.0.observed.borrow() {
            self.0.observed.replace(current);
            self.0.epoch.set(self.0.epoch.get() + 1);
        }
    }
    pub fn dispose(&self) {
        self.0.live.set(false);
    }
    pub fn visible(&self, scope: &Scope) -> bool {
        self.0.live.get() && (self.0.active)() && &(self.0.scope)() == scope
    }
}
#[derive(Clone)]
pub struct ActionTarget {
    pub owner: ActionOwner,
    pub id: String,
    pub slot: Slot,
    pub scope: Scope,
    pub ticket: u64,
    pub action: String,
}
#[derive(Clone)]
struct ActionRun {
    target: ActionTarget,
    epoch: u64,
    storage: Map<String, Value>,
    payload: Option<Value>,
}
impl ActionRun {
    fn active(&self) -> bool {
        self.target.owner.0.epoch.get() == self.epoch
            && self.target.owner.visible(&self.target.scope)
    }
}

fn native_inputs(ext: &super::Extension, scope: &Scope) -> NativeInputs {
    use crate::data::finance;
    let general = matches!(
        scope,
        Scope::Today
            | Scope::Review { .. }
            | Scope::Settings
            | Scope::Page
            | Scope::Tab { .. }
            | Scope::Feature { .. }
    );
    use navi_extensions::EntryPointKind;
    let valuation =
        super::providers::granted_scope(ext, scope, EntryPointKind::ValuationMaintenance);
    let historical_rate =
        super::providers::granted_scope(ext, scope, EntryPointKind::HistoricalRate);
    let valuation_snapshots =
        super::providers::granted_scope(ext, scope, EntryPointKind::NetWorthSnapshots);
    let asset_history = super::providers::granted_scope(ext, scope, EntryPointKind::AssetHistory);
    let portfolio = valuation
        || asset_history
        || (general
            && (ext.granted.contains(&Permission::ReadPortfolio)
                || ext.granted.contains(&Permission::ReadPortfolioHistory)))
        || (ext.granted.contains(&Permission::ReadPortfolio)
            && match scope {
                Scope::Account { .. } => ext.granted.contains(&Permission::ReadAccountDetails),
                Scope::Holding { .. } => ext.granted.contains(&Permission::ReadHoldingDetails),
                _ => false,
            });
    let spending = general
        && ext.granted.contains(&Permission::ReadFinance)
        && ext.manifest().inputs.transactions_days.is_some();
    let records = if general && ext.granted.contains(&Permission::ReadRecords) {
        effects::record_snapshot(ext.manifest(), scope).map(Rc::new)
    } else {
        None
    };
    let review = if ext.granted.contains(&Permission::ReadReview)
        && matches!(
            scope,
            Scope::Tab {
                tab: navi_extensions::PageTab::Review
            } | Scope::Page
                | Scope::Feature { .. }
        ) {
        effects::review_snapshot(ext.manifest()).map(Rc::new)
    } else {
        None
    };
    let today = (ext.granted.contains(&Permission::ReadToday)
        && matches!(
            scope,
            Scope::Today
                | Scope::Page
                | Scope::Feature { .. }
                | Scope::Tab {
                    tab: navi_extensions::PageTab::Today
                }
        ))
    .then(|| Rc::new(effects::today_snapshot()));
    NativeInputs {
        valuation: (valuation || historical_rate).then(effects::valuation_freshness),
        historical_rates: historical_rate.then(finance::rates_snapshot),
        valuation_snapshots: valuation_snapshots.then(crate::data::valuation::revision),
        today,
        records,
        review,
        ledger: (portfolio || spending).then(finance::transactions_snapshot),
        portfolio: portfolio.then(|| PortfolioInputs {
            quote_refresh: effects::portfolio_quote_refresh(),
            price_provenance_revision: crate::data::market::price_provenance_revision(),
            market_days: crate::data::clock::market_days(),
            bindings: crate::data::catalog::bindings(),
            accounts: finance::accounts_snapshot(),
            archived: finance::archived_accounts(),
            purposes: finance::purposes_snapshot(),
            checks: finance::checks_snapshot(),
            holdings: finance::holdings_snapshot(),
            rates: finance::rates_snapshot(),
        }),
    }
}

/// A declared database participates in the exact same accepted-result identity
/// as native inputs. Read once per invocation and retain its immutable copy
/// across all query rounds; revalidation detects edits before publishing.
fn private_snapshot(ext: &super::Extension) -> Result<Option<Rc<PrivateDatabase>>, String> {
    ext.manifest()
        .private_data
        .as_ref()
        .map(|schema| super::private_data::load(&ext.manifest().id, schema).map(Rc::new))
        .transpose()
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
            || ext.is_native_module()
            || !ext.manifest().slots.contains(&slot)
            || only.is_some_and(|id| id != ext.manifest().id)
        {
            continue;
        }
        let id = ext.manifest().id.clone();
        let Some(shared) = pairs::snapshot(ext.manifest(), &scope) else {
            if let Some(mount) = &mount {
                mount.0.state.borrow_mut().remove(&(id.clone(), slot));
            }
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
            native: native_inputs(&ext, &scope),
            private: private_snapshot(&ext),
            services: services::snapshot(ext.manifest()),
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
            action: None,
        };
        q.latest.insert(identity, work.clone());
        q.pending.retain(|w| w.id != id || w.slot != slot);
        q.pending.push_back(work);
        true
    });
    if changed {
        results().update(|r| r.0.retain(|(owner, s, _, _)| owner != &id || *s != slot));
        queue_changed();
        dispatch(&id);
    }
}
fn valid(work: &Work) -> bool {
    work.action.as_ref().is_none_or(ActionRun::active)
        && revision(&work.id) == work.lifecycle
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
    if ext.granted != work.key.grants
        || native_inputs(ext, &work.key.inputs.scope) != work.key.native
        || private_snapshot(ext) != work.key.private
        || services::snapshot(ext.manifest()) != work.key.services
    {
        return false;
    }
    let Some(shared) = pairs::snapshot(ext.manifest(), &work.key.inputs.scope) else {
        return false;
    };
    let mut inputs = ext_inputs::build(ext.manifest(), &ext.granted, work.key.inputs.scope.clone());
    inputs.shared = shared;
    inputs == work.key.inputs
}
/// The native external review keeps the original action lease. Its watcher
/// subscribes to these dependencies, while ordinary valid() remains a
/// synchronous immediate check before crossing a sandbox or durable write.
fn external_work_current(work: &Work, expected_storage: &Map<String, Value>) -> bool {
    global::<QueueState>().with(|_| ());
    global::<super::Activity>().with(|_| ());
    valid(work)
        && get(&work.id).is_some_and(|ext| matches_current(&ext, work))
        && storage(&work.id).is_ok_and(|current| &current == expected_storage)
}

fn audit_external(work: &Work, event: &'static str) {
    // Never re-create audit data from an invocation predating restore or
    // uninstall. A still-installed package may retain its discarded receipt.
    if work.lifecycle.0 == revision(&work.id).0 && get(&work.id).is_some() {
        audit(&work.id, event);
    }
}

/// Buttons are bound to the accepted result and the exact currently visible
/// owner, not a caller-supplied script/entry. A second tap cannot replay it.
pub fn run_action(target: &ActionTarget) -> Result<(), String> {
    untracked(|| {
        if super::external_busy() {
            return Err(crate::i18n::catalog::copy(
                "An extension task is already running.",
                "已有扩展任务正在运行。",
            )
            .into());
        }
        let stale = || {
            crate::i18n::catalog::copy(
                "This extension view has changed. Open its current view and try again.",
                "扩展页面已变更，请打开当前页面后重试。",
            )
            .to_owned()
        };
        if !target.owner.visible(&target.scope)
            || accepted_ticket(&target.id, target.slot, &target.scope) != Some(target.ticket)
        {
            return Err(stale());
        }
        let (accepted, payload) = results()
            .with(|r| {
                r.0.iter()
                    .find(|(owner, slot, scope, accepted)| {
                        owner == &target.id
                            && *slot == target.slot
                            && scope == &target.scope
                            && accepted.ticket == target.ticket
                    })
                    .and_then(|(_, _, _, accepted)| {
                        // The caller carries only action ID and ticket. The
                        // accepted tree is the sole source of its payload.
                        let payload = accepted
                            .outputs
                            .views
                            .iter()
                            .find_map(|v| v.view.button_payload(&target.action))?;
                        Some((accepted.clone(), payload.cloned()))
                    })
            })
            .ok_or_else(stale)?;
        let current = storage(&target.id)?;
        if current != accepted.storage {
            refresh_scope(&target.id, target.slot);
            return Err(stale());
        }
        let work = QUEUE
            .with(|q| {
                let mut q = q.borrow_mut();
                let identity = (target.id.clone(), target.slot);
                let mut work = q.latest.get(&identity)?.clone();
                work.ticket = next_ticket();
                work.action = Some(ActionRun {
                    target: target.clone(),
                    epoch: target.owner.0.epoch.get(),
                    storage: current,
                    payload,
                });
                q.latest.insert(identity, work.clone());
                q.pending.push_back(work.clone());
                Some(work)
            })
            .ok_or_else(stale)?;
        if accepted.action_failed {
            results().update(|r| {
                if let Some((_, _, _, accepted)) =
                    r.0.iter_mut().find(|(id, slot, scope, accepted)| {
                        id == &target.id
                            && *slot == target.slot
                            && scope == &target.scope
                            && accepted.ticket == target.ticket
                    })
                {
                    accepted.action_failed = false;
                    accepted.action_error = None;
                }
            });
        }
        // Keep the previous view visible while dispatching, but its old
        // ticket is no longer accepted by the button or control handlers.
        queue_changed();
        dispatch(&work.id);
        Ok(())
    })
}

fn refresh_scope(id: &str, slot: Slot) {
    let previous = QUEUE.with(|q| q.borrow().latest.get(&(id.to_owned(), slot)).cloned());
    if let Some(previous) = previous {
        suspend_slot(id, slot);
        if previous
            .mount
            .as_ref()
            .is_none_or(|mount| mount.matches(&previous.key.inputs.scope))
        {
            request(slot, previous.key.inputs.scope, Some(id), previous.mount);
        }
    }
}

fn still_current(work: &Work) -> bool {
    QUEUE.with(|q| {
        q.borrow()
            .latest
            .get(&(work.id.clone(), work.slot))
            .is_some_and(|latest| latest.ticket == work.ticket)
    })
}

fn restore_action_view(work: &Work) {
    let Some(action) = &work.action else { return };
    // A newer render or disposed page owns its own lifecycle. Never revive
    // an old mount. On a still-current owner, a failed/cancelled action may
    // return to its previously accepted render without rerunning the script.
    if !still_current(work) {
        return;
    }
    let mut previous = work.clone();
    previous.ticket = action.target.ticket;
    previous.action = None;
    if revision(&work.id) == work.lifecycle
        && previous
            .mount
            .as_ref()
            .is_none_or(|mount| mount.matches(&work.key.inputs.scope))
        && untracked(|| {
            get(&work.id).is_some_and(|ext| ext.enabled && ext.ready && matches_current(&ext, work))
        })
        && storage(&work.id).is_ok_and(|current| current == action.storage)
    {
        QUEUE.with(|q| {
            q.borrow_mut()
                .latest
                .insert((work.id.clone(), work.slot), previous)
        });
    } else {
        refresh_scope(&work.id, work.slot);
    }
}

const MAX_QUERY_ROUNDS: usize = 4;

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
        restore_action_view(&work);
        finish(&work);
        return;
    }
    let Ok(providers) = work.key.services.clone() else {
        audit(id, "effect-failed");
        restore_action_view(&work);
        finish(&work);
        return;
    };
    let Ok(database) = work.key.private.clone() else {
        audit(id, "private-data-failed");
        restore_action_view(&work);
        finish(&work);
        return;
    };
    let Ok(private) = storage(id) else {
        audit(id, "storage-failed");
        restore_action_view(&work);
        finish(&work);
        return;
    };
    if work
        .action
        .as_ref()
        .is_some_and(|action| action.storage != private)
    {
        restore_action_view(&work);
        finish(&work);
        return;
    }
    let mut inputs = work.key.inputs.clone();
    inputs.storage = private.clone();
    inputs.state = work
        .mount
        .as_ref()
        .map(|mount| mount.state(&work))
        .unwrap_or_default();
    let Some((manifest, shared_grants)) = untracked(|| {
        get(id).map(|ext| {
            let manifest = ext.manifest().clone();
            let shared = pairs::decisions(&manifest)
                .into_iter()
                .filter(|(_, on)| *on)
                .map(|(dep, _)| dep.provider)
                .collect::<Vec<_>>();
            (manifest, shared)
        })
    }) else {
        restore_action_view(&work);
        finish(&work);
        return;
    };
    tasks::spawn_app(async move {
        let mut event = work.action.as_ref().map(|action| Interaction::Action {
            id: action.target.action.clone(),
            payload: action.payload.clone(),
        });
        let mut reads = 0;
        let mut external_used = false;
        let mut failure = None;
        let mut failure_reason = None;
        let mut applied = false;
        let mut audited = false;
        // Every step is freshly sandboxed. Query storage and mount state are
        // staged only in memory; a cancelled, failed or superseded chain commits nothing.
        loop {
            if !valid(&work)
                || (external_used && lifecycle() != nsh_core::platform::Lifecycle::Active)
            {
                break;
            }
            let reply = if let Some(event) = event.take() {
                host().run_interaction(
                    &work.id,
                    work.slot,
                    inputs.clone(),
                    &work.key.grants,
                    &shared_grants,
                    event,
                )
            } else {
                host().run_scoped(
                    &work.id,
                    work.slot,
                    inputs.clone(),
                    &work.key.grants,
                    &shared_grants,
                )
            }
            .await;
            if !valid(&work)
                || (external_used && lifecycle() != nsh_core::platform::Lifecycle::Active)
            {
                break;
            }
            if !storage(&work.id).is_ok_and(|current| current == private) {
                failure = Some("storage-failed");
                break;
            }
            match reply {
                Some(Ok(mut outputs)) => {
                    if let Some(storage) = outputs.storage.take() {
                        inputs.storage = storage;
                    }
                    if let Some(state) = outputs.state.take() {
                        inputs.state = state;
                    }
                    match outputs.effect.take() {
                        Some(Effect::Query { id, query }) => {
                            if external_used || reads >= MAX_QUERY_ROUNDS {
                                failure = Some("effect-limit");
                                break;
                            }
                            reads += 1;
                            let result = effects::query(
                                &query,
                                &manifest,
                                &inputs,
                                database.as_deref(),
                                &providers,
                                &shared_grants,
                                effects::QuerySnapshots {
                                    review: work.key.native.review.as_deref(),
                                    records: work.key.native.records.as_deref(),
                                    today: work.key.native.today.as_deref(),
                                },
                            )
                            .await;
                            // A service query crosses a worker await. The
                            // reader lease, exact source snapshot and all
                            // pair/provider revisions must still authorize it
                            // before any result reaches the next sandbox.
                            if !valid(&work) {
                                break;
                            }
                            match result {
                                Ok(value) => {
                                    event = Some(Interaction::QueryResult {
                                        id,
                                        query: query.kind(),
                                        value,
                                    })
                                }
                                Err(_) => {
                                    failure = Some("effect-failed");
                                    break;
                                }
                            }
                        }
                        Some(Effect::Model { id, task, input }) => {
                            // A model task can only start from the original
                            // owner button, never a query continuation.
                            if work.action.is_none()
                                || reads != 0
                                || external_used
                                || inputs.storage != private
                                || !work.key.grants.contains(&Permission::ModelTasks)
                            {
                                failure = Some("model-task-failed");
                                break;
                            }
                            let Some(declared) = manifest.model_task(&task).cloned() else {
                                failure = Some("model-task-failed");
                                break;
                            };
                            external_used = true;
                            let source = crate::domain::extension_proposal::ExtensionReceipt {
                                id: manifest.id.clone(),
                                name: manifest.name.clone(),
                                version: manifest.version.clone(),
                            };
                            let guard_work = work.clone();
                            let guard_storage = private.clone();
                            let reply = model_tasks::request(
                                source.clone(),
                                &declared,
                                &input,
                                move || external_work_current(&guard_work, &guard_storage),
                            )
                            .await;
                            match reply {
                                Ok(reply) => {
                                    if !valid(&work)
                                        || !storage(&work.id)
                                            .is_ok_and(|current| current == private)
                                        || crate::data::settings::ready_account().is_none_or(
                                            |account| account.fingerprint() != reply.target,
                                        )
                                    {
                                        audit_external(&work, "model-task-discarded");
                                        break;
                                    }
                                    let receipt =
                                        crate::domain::extension_model::ModelTaskReceipt {
                                            source,
                                            task: declared,
                                            input,
                                            value: reply.value.clone(),
                                            model: reply.model,
                                        };
                                    if crate::data::assistant::save_model_task(
                                        receipt,
                                        reply.target,
                                    )
                                    .is_err()
                                    {
                                        failure = Some("model-task-failed");
                                        break;
                                    }
                                    audit_external(&work, "model-task-completed");
                                    // The checked local receipt is durable
                                    // before the extension sees the value.
                                    event = Some(Interaction::ModelResult {
                                        id,
                                        task,
                                        value: reply.value,
                                    });
                                }
                                Err(model_tasks::Failure::Cancelled) => {
                                    audit_external(&work, "model-task-cancelled");
                                    break;
                                }
                                Err(model_tasks::Failure::Discarded) => {
                                    audit_external(&work, "model-task-discarded");
                                    break;
                                }
                                Err(model_tasks::Failure::Failed(message)) => {
                                    if valid(&work) {
                                        failure_reason = Some(message);
                                        failure = Some("model-task-failed");
                                    } else {
                                        audit_external(&work, "model-task-discarded");
                                    }
                                    break;
                                }
                            }
                        }
                        Some(Effect::File { id, task }) => {
                            if work.action.is_none()
                                || reads != 0
                                || external_used
                                || inputs.storage != private
                                || !work.key.grants.contains(&Permission::FileTasks)
                            {
                                failure = Some("file-task-failed");
                                break;
                            }
                            let Some(declared) = manifest.file_task(&task).cloned() else {
                                failure = Some("file-task-failed");
                                break;
                            };
                            external_used = true;
                            let source = crate::domain::extension_proposal::ExtensionReceipt {
                                id: manifest.id.clone(),
                                name: manifest.name.clone(),
                                version: manifest.version.clone(),
                            };
                            let guard_work = work.clone();
                            let guard_storage = private.clone();
                            let result = file_tasks::request(source, &declared, move || {
                                external_work_current(&guard_work, &guard_storage)
                            })
                            .await;
                            match result {
                                Ok(file) => {
                                    if lifecycle() != nsh_core::platform::Lifecycle::Active
                                        || !valid(&work)
                                        || !storage(&work.id)
                                            .is_ok_and(|current| current == private)
                                    {
                                        audit_external(&work, "file-task-discarded");
                                        break;
                                    }
                                    audit_external(&work, "file-task-completed");
                                    event = Some(Interaction::FileResult { id, task, file });
                                }
                                Err(file_tasks::Failure::Cancelled) => {
                                    audit_external(&work, "file-task-cancelled");
                                    break;
                                }
                                Err(file_tasks::Failure::Discarded) => {
                                    audit_external(&work, "file-task-discarded");
                                    break;
                                }
                                Err(file_tasks::Failure::Failed(message)) => {
                                    if valid(&work) {
                                        failure_reason = Some(message);
                                        failure = Some("file-task-failed");
                                    } else {
                                        audit_external(&work, "file-task-discarded");
                                    }
                                    break;
                                }
                            }
                        }
                        Some(Effect::Source { id, task, input }) => {
                            if work.action.is_none()
                                || reads != 0
                                || external_used
                                || inputs.storage != private
                                || !work.key.grants.contains(&Permission::SourceTasks)
                            {
                                failure = Some("source-task-failed");
                                break;
                            }
                            let Some(declared) = manifest.source_task(&task).cloned() else {
                                failure = Some("source-task-failed");
                                break;
                            };
                            external_used = true;
                            let source = crate::domain::extension_proposal::ExtensionReceipt {
                                id: manifest.id.clone(),
                                name: manifest.name.clone(),
                                version: manifest.version.clone(),
                            };
                            let guard_work = work.clone();
                            let guard_storage = private.clone();
                            let result =
                                source_tasks::request(source, &declared, input, move || {
                                    external_work_current(&guard_work, &guard_storage)
                                })
                                .await;
                            match result {
                                Ok(value) => {
                                    if lifecycle() != nsh_core::platform::Lifecycle::Active
                                        || !valid(&work)
                                        || !storage(&work.id)
                                            .is_ok_and(|current| current == private)
                                    {
                                        audit_external(&work, "source-task-discarded");
                                        break;
                                    }
                                    audit_external(&work, "source-task-completed");
                                    event = Some(Interaction::SourceResult { id, task, value });
                                }
                                Err(source_tasks::Failure::Cancelled) => {
                                    audit_external(&work, "source-task-cancelled");
                                    break;
                                }
                                Err(source_tasks::Failure::Discarded) => {
                                    audit_external(&work, "source-task-discarded");
                                    break;
                                }
                                Err(source_tasks::Failure::Failed(message)) => {
                                    if valid(&work) {
                                        failure_reason = Some(message);
                                        failure = Some("source-task-failed");
                                    } else {
                                        audit_external(&work, "source-task-discarded");
                                    }
                                    break;
                                }
                            }
                        }
                        Some(Effect::Command { command }) => {
                            if external_used
                                || work.action.is_none()
                                || reads != 0
                                || inputs.storage != private
                            {
                                failure = Some("effect-failed");
                                break;
                            }
                            // Native confirmation can finish after this command-only
                            // invocation has settled. Keep the visible action owner
                            // and exact installed grant revision, not the old ticket.
                            let owner_action = work.action.clone().expect("checked owner action");
                            let owner_id = work.id.clone();
                            let owner_revision = work.lifecycle;
                            let active = move || {
                                owner_action.active()
                                    && revision(&owner_id) == owner_revision
                                    && get(&owner_id).is_some_and(|ext| ext.enabled && ext.ready)
                            };
                            match effects::command(
                                &work.id,
                                &command,
                                database.as_deref(),
                                &inputs.scope,
                                active,
                            ) {
                                Ok(effects::CommandOutcome::PrivateChanged) => {
                                    // A committed private transaction invalidates every view of
                                    // the old database, including the action's own view. Keep
                                    // the mount state but execute a fresh foreground request.
                                    storage_changed(&work.id);
                                    audited = true;
                                    applied = true;
                                }
                                Ok(effects::CommandOutcome::Native) => {
                                    // A command can navigate to another native
                                    // page. Keep the previous UI on a command-only result.
                                    if outputs.views.is_empty() {
                                        outputs = results()
                                            .with_untracked(|r| {
                                                r.0.iter()
                                                    .find(|(id, slot, _, _)| {
                                                        id == &work.id && *slot == work.slot
                                                    })
                                                    .map(|(_, _, _, accepted)| {
                                                        accepted.outputs.clone()
                                                    })
                                            })
                                            .unwrap_or_default();
                                    }
                                    accept(&work, outputs, private.clone());
                                    applied = true;
                                }
                                Err(_) => failure = Some("effect-failed"),
                            }
                            break;
                        }
                        None => {
                            let changed = inputs.storage != private;
                            let saved = if changed && work.action.is_some() {
                                save_action_storage(&work.id, &private, &inputs.storage).map(|()| {
                                    audited = true;
                                })
                            } else if changed {
                                save_storage(&work.id, &inputs.storage)
                            } else {
                                Ok(())
                            };
                            if saved.is_ok() {
                                if let Some(mount) = &work.mount {
                                    mount.remember(&work, inputs.state.clone());
                                }
                                accept(&work, outputs, inputs.storage.clone());
                                if changed && work.action.is_some() {
                                    for slot in [
                                        Slot::TodayCards,
                                        Slot::TodaySuggestions,
                                        Slot::ReviewSections,
                                        Slot::AccountDetails,
                                        Slot::HoldingDetails,
                                        Slot::RecordDetails,
                                        Slot::Settings,
                                        Slot::ExtensionPage,
                                    ] {
                                        if slot != work.slot {
                                            refresh_scope(&work.id, slot);
                                        }
                                    }
                                }
                                applied = true;
                            } else {
                                failure = Some("storage-failed");
                            }
                            break;
                        }
                    }
                }
                Some(Err(ExtError::Disabled)) => {
                    let _ = disable(&work.id);
                    failure = Some("runtime-disabled");
                    break;
                }
                Some(Err(ExtError::DependencyUnavailable)) => break,
                _ => {
                    failure = Some("run-failed");
                    break;
                }
            }
        }
        if applied && !audited {
            audit(
                &work.id,
                if work.action.is_some() {
                    "action-ran"
                } else {
                    "ran"
                },
            );
        } else if !applied {
            let active_failure =
                failure.is_some() && work.action.as_ref().is_some_and(ActionRun::active);
            if let Some(error) = failure {
                audit(&work.id, error);
            }
            restore_action_view(&work);
            if active_failure {
                if matches!(work.slot, Slot::ExtensionPage | Slot::Settings) {
                    // The home toast is covered by a pushed extension page.
                    // Keep an actionable error on the exact restored view.
                    if let Some(action) = &work.action {
                        results().update(|r| {
                            if let Some((_, _, _, accepted)) =
                                r.0.iter_mut().find(|(id, slot, scope, accepted)| {
                                    id == &work.id
                                        && *slot == work.slot
                                        && scope == &work.key.inputs.scope
                                        && accepted.ticket == action.target.ticket
                                })
                            {
                                accepted.action_failed = true;
                                accepted.action_error = failure_reason;
                            }
                        });
                    }
                } else {
                    crate::ui::toast::show_toast(
                        failure_reason.unwrap_or_else(|| {
                            crate::i18n::catalog::copy(
                                "Could not complete the extension action.",
                                "未能完成扩展操作。",
                            )
                            .to_owned()
                        }),
                        None,
                    );
                }
            }
        }
        finish(&work);
    });
}

fn save_action_storage(
    id: &str,
    expected: &Map<String, Value>,
    storage: &Map<String, Value>,
) -> Result<(), String> {
    use rusqlite::OptionalExtension;
    let body = serde_json::to_string(storage).map_err(|error| error.to_string())?;
    super::db::with(|connection| -> Result<(), String> {
        let tx = connection.unchecked_transaction().map_err(|error| error.to_string())?;
        let kept: Option<String> = tx.query_row("SELECT body FROM ext_storage WHERE ext=?1", [id], |row| row.get(0)).optional().map_err(|error| error.to_string())?;
        let prior: Map<String, Value> = kept.map(|body| serde_json::from_str(&body)).transpose().map_err(|error| error.to_string())?.unwrap_or_default();
        if &prior != expected {
            return Err("extension storage changed".into());
        }
        tx.execute("INSERT INTO ext_storage VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET body=excluded.body", rusqlite::params![id, body]).map_err(|error| error.to_string())?;
        super::append_audit(&tx, id, "action-ran").map_err(|error| error.to_string())?;
        tx.commit().map_err(|error| error.to_string())
    }).ok_or_else(|| "database unavailable".to_owned())?
}

fn accept(work: &Work, outputs: Outputs, storage: Map<String, Value>) {
    if !still_current(work) {
        return;
    }
    let mut latest = work.clone();
    latest.action = None;
    QUEUE.with(|q| {
        q.borrow_mut()
            .latest
            .insert((work.id.clone(), work.slot), latest)
    });
    results().update(|r| {
        r.0.retain(|(id, s, _, _)| id != &work.id || *s != work.slot);
        r.0.push((
            work.id.clone(),
            work.slot,
            work.key.inputs.scope.clone(),
            Accepted {
                ticket: work.ticket,
                outputs,
                storage,
                action_failed: false,
                action_error: None,
            },
        ));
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
    queue_changed();
    activity_changed();
}

/// The currently accepted scoped result identity, used by host controls.
pub fn accepted_ticket(id: &str, slot: Slot, scope: &Scope) -> Option<u64> {
    global::<QueueState>().with(|_| ());
    let work = QUEUE.with(|q| q.borrow().latest.get(&(id.to_owned(), slot)).cloned())?;
    if &work.key.inputs.scope != scope
        || !valid(&work)
        || !results().with(|r| {
            r.0.iter().any(|(owner, s, context, accepted)| {
                owner == id && *s == slot && context == scope && accepted.ticket == work.ticket
            })
        })
    {
        return None;
    }
    Some(work.ticket)
}
/// Full pages and settings disclose their own request state. Failed owner
/// actions retain the last accepted view and show a local error.
#[derive(Clone, PartialEq, Eq)]
pub enum PageStatus {
    Loading,
    Failed,
    ActionFailed { reason: Option<String> },
}
pub fn page_status(id: &str, slot: Slot, scope: &Scope) -> Option<PageStatus> {
    global::<QueueState>().with(|_| ());
    let ext = get(id)?;
    if !matches!(slot, Slot::ExtensionPage | Slot::Settings)
        || !ext.enabled
        || !ext.ready
        || !ext.manifest().slots.contains(&slot)
        || pairs::snapshot(ext.manifest(), scope).is_none()
    {
        return None;
    }
    if let Some(failed) = results().with(|r| {
        r.0.iter()
            .find(|(owner, s, context, _)| owner == id && *s == slot && context == scope)
            .map(|(_, _, _, accepted)| {
                accepted.action_failed.then(|| PageStatus::ActionFailed {
                    reason: accepted.action_error.clone(),
                })
            })
    }) {
        return failed;
    }
    let work = QUEUE.with(|q| q.borrow().latest.get(&(id.to_owned(), slot)).cloned());
    let Some(work) = work.filter(|work| &work.key.inputs.scope == scope && valid(work)) else {
        return Some(PageStatus::Loading);
    };
    let pending = QUEUE.with(|q| {
        let q = q.borrow();
        q.running.get(id) == Some(&work.ticket)
            || q.pending.iter().any(|queued| queued.ticket == work.ticket)
    });
    Some(if pending {
        PageStatus::Loading
    } else {
        PageStatus::Failed
    })
}

pub fn retry_page(id: &str, slot: Slot, scope: &Scope) -> Result<(), String> {
    untracked(|| {
        if page_status(id, slot, scope) != Some(PageStatus::Failed) {
            return Err(crate::i18n::catalog::copy(
                "This extension page has changed.",
                "扩展页面已变更。",
            )
            .into());
        }
        refresh_scope(id, slot);
        Ok(())
    })
}
/// A transient control uses the same accepted ticket and descriptor as a
/// preference control, but the owner edit lives only in the current UI mount.
pub(super) fn set_state_control(
    id: &str,
    slot: Slot,
    scope: &Scope,
    ticket: u64,
    control: &Control,
    value: &ControlValue,
) -> Result<(), String> {
    let work = QUEUE.with(|q| q.borrow().latest.get(&(id.to_owned(), slot)).cloned());
    let work = work
        .filter(|w| w.ticket == ticket && &w.key.inputs.scope == scope && valid(w))
        .ok_or("extension view changed")?;
    let mount = work.mount.as_ref().ok_or("extension view is not mounted")?;
    let state = super::controls::patch_map(
        mount.state(&work),
        control,
        value,
        navi_extensions::MAX_STATE,
    )
    .map_err(super::controls::PatchError::message)?;
    mount.remember(&work, state);
    refresh_scope(id, slot);
    Ok(())
}

/// Invalidate every accepted view for a package after a durable JSON or typed
/// private data change, without disposing its current UI mount.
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
            || work.key.native != native_inputs(&ext, scope)
            || work.key.private != private_snapshot(&ext)
            || work.key.services != services::snapshot(ext.manifest())
    }) {
        return None;
    }
    results().with(|r| {
        r.0.iter()
            .find(|(owner, s, context, _)| owner == id && *s == slot && context == scope)
            .map(|(_, _, _, accepted)| accepted.outputs.facts.clone())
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
                    out.outputs
                        .views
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
                for f in &out.outputs.facts {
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

/// Review-reading snapshots track only fact providers' work, including
/// whether each accepted request has settled. Tracking the whole activity
/// counter as a value would invalidate the reading's own invocation forever.
#[derive(Clone, PartialEq)]
pub(crate) struct ReadingFactState {
    provider: String,
    revision: (u64, u64),
    ready: bool,
    check_failed: bool,
    work: Vec<ReadingFactWork>,
}

#[derive(Clone, PartialEq)]
struct ReadingFactWork {
    slot: Slot,
    request: Option<ReadingFactRequest>,
}

#[derive(Clone, PartialEq)]
struct ReadingFactRequest {
    scope: Scope,
    ticket: u64,
    pending: bool,
}

pub(crate) fn reading_fact_state() -> Vec<ReadingFactState> {
    global::<QueueState>().with(|_| ());
    global::<super::Activity>().with(|_| ());
    let mut providers = installed();
    providers.sort_by(|a, b| a.manifest().id.cmp(&b.manifest().id));
    QUEUE.with(|q| {
        let q = q.borrow();
        providers
            .iter()
            .filter(|ext| ext.enabled && ext.granted.contains(&Permission::PublishFacts))
            .map(|ext| {
                let id = &ext.manifest().id;
                let work = [Slot::TodayCards, Slot::ReviewSections]
                    .into_iter()
                    .filter(|slot| ext.manifest().slots.contains(slot))
                    .map(|slot| {
                        let request =
                            q.latest
                                .get(&(id.clone(), slot))
                                .map(|work| ReadingFactRequest {
                                    scope: work.key.inputs.scope.clone(),
                                    ticket: work.ticket,
                                    pending: q.running.get(id) == Some(&work.ticket)
                                        || q.pending
                                            .iter()
                                            .any(|queued| queued.ticket == work.ticket),
                                });
                        ReadingFactWork { slot, request }
                    })
                    .collect();
                ReadingFactState {
                    provider: id.clone(),
                    revision: revision(id),
                    ready: ext.ready,
                    check_failed: ext.check_failed,
                    work,
                }
            })
            .collect()
    })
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
            // Record-only publishers also contribute native event facts.
            // Do not consent to a partial set before their activation settles.
            if !ext.ready {
                return !ext.check_failed;
            }
            let id = &ext.manifest().id;
            [Slot::TodayCards, Slot::ReviewSections]
                .into_iter()
                .filter(|slot| ext.manifest().slots.contains(slot))
                .any(|slot| {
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
                    o.outputs
                        .suggestions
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
    fn ReadingFactActivationProbe() -> impl IntoElement {
        super::super::db::open().unwrap();
        reset();
        let package = Package::parse(br#"{"format":1,"manifest":{"id":"event-facts","name":"Event facts","version":"1","api":"2","slots":[],"permissions":["write-events","publish-facts"],"record_kinds":[{"id":"walk","name":"Walk","value":{"type":"occurrence"}}]},"script":"","contracts":[]}"#).unwrap();
        super::super::registry().set(super::super::Registry(vec![super::super::Extension {
            granted: package.manifest.permissions.clone(),
            package: Rc::new(package),
            enabled: true,
            ready: false,
            check_failed: false,
        }]));
        let today = clock::today();
        let pending = reading_fact_state();
        assert!(review_pending(today.plus_days(-6), today));
        super::super::registry().update(|r| r.0[0].ready = true);
        assert!(pending != reading_fact_state());
        assert!(!review_pending(today.plus_days(-6), today));
        text("Event fact activation settles")
    }

    #[test]
    fn reading_waits_for_record_only_fact_provider_and_tracks_its_readiness() {
        let mut app =
            Headless::start(EngineConfig::new(Root::of::<ReadingFactActivationProbe>())).unwrap();
        app.wait_for("Event fact activation settles").unwrap();
    }

    #[component]
    fn GuardProbe() -> impl IntoElement {
        super::super::db::open().unwrap();
        reset();
        let provider=Package::parse(br#"{"format":1,"manifest":{"id":"provider","name":"Provider","version":"1","api":"2","slots":[],"permissions":["write-events"],"record_kinds":[{"id":"water","name":"Water","value":{"type":"occurrence"}}]},"script":"","contracts":[]}"#).unwrap();
        let reader=Package::parse(br#"{"format":1,"manifest":{"id":"reader","name":"Reader","version":"1","api":"2","slots":["today-cards"],"dependencies":[{"provider":"provider","record_kinds":["water"],"events_days":1}]},"script":"function handle(){return {}}","contracts":[]}"#).unwrap();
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
                native: NativeInputs::default(),
                private: Ok(None),
                services: Ok(Vec::new()),
            },
            lifecycle: revision("reader"),
            ticket: next_ticket(),
            mount: None,
            action: None,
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
    fn ReviewFreshnessProbe() -> impl IntoElement {
        use crate::data::{notes, settings, weights};
        super::super::db::open().unwrap();
        let package = Package::parse(br#"{"format":1,"manifest":{"id":"review-freshness","name":"Review freshness","version":"1","api":"2","slots":["extension-page"],"permissions":["read-review"],"inputs":{"review":{"max_back":1,"sections":["finance","health","events","notes"]}}},"script":"function handle(){return {}}","contracts":[]}"#).unwrap();
        let mut extension = super::super::Extension {
            granted: Vec::new(),
            package: Rc::new(package),
            enabled: true,
            ready: true,
            check_failed: false,
        };
        let scope = Scope::Page;
        assert!(native_inputs(&extension, &scope).review.is_none());
        extension.granted.push(Permission::ReadReview);
        assert!(native_inputs(&extension, &Scope::Today).review.is_none());
        let before = native_inputs(&extension, &scope);
        assert!(before.review.is_some());
        settings::save_monthly_budget(Some(10000));
        let budget = native_inputs(&extension, &scope);
        assert!(before != budget);
        assert!(weights::set(clock::today(), 72.0));
        let weight = native_inputs(&extension, &scope);
        assert!(weight != budget);
        assert!(notes::set(clock::today(), "Review source changed"));
        let note = native_inputs(&extension, &scope);
        assert!(note != weight);
        settings::save_goal(Some(2000.0));
        assert!(native_inputs(&extension, &scope) != note);
        text("Review permission and native freshness checked")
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
            let package = Package::parse(br#"{"format":1,"manifest":{"id":"mount-probe","name":"Mount probe","version":"1","api":"2","slots":["settings"]},"script":"function handle(){return {views:[{slot:'settings',view:{type:'text',text:'Accepted result'}}],storage:{kept:true}};}","contracts":[]}"#).unwrap();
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

    #[component]
    fn ActionProbe() -> impl IntoElement {
        super::super::db::open().unwrap();
        reset();
        tasks::mark_root();
        let status = signal("Waiting");
        let visible = signal(true);
        spawn(async move {
            let package = Package::parse(br#"{
                "format":1,
                "manifest":{"id":"action-probe","name":"Action probe","version":"1","api":"2","slots":["today-cards","settings"],"permissions":["read-finance"],"inputs":{"transactions_days":7}},
                "script":"function handle({slot,api}) { function today(api) { const event=api.event; const button={slot:'today-cards',view:{type:'button',label:'Increment',action:'increment',payload:{amount:1}}}; const loop={slot:'today-cards',view:{type:'button',label:'Loop',action:'loop'}}; const sum={slot:'today-cards',view:{type:'button',label:'Sum',action:'sum'}}; const count=api.storage.get('count')||0; if (event?.type==='action' && event.id==='increment') return {views:[button,loop,sum],storage:{count:count+event.payload.amount}}; if (event?.type==='action' && ['sum','loop'].includes(event.id)) return {storage:{count:count+1},effect:{type:'query',id:event.id,query:{type:'spending',from:api.today,to:api.today}}}; if (event?.type==='query-result' && event.query==='spending' && event.id==='loop') return {storage:{count:count+1},effect:{type:'query',id:'loop',query:{type:'spending',from:api.today,to:api.today}}}; if (event?.type==='query-result' && event.query==='spending' && event.id==='sum') return {views:[button,loop,sum,{slot:'today-cards',view:{type:'text',text:'Sum '+event.value.total_minor}}]}; return {views:[button,loop,sum]}; } function settings(api) { return {storage:{count:99},effect:{type:'query',id:'loop',query:{type:'spending',from:api.today,to:api.today}}}; } return slot==='today-cards' ? today(api) : settings(api); }",
                "contracts":[]}
            "#).unwrap();
            super::super::activate(package.clone()).await.unwrap();
            super::super::registry().set(super::super::Registry(vec![super::super::Extension {
                granted: package.manifest.permissions.clone(),
                package: Rc::new(package),
                enabled: true,
                ready: true,
                check_failed: false,
            }]));
            request_slot(Slot::TodayCards, Scope::Today, None);
            settled("action-probe").await;
            let owner = ActionOwner::new(|| Scope::Today, move || visible.get());
            owner.watch();
            let target = |action: &str| ActionTarget {
                owner: owner.clone(),
                id: "action-probe".into(),
                slot: Slot::TodayCards,
                scope: Scope::Today,
                ticket: accepted_ticket("action-probe", Slot::TodayCards, &Scope::Today).unwrap(),
                action: action.into(),
            };
            let hidden = target("increment");
            run_action(&hidden).unwrap();
            assert!(
                run_action(&hidden).is_err(),
                "pending action owns a new ticket"
            );
            // Disappear and reappear before the worker settles: the visible
            // epoch changed even though the exact Today scope is back.
            visible.set(false);
            owner.watch();
            visible.set(true);
            owner.watch();
            settled("action-probe").await;
            assert!(storage("action-probe").unwrap().is_empty());
            let first = target("increment");
            run_action(&first).unwrap();
            settled("action-probe").await;
            assert_eq!(storage("action-probe").unwrap()["count"], 1);
            assert!(
                run_action(&first).is_err(),
                "an accepted action consumes its old ticket"
            );
            assert!(run_action(&target("not-rendered")).is_err());
            // The query stages a private update, then returns a terminal view
            // without a storage payload. It commits the staged update once.
            run_action(&target("sum")).unwrap();
            settled("action-probe").await;
            assert_eq!(storage("action-probe").unwrap()["count"], 2);
            assert!(
                scoped_views(Slot::TodayCards, &Scope::Today, None)
                    .iter()
                    .any(|(_, _, v)| matches!(v, View::Text { text } if text == "Sum 0"))
            );
            // A query loop over the chain budget cannot commit staged storage.
            let retry = target("loop");
            run_action(&retry).unwrap();
            settled("action-probe").await;
            assert_eq!(storage("action-probe").unwrap()["count"], 2);
            assert!(
                super::super::recent("action-probe")
                    .iter()
                    .any(|(_, event)| event == "effect-limit")
            );
            assert!(accepted_ticket("action-probe", Slot::TodayCards, &Scope::Today).is_some());
            // An external storage change invalidates this exact accepted
            // result rather than letting a script act on a surprising value.
            let stale = target("increment");
            save_storage(
                "action-probe",
                &serde_json::from_value(serde_json::json!({"count":7})).unwrap(),
            )
            .unwrap();
            assert!(run_action(&stale).is_err());
            settled("action-probe").await;
            assert_eq!(storage("action-probe").unwrap()["count"], 7);
            // No automatic replay on an initial failed page chain. Its
            // failure remains visible and an explicit retry uses a fresh ticket.
            let page = MountedSlot::new(|| Scope::Settings, || true);
            page.refresh(Slot::Settings, Some("action-probe"));
            settled("action-probe").await;
            assert_eq!(storage("action-probe").unwrap()["count"], 7);
            assert!(
                page_status("action-probe", Slot::Settings, &Scope::Settings)
                    == Some(PageStatus::Failed)
            );
            let failed = QUEUE.with(|q| {
                q.borrow()
                    .latest
                    .get(&("action-probe".into(), Slot::Settings))
                    .unwrap()
                    .ticket
            });
            page.refresh(Slot::Settings, Some("action-probe"));
            assert_eq!(
                QUEUE.with(|q| q
                    .borrow()
                    .latest
                    .get(&("action-probe".into(), Slot::Settings))
                    .unwrap()
                    .ticket),
                failed
            );
            retry_page("action-probe", Slot::Settings, &Scope::Settings).unwrap();
            assert!(
                QUEUE.with(|q| q
                    .borrow()
                    .latest
                    .get(&("action-probe".into(), Slot::Settings))
                    .unwrap()
                    .ticket)
                    > failed
            );
            settled("action-probe").await;
            assert!(
                page_status("action-probe", Slot::Settings, &Scope::Settings)
                    == Some(PageStatus::Failed)
            );
            assert_eq!(storage("action-probe").unwrap()["count"], 7);
            page.dispose();
            status.set("Action tickets and effect chain checked");
        });
        text(move || status.get())
    }

    #[component]
    fn NativeFreshnessProbe() -> impl IntoElement {
        use crate::data::finance;
        use navi_finance::{
            account::{Account, defaults},
            journal::{self, Entry, Source},
        };
        super::super::db::open().unwrap();
        reset();
        finance::load().unwrap();
        let package = Package::parse(br#"{"format":1,"manifest":{"id":"native-freshness","name":"Native freshness","version":"1","api":"2","slots":["extension-page"],"permissions":["read-finance","read-portfolio"],"inputs":{"transactions_days":7}},"script":"function handle(){return {}}","contracts":[]}"#).unwrap();
        let ext = super::super::Extension {
            granted: package.manifest.permissions.clone(),
            package: Rc::new(package),
            enabled: true,
            ready: true,
            check_failed: false,
        };
        super::super::registry().set(super::super::Registry(vec![ext.clone()]));
        let cash = Account::parse("资产:Freshness test cash").unwrap();
        let entry = || Entry {
            id: "freshness-category".into(),
            at: clock::today().0.at(12, 0, 0, 0),
            payee: "Shop".into(),
            note: String::new(),
            source: Source::Manual,
        };
        let spend =
            |category| journal::spend(entry(), &cash, &defaults::expense(category), 500).unwrap();
        finance::save(spend("餐饮")).unwrap();
        let latest = || {
            let scope = Scope::Page;
            let key = RunKey {
                inputs: ext_inputs::build(ext.manifest(), &ext.granted, scope.clone()),
                grants: ext.granted.clone(),
                native: native_inputs(&ext, &scope),
                private: private_snapshot(&ext),
                services: services::snapshot(ext.manifest()),
            };
            let work = Work {
                id: "native-freshness".into(),
                slot: Slot::ExtensionPage,
                key,
                lifecycle: revision("native-freshness"),
                ticket: next_ticket(),
                mount: None,
                action: None,
            };
            QUEUE.with(|q| {
                q.borrow_mut()
                    .latest
                    .insert((work.id.clone(), work.slot), work.clone())
            });
            work
        };
        let spending = latest();
        assert!(valid(&spending));
        finance::save(spend("购物")).unwrap();
        // The compact CNY snapshot has the same amount, merchant and cash
        // account. The native ledger nevertheless changed its category.
        assert_eq!(
            spending.key.inputs,
            ext_inputs::build(ext.manifest(), &ext.granted, Scope::Page)
        );
        assert!(!valid(&spending));
        let portfolio = latest();
        assert!(valid(&portfolio));
        finance::create_account(Account::parse("资产:Freshness new account").unwrap()).unwrap();
        assert_eq!(
            portfolio.key.inputs,
            ext_inputs::build(ext.manifest(), &ext.granted, Scope::Page)
        );
        assert!(!valid(&portfolio));
        let portfolio = latest();
        assert!(valid(&portfolio));
        finance::set_account_archived(&cash, true).unwrap();
        assert_eq!(
            portfolio.key.inputs,
            ext_inputs::build(ext.manifest(), &ext.granted, Scope::Page)
        );
        assert!(!valid(&portfolio));
        let same_values = latest();
        let before = finance::holdings_snapshot();
        crate::data::market::reload_prices().unwrap();
        assert_eq!(before, finance::holdings_snapshot());
        assert!(
            !valid(&same_values),
            "source publication invalidates an equal-valued result"
        );
        text("Native effect snapshots invalidate stale results")
    }

    #[component]
    fn ServiceProbe() -> impl IntoElement {
        use navi_extensions::{PrivateOperation, PrivateRow};
        use serde_json::json;
        super::super::db::open().unwrap();
        reset();
        tasks::mark_root();
        let status = signal("Waiting");
        spawn(async move {
            let spec = json!({
                "id":"count-by-day","version":"1.0.0","label":"Count by day",
                "input":[{"name":"day","type":"day"}],
                "output":[{"name":"count","type":"integer"}],
                "source":{"table":"entries","index":"by-day","bind":{"day":"day"},
                    "fields":["amount"],"limit":1,"descending":false,"day_field":"day"}
            });
            let provider = Package::parse(json!({
                "format":1,
                "manifest":{"id":"service-provider","name":"Service provider","version":"1","api":"2",
                    "slots":[],"permissions":["publish-services"],"services":[spec.clone()],
                    "private_data":{"version":1,"tables":[{
                        "name":"entries","fields":[{"name":"day","type":"day"},{"name":"amount","type":"integer"},{"name":"secret","type":"text"}],
                        "indexes":[{"name":"by-day","fields":["day"]}]
                    }]}},
                "script":r#"function handle(request) {
                    if (request.type !== 'service' || Object.keys(request).sort().join(',') !== 'id,input,source,type,version') throw new Error('ambient request');
                    if (request.source.items.some(row => Object.keys(row).join(',') !== 'amount')) throw new Error('hidden private data');
                    return {count:request.source.total};
                }"#,
                "contracts":[{"id":"service-1","type":"service","case":{"id":"count-by-day","version":"1.0.0","input":{"day":"2026-12-06"},
                    "source":{"total":1,"items":[{"amount":1}]},"expected":{"count":1}}}]}).to_string().as_bytes()).unwrap();
            let reader = Package::parse(json!({
                "format":1,
                "manifest":{"id":"service-reader","name":"Service reader","version":"1","api":"2",
                    "slots":["today-cards","review-sections"],"permissions":["publish-facts"],
                    "dependencies":[{"provider":"service-provider","services":[spec]}]},
                "script":r#"function handle({slot,api}) {
                    const day = api.scope.type==='review' ? api.scope.to : api.today;
                    if (api.event?.type==='query-result') {
                        const reply=api.event.value;
                        if (reply.provider!=='service-provider' || reply.service!=='count-by-day' ||
                            reply.version!=='1.0.0'||reply.input.day!==day) throw new Error('wrong echo');
                        return {views:[{slot,view:{type:'text',text:'Count '+reply.value.count}}],
                            facts:[{id:'count',label:'Count',value:reply.value.count}]};
                    }
                    return {effect:{type:'query',id:'count',query:{type:'service-call',
                        provider:'service-provider',service:'count-by-day',version:'1.0.0',input:{day}}}};
                }"#,
                "contracts":[]
            }).to_string().as_bytes()).unwrap();
            let schema = provider.manifest.private_data.clone().unwrap();
            super::super::activate(provider.clone()).await.unwrap();
            super::super::activate(reader.clone()).await.unwrap();
            let extension = |package: Package, granted: Vec<Permission>| super::super::Extension {
                package: Rc::new(package),
                enabled: true,
                ready: true,
                granted,
                check_failed: false,
            };
            super::super::registry().set(super::super::Registry(vec![
                extension(provider.clone(), Vec::new()),
                extension(reader.clone(), vec![Permission::PublishFacts]),
            ]));
            let dependency = reader.manifest.dependencies[0].clone();
            with_db(|db| {
                super::super::private_data::install(db, "service-provider", None, Some(&schema))
                    .unwrap();
                pairs::store_decisions(db, "service-reader", &[(dependency.clone(), true)])
            })
            .unwrap();
            let today = clock::today();
            let yesterday = today.plus_days(-1);
            let load = || super::super::private_data::load("service-provider", &schema).unwrap();
            let insert = |id: &str, day: Day| PrivateOperation::Insert {
                table: "entries".into(),
                row: PrivateRow {
                    id: id.into(),
                    values: json!({"day":day.to_string(),"amount":1,"secret":"not granted"})
                        .as_object()
                        .unwrap()
                        .clone(),
                },
            };
            let save = |ops: &[PrivateOperation]| {
                let before = load();
                let next = before.transact(ops).unwrap();
                super::super::private_data::commit("service-provider", &before, &next).unwrap();
            };
            save(&[
                insert("one", today),
                insert("two", today),
                insert("older", yesterday),
            ]);
            assert!(
                pairs::snapshot(&reader.manifest, &Scope::Today).is_none(),
                "pair approval alone does not enable publication"
            );
            super::super::set_granted("service-provider", Permission::PublishServices, true)
                .unwrap();
            let shared = pairs::snapshot(&reader.manifest, &Scope::Today).unwrap();
            assert_eq!(shared.len(), 1);
            assert!(shared[0].facts.is_empty() && shared[0].records.is_empty());
            let mounted = MountedSlot::new(|| Scope::Today, || true);
            let watch = mounted.clone();
            effect(move || watch.refresh(Slot::TodayCards, Some("service-reader")));
            let text_is = |slot, scope: &Scope, expected: &str| {
                scoped_views(slot, scope, Some("service-reader"))
                    .iter()
                    .any(|(_, _, view)| matches!(view,View::Text{text,..} if text==expected))
            };
            let wait_count = |count: i64| async move {
                let expected = format!("Count {count}");
                for _ in 0..100 {
                    if text_is(Slot::TodayCards, &Scope::Today, &expected) {
                        return;
                    }
                    timer(std::time::Duration::from_millis(10)).await;
                }
                panic!("service view did not settle at count {count}");
            };
            wait_count(2).await;
            let old = QUEUE.with(|q| {
                q.borrow()
                    .latest
                    .get(&("service-reader".into(), Slot::TodayCards))
                    .unwrap()
                    .clone()
            });
            assert!(valid(&old));
            assert_eq!(
                published_facts("service-reader", &Scope::Today, &shared)[0].value,
                2
            );
            save(&[insert("three", today)]);
            // No reactive publication yet. Both accepted output and facts
            // must already be invalid when the durable provider data changes.
            assert!(!valid(&old));
            assert!(published_facts_checked("service-reader", &Scope::Today, &shared).is_none());
            storage_changed("service-provider");
            wait_count(3).await;
            let review = Scope::Review {
                from: yesterday.to_string(),
                to: yesterday.to_string(),
            };
            request_slot(Slot::ReviewSections, review.clone(), Some("service-reader"));
            settled("service-reader").await;
            assert!(text_is(Slot::ReviewSections, &review, "Count 1"));

            let mut wrong = provider.clone();
            wrong.manifest.services[0].label = "Changed contract".into();
            super::super::registry().update(|r| r.0[0].package = Rc::new(wrong));
            assert!(pairs::snapshot(&reader.manifest, &Scope::Today).is_none());
            assert!(
                scoped_views(Slot::TodayCards, &Scope::Today, Some("service-reader")).is_empty()
            );
            super::super::registry().update(|r| r.0[0].package = Rc::new(provider));
            pairs::set_pair_granted("service-reader", &dependency, false).unwrap();
            assert!(pairs::snapshot(&reader.manifest, &Scope::Today).is_none());
            assert!(
                scoped_views(Slot::TodayCards, &Scope::Today, Some("service-reader")).is_empty()
            );
            pairs::set_pair_granted("service-reader", &dependency, true).unwrap();
            wait_count(3).await;
            super::super::set_granted("service-provider", Permission::PublishServices, false)
                .unwrap();
            assert!(pairs::snapshot(&reader.manifest, &Scope::Today).is_none());
            assert!(
                scoped_views(Slot::TodayCards, &Scope::Today, Some("service-reader")).is_empty()
            );
            mounted.dispose();
            status.set("Service query snapshots checked");
        });
        text(move || status.get())
    }

    #[test]
    fn service_queries_require_exact_pairs_and_refresh_current_provider_snapshots() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<ServiceProbe>())).unwrap();
        app.wait_for("Service query snapshots checked").unwrap();
    }

    #[test]
    fn native_query_freshness_tracks_data_omitted_from_compact_inputs() {
        let mut app =
            Headless::start(EngineConfig::new(Root::of::<NativeFreshnessProbe>())).unwrap();
        app.wait_for("Native effect snapshots invalidate stale results")
            .unwrap();
    }

    #[test]
    fn native_review_freshness_requires_permission_and_tracks_source_changes() {
        let mut app =
            Headless::start(EngineConfig::new(Root::of::<ReviewFreshnessProbe>())).unwrap();
        app.wait_for("Review permission and native freshness checked")
            .unwrap();
    }

    #[test]
    fn actions_require_current_lease_and_stage_bounded_effects() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<ActionProbe>())).unwrap();
        app.wait_for("Action tickets and effect chain checked")
            .unwrap();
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
