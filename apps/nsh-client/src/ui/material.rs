//! Three reading depths: flat content, tonal groups, and live floating glass.
//! Sample moving content only where a floating or sticky surface overlaps it.

use nsh_core::prelude::*;

use super::theme::{self, material, shadow};

fn tint<E: Styled>(element: E) -> E {
    element
        .bg(AdaptiveColor::TRANSPARENT)
        .bg_linear_to_b()
        .gradient_from(|| theme::active().glass_2_top)
        .gradient_to(|| theme::active().glass_2_bottom)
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
        .bg(|| theme::active().group)
        .border(px(0.5))
        .border_color(|| theme::active().line)
}

/// A small tonal action is distinct from a raised optical surface.
pub fn glass_control_face<E: Styled>(element: E) -> E {
    element
        .bg(|| theme::active().surface_2)
        .border(px(0.5))
        .border_color(|| theme::active().line)
}

/// Level 2: floating local-window surfaces.
pub fn glass_float<E: Styled>(element: E) -> E {
    sample(glass_float_face(element), material::GLASS_BLUR, 1.35)
}

/// Floating finish over a backdrop already sampled by the host.
pub fn glass_float_face<E: Styled>(element: E) -> E {
    tint(element)
        .border(px(0.5))
        .border_color(|| theme::active().glass_rim)
        .shadow(shadow::GLASS_2)
        .dark(|s| s.shadow(shadow::GLASS_2_DARK))
}

/// A fixed header over a shared backdrop rather than its own sample.
pub fn page_header_face<E: Styled>(element: E) -> E {
    element
        .bg(|| theme::active().canvas.opacity(0.94))
        .border_b(px(0.5))
        .border_color(|| theme::active().line)
}

/// Sticky timeline date: a reading plane with no elevation.
pub fn date_band<E: Styled>(element: E) -> E {
    element
        .bg(AdaptiveColor::TRANSPARENT)
        .bg_linear_to_b()
        .gradient_from(|| theme::active().timeline_top)
        .gradient_to(|| theme::active().timeline_bottom)
        .gradient_to_position(percentage(0.46))
        .backdrop_blur(px(material::GLASS_BLUR))
        .backdrop_saturate(1.35)
        .border_b(px(0.5))
        .border_color(|| theme::active().line)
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
            .gradient_from(|| theme::active().dock_top)
            .gradient_via(|| theme::active().dock_center)
            .gradient_via_position(percentage(0.42))
            .gradient_to(|| theme::active().dock_bottom)
            .border(px(material::DOCK_EDGE))
            .border_color(|| theme::active().dock_edge)
            .shadow(shadow::GLASS_2)
            .dark(|s| s.shadow(shadow::GLASS_2_DARK)),
        material::DOCK_BLUR,
        material::DOCK_SATURATION,
    )
}

/// A denser tint keeps the writing glyph white over bright content.
pub fn dock_action<E: Styled>(element: E) -> E {
    sample(
        element
            .bg(AdaptiveColor::TRANSPARENT)
            .bg_linear_to_b()
            .gradient_from(|| theme::active().action_sheen)
            .gradient_via(|| theme::active().action.opacity(0.94))
            .gradient_via_position(percentage(0.42))
            .gradient_to(|| theme::active().action_pressed)
            .border(px(material::DOCK_EDGE))
            .border_color(|| theme::active().lens_edge)
            .shadow(shadow::GLASS_2)
            .dark(|s| s.shadow(shadow::GLASS_2_DARK)),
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
        .gradient_from(|| theme::active().lens_top)
        .gradient_via(|| theme::active().accent_soft.opacity(0.76))
        .gradient_via_position(percentage(0.46))
        .gradient_to(|| theme::active().lens_bottom)
        .border(px(0.5))
        .border_color(|| theme::active().lens_edge)
        .shadow(shadow::LENS)
        .dark(|s| s.shadow(shadow::LENS_DARK))
}

/// Native modal surfaces can be composited separately. Keep live sampling
/// and a dense reading face so underlying glyphs cannot ghost into the form.
pub fn dialog_finish<E: Styled>(element: E) -> E {
    element
        .bg_linear_to_b()
        .gradient_from(|| theme::active().glass_dialog_top)
        .gradient_to(|| theme::active().glass_dialog_bottom)
        .backdrop_blur(px(material::GLASS_BLUR))
        .backdrop_saturate(1.35)
        .border(px(0.5))
        .border_color(|| theme::active().glass_rim)
}
