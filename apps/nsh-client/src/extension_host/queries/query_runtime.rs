//! One app-owned query queue and byte-bounded result cache. Every consumer
//! holds its own validated capability lease; only equivalent projections share
//! a job. Running native work retains its permit until it really completes.

use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use futures::{channel::oneshot, future::LocalBoxFuture};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::infrastructure::{diagnostics, tasks};

const MAX_RUNNING: usize = 3;
// Leave capacity for an immediate interaction even while several large
// visible projections are running, and prevent assistant/background queries
// from consuming more than one of those slots.
const MAX_NON_INTERACTIVE: usize = 2;
const MAX_BACKGROUND: usize = 1;
const MAX_PENDING: usize = 64;
const MAX_RESULTS: usize = 96;
const MAX_CACHE_BYTES: usize = 8 * 1024 * 1024;

/// A worker-only derived model cache retains the most recent immutable
/// snapshot/view independently of page pointers. A second calculation for
/// that snapshot waits for and reuses the same model.
type DerivedEntry<K, V> = Option<(K, Arc<V>)>;
pub(in crate::extension_host) struct DerivedCache<K, V>(Arc<Mutex<DerivedEntry<K, V>>>);

impl<K, V> Clone for DerivedCache<K, V> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<K, V> Default for DerivedCache<K, V> {
    fn default() -> Self {
        Self(Arc::new(Mutex::new(None)))
    }
}
impl<K: PartialEq, V> DerivedCache<K, V> {
    pub(in crate::extension_host) fn resolve(
        &self,
        key: K,
        compute: impl FnOnce() -> Result<V, String>,
    ) -> Result<Arc<V>, String> {
        let mut cache = self
            .0
            .lock()
            .map_err(|_| "derived query cache unavailable")?;
        if let Some((previous, value)) = cache.as_ref()
            && previous == &key
        {
            return Ok(value.clone());
        }
        let value = Arc::new(compute()?);
        *cache = Some((key, value.clone()));
        Ok(value)
    }
}

type ResultValue = Result<Rc<Value>, String>;
type Work = Box<dyn FnOnce(Cancellation) -> LocalBoxFuture<'static, Result<Value, String>>>;

#[derive(Clone, Default)]
pub(in crate::extension_host) struct Cancellation(Arc<AtomicBool>);

impl Cancellation {
    pub(in crate::extension_host) fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    pub(in crate::extension_host) fn check(&self) -> Result<(), String> {
        if self.is_cancelled() {
            Err("query cancelled".into())
        } else {
            Ok(())
        }
    }

    pub(in crate::extension_host) fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::extension_host) enum Priority {
    Background,
    Visible,
    Interactive,
}

#[derive(Clone, PartialEq, Eq)]
pub(in crate::extension_host) struct Ticket {
    pub owner: String,
    pub id: String,
}

struct Waiter {
    ticket: Option<Ticket>,
    priority: Priority,
    reply: oneshot::Sender<ResultValue>,
}

struct Pending {
    id: u64,
    key: String,
    work: Work,
    waiters: Vec<Waiter>,
    queued: Instant,
}

struct Running {
    id: u64,
    key: String,
    waiters: Vec<Waiter>,
    priority: Priority,
    cancellation: Cancellation,
    started: Instant,
}

struct Cached {
    key: String,
    value: Rc<Value>,
    bytes: usize,
}

#[derive(Default)]
struct Hub {
    next_id: u64,
    pending: VecDeque<Pending>,
    running: Vec<Running>,
    results: VecDeque<Cached>,
    background: bool,
    bytes: usize,
}

#[derive(Clone, Default)]
struct Runtime(Rc<RefCell<Hub>>);

fn runtime() -> Rc<RefCell<Hub>> {
    global::<Runtime>().get_untracked().0
}

/// Clear only reusable result copies. A caller can still receive the result
/// of an admitted job while hidden, but it must not refill the cache.
pub(crate) fn set_background(background: bool) {
    runtime().borrow_mut().set_background(background);
}

fn value_bytes(value: &Value) -> usize {
    std::mem::size_of::<Value>()
        + match value {
            Value::Array(items) => items.iter().map(value_bytes).sum::<usize>(),
            Value::Object(items) => items
                .iter()
                .map(|(key, value)| key.len() + value_bytes(value))
                .sum(),
            Value::String(text) => text.len(),
            _ => 0,
        }
}

impl Hub {
    fn set_background(&mut self, background: bool) {
        self.background = background;
        if background {
            self.results.clear();
            self.bytes = 0;
        }
    }

    fn cached(&mut self, key: &str) -> Option<Rc<Value>> {
        let position = self.results.iter().position(|entry| entry.key == key)?;
        let entry = self.results.remove(position)?;
        let value = entry.value.clone();
        self.results.push_back(entry);
        Some(value)
    }

    fn keep(&mut self, key: String, value: Rc<Value>) {
        let bytes = key.len() + value_bytes(&value);
        if bytes > MAX_CACHE_BYTES {
            return;
        }
        if let Some(position) = self.results.iter().position(|entry| entry.key == key) {
            self.bytes -= self.results.remove(position).unwrap().bytes;
        }
        while self.results.len() >= MAX_RESULTS || self.bytes + bytes > MAX_CACHE_BYTES {
            self.bytes -= self.results.pop_front().expect("cache capacity").bytes;
        }
        self.bytes += bytes;
        self.results.push_back(Cached { key, value, bytes });
    }

    fn enqueue(&mut self, key: String, waiter: Waiter, work: Work, force: bool) {
        if !force && let Some(value) = self.cached(&key) {
            let _ = waiter.reply.send(Ok(value));
        } else if let Some(job) = self
            .running
            .iter_mut()
            .find(|job| job.key == key && !job.cancellation.is_cancelled())
        {
            job.waiters.push(waiter);
        } else if let Some(job) = self.pending.iter_mut().find(|job| job.key == key) {
            job.waiters.push(waiter);
        } else if self.pending.len() >= MAX_PENDING {
            diagnostics::observe("extensions", "failed", "extensions.query_queue_full", None);
            let _ = waiter.reply.send(Err("query queue is full".into()));
        } else {
            self.next_id = self.next_id.wrapping_add(1);
            self.pending.push_back(Pending {
                id: self.next_id,
                key,
                work,
                waiters: vec![waiter],
                queued: Instant::now(),
            });
        }
    }

    fn cancel(&mut self, ticket: &Ticket) {
        let remove = |waiters: &mut Vec<Waiter>| {
            let mut index = 0;
            while index < waiters.len() {
                if waiters[index].ticket.as_ref() == Some(ticket) {
                    let waiter = waiters.swap_remove(index);
                    let _ = waiter.reply.send(Err("query cancelled".into()));
                } else {
                    index += 1;
                }
            }
        };
        for job in &mut self.pending {
            remove(&mut job.waiters);
        }
        self.pending.retain(|job| !job.waiters.is_empty());
        for job in &mut self.running {
            remove(&mut job.waiters);
            if job.waiters.is_empty() {
                job.cancellation.cancel();
            }
        }
    }

    fn start_next(&mut self) -> Option<(u64, Work, Cancellation)> {
        if self.running.len() >= MAX_RUNNING {
            return None;
        }
        let non_interactive = self
            .running
            .iter()
            .filter(|job| job.priority != Priority::Interactive)
            .count();
        let background = self
            .running
            .iter()
            .filter(|job| job.priority == Priority::Background)
            .count();
        let allowed = |priority| match priority {
            Priority::Interactive => true,
            Priority::Visible => non_interactive < MAX_NON_INTERACTIVE,
            Priority::Background => {
                non_interactive < MAX_NON_INTERACTIVE && background < MAX_BACKGROUND
            }
        };
        // Choose the highest eligible lane. For equal priority retain FIFO.
        let mut selected = None;
        for (index, job) in self.pending.iter().enumerate() {
            let Some(priority) = job.waiters.iter().map(|w| w.priority).max() else {
                continue;
            };
            if allowed(priority) && selected.is_none_or(|(_, previous)| priority > previous) {
                selected = Some((index, priority));
            }
        }
        let (index, priority) = selected?;
        let job = self.pending.remove(index)?;
        let cancellation = Cancellation::default();
        let started = Instant::now();
        let waited = started.duration_since(job.queued);
        if waited >= Duration::from_millis(250) {
            diagnostics::observe(
                "extensions",
                "success",
                "extensions.query_wait_slow",
                Some(waited),
            );
        }
        self.running.push(Running {
            id: job.id,
            key: job.key,
            waiters: job.waiters,
            priority,
            cancellation: cancellation.clone(),
            started,
        });
        Some((job.id, job.work, cancellation))
    }

    fn settle(&mut self, id: u64, result: Result<Value, String>) {
        let Some(index) = self.running.iter().position(|job| job.id == id) else {
            return;
        };
        let job = self.running.swap_remove(index);
        if job.cancellation.is_cancelled() {
            return;
        }
        let elapsed = job.started.elapsed();
        match &result {
            Ok(_) if elapsed >= Duration::from_millis(500) => {
                diagnostics::observe(
                    "extensions",
                    "success",
                    "extensions.query_work_slow",
                    Some(elapsed),
                );
            }
            Err(error)
                if !matches!(
                    error.as_str(),
                    "query cancelled"
                        | "query data changed"
                        | "extension changed while the query was queued"
                ) =>
            {
                diagnostics::observe(
                    "extensions",
                    "failed",
                    "extensions.query_failed",
                    Some(elapsed),
                );
            }
            _ => {}
        }
        let result = result.map(Rc::new);
        if !self.background
            && let Ok(value) = &result
        {
            self.keep(job.key, value.clone());
        }
        for waiter in job.waiters {
            let _ = waiter.reply.send(result.clone());
        }
    }
}

fn pump(hub: Rc<RefCell<Hub>>) {
    loop {
        let Some((id, work, cancellation)) = hub.borrow_mut().start_next() else {
            return;
        };
        let hub = hub.clone();
        tasks::spawn_app(async move {
            let result = work(cancellation).await;
            hub.borrow_mut().settle(id, result);
            pump(hub);
        });
    }
}

pub(in crate::extension_host) async fn read(
    key: String,
    ticket: Option<Ticket>,
    priority: Priority,
    force: bool,
    work: Work,
) -> ResultValue {
    let hub = runtime();
    let (reply, receive) = oneshot::channel();
    hub.borrow_mut().enqueue(
        key,
        Waiter {
            ticket,
            priority,
            reply,
        },
        work,
        force,
    );
    pump(hub);
    receive
        .await
        .map_err(|_| "query worker stopped".to_owned())?
}

pub(in crate::extension_host) fn cancel(ticket: &Ticket) {
    runtime().borrow_mut().cancel(ticket);
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::FutureExt;
    use serde_json::json;

    fn waiter(id: &str) -> (Waiter, oneshot::Receiver<ResultValue>) {
        waiter_in(id, Priority::Interactive)
    }

    fn waiter_in(id: &str, priority: Priority) -> (Waiter, oneshot::Receiver<ResultValue>) {
        let (reply, receive) = oneshot::channel();
        (
            Waiter {
                ticket: Some(Ticket {
                    owner: "test".into(),
                    id: id.into(),
                }),
                priority,
                reply,
            },
            receive,
        )
    }

    fn work() -> Work {
        Box::new(|cancel| {
            async move {
                cancel.check()?;
                Ok(json!(42))
            }
            .boxed_local()
        })
    }

    #[test]
    fn shared_work_cancels_individual_waiters_without_cancelling_peers() {
        let mut hub = Hub::default();
        let (first, mut first_result) = waiter("first");
        let (second, mut second_result) = waiter("second");
        hub.enqueue("same".into(), first, work(), false);
        hub.enqueue("same".into(), second, work(), false);
        assert_eq!(hub.pending.len(), 1);
        hub.cancel(&Ticket {
            owner: "test".into(),
            id: "first".into(),
        });
        assert!(first_result.try_recv().unwrap().unwrap().is_err());
        assert_eq!(hub.pending[0].waiters.len(), 1);
        let (id, _, cancel) = hub.start_next().unwrap();
        assert!(!cancel.is_cancelled());
        hub.settle(id, Ok(json!(42)));
        assert_eq!(
            *second_result.try_recv().unwrap().unwrap().unwrap(),
            json!(42)
        );
        let (cached, mut result) = waiter("cached");
        hub.enqueue("same".into(), cached, work(), false);
        assert_eq!(*result.try_recv().unwrap().unwrap().unwrap(), json!(42));
        assert!(hub.pending.is_empty());
    }

    #[test]
    fn cancelled_running_job_keeps_slot_until_exit_and_cannot_publish_or_capture_new_waiters() {
        let mut hub = Hub::default();
        let (old, mut old_result) = waiter("old");
        hub.enqueue("same".into(), old, work(), false);
        let (old_id, _, old_cancel) = hub.start_next().unwrap();
        hub.cancel(&Ticket {
            owner: "test".into(),
            id: "old".into(),
        });
        assert!(old_cancel.check().is_err());
        assert_eq!(hub.running.len(), 1);
        assert!(old_result.try_recv().unwrap().unwrap().is_err());
        let (new, mut new_result) = waiter("new");
        hub.enqueue("same".into(), new, work(), false);
        let (new_id, _, new_cancel) = hub.start_next().unwrap();
        assert_ne!(old_id, new_id);
        assert!(new_cancel.check().is_ok());
        hub.settle(old_id, Ok(json!("obsolete")));
        assert!(hub.cached("same").is_none());
        assert!(new_result.try_recv().unwrap().is_none());
        hub.settle(new_id, Ok(json!("current")));
        assert_eq!(
            *new_result.try_recv().unwrap().unwrap().unwrap(),
            json!("current")
        );
    }

    #[test]
    fn background_drops_results_without_cancelling_or_rewarming_active_reads() {
        let mut hub = Hub::default();
        hub.keep("old".into(), Rc::new(json!(1)));
        let (reader, mut result) = waiter("running");
        hub.enqueue("key".into(), reader, work(), false);
        let (id, _, _) = hub.start_next().unwrap();
        hub.set_background(true);
        assert!(hub.cached("old").is_none());
        hub.settle(id, Ok(json!(2)));
        assert_eq!(*result.try_recv().unwrap().unwrap().unwrap(), json!(2));
        assert!(hub.cached("key").is_none());
        assert_eq!(hub.bytes, 0);
        hub.set_background(false);
        let (reader, _) = waiter("resumed");
        hub.enqueue("key".into(), reader, work(), false);
        let (id, _, _) = hub.start_next().unwrap();
        hub.settle(id, Ok(json!(3)));
        assert_eq!(*hub.cached("key").unwrap(), json!(3));
    }

    #[test]
    fn large_and_background_queries_leave_capacity_for_interactions() {
        let mut hub = Hub::default();
        for (key, priority) in [
            ("background1", Priority::Background),
            ("background2", Priority::Background),
            ("visible1", Priority::Visible),
            ("visible2", Priority::Visible),
        ] {
            let (waiter, _) = waiter_in(key, priority);
            hub.enqueue(key.into(), waiter, work(), false);
        }
        let (visible, _, _) = hub.start_next().unwrap();
        let (_, _, _) = hub.start_next().unwrap();
        assert!(hub.start_next().is_none());
        assert!(
            hub.running
                .iter()
                .all(|job| job.priority == Priority::Visible)
        );
        let (waiter, _) = waiter("tap");
        hub.enqueue("tap".into(), waiter, work(), false);
        let (tap, _, _) = hub.start_next().unwrap();
        assert_eq!(
            hub.running.iter().find(|job| job.id == tap).unwrap().key,
            "tap"
        );
        hub.settle(visible, Ok(json!(1)));
        let (_, _, _) = hub.start_next().unwrap();
        assert!(hub.start_next().is_none());
        assert_eq!(
            hub.running
                .iter()
                .filter(|job| job.priority == Priority::Background)
                .count(),
            1
        );
    }

    #[test]
    fn result_cache_is_bounded_and_cancelled_pending_work_is_removed() {
        let mut hub = Hub::default();
        for i in 0..MAX_RESULTS * 2 {
            hub.keep(i.to_string(), Rc::new(json!("x")));
        }
        assert_eq!(hub.results.len(), MAX_RESULTS);
        assert!(hub.cached("0").is_none());
        hub.keep("large".into(), Rc::new(json!("x".repeat(MAX_CACHE_BYTES))));
        assert!(hub.cached("large").is_none());
        let (request, mut result) = waiter("cancelled");
        hub.enqueue("fresh".into(), request, work(), false);
        hub.cancel(&Ticket {
            owner: "test".into(),
            id: "cancelled".into(),
        });
        assert!(hub.pending.is_empty());
        assert!(result.try_recv().unwrap().unwrap().is_err());
    }
}
