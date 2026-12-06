//! Shared pieces of the V5 detail pages (the prototype's detail-account, detail-holding and
//! alloc-breakdown): an identity row, the change line, a quiet sparkline, a pair of glass
//! actions, and titled glass groups of facts or rows.

use nsh_base::plot::{Curve, Scale, area, line, plot};
use nsh_core::{
    element::{RowAccessor, Rows},
    prelude::*,
};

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
            crate::ui::material::glass_card(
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

/// "Compared with … +¥x · …": the label muted, the change toned, the rest muted.
pub fn change_line(
    label: String,
    change: Option<(String, i64)>,
    tail: Option<String>,
) -> impl IntoElement {
    view()
        .flex_row()
        .flex_wrap()
        .items_baseline()
        .gap_x(px(6.0))
        .child(text(label).typo(Type::Subhead).text_color(color::MUTED))
        .children(change.map(|(text_value, sign)| {
            text(text_value)
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(if sign > 0 {
                    color::POSITIVE
                } else if sign < 0 {
                    color::DANGER
                } else {
                    color::MUTED
                })
        }))
        .children(tail.map(|t| {
            text(format!("· {t}"))
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(color::MUTED)
        }))
}

/// A quiet line of `values` (oldest first) with a dot on the latest; nothing for fewer than two.
pub fn sparkline(values: Vec<f64>) -> Option<AnyElement> {
    if values.len() < 2 {
        return None;
    }
    let low = values.iter().copied().fold(f64::INFINITY, f64::min);
    let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let pad = ((high - low) * 0.14).max(1.0);
    let n = values.len();
    let rows = |xs: Vec<f64>, ys: Vec<f64>| {
        let len = xs.len();
        Rows::from_columns(len, [("x".into(), xs), ("y".into(), ys)])
    };
    let xs: Vec<f64> = (0..n).map(|i| i as f64).collect();
    let all = rows(xs.clone(), values.clone());
    let last = rows(vec![(n - 1) as f64], vec![values[n - 1]]);
    Some(
        plot()
            .h(px(72.0))
            .interactive(false)
            .x_scale(Scale::Linear {
                domain: Some([0.0, (n - 1) as f64 + 0.4]),
                reverse: false,
            })
            .y_scale(Scale::Linear {
                domain: Some([low - pad, high + pad]),
                reverse: false,
            })
            .child(
                area()
                    .data(Some(all.clone()))
                    .x(Some(RowAccessor::from("x")))
                    .y1(Some(RowAccessor::from("y")))
                    .y0(Some((low - pad).into()))
                    .curve(Curve::Linear)
                    .background_style(|s| {
                        s.bg_linear_to_b()
                            .gradient_from(color::INK.opacity(0.12))
                            .gradient_to(color::INK.opacity(0.0))
                    }),
            )
            .child(
                line()
                    .data(Some(all))
                    .x(Some(RowAccessor::from("x")))
                    .y(Some(RowAccessor::from("y")))
                    .curve(Curve::Linear)
                    .stroke_width(px(1.5))
                    .text_color(color::INK),
            )
            .child(
                line()
                    .data(Some(last))
                    .x(Some(RowAccessor::from("x")))
                    .y(Some(RowAccessor::from("y")))
                    .dot(true)
                    .stroke_width(px(1.75))
                    .text_color(color::INK),
            )
            .into_element(),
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
        .style_with(crate::ui::material::glass_card);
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
