//! Surfaces: cards as objects on the one plane (a white face and a
//! hairline edge, no lift), their rows and hairlines, and section headers.

use nsh_base::{ButtonElement, button};
use nsh_core::{TransformKind, prelude::*};

use super::{
    Typo,
    icons::{Icon, icon},
    theme::{Type, motion, radius, space},
};

/// The tab pages' light field (V5): soft elliptical lights over the canvas, each tab its own
/// pair, painted behind content and never interactive. The four radial lights
/// use the prototype's final palette and full-page fall-off.
fn light_field() -> View {
    light_field_using(|| super::theme::active_fields().reading)
}

/// The shared material viewport for native and extension pages. Place the
/// live sample immediately above the field and before scroll content so
/// in-flow glass faces never capture one another.
pub fn viewport() -> View {
    viewport_with_field(light_field())
}

/// Home supplies its own animated light field while the material plane
/// remains identical to a pushed page.
pub(crate) fn viewport_with_field(field: impl IntoElement) -> View {
    view()
        .flex_1()
        .bg(|| super::theme::active().canvas)
        .child(field)
        .child(super::material::shared_backdrop())
}

/// One fixed palette, composited by the home during a tab transition.
pub(crate) fn light_field_for(tab: crate::shell::nav::Tab) -> View {
    light_field_using(move || super::theme::active_fields().for_tab(tab))
}

fn light_field_using(palette: impl Fn() -> (AdaptiveColor, AdaptiveColor) + 'static) -> View {
    use nsh_core::canvas::CanvasGradient;
    let size = signal((0.0_f32, 0.0_f32));
    let paint = move || {
        let (w, h) = size.get();
        let (l1, l2) = palette();
        // (center x, center y, radius x, radius y) as fractions of the page, the light,
        // its strength and where it has faded out.
        let lights = [
            (0.82, 0.0, 0.95, 0.44, l1, 1.0, 0.72),
            (-0.04, 0.32, 0.72, 0.38, l2, 1.0, 0.72),
            (0.18, 0.96, 0.90, 0.42, l2, 0.50, 0.74),
            (1.04, 0.82, 0.70, 0.34, l1, 0.35, 0.72),
        ];
        let mut p = Painter::new();
        if crate::features::settings::preferences::theme()
            == crate::features::settings::preferences::Theme::Iris
            || w <= 0.0
            || h <= 0.0
        {
            return p;
        }
        for (cx, cy, rx, ry, light, strength, fade) in lights {
            let full = nsh_core::prelude::color(light);
            let tint = full.opacity(strength);
            let clear = full.opacity(0.0);
            let gradient = CanvasGradient::radial(
                point(px(0.0), px(0.0)),
                px(0.0),
                point(px(0.0), px(0.0)),
                px(1.0),
            )
            .add_color_stop(Percentage(0.0), tint)
            .add_color_stop(Percentage(fade), clear)
            .add_color_stop(Percentage(1.0), clear);
            let (sx, sy) = ((rx * w).max(1.0), (ry * h).max(1.0));
            p = p
                .save()
                .translate(cx * w, cy * h)
                .scale(sx, sy)
                .fill_style(gradient)
                .fill_rect(
                    -cx * w / sx - 1.0,
                    -cy * h / sy - 1.0,
                    w / sx + 2.0,
                    h / sy + 2.0,
                )
                .restore();
        }
        p
    };
    view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .on_layout(move |b: &Bounds<Points>| {
            let next = (b.size.width.0, b.size.height.0);
            if size.get_untracked() != next {
                size.set(next);
            }
        })
        .child(canvas(paint).absolute().inset_0())
}

/// Keep the first tap on a control actionable while an editor has focus.
/// Tapping the background or dragging still dismisses the software keyboard.
pub fn form_scroll() -> Scroll {
    scroll()
        .keyboard_taps(KeyboardTaps::Handled)
        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
}

/// A hairline's thickness.
pub const HAIRLINE: f32 = 0.5;

/// A card on the viewport or sheet's sampled plane. Groups of figures do
/// not take one; they lie on the canvas, divided by space and hairlines.
pub fn card() -> View {
    super::material::glass_card_face(
        view()
            .rounded(px(radius::CARD))
            .border_curve(BorderCurve::Continuous),
    )
}

/// A hairline between rows, with the same inset at both edges.
pub fn hairline(inset: f32) -> View {
    // Subpixel layout can round every other separator down to zero at 1×.
    view()
        .h(|| px(HAIRLINE.max(pixel_ratio().recip())))
        .flex_shrink_0()
        .mx(px(inset))
        .bg(|| super::theme::active().line)
}

/// A hairline with independent leading and trailing insets (for aligning
/// row dividers to icon-prefixed titles).
pub fn inset_hairline(left: f32, right: f32) -> View {
    view()
        .h(|| px(HAIRLINE.max(pixel_ratio().recip())))
        .flex_shrink_0()
        .ml(px(left))
        .mr(px(right))
        .bg(|| super::theme::active().line)
}

/// A section's title, a header for screen readers, with an optional
/// trailing element on the same line.
pub fn section_header(
    title: impl IntoReactive<SharedString>,
    trailing: Option<AnyElement>,
) -> View {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .min_h(px(36.0))
        .gap_3()
        .child(
            text(title)
                .typo(Type::Headline)
                .text_color(|| super::theme::active().ink)
                .role(AccessibilityRole::Header),
        )
        .child(trailing)
}

/// A pressable row inside a card: it fills the card's width and darkens
/// while pressed.
pub fn row_button(press: impl Fn() + 'static) -> ButtonElement {
    button()
        .on_press(press)
        .flex_row()
        .items_center()
        .gap_3()
        .min_h(px(56.0))
        .px(px(space::CARD))
        .py_2()
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(|| super::theme::active().surface_2))
        .active(|s| s.bg(|| super::theme::active().sunken))
        .focus_visible(|s| s.bg(|| super::theme::active().surface_2))
}

/// A row that shows or hides the content under it; its chevron turns as
/// it opens.
pub fn disclosure(open: Signal<bool>, label: impl Fn() -> SharedString + 'static) -> ButtonElement {
    button()
        .on_press(move || open.update(|open| *open = !*open))
        .flex_row()
        .items_center()
        .justify_between()
        .min_h(px(48.0))
        .rounded(px(radius::BADGE))
        .focus_visible(|s| {
            s.outline(px(2.0))
                .outline_color(|| super::theme::active().ink)
        })
        .active(|s| s.opacity(0.7))
        .child(
            text(label)
                .typo(Type::Headline)
                .text_color(|| super::theme::active().ink),
        )
        .child(disclosure_chevron(open))
}

pub fn disclosure_chevron(open: Signal<bool>) -> impl IntoElement {
    let angle = animated_value(if untracked(|| open.get()) {
        std::f32::consts::PI
    } else {
        0.0
    });
    effect(move || {
        let target = if open.get() {
            std::f32::consts::PI
        } else {
            0.0
        };
        if untracked(reduce_motion) {
            angle.set(target);
        } else {
            angle.timing(target, motion::FAST, motion::SETTLE);
        }
    });
    view()
        .bind_transform(TransformKind::Rotate, &angle)
        .child(icon(Icon::ChevronDown, 18.0, || {
            super::theme::active().muted
        }))
}

/// A quiet label above a group of settings.
pub fn group_label(title: impl IntoReactive<SharedString>) -> impl IntoElement {
    text(title)
        .typo(Type::Subhead)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(|| super::theme::active().muted)
        .px_1()
        .role(AccessibilityRole::Header)
}

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, sync::mpsc, time::Duration};

    use nsh_core::MountItem;
    use nsh_engine::EngineConfig;

    use crate::ui::{Btn, IconBtn, Variant, material, toolbar::ToolbarIcon};

    use super::*;

    #[component]
    fn MaterialFixture() -> impl IntoElement {
        viewport_with_field(
            view()
                .absolute()
                .inset_0()
                .bg(|| crate::ui::theme::active().surface),
        )
        .children((0..12).map(|_| {
            card().child(card().child(Btn::tonal().label(|| "Action".into()).on_press(|| {})))
        }))
        .child(ToolbarIcon::new(Icon::ChevronLeft, || "Back".into()).on_press(|| {}))
        // These surfaces intentionally intersect moving or unrelated
        // foreground content, unlike the cards above.
        .child(material::date_band(view().h(px(32.0))))
        .child(material::glass_float(view().h(px(32.0))))
        // The dock's bar and Agent button are disjoint local captures;
        // its selection lens never recaptures the bar's backdrop.
        .child(material::dock_face(view().h(px(56.0))).child(material::dock_lens(view())))
        .child(material::dock_action(view().size(px(52.0))))
        .child(
            IconBtn::new(Icon::ChevronLeft, || "Photo".into())
                .variant(Variant::Glass)
                .on_press(|| {}),
        )
    }

    #[test]
    fn in_flow_glass_shares_one_sample_while_overlays_keep_live_blur() {
        let (engine, batches) =
            nsh_testing::start(EngineConfig::new(nsh_testing::windowed_root::<
                MaterialFixture,
            >()))
            .unwrap();
        let (done, settled) = mpsc::channel();
        engine.control().flush(move |_| done.send(()).unwrap());
        settled.recv_timeout(Duration::from_secs(5)).unwrap();
        let mut samples = HashSet::new();
        for item in batches.try_iter().flat_map(|batch| batch.items) {
            match item {
                MountItem::ViewStyle { id, style } => {
                    if style
                        .effects
                        .as_ref()
                        .is_some_and(|e| !e.backdrop_filters.is_empty())
                    {
                        samples.insert(id);
                    } else {
                        samples.remove(&id);
                    }
                }
                MountItem::Delete { id } => {
                    samples.remove(&id);
                }
                _ => {}
            }
        }
        // One page-wide sample, one sticky band, one floating overlay, one
        // photo control and two disjoint dock capsules. No lens capture.
        assert_eq!(samples.len(), 6);
    }
}
