//! Dense list anatomy for management and detail pages. Rows share the page
//! gutter and align their glyphs, primary labels and trailing states.

use nsh_core::prelude::*;

use super::{Icon, Type, Typo, color, icon, space, surface::row_button};

pub const GLYPH_SLOT: f32 = 24.0;
pub const GAP: f32 = 12.0;
pub const ROW: f32 = 54.0;

/// One unboxed line glyph across management pages.
pub fn glyph(glyph: Icon) -> View {
    view()
        .size(px(GLYPH_SLOT))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(icon(glyph, 20.0, color::accent_ink))
}

/// Pressable list row with a full-width target and a compact minimum height.
pub fn row(press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    row_button(press)
        .rounded(px(super::radius::WELL))
        .border_curve(BorderCurve::Continuous)
        .min_h(px(ROW))
        .px_0()
        .py(px(8.0))
        .gap(px(GAP))
}

/// Keep a short state alongside the primary title. A long status or accessibility
/// font scale gives the state a separate line rather than truncating it.
pub fn title_status(
    title: impl Fn() -> String + 'static,
    status: impl Fn() -> String + 'static,
    tint: impl Fn() -> AdaptiveColor + 'static,
) -> View {
    let title = computed(title);
    let status = computed(status);
    let tint = computed(tint);
    // This is a conservative layout decision, not a string truncation rule.
    // The native text wraps normally at either width, including translated copy.
    let estimated = |text: &str, latin: f32, wide: f32| {
        text.chars()
            .map(|c| if c.is_ascii() { latin } else { wide })
            .sum::<f32>()
    };
    let stacked = computed(move || {
        let available =
            window().width.0 - 2.0 * space::GUTTER - GLYPH_SLOT - 2.0 * GAP - 15.0 - 12.0;
        let needed = title.with(|v| estimated(v, 7.5, 15.0))
            + status.with(|v| estimated(v, 6.7, 13.0))
            + 24.0;
        font_scale() > 1.2 || needed * font_scale() > available
    });
    view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .style_when(move || stacked.get(), |s| s.flex_col().items_start().gap(px(2.0)))
        .child(
            text(move || title.get())
                .typo(Type::Callout)
                .text_color(color::ink())
                .min_w(px(0.0))
                .style_when(move || !stacked.get(), |s| s.flex_1()),
        )
        .child(
            view()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .style_when(move || status.with(String::is_empty), |s| s.hidden())
                .style_when(move || !stacked.get(), |s| s.max_w(relative(0.56)))
                .child(when(
                    move || matches!(tint.get(), t if t == color::positive() || t == color::caution() || t == color::danger()),
                    move || view().size(px(6.0)).rounded_full().flex_shrink_0()
                        .bg(move || tint.get()).accessibility_elements_hidden(true),
                ))
                .child(
                    text(move || status.get())
                        .typo(Type::Subhead)
                        .text_color(move || tint.get())
                        .flex_shrink(1.0)
                        .min_w(px(0.0))
                        .style_when(move || !stacked.get(), |s| s.text_right()),
                ),
        )
}

/// The same single-selection row in inline drafts and saved-record pickers.
pub fn option(name: String, selected: bool, press: impl Fn() + 'static) -> impl IntoElement {
    row(press)
        .accessibility_label(Some(name.clone().into()))
        .selected(selected)
        .px_2()
        .rounded(px(super::radius::FIELD))
        .style_when(move || selected, |s| s.bg(color::accent_soft()))
        .child(
            text(name)
                .typo(Type::Body)
                .flex_1()
                .min_w(px(0.0))
                .text_color(if selected {
                    color::accent_ink()
                } else {
                    color::ink()
                }),
        )
        .child(selected.then(|| icon(Icon::Check, 18.0, color::accent_ink())))
}
