//! Unified top-bar and corner action controls.

use std::rc::Rc;

use nsh_base::{ButtonElement, button};
use nsh_core::prelude::*;

use super::{
    Lift,
    icons::{Icon, icon},
    surface::HAIRLINE,
    theme::{color, motion, shadow, size},
};

/// Visual height of toolbar controls; hit slop preserves the 48 pt touch target.
pub const BAR_CONTROL: f32 = 40.0;
const BAR_SLOP: f32 = (size::TOUCH - BAR_CONTROL) / 2.0;

type Label = Rc<dyn Fn() -> SharedString>;

fn press_motion(scale: nsh_core::element::AnimatedValue, down: bool, pressed: f32) {
    if reduce_motion() {
        scale.set(1.0);
    } else {
        scale.spring(if down { pressed } else { 1.0 }, motion::PRESS);
    }
}

/// Shared light-surface material for top-bar controls: white with hairline edge
/// and subtle contact shadow in light mode; lifted tone with hairline edge in dark.
fn toolbar_surface<E: Styled + Lift>(element: E) -> E {
    element
        .bg(color::SURFACE)
        .border(px(HAIRLINE))
        .border_color(color::LINE)
        .lift(&shadow::CONTACT)
        .dark(|s| s.bg(color::SURFACE_2).border_color(color::LINE))
}

/// A circular 40 pt (48 pt touch) light-surface icon button for page headers.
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
        toolbar_surface(
            button()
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
                .transition_colors()
                .duration(motion::INSTANT)
                .hover(|s| s.bg(color::SURFACE_2))
                .active(|s| s.bg(color::SUNKEN))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK)),
        )
        .child(icon(glyph, 19.0, color::INK))
    }
}
