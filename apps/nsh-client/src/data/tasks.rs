//! Work that must outlive the page that asked for it (a backup, a restore,
//! connecting Garmin): spawned under the app's root, so closing a page does
//! not cancel it half way. Such tasks end only with the app.

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    future::Future,
    rc::Rc,
};

use futures::channel::oneshot;
use nsh_core::prelude::*;

thread_local! {
    static ROOT: Cell<Option<Owner>> = const { Cell::new(None) };
}

/// Marks the current owner as the app's root; the root calls it once.
pub fn mark_root() {
    ROOT.set(Some(Owner::current()));
}

/// Runs `future` under the app's root (the current owner before
/// [`mark_root`]).
pub fn spawn_app(future: impl Future<Output = ()> + 'static) {
    match ROOT.get().filter(Owner::is_live) {
        Some(root) => root.run(|| {
            spawn(future);
        }),
        None => {
            spawn(future);
        }
    }
}

/// Automatic foreground services share an admission budget. Manual work and
/// the visual query lanes do not wait behind a remote refresh or backup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AutomaticTask {
    Market,
    Backup,
    Integration(String),
    Updates,
}

impl AutomaticTask {
    fn maintenance(&self) -> bool {
        matches!(self, Self::Backup | Self::Updates)
    }
}

const AUTOMATIC_LIMIT: usize = 2;

/// Failed automatic maintenance waits before the next foreground trigger.
/// Manual actions bypass this gate; successful work or changed configuration
/// clears it. A wall-clock correction must not block maintenance indefinitely.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RetryBackoff {
    failures: u32,
    failed_at_ms: i64,
}

impl RetryBackoff {
    pub(crate) fn ready(self, now_ms: i64) -> bool {
        let elapsed = now_ms.saturating_sub(self.failed_at_ms);
        self.failures == 0 || elapsed < 0 || elapsed >= self.delay_ms()
    }

    fn delay_ms(self) -> i64 {
        15 * 60 * 1000 * (1 << self.failures.saturating_sub(1).min(3))
    }

    pub(crate) fn failed(&mut self, now_ms: i64) {
        self.failures = self.failures.saturating_add(1);
        self.failed_at_ms = now_ms;
    }
}

#[derive(Default)]
struct AutomaticQueue {
    running: Vec<AutomaticTask>,
    pending: VecDeque<(AutomaticTask, oneshot::Sender<AutomaticPermit>)>,
}

#[derive(Clone, Default)]
struct AutomaticRuntime(Rc<RefCell<AutomaticQueue>>);

pub(crate) struct AutomaticPermit {
    state: Rc<RefCell<AutomaticQueue>>,
    task: AutomaticTask,
}

impl Drop for AutomaticPermit {
    fn drop(&mut self) {
        self.state
            .borrow_mut()
            .running
            .retain(|task| task != &self.task);
        pump_automatic(self.state.clone());
    }
}

impl AutomaticQueue {
    fn contains(&self, task: &AutomaticTask) -> bool {
        self.running.contains(task) || self.pending.iter().any(|(pending, _)| pending == task)
    }

    fn next(&mut self) -> Option<(AutomaticTask, oneshot::Sender<AutomaticPermit>)> {
        self.pending.retain(|(_, sender)| !sender.is_canceled());
        if self.running.len() >= AUTOMATIC_LIMIT {
            return None;
        }
        // Refreshes win over maintenance, and no two maintenance jobs occupy
        // both slots. A backup cannot delay a foreground device refresh alone.
        let refresh = self
            .pending
            .iter()
            .position(|(task, _)| !task.maintenance());
        let index = match refresh {
            Some(index) => index,
            None if self.running.iter().any(AutomaticTask::maintenance) => return None,
            None => 0,
        };
        let (task, sender) = self.pending.remove(index)?;
        self.running.push(task.clone());
        Some((task, sender))
    }
}

fn pump_automatic(state: Rc<RefCell<AutomaticQueue>>) {
    loop {
        let next = state.borrow_mut().next();
        let Some((task, sender)) = next else {
            return;
        };
        // A dropped waiting future also releases its granted slot, outside
        // the RefCell borrow. The scheduler never blocks the engine.
        let _ = sender.send(AutomaticPermit {
            state: state.clone(),
            task,
        });
    }
}

/// Coalesce duplicate automatic triggers while a service waits or runs.
/// Callers recheck their own foreground, freshness and owner revision once
/// admitted. A cancelled wait has no effect on an admitted service.
pub(crate) async fn automatic(task: AutomaticTask) -> Option<AutomaticPermit> {
    let state = global::<AutomaticRuntime>().get_untracked().0;
    let (sender, receiver) = oneshot::channel();
    {
        let mut queue = state.borrow_mut();
        queue.pending.retain(|(_, sender)| !sender.is_canceled());
        if queue.contains(&task) {
            return None;
        }
        queue.pending.push_back((task, sender));
    }
    pump_automatic(state);
    receiver.await.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_maintenance_failures_back_off_until_success_or_clock_change() {
        let minute = 60_000;
        let mut retry = RetryBackoff::default();
        let now = 100 * minute;
        assert!(retry.ready(now));
        for delay in [15, 30, 60, 120, 120] {
            retry.failed(now);
            assert!(!retry.ready(now + delay * minute - 1));
            assert!(retry.ready(now + delay * minute));
        }
        assert!(retry.ready(now - 1));
        assert!(RetryBackoff::default().ready(now));
    }

    #[test]
    fn automatic_services_deduplicate_and_reserve_refresh_capacity() {
        let mut queue = AutomaticQueue::default();
        let (backup, _backup_wait) = oneshot::channel();
        queue.pending.push_back((AutomaticTask::Backup, backup));
        assert!(queue.contains(&AutomaticTask::Backup));
        let (task, _) = queue.next().unwrap();
        assert_eq!(task, AutomaticTask::Backup);
        let (updates, _updates_wait) = oneshot::channel();
        queue.pending.push_back((AutomaticTask::Updates, updates));
        assert!(queue.next().is_none());
        let (market, _market_wait) = oneshot::channel();
        queue.pending.push_back((AutomaticTask::Market, market));
        let (task, _) = queue.next().unwrap();
        assert_eq!(task, AutomaticTask::Market);
        assert!(queue.next().is_none());
        queue.running.clear();
        assert_eq!(queue.next().unwrap().0, AutomaticTask::Updates);
    }
}
