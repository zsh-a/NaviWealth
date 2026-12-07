//! Shared native detail and confirmation workflow pieces.

use nsh_core::prelude::*;

use crate::ui::{
    Icon, Type, Typo, color, icon,
    surface::{card, hairline},
    theme::space,
};

/// An icon tile, the object's name and what it is.
pub fn identity(glyph: Icon, title: String, sub: String) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(
            crate::ui::material::glass_card_face(
                view()
                    .w(px(48.0))
                    .h(px(48.0))
                    .rounded(px(14.0))
                    .items_center()
                    .justify_center(),
            )
            .child(icon(glyph, 22.0, color::INK)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    text(title)
                        .typo(Type::Headline)
                        .text_color(color::INK)
                        .number_of_lines(2),
                )
                .child(
                    text(sub)
                        .typo(Type::Caption)
                        .text_color(color::MUTED)
                        .number_of_lines(2),
                ),
        )
}

/// One of the page's two main actions: a large glass button, the first tinted.
pub fn action(
    glyph: Icon,
    label: impl Fn() -> SharedString + 'static,
    primary: bool,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    let label = std::rc::Rc::new(label);
    let spoken = label.clone();
    let shown = label.clone();
    let button = nsh_base::button()
        .on_press(press)
        .accessibility_label(move || Some(spoken()))
        .flex_1()
        .min_h(px(56.0))
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .rounded(px(18.0))
        .active(|s| s.opacity(0.75))
        .style_with(crate::ui::material::glass_card_face);
    let button = if primary {
        button.bg(color::ACCENT_SOFT.opacity(0.7))
    } else {
        button
    };
    button.child(icon(glyph, 17.0, color::INK)).child(
        text(move || shown())
            .typo(Type::Headline)
            .text_color(color::INK),
    )
}

/// A quiet destructive action in a saved record's footer. The confirmation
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
        .min_h(px(44.0))
        .items_center()
        .justify_center()
        .rounded(px(12.0))
        .active(|s| s.bg(color::DANGER_SOFT))
        .child(
            text(move || label())
                .typo(Type::Body)
                .text_color(color::DANGER),
        )
}

/// A titled glass group of label–value facts.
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
                                .min_h(px(52.0))
                                .py_2()
                                .child(
                                    text(label)
                                        .typo(Type::Subhead)
                                        .text_color(color::MUTED)
                                        .flex_1()
                                        .min_w(px(0.0)),
                                )
                                .child(
                                    text(value)
                                        .typo(Type::Subhead)
                                        .tabular_nums()
                                        .text_color(color::INK)
                                        .text_right()
                                        .max_w(relative(0.6))
                                        .flex_shrink(0.0),
                                ),
                        )
                        .children((i < last).then(|| hairline(0.0)))
                }),
        ),
    )
}

/// A titled glass group around `content`.
pub fn group(title: &'static str, content: impl IntoElement) -> impl IntoElement {
    view()
        .gap_2()
        .child(
            text(title)
                .typo(Type::Subhead)
                .text_color(color::MUTED)
                .role(AccessibilityRole::Header),
        )
        .child(card().px(px(space::CARD)).py_1().child(content))
}
