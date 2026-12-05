//! The one renderer for extension views: each node of the vocabulary maps to an existing
//! component, so extensions inherit the themes, type scale and touch targets and can never
//! inject markup (every string is text). A slot is one call in a page.

use navi_extensions::{Slot, View as Node};
use nsh_core::prelude::*;

use super::{
    Typo,
    surface::{card, hairline},
    theme::{Type, color, space},
};
use crate::data::extensions;

/// Everything extensions contributed to `slot`; each contribution names its extension and is
/// isolated, so one that fails to render disappears alone.
pub fn slot(slot: Slot) -> AnyElement {
    dynamic(move || {
        extensions::views(slot)
            .into_iter()
            .map(|(name, node)| catch_error(move || frame(name.clone(), &node), |_, _| ()))
            .collect::<Vec<_>>()
    })
}

fn frame(name: String, node: &Node) -> AnyElement {
    card()
        .p(px(space::GUTTER))
        .gap_2()
        .child(render(node))
        .child(
            text(format!("由扩展「{name}」提供"))
                .typo(Type::Subhead)
                .text_color(color::MUTED)
                .number_of_lines(1),
        )
        .into_element()
}

fn render(node: &Node) -> AnyElement {
    match node {
        Node::Card { title, children } => view()
            .gap_2()
            .child(
                text(title.clone())
                    .typo(Type::Headline)
                    .text_color(color::INK)
                    .role(AccessibilityRole::Header),
            )
            .children(children.iter().map(render).collect::<Vec<_>>())
            .into_element(),
        Node::Metric { value, caption } => view()
            .gap_1()
            .child(
                text(value.clone())
                    .typo(Type::Figure)
                    .text_color(color::INK),
            )
            .children(
                caption
                    .clone()
                    .map(|c| text(c).typo(Type::Subhead).text_color(color::MUTED)),
            )
            .into_element(),
        Node::List { items } => view()
            .children(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        view().children((i > 0).then(|| hairline(0.0))).child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .min_h(px(44.0))
                                .gap_3()
                                .child(
                                    view()
                                        .flex_1()
                                        .child(
                                            text(item.title.clone())
                                                .typo(Type::Body)
                                                .text_color(color::BODY)
                                                .number_of_lines(1),
                                        )
                                        .children(item.sub.clone().map(|s| {
                                            text(s).typo(Type::Subhead).text_color(color::MUTED)
                                        })),
                                )
                                .child(
                                    text(item.value.clone())
                                        .typo(Type::Body)
                                        .text_color(color::INK),
                                ),
                        )
                    })
                    .collect::<Vec<_>>(),
            )
            .into_element(),
        Node::Text { text: t } => text(t.clone())
            .typo(Type::Body)
            .text_color(color::BODY)
            .into_element(),
    }
}
