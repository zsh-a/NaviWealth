//! Shared native detail and confirmation workflow pieces.

use nsh_core::prelude::*;

use crate::ui::{Btn, Icon, Type, Typo, color, icon, surface::hairline};

/// An icon tile, the object's name and what it is.
pub fn identity(glyph: Icon, title: String, sub: String) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            view()
                .w(px(40.0))
                .h(px(40.0))
                .rounded(px(crate::ui::radius::WELL))
                .bg(color::surface_2())
                .items_center()
                .justify_center()
                .child(icon(glyph, 20.0, color::ink())),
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
                        .number_of_lines(2),
                )
                .child(
                    text(sub)
                        .typo(Type::Caption)
                        .text_color(color::muted())
                        .number_of_lines(2),
                ),
        )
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
    .flex_1()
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
        .active(|s| s.bg(color::danger_soft()))
        .child(
            text(move || label())
                .typo(Type::Body)
                .text_color(color::danger()),
        )
}

/// A titled, compact group of label–value facts.
pub fn facts(title: &'static str, rows: Vec<(String, String)>) -> impl IntoElement {
    let last = rows.len().saturating_sub(1);
    group(
        title,
        view().children(
            rows.into_iter()
                .enumerate()
                .map(move |(i, (label, value))| {
                    view()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .style_when(
                                    || font_scale() > 1.2,
                                    |s| s.flex_col().items_start().gap_1(),
                                )
                                .min_h(px(44.0))
                                .py_1()
                                .child(
                                    text(label)
                                        .typo(Type::Subhead)
                                        .text_color(color::muted())
                                        .style_when(|| font_scale() <= 1.2, |s| s.flex_1())
                                        .min_w(px(0.0)),
                                )
                                .child(
                                    text(value)
                                        .typo(Type::Subhead)
                                        .tabular_nums()
                                        .text_color(color::ink())
                                        .style_when(
                                            || font_scale() <= 1.2,
                                            |s| s.text_right().max_w(relative(0.6)),
                                        )
                                        .flex_shrink(0.0),
                                ),
                        )
                        .children((i < last).then(|| hairline(0.0)))
                }),
        ),
    )
}

/// A section header and its contents on the common sheet reading plane.
pub fn group(title: &'static str, content: impl IntoElement) -> impl IntoElement {
    view()
        .gap_2()
        .pt_2()
        .child(hairline(0.0))
        .child(
            text(title)
                .typo(Type::Headline)
                .text_color(color::ink())
                .role(AccessibilityRole::Header),
        )
        .child(content)
}
