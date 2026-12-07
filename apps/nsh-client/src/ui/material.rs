//! One optical material system: a translucent face, a reflected edge, and
//! depth appropriate to the surface. Every glass face requests live backdrop
//! sampling; the optical tint and elevation vary by material role.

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

/// All optical roles use the same live sampling path on Android and other
/// hosts. The native compositor owns actual backdrop support.
fn optical<E: Styled>(element: E, level: Level, radius: f32, saturation: f32) -> E {
    tint(element, level)
        .backdrop_blur(px(radius))
        .backdrop_saturate(saturation)
}

/// Level 1: a coherent group of content, not a wrapper for every row.
pub fn glass_card<E: Styled>(element: E) -> E {
    optical(element, Level::Content, material::GLASS_BLUR, 2.0)
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
        .shadow(shadow::GLASS_1)
        .dark(|s| s.shadow(shadow::GLASS_1_DARK))
}

/// Level 1 detail: icons, chips and toolbar controls use local live blur.
pub fn glass_control<E: Styled>(element: E) -> E {
    optical(element, Level::Content, material::GLASS_BLUR, 2.0)
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
        .shadow(shadow::GLASS_CONTROL)
        .dark(|s| s.shadow(shadow::GLASS_CONTROL_DARK))
}

/// Level 2: floating local-window surfaces.
pub fn glass_float<E: Styled>(element: E) -> E {
    optical(element, Level::Floating, material::GLASS_BLUR, 2.0)
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
        .shadow(shadow::GLASS_2)
        .dark(|s| s.shadow(shadow::GLASS_2_DARK))
}

/// Sticky headings have more tint than a content card to keep the text over
/// moving rows legible, but do not introduce a second layer of elevation.
pub fn page_header<E: Styled>(element: E) -> E {
    optical(element, Level::Floating, material::GLASS_BLUR, 2.0)
        .border_b(px(0.5))
        .border_color(color::GLASS_RIM)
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
        .backdrop_saturate(2.0)
        .border_b(px(0.5))
        .border_color(color::LINE)
}

/// The bottom feather fades the real blurred backdrop into the light field.
pub fn dock_feather<E: Styled>(element: E) -> E {
    element
        .bg_linear_to_t()
        .gradient_from(color::CANVAS.opacity(0.50))
        .gradient_via(color::CANVAS.opacity(0.25))
        .gradient_to(color::CANVAS.opacity(0.0))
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
}

/// Android native dialogs live in a separate window. Enable local sampling,
/// with a dense face so the unsampleable activity behind the dialog cannot
/// ghost its text into the form.
fn dialog_finish<E: Styled>(element: E) -> E {
    element
        .bg_linear_to_b()
        .gradient_from(color::GLASS_DIALOG_TOP)
        .gradient_to(color::GLASS_DIALOG_BOTTOM)
        .backdrop_blur(px(material::GLASS_BLUR))
        .backdrop_saturate(2.0)
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
}

pub fn glass<E: Styled>(element: E, kind: Glass) -> E {
    match kind {
        Glass::Sheet if os() == Os::Android => dialog_finish(element),
        Glass::Sheet => glass_float(element),
        Glass::Dock | Glass::DockAction => {
            let element = optical(element, Level::Floating, material::GLASS_BLUR, 2.0)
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
