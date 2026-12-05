//! A one-shot reply from the host thread: awaitable on any executor (the app's UI executor) and
//! blockable in tests.

use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Condvar, Mutex},
    task::{Context, Poll, Waker},
};

struct Slot<T> {
    value: Option<T>,
    waker: Option<Waker>,
    dropped: bool,
}

/// The receiving half.
pub struct Reply<T>(Arc<(Mutex<Slot<T>>, Condvar)>);
/// The sending half, kept by the host thread.
pub(crate) struct Sender<T>(Arc<(Mutex<Slot<T>>, Condvar)>);

pub(crate) fn channel<T>() -> (Sender<T>, Reply<T>) {
    let shared = Arc::new((
        Mutex::new(Slot {
            value: None,
            waker: None,
            dropped: false,
        }),
        Condvar::new(),
    ));
    (Sender(shared.clone()), Reply(shared))
}

impl<T> Sender<T> {
    pub(crate) fn send(self, value: T) {
        let (lock, cv) = &*self.0;
        let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
        slot.value = Some(value);
        if let Some(w) = slot.waker.take() {
            w.wake();
        }
        cv.notify_all();
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        let (lock, cv) = &*self.0;
        let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
        slot.dropped = true;
        if let Some(w) = slot.waker.take() {
            w.wake();
        }
        cv.notify_all();
    }
}

impl<T> Reply<T> {
    /// Waits on the current thread (tests, tools). `None` when the host stopped without replying.
    pub fn wait(self) -> Option<T> {
        let (lock, cv) = &*self.0;
        let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(v) = slot.value.take() {
                return Some(v);
            }
            if slot.dropped {
                return None;
            }
            slot = cv.wait(slot).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl<T> Future for Reply<T> {
    type Output = Option<T>;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let (lock, _) = &*self.0;
        let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(v) = slot.value.take() {
            return Poll::Ready(Some(v));
        }
        if slot.dropped {
            return Poll::Ready(None);
        }
        slot.waker = Some(cx.waker().clone());
        Poll::Pending
    }
}
