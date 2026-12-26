//! One host-owned, owner-reviewed text model request. The consent controller
//! owns the decision and cancellation; this adapter owns the model contract.

use navi_assistant::recognition::LlmRequest;
use navi_extensions::ModelTask;
use nsh_core::prelude::*;
use serde_json::{Map, Value};

use crate::{
    extension_host::bridge::consent,
    features::{
        assistant,
        extensions::extension_proposal::ExtensionReceipt,
        models::{calls, profile::ModelAccount},
        settings::preferences as settings,
    },
    i18n::catalog::copy,
};
pub(in crate::extension_host) use consent::Failure;
pub(crate) use consent::Phase;

#[derive(Clone)]
pub(crate) struct Details {
    pub source: ExtensionReceipt,
    pub task: String,
    pub model: String,
    pub destination: String,
    pub cleartext: bool,
    pub instructions: String,
    pub input: String,
    pub schema: String,
    pub max_output_tokens: u32,
}
pub(crate) type Review = consent::Review<Details>;

pub(crate) fn busy() -> bool {
    consent::busy::<Details>()
}
pub(crate) fn review() -> Option<Review> {
    consent::review::<Details>()
}
pub(crate) fn watch() {
    consent::watch::<Details>();
}
pub(crate) fn cancel(ticket: u64) {
    consent::cancel::<Details>(ticket);
}
pub(crate) fn discard() {
    consent::discard::<Details>();
}
pub(crate) fn send(ticket: u64) -> Result<(), String> {
    consent::send::<Details>(ticket)
}

fn current_account(account: &ModelAccount) -> bool {
    lifecycle() == nsh_core::platform::Lifecycle::Active
        && !assistant::busy()
        && settings::ready_account().as_ref() == Some(account)
}

pub(in crate::extension_host) struct Reply {
    pub value: Map<String, Value>,
    pub model: String,
    pub target: String,
}

pub(in crate::extension_host) async fn request(
    source: ExtensionReceipt,
    task: &ModelTask,
    input: &Map<String, Value>,
    guard: impl Fn() -> bool + 'static,
) -> Result<Reply, Failure> {
    if crate::extension_host::external_busy() || assistant::busy() {
        return Err(Failure::Failed(
            copy("A model task is already running.", "已有模型任务正在运行。").into(),
        ));
    }
    let account = settings::ready_account().ok_or_else(|| {
        Failure::Failed(copy("Configure a model first.", "请先配置模型。").into())
    })?;
    task.check_input(input)
        .map_err(|_| Failure::Failed(consent::stale()))?;
    let user =
        serde_json::to_string_pretty(input).map_err(|_| Failure::Failed(consent::stale()))?;
    let schema = task.response_schema();
    let schema_text =
        serde_json::to_string_pretty(&schema).map_err(|_| Failure::Failed(consent::stale()))?;
    let request = LlmRequest {
        system: Some(task.instructions.clone()),
        user: user.clone(),
        max_output_tokens: u32::from(task.max_output_tokens),
        response_schema: Some(schema),
    };
    let details = Details {
        source: source.clone(),
        task: task.label.clone(),
        model: account.model.trim().to_owned(),
        destination: account.normalized_base_url(),
        cleartext: account.is_cleartext(),
        instructions: task.instructions.clone(),
        input: user,
        schema: schema_text,
        max_output_tokens: request.max_output_tokens,
    };
    let account_guard = account.clone();
    consent::run(
        details,
        move || current_account(&account_guard) && guard(),
        || async move {
            let target = account.fingerprint();
            let configured_model = account.model.trim().to_owned();
            crate::extension_host::audit(&source.id, "model-task-requested");
            let response = calls::complete(account, request, "assistant.model_task")
                .await
                .map_err(|_| {
                    Failure::Failed(
                        copy(
                            "The model could not complete this request.",
                            "模型未能完成此次请求。",
                        )
                        .into(),
                    )
                })?;
            let value: Map<String, Value> =
                serde_json::from_str(&response.content).map_err(|_| invalid_result())?;
            task.check_output(&value).map_err(|_| invalid_result())?;
            let model: String = response
                .model
                .chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect();
            Ok(Reply {
                value,
                model: if model.trim().is_empty() {
                    configured_model
                } else {
                    model
                },
                target,
            })
        },
    )
    .await
}

fn invalid_result() -> Failure {
    Failure::Failed(
        copy(
            "The model returned an invalid structured result.",
            "模型返回的结构化结果无效。",
        )
        .into(),
    )
}
