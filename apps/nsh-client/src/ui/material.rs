//! One optical material system: a translucent face, a reflected edge, and
//! depth appropriate to the surface. Small controls share the light without
//! paying for their own backdrop capture.

use nsh_core::{platform::Os, prelude::*};

use super::theme::{color, material, shadow};

#[derive(Clone, Copy)]
pub enum Glass {
    Dock,
    /// The floating primary conversation button beside the dock.
    DockAction,
    Sheet,
}

#[derive(Clone, Copy)]
enum Level {
    Content,
    Floating,
}

impl Level {
    fn face(self) -> (AdaptiveColor, AdaptiveColor) {
        match self {
            Self::Content => (color::GLASS_1_TOP, color::GLASS_1_BOTTOM),
            Self::Floating => (color::GLASS_2_TOP, color::GLASS_2_BOTTOM),
        }
    }
}

fn tint<E: Styled>(element: E, level: Level) -> E {
    let (top, bottom) = level.face();
    element
        .bg(AdaptiveColor::TRANSPARENT)
        .bg_linear_to_b()
        .gradient_from(top)
        .gradient_to(bottom)
        .gradient_to_position(percentage(0.46))
}

/// Android uses a bounded local blur, rather than a full 40pt desktop
/// filter on every material. The exposed tint is never a flat solid color.
fn optical<E: Styled>(element: E, level: Level, radius: f32, saturation: f32) -> E {
    let element = tint(element, level);
    if backdrop_available() {
        element
            .backdrop_blur(px(radius))
            .backdrop_saturate(saturation)
    } else {
        element.backdrop_filter_none()
    }
}

fn floating_blur() -> f32 {
    if os() == Os::Android {
        material::ANDROID_FLOAT_BLUR
    } else {
        material::DOCK_BLUR
    }
}

/// Level 1: a coherent group of content, not a wrapper for every row.
pub fn glass_card<E: Styled>(element: E) -> E {
    // In-flow panels sit over an already smooth radial light field. Android
    // HWUI captures the moving backdrop for each filter; many cards on a
    // scrolling settings page can block input. Compose their tinted face
    // directly and reserve actual sampling for the floating/overlapping layers.
    let element = if os() == Os::Android {
        tint(element, Level::Content)
    } else {
        optical(element, Level::Content, material::GLASS_BLUR, 1.6)
    };
    element
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
        .shadow(shadow::GLASS_1)
        .dark(|s| s.shadow(shadow::GLASS_1_DARK))
}

/// Level 1 detail: icons, chips and toolbar controls. The tint refracts the
/// already smooth light field or parent glass; no nested backdrop filter.
pub fn glass_control<E: Styled>(element: E) -> E {
    tint(element, Level::Content)
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
        .shadow(shadow::GLASS_CONTROL)
        .dark(|s| s.shadow(shadow::GLASS_CONTROL_DARK))
}

/// Level 2: floating local-window surfaces.
pub fn glass_float<E: Styled>(element: E) -> E {
    optical(element, Level::Floating, floating_blur(), 1.6)
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
        .shadow(shadow::GLASS_2)
        .dark(|s| s.shadow(shadow::GLASS_2_DARK))
}

/// Sticky headings have more tint than a content card to keep the text over
/// moving rows legible, but do not introduce a second layer of elevation.
pub fn page_header<E: Styled>(element: E) -> E {
    optical(element, Level::Floating, floating_blur(), 1.5)
        .border_b(px(0.5))
        .border_color(color::GLASS_RIM)
}

/// The bottom feather is a gradient into the light field. On Android the
/// dock above it owns the local blur: avoid sampling the same moving pixels
/// across a second large masked backdrop.
pub fn dock_feather<E: Styled>(element: E) -> E {
    let element = element
        .bg_linear_to_t()
        .gradient_to(color::CANVAS.opacity(0.0));
    if backdrop_available() && os() != Os::Android {
        element
            .gradient_from(color::CANVAS.opacity(0.50))
            .gradient_via(color::CANVAS.opacity(0.25))
            .backdrop_blur(px(18.0))
            .backdrop_saturate(1.4)
            .mask_linear(
                deg(0.0),
                [
                    (black(), percentage(0.0)),
                    (black(), percentage(0.52)),
                    (transparent_black(), percentage(1.0)),
                ],
            )
    } else {
        element
            .gradient_from(color::CANVAS.opacity(0.78))
            .gradient_via(color::CANVAS.opacity(0.36))
    }
}

/// Android supports local backdrop effects. Linux's renderer does not sample
/// the backdrop, but still uses the same translucent optical tint.
pub(super) fn backdrop_available() -> bool {
    os() != Os::Linux
}

/// The native Android sheet is in a separate window; a local filter cannot
/// sample the app behind it. Match the dense glass finish without letting
/// unblurred underlying text show through the form.
fn dialog_finish<E: Styled>(element: E) -> E {
    element
        .bg_linear_to_b()
        .gradient_from(color::GLASS_DIALOG_TOP)
        .gradient_to(color::GLASS_DIALOG_BOTTOM)
        .backdrop_filter_none()
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
}

pub fn glass<E: Styled>(element: E, kind: Glass) -> E {
    match kind {
        Glass::Sheet if os() == Os::Android => dialog_finish(element),
        Glass::Sheet => glass_float(element),
        Glass::Dock | Glass::DockAction => {
            let element = optical(element, Level::Floating, floating_blur(), 1.6)
                .border(px(material::EDGE))
                .border_color(color::GLASS_EDGE)
                .shadow(shadow::GLASS_2)
                .dark(|s| s.shadow(shadow::GLASS_2_DARK));
            if matches!(kind, Glass::DockAction) {
                element
                    .border_color(color::ACCENT.opacity(0.22))
                    .dark(|s| s.border_color(color::ACCENT.opacity(0.34)))
            } else {
                element
            }
        }
    }
}
