//! Currency presentation; string formatting is shared with data projections.
use super::{Type, Typo};
pub use crate::domain::money_format::{account_label, format, grouped, signed, unit_price};
pub(crate) use crate::domain::money_format::{decorate, format_wide};
use navi_finance::currency::Currency;
use nsh_core::prelude::*;

/// A readable signed native amount, using the shared currency presentation.
pub fn amount(value: String, currency: Currency, style: Type, tint: AdaptiveColor) -> View {
    view().min_w(px(0.0)).child(
        text(decorate(&value, currency))
            .typo(style)
            .tabular_nums()
            .text_color(tint)
            .min_w(px(0.0))
            .flex_shrink(1.0_f32),
    )
}
