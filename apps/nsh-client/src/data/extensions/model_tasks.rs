//! One host-owned, owner-reviewed text model request. A script never owns the
//! account, transport, cancellation, or the decision to send its input.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use futures::{
    channel::oneshot,
    future::{Either, select},
};
use navi_assistant::{CancellationToken, recognition::LlmRequest};
use navi_extensions::ModelTask;
use nsh_core::prelude::*;
use serde_json::{Map, Value};

use crate::{
    data::{assistant, settings, vision},
    domain::{account::ModelAccount, extension_proposal::ExtensionReceipt},
    i18n::catalog::copy,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Review,
    Running,
    Stopping,
}

#[derive(Clone)]
pub(crate) struct Review {
    pub ticket: u64,
    pub source: ExtensionReceipt,
    pub task: String,
    pub model: String,
    pub destination: String,
    pub cleartext: bool,
    pub instructions: String,
    pub input: String,
    pub schema: String,
    pub max_output_tokens: u32,
    pub phase: Phase,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StopReason {
    Cancelled,
    Discarded,
}

#[derive(Clone)]
struct Active {
    review: Review,
    current: Rc<dyn Fn() -> bool>,
    consent: Rc<RefCell<Option<oneshot::Sender<()>>>>,
    cancel: CancellationToken,
    reason: Rc<Cell<Option<StopReason>>>,
}

#[derive(Clone, Default)]
struct State {
    next: u64,
    active: Option<Active>,
}
fn state() -> Signal<State> {
    global::<State>()
}

pub(crate) fn busy() -> bool {
    state().with(|s| s.active.is_some())
}

pub(crate) fn review() -> Option<Review> {
    state().with(|s| s.active.as_ref().map(|active| active.review.clone()))
}

fn current_account(account: &ModelAccount) -> bool {
    lifecycle() == nsh_core::platform::Lifecycle::Active
        && !assistant::busy()
        && settings::ready_account().as_ref() == Some(account)
}

fn stop(active: &Active, reason: StopReason) {
    if active.reason.get().is_some() {
        return;
    }
    active.reason.set(Some(reason));
    state().update(|s| {
        if let Some(current) = s.active.as_mut()
            && current.review.ticket == active.review.ticket
        {
            current.review.phase = Phase::Stopping;
        }
    });
    active.cancel.cancel();
}

/// Installed under the shell root. The guard itself tracks the originating
/// lease, native inputs and exact package access. An obsolete review or worker
/// is stopped immediately instead of waiting for a remote reply.
pub(crate) fn watch() {
    effect(|| {
        let active = state().with(|s| s.active.clone());
        if let Some(active) = active
            && active.reason.get().is_none()
            && !(active.current)()
        {
            untracked(|| stop(&active, StopReason::Discarded));
        }
    });
}

pub(crate) fn cancel(ticket: u64) {
    untracked(|| {
        if let Some(active) = state().with_untracked(|s| s.active.clone())
            && active.review.ticket == ticket
        {
            stop(&active, StopReason::Cancelled);
        }
    });
}

/// Restore replaces the underlying owner data even if the app stays active.
pub(crate) fn discard() {
    untracked(|| {
        if let Some(active) = state().with_untracked(|s| s.active.clone()) {
            stop(&active, StopReason::Discarded);
        }
    });
}

pub(crate) fn send(ticket: u64) -> Result<(), String> {
    untracked(|| {
        let active = state()
            .with_untracked(|s| s.active.clone())
            .filter(|active| active.review.ticket == ticket && active.review.phase == Phase::Review)
            .ok_or_else(stale)?;
        if !(active.current)() {
            stop(&active, StopReason::Discarded);
            return Err(stale());
        }
        let sender = active.consent.borrow_mut().take().ok_or_else(stale)?;
        state().update(|s| {
            if let Some(active) = s.active.as_mut() {
                active.review.phase = Phase::Running;
            }
        });
        sender.send(()).map_err(|_| stale())
    })
}

fn stale() -> String {
    copy(
        "This model request is no longer current.",
        "此次模型请求已失效。",
    )
    .into()
}

pub(super) enum Failure {
    Cancelled,
    Discarded,
    Failed(String),
}

pub(super) struct Reply {
    pub value: Map<String, Value>,
    pub model: String,
    pub target: String,
}

fn stopped(active: &Active) -> Failure {
    match active.reason.get() {
        Some(StopReason::Cancelled) => Failure::Cancelled,
        _ => Failure::Discarded,
    }
}

/// Wait for an explicit owner decision before constructing the provider
/// connection. Dropping a running completion aborts its worker and stream.
pub(super) async fn request(
    source: ExtensionReceipt,
    task: &ModelTask,
    input: &Map<String, Value>,
    guard: impl Fn() -> bool + 'static,
) -> Result<Reply, Failure> {
    if super::external_busy() || assistant::busy() {
        return Err(Failure::Failed(
            copy("A model task is already running.", "已有模型任务正在运行。").into(),
        ));
    }
    let account = settings::ready_account().ok_or_else(|| {
        Failure::Failed(copy("Configure a model first.", "请先配置模型。").into())
    })?;
    if !guard() || !current_account(&account) {
        return Err(Failure::Discarded);
    }
    task.check_input(input)
        .map_err(|_| Failure::Failed(stale()))?;
    let user = serde_json::to_string_pretty(input).map_err(|_| Failure::Failed(stale()))?;
    let schema = task.response_schema();
    let schema_text =
        serde_json::to_string_pretty(&schema).map_err(|_| Failure::Failed(stale()))?;
    let request = LlmRequest {
        system: Some(task.instructions.clone()),
        user: user.clone(),
        max_output_tokens: u32::from(task.max_output_tokens),
        response_schema: Some(schema),
    };
    let account_guard = account.clone();
    let current = Rc::new(move || current_account(&account_guard) && guard());
    let (sender, receiver) = oneshot::channel();
    let signal = state();
    let ticket = signal.with_untracked(|s| s.next.wrapping_add(1));
    let active = Active {
        review: Review {
            ticket,
            source: source.clone(),
            task: task.label.clone(),
            model: account.model.trim().to_owned(),
            destination: account.normalized_base_url(),
            cleartext: account.is_cleartext(),
            instructions: task.instructions.clone(),
            input: user,
            schema: schema_text,
            max_output_tokens: request.max_output_tokens,
            phase: Phase::Review,
        },
        current,
        consent: Rc::new(RefCell::new(Some(sender))),
        cancel: CancellationToken::new(),
        reason: Rc::new(Cell::new(None)),
    };
    signal.update(|s| {
        s.next = ticket;
        s.active = Some(active.clone());
    });
    let outcome = async {
        match select(Box::pin(active.cancel.cancelled()), Box::pin(receiver)).await {
            Either::Left(_) => return Err(stopped(&active)),
            Either::Right((Err(_), _)) => return Err(Failure::Discarded),
            Either::Right((Ok(()), _)) => {}
        }
        if active.reason.get().is_some() {
            return Err(stopped(&active));
        }
        if !(active.current)() {
            return Err(Failure::Discarded);
        }

        let target = account.fingerprint();
        let configured_model = account.model.trim().to_owned();
        super::audit(&source.id, "model-task-requested");
        let completion = vision::run_model_task(account, request);
        let response = match select(Box::pin(active.cancel.cancelled()), Box::pin(completion)).await
        {
            Either::Left(_) => return Err(stopped(&active)),
            Either::Right((response, _)) => response,
        };
        if active.reason.get().is_some() {
            return Err(stopped(&active));
        }
        if !(active.current)() {
            return Err(Failure::Discarded);
        }
        let response = response.map_err(|_| {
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
    }
    .await;
    // These tasks are root-owned. App teardown drops both the future and
    // its reactive state; never touch signals in a destructor after teardown.
    signal.update(|s| {
        if s.active
            .as_ref()
            .is_some_and(|active| active.review.ticket == ticket)
        {
            s.active = None;
        }
    });
    outcome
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
