//! Direct domain service boundary for pages mounted in the NSH application
//! runtime. No view serialization, invocation ticket or secondary JS engine
//! is involved in these calls.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use navi_extensions::{Command, Inputs, PageTab, Permission, Query, ReviewSelection, Scope, Slot};
use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::{
    extension_host::{
        Extension, effects, inputs as ext_inputs,
        queries::{query_runtime, query_sources},
        registry::providers,
    },
    infrastructure::{clock, diagnostics},
    shell::{nav, nav::Route},
};

/// Native services used by NSH TypeScript feature components.
#[module]
pub struct NativePages;

/// Ephemeral input for an already-mounted feature. Keep it out of the
/// module/scope key: a tap must not remount the page or reset its scroll.
#[derive(Clone, Default, PartialEq)]
struct FeatureInput {
    revision: u64,
    event: Option<Value>,
}

pub(crate) fn feature_input(id: &str, scope: &Scope, action: impl serde::Serialize) {
    if !matches!(scope, Scope::Feature { .. }) || !active(id, scope) {
        return;
    }
    let depth = nav::open()
        .iter()
        .filter(|route| {
            matches!(
                route,
                Route::ExtensionPage(_) | Route::ExtensionFeature { .. }
            )
        })
        .count()
        - 1;
    global::<FeatureInput>().update(|input| {
        input.revision += 1;
        input.event = Some(json!({"depth":depth,"revision":input.revision,"action":action}));
    });
}

#[derive(Clone, Default)]
struct HandlerLoader(Option<Callback<Value, Value>>);

pub(in crate::extension_host) fn handlers_ready() -> bool {
    global::<HandlerLoader>().with(|loader| loader.0.is_some())
}

/// Run a named non-visual export through the same NSH linker as components.
/// The caller owns capability input and result validation; no code is loaded
/// until the owner has installed and enabled the exact package revision.
pub(in crate::extension_host) async fn call_handler(
    owner: &Extension,
    entry: &str,
    input: Value,
) -> Result<Value, String> {
    let id = &owner.manifest().id;
    let revision = crate::extension_host::revision(id);
    if !owner.enabled || crate::extension_host::get(id).as_ref() != Some(owner) {
        return Err("native extension handler is unavailable".into());
    }
    let callback = global::<HandlerLoader>()
        .with_untracked(|loader| loader.0.clone())
        .ok_or("native extension handler loader is unavailable")?;
    let module = module_key(owner);
    stage(owner, module.clone());
    let result = callback
        .call_async(json!({"extension":id,"module":module,"entry":entry,"input":input}))
        .await;
    // An already-linked module does not ask the source resolver again.
    // Release its unused staged source without touching a newer revision.
    global::<PendingModules>().with_untracked(|pending| {
        let mut pending = pending.0.borrow_mut();
        if pending.get(id).is_some_and(|source| source.key == module) {
            pending.remove(id);
        }
    });
    if crate::extension_host::revision(id) != revision
        || crate::extension_host::get(id).as_ref() != Some(owner)
    {
        return Err("extension changed while the handler was running".into());
    }
    result
}

struct PendingRevision {
    key: String,
    package: Rc<navi_extensions::Package>,
}

// One source table per NSH engine. Module code is staged only by a request
// for an approved installed revision, then consumed by the real ES loader.
#[derive(Clone, Default)]
struct PendingModules(Rc<RefCell<HashMap<String, PendingRevision>>>);

pub(crate) fn register_module_source() {
    let pending = global::<PendingModules>().get_untracked().0;
    navi_module_source::register(move |chunk| {
        if !chunk.starts_with("navi-extension-") {
            return None;
        }
        let mut sources = pending.borrow_mut();
        let owner = sources
            .iter()
            .find(|(_, revision)| revision.key == chunk)
            .map(|(id, _)| id.clone());
        Some(
            owner
                .and_then(|id| sources.remove(&id))
                .map(|revision| revision.package.script.clone())
                .ok_or_else(|| "extension module revision is no longer available".into()),
        )
    });
}

pub(in crate::extension_host) fn forget_pending(id: &str) {
    global::<PendingModules>().with_untracked(|pending| pending.0.borrow_mut().remove(id));
}

pub(in crate::extension_host) fn clear_pending() {
    global::<PendingModules>().with_untracked(|pending| pending.0.borrow_mut().clear());
}

fn module_key(owner: &Extension) -> String {
    let id = &owner.manifest().id;
    let (epoch, generation) = crate::extension_host::revision(id);
    format!("navi-extension-{id}-{epoch}-{generation}.js")
}

fn stage(owner: &Extension, module: String) {
    global::<PendingModules>().with_untracked(|pending| {
        pending.0.borrow_mut().insert(
            owner.manifest().id.clone(),
            PendingRevision {
                key: module,
                package: owner.package.clone(),
            },
        );
    });
}

fn module_ref(owner: &Extension) -> Value {
    json!({
        "extension": owner.manifest().id,
        "module": module_key(owner),
        "bundled": owner.bundled(),
        "granted": owner.granted,
        "name": owner.manifest().name,
        "page": owner.manifest().slots.contains(&Slot::ExtensionPage),
    })
}

fn page_ref(id: &str) -> Option<Value> {
    let owner = crate::extension_host::get(id)?;
    (owner.enabled && owner.manifest().slots.contains(&Slot::ExtensionPage))
        .then(|| module_ref(&owner))
}

fn parse<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|error| error.to_string())
}

fn page_extension(id: &str, scope: &Scope) -> Result<Extension, String> {
    let extension = crate::extension_host::get(id)
        .filter(|extension| extension.enabled)
        .ok_or("extension page is unavailable")?;
    let manifest = extension.manifest();
    let allowed = match scope {
        Scope::Tab { tab } => {
            manifest.page_tab == Some(*tab)
                && providers::available(providers::ProviderKey::tab(*tab)).as_deref() == Some(id)
        }
        Scope::Feature { route, params } => manifest.route(route, params).is_ok(),
        Scope::Page => true,
        _ => false,
    };
    if !allowed || !manifest.slots.contains(&Slot::ExtensionPage) {
        return Err("extension page scope is unavailable".into());
    }
    Ok(extension)
}

/// The same installed module can supply a full page and independent visual
/// contributions. Scope and declared slots, rather than package IDs, select it.
pub(in crate::extension_host) fn visual_extension(
    id: &str,
    scope: &Scope,
) -> Result<Extension, String> {
    if scope.matches(Slot::ExtensionPage) {
        return page_extension(id, scope);
    }
    crate::extension_host::get(id)
        .filter(|owner| {
            owner.enabled
                && owner.manifest().slots.iter().any(|slot| {
                    matches!(
                        slot,
                        Slot::TodayCards
                            | Slot::ReviewSections
                            | Slot::AccountDetails
                            | Slot::HoldingDetails
                            | Slot::Settings
                            | Slot::RecordDetails
                    ) && scope.matches(*slot)
                })
        })
        .ok_or_else(|| "extension contribution is unavailable".into())
}

/// The current, grant-filtered observations and private preferences, not a view invocation.
pub(in crate::extension_host) fn observations(
    owner: &Extension,
    scope: Scope,
) -> Result<Inputs, String> {
    let mut data = ext_inputs::build(owner.manifest(), &owner.granted, scope.clone());
    data.shared = crate::extension_host::registry::pairs::snapshot(owner.manifest(), &scope)
        .ok_or("extension dependencies unavailable")?;
    let shared_grants = data
        .shared
        .iter()
        .map(|item| item.provider.clone())
        .collect::<Vec<_>>();
    if data.record.as_ref().is_some_and(|record| {
        !record.allowed(
            owner.manifest(),
            &scope,
            &data.today,
            &owner.granted,
            Some(&shared_grants),
            &data.shared,
        )
    }) {
        data.record = None;
    }
    data.storage = crate::extension_host::storage(&owner.manifest().id)?;
    if let Some(rows) = data.transactions.as_mut() {
        rows.retain(|row| row.minor.unsigned_abs() <= 9_007_199_254_740_991);
    }
    Ok(data)
}
pub(in crate::extension_host) fn data_value(owner: &Extension, inputs: &Inputs) -> Value {
    let mut value = serde_json::to_value(inputs).expect("serializable extension observations");
    value["permissions"] = json!(owner.granted);
    value
}

pub(crate) fn contribution_scope(
    parent: &Extension,
    scope: &Scope,
    kind: &str,
    selection: Option<ReviewSelection>,
) -> Option<(Slot, Scope)> {
    use crate::shell::nav::AssetDetail;
    use navi_extensions::RouteParam;
    match kind {
        "today" if parent.granted.contains(&Permission::ReadToday) => {
            Some((Slot::TodayCards, Scope::Today))
        }
        "review" if parent.granted.contains(&Permission::ReadReview) => {
            let selection = selection?;
            let spec = parent.manifest().inputs.review.as_ref()?;
            spec.check_selection(&selection).ok()?;
            spec.check_event_details().ok()?;
            Some((
                Slot::ReviewSections,
                effects::selected_review_scope(selection),
            ))
        }
        "account" | "holding" => {
            let (kind, slot) = if kind == "account" {
                (AssetDetail::Account, Slot::AccountDetails)
            } else {
                (AssetDetail::Holding, Slot::HoldingDetails)
            };
            let Scope::Feature { route, params } = scope else {
                return None;
            };
            let Some(RouteParam::Text(id)) = params.get("id") else {
                return None;
            };
            (parent.granted.contains(&Permission::ReadPortfolio)
                && parent.granted.contains(&kind.grant())
                && parent.manifest().entry_point(kind.entry()) == Some(route.as_str()))
            .then(|| (slot, kind.scope(id.clone())))
        }
        _ => None,
    }
}

#[derive(Clone)]
struct Placement {
    parent: String,
    scope: Scope,
    kind: String,
    selection: Option<ReviewSelection>,
}
#[derive(Clone, Default)]
struct Placements {
    next: Rc<Cell<u64>>,
    mounts: Rc<RefCell<HashMap<u64, Placement>>>,
}
fn active_placement(id: &str, scope: &Scope) -> bool {
    let Ok(owner) = visual_extension(id, scope) else {
        return false;
    };
    let mounts = global::<Placements>().with_untracked(|placements| {
        placements
            .mounts
            .borrow()
            .values()
            .cloned()
            .collect::<Vec<_>>()
    });
    mounts.iter().any(|mount| {
        active(&mount.parent, &mount.scope)
            && page_extension(&mount.parent, &mount.scope)
                .ok()
                .and_then(|parent| {
                    contribution_scope(&parent, &mount.scope, &mount.kind, mount.selection)
                })
                .is_some_and(|(slot, current)| {
                    current == *scope && owner.manifest().slots.contains(&slot)
                })
    })
}

pub(crate) fn active(id: &str, scope: &Scope) -> bool {
    match scope {
        Scope::Tab { tab } => providers::active(*tab, id),
        Scope::Settings => {
            matches!(nav::open().last(), Some(Route::ExtensionDetail(current)) if current == id)
        }
        Scope::Page => {
            matches!(nav::open().last(), Some(Route::ExtensionPage(current)) if current == id)
        }
        Scope::Feature { route, params } => {
            matches!(nav::open().last(), Some(Route::ExtensionFeature { extension, route: current, params: current_params }) if extension == id && current == route && current_params == params)
                && nav::extension_feature_available(id, route, params)
        }
        _ => {
            crate::features::extensions::ui::extension_surfaces::contextual_scope()
                .is_some_and(|(_, current)| current == *scope)
                || active_placement(id, scope)
        }
    }
}

/// Execute a native page action from either its rendered component or the
/// shell's scoped semantic header. Both enter the same validation boundary.
pub(crate) fn run_command(extension: String, scope: Scope, command: Command) -> Result<(), String> {
    let started = Instant::now();
    let private_change = matches!(command, Command::PrivateTransaction { .. });
    let mut failure = "extensions.command_unavailable";
    let result = (|| {
        let owner = visual_extension(&extension, &scope)?;
        failure = "extensions.command_inactive";
        if !active(&extension, &scope) || crate::shell::record_actions::overlay_open() {
            return Err("extension page is no longer the active page".into());
        }
        failure = "extensions.command_denied";
        let inputs = request_inputs(scope.clone());
        command.check_context(owner.manifest(), &owner.granted, &inputs)?;
        failure = "extensions.command_failed";
        let private = if private_change {
            private_database(&owner)?
        } else {
            None
        };
        let revision = crate::extension_host::revision(&extension);
        let guard_id = extension.clone();
        let guard_scope = scope.clone();
        let outcome =
            effects::command(&extension, &command, private.as_ref(), &scope, move || {
                crate::extension_host::revision(&guard_id) == revision
                    && active(&guard_id, &guard_scope)
            })?;
        match outcome {
            effects::CommandOutcome::Native => {
                crate::extension_host::audit(&extension, "action-ran")
            }
            effects::CommandOutcome::PrivateChanged => {
                crate::extension_host::storage::publications::storage_changed(&extension)
            }
        }
        Ok(())
    })();
    let elapsed = started.elapsed();
    if result.is_err() {
        diagnostics::observe("extensions", "failed", failure, Some(elapsed));
    } else if elapsed >= Duration::from_millis(100) {
        diagnostics::observe(
            "extensions",
            "success",
            "extensions.command_slow",
            Some(elapsed),
        );
    } else if private_change {
        diagnostics::observe(
            "extensions",
            "success",
            "extensions.command_private",
            Some(elapsed),
        );
    }
    result
}

fn request_inputs(scope: Scope) -> Inputs {
    Inputs {
        today: clock::today().to_string(),
        scope,
        ..Default::default()
    }
}

fn private_database(
    extension: &Extension,
) -> Result<Option<navi_extensions::PrivateDatabase>, String> {
    let manifest = extension.manifest();
    manifest
        .private_data
        .as_ref()
        .map(|schema| crate::extension_host::storage::private_data::load(&manifest.id, schema))
        .transpose()
}

/// A pull invalidates only the tab's local projections. It never requests
/// remote quotes or changes the authorization fields of a subscription.
#[derive(Clone, Default, PartialEq)]
struct Pulls(HashMap<PageTab, Pull>);

#[derive(Clone, Copy, Default, PartialEq)]
struct Pull {
    sequence: u64,
    pending: usize,
}

pub(crate) fn refreshing(tab: PageTab) -> bool {
    global::<Pulls>().with(|state| state.0.get(&tab).is_some_and(|p| p.pending != 0))
}

struct PendingPull(Signal<Pulls>, PageTab);

impl Drop for PendingPull {
    fn drop(&mut self) {
        if let Some(mut pulls) = untracked(|| self.0.try_get()) {
            pulls.0.entry(self.1).or_default().pending -= 1;
            self.0.set(pulls);
        }
    }
}

pub(crate) fn refresh(tab: PageTab) {
    if untracked(|| refreshing(tab)) {
        return;
    }
    let pulls = global::<Pulls>();
    pulls.update(|state| {
        let pull = state.0.entry(tab).or_default();
        pull.sequence += 1;
        pull.pending = 1;
    });
    crate::ui::haptics::selection();
    let dispatch = PendingPull(pulls, tab);
    // Let the reactive bridge dispatch the reads. Each consumer then holds
    // the indicator until it resolves, fails or is cancelled.
    spawn(async move {
        next_frame().await;
        next_frame().await;
        drop(dispatch);
    });
}

fn pull_sequence(scope: &Scope) -> u64 {
    match scope {
        Scope::Tab { tab } => {
            global::<Pulls>().with(|state| state.0.get(tab).map_or(0, |p| p.sequence))
        }
        _ => 0,
    }
}

/// Build a sharing key only after validating each caller. Independent domain
/// queries can share equivalent scope and projection across packages; private
/// and service results always retain the owning package identity.
fn query_key(owner: &Extension, scope: &Scope, query: &Query, source: (u64, u64)) -> String {
    let manifest = owner.manifest();
    let projection = match query {
        Query::Records { .. }
        | Query::RecordDays { .. }
        | Query::PendingDrafts { .. }
        | Query::Record { .. } => json!(manifest.inputs.records),
        Query::ReviewSummary { .. }
        | Query::ReviewReading { .. }
        | Query::ReviewEventDetail { .. }
        | Query::ReviewBodyDetail { .. }
        | Query::ReviewFinanceDetail { .. } => json!(manifest.inputs.review),
        // Exact date/grant checks already ran. Equivalent declared series
        // project the same data, independent of the granting package.
        Query::Health { .. } => {
            let mut kinds = manifest
                .inputs
                .health
                .as_ref()
                .expect("validated health spec")
                .series
                .clone();
            kinds.sort_by_key(|kind| *kind as u8);
            json!([
                kinds,
                crate::features::health::wearable::integration_source(manifest)
            ])
        }
        Query::PrivateRows { .. } | Query::ServiceCall { .. } | Query::IntegrationStatus {} => {
            json!([
                manifest.id,
                crate::extension_host::revision(&manifest.id),
                owner.granted
            ])
        }
        _ => Value::Null,
    };
    serde_json::to_string(&(
        scope,
        query,
        projection,
        source,
        untracked(|| pull_sequence(scope)),
    ))
    .expect("serializable query key")
}

async fn query_data(id: &str, scope: Scope, query: Query) -> Result<Value, String> {
    // An imperative read can be used to recheck a displayed selection before
    // committing it. It shares the queue but must not reuse an old snapshot.
    execute_query(id, scope, query, None, true).await
}

async fn execute_query(
    id: &str,
    scope: Scope,
    query: Query,
    ticket: Option<query_runtime::Ticket>,
    force: bool,
) -> Result<Value, String> {
    let extension = visual_extension(id, &scope)?;
    // A covered page may retain its data, but must not compete with the
    // active interaction for the last execution slot. Large visible
    // projections leave that slot available for lightweight and exact reads.
    use query_runtime::Priority;
    let priority = if !active(id, &scope) {
        Priority::Background
    } else if !force
        && matches!(
            query,
            Query::PortfolioHistory { .. }
                | Query::AssetHistory { .. }
                | Query::AssetHistoryBreakdown { .. }
                | Query::ReviewSummary { .. }
                | Query::Health { .. }
        )
    {
        Priority::Visible
    } else {
        Priority::Interactive
    };
    let lens = if matches!(scope, Scope::Tab { .. }) && !force {
        crate::features::assistant::studio::Lens::from_query(id, &query)
    } else {
        None
    };
    let result = execute_query_for(
        extension.clone(),
        scope.clone(),
        query,
        ticket,
        priority,
        force,
    )
    .await?;
    if visual_extension(id, &scope).as_ref() != Ok(&extension) {
        return Err("extension page changed while the query was running".into());
    }
    if let Some(lens) = lens {
        lens.remember();
    }
    Ok(result)
}

/// An agent context has its own exact per-turn lease, not a fabricated
/// active visual placement. The same bounded domain query queue is used.
pub(in crate::extension_host) async fn agent_query(
    extension: Extension,
    scope: Scope,
    query: Query,
    ticket: query_runtime::Ticket,
) -> Result<Value, String> {
    execute_query_for(
        extension,
        scope,
        query,
        Some(ticket),
        query_runtime::Priority::Background,
        true,
    )
    .await
}

async fn execute_query_for(
    extension: Extension,
    scope: Scope,
    query: Query,
    ticket: Option<query_runtime::Ticket>,
    priority: query_runtime::Priority,
    force: bool,
) -> Result<Value, String> {
    let id = extension.manifest().id.clone();
    if crate::extension_host::get(&id).as_ref() != Some(&extension) || !extension.enabled {
        return Err("extension query is unavailable".into());
    }
    let lease = crate::extension_host::revision(&id);
    let manifest = extension.manifest();
    let inputs = request_inputs(scope.clone());
    query.check_context(manifest, &extension.granted, &inputs)?;
    if crate::extension_host::registry::pairs::snapshot(manifest, &scope).is_none() {
        return Err("extension dependencies are unavailable".into());
    }
    let sources = query_sources::sources_for(&query, manifest);
    let domain = query_sources::revision(sources);
    let stamp = move |owner: &Extension| {
        untracked(|| query_sources::stamp(owner.manifest(), sources, domain))
    };
    let source = stamp(&extension);
    let key = query_key(&extension, &scope, &query, source);
    let result = query_runtime::read(
        key,
        ticket,
        priority,
        force,
        Box::new(move |cancellation| {
            Box::pin(async move {
                cancellation.check()?;
                if stamp(&extension) != source {
                    return Err("query data changed".into());
                }
                let manifest = extension.manifest();
                let private = if matches!(query, Query::PrivateRows { .. }) {
                    if crate::extension_host::get(&manifest.id).as_ref() != Some(&extension) {
                        return Err("extension changed while the query was queued".into());
                    }
                    private_database(&extension)?
                } else {
                    None
                };
                let result = effects::query(
                    &query,
                    &extension,
                    &inputs,
                    private.as_ref(),
                    cancellation.clone(),
                )
                .await?;
                cancellation.check()?;
                if stamp(&extension) != source {
                    return Err("query data changed".into());
                }
                Ok(result)
            })
        }),
    )
    .await?;
    // A shared result is not a shared capability lease. Revalidate the exact
    // consuming package, scope and dependency grant even on a cache hit.
    let current = crate::extension_host::get(&id)
        .filter(|owner| owner.enabled)
        .ok_or("extension query is unavailable")?;
    if crate::extension_host::revision(&id) != lease
        || crate::extension_host::registry::pairs::snapshot(current.manifest(), &scope).is_none()
    {
        return Err("extension changed while the query was running".into());
    }
    if stamp(&current) != source {
        return Err("query data changed".into());
    }
    Ok((*result).clone())
}

fn data_revision(
    extension: String,
    scope: Scope,
    sources: query_sources::SourceSet,
) -> Memo<String> {
    let domain = query_sources::revision(sources);
    computed(move || {
        // Keep the four numeric wire fields. Only the data field changes,
        // so an accepted same-subject result can stay visible during refresh.
        let Ok(owner) = visual_extension(&extension, &scope) else {
            return "unavailable".into();
        };
        let (epoch, generation) = crate::extension_host::revision(&extension);
        let (data, dependency) = query_sources::stamp(owner.manifest(), sources, domain);
        let source = (u128::from(pull_sequence(&scope)) << 64) | u128::from(data);
        format!("{epoch}:{generation}:{source}:{dependency}")
    })
}

#[module]
impl NativePages {
    /// Registers the mixed app's NSH module linker for non-visual exports.
    pub fn set_handler_loader(loader: Callback<Value, Value>, _cx: &mut ModuleCx) {
        global::<HandlerLoader>().set(HandlerLoader(Some(loader)));
    }

    /// Stages the installed immutable module revision for NSH's chunk loader.
    /// The application calls this before importing the given chunk name.
    pub fn stage_module(
        extension: String,
        scope: Value,
        module: String,
        _cx: &mut ModuleCx,
    ) -> Result<(), String> {
        let scope: Scope = parse(scope)?;
        let owner = visual_extension(&extension, &scope)?;
        if module_key(&owner) != module {
            return Err("extension module revision changed".into());
        }
        stage(&owner, module);
        Ok(())
    }

    /// Registers the live provider placement until the TSX owner disposes it.
    pub fn mount_contribution(
        parent: String,
        scope: Value,
        kind: String,
        selection: Option<Value>,
        _cx: &mut ModuleCx,
    ) -> Result<u64, String> {
        let scope: Scope = parse(scope)?;
        let selection = selection.map(parse::<ReviewSelection>).transpose()?;
        page_extension(&parent, &scope)?;
        let placements = global::<Placements>().get_untracked();
        let ticket = placements.next.get() + 1;
        placements.next.set(ticket);
        placements.mounts.borrow_mut().insert(
            ticket,
            Placement {
                parent,
                scope,
                kind,
                selection,
            },
        );
        Ok(ticket)
    }

    /// Ends a native contribution placement, including its action eligibility.
    pub fn unmount_contribution(ticket: u64, _cx: &mut ModuleCx) {
        global::<Placements>()
            .with_untracked(|placements| placements.mounts.borrow_mut().remove(&ticket));
    }

    /// Installed native contributors for one provider-owned placement. Each
    /// child has its own identity, grants and exact domain scope.
    pub fn contributions(
        parent: String,
        scope: Value,
        kind: String,
        selection: Option<Value>,
        _cx: &mut ModuleCx,
    ) -> Result<Memo<Value>, String> {
        let scope: Scope = parse(scope)?;
        let selection = selection.map(parse::<ReviewSelection>).transpose()?;
        Ok(computed(move || {
            let Some((slot, child_scope)) = page_extension(&parent, &scope)
                .ok()
                .and_then(|owner| contribution_scope(&owner, &scope, &kind, selection))
            else {
                return json!({"active":false,"scope":null,"modules":[]});
            };
            let modules = crate::extension_host::installed()
                .iter()
                .filter(|owner| {
                    owner.enabled
                        && owner.manifest().slots.contains(&slot)
                        && crate::extension_host::registry::pairs::snapshot(
                            owner.manifest(),
                            &child_scope,
                        )
                        .is_some()
                })
                .map(module_ref)
                .collect::<Vec<_>>();
            json!({"active":active(&parent,&scope) && !crate::shell::record_actions::overlay_open(), "scope":child_scope, "modules":modules})
        }))
    }

    /// Native contribution mounts in host-owned record or detail sheets.
    pub fn contextual_contributions(_cx: &mut ModuleCx) -> Memo<Value> {
        computed(|| {
            let Some((slot, scope)) =
                crate::features::extensions::ui::extension_surfaces::contextual_scope()
            else {
                return Value::Null;
            };
            let modules = crate::extension_host::installed()
                .iter()
                .filter(|owner| {
                    owner.enabled
                        && owner.manifest().slots.contains(&slot)
                        && crate::extension_host::registry::pairs::snapshot(
                            owner.manifest(),
                            &scope,
                        )
                        .is_some()
                })
                .map(module_ref)
                .collect::<Vec<_>>();
            json!({"scope":scope,"modules":modules})
        })
    }

    /// The installed extension's reactive declared data and preferences.
    pub fn data(
        extension: String,
        scope: Value,
        _cx: &mut ModuleCx,
    ) -> Result<Memo<Value>, String> {
        let scope: Scope = parse(scope)?;
        visual_extension(&extension, &scope)?;
        let version =
            crate::extension_host::storage::publications::storage_version(extension.clone());
        Ok(computed(move || {
            version.get();
            match visual_extension(&extension, &scope).and_then(|owner| {
                observations(&owner, scope.clone()).map(|data| data_value(&owner, &data))
            }) {
                Ok(data) => json!({"data":data}),
                Err(error) => json!({"error":error}),
            }
        }))
    }

    /// A private preference never requires constructing the owner's domain inputs.
    pub fn preference(
        extension: String,
        scope: Value,
        key: String,
        _cx: &mut ModuleCx,
    ) -> Result<Memo<Value>, String> {
        let scope: Scope = parse(scope)?;
        visual_extension(&extension, &scope)?;
        let version =
            crate::extension_host::storage::publications::storage_version(extension.clone());
        Ok(computed(move || {
            version.get();
            match visual_extension(&extension, &scope)
                .and_then(|_| crate::extension_host::storage(&extension))
            {
                Ok(mut storage) => json!({"data":storage.remove(&key)}),
                Err(error) => json!({"error":error}),
            }
        }))
    }

    /// Changes one owner preference, rejecting edits rendered from stale data.
    pub fn set_preference(
        extension: String,
        scope: Value,
        key: String,
        value: Value,
        expected: Value,
        _cx: &mut ModuleCx,
    ) -> Result<(), String> {
        let scope: Scope = parse(scope)?;
        let owner = visual_extension(&extension, &scope)?;
        if !active(&extension, &scope) || crate::shell::record_actions::overlay_open() {
            return Err("extension preference is not on the active page".into());
        }
        if key.is_empty() || key.len() > 180 || key.chars().any(char::is_control) {
            return Err("invalid preference key".into());
        }
        let mut storage = crate::extension_host::storage(&extension)?;
        if storage.get(&key).unwrap_or(&Value::Null) != &expected {
            crate::extension_host::storage::publications::storage_changed(&extension);
            return Err("This extension setting has changed".into());
        }
        storage.insert(key.clone(), value);
        if serde_json::to_vec(&storage)
            .map_err(|error| error.to_string())?
            .len()
            > navi_extensions::MAX_STORAGE
        {
            return Err("extension storage limit exceeded".into());
        }
        let body = serde_json::to_string(&storage).map_err(|error| error.to_string())?;
        crate::extension_host::with_db(|connection| {
            let tx = connection.unchecked_transaction()?;
            crate::extension_host::allocation_targets::sync_preference(
                &tx,
                &extension,
                &key,
                &expected,
                &storage[&key],
            )?;
            tx.execute("INSERT INTO ext_storage VALUES(?1,?2) ON CONFLICT(ext) DO UPDATE SET body=excluded.body",rusqlite::params![extension,body])?;
            crate::extension_host::append_audit(&tx, &extension, "control-changed")?;
            tx.commit()
        })?;
        crate::extension_host::storage::publications::storage_changed(&extension);
        drop(owner);
        Ok(())
    }

    /// Opens an installed extension's native root page.
    pub fn open_extension(extension: String, _cx: &mut ModuleCx) -> Result<(), String> {
        nav::open_extension_root(&extension)
    }

    /// Reactive, declared, owner-namespaced event observations. This is the
    /// same bounded projection used by record-kind packages; it does not
    /// expose other extensions' events or require a write grant to read one's own.
    pub fn own_events(
        extension: String,
        scope: Value,
        _cx: &mut ModuleCx,
    ) -> Result<Memo<Value>, String> {
        let scope: Scope = parse(scope)?;
        let owner = visual_extension(&extension, &scope)?;
        if owner.manifest().inputs.events_days.is_none() {
            return Err("own event observations were not declared".into());
        }
        Ok(computed(move || {
            let day = clock::today();
            let Some(owner) = visual_extension(&extension, &scope).ok() else {
                return json!({"today":day.to_string(),"events":[],"kinds":[]});
            };
            let events = ext_inputs::own_event_rows(owner.manifest(), &scope, day)
                .unwrap_or_default().into_iter().map(|row| json!({
                    "id":row.id, "extension_id":row.extension_id, "kind_id":row.kind_id,
                    "day":row.day.to_string(),"at_ms":row.at_ms,"time":clock::time_label(row.at_ms),
                    "value":row.value
                })).collect::<Vec<_>>();
            let kinds = crate::extension_host::package_kinds(&extension)
                .into_iter()
                .map(|k| json!({"kind":k.kind,"archived":k.archived,"custom":k.custom}))
                .collect::<Vec<_>>();
            json!({"today":day.to_string(),"events":events,"kinds":kinds})
        }))
    }

    /// Nudge the active Today viewport while dragging a contribution row.
    pub fn scroll_today(extension: String, delta: f32, _cx: &mut ModuleCx) -> Result<f32, String> {
        if !delta.is_finite()
            || !active(&extension, &Scope::Today)
            || crate::shell::record_actions::overlay_open()
        {
            return Err("Today is inactive".into());
        }
        Ok(crate::shell::home::scroll_today(delta))
    }

    /// Availability only, scoped to the selected journal provider.
    pub fn tracking_available(extension: String, _cx: &mut ModuleCx) -> Memo<bool> {
        computed(move || {
            providers::available(providers::ProviderKey::tab(PageTab::Records)).as_deref()
                == Some(&extension)
                && crate::features::extensions::ui::extension_surfaces::tracking_available()
        })
    }

    /// A tracking page may request a native editor, never issue a write.
    pub fn tracking_sheet(
        extension: String,
        scope: Value,
        request: Value,
        _cx: &mut ModuleCx,
    ) -> Result<(), String> {
        use crate::features::extensions::ui::extension_surfaces::{
            TrackingRequest, tracking_sheet,
        };
        let scope: Scope = parse(scope)?;
        let owner = page_extension(&extension, &scope)?;
        if !active(&extension, &scope)
            || crate::shell::record_actions::overlay_open()
            || !owner.manifest().owner_defined_kinds
            || owner.manifest().inputs.events_days.is_none()
            || !owner.granted.contains(&Permission::WriteEvents)
            || !crate::extension_host::dependencies_available(&extension)
        {
            return Err("Tracking is unavailable".into());
        }
        let request: TrackingRequest = parse(request)?;
        if matches!(request, TrackingRequest::Create { .. })
            && !matches!(&scope, Scope::Feature{route,..} if route=="new-tracker")
        {
            return Err("A creation sheet requires a new-tracker route".into());
        }
        if let TrackingRequest::Record { id } = &request {
            let row = crate::extension_host::storage::events::selected_event(&extension, id)
                .ok_or("Record unavailable")?;
            let today = clock::today();
            let window = owner.manifest().inputs.events_days.unwrap_or_default();
            if !(today.plus_days(-i32::from(window))..=today).contains(&row.day) {
                return Err("Record outside the requested period".into());
            }
            crate::features::extensions::ui::extension_surfaces::event_detail(row);
            return Ok(());
        }
        tracking_sheet(extension, request)
    }

    /// Request an owner-reviewed structured model result.
    pub async fn request_model(
        extension: String,
        scope: Value,
        task: String,
        input: Value,
    ) -> Result<Value, String> {
        crate::extension_host::bridge::native_tasks::model(extension, parse(scope)?, task, input)
            .await
    }
    /// Request an owner-selected bounded text file.
    pub async fn request_file(
        extension: String,
        scope: Value,
        task: String,
    ) -> Result<Value, String> {
        crate::extension_host::bridge::native_tasks::file(extension, parse(scope)?, task).await
    }
    /// Request an owner-reviewed public source search.
    pub async fn request_source(
        extension: String,
        scope: Value,
        task: String,
        input: Value,
    ) -> Result<Value, String> {
        crate::extension_host::bridge::native_tasks::source(extension, parse(scope)?, task, input)
            .await
    }

    /// A native read-only domain request. Returns the declared query result.
    pub async fn query(extension: String, scope: Value, query: Value) -> Result<Value, String> {
        query_data(&extension, parse(scope)?, parse(query)?).await
    }

    /// Bounded transport for an active integration handler ticket. Credentials
    /// are injected by the host and never returned to the module.
    pub async fn integration_fetch(ticket: String, request: Value) -> Result<Value, String> {
        let response =
            crate::extension_host::capabilities::integrations::fetch_for(ticket, parse(request)?)
                .await?;
        serde_json::to_value(response).map_err(|e| e.to_string())
    }

    /// Publish observations and private state of a current integration task.
    pub fn integration_publish(
        ticket: String,
        patch: Value,
        _cx: &mut ModuleCx,
    ) -> Result<(), String> {
        crate::extension_host::capabilities::integrations::publish(&ticket, parse(patch)?)
    }

    /// A native UI action. Business operations still enter ordinary native
    /// confirmation workflows rather than committing core records directly.
    pub fn command(
        extension: String,
        scope: Value,
        command: Value,
        _cx: &mut ModuleCx,
    ) -> Result<(), String> {
        let parsed: Result<(Scope, Command), String> = (|| Ok((parse(scope)?, parse(command)?)))();
        match parsed {
            Ok((scope, command)) => run_command(extension, scope, command),
            Err(error) => {
                diagnostics::observe("extensions", "failed", "extensions.command_invalid", None);
                Err(error)
            }
        }
    }

    /// Tracked committed-data generation for a custom package-wide observation.
    pub fn revision(
        extension: String,
        scope: Value,
        _cx: &mut ModuleCx,
    ) -> Result<Memo<String>, String> {
        let scope = parse(scope)?;
        let owner = visual_extension(&extension, &scope)?;
        Ok(data_revision(
            extension,
            scope,
            query_sources::package_sources(&owner),
        ))
    }

    /// Track just the committed dataset required by this typed request.
    pub fn query_revision(
        extension: String,
        scope: Value,
        query: Value,
        _cx: &mut ModuleCx,
    ) -> Result<Memo<String>, String> {
        let scope: Scope = parse(scope)?;
        let query: Query = parse(query)?;
        let owner = visual_extension(&extension, &scope)?;
        let manifest = owner.manifest();
        let inputs = request_inputs(scope.clone());
        query.check_context(manifest, &owner.granted, &inputs)?;
        Ok(data_revision(
            extension,
            scope,
            query_sources::sources_for(&query, manifest),
        ))
    }

    /// Submit a read with a consumer-owned cancellation ticket.
    pub async fn query_resource(
        extension: String,
        scope: Value,
        query: Value,
        ticket: String,
        force: bool,
    ) -> Result<Value, String> {
        if ticket.is_empty() || ticket.len() > 128 {
            return Err("invalid query ticket".into());
        }
        let lease = query_runtime::Ticket {
            owner: extension.clone(),
            id: ticket,
        };
        let scope = parse(scope)?;
        let _reading = match &scope {
            Scope::Tab { tab } if untracked(|| refreshing(*tab)) => {
                let pulls = global::<Pulls>();
                pulls.update(|state| state.0.entry(*tab).or_default().pending += 1);
                Some(PendingPull(pulls, *tab))
            }
            _ => None,
        };
        execute_query(&extension, scope, parse(query)?, Some(lease), force).await
    }

    /// Cancel only this consumer; a shared running computation retains its permit.
    pub fn cancel_query(extension: String, ticket: String, _cx: &mut ModuleCx) {
        query_runtime::cancel(&query_runtime::Ticket {
            owner: extension,
            id: ticket,
        });
    }

    /// The same civil day used by the native financial and health services.
    pub fn today(_cx: &mut ModuleCx) -> String {
        clock::today().to_string()
    }

    /// Device civil day, updated when the host's local day changes.
    pub fn current_day(_cx: &mut ModuleCx) -> Memo<String> {
        computed(|| clock::today().to_string())
    }

    /// Provider identities change with registry or preference edits, not tab presses.
    pub fn tab_providers(_cx: &mut ModuleCx) -> Memo<Value> {
        computed(|| {
            use providers::ProviderKey as Key;
            let page = |key| providers::available(key).and_then(|id| page_ref(&id));
            json!({
                "today": page(Key::Today),
                "records": page(Key::Records),
                "assets": page(Key::Assets),
                "review": page(Key::Review),
            })
        })
    }

    /// Native shell navigation observed by TSX.
    pub fn navigation(_cx: &mut ModuleCx) -> Memo<Value> {
        computed(move || {
            let routes = nav::open();
            let project = |route: &Route| match route {
                Route::ExtensionPage(extension) => Some(
                    json!({"extension": extension, "scope": Scope::Page, "page": page_ref(extension)}),
                ),
                Route::ExtensionFeature {
                    extension,
                    route,
                    params,
                } => Some(json!({
                    "extension": extension,
                    "page": page_ref(extension),
                    "scope": Scope::Feature { route: route.clone(), params: params.clone() },
                })),
                _ => None,
            };
            let feature = routes.last().and_then(project);
            let features = routes.iter().filter_map(project).collect::<Vec<_>>();
            json!({
                "tab": providers::from_tab(nav::tab()),
                "home": routes.is_empty(),
                "feature_input": global::<FeatureInput>().with(|input| input.event.clone()),
                "records_anchor": crate::shell::records_jump::anchor(),
                "feature": feature,
                "features": features,
                "settings": routes.last().and_then(|route| match route { Route::ExtensionDetail(id) => crate::extension_host::get(id).filter(|owner|owner.enabled&&owner.manifest().slots.contains(&Slot::Settings)).map(|owner|module_ref(&owner)), _=>None }),
            })
        })
    }

    /// Opens the native Settings surface.
    pub fn settings(_cx: &mut ModuleCx) {
        nav::push(Route::Settings);
    }

    /// Handle an unconsumed Back on a main tab. A route opened in the
    /// meantime keeps ownership of its own Back action.
    pub fn return_to_today(_cx: &mut ModuleCx) {
        if nav::open().is_empty() {
            nav::select(nav::Tab::Today);
        }
    }

    /// Pops the current native navigation frame.
    pub fn back(_cx: &mut ModuleCx) {
        nav::pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::{finance::ledger as finance, health::weights, review::notes};
    use navi_extensions::{PageTab, ReviewCurrency, ReviewPeriod, ReviewSelection};
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    #[component]
    fn Probe() -> impl IntoElement {
        use crate::infrastructure::{database as db, tasks};
        db::open().unwrap();
        tasks::mark_root();
        finance::load().unwrap();
        let installed = crate::extension_host::stored().unwrap();
        crate::extension_host::registry().set(crate::extension_host::Registry(installed));
        // A placement is resolved against the provider's declared semantic
        // route and grant, not the contributor's own guessed object identity.
        let assets_owner = crate::extension_host::get("asset-overview").unwrap();
        for (kind, route, slot, child_scope, grant) in [
            (
                "account",
                "account",
                Slot::AccountDetails,
                Scope::Account {
                    id: "selected-account".into(),
                },
                Permission::ReadAccountDetails,
            ),
            (
                "holding",
                "holding",
                Slot::HoldingDetails,
                Scope::Holding {
                    id: "selected-holding".into(),
                },
                Permission::ReadHoldingDetails,
            ),
        ] {
            let id = match &child_scope {
                Scope::Account { id } | Scope::Holding { id } => id.clone(),
                _ => unreachable!(),
            };
            let parent_scope = Scope::Feature {
                route: route.into(),
                params: std::collections::BTreeMap::from([(
                    "id".into(),
                    navi_extensions::RouteParam::Text(id),
                )]),
            };
            assert_eq!(
                contribution_scope(&assets_owner, &parent_scope, kind, None),
                Some((slot, child_scope))
            );
            let mut denied = assets_owner.clone();
            denied.granted.retain(|permission| *permission != grant);
            assert!(contribution_scope(&denied, &parent_scope, kind, None).is_none());
        }
        let review_owner = crate::extension_host::get("review-overview").unwrap();
        let selection = ReviewSelection {
            period: ReviewPeriod::Week,
            back: 1,
            currency: ReviewCurrency::Cny,
        };
        assert_eq!(
            contribution_scope(
                &review_owner,
                &Scope::Tab {
                    tab: PageTab::Review
                },
                "review",
                Some(selection)
            ),
            Some((
                Slot::ReviewSections,
                effects::selected_review_scope(selection)
            ))
        );
        assert!(
            contribution_scope(
                &review_owner,
                &Scope::Tab {
                    tab: PageTab::Review
                },
                "review",
                None
            )
            .is_none()
        );
        let cash = navi_finance::account::Account::parse("资产:现金").unwrap();
        let food = navi_finance::account::Account::parse("支出:餐饮").unwrap();
        let today = clock::today();
        let review = Scope::Tab {
            tab: PageTab::Review,
        };
        let review_query = Query::ReviewSummary { selection };
        let review_sources = query_sources::sources(&review_query);
        let revision = data_revision("review-overview".into(), review.clone(), review_sources);
        let before = revision.get();
        let finance_query = Query::ReviewFinanceDetail {
            selection,
            kind: navi_extensions::ReviewFinanceDetailKind::SpendingCategories,
            category: None,
            page: navi_extensions::PageRequest {
                offset: 0,
                limit: 8,
            },
        };
        let finance_revision = data_revision(
            "review-overview".into(),
            review.clone(),
            query_sources::sources(&finance_query),
        );
        let finance_before = finance_revision.get();
        let same_subscription =
            data_revision("review-overview".into(), review.clone(), review_sources);
        assert_eq!(
            same_subscription.get(),
            before,
            "remount must reuse the cached data generation"
        );
        let assets = Scope::Tab {
            tab: PageTab::Assets,
        };
        let assets_sources = query_sources::sources(&Query::PortfolioHistory {
            from: today.to_string(),
            to: today.to_string(),
        });
        let assets_revision = data_revision("asset-overview".into(), assets, assets_sources);
        let assets_before = assets_revision.get();
        assert!(weights::set(today, 72.0));
        assert!(notes::set(today, "Selected note"));
        assert_eq!(
            finance_before,
            finance_revision.get(),
            "same package's finance query must ignore health and notes"
        );
        assert_ne!(
            before,
            revision.get(),
            "a confirmed edit invalidates the native data accessor"
        );
        assert_eq!(
            assets_revision.get(),
            assets_before,
            "body and note edits must not invalidate the asset data cache"
        );
        let before = revision.get();
        assert!(weights::set(today, 71.0));
        assert_ne!(
            before,
            revision.get(),
            "same row count must still invalidate native data"
        );
        finance::save(
            navi_finance::journal::spend(
                navi_finance::journal::Entry {
                    id: "selected-expense".into(),
                    at: today.0.at(12, 0, 0, 0),
                    payee: "Fixture".into(),
                    note: String::new(),
                    source: navi_finance::journal::Source::Manual,
                },
                &cash,
                &food,
                12_345,
            )
            .unwrap(),
        )
        .unwrap();
        let status = signal("Checking native page queries");
        tasks::spawn_app(async move {
            for (period, back) in [
                (ReviewPeriod::Month, 0),
                (ReviewPeriod::Week, 0),
                (ReviewPeriod::Month, 1),
            ] {
                let selection = ReviewSelection {
                    period,
                    back,
                    currency: ReviewCurrency::Cny,
                };
                let summary = query_data(
                    "review-overview",
                    review.clone(),
                    Query::ReviewSummary { selection },
                )
                .await
                .unwrap();
                let body = query_data(
                    "review-overview",
                    review.clone(),
                    Query::ReviewBodyDetail {
                        selection,
                        days: 90,
                    },
                )
                .await
                .unwrap();
                assert_eq!(body["health"], summary["health"]);
                assert_eq!(body["current"], summary["current"]);
                assert_eq!(
                    body["health"]["current"]["weight_days"],
                    u32::from(back == 0)
                );
                assert_eq!(
                    summary["finance"]["spending"]["current_minor"],
                    if back == 0 { "12345" } else { "0" }
                );
                if back == 0 {
                    assert_eq!(summary["notes"]["items"][0]["text"], "Selected note");
                } else {
                    assert_eq!(summary["notes"]["items"], serde_json::json!([]));
                }
            }
            let assets = Scope::Tab {
                tab: PageTab::Assets,
            };
            let page = navi_extensions::PageRequest {
                offset: 0,
                limit: 8,
            };
            for query in [
                Query::PortfolioHistory {
                    from: today.plus_days(-30).to_string(),
                    to: today.to_string(),
                },
                Query::Portfolio {
                    order: None,
                    accounts: page,
                    holdings: page,
                    debts: page,
                },
            ] {
                let expected = match &query {
                    Query::PortfolioHistory { from, to } => {
                        serde_json::to_value(effects::test_history(from, to).unwrap())
                    }
                    Query::Portfolio {
                        order: _,
                        accounts,
                        holdings,
                        debts,
                    } => serde_json::to_value(
                        effects::test_portfolio(accounts, holdings, debts).unwrap(),
                    ),
                    _ => unreachable!(),
                }
                .unwrap();
                assert_eq!(
                    query_data("asset-overview", assets.clone(), query)
                        .await
                        .unwrap(),
                    expected
                );
            }
            assert!(
                query_data(
                    "asset-overview",
                    review.clone(),
                    Query::ReviewSummary {
                        selection: ReviewSelection {
                            period: ReviewPeriod::Week,
                            back: 0,
                            currency: ReviewCurrency::Cny
                        },
                    }
                )
                .await
                .is_err(),
                "wrong provider scope must not dispatch an unrelated query"
            );
            let invalid = Query::PortfolioHistory {
                from: today.plus_days(-366).to_string(),
                to: today.to_string(),
            };
            assert!(
                query_data("asset-overview", assets, invalid).await.is_err(),
                "exact query bounds still apply"
            );
            status.set("Native page queries checked");
        });
        text(move || status.get())
    }

    #[test]
    fn native_queries_match_domain_snapshots_and_track_edits() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Native page queries checked").unwrap();
    }
}
