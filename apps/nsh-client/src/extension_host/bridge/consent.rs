//! A single native, cancellable consent-and-execute turn. Model and public
//! source tasks share this controller; the OS file picker has its own
//! foreground-return lifecycle.

use std::{
    cell::{Cell, RefCell},
    future::Future,
    rc::Rc,
};

use futures::{
    channel::oneshot,
    future::{Either, select},
};
use navi_assistant::CancellationToken;
use nsh_core::prelude::*;

use crate::i18n::catalog::copy;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    Review,
    Running,
    Stopping,
}

#[derive(Clone)]
pub(crate) struct Review<T> {
    pub ticket: u64,
    pub phase: Phase,
    pub details: T,
}

#[derive(Clone, Copy)]
enum StopReason {
    Cancelled,
    Discarded,
}

#[derive(Clone)]
struct Active<T> {
    review: Review<T>,
    current: Rc<dyn Fn() -> bool>,
    consent: Rc<RefCell<Option<oneshot::Sender<()>>>>,
    cancel: CancellationToken,
    reason: Rc<Cell<Option<StopReason>>>,
}

#[derive(Clone)]
struct State<T> {
    next: u64,
    active: Option<Active<T>>,
}
impl<T> Default for State<T> {
    fn default() -> Self {
        Self {
            next: 0,
            active: None,
        }
    }
}
fn state<T: Clone + 'static>() -> Signal<State<T>> {
    global::<State<T>>()
}

pub(in crate::extension_host) fn busy<T: Clone + 'static>() -> bool {
    state::<T>().with(|s| s.active.is_some())
}
pub(in crate::extension_host) fn review<T: Clone + 'static>() -> Option<Review<T>> {
    state::<T>().with(|s| s.active.as_ref().map(|active| active.review.clone()))
}

fn stop<T: Clone + 'static>(active: &Active<T>, reason: StopReason) {
    if active.reason.get().is_some() {
        return;
    }
    active.reason.set(Some(reason));
    state::<T>().update(|s| {
        if let Some(current) = s.active.as_mut()
            && current.review.ticket == active.review.ticket
        {
            current.review.phase = Phase::Stopping;
        }
    });
    active.cancel.cancel();
}

pub(in crate::extension_host) fn watch<T: Clone + 'static>() {
    effect(|| {
        let active = state::<T>().with(|s| s.active.clone());
        if let Some(active) = active
            && active.reason.get().is_none()
            && !(active.current)()
        {
            untracked(|| stop(&active, StopReason::Discarded));
        }
    });
}
pub(in crate::extension_host) fn cancel<T: Clone + 'static>(ticket: u64) {
    untracked(|| {
        if let Some(active) = state::<T>().with_untracked(|s| s.active.clone())
            && active.review.ticket == ticket
        {
            stop(&active, StopReason::Cancelled);
        }
    });
}
pub(in crate::extension_host) fn discard<T: Clone + 'static>() {
    untracked(|| {
        if let Some(active) = state::<T>().with_untracked(|s| s.active.clone()) {
            stop(&active, StopReason::Discarded);
        }
    });
}
pub(in crate::extension_host) fn send<T: Clone + 'static>(ticket: u64) -> Result<(), String> {
    untracked(|| {
        let active = state::<T>()
            .with_untracked(|s| s.active.clone())
            .filter(|a| a.review.ticket == ticket && a.review.phase == Phase::Review)
            .ok_or_else(stale)?;
        if !(active.current)() {
            stop(&active, StopReason::Discarded);
            return Err(stale());
        }
        let sender = active.consent.borrow_mut().take().ok_or_else(stale)?;
        state::<T>().update(|s| {
            if let Some(active) = s.active.as_mut() {
                active.review.phase = Phase::Running;
            }
        });
        sender.send(()).map_err(|_| stale())
    })
}
pub(in crate::extension_host) fn stale() -> String {
    copy("This request is no longer current.", "此次请求已失效。").into()
}

pub(in crate::extension_host) enum Failure {
    Cancelled,
    Discarded,
    Failed(String),
}
fn stopped<T>(active: &Active<T>) -> Failure {
    match active.reason.get() {
        Some(StopReason::Cancelled) => Failure::Cancelled,
        _ => Failure::Discarded,
    }
}

/// The supplied operation is constructed only after owner Send. Cancel drops
/// the actual transport future; the final result is checked against the same
/// owner lease even when cancellation and completion arrive together.
pub(in crate::extension_host) async fn run<
    T: Clone + 'static,
    R,
    F: Future<Output = Result<R, Failure>>,
>(
    details: T,
    current: impl Fn() -> bool + 'static,
    execute: impl FnOnce() -> F,
) -> Result<R, Failure> {
    if !current() {
        return Err(Failure::Discarded);
    }
    let (sender, receiver) = oneshot::channel();
    let signal = state::<T>();
    let ticket = signal.with_untracked(|s| s.next.wrapping_add(1));
    let active = Active {
        review: Review {
            ticket,
            phase: Phase::Review,
            details,
        },
        current: Rc::new(current),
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
        let result = match select(Box::pin(active.cancel.cancelled()), Box::pin(execute())).await {
            Either::Left(_) => return Err(stopped(&active)),
            Either::Right((result, _)) => result,
        };
        if active.reason.get().is_some() {
            return Err(stopped(&active));
        }
        if !(active.current)() {
            return Err(Failure::Discarded);
        }
        result
    }
    .await;
    // Root task teardown disposes the signal as well. Never access it from
    // a destructor outside the engine's reactive context.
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
