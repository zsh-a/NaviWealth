//! Frost the background of each independent surface, never its text or children.
use nsh_core::{GlassEffect, prelude::*};

use super::theme::{self, material, shadow};
use crate::features::settings::preferences::{self as settings, VisualEffects};

pub use super::theme::material::edge;

/// Inline TSX surfaces must keep the finish on the actual sticky view. Build
/// their styles alongside the native finishes, outside the reactive runtime.
pub(super) fn styles(
    p: &theme::ThemePalette,
    effects: VisualEffects,
    api: Option<u16>,
    hex: impl Fn(AdaptiveColor) -> String,
) -> serde_json::Value {
    use serde_json::json;
    let simple = effects == VisualEffects::Simple;
    let liquid = effects == VisualEffects::Liquid;
    let live = material::supports_blur(effects, api);
    let refract = material::refracts(effects, api);
    let blur = |radius: f32| {
        if !live {
            "none".to_owned()
        } else {
            format!("blur({radius}px)")
        }
    };
    let panel = |fill| {
        let mut style = json!({
            "backgroundColor": hex(fill),
            "borderWidth": 0.5,
            "borderColor": hex(edge()),
        });
        if liquid {
            style["borderTopColor"] = hex(material::rim()).into();
            style["backgroundImage"] = format!(
                "linear-gradient(to bottom,{} 0%,{} 45%)",
                hex(material::sheen()),
                hex(material::HIGHLIGHT.opacity(0.0))
            )
            .into();
        }
        style
    };
    // Only the still page wash lies behind a panel, so its tint is enough:
    // sampling a smooth gradient changes nothing. Lift just the primary reading.
    let mut focus = panel(p.panel(effects));
    if liquid {
        let contact = hex(material::adaptive(p.ink, 0.07, 0.0));
        let ambient = hex(material::adaptive(p.accent, 0.075, 0.05));
        focus["boxShadow"] = format!("0 1px 3px -1px {contact}, 0 9px 24px -8px {ambient}").into();
    }
    let chrome = |alpha, radius| {
        json!({
            "backgroundColor": hex(if live { p.canvas.opacity(alpha) } else { p.canvas }),
            "backdropFilter": blur(radius),
        })
    };
    json!({
        "content": panel(p.panel(effects)),
        "focus": focus,
        "pending": panel(if simple { p.caution_soft } else { p.caution_soft.opacity(0.80) }),
        "header": chrome(material::HEADER_OPACITY, material::GLASS_BLUR),
        "pinned": chrome(material::PINNED_OPACITY, material::GLASS_BLUR),
        // Soften the lower edge instead of cutting passing rows in a line.
        "pinnedEdge": {
            "backgroundImage": format!(
                "linear-gradient(to bottom,{} 0%,{} 100%)",
                hex(pinned_tint(p, live)),
                hex(p.canvas.opacity(0.0))
            ),
        },
        "date": chrome(material::DATE_OPACITY, material::DATE_BLUR),
        "toolbar": {
            "glassEffect": if refract { "regular" } else { "none" },
            "glassTintColor": hex(material::glass_ink(p)),
            "backgroundColor": hex(if refract { material::toolbar_tint(p) } else { p.panel(effects) }),
            // Refraction already samples the live backdrop.
            "backdropFilter": if refract { "none".to_owned() } else { blur(material::PANEL_BLUR) },
        },
    })
}

fn pinned_tint(p: &theme::ThemePalette, live: bool) -> AdaptiveColor {
    if live {
        p.canvas.opacity(material::PINNED_OPACITY)
    } else {
        p.canvas
    }
}

/// Match a pinned header in the status inset, where no content passes.
pub fn status_face<E: Styled>(element: E) -> E {
    element.bg(|| pinned_tint(theme::active(), material::live()))
}

/// Inset light follows the shape, fading out before the centre. The lower
/// hairline gives pale panels an edge even against plain white.
fn finish<E: Styled>(element: E) -> E {
    element
        .border(px(0.5))
        .border_color(edge())
        .style_when(material::rich, |s| {
            s.border_t_color(material::rim())
                .bg_linear_to_b()
                .gradient_from(material::sheen())
                .gradient_to(material::HIGHLIGHT.opacity(0.0))
                .gradient_to_position(percentage(0.45))
        })
}

fn frost<E: Styled>(element: E, blur: f32, tint: fn() -> AdaptiveColor) -> E {
    element
        .bg(tint)
        .style_when(material::live, |s| s.backdrop_blur(px(blur)))
}

pub fn panel_tint() -> AdaptiveColor {
    theme::active().panel(settings::visual_effects())
}

pub fn card_face<E: Styled>(element: E) -> E {
    finish(element.bg(panel_tint))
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
    element.style_when(material::rich, |s| {
        s.shadow(shadow::FLOAT)
            .dark(|s| s.shadow(shadow::FLOAT_DARK))
    })
}

/// The native glass shader already whitens and resaturates its backdrop.
/// A lighter wash keeps the refracted edge visible; dark glass needs more ink.
fn liquid<E: Styled>(element: E, tint: fn(&theme::ThemePalette) -> AdaptiveColor) -> E {
    let glass = if !reduce_motion() {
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
        liquid(element, material::glass_ink).bg(|| material::toolbar_tint(theme::active()))
    } else {
        // Unlike a card, a toolbar can sit over moving content.
        finish(frost(element, material::PANEL_BLUR, panel_tint))
    }
}

pub fn page_header_face<E: Styled>(element: E) -> E {
    frost(element, material::GLASS_BLUR, || {
        reading_tint(theme::active().canvas, material::HEADER_OPACITY)
    })
}

/// Keep the wash behind the title and settle into a neutral reading plane
/// above the first date. The sticky dates share its tint, so they show only
/// when rows pass beneath them.
pub fn journal_face<E: Styled>(element: E) -> E {
    let plane = || reading_tint(theme::active().canvas, material::JOURNAL_OPACITY);
    element
        .bg_linear_to_b()
        .gradient_from(|| reading_tint(theme::active().canvas, 0.0))
        .gradient_via(plane)
        .gradient_via_position(percentage(0.20))
        .gradient_to(plane)
}

pub fn date_band<E: Styled>(element: E) -> E {
    frost(element, material::DATE_BLUR, || {
        reading_tint(theme::active().canvas, material::DATE_OPACITY)
    })
}

pub fn dock_face<E: Styled>(element: E) -> E {
    let bar = element.rounded_full();
    if material::liquid() {
        // The system's interactive glass stretches its entire subtree.
        // Leave the track fixed: only the lens should react to a drag.
        let face = bar
            .glass_effect(GlassEffect::Regular)
            .glass_tint_color(|| Some(material::glass_ink(theme::active())))
            .bg(|| material::adaptive(theme::active().surface, 0.38, 0.60));
        lift(face)
    } else {
        floating(bar)
    }
}

pub fn dock_action<E: Styled>(element: E) -> E {
    let face = if material::liquid() {
        liquid(element, |p| p.action.opacity(0.94)).bg(|| theme::active().action.opacity(0.46))
    } else {
        element.bg(|| theme::active().action)
    };
    lift(face.border(px(0.5)).border_color(material::rim()))
}

pub fn dock_lens<E: Styled>(element: E) -> E {
    element
        .rounded_full()
        .bg(|| theme::active().accent_soft)
        .style_when(material::rich, |s| {
            // The bar owns live refraction. Its moving lens adds only a rim,
            // contact shadow and tint, never a second backdrop filter.
            s.bg(|| material::adaptive(theme::active().accent, 0.14, 0.24))
                .border(px(0.5))
                .border_color(material::adaptive(material::HIGHLIGHT, 0.50, 0.10))
                .border_t_color(material::rim())
                .shadow(shadow::LENS)
                .dark(|s| s.shadow(shadow::LENS_DARK))
                .bg_linear_to_b()
                .gradient_from(material::adaptive(material::HIGHLIGHT, 0.56, 0.13))
                .gradient_via(material::HIGHLIGHT.opacity(0.0))
                .gradient_via_position(percentage(0.56))
                .gradient_to(material::adaptive(material::HIGHLIGHT, 0.22, 0.04))
        })
}

/// A still likeness of each effect for its setting. The blur runs only on
/// that page and over shapes that never move.
pub fn effect_bar<E: Styled>(element: E, effect: settings::VisualEffects) -> E {
    use settings::VisualEffects;
    let surface = || theme::active().surface;
    match effect {
        VisualEffects::Simple => element
            .bg(surface)
            .border(px(0.5))
            .border_color(|| theme::active().line),
        VisualEffects::Frosted => element
            .bg(move || surface().opacity(material::DOCK_OPACITY))
            .backdrop_blur(px(8.0))
            .border(px(0.5))
            .border_color(|| theme::active().line),
        VisualEffects::Liquid => element
            .bg(move || material::adaptive(surface(), 0.30, 0.42))
            .backdrop_blur(px(2.0))
            .border(px(1.0))
            .border_color(material::adaptive(material::HIGHLIGHT, 0.80, 0.24))
            .shadow(shadow::LENS)
            .dark(|s| s.shadow(shadow::LENS_DARK)),
    }
}

pub fn dialog_finish<E: Styled>(element: E) -> E {
    finish(frost(element, material::SHEET_BLUR, || {
        reading_tint(theme::active().surface, material::SHEET_OPACITY)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_surfaces_sample_only_the_selected_effects() {
        let p = theme::palette_for(settings::Theme::Iris);
        let hex = |color: AdaptiveColor| format!("#{:08X}", u32::from(color.light.to_rgb()));
        let simple = styles(p, VisualEffects::Simple, Some(33), hex);
        let frosted = styles(p, VisualEffects::Frosted, Some(33), hex);
        let liquid = styles(p, VisualEffects::Liquid, Some(33), hex);
        for role in ["focus", "content", "pending"] {
            for style in [&simple, &frosted, &liquid] {
                assert!(style[role]["backdropFilter"].is_null());
            }
        }
        for role in ["header", "pinned", "date", "toolbar"] {
            assert_eq!(simple[role]["backdropFilter"], "none");
            assert!(
                frosted[role]["backdropFilter"]
                    .as_str()
                    .unwrap()
                    .starts_with("blur(")
            );
            if role != "toolbar" {
                assert_eq!(
                    frosted[role]["backdropFilter"],
                    liquid[role]["backdropFilter"]
                );
            }
        }
        assert_eq!(simple["focus"], simple["content"]);
        assert_eq!(frosted["focus"], frosted["content"]);
        assert!(liquid["focus"]["boxShadow"].is_string());
        assert!(liquid["content"]["boxShadow"].is_null());
        assert_eq!(simple["header"]["backgroundColor"], hex(p.canvas));
        assert_eq!(simple["date"]["backgroundColor"], hex(p.canvas));
        assert_eq!(simple["toolbar"]["glassEffect"], "none");
        assert_eq!(frosted["toolbar"]["glassEffect"], "none");
        assert_eq!(liquid["toolbar"]["glassEffect"], "regular");
        assert_eq!(liquid["toolbar"]["backdropFilter"], "none");
        let android12 = styles(p, VisualEffects::Liquid, Some(31), hex);
        assert_eq!(android12["toolbar"], frosted["toolbar"]);
        let legacy = styles(p, VisualEffects::Liquid, Some(30), hex);
        assert_eq!(legacy["header"], simple["header"]);
        assert_eq!(legacy["pinned"], simple["pinned"]);
        assert_eq!(legacy["date"], simple["date"]);
        assert_eq!(legacy["toolbar"]["backdropFilter"], "none");
        assert_eq!(legacy["toolbar"]["glassEffect"], "none");
    }
}
