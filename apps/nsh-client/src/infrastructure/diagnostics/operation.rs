//! Correlates admitted operations across async suspension points; never uses
//! owner, record, extension or transaction identifiers as diagnostic IDs.

use std::{
    cell::RefCell,
    collections::{BTreeMap, btree_map::Entry},
    time::{Duration, Instant},
};

use super::{emit, new_trace};

#[derive(Clone)]
pub(crate) struct Operation {
    module: &'static str,
    reason: &'static str,
    trace: String,
    start: Instant,
}

impl Operation {
    pub(crate) fn start(module: &'static str, reason: &'static str) -> Self {
        let operation = Self {
            module,
            reason,
            trace: new_trace(),
            start: Instant::now(),
        };
        operation.stage("started", reason);
        operation
    }

    pub(crate) fn trace_id(&self) -> Option<&str> {
        (!self.trace.is_empty()).then_some(self.trace.as_str())
    }

    pub(crate) fn stage(&self, outcome: &'static str, reason: &'static str) {
        emit(
            self.module,
            event(outcome),
            outcome,
            Some(reason),
            self.trace_id(),
            None,
            None,
            None,
        );
    }

    pub(crate) fn finish(self, outcome: &'static str) {
        let reason = self.reason;
        self.finish_as(outcome, reason);
    }

    pub(crate) fn finish_as(self, outcome: &'static str, reason: &'static str) {
        emit(
            self.module,
            event(outcome),
            outcome,
            Some(reason),
            self.trace_id(),
            Some(u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)),
            None,
            None,
        );
    }
}

fn event(outcome: &str) -> &'static str {
    match outcome {
        "started" => "operation.started",
        "cancelled" => "operation.cancelled",
        "skipped" => "operation.skipped",
        _ => "operation.finished",
    }
}

/// Repeated observations from hot host boundaries share a fixed per-code
/// budget. No new timer or writer task is created for suppressed observations.
const SAMPLE_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Default)]
struct ObservationBudget(BTreeMap<&'static str, Observation>);

struct Observation {
    emitted_at: Instant,
    count: u32,
    longest_ms: Option<u64>,
}

impl ObservationBudget {
    fn take(
        &mut self,
        reason: &'static str,
        duration_ms: Option<u64>,
        now: Instant,
    ) -> Option<(Option<u64>, u32)> {
        match self.0.entry(reason) {
            Entry::Vacant(value) => {
                value.insert(Observation {
                    emitted_at: now,
                    count: 0,
                    longest_ms: None,
                });
                Some((duration_ms, 1))
            }
            Entry::Occupied(mut value) => {
                let observation = value.get_mut();
                observation.count = observation.count.saturating_add(1).min(1_000_000);
                observation.longest_ms = observation.longest_ms.max(duration_ms);
                if now.duration_since(observation.emitted_at) < SAMPLE_INTERVAL {
                    return None;
                }
                observation.emitted_at = now;
                let sample = (observation.longest_ms.take(), observation.count);
                observation.count = 0;
                Some(sample)
            }
        }
    }
}

thread_local! {
    static OBSERVATIONS: RefCell<ObservationBudget> = RefCell::new(ObservationBudget::default());
}

/// Count occurrences since the previous emission and retain their maximum
/// duration. A later observation advances the sample; idle time does not wake
/// the app merely to flush counts. Reasons are fixed and globally unique.
pub(crate) fn observe(
    module: &'static str,
    outcome: &'static str,
    reason: &'static str,
    duration: Option<Duration>,
) {
    let duration_ms =
        duration.map(|duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX));
    let sample = OBSERVATIONS.with(|budget| {
        budget
            .borrow_mut()
            .take(reason, duration_ms, Instant::now())
    });
    if let Some((duration_ms, count)) = sample {
        emit(
            module,
            event(outcome),
            outcome,
            Some(reason),
            None,
            duration_ms,
            Some(count),
            None,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observations_are_bounded_and_keep_the_largest_duration() {
        let mut budget = ObservationBudget::default();
        let start = Instant::now();
        assert_eq!(budget.take("slow", Some(100), start), Some((Some(100), 1)));
        assert_eq!(
            budget.take("slow", Some(2000), start + Duration::from_secs(1)),
            None
        );
        assert_eq!(
            budget.take("slow", Some(750), start + Duration::from_secs(5)),
            None
        );
        assert_eq!(budget.take("failed", None, start), Some((None, 1)));
        assert_eq!(
            budget.take("slow", Some(300), start + SAMPLE_INTERVAL),
            Some((Some(2000), 3))
        );
        assert_eq!(
            budget.take("slow", Some(100), start + SAMPLE_INTERVAL * 2),
            Some((Some(100), 1))
        );
    }
}
