//! The app's styled layer over `nsh_base`: features build only from these
//! components and the layout primitives, never restyling a control
//! themselves. A look a feature needs becomes a variant here first.

pub mod button;
pub mod compact;
pub mod confirm;
pub mod date_picker;
pub mod design;
pub mod feedback;
pub mod field;
pub mod figures;
pub(crate) mod haptics;
pub mod icons;
pub mod material;
pub mod segmented;
pub mod sheet;
pub mod surface;
pub mod theme;
pub mod toast;
pub mod toggle;
pub mod toolbar;

use nsh_core::{LineHeight, element::BoxShadow, prelude::*};

pub use button::{Btn, IconBtn, Size, Variant, chip};
pub use icons::{Icon, icon};
pub use theme::{Type, color, motion, radius, space};

/// Text roles on any styled element ([`Type`]).
pub trait Typo: Styled + Sized {
    /// Sets the family, size, line height, weight and tracking of `role`.
    fn typo(self, role: Type) -> Self {
        let (size, line, weight, tracking) = role.metrics();
        // The figures speak in their own voice, once the app ships one;
        // everything else keeps the text face.
        let family = match role {
            Type::Display | Type::Report | Type::Lead | Type::Figure => theme::font::DISPLAY,
            _ => theme::font::TEXT,
        };
        let styled = self
            .font_family(family)
            .text_size(px(size))
            .line_height(LineHeight::Points(px(line)))
            .font_weight(FontWeight(weight));
        if tracking != 0.0 {
            styled.letter_spacing(px(tracking))
        } else {
            styled
        }
    }
}

impl<T: Styled + Sized> Typo for T {}

/// Soft light under floating surfaces.
pub trait Lift: Styled + Sized {
    /// Casts `layers` in light appearance; dark surfaces float by tone.
    fn lift(self, layers: &'static [BoxShadow]) -> Self {
        self.shadow(layers.iter().copied())
            .dark(|s| s.shadow_none())
    }
}

impl<T: Styled + Sized> Lift for T {}

pub(crate) fn byte_size(bytes: u64) -> String {
    for (scale, label) in [(1_000_000_000, "GB"), (1_000_000, "MB"), (1000, "KB")] {
        if bytes >= scale {
            let places = if bytes >= 100 * scale {
                1
            } else if bytes >= 10 * scale {
                10
            } else {
                100
            };
            let rounded = (u128::from(bytes) * places + u128::from(scale) / 2) / u128::from(scale);
            let unit = rounded / places;
            let fraction = rounded % places;
            return if fraction == 0 {
                format!("{unit} {label}")
            } else if places == 100 && fraction % 10 != 0 {
                format!("{unit}.{fraction:02} {label}")
            } else {
                format!("{unit}.{} {label}", fraction * 10 / places)
            };
        }
    }
    format!("{bytes} B")
}
