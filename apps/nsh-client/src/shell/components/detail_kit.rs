//! Shared native detail and confirmation workflow pieces.

use nsh_core::prelude::*;

use crate::ui::{Btn, Icon, Type, Typo, color, icon, surface::hairline};

/// Present the number and unit on one baseline; let them wrap at large text sizes.
pub(crate) fn measurement(value: String, unit: impl IntoReactive<SharedString>) -> View {
    view()
        .flex_row()
        .items_baseline()
        .flex_wrap()
        .gap_2()
        .child(
            text(value)
                .typo(Type::Display)
                .style_when(
                    || window().width.0 / font_scale() < 300.0,
                    |s| s.typo(Type::Lead),
                )
                .tabular_nums()
                .text_color(color::ink()),
        )
        .child(text(unit).typo(Type::Headline).text_color(color::muted()))
}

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

/// The reading header names the record itself. Edit stays one quiet tap away
/// and rare actions share the menu, so nothing competes with the content.
pub(crate) fn record_header(
    title: impl Fn() -> SharedString + 'static,
    subtitle: impl Fn() -> SharedString + 'static,
    edit: Option<nsh_base::ButtonElement>,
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
        .child(header_title(title, Some(Box::new(subtitle))))
        .child(edit.map(|edit| edit.test_id("record-edit")))
        .child(
            IconBtn::new(Icon::More, || {
                crate::i18n::catalog::copy("More actions", "更多操作").into()
            })
            .on_press(more)
            .test_id("record-more"),
        )
        .child(sheet_close(|| crate::i18n::s().close.into(), close))
}

/// A quiet destructive action at the end of a saved record. The confirmation
/// (where needed) owns the stronger danger treatment.
pub fn delete_action(
    label: impl Fn() -> SharedString + 'static,
    disabled: impl Fn() -> bool + 'static,
    press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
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
        .child(icon(Icon::Trash, 20.0, color::danger()))
        .child(
            text(move || label())
                .typo(Type::Callout)
                .text_color(color::danger()),
        )
}

/// One row of a record's More menu; every label starts on the same edge.
pub(crate) fn menu_row(button: Btn, press: impl Fn() + 'static) -> nsh_base::ButtonElement {
    button.on_press(press).justify_start().px_1()
}

/// The menu's last row, set apart from the ordinary actions.
pub(crate) fn menu_delete(
    label: impl Fn() -> SharedString + 'static,
    disabled: impl Fn() -> bool + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .gap_1()
        .child(hairline(0.0))
        .child(delete_action(label, disabled, press).justify_start().px_1())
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
        .min_h(px(38.0))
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

/// A compact group of label–value facts; an empty title needs no heading.
pub fn facts(title: &'static str, rows: Vec<(String, String)>) -> impl IntoElement {
    group(
        title,
        view().children(rows.into_iter().enumerate().map(|(i, (label, value))| {
            let row = fact(label, value);
            if i == 0 {
                row
            } else {
                row.border_t(|| px(crate::ui::surface::HAIRLINE.max(pixel_ratio().recip())))
                    .border_color(color::line())
            }
        })),
    )
}

/// A section header and its contents on the common sheet reading plane.
pub fn group(title: &'static str, content: impl IntoElement) -> impl IntoElement {
    view()
        .gap_1()
        .pt_2()
        .border_t(|| px(crate::ui::surface::HAIRLINE.max(pixel_ratio().recip())))
        .border_color(color::line())
        .child((!title.is_empty()).then(|| {
            text(title)
                .typo(Type::Subhead)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color::muted())
                .role(AccessibilityRole::Header)
        }))
        .child(content)
}
