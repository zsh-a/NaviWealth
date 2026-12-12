//! A bounded keyboard-show performance sample, only while the owner has
//! enabled the shared detailed diagnostics mode. No text or layout values
//! are retained, and no frames are sampled in standard mode.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use nsh_core::prelude::*;

use crate::infrastructure::diagnostics;

const SAMPLE: Duration = Duration::from_millis(700);
const MAX_FRAMES: usize = 256;

#[derive(Default)]
struct Sample {
    trace: String,
    height_changes: u32,
    window_changes: u32,
    inset_changes: u32,
}

type ActiveSample = Rc<RefCell<Option<Sample>>>;

/// The app root installs reactive observers once. Only an explicitly enabled
/// detailed keyboard recording starts the finite frame sampler.
pub fn track() {
    let sample: ActiveSample = Rc::default();
    let previous = Cell::new(0.0);
    let keyboard_sample = sample.clone();
    effect(move || {
        let height = keyboard_height().0;
        let before = previous.replace(height);
        if before == height {
            return;
        }
        if let Some(active) = keyboard_sample.borrow_mut().as_mut() {
            active.height_changes += 1;
            return;
        }
        if before == 0.0 && height > 0.0 && diagnostics::detailed("keyboard") {
            let trace = diagnostics::new_trace();
            if !diagnostics::valid_trace(&trace) {
                return;
            }
            *keyboard_sample.borrow_mut() = Some(Sample {
                trace: trace.clone(),
                height_changes: 1,
                ..Sample::default()
            });
            spawn(sample_frames(keyboard_sample.clone(), trace));
        }
    });
    let window_sample = sample.clone();
    let first = Cell::new(true);
    effect(move || {
        let _ = window();
        if !first.replace(false)
            && let Some(active) = window_sample.borrow_mut().as_mut()
        {
            active.window_changes += 1;
        }
    });
    let inset_sample = sample.clone();
    let first = Cell::new(true);
    effect(move || {
        let _ = safe_area();
        if !first.replace(false)
            && let Some(active) = inset_sample.borrow_mut().as_mut()
        {
            active.inset_changes += 1;
        }
    });
    effect(move || {
        if lifecycle() != nsh_core::platform::Lifecycle::Active {
            sample.borrow_mut().take();
        }
    });
}

fn sample_current(sample: &ActiveSample, trace: &str) -> bool {
    sample
        .borrow()
        .as_ref()
        .is_some_and(|active| active.trace == trace)
}

fn take_sample(sample: &ActiveSample, trace: &str) -> Option<Sample> {
    if sample_current(sample, trace) {
        sample.borrow_mut().take()
    } else {
        None
    }
}

#[derive(Debug, PartialEq)]
struct FrameStats {
    frames: u32,
    late: u32,
    worst_ms: u64,
    refresh_ms: Option<u64>,
}

fn frame_stats(intervals: &[Duration]) -> FrameStats {
    let refresh = intervals
        .iter()
        .copied()
        .filter(|dt| *dt >= Duration::from_millis(4))
        .min();
    let threshold = refresh
        .unwrap_or(Duration::from_micros(16_667))
        .mul_f32(1.5);
    let rounded_ms = |dt: Duration| dt.as_secs_f64().mul_add(1000.0, 0.5) as u64;
    FrameStats {
        frames: intervals.len() as u32,
        late: intervals.iter().filter(|dt| **dt > threshold).count() as u32,
        worst_ms: intervals.iter().copied().max().map_or(0, rounded_ms),
        refresh_ms: refresh.map(rounded_ms),
    }
}

async fn sample_frames(sample: ActiveSample, trace: String) {
    let start: Instant = next_frame().await;
    let mut last = start;
    let mut intervals = Vec::with_capacity(128);
    while last.duration_since(start) < SAMPLE && intervals.len() < MAX_FRAMES {
        if !sample_current(&sample, &trace) || !diagnostics::detailed("keyboard") {
            take_sample(&sample, &trace);
            return;
        }
        let now = next_frame().await;
        intervals.push(now.duration_since(last));
        last = now;
    }
    let Some(active) = take_sample(&sample, &trace) else {
        return;
    };
    if !diagnostics::detailed("keyboard") {
        return;
    }
    let stats = frame_stats(&intervals);
    let report = |reason, duration, count| {
        diagnostics::emit(
            "keyboard",
            "keyboard.sample",
            "success",
            Some(reason),
            Some(&trace),
            duration,
            count,
            None,
        );
    };
    report("keyboard.frames", None, Some(stats.frames));
    report("keyboard.late_frames", None, Some(stats.late));
    report("keyboard.worst_frame", Some(stats.worst_ms), None);
    if let Some(refresh) = stats.refresh_ms {
        report("keyboard.refresh_interval", Some(refresh), None);
    }
    report("keyboard.height_changes", None, Some(active.height_changes));
    report("keyboard.window_changes", None, Some(active.window_changes));
    report("keyboard.inset_changes", None, Some(active.inset_changes));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_summary_counts_late_frames_against_observed_refresh() {
        let intervals = [16, 17, 40, 16].map(Duration::from_millis);
        assert_eq!(
            frame_stats(&intervals),
            FrameStats {
                frames: 4,
                late: 1,
                worst_ms: 40,
                refresh_ms: Some(16)
            }
        );
        assert_eq!(
            frame_stats(&[]),
            FrameStats {
                frames: 0,
                late: 0,
                worst_ms: 0,
                refresh_ms: None
            }
        );
    }
}
