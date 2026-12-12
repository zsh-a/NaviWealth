//! Dense list anatomy for management and detail pages. A group owns the tonal
//! surface; a row owns its leading glyph, primary label, and trailing state.

use nsh_core::prelude::*;

use super::{Icon, Type, Typo, color, icon, space, surface::row_button};

pub const GLYPH_SLOT: f32 = 22.0;
pub const GAP: f32 = 12.0;
pub const ROW: f32 = 52.0;
pub const INSET: f32 = 16.0;

/// Leave the group as one surface. Only the small line icon carries the accent.
pub fn glyph(glyph: Icon) -> View {
    view()
        .size(px(GLYPH_SLOT))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(icon(glyph, 19.0, color::accent_ink()))
}

/// Pressable list row with a full-width target and a compact minimum height.
pub fn row(press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    row_button(press)
        .min_h(px(ROW))
        .px(px(INSET))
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
        let available = window().width.0
            - 2.0 * space::GUTTER
            - 2.0 * INSET
            - GLYPH_SLOT
            - 2.0 * GAP
            - 15.0
            - 12.0;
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
                .typo(Type::Body)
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
