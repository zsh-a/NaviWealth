//! Emit at the interaction boundary, never from reactive updates. A save
//! reports its outcome instead of also playing the primary button impact.
use std::time::{Duration, Instant};

use nsh_core::{Haptic, HapticImpact, prelude::*};

pub(crate) fn selection() {
    haptic(Haptic::Selection);
}

/// Rate limit only this control's drag ticks, never taps or save outcomes.
pub(crate) fn drag_tick() -> impl Fn() + Copy {
    let last = stored(None::<Instant>);
    move || {
        let now = Instant::now();
        if last
            .get()
            .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(80))
        {
            last.replace(Some(now));
            selection();
        }
    }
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
