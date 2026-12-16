//! Native, one-file text disclosure. The OS picker is an explicit external
//! handoff: it can pause the app, but no bytes cross to the script until the
//! same invocation is current and the application has resumed.

use std::{cell::RefCell, rc::Rc};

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

#[derive(Clone)]
struct Active {
    ticket: u64,
    returning: bool,
    current: Rc<dyn Fn() -> bool>,
    resumed: Rc<RefCell<Option<oneshot::Sender<()>>>>,
    cancel: CancellationToken,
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
fn foreground() -> bool {
    lifecycle() == nsh_core::platform::Lifecycle::Active
}

pub(crate) fn watch() {
    effect(|| {
        let Some(active) = state().with(|s| s.active.clone()) else {
            return;
        };
        if !(active.current)() {
            active.cancel.cancel();
        } else if active.returning
            && foreground()
            && let Some(sender) = active.resumed.borrow_mut().take()
        {
            let _ = sender.send(());
        }
    });
}

pub(crate) fn discard() {
    if let Some(active) = state().with_untracked(|s| s.active.clone()) {
        active.cancel.cancel();
    }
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
    let (resumed, resume) = oneshot::channel();
    let signal = state();
    let ticket = signal.with_untracked(|s| s.next.wrapping_add(1));
    let active = Active {
        ticket,
        returning: false,
        current: Rc::new(guard),
        resumed: Rc::new(RefCell::new(Some(resumed))),
        cancel: CancellationToken::new(),
    };
    signal.update(|s| {
        s.next = ticket;
        s.active = Some(active.clone());
    });
    let outcome = async {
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
        if active.cancel.is_cancelled() {
            return Err(Failure::Discarded);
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
            signal.update(|s| {
                if let Some(active) = s.active.as_mut().filter(|a| a.ticket == ticket) {
                    active.returning = true;
                }
            });
            match select(Box::pin(active.cancel.cancelled()), Box::pin(resume)).await {
                Either::Left(_) => return Err(Failure::Discarded),
                Either::Right((Err(_), _)) => return Err(Failure::Discarded),
                Either::Right((Ok(()), _)) => {}
            }
        }
        if active.cancel.is_cancelled() {
            return Err(Failure::Discarded);
        }
        if !foreground() || !(active.current)() {
            return Err(Failure::Discarded);
        }
        Ok(result)
    }
    .await;
    signal.update(|s| {
        if s.active.as_ref().is_some_and(|a| a.ticket == ticket) {
            s.active = None;
        }
    });
    outcome
}
