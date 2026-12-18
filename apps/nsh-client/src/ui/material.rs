//! Frost the background of each independent surface, never its text or children.
use nsh_core::{GlassEffect, prelude::*};

use super::theme::{self, material, shadow};

pub use super::theme::material::edge;

/// Inline TSX surfaces must keep the finish on the actual sticky view. Build
/// their styles alongside the native finishes, outside the reactive runtime.
pub(super) fn styles(
    p: &theme::ThemePalette,
    hex: impl Fn(AdaptiveColor) -> String,
) -> serde_json::Value {
    use serde_json::json;
    let panel = |fill| {
        json!({
            "backgroundColor": hex(fill),
            "backdropFilter": format!("blur({}px)", material::PANEL_BLUR),
            "borderWidth": 0.5,
            "borderColor": hex(edge()),
            "borderTopColor": hex(material::rim()),
            "backgroundImage": format!("linear-gradient(to bottom,{} 0%,{} 45%)",
                hex(material::sheen()), hex(material::HIGHLIGHT.opacity(0.0))),
        })
    };
    let chrome = |alpha| {
        json!({
            "backgroundColor": hex(p.canvas.opacity(alpha)),
            "backdropFilter": format!("blur({}px)", material::GLASS_BLUR),
        })
    };
    json!({
        "content": panel(p.group()),
        "pending": panel(p.caution_soft.opacity(0.80)),
        "header": chrome(material::HEADER_OPACITY),
        "date": chrome(material::DATE_OPACITY),
        "toolbar": {
            "glassEffect": "regular",
            "glassTintColor": hex(material::glass_ink(p)),
            "backgroundColor": hex(material::toolbar_tint(p)),
            "backdropFilter": format!("blur({}px)", material::PANEL_BLUR),
        },
    })
}

/// Inset light follows the shape, fading out before the centre. The lower
/// hairline gives pale panels an edge even against plain white.
fn finish<E: Styled>(element: E) -> E {
    element
        .border(px(0.5))
        .border_color(edge())
        .border_t_color(material::rim())
        .bg_linear_to_b()
        .gradient_from(material::sheen())
        .gradient_to(material::HIGHLIGHT.opacity(0.0))
        .gradient_to_position(percentage(0.45))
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
    finish(frost(element, material::PANEL_BLUR, || {
        theme::active().group()
    }))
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

fn lift<E: Styled>(element: E) -> E {
    element
        .shadow(shadow::FLOAT)
        .dark(|s| s.shadow(shadow::FLOAT_DARK))
}

/// The native glass shader already whitens and resaturates its backdrop.
/// A lighter wash keeps the refracted edge visible; dark glass needs more ink.
fn liquid<E: Styled>(
    element: E,
    interactive: bool,
    tint: fn(&theme::ThemePalette) -> AdaptiveColor,
) -> E {
    let glass = if interactive && !reduce_motion() {
        GlassEffect::Regular.interactive()
    } else {
        GlassEffect::Regular.into()
    };
    element
        .glass_effect(glass)
        .glass_tint_color(move || Some(tint(theme::active())))
}

pub fn floating<E: Styled>(element: E) -> E {
    let face = frost(element, material::GLASS_BLUR, || {
        reading_tint(theme::active().surface, material::DOCK_OPACITY)
    });
    lift(finish(face))
}

pub fn toolbar<E: Styled>(element: E) -> E {
    if material::liquid() {
        liquid(element, true, material::glass_ink).bg(|| material::toolbar_tint(theme::active()))
    } else {
        card_face(element)
    }
}

pub fn page_header_face<E: Styled>(element: E) -> E {
    frost(element, material::GLASS_BLUR, || {
        reading_tint(theme::active().canvas, material::HEADER_OPACITY)
    })
}

/// A single viewport-sized backdrop shared by the recycled timeline cells.
pub fn journal_face<E: Styled>(element: E) -> E {
    frost(element, material::PANEL_BLUR, || {
        reading_tint(theme::active().canvas, 0.78)
    })
}

pub fn date_band<E: Styled>(element: E) -> E {
    frost(element, material::GLASS_BLUR, || {
        reading_tint(theme::active().canvas, material::DATE_OPACITY)
    })
}

pub fn dock_face<E: Styled>(element: E) -> E {
    let bar = element.rounded_full();
    if material::liquid() {
        let face = liquid(bar, false, material::glass_ink)
            .bg(|| material::adaptive(theme::active().surface, 0.47, 0.52));
        lift(face)
    } else {
        floating(bar)
    }
}

pub fn dock_action<E: Styled>(element: E) -> E {
    let face = if material::liquid() {
        liquid(element, true, |p| p.action.opacity(0.94))
            .bg(|| theme::active().action.opacity(0.46))
    } else {
        element.bg(|| theme::active().action)
    };
    lift(face.border(px(0.5)).border_color(material::rim()))
}

pub fn dock_lens<E: Styled>(element: E) -> E {
    element
        .rounded_full()
        .bg(|| theme::active().accent_soft)
        .bg_linear_to_b()
        .gradient_from(material::sheen())
        .gradient_to(material::HIGHLIGHT.opacity(0.0))
}

pub fn dialog_finish<E: Styled>(element: E) -> E {
    finish(frost(element, material::SHEET_BLUR, || {
        reading_tint(theme::active().surface, material::SHEET_OPACITY)
    }))
}
