//! Shared native detail and confirmation workflow pieces.

use nsh_core::prelude::*;

use crate::ui::{Btn, Icon, Type, Typo, color, icon, surface::hairline};

/// Use the same line glyph as the row that opened this detail.
pub fn identity(glyph: Icon, title: String, sub: String) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            view()
                .size(px(44.0))
                .rounded(px(crate::ui::theme::radius::WELL))
                .items_center()
                .justify_center()
                .bg(if matches!(glyph, Icon::Check) {
                    color::positive_soft()
                } else {
                    color::accent_soft()
                })
                .child(if matches!(glyph, Icon::Check) {
                    icon(glyph, 23.0, color::positive())
                } else {
                    icon(glyph, 23.0, color::accent_ink())
                }),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    text(title)
                        .typo(Type::Title)
                        .text_color(color::ink())
                        .role(AccessibilityRole::Header),
                )
                .child(text(sub).typo(Type::Caption).text_color(color::muted())),
        )
}

/// The reading header keeps rare actions behind one consistent control.
pub(crate) fn record_header(
    title: impl Fn() -> SharedString + 'static,
    shortcut: impl IntoElement,
    more: impl Fn() + 'static,
    close: impl Fn() + 'static,
) -> View {
    use crate::ui::{
        IconBtn,
        sheet::{header_title, sheet_close},
    };
    view()
        .flex_row()
        .items_center()
        .child(header_title(title, None))
        .child(shortcut)
        .child(
            IconBtn::new(Icon::More, || {
                crate::i18n::catalog::copy("More actions", "更多操作").into()
            })
            .on_press(more)
            .test_id("record-more"),
        )
        .child(sheet_close(|| crate::i18n::s().close.into(), close))
}

/// One primary action and an optional secondary action share the button
/// language of every editor and confirmation.
pub fn action(
    glyph: Icon,
    label: impl Fn() -> SharedString + 'static,
    primary: bool,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    if primary {
        Btn::primary()
    } else {
        Btn::secondary()
    }
    .icon(glyph)
    .label(label)
    .on_press(press)
    .px_2()
    .min_w(px(0.0))
    .style_when(|| font_scale() <= 1.2, |s| s.flex_1())
    .min_h(px(48.0))
}

/// A quiet destructive action at the end of a saved record. The confirmation
/// (where needed) owns the stronger danger treatment.
pub fn delete_action(
    label: impl Fn() -> SharedString + 'static,
    disabled: impl Fn() -> bool + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = std::rc::Rc::new(label);
    let spoken = label.clone();
    nsh_base::button()
        .on_press(press)
        .disabled(disabled)
        .accessibility_label(move || Some(spoken()))
        .min_h(px(48.0))
        .items_center()
        .justify_center()
        .rounded(px(12.0))
        .flex_row()
        .gap_2()
        .active(|s| s.bg(color::danger_soft()))
        .child(icon(Icon::Trash, 16.0, color::danger()))
        .child(
            text(move || label())
                .typo(Type::Callout)
                .text_color(color::danger()),
        )
}

/// Receipt values use the whole line when the trailing column would split
/// an amount, its unit, or a long account name.
pub fn fact(label: impl Into<String>, value: String) -> View {
    let width = value
        .chars()
        .map(|c| if c.is_ascii() { 8.0 } else { 15.0 })
        .sum::<f32>();
    let stacked = move || {
        font_scale() > 1.2
            || width * font_scale()
                > (window().width.0 - 2.0 * crate::ui::space::GUTTER - 24.0) * 0.6
    };
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .style_when(stacked, |s| s.flex_col().items_start().gap_1())
        .min_h(px(44.0))
        .py_1()
        .child(
            text(label.into())
                .typo(Type::Subhead)
                .text_color(color::muted())
                .style_when(move || !stacked(), |s| s.flex_1())
                .min_w(px(0.0)),
        )
        .child(
            text(value)
                .typo(Type::Body)
                .tabular_nums()
                .text_color(color::ink())
                .style_when(move || !stacked(), |s| s.text_right().max_w(relative(0.6))),
        )
}

pub fn linked_fact(label: String, value: String, press: impl Fn() + 'static) -> impl IntoElement {
    crate::ui::surface::row_button(press)
        .px_0()
        .py_1()
        .min_h(px(crate::ui::theme::size::TOUCH))
        .gap_2()
        .child(fact(label, value).flex_1().min_w(px(0.0)))
        .child(icon(Icon::ChevronRight, 15.0, color::muted()))
}

/// A titled, compact group of label–value facts.
pub fn facts(title: &'static str, rows: Vec<(String, String)>) -> impl IntoElement {
    group(
        title,
        view().children(rows.into_iter().enumerate().map(|(i, (label, value))| {
            view()
                .child((i > 0).then(|| hairline(0.0)))
                .child(fact(label, value))
        })),
    )
}

/// A section header and its contents on the common sheet reading plane.
pub fn group(title: &'static str, content: impl IntoElement) -> impl IntoElement {
    view()
        .gap_2()
        .pt_3()
        .child(hairline(0.0))
        .child(
            text(title)
                .typo(Type::Subhead)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color::muted())
                .role(AccessibilityRole::Header),
        )
        .child(content)
}
