//! Floating materials share one tint, light direction and opaque fallback.
//! Local glass blurs its backdrop; native dialog sheets use a dense tint.

use nsh_core::{platform::Os, prelude::*};

use super::theme::{color, material, shadow};

#[derive(Clone, Copy)]
pub enum Glass {
    Dock,
    /// The floating primary conversation button beside the dock: brighter
    /// surface with a whisper of accent on its rim so it anchors the home.
    DockAction,
    Sheet,
}

/// V5 level-1 glass for in-page cards: a vertical tint over a translucent base that blurs what
/// is behind it (the page light field), a 0.5 pt rim and a specular top line. Where the
/// platform cannot blur, the tint is opaque.
pub fn glass_card<E: Styled>(element: E) -> E {
    let element = if backdrop_available() {
        element
            .bg_linear_to_b()
            .gradient_from(color::GLASS_1_TOP)
            .gradient_to(color::GLASS_1_BOTTOM)
            .backdrop_blur(px(material::GLASS_BLUR))
    } else {
        element.bg(color::GLASS_1_SOLID).backdrop_filter_none()
    };
    element
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
        .shadow(shadow::GLASS_1)
        .dark(|s| s.shadow(shadow::GLASS_1_DARK))
}

/// V5 level-2 glass for what floats over the page (sheets, toasts).
pub fn glass_float<E: Styled>(element: E) -> E {
    let element = if backdrop_available() {
        element
            .bg_linear_to_b()
            .gradient_from(color::GLASS_2_TOP)
            .gradient_to(color::GLASS_2_BOTTOM)
            .backdrop_blur(px(material::GLASS_BLUR))
    } else {
        element.bg(color::GLASS_2_SOLID).backdrop_filter_none()
    };
    element.border(px(0.5)).border_color(color::GLASS_RIM)
}

/// A pushed page's top bar: the field shows through and what scrolls beneath it blurs; an
/// opaque canvas where the platform cannot blur.
pub fn page_header<E: Styled>(element: E) -> E {
    if backdrop_available() {
        element
            .bg(color::GLASS_1_BOTTOM.opacity(0.5))
            .backdrop_blur(px(material::DOCK_BLUR))
    } else {
        element.bg(color::CANVAS).backdrop_filter_none()
    }
}

/// The bottom edge is a progressive optical blur, not an opaque footer.
/// On hosts without backdrop filters, the same falloff becomes a quiet
/// translucent gradient rather than a hard cutoff.
pub fn dock_feather<E: Styled>(element: E) -> E {
    let element = element
        .bg_linear_to_t()
        .gradient_to(color::CANVAS.opacity(0.0));
    if backdrop_available() {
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
            .gradient_from(color::CANVAS.opacity(0.90))
            .gradient_via(color::CANVAS.opacity(0.58))
    }
}

/// Android's HWUI renderer can block input while sampling large, scrolling
/// backdrops. Use the existing opaque material there until the device
/// frame-pacing gate establishes a safe blur budget.
pub(super) fn backdrop_available() -> bool {
    !matches!(os(), Os::Android | Os::Linux)
}

pub fn glass<E: Styled>(element: E, kind: Glass) -> E {
    if matches!(kind, Glass::Sheet) {
        // Android puts the sheet in a separate native dialog. Its backdrop
        // filter cannot sample the underlying app window: transparency just
        // ghosts the page's text through the controls. Use the dense level-2
        // finish there, as on hosts without local backdrop blur.
        if os() == Os::Android {
            return element
                .bg(color::GLASS_2_SOLID)
                .backdrop_filter_none()
                .border(px(0.5))
                .border_color(color::GLASS_RIM);
        }
        return glass_float(element);
    }
    if matches!(kind, Glass::DockAction) {
        let element = if backdrop_available() {
            element
                .bg(color::SURFACE.opacity(0.92))
                .backdrop_blur(px(material::DOCK_BLUR))
        } else {
            element.bg(color::SURFACE).backdrop_filter_none()
        };
        return element
            .border(px(1.0))
            .border_color(color::ACCENT.opacity(0.22))
            .shadow(shadow::ACTION)
            .dark(|s| {
                s.border_color(color::ACCENT.opacity(0.34))
                    .shadow(shadow::FLOAT_DARK)
            });
    }
    let element = if backdrop_available() {
        element
            .bg(color::GLASS.opacity(material::DOCK_OPACITY))
            .backdrop_blur(px(material::DOCK_BLUR))
    } else {
        element.bg(color::GLASS).backdrop_filter_none()
    };
    element
        .border(px(material::EDGE))
        .border_color(color::GLASS_EDGE)
        .shadow(shadow::FLOAT)
        .dark(|s| s.shadow(shadow::FLOAT_DARK))
}
