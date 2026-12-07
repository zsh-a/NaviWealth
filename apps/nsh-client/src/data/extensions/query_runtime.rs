//! One app-owned query queue and byte-bounded result cache. Every consumer
//! holds its own validated capability lease; only equivalent projections share
//! a job. Running native work retains its permit until it really completes.

use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::Rc,
    sync::{Arc, Mutex},
};

use futures::{channel::oneshot, future::LocalBoxFuture};
use nsh_core::prelude::*;
use serde_json::Value;

use crate::data::tasks;

const MAX_RUNNING: usize = 3;
const MAX_PENDING: usize = 64;
const MAX_RESULTS: usize = 96;
const MAX_CACHE_BYTES: usize = 8 * 1024 * 1024;

/// A worker-only derived model cache retains the most recent immutable
/// snapshot/view independently of page pointers. A second calculation for
/// that snapshot waits for and reuses the same model.
type DerivedEntry<K, V> = Option<(K, Arc<V>)>;
pub(super) struct DerivedCache<K, V>(Arc<Mutex<DerivedEntry<K, V>>>);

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
    pub(super) fn resolve(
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
type Work = Box<dyn FnOnce() -> LocalBoxFuture<'static, Result<Value, String>>>;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Ticket {
    pub owner: String,
    pub id: String,
}

struct Waiter {
    ticket: Option<Ticket>,
    reply: oneshot::Sender<ResultValue>,
}

struct Pending {
    key: String,
    work: Work,
    waiters: Vec<Waiter>,
}

struct Running {
    key: String,
    waiters: Vec<Waiter>,
}

struct Cached {
    key: String,
    value: Rc<Value>,
    bytes: usize,
}

#[derive(Default)]
struct Hub {
    pending: VecDeque<Pending>,
    running: Vec<Running>,
    results: VecDeque<Cached>,
    bytes: usize,
}

#[derive(Clone, Default)]
struct Runtime(Rc<RefCell<Hub>>);

fn runtime() -> Rc<RefCell<Hub>> {
    global::<Runtime>().get_untracked().0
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
        } else if let Some(job) = self.running.iter_mut().find(|job| job.key == key) {
            job.waiters.push(waiter);
        } else if let Some(job) = self.pending.iter_mut().find(|job| job.key == key) {
            job.waiters.push(waiter);
        } else if self.pending.len() >= MAX_PENDING {
            let _ = waiter.reply.send(Err("query queue is full".into()));
        } else {
            self.pending.push_back(Pending {
                key,
                work,
                waiters: vec![waiter],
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
        }
    }

    fn settle(&mut self, key: String, result: Result<Value, String>) {
        let Some(index) = self.running.iter().position(|job| job.key == key) else {
            return;
        };
        let job = self.running.swap_remove(index);
        let result = result.map(Rc::new);
        if let Ok(value) = &result {
            self.keep(key, value.clone());
        }
        for waiter in job.waiters {
            let _ = waiter.reply.send(result.clone());
        }
    }
}

fn pump(hub: Rc<RefCell<Hub>>) {
    loop {
        let job = {
            let mut state = hub.borrow_mut();
            if state.running.len() >= MAX_RUNNING {
                return;
            }
            let Some(job) = state.pending.pop_front() else {
                return;
            };
            state.running.push(Running {
                key: job.key.clone(),
                waiters: job.waiters,
            });
            (job.key, job.work)
        };
        let hub = hub.clone();
        tasks::spawn_app(async move {
            let result = job.1().await;
            hub.borrow_mut().settle(job.0, result);
            pump(hub);
        });
    }
}

pub(super) async fn read(
    key: String,
    ticket: Option<Ticket>,
    force: bool,
    work: Work,
) -> ResultValue {
    let hub = runtime();
    let (reply, receive) = oneshot::channel();
    hub.borrow_mut()
        .enqueue(key, Waiter { ticket, reply }, work, force);
    pump(hub);
    receive
        .await
        .map_err(|_| "query worker stopped".to_owned())?
}

pub(super) fn cancel(ticket: &Ticket) {
    runtime().borrow_mut().cancel(ticket);
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::FutureExt;
    use serde_json::json;

    fn waiter(id: &str) -> (Waiter, oneshot::Receiver<ResultValue>) {
        let (reply, receive) = oneshot::channel();
        (
            Waiter {
                ticket: Some(Ticket {
                    owner: "test".into(),
                    id: id.into(),
                }),
                reply,
            },
            receive,
        )
    }

    fn work() -> Work {
        Box::new(|| async { Ok(json!(42)) }.boxed_local())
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
        let pending = hub.pending.pop_front().unwrap();
        hub.running.push(Running {
            key: pending.key,
            waiters: pending.waiters,
        });
        hub.settle("same".into(), Ok(json!(42)));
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
