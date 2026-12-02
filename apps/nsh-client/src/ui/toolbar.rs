//! Unified top-bar and corner action controls: light-surface circles, pills
//! and multi-action clusters that echo the floating dock's precision while
//! staying calm above scrolling content.

use std::rc::Rc;

use nsh_base::{ButtonElement, button};
use nsh_core::prelude::*;

use super::{
    Lift, Typo,
    icons::{Icon, icon},
    surface::HAIRLINE,
    theme::{Type, color, motion, shadow, size},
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

fn vertical_slop() -> EdgeInsets {
    EdgeInsets {
        top: px(BAR_SLOP),
        right: px(0.0),
        bottom: px(BAR_SLOP),
        left: px(0.0),
    }
}

/// A compact 40 pt (48 pt touch) light-surface pill button for a single named
/// page-header action (for example Assets' Manage button).
pub struct ToolbarPill {
    glyph: Option<Icon>,
    label: Label,
    a11y: Option<Label>,
}

impl ToolbarPill {
    pub fn new(label: impl Fn() -> SharedString + 'static) -> Self {
        Self {
            glyph: None,
            label: Rc::new(label),
            a11y: None,
        }
    }

    pub fn icon(mut self, glyph: Icon) -> Self {
        self.glyph = Some(glyph);
        self
    }

    pub fn accessibility_label(mut self, label: impl Fn() -> SharedString + 'static) -> Self {
        self.a11y = Some(Rc::new(label));
        self
    }

    pub fn on_press(self, press: impl Fn() + 'static) -> ButtonElement {
        let Self { glyph, label, a11y } = self;
        let scale = animated_value(1.0);
        let a11y_label = a11y.unwrap_or_else(|| label.clone());
        toolbar_surface(
            button()
                .accessibility_label(move || Some(a11y_label()))
                .on_press_down(move || press_motion(scale, true, motion::PRESS_SCALE))
                .on_press_up(move || press_motion(scale, false, motion::PRESS_SCALE))
                .on_press(press)
                .bind_scale(&scale)
                .min_h(px(BAR_CONTROL))
                .hit_slop(vertical_slop())
                .px(px(14.0))
                .flex_row()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .rounded_full()
                .transition_colors()
                .duration(motion::INSTANT)
                .hover(|s| s.bg(color::SURFACE_2))
                .active(|s| s.bg(color::SUNKEN))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK)),
        )
        .child(glyph.map(|g| icon(g, 16.0, color::BODY)))
        .child(
            text(move || label())
                .typo(Type::Subhead)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color::INK)
                .number_of_lines(1),
        )
    }
}

/// A shared light-surface capsule joining two or more related header actions
/// separated by crisp 0.5 pt vertical hairlines. Scales cleanly across pages
/// without scattering loose ghost controls across the top-right corner.
pub fn toolbar_cluster(items: Vec<AnyElement>) -> View {
    toolbar_surface(
        view()
            .flex_row()
            .items_center()
            .min_h(px(BAR_CONTROL))
            .rounded_full()
            .overflow_hidden(),
    )
    .children(items.into_iter().enumerate().map(|(index, item)| {
        view()
            .flex_row()
            .items_center()
            .child((index > 0).then(|| {
                view()
                    .w(px(HAIRLINE))
                    .h(px(18.0))
                    .bg(color::LINE)
                    .accessibility_elements_hidden(true)
            }))
            .child(item)
    }))
}

/// An icon-only segment inside a [`toolbar_cluster`].
pub fn cluster_icon(
    glyph: Icon,
    label: impl Fn() -> SharedString + 'static,
    press: impl Fn() + 'static,
) -> AnyElement {
    button()
        .on_press(press)
        .accessibility_label(move || Some(label()))
        .min_w(px(42.0))
        .min_h(px(BAR_CONTROL))
        .hit_slop(vertical_slop())
        .px(px(11.0))
        .items_center()
        .justify_center()
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(color::SURFACE_2))
        .active(|s| s.bg(color::SUNKEN))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK))
        .child(icon(glyph, 18.0, color::INK))
        .into_element()
}

/// A labelled (optionally icon + text) segment inside a [`toolbar_cluster`].
pub fn cluster_action(
    glyph: Option<Icon>,
    label: impl Fn() -> SharedString + 'static,
    disabled: Option<Rc<dyn Fn() -> bool>>,
    press: impl Fn() + 'static,
) -> AnyElement {
    let is_disabled = move || disabled.as_ref().is_some_and(|d| d());
    button()
        .disabled(is_disabled)
        .on_press(press)
        .min_h(px(BAR_CONTROL))
        .hit_slop(vertical_slop())
        .px(px(13.0))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(color::SURFACE_2))
        .active(|s| s.bg(color::SUNKEN))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK))
        .disabled_style(|s| s.opacity(0.35))
        .child(glyph.map(|g| icon(g, 16.0, color::BODY)))
        .child(
            text(label)
                .typo(Type::Subhead)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color::INK)
                .number_of_lines(1),
        )
        .into_element()
}
