//! Currency presentation; string formatting is shared with data projections.
pub use crate::i18n::money_format::{account_label, format, grouped, signed, unit_price};
pub(crate) use crate::i18n::money_format::{decorate, format_wide};
use crate::ui::{Type, Typo};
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

/// Keep the sign, currency and cents in one text run for selection and speech.
/// A long balance steps down through the figure scale without losing digits.
/// Reserve any width taken by card padding or adjacent controls beyond the page gutters.
pub fn headline(
    written: String,
    preferred: Type,
    tint: AdaptiveColor,
    reserved: f32,
) -> impl IntoElement {
    let (whole, fraction) = crate::ui::figures::split_decimals(&written);
    let prefix_len = whole.find(|c: char| c.is_ascii_digit()).unwrap_or_default();
    let (prefix, major) = whole.split_at(prefix_len);
    let ems = prefix.chars().count() as f32 * 0.42
        + major
            .chars()
            .map(|c| if c.is_ascii_digit() { 0.61 } else { 0.32 })
            .sum::<f32>()
        + fraction.len() as f32 * 0.44;
    let (prefix, major, fraction) = (prefix.to_owned(), major.to_owned(), fraction.to_owned());
    dynamic(move || {
        let room = (window().width.0 - 2.0 * crate::ui::space::GUTTER - reserved) / font_scale();
        let role = [
            preferred,
            Type::Report,
            Type::Lead,
            Type::Figure,
            Type::Headline,
            Type::Amount,
        ]
        .into_iter()
        .find(|role| role.metrics().0 <= preferred.metrics().0 && role.metrics().0 * ems <= room)
        .unwrap_or(Type::Body);
        let size = role.metrics().0;
        text("")
            .typo(role)
            .tabular_nums()
            .text_color(tint)
            .child(text(prefix.clone()).text_size(px(size * 0.60)))
            .child(text(major.clone()))
            .child(
                text(fraction.clone())
                    .text_size(px(size * 0.70))
                    .text_color(tint.opacity(0.84)),
            )
    })
}
