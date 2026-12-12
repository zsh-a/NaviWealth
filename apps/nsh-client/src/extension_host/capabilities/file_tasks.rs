//! Native, one-file text disclosure. The OS picker is an explicit external
//! handoff: it can pause the app, but no bytes cross to the script until the
//! same invocation is current and the application has resumed.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use futures::{
    channel::oneshot,
    future::{Either, select},
};
use navi_assistant::CancellationToken;
use navi_extensions::{FileTask, TextFile};
use nsh_core::{
    file_dialog::FileFilter,
    picker::{FilePickRequest, PickedStatus},
    prelude::*,
};

use crate::{features::extensions::extension_proposal::ExtensionReceipt, i18n::catalog::copy};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Review,
    Picking,
    Returning,
}

#[derive(Clone)]
pub(crate) struct Review {
    pub ticket: u64,
    pub source: ExtensionReceipt,
    pub task: FileTask,
    pub phase: Phase,
}

#[derive(Clone, Copy)]
enum StopReason {
    Cancelled,
    Discarded,
}

#[derive(Clone)]
struct Active {
    review: Review,
    current: Rc<dyn Fn() -> bool>,
    choose: Rc<RefCell<Option<oneshot::Sender<()>>>>,
    resumed: Rc<RefCell<Option<oneshot::Sender<()>>>>,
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
    state().with(|s| s.active.as_ref().map(|a| a.review.clone()))
}

fn foreground() -> bool {
    lifecycle() == nsh_core::platform::Lifecycle::Active
}

fn stop(active: &Active, reason: StopReason) {
    if active.reason.get().is_none() {
        active.reason.set(Some(reason));
        active.cancel.cancel();
    }
}

pub(crate) fn watch() {
    effect(|| {
        let active = state().with(|s| s.active.clone());
        if let Some(active) = active
            && active.reason.get().is_none()
        {
            let foreground = foreground();
            if !(active.current)() || (active.review.phase == Phase::Review && !foreground) {
                untracked(|| stop(&active, StopReason::Discarded));
            } else if active.review.phase == Phase::Returning
                && foreground
                && let Some(sender) = active.resumed.borrow_mut().take()
            {
                let _ = sender.send(());
            }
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

pub(crate) fn discard() {
    untracked(|| {
        if let Some(active) = state().with_untracked(|s| s.active.clone()) {
            stop(&active, StopReason::Discarded);
        }
    });
}

pub(crate) fn choose(ticket: u64) -> Result<(), String> {
    untracked(|| {
        let active = state()
            .with_untracked(|s| s.active.clone())
            .filter(|a| a.review.ticket == ticket && a.review.phase == Phase::Review)
            .ok_or_else(stale)?;
        if !foreground() || !(active.current)() {
            stop(&active, StopReason::Discarded);
            return Err(stale());
        }
        let sender = active.choose.borrow_mut().take().ok_or_else(stale)?;
        phase(ticket, Phase::Picking);
        sender.send(()).map_err(|_| stale())
    })
}

fn phase(ticket: u64, phase: Phase) {
    state().update(|s| {
        if let Some(active) = s.active.as_mut()
            && active.review.ticket == ticket
        {
            active.review.phase = phase;
        }
    });
}

fn stale() -> String {
    copy(
        "This file request is no longer current.",
        "此次文件请求已失效。",
    )
    .into()
}

pub(in crate::extension_host) enum Failure {
    Cancelled,
    Discarded,
    Failed(String),
}
fn stopped(active: &Active) -> Failure {
    match active.reason.get() {
        Some(StopReason::Cancelled) => Failure::Cancelled,
        _ => Failure::Discarded,
    }
}

pub(in crate::extension_host) async fn request(
    source: ExtensionReceipt,
    task: &FileTask,
    guard: impl Fn() -> bool + 'static,
) -> Result<TextFile, Failure> {
    if crate::extension_host::external_busy() {
        return Err(Failure::Failed(
            copy(
                "An extension task is already running.",
                "已有扩展任务正在运行。",
            )
            .into(),
        ));
    }
    if !foreground() || !guard() {
        return Err(Failure::Discarded);
    }
    task.check().map_err(|_| Failure::Failed(stale()))?;
    let (choose, chosen) = oneshot::channel();
    let (resumed, resume) = oneshot::channel();
    let signal = state();
    let ticket = signal.with_untracked(|s| s.next.wrapping_add(1));
    let active = Active {
        review: Review {
            ticket,
            source: source.clone(),
            task: task.clone(),
            phase: Phase::Review,
        },
        current: Rc::new(guard),
        choose: Rc::new(RefCell::new(Some(choose))),
        resumed: Rc::new(RefCell::new(Some(resumed))),
        cancel: CancellationToken::new(),
        reason: Rc::new(Cell::new(None)),
    };
    signal.update(|s| {
        s.next = ticket;
        s.active = Some(active.clone());
    });
    let outcome = async {
        match select(Box::pin(active.cancel.cancelled()), Box::pin(chosen)).await {
            Either::Left(_) => return Err(stopped(&active)),
            Either::Right((Err(_), _)) => return Err(Failure::Discarded),
            Either::Right((Ok(()), _)) => {}
        }
        if active.reason.get().is_some() {
            return Err(stopped(&active));
        }
        if !foreground() || !(active.current)() {
            return Err(Failure::Discarded);
        }
        crate::extension_host::audit(&source.id, "file-task-requested");
        let request = FilePickRequest::default()
            .max_size(u64::from(task.max_bytes))
            .filter(FileFilter::new(
                &task.label,
                task.extensions.iter().map(String::as_str),
            ));
        // A system picker has no portable cancel command. Keep the exclusive
        // task until its real callback, even if the receipt has gone stale.
        let files = pick_files(request).await;
        if active.reason.get().is_some() {
            return Err(stopped(&active));
        }
        if !(active.current)() {
            return Err(Failure::Discarded);
        }
        let file = match files.as_slice() {
            [] => return Err(Failure::Cancelled),
            [file] => file,
            _ => {
                return Err(Failure::Failed(
                    copy("Choose exactly one text file.", "请选择一个文本文件。").into(),
                ));
            }
        };
        if file.status != PickedStatus::Read
            || file.len > u64::from(task.max_bytes)
            || file.data.bytes().len() > task.max_bytes as usize
        {
            return Err(Failure::Failed(
                copy("The file exceeds the allowed size.", "文件超出允许大小。").into(),
            ));
        }
        let text = std::str::from_utf8(file.data.bytes()).map_err(|_| {
            Failure::Failed(
                copy(
                    "The file is not valid UTF-8 text.",
                    "文件不是有效的 UTF-8 文本。",
                )
                .into(),
            )
        })?;
        let result = TextFile {
            name: file.name.clone(),
            text: text.to_owned(),
        };
        task.check_file(&result).map_err(|_| {
            Failure::Failed(
                copy(
                    "The file does not match this task's declared text format.",
                    "文件不符合此任务声明的文本格式。",
                )
                .into(),
            )
        })?;
        // Android may report ActivityResult before the resumed lifecycle;
        // keep bytes local and wait for the app's actual foreground signal.
        if !foreground() {
            phase(ticket, Phase::Returning);
            match select(Box::pin(active.cancel.cancelled()), Box::pin(resume)).await {
                Either::Left(_) => return Err(stopped(&active)),
                Either::Right((Err(_), _)) => return Err(Failure::Discarded),
                Either::Right((Ok(()), _)) => {}
            }
        }
        if active.reason.get().is_some() {
            return Err(stopped(&active));
        }
        if !foreground() || !(active.current)() {
            return Err(Failure::Discarded);
        }
        Ok(result)
    }
    .await;
    signal.update(|s| {
        if s.active.as_ref().is_some_and(|a| a.review.ticket == ticket) {
            s.active = None;
        }
    });
    outcome
}
