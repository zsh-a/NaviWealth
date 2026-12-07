//! Page-scale semantic layout. Every press still goes through the accepted
//! extension action lease; the native design system owns all spatial tokens.
use std::rc::Rc;

use navi_extensions::{
    ActionIcon, ActionVariant, BarItem, FigureScale, SegmentAction, ToolbarAction, View as Node,
};
use nsh_base::button;
use nsh_core::prelude::*;

use super::{action_target, controls::Mount, invoke_action, render_inner};
use crate::ui::{
    Btn, Icon, Type, Typo, color, icon, material, radius, space, surface, toolbar::ToolbarIcon,
};

fn glyph(icon: ActionIcon) -> Icon {
    match icon {
        ActionIcon::Food => Icon::Utensils,
        ActionIcon::Transaction => Icon::Wallet,
        ActionIcon::Weight => Icon::Scale,
        ActionIcon::Garmin => Icon::Watch,
        ActionIcon::Event => Icon::Pulse,
        ActionIcon::Account => Icon::Bank,
        ActionIcon::Holding => Icon::Chart,
        ActionIcon::Calendar => Icon::Calendar,
        ActionIcon::Search => Icon::Search,
        ActionIcon::Add => Icon::Plus,
        ActionIcon::Settings => Icon::Sliders,
        ActionIcon::Edit => Icon::Pencil,
        ActionIcon::Receipt => Icon::Receipt,
        ActionIcon::Clock => Icon::Watch,
        ActionIcon::Sparkle => Icon::Conversation,
        ActionIcon::More => Icon::List,
    }
}

pub(super) fn page(
    title: &str,
    subtitle: Option<&str>,
    toolbar: &[ToolbarAction],
    children: &[Node],
    mount: Option<&Mount>,
    show_foreground: bool,
) -> AnyElement {
    let header = view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap_1()
                .child(
                    text(title.to_owned())
                        .typo(Type::LargeTitle)
                        .text_color(color::INK)
                        .role(AccessibilityRole::Header)
                        .number_of_lines(1)
                        .shrink_to_fit(0.75),
                )
                .children(subtitle.map(|value| {
                    text(value.to_owned())
                        .typo(Type::Subhead)
                        .text_color(color::MUTED)
                })),
        )
        .children(toolbar.iter().map(|item| {
            let target = action_target(mount, &item.action);
            let enabled = target.is_some();
            let label = if item.icon == ActionIcon::Settings {
                crate::i18n::s().settings.to_owned()
            } else {
                item.label.clone()
            };
            ToolbarIcon::new(glyph(item.icon), move || label.clone().into())
                .on_press(move || {
                    if let Some(target) = &target {
                        invoke_action(target);
                    }
                })
                .disabled(!enabled)
                .test_id(&format!("extension-action-{}", item.action))
        }));
    view()
        .gap_3()
        .child(header)
        .children(show_foreground.then(super::foreground_cards))
        .children(children.iter().map(|node| render_inner(node, mount)))
        .into_element()
}

pub(super) fn row(children: &[Node], mount: Option<&Mount>) -> AnyElement {
    view()
        .flex_row()
        .gap_3()
        .style_when(|| font_scale() > 1.2, |s| s.flex_col())
        .children(children.iter().map(|node| {
            view()
                .flex_1()
                .min_w(px(0.0))
                .style_when(|| font_scale() > 1.2, |s| s.flex_grow(0.0).basis(auto()))
                .child(render_inner(node, mount))
        }))
        .into_element()
}

fn section_content(
    title: Option<&str>,
    children: &[Node],
    mount: Option<&Mount>,
    divider: bool,
) -> AnyElement {
    let plane = if divider { surface::section() } else { view() };
    plane
        .gap_2()
        .children(title.map(|title| {
            text(title.to_owned())
                .typo(Type::Headline)
                .text_color(color::INK)
                .role(AccessibilityRole::Header)
        }))
        .children(children.iter().map(|node| render_inner(node, mount)))
        .into_element()
}

pub(super) fn section(title: Option<&str>, children: &[Node], mount: Option<&Mount>) -> AnyElement {
    section_content(title, children, mount, true)
}

pub(super) fn surface_view(children: &[Node], mount: Option<&Mount>) -> AnyElement {
    surface::card()
        .p(px(space::CARD))
        .gap_2()
        .children(children.iter().enumerate().map(|(index, node)| match node {
            Node::Section { title, children } if index == 0 => {
                section_content(title.as_deref(), children, mount, false)
            }
            _ => render_inner(node, mount),
        }))
        .into_element()
}

pub(super) fn figure(
    label: &str,
    value: &str,
    caption: Option<&str>,
    scale: FigureScale,
) -> AnyElement {
    let size = match scale {
        FigureScale::Display => Type::Display,
        FigureScale::Lead => Type::Lead,
        FigureScale::Tile => Type::Figure,
    };
    view()
        .min_w(px(0.0))
        .gap_1()
        .child(
            text(label.to_owned())
                .typo(Type::Subhead)
                .text_color(color::MUTED),
        )
        .child(
            text(value.to_owned())
                .typo(size)
                .text_color(color::INK)
                .tabular_nums()
                .number_of_lines(2)
                .shrink_to_fit(0.7),
        )
        .children(caption.map(|value| {
            text(value.to_owned())
                .typo(Type::Caption)
                .text_color(color::MUTED)
        }))
        .into_element()
}

pub(super) fn action_button(
    label: &str,
    action: &str,
    variant: ActionVariant,
    glyph_name: Option<ActionIcon>,
    mount: Option<&Mount>,
) -> AnyElement {
    let target = action_target(mount, action);
    let enabled = target.is_some();
    let label = label.to_owned();
    let mut button = match variant {
        ActionVariant::Primary => Btn::primary(),
        ActionVariant::Tonal => Btn::tonal(),
        ActionVariant::Ghost => Btn::ghost(),
    };
    if let Some(name) = glyph_name {
        button = button.icon(glyph(name));
    }
    button
        .label(move || label.clone().into())
        .disabled(move || !enabled)
        .on_press(move || {
            if let Some(target) = &target {
                invoke_action(target);
            }
        })
        .test_id(&format!("extension-action-{action}"))
        .into_element()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn action_row(
    label: &str,
    subtitle: Option<&str>,
    value: Option<&str>,
    time: Option<&str>,
    action: &str,
    glyph_name: Option<ActionIcon>,
    mount: Option<&Mount>,
) -> AnyElement {
    let target = action_target(mount, action);
    let enabled = target.is_some();
    let caption = subtitle.map(str::to_owned);
    let amount = value.map(str::to_owned);
    let long_amount = value.is_some_and(|value| value.chars().count() > 17);
    let stack_amount = move || long_amount || font_scale() > 1.25;
    let row = button()
        .min_h(px(54.0))
        .py_2()
        .flex_row()
        .items_center()
        .gap_3()
        .rounded(px(radius::FIELD))
        .active(|s| s.bg(color::SURFACE_2))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK))
        .disabled(!enabled)
        .on_press(move || {
            if let Some(target) = &target {
                invoke_action(target);
            }
        })
        .test_id(&format!("extension-action-{action}"))
        .children(time.map(|value| {
            view().w(px(48.0)).flex_shrink_0().gap_1().child(
                text(value.to_owned())
                    .typo(Type::Caption)
                    .text_color(color::MUTED)
                    .tabular_nums(),
            )
        }))
        .children(time.map(|_| {
            view()
                .size(px(5.0))
                .rounded_full()
                .bg(color::INK)
                .flex_shrink_0()
        }))
        .children(glyph_name.map(|name| {
            material::glass_control(view().size(px(36.0)).flex_shrink_0().rounded_full())
                .items_center()
                .justify_center()
                .child(icon(glyph(name), 18.0, color::INK))
        }))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap_1()
                .child(
                    text(label.to_owned())
                        .typo(Type::Headline)
                        .text_color(color::INK),
                )
                .children(
                    caption
                        .map(|caption| text(caption).typo(Type::Subhead).text_color(color::MUTED)),
                )
                .children(amount.clone().map(|amount| {
                    text(amount)
                        .typo(Type::Body)
                        .text_color(color::INK)
                        .tabular_nums()
                        .style_when(move || !stack_amount(), |s| s.hidden())
                })),
        )
        .children(amount.map(|amount| {
            text(amount)
                .typo(Type::Headline)
                .text_color(color::INK)
                .tabular_nums()
                .flex_shrink(0.0)
                .style_when(stack_amount, |s| s.hidden())
        }))
        .children(
            (value.is_none() && time.is_none())
                .then(|| icon(Icon::ChevronRight, 14.0, color::MUTED)),
        );
    row.into_element()
}

pub(super) fn segments(
    group: Option<&str>,
    options: &[SegmentAction],
    mount: Option<&Mount>,
) -> AnyElement {
    view()
        .flex_row()
        .gap_2()
        .style_when(|| font_scale() > 1.35, |s| s.flex_col())
        .children(options.iter().map(|option| {
            let target = action_target(mount, &option.action);
            let enabled = target.is_some();
            let selected = option.selected;
            let label = group.map_or_else(
                || option.label.clone(),
                |name| format!("{name}: {}", option.label),
            );
            button()
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(44.0))
                .gap_1()
                .py_1()
                .items_center()
                .justify_center()
                .style_when(|| font_scale() > 1.35, |s| s.flex_grow(0.0).basis(auto()))
                .selected(selected)
                .disabled(!enabled)
                .accessibility_label(Some(label.into()))
                .on_press(move || {
                    if let Some(target) = &target {
                        invoke_action(target);
                    }
                })
                .test_id(&format!("extension-action-{}", option.action))
                .child(
                    text(option.label.clone())
                        .typo(Type::Body)
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_center()
                        .text_color(if selected { color::INK } else { color::MUTED }),
                )
                .children(option.detail.clone().map(|detail| {
                    text(detail)
                        .typo(Type::Caption)
                        .text_color(color::MUTED)
                        .text_center()
                }))
                .child(
                    view()
                        .w(px(16.0))
                        .h(px(2.0))
                        .rounded_full()
                        .bg(if selected {
                            color::INK
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }),
                )
        }))
        .into_element()
}

fn day_header(title: &str, subtitle: Option<&str>) -> AnyElement {
    material::page_header(view())
        .py_2()
        .gap_1()
        .child(
            text(title.to_owned())
                .typo(Type::Headline)
                .text_color(color::INK)
                .role(AccessibilityRole::Header),
        )
        .children(subtitle.into_iter().flat_map(str::lines).map(|value| {
            text(value.to_owned())
                .typo(Type::Caption)
                .text_color(color::MUTED)
        }))
        .into_element()
}

pub(super) fn timeline_day(
    title: &str,
    subtitle: Option<&str>,
    children: &[Node],
    mount: Option<&Mount>,
) -> AnyElement {
    view()
        .gap_1()
        .child(day_header(title, subtitle))
        .children(children.iter().map(|node| render_inner(node, mount)))
        .into_element()
}

/// Bounded day groups become a native measured list with sticky day cells.
/// The host scroll view owns the viewport; record identities survive pagination.
pub(super) fn timeline(children: &[Node], mount: Option<&Mount>) -> AnyElement {
    #[derive(Clone)]
    struct Cell {
        key: String,
        node: Node,
    }
    let mut cells = Vec::new();
    let mut sticky = Vec::new();
    for node in children {
        let Node::TimelineDay {
            title,
            subtitle,
            children,
        } = node
        else {
            continue;
        };
        sticky.push(cells.len());
        cells.push(Cell {
            key: format!("day:{title}"),
            node: Node::TimelineDay {
                title: title.clone(),
                subtitle: subtitle.clone(),
                children: Vec::new(),
            },
        });
        for (index, node) in children.iter().enumerate() {
            let identity = match node {
                Node::ActionRow { key: Some(key), .. } => key.clone(),
                Node::ActionRow { action, .. } | Node::ActionButton { action, .. } => {
                    action.clone()
                }
                _ => index.to_string(),
            };
            cells.push(Cell {
                key: format!("{title}:{identity}"),
                node: node.clone(),
            });
        }
    }
    let cells = Rc::new(cells);
    let count = cells.len();
    let keys = cells
        .iter()
        .map(|cell| cell.key.clone())
        .collect::<Vec<_>>();
    let mount = mount.cloned();
    virtual_list(
        move || count,
        move |at| {
            let cells = cells.clone();
            let mount = mount.clone();
            dynamic(move || {
                cells
                    .get(at.index())
                    .map(|cell| render_inner(&cell.node, mount.as_ref()))
            })
        },
    )
    .key("extension-timeline")
    .test_id("extension-timeline")
    .keys(move || keys.clone())
    .estimated_item_size(px(62.0))
    .viewport(nsh_core::ListViewport::Parent)
    .sticky_header_indices(sticky)
    .sticky_header_offset(px(0.0))
    .into_element()
}

pub(super) fn ribbon(items: &[BarItem]) -> AnyElement {
    let ratios = items
        .iter()
        .map(|item| (super::number(&item.value) / super::number(&item.max)) as f32)
        .collect::<Vec<_>>();
    let strip = view().flex_row().gap(px(3.0)).h(px(8.0)).children(
        ratios
            .into_iter()
            .enumerate()
            .filter(|(_, ratio)| *ratio > 0.0)
            .map(|(i, ratio)| {
                view()
                    .h_full()
                    .w(px(0.0))
                    .flex_grow(ratio)
                    .rounded_full()
                    .bg(color::ALLOCATION[i % color::ALLOCATION.len()])
            }),
    );
    view()
        .gap_3()
        .child(strip)
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_3()
                .children(items.iter().enumerate().map(|(i, item)| {
                    view()
                        .flex_row()
                        .items_start()
                        .gap_2()
                        .child(
                            view()
                                .size(px(7.0))
                                .rounded_full()
                                .bg(color::ALLOCATION[i % color::ALLOCATION.len()])
                                .mt_1(),
                        )
                        .child(
                            view()
                                .gap_1()
                                .child(
                                    text(item.label.clone())
                                        .typo(Type::Caption)
                                        .text_color(color::MUTED),
                                )
                                .child(
                                    text(item.display.clone())
                                        .typo(Type::Body)
                                        .text_color(color::INK)
                                        .tabular_nums(),
                                ),
                        )
                })),
        )
        .into_element()
}
