//! Three reading depths: flat content, tonal groups, and live floating glass.
//! Sample moving content only where a floating or sticky surface overlaps it.

use nsh_core::prelude::*;

use super::theme::{color, material, shadow};

fn tint<E: Styled>(element: E) -> E {
    element
        .bg(AdaptiveColor::TRANSPARENT)
        .bg_linear_to_b()
        .gradient_from(color::GLASS_2_TOP)
        .gradient_to(color::GLASS_2_BOTTOM)
        .gradient_to_position(percentage(0.66))
}

fn sample<E: Styled>(element: E, radius: f32, saturation: f32) -> E {
    element
        .backdrop_blur(px(radius))
        .backdrop_saturate(saturation)
}

/// One backdrop for a scroll viewport whose cards all see the same light
/// field. The faces drawn above it do not recursively sample one another.
/// Keep it behind foreground content, never around or inside a card.
pub(super) fn shared_backdrop() -> View {
    sample(
        view()
            .absolute()
            .inset_0()
            .bg(AdaptiveColor::TRANSPARENT)
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true),
        material::GLASS_BLUR,
        1.35,
    )
}

/// Content groups share a matte reading plane; the edge is their only depth.
pub fn glass_card_face<E: Styled>(element: E) -> E {
    element
        .bg(color::GROUP)
        .border(px(0.5))
        .border_color(color::LINE)
}

/// A small tonal action is distinct from a raised optical surface.
pub fn glass_control_face<E: Styled>(element: E) -> E {
    element
        .bg(color::SURFACE_2)
        .border(px(0.5))
        .border_color(color::LINE)
}

/// Level 2: floating local-window surfaces.
pub fn glass_float<E: Styled>(element: E) -> E {
    sample(glass_float_face(element), material::GLASS_BLUR, 1.35)
}

/// Floating finish over a backdrop already sampled by the host.
pub fn glass_float_face<E: Styled>(element: E) -> E {
    tint(element)
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
        .shadow(shadow::GLASS_2)
        .dark(|s| s.shadow(shadow::GLASS_2_DARK))
}

/// A fixed header over a shared backdrop rather than its own sample.
pub fn page_header_face<E: Styled>(element: E) -> E {
    element
        .bg(color::CANVAS.opacity(0.94))
        .border_b(px(0.5))
        .border_color(color::LINE)
}

/// Sticky timeline date: a reading plane with no elevation.
pub fn date_band<E: Styled>(element: E) -> E {
    element
        .bg(AdaptiveColor::TRANSPARENT)
        .bg_linear_to_b()
        .gradient_from(color::TIMELINE_TOP)
        .gradient_to(color::TIMELINE_BOTTOM)
        .gradient_to_position(percentage(0.46))
        .backdrop_blur(px(material::GLASS_BLUR))
        .backdrop_saturate(1.35)
        .border_b(px(0.5))
        .border_color(color::LINE)
}

/// Two sibling capsules sample the moving content directly. The gradient is
/// confined to each shape; the surrounding reading plane remains unpainted.
/// The lens and tabs must not start additional backdrop captures.
pub fn dock_face<E: Styled>(element: E) -> E {
    sample(
        element
            .rounded_full()
            .bg(AdaptiveColor::TRANSPARENT)
            .bg_linear_to_b()
            .gradient_from(color::DOCK_TOP)
            .gradient_via(color::DOCK_CENTER)
            .gradient_to(color::DOCK_BOTTOM)
            .border(px(material::DOCK_EDGE))
            .border_color(color::DOCK_EDGE)
            .shadow(shadow::DOCK)
            .dark(|s| s.shadow(shadow::DOCK_DARK)),
        material::DOCK_BLUR,
        material::DOCK_SATURATION,
    )
}

/// The selected tab is a transparent optical lens on the dock's sampled face,
/// rather than a solid selection chip or a recursively blurred backdrop.
pub fn dock_lens<E: Styled>(element: E) -> E {
    element
        .rounded_full()
        .bg(AdaptiveColor::TRANSPARENT)
        .bg_linear_to_b()
        .gradient_from(color::LENS_TOP)
        .gradient_to(color::LENS_BOTTOM)
        .border(px(0.75))
        .border_color(color::LENS_EDGE)
        .shadow(shadow::LENS)
        .dark(|s| s.shadow(shadow::LENS_DARK))
}

/// Native modal surfaces can be composited separately. Keep live sampling
/// and a dense reading face so underlying glyphs cannot ghost into the form.
pub fn dialog_finish<E: Styled>(element: E) -> E {
    element
        .bg_linear_to_b()
        .gradient_from(color::GLASS_DIALOG_TOP)
        .gradient_to(color::GLASS_DIALOG_BOTTOM)
        .backdrop_blur(px(material::GLASS_BLUR))
        .backdrop_saturate(1.35)
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
}
