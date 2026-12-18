//! Unified top-bar and corner action controls.

use std::rc::Rc;

use nsh_base::{ButtonElement, button};
use nsh_core::{TransformOrigin, prelude::*};

use super::{
    Type, Typo,
    button::press_motion,
    icons::{Icon, icon},
    theme::{motion, size},
};

/// Ignore small reversals between the two thresholds.
pub fn title_compaction(offset: f32) -> Option<bool> {
    if offset >= 32.0 {
        Some(true)
    } else if offset <= 16.0 {
        Some(false)
    } else {
        None
    }
}

/// Keep the title's measured line and its neighbours fixed. A restored
/// page snaps to its own scale; only scrolling the same page animates.
pub fn reading_title<K: Copy + PartialEq + 'static>(
    heading: nsh_core::element::Text,
    state: impl Fn() -> (K, bool) + 'static,
) -> nsh_core::element::Text {
    let ratio = Type::PageTitle.metrics().0 / Type::LargeTitle.metrics().0;
    let state = computed(state);
    let (page, compact) = state.get_untracked();
    let previous = stored((page, compact));
    let size = move |small| if small { ratio } else { 1.0 };
    let scale = animated_value(size(compact));
    effect(move || {
        let (page, compact) = state.get();
        let target = size(compact);
        let (last, was_compact) = previous.replace((page, compact));
        if reduce_motion() || last != page || compact == was_compact {
            scale.set(target);
        } else {
            scale.timing(target, motion::REFLOW, motion::SETTLE);
        }
    });
    heading
        .typo(Type::LargeTitle)
        .transform_origin(TransformOrigin {
            x: px(0.0).into(),
            ..TransformOrigin::CENTER
        })
        .bind_scale(&scale)
}

/// Visual height of toolbar controls; hit slop preserves the 48 pt touch target.
pub const BAR_CONTROL: f32 = 40.0;
const BAR_SLOP: f32 = (size::TOUCH - BAR_CONTROL) / 2.0;

type Label = Rc<dyn Fn() -> SharedString>;

/// A circular 40 pt (48 pt touch) translucent icon button for page headers.
pub struct ToolbarIcon {
    glyph: Icon,
    label: Label,
}

impl ToolbarIcon {
    pub fn new(glyph: Icon, label: impl Fn() -> SharedString + 'static) -> Self {
        Self {
            glyph,
            label: Rc::new(label),
        }
    }

    pub fn on_press(self, press: impl Fn() + 'static) -> ButtonElement {
        let Self { glyph, label } = self;
        let scale = animated_value(1.0);
        let control = button()
            .accessibility_label(move || Some(label()))
            .on_press_down(move || press_motion(scale, true, motion::PRESS_SCALE_ICON))
            .on_press_up(move || press_motion(scale, false, motion::PRESS_SCALE_ICON))
            .on_press(press)
            .bind_scale(&scale)
            .size(px(BAR_CONTROL))
            .hit_slop(EdgeInsets::all(px(BAR_SLOP)))
            .items_center()
            .justify_center()
            .rounded_full()
            .style_with(super::material::toolbar)
            .transition_colors()
            .duration(motion::INSTANT)
            .hover(|s| s.bg(|| super::theme::active().surface_2))
            .active(|s| s.bg(|| super::theme::active().sunken))
            .focus_visible(|s| {
                s.outline(px(2.0))
                    .outline_color(|| super::theme::active().ink)
            });
        control.child(icon(glyph, 19.0, || super::theme::active().ink))
    }
}
