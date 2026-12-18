//! A continuous wash behind the page. Only the dock and composer sample
//! scrolling content; groups use a translucent fill without a blur pass.

use nsh_core::prelude::*;

use super::theme::{self, material, shadow};

/// The shared face for a task group or an independent object in a stream.
pub fn card_face<E: Styled>(element: E) -> E {
    element
        .bg(|| theme::active().surface.opacity(material::PANEL_OPACITY))
        .border(px(0.5))
        .border_color(|| theme::active().surface.opacity(0.44))
}

pub fn control_face<E: Styled>(element: E) -> E {
    element
        .border(px(1.0))
        .border_color(|| theme::active().line_strong)
}

/// Lift only elements above scrolling content.
pub fn float_face<E: Styled>(element: E) -> E {
    card_face(element)
        .bg(|| theme::active().surface)
        .shadow(shadow::FLOAT)
        .dark(|s| s.shadow(shadow::FLOAT_DARK))
}

pub fn floating<E: Styled>(element: E) -> E {
    float_face(element)
        .bg(|| theme::active().surface.opacity(material::DOCK_OPACITY))
        .border_color(|| theme::active().line_strong.opacity(0.64))
        .backdrop_blur(px(material::GLASS_BLUR))
}

pub fn page_header_face<E: Styled>(element: E) -> E {
    element.bg(|| theme::active().accent_soft)
}

pub fn date_band<E: Styled>(element: E) -> E {
    element.bg(|| theme::active().surface)
}

pub fn dock_face<E: Styled>(element: E) -> E {
    floating(element.rounded_full())
}

pub fn dock_action<E: Styled>(element: E) -> E {
    element
        .bg(|| theme::active().action)
        .border(px(1.0))
        .border_color(|| theme::active().surface.opacity(0.44))
}

pub fn dock_lens<E: Styled>(element: E) -> E {
    element.rounded_full().bg(|| theme::active().accent_soft)
}

pub fn dialog_finish<E: Styled>(element: E) -> E {
    element.bg(theme::color::surface)
}
