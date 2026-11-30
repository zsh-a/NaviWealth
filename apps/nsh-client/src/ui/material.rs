//! Floating materials share one tint, light direction and opaque fallback.
//! Blur is confined to navigation; task sheets stay on matte surfaces.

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

/// Android reports its API level; backdrop rendering starts at API 31.
/// The GTK preview uses a solid dock, as do older Android versions.
fn backdrop_available() -> bool {
    match os() {
        Os::Android => os_version().0 >= 31,
        Os::Linux => false,
        _ => true,
    }
}

pub fn glass<E: Styled>(element: E, kind: Glass) -> E {
    if matches!(kind, Glass::Sheet) {
        // No shadow: the opaque surface over the scrim separates it, and a
        // large blurred shadow is costly to redraw while the sheet moves
        // with the keyboard.
        return element.bg(color::SURFACE).backdrop_filter_none();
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
