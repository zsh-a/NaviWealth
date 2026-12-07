//! The extension host: one thread owning every sandbox (a QuickJS runtime cannot move between
//! threads). The app sends install and run requests and awaits typed replies; a slow or broken
//! extension never blocks the UI, and three failures in a row disable it.

use std::{collections::HashMap, sync::mpsc, thread, time::Instant};

use crate::{
    ForegroundEvent, ForegroundOutput, Interaction, ServiceCall, ServiceCallResult,
    ServiceSourceData, ServiceSpec, Slot,
    engine::{Limits, Sandbox},
    error::ExtError,
    io::{Inputs, Outputs, Scope},
    manifest::{Manifest, Permission},
    package::Package,
    records::{EventValue, is_owner_kind_id},
    reply::{self, Reply, Sender},
};

const DISABLE_AFTER: u32 = 3;

enum Job {
    Activate {
        package: Package,
        reply: Sender<Result<(), ExtError>>,
    },
    Check {
        package: Package,
        reply: Sender<Result<CheckedPackage, ExtError>>,
    },
    Stage {
        checked: CheckedPackage,
        decision: mpsc::Receiver<()>,
        reply: Sender<Result<(), ExtError>>,
    },
    Run {
        id: String,
        slot: Slot,
        inputs: Inputs,
        granted: Vec<Permission>,
        shared_grants: Vec<String>,
        interaction: Option<Interaction>,
        reply: Sender<Result<Outputs, ExtError>>,
    },
    ParseStatement {
        id: String,
        file: crate::ImportFile,
        granted: Vec<Permission>,
        reply: Sender<Result<crate::ImportReport, ExtError>>,
    },
    ImportCommitted {
        id: String,
        input: crate::HookInput,
        granted: Vec<Permission>,
        reply: Sender<Result<crate::HookOutput, ExtError>>,
    },
    ForegroundEvent {
        id: String,
        event: ForegroundEvent,
        granted: Vec<Permission>,
        reply: Sender<Result<ForegroundOutput, ExtError>>,
    },
    RunService {
        reader: String,
        call: ServiceCall,
        scope: Scope,
        source: Option<ServiceSourceData>,
        provider_grants: Vec<Permission>,
        shared_grants: Vec<String>,
        reply: Sender<Result<ServiceCallResult, ExtError>>,
    },
    EnrichStatement {
        id: String,
        input: crate::EnrichmentInput,
        granted: Vec<Permission>,
        reply: Sender<Result<crate::EnrichmentOutput, ExtError>>,
    },
    AssistantTool {
        id: String,
        tool_id: String,
        inputs: Inputs,
        granted: Vec<Permission>,
        shared_grants: Vec<String>,
        reply: Sender<Result<crate::ToolOutput, ExtError>>,
    },
    Remove {
        id: String,
    },
}

struct Installed {
    manifest: Manifest,
    script: String,
    native_module: bool,
    failures: u32,
}

/// A handle to the host thread; cheap to clone and safe to keep in a global.
#[derive(Clone)]
pub struct Host {
    jobs: mpsc::Sender<Job>,
    limits: Limits,
}

/// Immutable proof that the exact package passed its sample-only contract.
/// It cannot be constructed by an app or altered after review.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckedPackage {
    package: Package,
    previews: Vec<Outputs>,
    limits: Limits,
}
impl CheckedPackage {
    pub fn package(&self) -> &Package {
        &self.package
    }
    pub fn previews(&self) -> &[Outputs] {
        &self.previews
    }
}

/// A staged activation does not replace the running package until its owner
/// commits the corresponding database transaction. Dropping it aborts.
pub struct Activation {
    decision: mpsc::Sender<()>,
    reply: Reply<Result<(), ExtError>>,
}
impl Activation {
    pub fn commit(self) -> Reply<Result<(), ExtError>> {
        let _ = self.decision.send(());
        self.reply
    }
}

impl Host {
    /// Starts the host thread.
    pub fn start(limits: Limits) -> Host {
        let (jobs, inbox) = mpsc::channel::<Job>();
        thread::Builder::new()
            .name("navi-extensions".into())
            .spawn(move || serve(inbox, limits))
            .map(|_| ())
            .unwrap_or_else(|e| eprintln!("navi-extensions: cannot start the host thread: {e}"));
        Host { jobs, limits }
    }

    /// Checks the declared entry points and optional sample contracts in fresh
    /// sandboxes, without accessing device data or installing anything.
    pub fn check(&self, package: Package) -> Reply<Result<CheckedPackage, ExtError>> {
        let (reply, rx) = reply::channel();
        let _ = self.jobs.send(Job::Check { package, reply });
        rx
    }

    /// Queue a checked package for activation with no further script
    /// execution. The decision is sent only after the durable transaction.
    pub fn stage(&self, checked: CheckedPackage) -> Result<Activation, ExtError> {
        if checked.limits != self.limits {
            return Err(ExtError::InvalidOutput(
                "package checked with different host limits".into(),
            ));
        }
        let (decision, wait) = mpsc::channel();
        let (reply, rx) = reply::channel();
        self.jobs
            .send(Job::Stage {
                checked,
                decision: wait,
                reply,
            })
            .map_err(|_| ExtError::HostStopped)?;
        Ok(Activation {
            decision,
            reply: rx,
        })
    }

    /// Checks and activates the package as one ordered host job.
    pub fn activate(&self, package: Package) -> Reply<Result<(), ExtError>> {
        let (reply, rx) = reply::channel();
        let _ = self.jobs.send(Job::Activate { package, reply });
        rx
    }

    /// Runs a view request on the snapshot; outputs are checked against the manifest and grants.
    pub fn run(
        &self,
        id: &str,
        slot: Slot,
        inputs: Inputs,
        granted: &[Permission],
    ) -> Reply<Result<Outputs, ExtError>> {
        self.run_scoped(id, slot, inputs, granted, &[])
    }
    pub fn run_scoped(
        &self,
        id: &str,
        slot: Slot,
        inputs: Inputs,
        granted: &[Permission],
        shared_grants: &[String],
    ) -> Reply<Result<Outputs, ExtError>> {
        self.request_run(id, slot, inputs, granted, shared_grants, None)
    }

    /// Dispatches a current owner action or a checked query response in
    /// a fresh sandbox. The app authenticates the typed interaction against
    /// the accepted mount and current invocation before sending this request.
    pub fn run_interaction(
        &self,
        id: &str,
        slot: Slot,
        inputs: Inputs,
        granted: &[Permission],
        shared_grants: &[String],
        interaction: Interaction,
    ) -> Reply<Result<Outputs, ExtError>> {
        self.request_run(id, slot, inputs, granted, shared_grants, Some(interaction))
    }

    fn request_run(
        &self,
        id: &str,
        slot: Slot,
        inputs: Inputs,
        granted: &[Permission],
        shared_grants: &[String],
        interaction: Option<Interaction>,
    ) -> Reply<Result<Outputs, ExtError>> {
        let (reply, rx) = reply::channel();
        let _ = self.jobs.send(Job::Run {
            id: id.into(),
            slot,
            inputs,
            granted: granted.to_vec(),
            shared_grants: shared_grants.to_vec(),
            interaction,
            reply,
        });
        rx
    }

    pub fn remove(&self, id: &str) {
        let _ = self.jobs.send(Job::Remove { id: id.into() });
    }

    pub fn parse_statement(
        &self,
        id: &str,
        file: crate::ImportFile,
        granted: &[Permission],
    ) -> Reply<Result<crate::ImportReport, ExtError>> {
        let (reply, rx) = reply::channel();
        let _ = self.jobs.send(Job::ParseStatement {
            id: id.into(),
            file,
            granted: granted.to_vec(),
            reply,
        });
        rx
    }
    pub fn run_import_committed(
        &self,
        id: &str,
        input: crate::HookInput,
        granted: &[Permission],
    ) -> Reply<Result<crate::HookOutput, ExtError>> {
        let (reply, rx) = reply::channel();
        let _ = self.jobs.send(Job::ImportCommitted {
            id: id.into(),
            input,
            granted: granted.to_vec(),
            reply,
        });
        rx
    }
    /// Observe one metadata-only foreground occurrence. The returned
    /// suggestions are inert until the owning app presents them for review.
    pub fn run_foreground_event(
        &self,
        id: &str,
        event: ForegroundEvent,
        granted: &[Permission],
    ) -> Reply<Result<ForegroundOutput, ExtError>> {
        let (reply, rx) = reply::channel();
        let _ = self.jobs.send(Job::ForegroundEvent {
            id: id.into(),
            event,
            granted: granted.to_vec(),
            reply,
        });
        rx
    }

    /// Execute one declared provider service under the current owner-approved
    /// pair. Only validated input and source projections enter the sandbox.
    pub fn run_service(
        &self,
        reader: &str,
        call: ServiceCall,
        scope: Scope,
        source: Option<ServiceSourceData>,
        provider_grants: &[Permission],
        shared_grants: &[String],
    ) -> Reply<Result<ServiceCallResult, ExtError>> {
        let (reply, rx) = reply::channel();
        let _ = self.jobs.send(Job::RunService {
            reader: reader.into(),
            call,
            scope,
            source,
            provider_grants: provider_grants.to_vec(),
            shared_grants: shared_grants.to_vec(),
            reply,
        });
        rx
    }

    pub fn enrich_statement(
        &self,
        id: &str,
        input: crate::EnrichmentInput,
        granted: &[Permission],
    ) -> Reply<Result<crate::EnrichmentOutput, ExtError>> {
        let (reply, rx) = reply::channel();
        let _ = self.jobs.send(Job::EnrichStatement {
            id: id.into(),
            input,
            granted: granted.to_vec(),
            reply,
        });
        rx
    }
    pub fn call_tool(
        &self,
        id: &str,
        tool_id: &str,
        inputs: Inputs,
        granted: &[Permission],
        shared_grants: &[String],
    ) -> Reply<Result<crate::ToolOutput, ExtError>> {
        let (reply, rx) = reply::channel();
        let _ = self.jobs.send(Job::AssistantTool {
            id: id.into(),
            tool_id: tool_id.into(),
            inputs,
            granted: granted.to_vec(),
            shared_grants: shared_grants.to_vec(),
            reply,
        });
        rx
    }
}

fn dependencies_available(
    installed: &HashMap<String, Installed>,
    id: &str,
    inputs: &Inputs,
    shared_grants: &[String],
) -> bool {
    installed.get(id).is_some_and(|reader| {
        reader.manifest.dependencies.iter().all(|dep| {
            shared_grants.contains(&dep.provider)
                && installed.get(&dep.provider).is_some_and(|provider| {
                    provider.failures < DISABLE_AFTER
                        && (dep.services.is_empty()
                            || (provider
                                .manifest
                                .permissions
                                .contains(&Permission::PublishServices)
                                && dep
                                    .services
                                    .iter()
                                    .all(|spec| provider.manifest.services.contains(spec))))
                        && inputs.shared.iter().any(|input| {
                            input.provider == dep.provider
                                && input.version == provider.manifest.version
                                && (dep.facts.is_empty()
                                    || provider
                                        .manifest
                                        .permissions
                                        .contains(&Permission::PublishFacts))
                                && input.records.iter().all(|record| {
                                    provider.manifest.record_kinds.iter().any(|k| {
                                        k.id == record.kind.id && k.value == record.kind.value
                                    }) || (provider.manifest.owner_defined_kinds
                                        && is_owner_kind_id(&record.kind.id))
                                })
                        })
                })
        })
    })
}

fn action_result<T>(ext: &mut Installed, result: Result<T, ExtError>) -> Result<T, ExtError> {
    if matches!(
        &result,
        Err(ExtError::DependencyUnavailable
            | ExtError::CapabilityUnavailable
            | ExtError::InvalidInput(_))
    ) {
        return result;
    }
    ext.failures = if result.is_ok() {
        0
    } else {
        ext.failures.saturating_add(1)
    };
    if ext.failures >= DISABLE_AFTER {
        Err(ExtError::Disabled)
    } else {
        result
    }
}

fn serve(inbox: mpsc::Receiver<Job>, limits: Limits) {
    let mut installed: HashMap<String, Installed> = HashMap::new();
    for job in inbox {
        match job {
            Job::Activate { package, reply } => {
                let result = check(&package, limits).map(|_| {
                    let native_module = package.is_native_module();
                    installed.insert(
                        package.manifest.id.clone(),
                        Installed {
                            manifest: package.manifest,
                            script: package.script,
                            native_module,
                            failures: 0,
                        },
                    );
                });
                reply.send(result);
            }
            Job::Check { package, reply } => {
                reply.send(check(&package, limits).map(|previews| CheckedPackage {
                    package,
                    previews,
                    limits,
                }));
            }
            Job::Stage {
                checked,
                decision,
                reply,
            } => {
                if decision.recv().is_ok() {
                    let package = checked.package;
                    let native_module = package.is_native_module();
                    installed.insert(
                        package.manifest.id.clone(),
                        Installed {
                            manifest: package.manifest,
                            script: package.script,
                            native_module,
                            failures: 0,
                        },
                    );
                    reply.send(Ok(()));
                }
            }
            Job::Run {
                id,
                slot,
                inputs,
                granted,
                shared_grants,
                interaction,
                reply,
            } => {
                // The app checks pair grants and provider facts before
                // constructing the snapshot; the host independently checks
                // the installed provider's identity/version and kind shape.
                let available = dependencies_available(&installed, &id, &inputs, &shared_grants);
                let Some(ext) = installed.get_mut(&id) else {
                    reply.send(Err(ExtError::NotInstalled));
                    continue;
                };
                if ext.native_module {
                    reply.send(Err(ExtError::CapabilityUnavailable));
                    continue;
                }
                if ext.failures >= DISABLE_AFTER {
                    reply.send(Err(ExtError::Disabled));
                    continue;
                }
                if !available {
                    reply.send(Err(ExtError::DependencyUnavailable));
                    continue;
                }
                let result = run(
                    &ext.manifest,
                    &ext.script,
                    Invocation {
                        slot,
                        event: interaction.as_ref(),
                    },
                    inputs,
                    &granted,
                    Some(&shared_grants),
                    limits,
                );
                reply.send(action_result(ext, result));
            }
            Job::Remove { id } => {
                installed.remove(&id);
            }
            Job::ParseStatement {
                id,
                file,
                granted,
                reply,
            } => {
                let Some(ext) = installed.get_mut(&id) else {
                    reply.send(Err(ExtError::NotInstalled));
                    continue;
                };
                if ext.failures >= DISABLE_AFTER {
                    reply.send(Err(ExtError::Disabled));
                    continue;
                }
                let result = parse_statement(&ext.manifest, &ext.script, file, &granted, limits);
                reply.send(result);
            }
            Job::ImportCommitted {
                id,
                input,
                granted,
                reply,
            } => {
                let Some(ext) = installed.get_mut(&id) else {
                    reply.send(Err(ExtError::NotInstalled));
                    continue;
                };
                if ext.failures >= DISABLE_AFTER {
                    reply.send(Err(ExtError::Disabled));
                    continue;
                }
                let result = run_hook(&ext.manifest, &ext.script, input, &granted, limits);
                reply.send(action_result(ext, result));
            }
            Job::ForegroundEvent {
                id,
                event,
                granted,
                reply,
            } => {
                let Some(ext) = installed.get_mut(&id) else {
                    reply.send(Err(ExtError::NotInstalled));
                    continue;
                };
                if ext.failures >= DISABLE_AFTER {
                    reply.send(Err(ExtError::Disabled));
                    continue;
                }
                let result =
                    run_foreground_event(&ext.manifest, &ext.script, &event, &granted, limits);
                reply.send(action_result(ext, result));
            }
            Job::RunService {
                reader,
                call,
                scope,
                source,
                provider_grants,
                shared_grants,
                reply,
            } => {
                let Some(reader) = installed.get(&reader) else {
                    reply.send(Err(ExtError::NotInstalled));
                    continue;
                };
                if reader.failures >= DISABLE_AFTER || !shared_grants.contains(&call.provider) {
                    reply.send(Err(ExtError::DependencyUnavailable));
                    continue;
                }
                let expected = match call.check(&reader.manifest, &scope) {
                    Ok(spec) => spec.clone(),
                    Err(error) => {
                        reply.send(Err(ExtError::InvalidInput(error)));
                        continue;
                    }
                };
                let Some(provider) = installed.get_mut(&call.provider) else {
                    reply.send(Err(ExtError::DependencyUnavailable));
                    continue;
                };
                if provider.failures >= DISABLE_AFTER {
                    reply.send(Err(ExtError::Disabled));
                    continue;
                }
                if !provider.manifest.services.contains(&expected) {
                    reply.send(Err(ExtError::DependencyUnavailable));
                    continue;
                }
                if !provider
                    .manifest
                    .permissions
                    .contains(&Permission::PublishServices)
                    || !provider_grants.contains(&Permission::PublishServices)
                {
                    reply.send(Err(ExtError::CapabilityUnavailable));
                    continue;
                }
                let result = execute_service(
                    &provider.manifest,
                    &provider.script,
                    &expected,
                    &call.input,
                    source.as_ref(),
                    limits,
                )
                .map(|value| ServiceCallResult {
                    provider: call.provider,
                    service: call.service,
                    version: call.version,
                    input: call.input,
                    value,
                });
                reply.send(action_result(provider, result));
            }
            Job::EnrichStatement {
                id,
                input,
                granted,
                reply,
            } => {
                let Some(ext) = installed.get_mut(&id) else {
                    reply.send(Err(ExtError::NotInstalled));
                    continue;
                };
                if ext.failures >= DISABLE_AFTER {
                    reply.send(Err(ExtError::Disabled));
                    continue;
                }
                let result = run_enricher(&ext.manifest, &ext.script, input, &granted, limits);
                reply.send(action_result(ext, result));
            }
            Job::AssistantTool {
                id,
                tool_id,
                inputs,
                granted,
                shared_grants,
                reply,
            } => {
                let available = dependencies_available(&installed, &id, &inputs, &shared_grants);
                let Some(ext) = installed.get_mut(&id) else {
                    reply.send(Err(ExtError::NotInstalled));
                    continue;
                };
                if ext.failures >= DISABLE_AFTER {
                    reply.send(Err(ExtError::Disabled));
                    continue;
                }
                if !available {
                    reply.send(Err(ExtError::DependencyUnavailable));
                    continue;
                }
                let result = run_tool(
                    &ext.manifest,
                    &ext.script,
                    &tool_id,
                    inputs,
                    &granted,
                    Some(&shared_grants),
                    limits,
                );
                reply.send(action_result(ext, result));
            }
        }
    }
}

struct Invocation<'a> {
    slot: Slot,
    event: Option<&'a Interaction>,
}

/// A runtime is disposable; only the explicit namespaced storage can survive
/// a call. In particular, a later permission revocation cannot leave previously
/// supplied private rows accessible in JavaScript globals.
fn run(
    manifest: &Manifest,
    script: &str,
    invocation: Invocation<'_>,
    mut inputs: Inputs,
    granted: &[Permission],
    shared_grants: Option<&[String]>,
    limits: Limits,
) -> Result<Outputs, ExtError> {
    let Invocation { slot, event } = invocation;
    if !manifest.slots.contains(&slot) {
        return Err(ExtError::InvalidOutput("undeclared view slot".into()));
    }
    if !inputs.scope.allowed_for(manifest, slot) {
        return Err(ExtError::InvalidOutput(
            "scope does not match view slot".into(),
        ));
    }
    inputs
        .check_state(Some(slot))
        .map_err(ExtError::InvalidInput)?;
    let (mut json, granted) = filtered_inputs(manifest, &mut inputs, granted, shared_grants)?;
    if let Some(event) = event {
        event
            .check(manifest, &granted, &inputs, slot)
            .map_err(ExtError::InvalidInput)?;
        json["event"] =
            serde_json::to_value(event).map_err(|err| ExtError::InvalidInput(err.to_string()))?;
    }
    let out = invoke(script, ScriptRequest::View { slot, api: &json }, limits)?;
    let outputs =
        Outputs::parse(&out, manifest, &granted, slot).map_err(ExtError::InvalidOutput)?;
    outputs
        .check_interaction(event)
        .map_err(ExtError::InvalidOutput)?;
    outputs
        .check_view_context(manifest, &inputs)
        .map_err(ExtError::InvalidOutput)?;
    outputs
        .check_control_bindings(&inputs)
        .map_err(ExtError::InvalidOutput)?;
    if let Some(effect) = &outputs.effect {
        effect
            .check_context(manifest, &granted, &inputs, event)
            .map_err(ExtError::InvalidOutput)?;
    }
    Ok(outputs)
}

fn filtered_inputs(
    manifest: &Manifest,
    inputs: &mut Inputs,
    granted: &[Permission],
    shared_grants: Option<&[String]>,
) -> Result<(serde_json::Value, Vec<Permission>), ExtError> {
    let granted: Vec<_> = granted
        .iter()
        .copied()
        .filter(|p| manifest.permissions.contains(p))
        .collect();
    let finance =
        manifest.inputs.transactions_days.is_some() && granted.contains(&Permission::ReadFinance);
    let dates = |days: u16| -> Option<(jiff::civil::Date, jiff::civil::Date)> {
        let today: jiff::civil::Date = inputs.today.parse().ok()?;
        let (from, to) = match &inputs.scope {
            Scope::Review { from, to } => (
                from.parse().ok()?,
                to.parse::<jiff::civil::Date>().ok()?.min(today),
            ),
            _ => (
                today
                    .checked_sub(jiff::Span::new().days(i64::from(days)))
                    .ok()?,
                today,
            ),
        };
        Some((
            from.max(
                today
                    .checked_sub(jiff::Span::new().days(i64::from(days)))
                    .ok()?,
            ),
            to,
        ))
    };
    let txn_dates = manifest.inputs.transactions_days.and_then(dates);
    let event_dates = manifest.inputs.events_days.and_then(dates);
    let in_range = |date: &str, range: Option<(jiff::civil::Date, jiff::civil::Date)>| {
        range.is_some_and(|(from, to)| {
            date.parse::<jiff::civil::Date>()
                .is_ok_and(|date| date >= from && date <= to)
        })
    };
    if !finance
        || matches!(inputs.scope, Scope::Holding { .. })
        || inputs.scope.is_nonfinance_record()
    {
        inputs.transactions = None;
    } else if let Some(rows) = &mut inputs.transactions {
        rows.retain(|row| {
            in_range(&row.day, txn_dates)
                && match &inputs.scope {
                    Scope::Account { id } => row.account.as_ref() == Some(id),
                    Scope::Record { id } => row.id.as_ref() == Some(id),
                    _ => true,
                }
        });
    }
    if manifest.inputs.events_days.is_none()
        || inputs.scope.is_nonfinance_record()
        || matches!(
            inputs.scope,
            Scope::Account { .. } | Scope::Holding { .. } | Scope::Record { .. }
        )
    {
        inputs.events = None;
    } else if let Some(rows) = &mut inputs.events {
        rows.retain(|event| {
            in_range(&event.day, event_dates)
                && event.extension_id == manifest.id
                && (manifest
                    .record_kinds
                    .iter()
                    .any(|kind| kind.id == event.kind_id && kind.value.accepts(event.value))
                    || (manifest.owner_defined_kinds
                        && is_owner_kind_id(&event.kind_id)
                        && match event.value {
                            EventValue::Occurrence => true,
                            EventValue::Quantity(n) => (1..=1_000_000).contains(&n),
                            EventValue::Scale(n) => (1..=5).contains(&n),
                            EventValue::Duration(n) => (1..=1440).contains(&n),
                        }))
        });
    }
    let holding = granted.contains(&Permission::ReadHoldings)
        && matches!(&inputs.scope, Scope::Holding {id} if inputs.holding.as_ref().is_some_and(|h| &h.id==id));
    if !holding {
        inputs.holding = None;
    }
    inputs.health = inputs.health.take().and_then(|health| {
        let spec = manifest.inputs.health.as_ref().filter(|_| {
            inputs.scope.allows_health_series() && granted.contains(&Permission::ReadHealthSeries)
        })?;
        health.filter(
            spec,
            crate::io::recent_range(&inputs.today, &inputs.scope, spec.days),
        )
    });
    // Contract invocations have only their packaged snapshots. Live runs must
    // supply every exact grant and requested definition/fact; unavailable
    // dependencies are a suspension, not a script failure.
    inputs.shared.retain(|input| {
        manifest
            .dependencies
            .iter()
            .any(|dep| dep.provider == input.provider)
            && shared_grants.is_none_or(|grants| grants.contains(&input.provider))
    });
    if inputs.shared.iter().enumerate().any(|(i, input)| {
        inputs.shared[..i]
            .iter()
            .any(|old| old.provider == input.provider)
    }) {
        return Err(ExtError::DependencyUnavailable);
    }
    for dep in &manifest.dependencies {
        let Some(input) = inputs
            .shared
            .iter_mut()
            .find(|input| input.provider == dep.provider)
        else {
            if shared_grants.is_some() {
                return Err(ExtError::DependencyUnavailable);
            }
            continue;
        };
        if input.check(dep).is_err() {
            return Err(ExtError::DependencyUnavailable);
        }
        let range = dep.events_days.and_then(|days| dates(days - 1));
        for kind in &mut input.records {
            if inputs.scope.is_nonfinance_record() {
                kind.events.clear();
            } else {
                kind.events.retain(|event| in_range(&event.day, range));
            }
        }
        if shared_grants.is_some()
            && (dep
                .facts
                .iter()
                .any(|id| !input.facts.iter().any(|fact| &fact.id == id))
                || dep
                    .record_kinds
                    .iter()
                    .any(|id| !input.records.iter().any(|kind| &kind.kind.id == id)))
        {
            return Err(ExtError::DependencyUnavailable);
        }
    }
    if let Some(crate::RecordInput::Garmin { summary }) = &mut inputs.record {
        summary.sanitize();
    }
    inputs.record = inputs.record.take().filter(|record| {
        record.allowed(
            manifest,
            &inputs.scope,
            &inputs.today,
            &granted,
            shared_grants,
            &inputs.shared,
        )
    });
    let mut json =
        serde_json::to_value(&*inputs).map_err(|e| ExtError::InvalidOutput(e.to_string()))?;
    let reveal_id = match &inputs.scope {
        Scope::Holding { .. } => {
            holding
                || (granted.contains(&Permission::ReadPortfolio)
                    && granted.contains(&Permission::ReadHoldingDetails))
        }
        Scope::Account { .. } => {
            (granted.contains(&Permission::ReadPortfolio)
                && granted.contains(&Permission::ReadAccountDetails))
                || (finance && inputs.transactions.as_ref().is_some_and(|t| !t.is_empty()))
        }
        Scope::Record { .. } => {
            finance && inputs.transactions.as_ref().is_some_and(|t| !t.is_empty())
        }
        Scope::Meal { .. } | Scope::Body { .. } | Scope::Garmin { .. } | Scope::Event { .. } => {
            inputs.record.is_some()
        }
        _ => true,
    };
    if !reveal_id && let Some(scope) = json["scope"].as_object_mut() {
        scope.remove("id");
        scope.remove("day");
        scope.remove("owner");
    }
    json["permissions"] = serde_json::json!(granted);
    Ok((json, granted))
}

/// Only these typed requests can reach the package's unified handle.
#[derive(serde::Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
enum ScriptRequest<'a> {
    View {
        slot: Slot,
        api: &'a serde_json::Value,
    },
    StatementImport {
        file: &'a crate::ImportFile,
    },
    ImportCommitted {
        input: &'a crate::HookInput,
    },
    ForegroundEvent {
        event: &'a ForegroundEvent,
    },
    Service {
        id: &'a str,
        version: &'a str,
        input: &'a serde_json::Map<String, serde_json::Value>,
        source: Option<&'a ServiceSourceData>,
    },
    StatementEnrichment {
        input: &'a crate::EnrichmentInput,
    },
    AssistantTool {
        id: &'a str,
        api: &'a serde_json::Value,
    },
}

fn invoke(script: &str, request: ScriptRequest<'_>, limits: Limits) -> Result<String, ExtError> {
    let start = Instant::now();
    let json = serde_json::to_string(&request)
        .map_err(|error| ExtError::InvalidInput(error.to_string()))?;
    let sandbox = Sandbox::new(script, limits)?;
    let remaining = limits.run_budget.saturating_sub(start.elapsed());
    if remaining.is_zero() {
        return Err(ExtError::Timeout);
    }
    sandbox.call(&json, remaining)
}

fn parse_statement(
    manifest: &Manifest,
    script: &str,
    file: crate::ImportFile,
    granted: &[Permission],
    limits: Limits,
) -> Result<crate::ImportReport, ExtError> {
    let spec = manifest
        .importer
        .as_ref()
        .filter(|_| granted.contains(&Permission::ImportFile))
        .ok_or_else(|| ExtError::InvalidOutput("import-file not granted".into()))?;
    file.check(spec).map_err(ExtError::InvalidOutput)?;
    let out = invoke(
        script,
        ScriptRequest::StatementImport { file: &file },
        limits,
    )?;
    let report = crate::ImportReport::parse(&out).map_err(ExtError::InvalidOutput)?;
    report.check_file(&file).map_err(ExtError::InvalidOutput)?;
    Ok(report)
}

fn run_hook(
    manifest: &Manifest,
    script: &str,
    mut input: crate::HookInput,
    granted: &[Permission],
    limits: Limits,
) -> Result<crate::HookOutput, ExtError> {
    let Some(days) = manifest.inputs.transactions_days.filter(|_| {
        manifest.import_committed
            && manifest.permissions.contains(&Permission::ImportHook)
            && granted.contains(&Permission::ImportHook)
            && granted.contains(&Permission::ReadFinance)
    }) else {
        return Err(ExtError::CapabilityUnavailable);
    };
    input.check().map_err(ExtError::InvalidInput)?;
    let today = input
        .today
        .parse::<jiff::civil::Date>()
        .map_err(|error| ExtError::InvalidInput(error.to_string()))?;
    let from = today
        .checked_sub(jiff::Span::new().days(i64::from(days)))
        .map_err(|error| ExtError::InvalidInput(error.to_string()))?;
    let allowed = |row: &crate::Txn| {
        row.day
            .parse::<jiff::civil::Date>()
            .is_ok_and(|day| day >= from && day <= today)
    };
    input.rows.retain(allowed);
    input.transactions.retain(allowed);
    if input.rows.is_empty() {
        return Ok(crate::HookOutput::default());
    }
    let out = invoke(
        script,
        ScriptRequest::ImportCommitted { input: &input },
        limits,
    )?;
    let output: crate::HookOutput =
        serde_json::from_str(&out).map_err(|error| ExtError::InvalidOutput(error.to_string()))?;
    output
        .check(&input.storage)
        .map_err(ExtError::InvalidOutput)?;
    Ok(output)
}
fn run_foreground_event(
    manifest: &Manifest,
    script: &str,
    event: &ForegroundEvent,
    granted: &[Permission],
    limits: Limits,
) -> Result<ForegroundOutput, ExtError> {
    if !manifest.subscriptions.contains(&event.kind())
        || !manifest.permissions.contains(&Permission::ObserveEvents)
        || !granted.contains(&Permission::ObserveEvents)
    {
        return Err(ExtError::CapabilityUnavailable);
    }
    event.check().map_err(ExtError::InvalidInput)?;
    let out = invoke(script, ScriptRequest::ForegroundEvent { event }, limits)?;
    let output: ForegroundOutput =
        serde_json::from_str(&out).map_err(|error| ExtError::InvalidOutput(error.to_string()))?;
    output.check(manifest).map_err(ExtError::InvalidOutput)?;
    Ok(output)
}
fn execute_service(
    manifest: &Manifest,
    script: &str,
    spec: &ServiceSpec,
    input: &serde_json::Map<String, serde_json::Value>,
    source: Option<&ServiceSourceData>,
    limits: Limits,
) -> Result<serde_json::Map<String, serde_json::Value>, ExtError> {
    spec.check_source_data(manifest.private_data.as_ref(), input, source)
        .map_err(ExtError::InvalidInput)?;
    let out = invoke(
        script,
        ScriptRequest::Service {
            id: &spec.id,
            version: &spec.version,
            input,
            source,
        },
        limits,
    )?;
    let value: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&out).map_err(|error| ExtError::InvalidOutput(error.to_string()))?;
    spec.check_output(&value).map_err(ExtError::InvalidOutput)?;
    Ok(value)
}
fn run_enricher(
    manifest: &Manifest,
    script: &str,
    input: crate::EnrichmentInput,
    granted: &[Permission],
    limits: Limits,
) -> Result<crate::EnrichmentOutput, ExtError> {
    if !manifest.statement_enricher
        || !manifest.permissions.contains(&Permission::EnrichStatement)
        || !granted.contains(&Permission::EnrichStatement)
    {
        return Err(ExtError::CapabilityUnavailable);
    }
    input.check().map_err(ExtError::InvalidInput)?;
    let out = invoke(
        script,
        ScriptRequest::StatementEnrichment { input: &input },
        limits,
    )?;
    let output: crate::EnrichmentOutput =
        serde_json::from_str(&out).map_err(|error| ExtError::InvalidOutput(error.to_string()))?;
    output.check().map_err(ExtError::InvalidOutput)?;
    Ok(output)
}
fn run_tool(
    manifest: &Manifest,
    script: &str,
    tool_id: &str,
    mut input: Inputs,
    granted: &[Permission],
    shared_grants: Option<&[String]>,
    limits: Limits,
) -> Result<crate::ToolOutput, ExtError> {
    if !manifest.tools.iter().any(|tool| tool.id == tool_id)
        || !manifest.permissions.contains(&Permission::AssistantTools)
        || !granted.contains(&Permission::AssistantTools)
    {
        return Err(ExtError::CapabilityUnavailable);
    }
    if input.scope != Scope::Today {
        return Err(ExtError::InvalidInput(
            "assistant tool scope must be Today".into(),
        ));
    }
    input.check_state(None).map_err(ExtError::InvalidInput)?;
    let (json, _) = filtered_inputs(manifest, &mut input, granted, shared_grants)?;
    let out = invoke(
        script,
        ScriptRequest::AssistantTool {
            id: tool_id,
            api: &json,
        },
        limits,
    )?;
    let output: crate::ToolOutput =
        serde_json::from_str(&out).map_err(|error| ExtError::InvalidOutput(error.to_string()))?;
    output.check().map_err(ExtError::InvalidOutput)?;
    Ok(output)
}

fn check(package: &Package, limits: Limits) -> Result<Vec<Outputs>, ExtError> {
    package.encode().map_err(ExtError::InvalidOutput)?;
    // An approved native module is imported by NSH, never executed as a
    // legacy handle(request) script. Review checks metadata only; module
    // linking and evaluation happen in the real application after consent.
    if package.is_native_module() {
        return Ok(Vec::new());
    }
    if !package.script.is_empty() {
        let start = Instant::now();
        let sandbox = Sandbox::new(&package.script, limits)?;
        let remaining = limits.run_budget.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return Err(ExtError::Timeout);
        }
        sandbox.require_handler(remaining)?;
    }
    let mut previews = Vec::new();
    let manifest = &package.manifest;
    for &slot in &manifest.slots {
        let samples: Vec<_> = package
            .view_contracts()
            .filter(|(_, s)| s.slot == slot)
            .collect();
        if !samples.iter().any(|(_, sample)| {
            sample.event.is_none() && !matches!(sample.inputs.scope, Scope::Feature { .. })
        }) {
            previews.push(run(
                manifest,
                &package.script,
                Invocation { slot, event: None },
                Inputs {
                    today: "2026-01-01".into(),
                    scope: Scope::sample(slot),
                    transactions: manifest.inputs.transactions_days.map(|_| Vec::new()),
                    events: manifest.inputs.events_days.map(|_| Vec::new()),
                    holding: None,
                    health: None,
                    record: None,
                    shared: Vec::new(),
                    storage: Default::default(),
                    state: Default::default(),
                },
                &manifest.permissions,
                None,
                limits,
            )?);
        }
        for (id, sample) in samples {
            let outputs = run(
                manifest,
                &package.script,
                Invocation {
                    slot,
                    event: sample.event.as_ref(),
                },
                sample.inputs.clone(),
                &manifest.permissions,
                None,
                limits,
            )
            .map_err(|error| contract_error(id, error))?;
            if outputs != sample.expected {
                return Err(ExtError::InvalidOutput(format!(
                    "contract {id}: sample contract did not match"
                )));
            }
            previews.push(outputs);
        }
    }
    for (id, sample) in package.import_contracts() {
        if parse_statement(
            manifest,
            &package.script,
            sample.file.clone(),
            &manifest.permissions,
            limits,
        )
        .map_err(|error| contract_error(id, error))?
            != sample.expected
        {
            return Err(ExtError::InvalidOutput(format!(
                "contract {id}: import sample contract did not match"
            )));
        }
    }
    for (id, sample) in package.hook_contracts() {
        if run_hook(
            manifest,
            &package.script,
            sample.input.clone(),
            &manifest.permissions,
            limits,
        )
        .map_err(|error| contract_error(id, error))?
            != sample.expected
        {
            return Err(ExtError::InvalidOutput(format!(
                "contract {id}: import hook sample contract did not match"
            )));
        }
    }
    for (id, sample) in package.enrichment_contracts() {
        if run_enricher(
            manifest,
            &package.script,
            sample.input.clone(),
            &manifest.permissions,
            limits,
        )
        .map_err(|error| contract_error(id, error))?
            != sample.expected
        {
            return Err(ExtError::InvalidOutput(format!(
                "contract {id}: statement enrichment sample contract did not match"
            )));
        }
    }
    for (id, sample) in package.tool_contracts() {
        if run_tool(
            manifest,
            &package.script,
            &sample.tool_id,
            sample.inputs.clone(),
            &manifest.permissions,
            None,
            limits,
        )
        .map_err(|error| contract_error(id, error))?
            != sample.expected
        {
            return Err(ExtError::InvalidOutput(format!(
                "contract {id}: assistant tool sample contract did not match"
            )));
        }
    }
    for (id, sample) in package.event_contracts() {
        if run_foreground_event(
            manifest,
            &package.script,
            &sample.event,
            &manifest.permissions,
            limits,
        )
        .map_err(|error| contract_error(id, error))?
            != sample.expected
        {
            return Err(ExtError::InvalidOutput(format!(
                "contract {id}: foreground event sample contract did not match"
            )));
        }
    }
    for (id, sample) in package.service_contracts() {
        let spec = manifest
            .services
            .iter()
            .find(|spec| spec.id == sample.id && spec.version == sample.version)
            .ok_or_else(|| ExtError::InvalidInput("sample for undeclared service".into()))?;
        if execute_service(
            manifest,
            &package.script,
            spec,
            &sample.input,
            sample.source.as_ref(),
            limits,
        )
        .map_err(|error| contract_error(id, error))?
            != sample.expected
        {
            return Err(ExtError::InvalidOutput(format!(
                "contract {id}: service sample contract did not match"
            )));
        }
    }
    Ok(previews)
}

fn contract_error(id: &str, error: ExtError) -> ExtError {
    ExtError::InvalidOutput(format!("contract {id}: {error}"))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::{
        io::Txn,
        view::{Slot, View},
    };

    #[test]
    fn complete_snapshot_detail_runs_under_existing_sandbox_limits() {
        let manifest = crate::snapshot::tests::manifest();
        let event = Interaction::QueryResult {
            id: "detail".into(),
            query: crate::QueryKind::SnapshotDetail,
            value: serde_json::to_value(crate::snapshot::tests::large_detail()).unwrap(),
        };
        let output=run(&manifest,
            "function handle({api,slot}) {const v=api.event.value;return {views:[{slot,view:{type:'text',text:[v.balances.items.length,v.holdings.items.length,v.rates.length,Object.isFrozen(v.holdings.items[0])].join(':')}}]};}",
            Invocation{slot:Slot::ExtensionPage,event:Some(&event)},
            Inputs{today:"2026-12-06".into(),scope:crate::snapshot::tests::feature(),..Default::default()},
            &[Permission::ReadValuationSnapshots],None,Limits::default()).unwrap();
        assert_eq!(
            output.views[0].view,
            View::Text {
                text: "16:16:3:true".into()
            }
        );
    }

    #[test]
    fn complete_valuation_rates_run_under_existing_sandbox_limits() {
        let manifest = crate::valuation::tests::manifest();
        let event = Interaction::QueryResult {
            id: "rates".into(),
            query: crate::QueryKind::ValuationRates,
            value: serde_json::to_value(crate::valuation::tests::large_result()).unwrap(),
        };
        let output=run(&manifest,
            "function handle({api,slot}) {const v=api.event.value;return {views:[{slot,view:{type:'text',text:[v.trend.length,v.rates.items.length,v.affected.items.length,Object.isFrozen(v.trend[0])].join(':')}}]};}",
            Invocation{slot:Slot::ExtensionPage,event:Some(&event)},
            Inputs{today:"2026-12-06".into(),scope:crate::valuation::tests::feature("","","rates"),..Default::default()},
            &[Permission::ReadValuationRecords],None,Limits::default()).unwrap();
        assert_eq!(
            output.views[0].view,
            View::Text {
                text: "90:16:16:true".into()
            }
        );
    }

    #[test]
    fn complete_holding_detail_runs_under_existing_sandbox_limits() {
        let manifest = crate::holding_detail::tests::manifest();
        let event = Interaction::QueryResult {
            id: "holding".into(),
            query: crate::QueryKind::HoldingDetail,
            value: serde_json::to_value(crate::holding_detail::tests::large_result()).unwrap(),
        };
        let output=run(
            &manifest,
            "function handle({api,slot}) {const v=api.event.value;return {views:[{slot,view:{type:'text',text:[v.trend.length,v.prices.items.length,v.trades.items.length,Object.isFrozen(v.trend[0])].join(':')}}]};}",
            Invocation{slot:Slot::ExtensionPage,event:Some(&event)},
            Inputs{today:"2026-12-06".into(),scope:crate::holding_detail::tests::feature("stock-1"),..Default::default()},
            &[Permission::ReadPortfolio,Permission::ReadHoldingDetails],None,Limits::default()
        ).unwrap();
        assert_eq!(
            output.views[0].view,
            View::Text {
                text: "90:16:16:true".into()
            }
        );
    }

    #[test]
    fn holding_detail_reader_reveals_only_granted_identity_and_no_legacy_snapshot() {
        let wire = serde_json::json!({
            "format":1,"manifest":{"id":"holding-reader","name":"Holding","version":"1","api":"2","slots":["holding-details"],"permissions":["read-portfolio","read-holding-details"]},
            "script":r#"function handle({slot,api}) {
                let raw=false; try { api.query.holding(); raw=true; } catch {}
                if(raw) throw new Error("legacy holding snapshot leaked");
                if(api.can('read-portfolio')&&api.can('read-holding-details')) return {effect:{type:'query',id:'holding',query:{type:'holding-detail',id:api.scope.id,period:'month',trades:{offset:0,limit:1},prices:{offset:0,limit:1}}}};
                return {views:[{slot,view:{type:'text',text:api.scope.id||'hidden'}}]};
            }"#,
            "contracts":[
                {"id":"host-view-1","type":"view","case":{"slot":"holding-details","inputs":{"today":"2026-12-06","scope":{"type":"holding","id":"stock-1"},"storage":{}},"expected":{"effect":{"type":"query","id":"holding","query":{"type":"holding-detail","id":"stock-1","period":"month","trades":{"offset":0,"limit":1},"prices":{"offset":0,"limit":1}}}}}}
            ]
        });
        let package = Package::parse(wire.to_string().as_bytes()).unwrap();
        let manifest = package.manifest.clone();
        let host = Host::start(Limits::default());
        host.activate(package).wait().unwrap().unwrap();
        let grants = [Permission::ReadPortfolio, Permission::ReadHoldingDetails];
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Holding {
                id: "stock-1".into(),
            },
            holding: Some(crate::HoldingInput {
                id: "stock-1".into(),
                name: "Stock".into(),
                currency: "USD".into(),
                quantity_scaled: "1000000".into(),
                cost_minor: "100".into(),
                value_minor: None,
                quote_day: None,
                price_scaled: None,
            }),
            ..Default::default()
        };
        let output = host
            .run(
                "holding-reader",
                Slot::HoldingDetails,
                inputs.clone(),
                &grants,
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(
            matches!(output.effect,Some(crate::Effect::Query{query:crate::Query::HoldingDetail{id,..},..}) if id=="stock-1")
        );
        for denied in [&[][..], &grants[..1], &grants[1..]] {
            let output = host
                .run(
                    "holding-reader",
                    Slot::HoldingDetails,
                    inputs.clone(),
                    denied,
                )
                .wait()
                .unwrap()
                .unwrap();
            assert!(output.effect.is_none());
            assert_eq!(
                output.views[0].view,
                View::Text {
                    text: "hidden".into()
                }
            );
        }
        let invalid = run(
            &manifest,
            "function handle() {return {effect:{type:'query',id:'holding',query:{type:'holding-detail',id:'stock-2',period:'month',trades:{offset:0,limit:1},prices:{offset:0,limit:1}}}};}",
            Invocation {
                slot: Slot::HoldingDetails,
                event: None,
            },
            inputs,
            &grants,
            None,
            Limits::default(),
        );
        assert!(matches!(invalid, Err(ExtError::InvalidOutput(_))));
    }

    #[test]
    fn holding_contribution_mount_previews_inert_and_rejects_wrong_feature() {
        let wire = serde_json::json!({
            "format":1,"manifest":crate::holding_detail::tests::manifest(),
            "script":"function handle({slot,api}) { if(api.scope.type==='feature'||api.state.force)return {views:[{slot,view:{type:'holding-contributions'}}]};return {};}",
            "contracts":[
                {"id":"host-view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"feature","route":"holding","params":{"id":"stock-1"}},"storage":{}},"expected":{"views":[{"slot":"extension-page","view":{"type":"holding-contributions"}}]}}}
            ]
        });
        let pkg = Package::parse(wire.to_string().as_bytes()).unwrap();
        let mut invalid = wire.clone();
        invalid["contracts"][0]["case"]["inputs"]["scope"] =
            serde_json::json!({"type":"feature","route":"other","params":{"id":"stock-1"}});
        assert!(Package::parse(invalid.to_string().as_bytes()).is_err());
        let host = Host::start(Limits::default());
        let preview = host.check(pkg.clone()).wait().unwrap().unwrap();
        assert!(preview.previews().contains(&pkg.view_case(0).expected));
        let input = pkg.view_case(0).inputs.clone();
        host.activate(pkg).wait().unwrap().unwrap();
        let grants = [Permission::ReadPortfolio, Permission::ReadHoldingDetails];
        let output = host
            .run_scoped("holding-reader", Slot::ExtensionPage, input, &grants, &[])
            .wait()
            .unwrap()
            .unwrap();
        assert!(matches!(
            output.views[0].view,
            View::HoldingContributions {}
        ));
        let invalid = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Page,
            state: serde_json::json!({"force":true})
                .as_object()
                .unwrap()
                .clone(),
            ..Default::default()
        };
        assert!(matches!(
            host.run_scoped("holding-reader", Slot::ExtensionPage, invalid, &grants, &[])
                .wait()
                .unwrap(),
            Err(ExtError::InvalidOutput(_))
        ));
    }

    #[test]
    fn account_detail_reader_gets_only_granted_scope_identity_and_exact_query() {
        use serde_json::json;
        let wire = json!({
            "format":1,"manifest":{"id":"account-reader","name":"Account reader","version":"1","api":"2","slots":["account-details"],"permissions":["read-portfolio","read-account-details"]},
            "script":r#"
                function handle({slot,api}) {
                    let raw=false;
                    try { api.query.transactions(); raw=true; } catch {}
                    if(raw) throw new Error("raw transactions leaked");
                    if(api.can('read-portfolio')&&api.can('read-account-details'))
                        return {effect:{type:'query',id:'account',query:{type:'account-detail',id:api.scope.id,transactions:{offset:0,limit:1},checks:{offset:0,limit:1}}}};
                    return {views:[{slot,view:{type:'text',text:api.scope.id||'hidden'}}]};
                }"#,
            "contracts":[
                {"id":"host-view-1","type":"view","case":{"slot":"account-details","inputs":{"today":"2026-12-06","scope":{"type":"account","id":"资产:银行卡"},"storage":{}},"expected":{"effect":{"type":"query","id":"account","query":{"type":"account-detail","id":"资产:银行卡","transactions":{"offset":0,"limit":1},"checks":{"offset":0,"limit":1}}}}}}
            ]
        });
        let package = Package::parse(wire.to_string().as_bytes()).unwrap();
        let host = Host::start(Limits::default());
        let manifest = package.manifest.clone();
        host.activate(package).wait().unwrap().unwrap();
        let grants = [Permission::ReadPortfolio, Permission::ReadAccountDetails];
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Account {
                id: "资产:银行卡".into(),
            },
            transactions: Some(vec![Txn {
                day: "2026-12-06".into(),
                payee: "private".into(),
                minor: -10,
                account: Some("资产:银行卡".into()),
                id: Some("txn".into()),
            }]),
            ..Default::default()
        };
        let output = host
            .run(
                "account-reader",
                Slot::AccountDetails,
                inputs.clone(),
                &grants,
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(
            matches!(output.effect,Some(crate::Effect::Query{query:crate::Query::AccountDetail{id,..},..}) if id=="资产:银行卡")
        );
        for denied in [&[][..], &grants[..1], &grants[1..]] {
            let output = host
                .run(
                    "account-reader",
                    Slot::AccountDetails,
                    inputs.clone(),
                    denied,
                )
                .wait()
                .unwrap()
                .unwrap();
            assert!(output.effect.is_none());
            assert_eq!(
                output.views[0].view,
                View::Text {
                    text: "hidden".into()
                }
            );
        }
        let invalid = run(
            &manifest,
            "function handle() {return {effect:{type:'query',id:'account',query:{type:'account-detail',id:'资产:另一账户',transactions:{offset:0,limit:1},checks:{offset:0,limit:1}}}};}",
            Invocation {
                slot: Slot::AccountDetails,
                event: None,
            },
            inputs,
            &grants,
            None,
            Limits::default(),
        );
        assert!(matches!(invalid, Err(ExtError::InvalidOutput(_))));
    }

    #[test]
    fn account_contributions_preview_and_runtime_keep_exact_feature_scope() {
        let wire = serde_json::json!({
            "format":1,"manifest":crate::account_detail::tests::manifest(),
            "script":"function handle({slot,api}) {if(api.scope.type==='feature'||api.state.force)return {views:[{slot,view:{type:'account-contributions'}}]};return {};}",
            "contracts":[
                {"id":"host-view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"feature","route":"account","params":{"id":"资产:银行卡"}},"storage":{}},"expected":{"views":[{"slot":"extension-page","view":{"type":"account-contributions"}}]}}}
            ]
        });
        let pkg = Package::parse(wire.to_string().as_bytes()).unwrap();
        let mut invalid = wire.clone();
        invalid["contracts"][0]["case"]["inputs"]["scope"] =
            serde_json::json!({"type":"feature","route":"other","params":{"id":"资产:银行卡"}});
        assert!(Package::parse(invalid.to_string().as_bytes()).is_err());
        let host = Host::start(Limits::default());
        let preview = host.check(pkg.clone()).wait().unwrap().unwrap();
        assert!(preview.previews().contains(&pkg.view_case(0).expected));
        let input = pkg.view_case(0).inputs.clone();
        host.activate(pkg).wait().unwrap().unwrap();
        let grants = [Permission::ReadPortfolio, Permission::ReadAccountDetails];
        let output = host
            .run_scoped("asset", Slot::ExtensionPage, input, &grants, &[])
            .wait()
            .unwrap()
            .unwrap();
        assert!(matches!(
            output.views[0].view,
            View::AccountContributions {}
        ));
        let invalid = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Page,
            state: serde_json::json!({"force":true})
                .as_object()
                .unwrap()
                .clone(),
            ..Default::default()
        };
        assert!(matches!(
            host.run_scoped("asset", Slot::ExtensionPage, invalid, &grants, &[])
                .wait()
                .unwrap(),
            Err(ExtError::InvalidOutput(_))
        ));
    }

    #[test]
    fn today_contributions_preview_is_inert_and_runtime_rejects_other_tab() {
        let wire = serde_json::json!({
            "format":1,"manifest":{"id":"mount-today","name":"Mount","version":"1","api":"2","slots":["extension-page"],"page_tab":"assets","permissions":["read-today"]},
            "script":"function handle({slot}) {return {views:[{slot,view:{type:'today-contributions'}}]};}",
            "contracts":[
                {"id":"host-view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"storage":{}},"expected":{"views":[{"slot":"extension-page","view":{"type":"today-contributions"}}]}}}
            ]
        });
        let pkg = Package::parse(wire.to_string().as_bytes()).unwrap();
        let mut invalid = wire.clone();
        invalid["contracts"][0]["case"]["inputs"]["scope"] =
            serde_json::json!({"type":"tab","tab":"assets"});
        assert!(Package::parse(invalid.to_string().as_bytes()).is_err());
        let host = Host::start(Limits::default());
        let preview = host.check(pkg.clone()).wait().unwrap().unwrap();
        assert_eq!(preview.previews(), &[pkg.view_case(0).expected.clone()]);
        host.activate(pkg).wait().unwrap().unwrap();
        let grants = [Permission::ReadToday];
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        let output = host
            .run_scoped(
                "mount-today",
                Slot::ExtensionPage,
                inputs.clone(),
                &grants,
                &[],
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(matches!(output.views[0].view, View::TodayContributions {}));
        let invalid = Inputs {
            scope: Scope::Tab {
                tab: crate::PageTab::Assets,
            },
            ..inputs
        };
        assert!(matches!(
            host.run_scoped("mount-today", Slot::ExtensionPage, invalid, &grants, &[])
                .wait()
                .unwrap(),
            Err(ExtError::InvalidOutput(_))
        ));
    }

    #[test]
    fn review_contributions_mount_samples_are_inert_and_runtime_scope_checked() {
        let wire = serde_json::json!({
            "format":1,"manifest":{"id":"mount","name":"Mount","version":"1","api":"2","slots":["extension-page"],"page_tab":"assets","permissions":["read-review"],"inputs":{"review":{"sections":["events"],"max_back":4,"event_details":true}}},
            "script":"function handle({slot}) {return {views:[{slot,view:{type:'review-contributions',selection:{period:'week',back:0,currency:'CNY'}}}]};}",
            "contracts":[
                {"id":"host-view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-05","scope":{"type":"page"},"storage":{}},"expected":{"views":[{"slot":"extension-page","view":{"type":"review-contributions","selection":{"period":"week","back":0,"currency":"CNY"}}}]}}}
            ]
        });
        let pkg = Package::parse(wire.to_string().as_bytes()).unwrap();
        let mut invalid = wire.clone();
        invalid["contracts"][0]["case"]["inputs"]["scope"] =
            serde_json::json!({"type":"tab","tab":"assets"});
        assert!(Package::parse(invalid.to_string().as_bytes()).is_err());
        let host = Host::start(Limits::default());
        let preview = host.check(pkg.clone()).wait().unwrap().unwrap();
        assert_eq!(preview.previews(), &[pkg.view_case(0).expected.clone()]);
        host.activate(pkg).wait().unwrap().unwrap();
        let grants = [Permission::ReadReview];
        let inputs = Inputs {
            today: "2026-12-05".into(),
            scope: Scope::Page,
            ..Default::default()
        };
        let output = host
            .run_scoped("mount", Slot::ExtensionPage, inputs.clone(), &grants, &[])
            .wait()
            .unwrap()
            .unwrap();
        assert!(matches!(
            output.views[0].view,
            View::ReviewContributions { .. }
        ));
        let invalid = Inputs {
            scope: Scope::Tab {
                tab: crate::PageTab::Assets,
            },
            ..inputs
        };
        assert!(matches!(
            host.run_scoped("mount", Slot::ExtensionPage, invalid, &grants, &[])
                .wait()
                .unwrap(),
            Err(ExtError::InvalidOutput(_))
        ));
    }

    #[test]
    fn full_three_page_portfolio_runs_under_existing_sandbox_limits() {
        let manifest=Manifest::parse(r#"{"id":"portfolio","name":"Portfolio","version":"1","api":"2","slots":["extension-page"],"permissions":["read-portfolio"]}"#).unwrap();
        let event = Interaction::QueryResult {
            id: "portfolio".into(),
            query: crate::QueryKind::Portfolio,
            value: serde_json::to_value(crate::portfolio::tests::large_portfolio()).unwrap(),
        };
        let output=run(
            &manifest,
            "function handle({api,slot}) {const v=api.event.value;return {views:[{slot,view:{type:'text',text:[v.accounts.items.length,v.holdings.items.length,v.debts.items.length,Object.isFrozen(v.allocation)].join(':')}}]};}",
            Invocation{slot:Slot::ExtensionPage,event:Some(&event)},
            Inputs{today:"2026-12-06".into(),scope:Scope::Page,..Default::default()},
            &[Permission::ReadPortfolio],None,Limits::default(),
        ).unwrap();
        assert_eq!(
            output.views[0].view,
            View::Text {
                text: "16:16:16:true".into()
            }
        );
    }

    #[test]
    fn large_native_record_page_runs_under_existing_sandbox_limits() {
        let manifest = crate::record_query::tests::maximal_records_manifest();
        let result = crate::record_query::tests::large_indexed_records();
        let event = Interaction::QueryResult {
            id: "records".into(),
            query: crate::QueryKind::Records,
            value: serde_json::to_value(result).unwrap(),
        };
        let output=run(
            &manifest,
            "function handle({api,slot}) { const value=api.event.value; return {views:[{slot,view:{type:'text',text:[value.page.items.length,value.index.days.length,Object.isFrozen(value.page.items[0])].join(':')}}]};}",
            Invocation{slot:Slot::ExtensionPage,event:Some(&event)},
            Inputs{today:"2026-12-06".into(),scope:Scope::Page,..Default::default()},
            &[Permission::ReadRecords],None,Limits::default()
        ).unwrap();
        assert_eq!(
            output.views[0].view,
            View::Text {
                text: "16:16:true".into()
            }
        );
    }

    #[test]
    fn full_review_projection_runs_under_existing_sandbox_limits() {
        use serde_json::json;
        let manifest = crate::review::tests::manifest();
        let summary = crate::review::tests::large_summary();
        let event = Interaction::QueryResult {
            id: "review".into(),
            query: crate::QueryKind::ReviewSummary,
            value: serde_json::to_value(summary).unwrap(),
        };
        let output=run(
            &manifest,
            "function handle({api,slot}) {const value=api.event.value;return {views:[{slot,view:{type:'text',text:[value.notes.items.length,value.events.items.length,Object.isFrozen(value.notes.items[0])].join(':')}}]};}",
            Invocation{slot:Slot::ExtensionPage,event:Some(&event)},
            Inputs{today:"2026-12-31".into(),scope:Scope::Page,..Default::default()},
            &[Permission::ReadReview],None,Limits::default(),
        ).unwrap();
        assert_eq!(
            output.views[0].view,
            serde_json::from_value(json!({"type":"text","text":"31:24:true"})).unwrap()
        );
    }

    #[test]
    fn source_task_requests_and_synthetic_results_use_the_checked_view_runtime() {
        use serde_json::json;

        let host = Host::start(Limits::default());
        let package = crate::source_task::tests::package();
        let grants = [Permission::SourceTasks];
        let request = package.view_case(0);
        let result = package.view_case(1);

        assert!(
            host.check(package.clone())
                .wait()
                .unwrap()
                .unwrap()
                .previews()
                .contains(&result.expected)
        );
        host.activate(package.clone()).wait().unwrap().unwrap();
        for (_, sample) in package.view_contracts() {
            let output = host
                .run_interaction(
                    "source-test",
                    Slot::ExtensionPage,
                    sample.inputs.clone(),
                    &grants,
                    &[],
                    sample.event.clone().unwrap(),
                )
                .wait()
                .unwrap()
                .unwrap();
            assert_eq!(output, sample.expected);
        }
        let run_direct = |event: Option<&Interaction>, inputs: Inputs, grants: &[Permission]| {
            run(
                &package.manifest,
                &package.script,
                Invocation {
                    slot: Slot::ExtensionPage,
                    event,
                },
                inputs,
                grants,
                None,
                Limits::default(),
            )
        };
        let mut automatic = request.inputs.clone();
        automatic.state.insert("automatic".into(), json!(true));
        assert!(matches!(
            run_direct(None, automatic, &grants),
            Err(ExtError::InvalidOutput(_))
        ));
        assert!(matches!(
            run_direct(request.event.as_ref(), request.inputs.clone(), &[]),
            Err(ExtError::InvalidOutput(_))
        ));
        assert!(matches!(
            run_direct(result.event.as_ref(), result.inputs.clone(), &[]),
            Err(ExtError::InvalidInput(_))
        ));
        for (query, invalid_input) in [("again", false), ("write", false), ("", true)] {
            let event = Interaction::SourceResult {
                id: "lookup".into(),
                task: "search".into(),
                value: crate::SourceResult {
                    query: query.into(),
                    results: vec![],
                    truncated: false,
                },
            };
            let err = run_direct(Some(&event), result.inputs.clone(), &grants).unwrap_err();
            if invalid_input {
                assert!(matches!(err, ExtError::InvalidInput(_)));
            } else {
                assert!(matches!(err, ExtError::InvalidOutput(_)));
            }
        }
    }

    #[test]
    fn file_task_requests_and_synthetic_results_use_the_checked_view_runtime() {
        use serde_json::json;

        let host = Host::start(Limits::default());
        let package = crate::file_task::tests::package();
        let grants = [Permission::FileTasks];
        let request = package.view_case(0);
        let result = package.view_case(1);

        assert!(
            host.check(package.clone())
                .wait()
                .unwrap()
                .unwrap()
                .previews()
                .contains(&result.expected)
        );
        host.activate(package.clone()).wait().unwrap().unwrap();
        for (_, sample) in package.view_contracts() {
            let output = host
                .run_interaction(
                    "file-test",
                    Slot::ExtensionPage,
                    sample.inputs.clone(),
                    &grants,
                    &[],
                    sample.event.clone().unwrap(),
                )
                .wait()
                .unwrap()
                .unwrap();
            assert_eq!(output, sample.expected);
        }
        let run_direct = |event: Option<&Interaction>, inputs: Inputs, grants: &[Permission]| {
            run(
                &package.manifest,
                &package.script,
                Invocation {
                    slot: Slot::ExtensionPage,
                    event,
                },
                inputs,
                grants,
                None,
                Limits::default(),
            )
        };
        let mut automatic = request.inputs.clone();
        automatic.state.insert("automatic".into(), json!(true));
        assert!(matches!(
            run_direct(None, automatic, &grants),
            Err(ExtError::InvalidOutput(_))
        ));
        assert!(matches!(
            run_direct(request.event.as_ref(), request.inputs.clone(), &[]),
            Err(ExtError::InvalidOutput(_))
        ));
        assert!(matches!(
            run_direct(result.event.as_ref(), result.inputs.clone(), &[]),
            Err(ExtError::InvalidInput(_))
        ));
        for (name, text, invalid_input) in [
            ("a.csv", "again", false),
            ("a.csv", "write", false),
            ("/a.csv", "ok", true),
        ] {
            let event = Interaction::FileResult {
                id: "read".into(),
                task: "inspect".into(),
                file: crate::TextFile {
                    name: name.into(),
                    text: text.into(),
                },
            };
            let err = run_direct(Some(&event), result.inputs.clone(), &grants).unwrap_err();
            if invalid_input {
                assert!(matches!(err, ExtError::InvalidInput(_)));
            } else {
                assert!(matches!(err, ExtError::InvalidOutput(_)));
            }
        }
    }

    #[test]
    fn model_task_requests_and_synthetic_results_use_the_checked_view_runtime() {
        use serde_json::json;

        let host = Host::start(Limits::default());
        let package = crate::model_task::tests::package();
        let grants = [Permission::ModelTasks];
        let request = package.view_case(0);
        let result = package.view_case(1);

        let checked = host.check(package.clone()).wait().unwrap().unwrap();
        assert!(checked.previews().contains(&request.expected));
        assert!(checked.previews().contains(&result.expected));
        host.activate(package.clone()).wait().unwrap().unwrap();

        let run_sample = |sample: &crate::ViewCase| {
            host.run_interaction(
                "model-test",
                Slot::ExtensionPage,
                sample.inputs.clone(),
                &grants,
                &[],
                sample.event.clone().unwrap(),
            )
            .wait()
            .unwrap()
            .unwrap()
        };
        assert_eq!(run_sample(request), request.expected);
        assert_eq!(run_sample(result), result.expected);

        let run_direct = |event: Option<&Interaction>, inputs: Inputs, grants: &[Permission]| {
            run(
                &package.manifest,
                &package.script,
                Invocation {
                    slot: Slot::ExtensionPage,
                    event,
                },
                inputs,
                grants,
                None,
                Limits::default(),
            )
        };
        let mut automatic = request.inputs.clone();
        automatic.state.insert("automatic".into(), json!(true));
        assert!(matches!(
            run_direct(None, automatic, &grants),
            Err(ExtError::InvalidOutput(_))
        ));
        assert!(matches!(
            run_direct(request.event.as_ref(), request.inputs.clone(), &[]),
            Err(ExtError::InvalidOutput(_))
        ));
        assert!(matches!(
            run_direct(result.event.as_ref(), result.inputs.clone(), &[]),
            Err(ExtError::InvalidInput(_))
        ));
        for (summary, error_input) in [
            (json!("again"), false),
            (json!("write"), false),
            (json!(42), true),
        ] {
            let event = Interaction::ModelResult {
                id: "review".into(),
                task: "summarize".into(),
                value: json!({"summary":summary}).as_object().unwrap().clone(),
            };
            let err = run_direct(Some(&event), result.inputs.clone(), &grants).unwrap_err();
            if error_input {
                assert!(matches!(err, ExtError::InvalidInput(_)));
            } else {
                assert!(matches!(err, ExtError::InvalidOutput(_)));
            }
        }
    }

    #[test]
    fn feature_routes_and_transient_state_are_checked_on_each_invocation() {
        use crate::{Command, Effect, QueryKind, RouteParam, View};
        use serde_json::json;

        let source = json!({
            "format":1,"manifest":{
                "id":"feature-test","name":"Features","version":"1","api":"2",
                "slots":["today-cards","extension-page"],
                "permissions":["read-finance","assistant-tools"],
                "inputs":{"transactions_days":7},
                "tools":[{"id":"state","label":"State isolation","description":"State must not leak"}],
                "routes":[{"id":"detail","title":"Detail","params":{"day":"day"}}]
            },
            "script":r#"
                function handle(request) {
                    const api = request.api;
                    if (request.type === 'assistant-tool')
                        return {text:'state exposed: '+('state' in api)};
                    const event = api.event;
                    if (event?.type === 'action' && event.id === 'open') {
                        return {effect:{type:'command',command:{type:'open-page',route:'detail',params:{day:event.payload.day}}}};
                    }
                    if (event?.type === 'action' && event.id === 'refresh') {
                        return {state:{count:(api.state.count||0)+1},effect:{type:'query',id:'period',query:{type:'spending',from:api.today,to:api.today}}};
                    }
                    if (request.slot === 'today-cards') return {views:[{slot:request.slot,view:{type:'text',text:'today:'+Object.keys(api.state).length}}]};
                    if (api.scope.type === 'feature')
                        return {views:[{slot:request.slot,view:{type:'text',text:api.scope.route+':'+api.scope.params.day+':'+(api.state.count||0)+':'+Object.isFrozen(api.scope.params)+':'+Object.isFrozen(api.state)}}]};
                    return {views:[{slot:request.slot,view:{type:'text',text:'root:'+ (api.state.count||0)}}]};
                }"#,
            "contracts":[
                {"id":"host-view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"feature","route":"detail","params":{"day":"2026-12-06"}},"state":{"count":4},"storage":{"count":99}},
                    "expected":{"views":[{"slot":"extension-page","view":{"type":"text","text":"detail:2026-12-06:4:true:true"}}]}}},
                {"id":"host-view-2","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"state":{"count":1},"storage":{}},
                    "event":{"type":"action","id":"refresh"},
                    "expected":{"state":{"count":2},"effect":{"type":"query","id":"period","query":{"type":"spending","from":"2026-12-06","to":"2026-12-06"}}}}},
                {"id":"host-view-3","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"storage":{}},
                    "event":{"type":"action","id":"open","payload":{"day":"2026-12-06"}},
                    "expected":{"effect":{"type":"command","command":{"type":"open-page","route":"detail","params":{"day":"2026-12-06"}}}}}},
                {"id":"host-tool-4","type":"tool","case":{"tool_id":"state","inputs":{"today":"2026-12-06","storage":{}},"expected":{"text":"state exposed: false"}}}
            ]
        });
        let package = Package::parse(source.to_string().as_bytes()).unwrap();
        let host = Host::start(Limits::default());
        let grants = package.manifest.permissions.clone();
        let checked = host.check(package.clone()).wait().unwrap().unwrap();
        // A Feature sample must not accidentally replace the root page's
        // default render check in the install preview.
        assert!(checked.previews().iter().any(|output| {
            output
                .views
                .iter()
                .any(|view| matches!(&view.view, View::Text { text } if text == "root:0"))
        }));
        host.activate(package).wait().unwrap().unwrap();
        let make_inputs = |scope| Inputs {
            today: "2026-12-06".into(),
            scope,
            ..Default::default()
        };
        let mut inputs = make_inputs(Scope::Page);
        inputs.state.insert("count".into(), json!(1));
        let action = |id: &str, payload| Interaction::Action {
            id: id.into(),
            payload,
        };
        let refresh = host
            .run_interaction(
                "feature-test",
                Slot::ExtensionPage,
                inputs.clone(),
                &grants,
                &[],
                action("refresh", None),
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(refresh.storage.is_none());
        assert_eq!(
            refresh.state.as_ref().unwrap().get("count"),
            Some(&json!(2))
        );
        inputs.state = refresh.state.unwrap();
        let response = Interaction::QueryResult {
            id: "period".into(),
            query: QueryKind::Spending,
            value: json!({"total_minor":"20"}),
        };
        let rendered = host
            .run_interaction(
                "feature-test",
                Slot::ExtensionPage,
                inputs.clone(),
                &grants,
                &[],
                response,
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(matches!(&rendered.views[0].view,View::Text{text} if text=="root:2"));
        let opened = host
            .run_interaction(
                "feature-test",
                Slot::ExtensionPage,
                inputs,
                &grants,
                &[],
                action("open", Some(json!({"day":"2026-12-06"}))),
            )
            .wait()
            .unwrap()
            .unwrap();
        let Some(Effect::Command {
            command: Command::OpenPage { route, params },
        }) = opened.effect
        else {
            panic!("expected own route command")
        };
        assert_eq!(route, "detail");
        let feature = make_inputs(Scope::Feature {
            route: route.clone(),
            params: params.clone(),
        });
        let rendered = host
            .run("feature-test", Slot::ExtensionPage, feature, &grants)
            .wait()
            .unwrap()
            .unwrap();
        // A new route starts from the supplied state (empty here); no state
        // from the previous mount lives in QuickJS or in the storage map.
        assert!(
            matches!(&rendered.views[0].view,View::Text{text} if text=="detail:2026-12-06:0:true:true")
        );
        let bad = make_inputs(Scope::Feature {
            route,
            params: [("day".into(), RouteParam::Boolean(true))].into(),
        });
        assert!(
            host.run("feature-test", Slot::ExtensionPage, bad, &grants)
                .wait()
                .unwrap()
                .is_err()
        );

        let mut today = make_inputs(Scope::Today);
        today.state.insert("count".into(), json!(1));
        assert!(matches!(
            host.run("feature-test", Slot::TodayCards, today.clone(), &grants)
                .wait()
                .unwrap(),
            Err(ExtError::InvalidInput(_))
        ));
        assert!(matches!(
            host.call_tool("feature-test", "state", today.clone(), &grants, &[])
                .wait()
                .unwrap(),
            Err(ExtError::InvalidInput(_))
        ));
        today.state.clear();
        let rendered = host
            .run("feature-test", Slot::TodayCards, today.clone(), &grants)
            .wait()
            .unwrap()
            .unwrap();
        assert!(matches!(&rendered.views[0].view,View::Text{text} if text=="today:0"));
        let tool = host
            .call_tool("feature-test", "state", today, &grants, &[])
            .wait()
            .unwrap()
            .unwrap();
        assert_eq!(tool.text, "state exposed: false");

        for (path, params) in [
            ("foreign", json!({"day":"2026-12-06"})),
            ("detail", json!({"day":false})),
        ] {
            let mut malformed = source.clone();
            malformed["contracts"][0]["case"]["inputs"]["scope"]["route"] = json!(path);
            malformed["contracts"][0]["case"]["inputs"]["scope"]["params"] = params;
            assert!(Package::parse(malformed.to_string().as_bytes()).is_err());
        }
    }

    #[test]
    fn foreground_observers_receive_only_checked_metadata_and_never_write_directly() {
        use crate::{ConfirmedRecordKind, ForegroundEventPayload, ForegroundPage};
        use serde_json::json;
        let occurrence = ForegroundEvent {
            id: "0123456789abcdef0123456789abcdef".into(),
            day: "2026-12-06".into(),
            payload: ForegroundEventPayload::RecordConfirmed {
                kinds: vec![ConfirmedRecordKind::Meal],
                count: 1,
            },
        };
        let bundle = json!({
            "format":1,"manifest":{"id":"observer","name":"Observer","version":"1","api":"2","slots":[],
                "permissions":["observe-events"],"subscriptions":["record-confirmed"],
                "private_data":{"version":1,"tables":[{"name":"journal","fields":[{"name":"count","type":"integer"}],"indexes":[]}]}},
            "script":r#"
                function handle(request) {
                    if (Object.keys(request).sort().join(',') !== 'event,type' ||
                        request.type !== 'foreground-event' ||
                        !Object.isFrozen(request.event) ||
                        !Object.isFrozen(request.event.payload) ||
                        !Object.isFrozen(request.event.payload.kinds)) throw new Error('bad envelope');
                    if (request.event.day === '2026-12-07') return {storage:{secret:true}};
                    return {suggestions:[{key:'activity',title:'Record confirmed',subtitle:String(request.event.payload.count),
                        operations:[{type:'insert',table:'journal',row:{id:request.event.id,values:{count:request.event.payload.count}}}]}]};
                }"#,
            "contracts":[
                {"id":"host-event-1","type":"event","case":{"event":occurrence,"expected":{"suggestions":[{"key":"activity",
                    "title":"Record confirmed","subtitle":"1","operations":[{"type":"insert","table":"journal",
                    "row":{"id":occurrence.id,"values":{"count":1}}}]}]}}}
            ]
        });
        let package = Package::parse(bundle.to_string().as_bytes()).unwrap();
        let host = Host::start(Limits::default());
        let checked = host.check(package.clone()).wait().unwrap().unwrap();
        assert!(checked.previews().is_empty());
        let mut mismatch = package.clone();
        let crate::Contract::Event { case, .. } = &mut mismatch.contracts[0] else {
            panic!("event contract")
        };
        case.expected.suggestions[0].title = "Wrong".into();
        assert!(matches!(
            host.check(mismatch).wait().unwrap(),
            Err(ExtError::InvalidOutput(message)) if message.contains("contract host-event-1:")
        ));
        host.activate(package.clone()).wait().unwrap().unwrap();
        let granted = [Permission::ObserveEvents];
        for _ in 0..4 {
            assert_eq!(
                host.run_foreground_event("observer", occurrence.clone(), &[])
                    .wait()
                    .unwrap(),
                Err(ExtError::CapabilityUnavailable)
            );
        }
        let mut undeclared = occurrence.clone();
        undeclared.payload = ForegroundEventPayload::PageOpened {
            page: ForegroundPage::Today,
        };
        assert_eq!(
            host.run_foreground_event("observer", undeclared, &granted)
                .wait()
                .unwrap(),
            Err(ExtError::CapabilityUnavailable)
        );
        let mut malformed = occurrence.clone();
        malformed.id = "bad".into();
        assert!(matches!(
            host.run_foreground_event("observer", malformed, &granted)
                .wait()
                .unwrap(),
            Err(ExtError::InvalidInput(_))
        ));
        let accepted = host
            .run_foreground_event("observer", occurrence.clone(), &granted)
            .wait()
            .unwrap()
            .unwrap();
        assert_eq!(
            accepted,
            package.event_contracts().next().unwrap().1.expected
        );
        // An event only returns the proposed operation; its private namespace
        // is not an input or an executable write and is not touched by Host.
        let db =
            crate::PrivateDatabase::new(package.manifest.private_data.clone().unwrap()).unwrap();
        assert!(db.tables["journal"].is_empty());
        let mut bad = occurrence.clone();
        bad.day = "2026-12-07".into();
        for _ in 0..2 {
            assert!(matches!(
                host.run_foreground_event("observer", bad.clone(), &granted)
                    .wait()
                    .unwrap(),
                Err(ExtError::InvalidOutput(_))
            ));
        }
        assert_eq!(
            host.run_foreground_event("observer", bad, &granted)
                .wait()
                .unwrap(),
            Err(ExtError::Disabled)
        );
        assert_eq!(
            host.run_foreground_event("observer", occurrence, &granted)
                .wait()
                .unwrap(),
            Err(ExtError::Disabled)
        );
    }

    #[test]
    fn service_only_dependencies_execute_exact_approved_contract_in_provider_sandbox() {
        use serde_json::json;
        let spec = json!({"id":"calculate","version":"1.0.0","label":"Calculate",
            "input":[{"name":"n","type":"integer"}],"output":[{"name":"value","type":"integer"}]});
        let provider_bundle = json!({
            "format":1,"manifest":{"id":"provider","name":"Provider","version":"1","api":"2","slots":[],
                "permissions":["publish-services"],"services":[spec]},
            "script":r#"
                function handle(request) {
                    if (request.type !== 'service' || Object.keys(request).sort().join(',') !== 'id,input,source,type,version'
                        || request.source !== null || !Object.isFrozen(request.input) || request.id !== 'calculate'
                        || request.version !== '1.0.0') throw new Error('wrong service envelope');
                    if (request.input.n === -1) return {value:0,effect:{type:'command'}};
                    return {value:request.input.n+1};
                }"#,
            "contracts":[
                {"id":"host-service-1","type":"service","case":{"id":"calculate","version":"1.0.0","input":{"n":3},"expected":{"value":4}}}
            ]
        });
        let reader_bundle = json!({
            "format":1,"manifest":{"id":"reader","name":"Reader","version":"1","api":"2","slots":["extension-page"],
                "dependencies":[{"provider":"provider","services":[spec]}]},
            "script":r#"
                function handle(request) {
                    if (request.api.event?.type === 'query-result') {
                        return {views:[{slot:request.slot,view:{type:'text',text:String(request.api.event.value.value.value)}}]};
                    }
                    return {effect:{type:'query',id:'service',query:{type:'service-call',provider:'provider',
                        service:'calculate',version:'1.0.0',input:{n:3}}}};
                }"#,
            "contracts":[
                {"id":"host-view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"storage":{}},
                    "expected":{"effect":{"type":"query","id":"service","query":{"type":"service-call",
                    "provider":"provider","service":"calculate","version":"1.0.0","input":{"n":3}}}}}}
            ]
        });
        let provider = Package::parse(provider_bundle.to_string().as_bytes()).unwrap();
        let reader = Package::parse(reader_bundle.to_string().as_bytes()).unwrap();
        let host = Host::start(Limits::default());
        let call: ServiceCall =
            serde_json::from_value(json!({"provider":"provider","service":"calculate",
            "version":"1.0.0","input":{"n":3}}))
            .unwrap();
        let grants = [Permission::PublishServices];
        let shared = ["provider".to_owned()];
        let run = |call: ServiceCall,
                   source: Option<ServiceSourceData>,
                   provider_grants: &[Permission],
                   shared_grants: &[String]| {
            host.run_service(
                "reader",
                call,
                Scope::Page,
                source,
                provider_grants,
                shared_grants,
            )
            .wait()
            .unwrap()
        };
        host.activate(reader).wait().unwrap().unwrap();
        assert_eq!(
            run(call.clone(), None, &grants, &shared),
            Err(ExtError::DependencyUnavailable)
        );
        let mut mismatch = provider.clone();
        let crate::Contract::Service { case, .. } = &mut mismatch.contracts[0] else {
            panic!("service contract")
        };
        case.expected.insert("value".into(), json!(10));
        assert!(matches!(
            host.check(mismatch).wait().unwrap(),
            Err(ExtError::InvalidOutput(message)) if message.contains("contract host-service-1:")
        ));
        host.activate(provider.clone()).wait().unwrap().unwrap();
        for _ in 0..4 {
            assert_eq!(
                run(call.clone(), None, &grants, &[]),
                Err(ExtError::DependencyUnavailable)
            );
            assert_eq!(
                run(call.clone(), None, &[], &shared),
                Err(ExtError::CapabilityUnavailable)
            );
        }
        let mut wrong = call.clone();
        wrong.version = "1.0.1".into();
        assert!(matches!(
            run(wrong, None, &grants, &shared),
            Err(ExtError::InvalidInput(_))
        ));
        assert!(matches!(
            run(
                call.clone(),
                Some(ServiceSourceData {
                    total: 0,
                    items: vec![]
                }),
                &grants,
                &shared
            ),
            Err(ExtError::InvalidInput(_))
        ));
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Page,
            shared: vec![crate::SharedInput {
                provider: "provider".into(),
                version: "1".into(),
                facts: vec![],
                records: vec![],
            }],
            ..Default::default()
        };
        let view = host
            .run_scoped("reader", Slot::ExtensionPage, inputs.clone(), &[], &shared)
            .wait()
            .unwrap()
            .unwrap();
        assert!(matches!(
            view.effect,
            Some(crate::Effect::Query {
                query: crate::Query::ServiceCall { .. },
                ..
            })
        ));
        let result = run(call.clone(), None, &grants, &shared).unwrap();
        assert_eq!(result.provider, call.provider);
        assert_eq!(result.service, call.service);
        assert_eq!(result.version, call.version);
        assert_eq!(result.input, call.input);
        assert_eq!(result.value.get("value"), Some(&json!(4)));
        let event = Interaction::QueryResult {
            id: "service".into(),
            query: crate::QueryKind::ServiceCall,
            value: serde_json::to_value(&result).unwrap(),
        };
        let rendered = host
            .run_interaction(
                "reader",
                Slot::ExtensionPage,
                inputs.clone(),
                &[],
                &shared,
                event,
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(matches!(&rendered.views[0].view,View::Text{text} if text=="4"));

        // An installed provider revision changing any contract field no
        // longer satisfies the old exact reader pair, even with same ID/version.
        let mut changed = provider.clone();
        changed.manifest.services[0].label = "Different".into();
        host.activate(changed).wait().unwrap().unwrap();
        assert_eq!(
            run(call.clone(), None, &grants, &shared),
            Err(ExtError::DependencyUnavailable)
        );
        assert_eq!(
            host.run_scoped("reader", Slot::ExtensionPage, inputs.clone(), &[], &shared)
                .wait()
                .unwrap(),
            Err(ExtError::DependencyUnavailable)
        );
        host.activate(provider).wait().unwrap().unwrap();
        let mut malformed = call.clone();
        malformed.input.insert("n".into(), json!(-1));
        for _ in 0..2 {
            assert!(matches!(
                run(malformed.clone(), None, &grants, &shared),
                Err(ExtError::InvalidOutput(_))
            ));
        }
        assert_eq!(
            run(malformed, None, &grants, &shared),
            Err(ExtError::Disabled)
        );
        assert_eq!(run(call, None, &grants, &shared), Err(ExtError::Disabled));
    }

    fn interactive_package() -> Package {
        Package::parse(
            br#"{
              "format":1,"manifest":{
                "id":"interaction-test","name":"Interactive","version":"1","api":"2",
                "slots":["extension-page"],"page_tab":"review",
                "permissions":["read-finance","propose-records"],"draft_kinds":["budget"],
                "inputs":{"transactions_days":7}
              },
              "script":"function handle({api}) { if (api.event?.type==='action' && Object.isFrozen(api.event.payload)) return {effect:{type:'command',command:{type:'propose-records',records:[{kind:'budget',day:api.today,budget:{monthly:api.event.payload.monthly}}]}}}; if (api.event?.type==='query-result') return {views:[{slot:'extension-page',view:{type:'stack',children:[{type:'text',text:api.version+':'+api.event.value.total_minor+':'+Object.isFrozen(api.event.value)},{type:'button',label:'Set budget',action:'set-budget',payload:{monthly:'123.45'}}]}}]}; return api.can('read-finance')?{effect:{type:'query',id:'period',query:{type:'spending',from:api.today,to:api.today}}}:{}; }",
              "contracts":[
                  {"id":"host-view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"tab","tab":"review"},"storage":{}},
                      "expected":{"effect":{"type":"query","id":"period","query":{"type":"spending","from":"2026-12-06","to":"2026-12-06"}}}}},
                  {"id":"host-view-2","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"storage":{}},
                      "event":{"type":"query-result","id":"period","query":"spending","value":{"total_minor":"799"}},
                      "expected":{"views":[{"slot":"extension-page","view":{"type":"stack","children":[{"type":"text","text":"2:799:true"},{"type":"button","label":"Set budget","action":"set-budget","payload":{"monthly":"123.45"}}]}}]}}},
                  {"id":"host-view-3","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"storage":{}},
                      "event":{"type":"action","id":"set-budget","payload":{"monthly":"123.45"}},
                      "expected":{"effect":{"type":"command","command":{"type":"propose-records","records":[{"kind":"budget","day":"2026-12-06","budget":{"monthly":"123.45"}}]}}}}}
              ]
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn interactive_extension_checks_samples_and_runs_current_events() {
        use crate::{Command, Effect, PageTab, Query, QueryKind};

        let host = Host::start(Limits::default());
        let package = interactive_package();
        let mut wrong = package.clone();
        wrong.view_case_mut(2).expected.effect = Some(Effect::Command {
            command: Command::ProposeRecords {
                records: vec![
                    serde_json::json!({"kind":"budget","day":"2026-12-06","budget":{"monthly":"1"}}),
                ],
            },
        });
        assert!(matches!(
            host.check(wrong).wait().unwrap(),
            Err(ExtError::InvalidOutput(message)) if message.contains("contract host-view-3:")
        ));
        let grants = package.manifest.permissions.clone();
        host.activate(package).wait().unwrap().unwrap();
        let inputs = Inputs {
            today: "2026-12-06".into(),
            scope: Scope::Tab {
                tab: PageTab::Review,
            },
            ..Default::default()
        };
        let render = host
            .run_scoped(
                "interaction-test",
                Slot::ExtensionPage,
                inputs.clone(),
                &grants,
                &[],
            )
            .wait()
            .unwrap()
            .unwrap();
        assert_eq!(
            render.effect,
            Some(Effect::Query {
                id: "period".into(),
                query: Query::Spending {
                    from: inputs.today.clone(),
                    to: inputs.today.clone()
                },
            })
        );
        let query_result = Interaction::QueryResult {
            id: "period".into(),
            query: QueryKind::Spending,
            value: serde_json::json!({"total_minor":"799"}),
        };
        // A response is never delivered after the required finance grant goes away.
        let no_finance = host
            .run_interaction(
                "interaction-test",
                Slot::ExtensionPage,
                inputs.clone(),
                &[Permission::ProposeRecords],
                &[],
                query_result.clone(),
            )
            .wait()
            .unwrap();
        assert!(matches!(no_finance, Err(ExtError::InvalidInput(_))));
        let received = host
            .run_interaction(
                "interaction-test",
                Slot::ExtensionPage,
                inputs.clone(),
                &grants,
                &[],
                query_result,
            )
            .wait()
            .unwrap()
            .unwrap();
        assert_eq!(received.views[0].view.button_actions(), vec!["set-budget"]);
        let View::Stack { children } = &received.views[0].view else {
            panic!("expected stack")
        };
        assert!(matches!(&children[0], View::Text { text } if text == "2:799:true"));
        let action = Interaction::Action {
            id: "set-budget".into(),
            payload: received.views[0]
                .view
                .button_payload("set-budget")
                .unwrap()
                .cloned(),
        };
        let denied = host
            .run_interaction(
                "interaction-test",
                Slot::ExtensionPage,
                inputs.clone(),
                &[Permission::ReadFinance],
                &[],
                action.clone(),
            )
            .wait()
            .unwrap();
        assert!(matches!(denied, Err(ExtError::InvalidOutput(_))));
        let proposed = host
            .run_interaction(
                "interaction-test",
                Slot::ExtensionPage,
                inputs.clone(),
                &grants,
                &[],
                action,
            )
            .wait()
            .unwrap()
            .unwrap();
        assert_eq!(
            proposed.effect,
            Some(Effect::Command {
                command: Command::ProposeRecords {
                    records: vec![
                        serde_json::json!({"kind":"budget","day":"2026-12-06","budget":{"monthly":"123.45"}})
                    ],
                },
            })
        );
        let mut wrong_tab = inputs;
        wrong_tab.scope = Scope::Tab {
            tab: PageTab::Assets,
        };
        assert!(
            host.run_scoped(
                "interaction-test",
                Slot::ExtensionPage,
                wrong_tab,
                &grants,
                &[]
            )
            .wait()
            .unwrap()
            .is_err()
        );
    }

    fn subscriptions() -> Package {
        Package::parse(crate::examples::SUBSCRIPTIONS).unwrap()
    }

    fn charges() -> Vec<Txn> {
        let t = |day: &str, payee: &str, minor: i64| Txn {
            day: day.into(),
            payee: payee.into(),
            minor,
            account: None,
            id: None,
        };
        vec![
            t("2026-10-01", "健身房月卡", -19900),
            t("2026-10-31", "健身房月卡", -19900),
            t("2026-11-30", "健身房月卡", -19900),
            t("2026-10-08", "Apple Music", -1100),
            t("2026-11-07", "Apple Music", -1100),
            t("2026-10-15", "iCloud+ 200GB", -2100),
            t("2026-11-14", "iCloud+ 200GB", -2100),
            t("2026-10-20", "网易云音乐", -1500),
            t("2026-11-19", "网易云音乐", -1500),
            t("2026-11-03", "盒马鲜生", -15630),
            t("2026-11-21", "盒马鲜生", -8820),
            t("2026-12-02", "电影票", -7800),
        ]
    }
    fn inputs(transactions: Option<Vec<Txn>>) -> Inputs {
        Inputs {
            today: "2026-12-05".into(),
            scope: Scope::Today,
            transactions,
            events: None,
            holding: None,
            health: None,
            record: None,
            shared: Vec::new(),
            storage: Default::default(),
            state: Default::default(),
        }
    }
    const GRANTED: &[Permission] = &[Permission::ReadFinance, Permission::PublishFacts];

    fn package(script: &str) -> Package {
        let mut package = subscriptions();
        package.manifest.slots = vec![Slot::TodayCards];
        package.manifest.import_committed = false;
        package
            .manifest
            .permissions
            .retain(|p| *p != Permission::ImportHook);
        package.script = script.into();
        package.contracts.clear();
        package
    }

    #[test]
    fn the_subscription_tracker_runs_end_to_end() {
        let host = Host::start(Limits::default());
        host.activate(subscriptions()).wait().unwrap().unwrap();
        let out = host
            .run("subs", Slot::TodayCards, inputs(Some(charges())), GRANTED)
            .wait()
            .unwrap()
            .unwrap();
        assert_eq!(out.facts.len(), 1);
        assert_eq!(
            (out.facts[0].id.as_str(), out.facts[0].value),
            ("monthly", 24600)
        );
        let View::Card { title, children } = &out.views[0].view else {
            panic!("a card")
        };
        assert_eq!(
            (out.views[0].slot, title.as_str()),
            (Slot::TodayCards, "订阅")
        );
        assert!(matches!(&children[0], View::Metric { value, .. } if value == "¥246.00"));
        let no_publication = host
            .run(
                "subs",
                Slot::TodayCards,
                inputs(Some(charges())),
                &[Permission::ReadFinance],
            )
            .wait()
            .unwrap()
            .unwrap();
        assert_eq!(
            no_publication.views, out.views,
            "revoking publication keeps the private card"
        );
        assert!(no_publication.facts.is_empty());
    }

    #[test]
    fn without_read_finance_the_snapshot_has_no_transactions_and_nothing_is_shown() {
        let host = Host::start(Limits::default());
        host.activate(subscriptions()).wait().unwrap().unwrap();
        let out = host
            .run(
                "subs",
                Slot::TodayCards,
                inputs(Some(charges())),
                &[Permission::PublishFacts],
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(
            out.views.is_empty() && out.facts.is_empty(),
            "the script degrades instead of failing"
        );
    }

    #[test]
    fn facts_without_the_grant_and_views_for_undeclared_slots_are_refused() {
        let host = Host::start(Limits::default());
        host.activate(package(
            r#"function handle() {
            return { facts: [{ id:"monthly",label:"total",value:100 }] };
        }"#,
        ))
        .wait()
        .unwrap()
        .unwrap();
        let r = host
            .run(
                "subs",
                Slot::TodayCards,
                inputs(Some(charges())),
                &[Permission::ReadFinance],
            )
            .wait()
            .unwrap();
        assert!(matches!(r, Err(ExtError::InvalidOutput(m)) if m.contains("publish-facts")));
    }

    #[test]
    fn executable_package_requires_handle_without_legacy_fallback() {
        let host = Host::start(Limits::default());
        assert_eq!(
            host.check(package("function today() { return {}; }"))
                .wait()
                .unwrap()
                .unwrap_err(),
            ExtError::Script("missing entry: handle".into())
        );
    }

    #[test]
    fn contract_checks_never_install_and_a_mismatch_fails() {
        let host = Host::start(Limits::default());
        let mut package = subscriptions();
        assert!(host.check(package.clone()).wait().unwrap().is_ok());
        assert_eq!(
            host.run("subs", Slot::TodayCards, inputs(None), GRANTED)
                .wait()
                .unwrap(),
            Err(ExtError::NotInstalled)
        );
        package.push_view_case(crate::ViewCase {
            event: None,
            slot: Slot::TodayCards,
            inputs: inputs(Some(charges())),
            expected: Outputs::default(),
        });
        assert!(host.check(package).wait().unwrap().is_err());
    }

    #[test]
    fn staged_revision_only_replaces_the_runtime_after_commit() {
        let host = Host::start(Limits::default());
        let old = package(
            r#"function handle() { return {views:[{slot:"today-cards",view:{type:"text",text:"old"}}]}; }"#,
        );
        host.activate(old).wait().unwrap().unwrap();
        let mut new = package(
            r#"function handle() { return {views:[{slot:"today-cards",view:{type:"text",text:"new"}}]}; }"#,
        );
        new.manifest.version = "2.0.0".into();
        let checked = host.check(new).wait().unwrap().unwrap();
        let read = || {
            host.run("subs", Slot::TodayCards, inputs(None), GRANTED)
                .wait()
                .unwrap()
                .unwrap()
        };
        drop(host.stage(checked.clone()).unwrap());
        assert!(matches!(&read().views[0].view, View::Text { text } if text=="old"));
        host.stage(checked)
            .unwrap()
            .commit()
            .wait()
            .unwrap()
            .unwrap();
        assert!(matches!(&read().views[0].view, View::Text { text } if text=="new"));
    }

    #[test]
    fn record_kind_scripts_see_only_their_own_valid_records() {
        use crate::{EventInput, EventValue};
        let host = Host::start(Limits::default());
        let manifest = Manifest::parse(r#"{"id":"coffee","name":"Coffee","version":"1","api":"2","slots":["today-cards"],"permissions":["write-events"],"record_kinds":[{"id":"cup","name":"Cup","value":{"type":"quantity","unit":"cups","step":1}}],"inputs":{"events_days":7}}"#).unwrap();
        let script = r#"function handle({api}) { return { views:[{slot:"today-cards", view:{type:"metric", value:String(api.query.events().length)}}] }; }"#;
        host.activate(Package {
            manifest: manifest.clone(),
            script: script.into(),
            format: crate::PACKAGE_FORMAT,
            contracts: vec![],
        })
        .wait()
        .unwrap()
        .unwrap();
        let row = |extension: &str, value| EventInput {
            extension_id: extension.into(),
            kind_id: "cup".into(),
            day: "2026-12-05".into(),
            at_ms: 1,
            value,
        };
        let result = host
            .run(
                "coffee",
                Slot::TodayCards,
                Inputs {
                    today: "2026-12-05".into(),
                    events: Some(vec![
                        row("coffee", EventValue::Quantity(1)),
                        row("other", EventValue::Quantity(2)),
                        row("coffee", EventValue::Scale(3)),
                    ]),
                    ..Inputs::default()
                },
                &[],
            )
            .wait()
            .unwrap()
            .unwrap();
        assert!(matches!(&result.views[0].view, View::Metric { value, .. } if value == "1"));
        // Output vocabulary has no event-write handle; only the owner action
        // in the app can create one.
        let invalid = Package {
            manifest,
            script: "function handle() { return {events:[]}; }".into(),
            format: crate::PACKAGE_FORMAT,
            contracts: vec![],
        };
        assert!(host.check(invalid).wait().unwrap().is_err());
    }

    #[test]
    fn owner_kind_inputs_are_own_only_and_require_manifest_support() {
        use crate::EventInput;
        let host = Host::start(Limits::default());
        let mut manifest = Manifest::parse(r#"{"id":"coffee","name":"Coffee","version":"1","api":"2","slots":["today-cards"],"permissions":["write-events"],"owner_defined_kinds":true,"record_kinds":[{"id":"cup","name":"Cup","value":{"type":"occurrence"}}],"inputs":{"events_days":7}}"#).unwrap();
        let script = r#"function handle({api}) { return { views:[{slot:"today-cards", view:{type:"metric", value:String(api.query.events().length)}}] }; }"#;
        let row = |ext: &str, value| EventInput {
            extension_id: ext.into(),
            kind_id: format!("owner-{}", "a".repeat(24)),
            day: "2026-12-05".into(),
            at_ms: 1,
            value,
        };
        for (supported, expected) in [(true, "1"), (false, "0")] {
            manifest.owner_defined_kinds = supported;
            host.activate(Package {
                manifest: manifest.clone(),
                script: script.into(),
                format: crate::PACKAGE_FORMAT,
                contracts: vec![],
            })
            .wait()
            .unwrap()
            .unwrap();
            let result = host
                .run(
                    "coffee",
                    Slot::TodayCards,
                    Inputs {
                        today: "2026-12-05".into(),
                        events: Some(vec![
                            row("coffee", EventValue::Occurrence),
                            row("other", EventValue::Occurrence),
                            row("coffee", EventValue::Scale(0)),
                        ]),
                        ..Inputs::default()
                    },
                    &[],
                )
                .wait()
                .unwrap()
                .unwrap();
            assert!(matches!(&result.views[0].view, View::Metric {value,..} if value == expected));
        }
    }

    #[test]
    fn scoped_entries_check_the_same_slot_and_only_receive_granted_object_rows() {
        let host = Host::start(Limits::default());
        let package=Package::parse(br#"{"format":1,"manifest":{"id":"scoped","name":"Scoped","version":"1","api":"2","slots":["review-sections","account-details","record-details","holding-details"],"permissions":["read-finance"],"inputs":{"transactions_days":90}},"script":"function make(api,slot){ let n=0;try{n=api.query.transactions().length}catch{}return {views:[{slot,view:{type:'text',text:n+':'+(api.scope.id||'-')}}]}; } function handle({api,slot}){return slot==='account-details'?make(api,'account-details'):make(api,slot);}","contracts":[]} "#).unwrap();
        host.activate(package.clone()).wait().unwrap().unwrap();
        let txn = |day: &str, id: &str, account: &str| Txn {
            day: day.into(),
            payee: "x".into(),
            minor: -5,
            account: Some(account.into()),
            id: Some(id.into()),
        };
        let data = vec![
            txn("2026-11-01", "one", "A"),
            txn("2026-12-02", "two", "A"),
            txn("2026-12-02", "three", "B"),
        ];
        let read = |slot: Slot, scope: Scope, granted: &[Permission]| {
            host.run(
                "scoped",
                slot,
                Inputs {
                    today: "2026-12-05".into(),
                    scope,
                    transactions: Some(data.clone()),
                    ..Default::default()
                },
                granted,
            )
            .wait()
            .unwrap()
            .unwrap()
        };
        let allowed = &[Permission::ReadFinance];
        for (out, expected) in [
            (
                read(
                    Slot::ReviewSections,
                    Scope::Review {
                        from: "2026-12-01".into(),
                        to: "2026-12-05".into(),
                    },
                    allowed,
                ),
                "2:-",
            ),
            (
                read(
                    Slot::AccountDetails,
                    Scope::Account { id: "A".into() },
                    allowed,
                ),
                "2:A",
            ),
            (
                read(Slot::AccountDetails, Scope::Account { id: "B".into() }, &[]),
                "0:-",
            ),
            (
                read(
                    Slot::RecordDetails,
                    Scope::Record { id: "three".into() },
                    allowed,
                ),
                "1:three",
            ),
            (
                read(
                    Slot::RecordDetails,
                    Scope::Record {
                        id: "meal-id".into(),
                    },
                    allowed,
                ),
                "0:-",
            ),
            (
                read(
                    Slot::HoldingDetails,
                    Scope::Holding {
                        id: "secret".into(),
                    },
                    allowed,
                ),
                "0:-",
            ),
        ] {
            assert!(matches!(&out.views[0].view,View::Text{text} if text==expected));
        }
        let mut cross = package;
        cross.script = cross
            .script
            .replace("make(api,'account-details')", "make(api,'review-sections')");
        assert!(
            host.check(cross).wait().unwrap().is_err(),
            "even a declared slot cannot emit into another slot"
        );
    }

    #[test]
    fn selected_holding_values_remain_exact_and_never_cross_scope_or_grant() {
        let host = Host::start(Limits::default());
        let package=Package::parse(br#"{"format":1,"manifest":{"id":"position","name":"Position","version":"1","api":"2","slots":["today-cards","holding-details"],"permissions":["read-holdings"]},"script":"function handle({api,slot}){return show(api,slot)} function show(api,slot){let v='hidden';try{v=api.query.holding().quantity_scaled}catch{}return {views:[{slot,view:{type:'text',text:v+':'+(api.scope.id||'-')}}]}}","contracts":[]} "#).unwrap();
        host.activate(package).wait().unwrap().unwrap();
        let input = crate::HoldingInput {
            id: "a".into(),
            name: "A".into(),
            currency: "CNY".into(),
            quantity_scaled: "9007199254740993".into(),
            cost_minor: "500".into(),
            value_minor: None,
            quote_day: None,
            price_scaled: None,
        };
        for (slot, scope, grants, expected) in [
            (
                Slot::HoldingDetails,
                Scope::Holding { id: "a".into() },
                vec![Permission::ReadHoldings],
                "9007199254740993:a",
            ),
            (
                Slot::HoldingDetails,
                Scope::Holding { id: "b".into() },
                vec![Permission::ReadHoldings],
                "hidden:-",
            ),
            (
                Slot::HoldingDetails,
                Scope::Holding { id: "a".into() },
                vec![],
                "hidden:-",
            ),
            (
                Slot::TodayCards,
                Scope::Today,
                vec![Permission::ReadHoldings],
                "hidden:-",
            ),
        ] {
            let output = host
                .run(
                    "position",
                    slot,
                    Inputs {
                        today: "2026-12-05".into(),
                        scope,
                        holding: Some(input.clone()),
                        ..Default::default()
                    },
                    &grants,
                )
                .wait()
                .unwrap()
                .unwrap();
            assert!(matches!(&output.views[0].view,View::Text{text} if text==expected));
        }
    }

    #[test]
    fn shared_reads_require_exact_grant_provider_version_kind_and_date_without_failure_budget() {
        let host = Host::start(Limits::default());
        let provider=Package::parse(br#"{"format":1,"manifest":{"id":"provider","name":"Provider","version":"1","api":"2","slots":["today-cards"],"permissions":["write-events","publish-facts"],"record_kinds":[{"id":"coffee","name":"Coffee","value":{"type":"quantity","unit":"cups","step":1}},{"id":"private","name":"Private","value":{"type":"occurrence"}}]},"script":"function handle(){return {facts:[{id:'total',label:'Total',value:7}]}}","contracts":[]} "#).unwrap();
        let mut reader=Package::parse(br#"{"format":1,"manifest":{"id":"reader","name":"Reader","version":"1","api":"2","slots":["today-cards"],"dependencies":[{"provider":"provider","facts":["total"],"record_kinds":["coffee"],"events_days":1}]},"script":"function handle({api}){try{const events=api.query.sharedEvents('provider','coffee');const f=api.query.sharedFacts('provider');let hidden=false;try{api.query.sharedEvents('provider','private')}catch{hidden=true}return {views:[{slot:'today-cards',view:{type:'text',text:events.length+':'+f[0].value+':'+hidden+':'+api.query.sharedSource('provider').version}}]}}catch{return {}}}","contracts":[]} "#).unwrap();
        let row = |day: &str| crate::EventInput {
            extension_id: "provider".into(),
            kind_id: "coffee".into(),
            day: day.into(),
            at_ms: 1,
            value: crate::EventValue::Quantity(1),
        };
        let inputs = Inputs {
            today: "2026-12-05".into(),
            shared: vec![crate::SharedInput {
                provider: "provider".into(),
                version: "1".into(),
                facts: vec![crate::Fact {
                    id: "total".into(),
                    label: "Total".into(),
                    value: 7,
                    unit: crate::FactUnit::Count,
                }],
                records: vec![crate::SharedKind {
                    kind: provider.manifest.record_kinds[0].clone(),
                    events: vec![row("2026-12-04"), row("2026-12-05"), row("2026-12-06")],
                }],
            }],
            ..Default::default()
        };
        let expected:Outputs=serde_json::from_value(serde_json::json!({"views":[{"slot":"today-cards","view":{"type":"text","text":"1:7:true:1"}}]})).unwrap();
        reader.push_view_case(crate::ViewCase {
            event: None,
            slot: Slot::TodayCards,
            inputs: inputs.clone(),
            expected: expected.clone(),
        });
        // Contract preview works without any installed provider or device rows.
        assert!(host.check(reader.clone()).wait().unwrap().is_ok());
        host.activate(reader).wait().unwrap().unwrap();
        let run = |inputs: Inputs, grants: &[String]| {
            host.run_scoped("reader", Slot::TodayCards, inputs, &[], grants)
                .wait()
                .unwrap()
        };
        let granted = vec!["provider".into()];
        assert_eq!(
            run(inputs.clone(), &granted),
            Err(ExtError::DependencyUnavailable)
        );
        host.activate(provider).wait().unwrap().unwrap();
        for _ in 0..4 {
            assert_eq!(
                run(inputs.clone(), &[]),
                Err(ExtError::DependencyUnavailable)
            );
        }
        assert_eq!(run(inputs.clone(), &granted).unwrap(), expected);
        let mut wrong = inputs.clone();
        wrong.shared[0].version = "2".into();
        assert_eq!(run(wrong, &granted), Err(ExtError::DependencyUnavailable));
        let mut foreign = inputs.clone();
        foreign.shared[0].records[0].events[0].extension_id = "other".into();
        assert_eq!(run(foreign, &granted), Err(ExtError::DependencyUnavailable));
        host.remove("provider");
        assert_eq!(run(inputs, &granted), Err(ExtError::DependencyUnavailable));
    }

    #[test]
    fn non_view_capabilities_use_exact_samples_and_never_accept_write_outputs() {
        let host = Host::start(Limits::default());
        let row = serde_json::json!({"day":"2026-12-05","payee":"Shop","minor":-1200,"account":"资产:Card","id":"txn-1"});
        let input = serde_json::json!({"today":"2026-12-05","receipt_id":"0123456789abcdef0123456789abcdef","rows":[row],"transactions":[],"storage":{}});
        let selected = serde_json::json!({"row":{"line":2,"date":"2026-12-05","kind":"expense","amount_minor":"-1200","currency":"CNY","payee":"Shop"}});
        let hook_expected = serde_json::json!({"suggestions":[{"key":"account","title":"Account changed?","subtitle":"1 committed row","patch":[{"key":"account","value":"资产:Card"}]}]});
        let enrich_expected = serde_json::json!({"suggestions":[{"payee":"Shop normalized","category_hint":"Food","reason":"Selected merchant"}]});
        let tool_expected = serde_json::json!({"text":"Read-only count","facts":[{"id":"rows","label":"Rows","value":0}]});
        let source = serde_json::json!({"format":1,"manifest":{"id":"actions","name":"Actions","version":"1","api":"2","slots":[],"inputs":{"transactions_days":30},"permissions":["read-finance","import-hook","enrich-statement","assistant-tools"],"import_committed":true,"statement_enricher":true,"tools":[{"id":"count","label":"Count","description":"Read recent transaction count"}]},"script":"function handle(request){switch(request.type){case 'import-committed': { const input=request.input;return {suggestions:[{key:'account',title:'Account changed?',subtitle:input.rows.length+' committed row',patch:[{key:'account',value:input.rows[0].account}]}]}} case 'statement-enrichment': { const input=request.input;return {suggestions:[{payee:input.row.payee+' normalized',category_hint:'Food',reason:'Selected merchant'}]}} case 'assistant-tool': { const api=request.api;return {text:'Read-only count',facts:[{id:'rows',label:'Rows',value:api.can('read-finance')?api.query.transactions().length:0}]}}}}", "contracts":[
            {"id":"host-hook-1","type":"hook","case":{"input":input,"expected":hook_expected}},
            {"id":"host-enrichment-2","type":"enrichment","case":{"input":selected,"expected":enrich_expected}},
            {"id":"host-tool-3","type":"tool","case":{"tool_id":"count","inputs":{"today":"2026-12-05","transactions":[],"storage":{}},"expected":tool_expected}}
        ]});
        let package = Package::parse(source.to_string().as_bytes()).unwrap();
        assert!(host.check(package.clone()).wait().unwrap().is_ok());
        let input: crate::HookInput = serde_json::from_value(input).unwrap();
        let selected: crate::EnrichmentInput = serde_json::from_value(selected).unwrap();
        let tool_input = Inputs {
            today: "2026-12-05".into(),
            transactions: Some(Vec::new()),
            ..Default::default()
        };
        assert_eq!(
            host.call_tool(
                "actions",
                "count",
                tool_input.clone(),
                &[Permission::AssistantTools],
                &[]
            )
            .wait()
            .unwrap(),
            Err(ExtError::NotInstalled)
        );
        host.activate(package.clone()).wait().unwrap().unwrap();
        for _ in 0..4 {
            assert_eq!(
                host.run_import_committed("actions", input.clone(), &[Permission::ImportHook])
                    .wait()
                    .unwrap(),
                Err(ExtError::CapabilityUnavailable)
            );
        }
        let grants = &package.manifest.permissions;
        assert_eq!(
            host.run_import_committed("actions", input.clone(), grants)
                .wait()
                .unwrap()
                .unwrap(),
            serde_json::from_value(hook_expected).unwrap()
        );
        let mut old = input.clone();
        old.rows[0].day = "2026-01-01".into();
        assert_eq!(
            host.run_import_committed("actions", old, grants)
                .wait()
                .unwrap()
                .unwrap(),
            crate::HookOutput::default()
        );
        let mut overlap = input.clone();
        overlap.transactions.push(overlap.rows[0].clone());
        assert!(matches!(
            host.run_import_committed("actions", overlap, grants)
                .wait()
                .unwrap(),
            Err(ExtError::InvalidInput(_))
        ));
        let mut stale = input;
        stale
            .storage
            .insert("account".into(), "already chosen".into());
        assert!(matches!(
            host.run_import_committed("actions", stale, grants)
                .wait()
                .unwrap(),
            Err(ExtError::InvalidOutput(_))
        ));
        assert_eq!(
            host.enrich_statement("actions", selected.clone(), &[])
                .wait()
                .unwrap(),
            Err(ExtError::CapabilityUnavailable)
        );
        assert_eq!(
            host.enrich_statement("actions", selected, grants)
                .wait()
                .unwrap()
                .unwrap(),
            serde_json::from_value(enrich_expected).unwrap()
        );
        assert_eq!(
            host.call_tool("actions", "missing", tool_input.clone(), grants, &[])
                .wait()
                .unwrap(),
            Err(ExtError::CapabilityUnavailable)
        );
        assert_eq!(
            host.call_tool(
                "actions",
                "count",
                tool_input.clone(),
                &[Permission::ReadFinance],
                &[]
            )
            .wait()
            .unwrap(),
            Err(ExtError::CapabilityUnavailable)
        );
        assert_eq!(
            host.call_tool("actions", "count", tool_input, grants, &[])
                .wait()
                .unwrap()
                .unwrap(),
            serde_json::from_value(tool_expected).unwrap()
        );
        let mut write = package.clone();
        write.script = write.script.replace(
            "text:'Read-only count',facts:",
            "text:'Read-only count',storage:{secret:true},facts:",
        );
        assert!(host.check(write).wait().unwrap().is_err());
        let mut missing = package;
        missing
            .contracts
            .retain(|contract| !matches!(contract, crate::Contract::Tool { .. }));
        assert!(missing.encode().is_err());
    }

    #[test]
    fn a_runaway_extension_times_out_without_blocking_others_and_is_disabled_after_three_failures()
    {
        let host = Host::start(Limits {
            run_budget: Duration::from_millis(30),
            ..Limits::default()
        });
        let mut spin =
            package("function handle({api}) { if (api.today === '2026-12-05') while (true) {} }");
        spin.manifest.id = "spin".into();
        host.activate(spin).wait().unwrap().unwrap();
        host.activate(subscriptions()).wait().unwrap().unwrap();
        for _ in 0..2 {
            assert_eq!(
                host.run("spin", Slot::TodayCards, inputs(None), GRANTED)
                    .wait()
                    .unwrap(),
                Err(ExtError::Timeout)
            );
        }
        assert_eq!(
            host.run("spin", Slot::TodayCards, inputs(None), GRANTED)
                .wait()
                .unwrap(),
            Err(ExtError::Disabled)
        );
        let t = Instant::now();
        assert!(
            host.run("subs", Slot::TodayCards, inputs(Some(charges())), GRANTED)
                .wait()
                .unwrap()
                .is_ok()
        );
        assert!(
            t.elapsed() < Duration::from_millis(200),
            "the healthy extension still answers promptly"
        );
    }
}
