//! Emit at the interaction boundary, never from reactive updates. A save
//! reports its outcome instead of also playing the primary button impact.
use std::time::{Duration, Instant};

use nsh_core::{Haptic, HapticImpact, prelude::*};

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Clone, Copy, Default, PartialEq)]
enum Motor {
    None,
    Basic,
    Amplitude,
    #[default]
    Tick,
}

#[cfg(target_os = "android")]
pub(crate) async fn detect_motor() {
    let result = host_call("haptics.motor", serde_json::Value::Null).await;
    global::<Motor>().set(match result.as_ref().ok().and_then(|v| v.as_str()) {
        Some("none") => Motor::None,
        Some("tick") => Motor::Tick,
        Some("amplitude") => Motor::Amplitude,
        _ => Motor::Basic,
    });
}

pub(crate) fn selection() {
    haptic(Haptic::Selection);
}

/// A basic motor makes a long buzz out of a rapid series of ticks. Keep
/// single threshold and outcome cues on those devices, but skip the series.
pub(crate) fn detent() {
    let motor = global::<Motor>().get_untracked();
    let minimum = match motor {
        Motor::Tick => 80,
        Motor::Amplitude => 140,
        Motor::Basic | Motor::None => return,
    };
    #[derive(Clone, Default, PartialEq)]
    struct Last(Option<Instant>);
    let last = global::<Last>();
    let now = Instant::now();
    if last
        .get_untracked()
        .0
        .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(minimum))
    {
        last.set(Last(Some(now)));
        selection();
    }
}

pub(crate) fn threshold() {
    haptic(Haptic::Impact(HapticImpact::Soft));
}

pub(crate) fn impact() {
    haptic(Haptic::Impact(HapticImpact::Light));
}

pub(crate) fn outcome(success: bool) {
    haptic(Haptic::Notification(if success {
        HapticNotification::Success
    } else {
        HapticNotification::Error
    }));
}
