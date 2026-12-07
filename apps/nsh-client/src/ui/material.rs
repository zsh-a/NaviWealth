//! One optical material system: a translucent face, a reflected edge, and
//! depth appropriate to the surface. Share live backdrop sampling wherever
//! faces see the same background; sample locally only over overlapping content.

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
        2.0,
    )
}

/// Level 1: a coherent group of content, not a wrapper for every row.
/// In-flow cards share the containing viewport or sheet's live sample.
pub fn glass_card_face<E: Styled>(element: E) -> E {
    tint(element, Level::Content)
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
        .shadow(shadow::GLASS_1)
        .dark(|s| s.shadow(shadow::GLASS_1_DARK))
}

/// A control inside a glass plane inherits its live backdrop sampling.
pub fn glass_control_face<E: Styled>(element: E) -> E {
    tint(element, Level::Content)
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
        .shadow(shadow::GLASS_CONTROL)
        .dark(|s| s.shadow(shadow::GLASS_CONTROL_DARK))
}

/// Level 2: floating local-window surfaces.
pub fn glass_float<E: Styled>(element: E) -> E {
    sample(glass_float_face(element), material::GLASS_BLUR, 2.0)
}

/// Floating finish over a backdrop already sampled by the host.
pub fn glass_float_face<E: Styled>(element: E) -> E {
    tint(element, Level::Floating)
        .border(px(0.5))
        .border_color(color::GLASS_RIM)
        .shadow(shadow::GLASS_2)
        .dark(|s| s.shadow(shadow::GLASS_2_DARK))
}

/// A fixed header over a shared backdrop rather than its own sample.
pub fn page_header_face<E: Styled>(element: E) -> E {
    tint(element, Level::Floating)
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

/// The dock and lens share this live sample of the scrolling content.
/// Feather the sample into the light field above the dock.
pub fn dock_feather<E: Styled>(element: E) -> E {
    element
        .bg_linear_to_t()
        .gradient_from(color::CANVAS.opacity(0.50))
        .gradient_via(color::CANVAS.opacity(0.25))
        .gradient_to(color::CANVAS.opacity(0.0))
        .backdrop_blur(px(material::GLASS_BLUR))
        .backdrop_saturate(2.0)
        .mask_linear(
            deg(0.0),
            [
                (black(), percentage(0.0)),
                // Keep the complete dock row inside the sampled region.
                (black(), percentage(0.80)),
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
            let element = tint(element, Level::Floating)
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
