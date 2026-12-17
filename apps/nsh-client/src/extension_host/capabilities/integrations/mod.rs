//! Generic owner-authorized external integration execution. The package owns
//! protocol, scheduling policy and response mapping; the host owns its lease,
//! credential, bounded transport and atomic observation publication.
use std::{cell::RefCell, collections::BTreeMap, rc::Rc, time::Duration};

use futures::future::{Either, select};
use navi_extensions::{
    IntegrationAuth, IntegrationMethod, IntegrationPatch, IntegrationProgress, IntegrationRequest,
    IntegrationResponse, IntegrationSpec, IntegrationStatus, IntegrationTaskInput,
    IntegrationTaskResult, Permission,
};
use navi_health::wearable::{DateSpan, merge_spans};
use nsh_core::{
    platform::{HttpCache, HttpRequest, Lifecycle},
    prelude::*,
    storage::Storage,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::extension_host::{Extension, bridge::native_pages};

use crate::{
    features::health::wearable,
    infrastructure::{clock, diagnostics::Operation, tasks},
};

const MAX_REQUESTS: usize = 96;
const MAX_RESPONSE: usize = navi_extensions::MAX_INTEGRATION_RESPONSE_BYTES;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(25);
const TASK_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Owner {
    pub id: String,
    revision: (u64, u64),
}
#[derive(Clone, Serialize, Deserialize)]
struct Credential {
    secret: String,
    origins: Vec<String>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Metadata {
    #[serde(default)]
    epoch: u64,
    state: Value,
    coverage: Vec<DateSpan>,
    last_success_ms: Option<i64>,
}
impl Default for Metadata {
    fn default() -> Self {
        Self {
            epoch: metadata_epoch(),
            state: json!({}),
            coverage: Vec::new(),
            last_success_ms: None,
        }
    }
}
#[derive(Clone, Default, PartialEq)]
struct Entry {
    meta: Metadata,
    connected: bool,
    running: bool,
    connecting: bool,
    error: Option<String>,
    progress: Option<IntegrationProgress>,
}
#[derive(Clone, Default, PartialEq)]
struct Entries(BTreeMap<String, Entry>);
struct Job {
    owner: Owner,
    diagnostic: Operation,
    package: Extension,
    credential: Credential,
    connecting: bool,
    requests: usize,
    pending: bool,
    staged: Metadata,
}
#[derive(Clone, Default)]
struct Jobs(Rc<RefCell<BTreeMap<String, Job>>>);

fn entries() -> Signal<Entries> {
    global::<Entries>()
}
fn jobs() -> Rc<RefCell<BTreeMap<String, Job>>> {
    global::<Jobs>().get_untracked().0
}
fn credential_key(id: &str) -> String {
    format!(crate::infrastructure::kv_key!("secret.integration.{}"), id)
}
fn metadata_key(id: &str) -> String {
    format!(crate::infrastructure::kv_key!("integration.state.{}"), id)
}
fn credential(id: &str, spec: &IntegrationSpec) -> Option<Credential> {
    let saved: Credential = serde_json::from_str(&Storage::get_item(&credential_key(id))?).ok()?;
    (saved.origins == spec.origins && !saved.secret.is_empty()).then_some(saved)
}
const METADATA_EPOCH_KEY: &str = crate::infrastructure::kv_key!("integration.restore-epoch");
fn metadata_epoch() -> u64 {
    Storage::get_item(METADATA_EPOCH_KEY)
        .and_then(|value| value.parse().ok())
        .unwrap_or(0)
}
fn read_meta(id: &str) -> Metadata {
    Storage::get_item(&metadata_key(id))
        .and_then(|raw| serde_json::from_str::<Metadata>(&raw).ok())
        .filter(|meta| meta.epoch == metadata_epoch())
        .unwrap_or_default()
}
fn save_meta(id: &str, meta: &Metadata) -> Result<(), String> {
    let mut saved = meta.clone();
    saved.epoch = metadata_epoch();
    let raw = serde_json::to_string(&saved).map_err(|e| e.to_string())?;
    Storage::set_item(metadata_key(id), raw).map_err(|_| "could not store integration state".into())
}
fn owner_for(extension: &Extension) -> Owner {
    Owner {
        id: extension.manifest().id.clone(),
        revision: crate::extension_host::revision(&extension.manifest().id),
    }
}
fn authorized(extension: &Extension) -> bool {
    extension.enabled
        && extension.manifest().integration.is_some()
        && extension.granted.contains(&Permission::RunIntegration)
        && crate::extension_host::dependencies_available(&extension.manifest().id)
}
pub fn owner(id: &str) -> Result<Owner, String> {
    crate::extension_host::get(id)
        .filter(authorized)
        .map(|e| owner_for(&e))
        .ok_or_else(|| "integration is not enabled or authorized".into())
}
pub fn current(owner: &Owner) -> bool {
    crate::extension_host::get(&owner.id).is_some_and(|e| authorized(&e) && owner_for(&e) == *owner)
}
fn spec(extension: &Extension) -> &IntegrationSpec {
    extension
        .manifest()
        .integration
        .as_ref()
        .expect("authorized integration")
}
fn ensure(extension: &Extension) {
    let id = &extension.manifest().id;
    let connected = credential(id, spec(extension)).is_some();
    entries().update(|all| {
        let entry = all.0.entry(id.clone()).or_insert_with(|| Entry {
            meta: read_meta(id),
            ..Entry::default()
        });
        entry.connected = connected;
    });
}
fn update(id: &str, f: impl FnOnce(&mut Entry)) {
    entries().update(|all| f(all.0.entry(id.into()).or_default()));
}

pub fn connecting(id: &str) -> bool {
    entries().with(|entries| entries.0.get(id).is_some_and(|e| e.connecting))
}
pub fn status(id: &str) -> IntegrationStatus {
    entries().with(|all| {
        let e = all.0.get(id).cloned().unwrap_or_default();
        IntegrationStatus {
            connected: e.connected,
            running: e.running,
            error: e.error,
            state: e.meta.state,
            progress: e.progress,
            last_success_ms: e.meta.last_success_ms,
        }
    })
}
/// Follow the selected semantic health provider when it is available; otherwise
/// use the ready integration that declares health observation publication.
pub fn health_source() -> Option<String> {
    let ready = |e: &Extension| {
        e.enabled
            && e.manifest()
                .integration
                .as_ref()
                .is_some_and(|s| s.health_observations)
            && e.granted.contains(&Permission::ReadHealthSeries)
            && crate::extension_host::dependencies_available(&e.manifest().id)
    };
    if let Some(id) = crate::extension_host::registry::providers::available_entry(
        navi_extensions::EntryPointKind::GarminDay,
    ) && crate::extension_host::get(&id).as_ref().is_some_and(ready)
    {
        return Some(id);
    }
    crate::extension_host::installed()
        .into_iter()
        .filter(ready)
        .map(|e| e.manifest().id.clone())
        .min()
}
pub fn health_status() -> IntegrationStatus {
    health_source().map_or_else(
        || IntegrationStatus {
            connected: false,
            running: false,
            error: None,
            state: json!({}),
            progress: None,
            last_success_ms: None,
        },
        |id| status(&id),
    )
}
pub fn health_coverage() -> Vec<DateSpan> {
    let Some(id) = health_source().or_else(wearable::stored_source) else {
        return Vec::new();
    };
    entries()
        .with(|all| all.0.get(&id).map(|e| e.meta.coverage.clone()))
        .unwrap_or_else(|| read_meta(&id).coverage)
}
pub(in crate::extension_host) fn observe_status() {
    entries().get();
}

pub(crate) fn observe_lifecycle() {
    effect(move || {
        let installed = crate::extension_host::installed();
        let ready = native_pages::handlers_ready();
        let foreground = lifecycle() == Lifecycle::Active;
        untracked(|| {
            for e in installed
                .iter()
                .filter(|e| e.manifest().integration.is_some())
            {
                ensure(e);
            }
            let stale = jobs()
                .borrow()
                .iter()
                .filter(|(_, j)| !current(&j.owner) || !foreground)
                .map(|(t, _)| t.clone())
                .collect::<Vec<_>>();
            for ticket in stale {
                cancel_ticket(&ticket);
            }
            if ready && foreground {
                for e in installed
                    .iter()
                    .filter(|e| authorized(e) && spec(e).foreground)
                {
                    if credential(&e.manifest().id, spec(e)).is_some() {
                        let _ = start(&e.manifest().id, "foreground", json!({}));
                    }
                }
            }
        });
    });
}

fn cancel_ticket(ticket: &str) {
    let job = jobs().borrow_mut().remove(ticket);
    if let Some(job) = job {
        job.diagnostic.finish("cancelled");
        update(&job.owner.id, |e| {
            e.running = false;
            e.connecting = false;
            e.progress = None;
        });
    }
}
pub fn stop(id: &str) -> Result<(), String> {
    owner(id)?;
    let ticket = jobs()
        .borrow()
        .iter()
        .find(|(_, job)| job.owner.id == id)
        .map(|(t, _)| t.clone());
    if let Some(t) = ticket {
        cancel_ticket(&t);
    }
    Ok(())
}
pub fn disconnect(lease: &Owner) -> Result<(), String> {
    if !current(lease) {
        return Err("integration authorization changed".into());
    }
    stop(&lease.id)?;
    Storage::remove_item(&credential_key(&lease.id));
    // A future key may identify another account. Retain observations, not the
    // prior connection's freshness/coverage or private service state.
    Storage::remove_item(&metadata_key(&lease.id));
    update(&lease.id, |e| *e = Entry::default());
    Ok(())
}
pub fn clear_after_restore() {
    let next = metadata_epoch().saturating_add(1);
    if Storage::set_item(METADATA_EPOCH_KEY, next.to_string()).is_err() {
        log::warn!("integration: could not invalidate device-local state epoch");
    }
    let tickets = jobs().borrow().keys().cloned().collect::<Vec<_>>();
    for ticket in tickets {
        cancel_ticket(&ticket);
    }
    let ids = entries()
        .get_untracked()
        .0
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    for id in ids {
        Storage::remove_item(&metadata_key(&id));
    }
    entries().set(Entries::default());
}

pub fn connect(lease: &Owner, key: String) -> Result<(), String> {
    if !current(lease) {
        return Err("integration authorization changed".into());
    }
    let key = key.trim().to_string();
    if key.is_empty() || key.len() > 4096 || key.chars().any(char::is_control) {
        return Err("invalid credential".into());
    }
    stop(&lease.id)?;
    let e = crate::extension_host::get(&lease.id).ok_or("integration is unavailable")?;
    let candidate = Credential {
        secret: key,
        origins: spec(&e).origins.clone(),
    };
    launch(e, "connect", json!({}), candidate, true)
}
pub fn start(id: &str, task: &str, input: Value) -> Result<(), String> {
    let lease = owner(id)?;
    let e = crate::extension_host::get(&lease.id).ok_or("integration unavailable")?;
    if spec(&e).health_observations && !e.granted.contains(&Permission::WriteHealthObservations) {
        return Err("health observation publication is not authorized".into());
    }
    if task != "foreground" && !spec(&e).allows_task(task) {
        return Err("integration task not declared".into());
    }
    if task == "foreground" && !spec(&e).foreground {
        return Err("foreground task not declared".into());
    }
    if !input.is_object() || input.to_string().len() > navi_extensions::MAX_INTEGRATION_INPUT_BYTES
    {
        return Err("invalid integration task input".into());
    }
    let key = credential(id, spec(&e)).ok_or("integration connection not configured")?;
    launch(e, task, input, key, false)
}
fn launch(
    package: Extension,
    task: &str,
    input: Value,
    credential: Credential,
    connecting: bool,
) -> Result<(), String> {
    if lifecycle() != Lifecycle::Active || !native_pages::handlers_ready() {
        return Err("integration runtime unavailable".into());
    }
    let lease = owner_for(&package);
    if jobs().borrow().values().any(|j| j.owner.id == lease.id) {
        return Err("integration is already running".into());
    }
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce).map_err(|_| "could not start integration task")?;
    let ticket = nonce.iter().map(|v| format!("{v:02x}")).collect::<String>();
    ensure(&package);
    let meta = if connecting {
        Metadata::default()
    } else {
        entries().with_untracked(|all| {
            all.0
                .get(&lease.id)
                .map(|e| e.meta.clone())
                .unwrap_or_default()
        })
    };
    let input = IntegrationTaskInput {
        ticket: ticket.clone(),
        task: task.into(),
        input,
        today: clock::today().to_string(),
        now_ms: clock::now_ms(),
        state: meta.state.clone(),
        connected: !connecting,
    };
    let diagnostic = Operation::start(
        "extensions",
        if connecting {
            "extensions.integration_connect"
        } else {
            "extensions.integration"
        },
    );
    jobs().borrow_mut().insert(
        ticket.clone(),
        Job {
            owner: lease.clone(),
            diagnostic,
            package: package.clone(),
            credential,
            connecting,
            requests: 0,
            pending: false,
            staged: meta,
        },
    );
    update(&lease.id, |e| {
        e.running = true;
        e.connecting = connecting;
        e.error = None;
        e.progress = None;
    });
    let automatic = task == "foreground";
    tasks::spawn_app(async move {
        let _permit = if automatic {
            let Some(permit) =
                tasks::automatic(tasks::AutomaticTask::Integration(ticket.clone())).await
            else {
                cancel_ticket(&ticket);
                return;
            };
            if !jobs().borrow().get(&ticket).is_some_and(valid_job) {
                cancel_ticket(&ticket);
                return;
            }
            Some(permit)
        } else {
            None
        };
        let call = native_pages::call_handler(
            &package,
            "integrationTask",
            serde_json::to_value(input).expect("task input"),
        );
        let (result, timed_out) = match select(Box::pin(call), Box::pin(timer(TASK_TIMEOUT))).await
        {
            Either::Left((result, _)) => (
                result
                    .and_then(|v| {
                        serde_json::from_value::<IntegrationTaskResult>(v)
                            .map_err(|e| e.to_string())
                    })
                    .and_then(|r| {
                        r.check()?;
                        Ok(r)
                    }),
                false,
            ),
            Either::Right(_) => (Err("integration task timed out".into()), true),
        };
        finish(&ticket, result, timed_out);
    });
    Ok(())
}
fn finish(ticket: &str, result: Result<IntegrationTaskResult, String>, timed_out: bool) {
    let job = jobs().borrow_mut().remove(ticket);
    let Some(job) = job else {
        return;
    };
    if !current(&job.owner) || lifecycle() != Lifecycle::Active {
        job.diagnostic.finish("cancelled");
        update(&job.owner.id, |e| {
            e.running = false;
            e.connecting = false;
            e.progress = None;
        });
        return;
    }
    let id = &job.owner.id;
    let done = result
        .map_err(|_| "integration-failed".to_owned())
        .and_then(|r| {
            if r.ok {
                Ok(())
            } else {
                Err(r.message.unwrap_or_else(|| "integration failed".into()))
            }
        });
    let success = done.and_then(|()| {
        if job.connecting {
            let raw = serde_json::to_string(&job.credential).map_err(|e| e.to_string())?;
            let previous = read_meta(id);
            save_meta(id, &job.staged)?;
            if Storage::set_item(credential_key(id), raw).is_err() {
                save_meta(id, &previous)?;
                return Err("could not store credential".into());
            }
            update(id, |e| {
                e.connected = true;
                e.meta = job.staged.clone();
            });
        }
        Ok(())
    });
    let connected = job.connecting && success.is_ok();
    if success.is_ok() {
        job.diagnostic.finish("success");
    } else if timed_out {
        job.diagnostic
            .finish_as("failed", "extensions.integration_timeout");
    } else {
        job.diagnostic
            .finish_as("failed", "extensions.integration_failed");
    }
    update(id, |e| {
        e.running = false;
        e.connecting = false;
        e.progress = None;
        e.error = success.err();
    });
    if connected && spec(&job.package).foreground {
        let _ = start(id, "foreground", json!({}));
    }
}
fn valid_job(job: &Job) -> bool {
    current(&job.owner) && lifecycle() == Lifecycle::Active
}

pub async fn fetch_for(
    ticket: String,
    request: IntegrationRequest,
) -> Result<IntegrationResponse, String> {
    let (url, method, accept, auth) = {
        let table = jobs();
        let mut table = table.borrow_mut();
        let job = table
            .get_mut(&ticket)
            .ok_or("integration task is no longer active")?;
        if !valid_job(job) || job.pending || job.requests >= MAX_REQUESTS {
            return Err("integration network budget or authority unavailable".into());
        }
        request.check(spec(&job.package))?;
        let auth = request.auth.map(|auth| match auth {
            IntegrationAuth::Credential { prefix } => format!("{prefix}{}", job.credential.secret),
            IntegrationAuth::Bearer { token } => format!("Bearer {token}"),
        });
        job.requests += 1;
        job.pending = true;
        (
            request.url,
            match request.method {
                IntegrationMethod::Get => "GET",
                IntegrationMethod::Post => "POST",
            },
            request.accept.as_header(),
            auth,
        )
    };
    let mut http = HttpRequest::new(method, url).header("Accept", accept);
    if let Some(auth) = auth {
        http = http.header("Authorization", auth);
    }
    if method == "POST" {
        http = http.body(Vec::new());
    }
    http.follow_redirects = false;
    http.cache = HttpCache::NoStore;
    let response = match select(Box::pin(fetch(http)), Box::pin(timer(REQUEST_TIMEOUT))).await {
        Either::Left((result, _)) => result.map_err(|_| "network".to_owned()),
        Either::Right(_) => Err("network".into()),
    };
    {
        let table = jobs();
        let mut table = table.borrow_mut();
        let job = table.get_mut(&ticket).ok_or("integration task cancelled")?;
        job.pending = false;
        if !valid_job(job) {
            return Err("integration task cancelled".into());
        }
    }
    let response = response?;
    if response.body.len() > MAX_RESPONSE {
        return Err("integration response too large".into());
    }
    Ok(IntegrationResponse {
        status: response.status(),
        body: String::from_utf8(response.body.to_vec()).map_err(|_| "unreadable response")?,
    })
}
pub fn publish(ticket: &str, patch: IntegrationPatch) -> Result<(), String> {
    let table = jobs();
    let mut table = table.borrow_mut();
    let job = table.get_mut(ticket).ok_or("integration task cancelled")?;
    if !valid_job(job) || job.pending {
        return Err("integration task no longer authorized".into());
    }
    patch.check(&clock::today().to_string())?;
    if patch.observations.is_some() || patch.coverage.is_some() {
        if job.connecting
            || !spec(&job.package).health_observations
            || !job
                .package
                .granted
                .contains(&Permission::WriteHealthObservations)
        {
            return Err("health observation publication not authorized".into());
        }
        let range = patch
            .coverage
            .as_ref()
            .ok_or("observations need a completed date range")?;
        let from = range.from.parse().map_err(|_| "invalid coverage start")?;
        let to = range.to.parse().map_err(|_| "invalid coverage end")?;
        let rows = patch.observations.unwrap_or_default();
        if rows
            .iter()
            .any(|row| row.day < range.from || row.day > range.to)
        {
            return Err("observation outside completed range".into());
        }
        wearable::commit(&job.owner.id, rows)?;
        let span = DateSpan::new(from, to).ok_or("invalid coverage")?;
        job.staged.coverage.push(span);
        job.staged.coverage = merge_spans(std::mem::take(&mut job.staged.coverage));
        if span.contains(clock::today()) {
            job.staged.last_success_ms = Some(clock::now_ms());
        }
    }
    if let Some(state) = patch.state {
        job.staged.state = state;
    }
    if !job.connecting {
        save_meta(&job.owner.id, &job.staged)?;
    }
    update(&job.owner.id, |e| {
        if !job.connecting {
            e.meta = job.staged.clone();
        }
        if let Some(p) = patch.progress {
            e.progress = Some(p);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    #[test]
    fn restore_invalidates_parked_integration_metadata_without_removing_credentials() {
        #[component]
        fn Probe() -> impl IntoElement {
            let id = "archived-wearable";
            let meta = Metadata {
                state: json!({"region":"fixture"}),
                ..Metadata::default()
            };
            save_meta(id, &meta).unwrap();
            let credential = Credential {
                secret: "fixture-key".into(),
                origins: vec!["https://service.example".into()],
            };
            Storage::set_item(
                credential_key(id),
                serde_json::to_string(&credential).unwrap(),
            )
            .unwrap();
            assert_eq!(read_meta(id).state, meta.state);
            assert!(!entries().get_untracked().0.contains_key(id));
            clear_after_restore();
            assert_eq!(read_meta(id).state, json!({}));
            assert!(Storage::get_item(&credential_key(id)).is_some());
            text("integration restore epoch checked")
        }
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("integration restore epoch checked").unwrap();
    }
}
