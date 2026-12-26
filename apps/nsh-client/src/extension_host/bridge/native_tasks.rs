//! Owner-reviewed one-shot capabilities for native extension pages. The
//! consent/picker controllers own disclosure, execution and cancellation.
use navi_extensions::{Inputs, Permission, Scope};
use nsh_core::prelude::*;
use serde_json::{Map, Value};

use crate::{
    extension_host::{
        Extension,
        bridge::{consent, native_pages},
        capabilities::{file_tasks, model_tasks, source_tasks},
        inputs as ext_inputs,
    },
    features::extensions::{
        extension_model::ModelTaskReceipt, extension_proposal::ExtensionReceipt,
    },
    i18n::catalog::copy,
};

#[derive(Clone)]
struct Context {
    owner: Extension,
    scope: Scope,
    revision: (u64, u64),
    inputs: Inputs,
}

fn foreground() -> bool {
    lifecycle() == nsh_core::platform::Lifecycle::Active
}

impl Context {
    fn capture(id: &str, scope: Scope, permission: Permission) -> Result<Self, String> {
        let owner = native_pages::visual_extension(id, &scope)?;
        if !foreground()
            || !native_pages::active(id, &scope)
            || crate::shell::record_actions::overlay_open()
            || !owner.granted.contains(&permission)
        {
            return Err(consent::stale());
        }
        let inputs = ext_inputs::build(owner.manifest(), &owner.granted, scope.clone())?;
        Ok(Self {
            revision: crate::extension_host::revision(id),
            owner,
            scope,
            inputs,
        })
    }

    fn id(&self) -> &str {
        &self.owner.manifest().id
    }

    fn receipt(&self) -> ExtensionReceipt {
        let manifest = self.owner.manifest();
        ExtensionReceipt {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
        }
    }

    // A file picker can legitimately suspend the app. Its controller checks
    // lifecycle separately, and waits for resume before returning the bytes.
    fn current(&self) -> bool {
        crate::extension_host::revision(self.id()) == self.revision
            && native_pages::active(self.id(), &self.scope)
            && !crate::shell::record_actions::unrelated_overlay_open()
            && native_pages::visual_extension(self.id(), &self.scope).is_ok_and(|owner| {
                owner == self.owner
                    && ext_inputs::build(owner.manifest(), &owner.granted, self.scope.clone())
                        .is_ok_and(|inputs| inputs == self.inputs)
            })
    }

    fn guard(&self) -> impl Fn() -> bool + 'static {
        let context = self.clone();
        move || context.current()
    }

    fn audit(&self, event: &'static str) {
        // Never recreate an audit record after an uninstall or restore.
        if self.revision.0 == crate::extension_host::revision(self.id()).0
            && crate::extension_host::get(self.id()).is_some()
        {
            crate::extension_host::audit(self.id(), event);
        }
    }

    fn finish(&self, discarded: &'static str) -> Result<(), String> {
        if foreground() && self.current() {
            Ok(())
        } else {
            self.audit(discarded);
            Err(consent::stale())
        }
    }
}

fn cancelled() -> String {
    copy("Request cancelled.", "请求已取消。").into()
}

pub(in crate::extension_host) async fn model(
    extension: String,
    scope: Scope,
    task: String,
    input: Value,
) -> Result<Value, String> {
    let ctx = Context::capture(&extension, scope, Permission::ModelTasks)?;
    let declared = ctx
        .owner
        .manifest()
        .model_task(&task)
        .ok_or_else(consent::stale)?;
    let input: Map<String, Value> = serde_json::from_value(input).map_err(|_| consent::stale())?;
    let source = ctx.receipt();
    match model_tasks::request(source.clone(), declared, &input, ctx.guard()).await {
        Ok(reply) => {
            ctx.finish("model-task-discarded")?;
            if crate::features::settings::preferences::ready_account()
                .is_none_or(|account| account.fingerprint() != reply.target)
            {
                ctx.audit("model-task-discarded");
                return Err(consent::stale());
            }
            let receipt = ModelTaskReceipt {
                source,
                task: declared.clone(),
                input,
                value: reply.value.clone(),
                model: reply.model,
            };
            // Persist the checked receipt before the module sees the reply.
            crate::features::assistant::save_model_task(receipt, reply.target)?;
            ctx.audit("model-task-completed");
            Ok(Value::Object(reply.value))
        }
        Err(model_tasks::Failure::Cancelled) => {
            ctx.audit("model-task-cancelled");
            Err(cancelled())
        }
        Err(model_tasks::Failure::Discarded) => {
            ctx.audit("model-task-discarded");
            Err(consent::stale())
        }
        Err(model_tasks::Failure::Failed(message)) => {
            ctx.finish("model-task-discarded")?;
            Err(message)
        }
    }
}

pub(in crate::extension_host) async fn file(
    extension: String,
    scope: Scope,
    task: String,
) -> Result<Value, String> {
    let ctx = Context::capture(&extension, scope, Permission::FileTasks)?;
    let declared = ctx
        .owner
        .manifest()
        .file_task(&task)
        .ok_or_else(consent::stale)?;
    match file_tasks::request(ctx.receipt(), declared, ctx.guard()).await {
        Ok(file) => {
            ctx.finish("file-task-discarded")?;
            ctx.audit("file-task-completed");
            serde_json::to_value(file).map_err(|error| error.to_string())
        }
        Err(file_tasks::Failure::Cancelled) => {
            ctx.audit("file-task-cancelled");
            Err(cancelled())
        }
        Err(file_tasks::Failure::Discarded) => {
            ctx.audit("file-task-discarded");
            Err(consent::stale())
        }
        Err(file_tasks::Failure::Failed(message)) => {
            ctx.finish("file-task-discarded")?;
            Err(message)
        }
    }
}

pub(in crate::extension_host) async fn source(
    extension: String,
    scope: Scope,
    task: String,
    input: Value,
) -> Result<Value, String> {
    let ctx = Context::capture(&extension, scope, Permission::SourceTasks)?;
    let declared = ctx
        .owner
        .manifest()
        .source_task(&task)
        .ok_or_else(consent::stale)?;
    let input = serde_json::from_value(input).map_err(|_| consent::stale())?;
    match source_tasks::request(ctx.receipt(), declared, input, ctx.guard()).await {
        Ok(result) => {
            ctx.finish("source-task-discarded")?;
            ctx.audit("source-task-completed");
            serde_json::to_value(result).map_err(|error| error.to_string())
        }
        Err(source_tasks::Failure::Cancelled) => {
            ctx.audit("source-task-cancelled");
            Err(cancelled())
        }
        Err(source_tasks::Failure::Discarded) => {
            ctx.audit("source-task-discarded");
            Err(consent::stale())
        }
        Err(source_tasks::Failure::Failed(message)) => {
            ctx.finish("source-task-discarded")?;
            Err(message)
        }
    }
}
