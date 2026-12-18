//! Frost the background of each independent surface, never its text or children.
use nsh_core::prelude::*;

use super::theme::{self, material, shadow};

/// A thin light-catching edge, independent of the theme's selected color.
pub fn rim() -> AdaptiveColor {
    let white = material::HIGHLIGHT;
    AdaptiveColor {
        light: white.opacity(0.72).light,
        dark: white.opacity(0.10).dark,
    }
}

fn frost<E: Styled>(element: E, blur: f32, tint: fn() -> AdaptiveColor) -> E {
    let face = element.bg(tint);
    if material::live() {
        face.backdrop_blur(px(blur))
    } else {
        face
    }
}

pub fn card_face<E: Styled>(element: E) -> E {
    frost(element, material::PANEL_BLUR, || theme::active().group())
        .border(px(0.5))
        .border_color(rim())
}

pub fn media_face<E: Styled>(element: E) -> E {
    frost(element, material::PANEL_BLUR, || {
        theme::active().media_scrim.opacity(material::MEDIA_OPACITY)
    })
}

pub fn control_face<E: Styled>(element: E) -> E {
    element
        .border(px(1.0))
        .border_color(|| theme::active().line_strong)
}

fn reading_tint(color: AdaptiveColor, opacity: f32) -> AdaptiveColor {
    if material::live() {
        color.opacity(opacity)
    } else {
        color
    }
}

/// Lift only elements above scrolling content.
pub fn floating<E: Styled>(element: E) -> E {
    frost(element, material::GLASS_BLUR, || {
        reading_tint(theme::active().surface, material::DOCK_OPACITY)
    })
    .border(px(0.5))
    .border_color(rim())
    .shadow(shadow::FLOAT)
    .dark(|s| s.shadow(shadow::FLOAT_DARK))
}

pub fn page_header_face<E: Styled>(element: E) -> E {
    frost(element, material::GLASS_BLUR, || {
        reading_tint(theme::active().accent_soft, 0.84)
    })
}

/// A single viewport-sized backdrop shared by the recycled timeline cells.
pub fn journal_face<E: Styled>(element: E) -> E {
    frost(element, material::PANEL_BLUR, || {
        reading_tint(theme::active().canvas, 0.35)
    })
}

pub fn date_band<E: Styled>(element: E) -> E {
    frost(element, material::GLASS_BLUR, || {
        reading_tint(theme::active().canvas, 0.88)
    })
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
    frost(element, material::SHEET_BLUR, || {
        reading_tint(theme::active().surface, 0.91)
    })
    .border(px(0.5))
    .border_color(rim())
}
