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

#[derive(Clone, Copy)]
struct Rail {
    first: bool,
    last: bool,
}

fn timeline_rail(rail: Rail) -> AnyElement {
    // The rail occupies the whole measured row, so it remains continuous
    // through wrapped captions, tall amounts and accessibility text sizes.
    const CENTER: f32 = 19.0;
    view()
        .relative()
        .w(px(12.0))
        .flex_shrink_0()
        .accessibility_elements_hidden(true)
        .test_id("extension-timeline-rail")
        .children((!rail.first || !rail.last).then(|| {
            let line = view()
                .absolute()
                .left(px(5.5))
                .w(px(1.0))
                .bg(color::LINE_STRONG);
            if rail.last {
                line.top_0().h(px(CENTER))
            } else {
                line.top(px(if rail.first { CENTER } else { 0.0 }))
                    .bottom_0()
            }
        }))
        .child(
            view()
                .absolute()
                .left(px(1.5))
                .top(px(CENTER - 4.5))
                .size(px(9.0))
                .rounded_full()
                .bg(color::INK)
                .border(px(2.0))
                .border_color(color::CANVAS),
        )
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
    action_row_layout(
        label, subtitle, value, time, action, glyph_name, mount, None,
    )
}

#[allow(clippy::too_many_arguments)]
fn action_row_layout(
    label: &str,
    subtitle: Option<&str>,
    value: Option<&str>,
    time: Option<&str>,
    action: &str,
    glyph_name: Option<ActionIcon>,
    mount: Option<&Mount>,
    rail: Option<Rail>,
) -> AnyElement {
    let target = action_target(mount, action);
    let enabled = target.is_some();
    let caption = subtitle.map(str::to_owned);
    let amount = value.map(str::to_owned);
    let long_amount = value.is_some_and(|value| value.chars().count() > 17 || value.contains('\n'));
    let stack_amount = move || long_amount || font_scale() > 1.25;
    let in_timeline = rail.is_some();
    button()
        .min_h(px(if in_timeline { 60.0 } else { 54.0 }))
        .flex_row()
        .style_with(move |s| {
            if in_timeline {
                s.items_stretch().gap_2()
            } else {
                s.items_center().py_2().gap_3()
            }
        })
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
        .children(time.or(in_timeline.then_some("—")).map(|value| {
            view()
                .w(px(44.0))
                .flex_shrink_0()
                .style_with(move |s| if in_timeline { s.pt(px(11.0)) } else { s })
                .child(
                    text(value.to_owned())
                        .typo(Type::Caption)
                        .text_color(color::MUTED)
                        .tabular_nums(),
                )
        }))
        .children(rail.map(timeline_rail))
        .children((!in_timeline && time.is_some()).then(|| {
            view()
                .size(px(5.0))
                .rounded_full()
                .bg(color::INK)
                .flex_shrink_0()
        }))
        .children(glyph_name.filter(|_| !in_timeline).map(|name| {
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
                .style_with(move |s| if in_timeline { s.py_2() } else { s })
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
                .typo(if in_timeline {
                    Type::Body
                } else {
                    Type::Headline
                })
                .text_color(color::INK)
                .tabular_nums()
                .flex_shrink(0.0)
                .style_with(move |s| if in_timeline { s.pt_2() } else { s })
                .style_when(stack_amount, |s| s.hidden())
        }))
        .children(
            (!in_timeline && value.is_none() && time.is_none())
                .then(|| icon(Icon::ChevronRight, 14.0, color::MUTED)),
        )
        .into_element()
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

fn day_header(day: &str, caption: Option<&str>, facts: &[String], gutter: f32) -> AnyElement {
    use crate::{data::clock, domain::meal::Day, i18n::s};
    let date: Day = day.parse().expect("validated timeline civil day");
    material::timeline_header(view())
        .test_id(&format!("extension-timeline-day-{day}"))
        .px(px(gutter))
        .py_2()
        .gap_1()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_baseline()
                .gap_2()
                .child(
                    text(move || s().axis_date(date, date.0.year() != clock::today().0.year()))
                        .typo(Type::Headline)
                        .text_color(color::INK)
                        .role(AccessibilityRole::Header),
                )
                .child(
                    text(move || {
                        let strings = s();
                        let weekday = strings.weekday_short(date);
                        match clock::today().days_since(date) {
                            0 => format!("{weekday} · {}", strings.today),
                            1 => format!("{weekday} · {}", strings.yesterday),
                            _ => weekday.to_owned(),
                        }
                    })
                    .typo(Type::Caption)
                    .text_color(color::MUTED),
                )
                .children(caption.map(|caption| {
                    text(caption.to_owned())
                        .typo(Type::Caption)
                        .text_color(color::MUTED)
                })),
        )
        .children((!facts.is_empty()).then(|| {
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(facts.iter().enumerate().map(|(index, fact)| {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .min_w(px(0.0))
                        .max_w(relative(1.0))
                        .children((index > 0).then(|| {
                            view()
                                .size(px(3.0))
                                .rounded_full()
                                .bg(color::MUTED)
                                .flex_shrink_0()
                        }))
                        .child(
                            text(fact.clone())
                                .typo(Type::Caption)
                                .text_color(color::BODY)
                                .tabular_nums()
                                .min_w(px(0.0))
                                .flex_shrink(1.0),
                        )
                }))
        }))
        .into_element()
}

fn timeline_cell(
    node: &Node,
    rail: Option<Rail>,
    gutter: f32,
    mount: Option<&Mount>,
) -> AnyElement {
    match node {
        Node::TimelineDay {
            day,
            caption,
            facts,
            ..
        } => day_header(day, caption.as_deref(), facts, gutter),
        Node::ActionRow {
            label,
            subtitle,
            value,
            time,
            action,
            icon,
            ..
        } => view()
            .px(px(gutter))
            .child(action_row_layout(
                label,
                subtitle.as_deref(),
                value.as_deref(),
                time.as_deref(),
                action,
                *icon,
                mount,
                rail,
            ))
            .into_element(),
        _ => view()
            .px(px(gutter))
            .child(render_inner(node, mount))
            .into_element(),
    }
}

fn rail_at(children: &[Node], index: usize) -> Option<Rail> {
    let is_row = |index| {
        children
            .get(index)
            .is_some_and(|node| matches!(node, Node::ActionRow { .. }))
    };
    is_row(index).then(|| Rail {
        first: index == 0 || !is_row(index - 1),
        last: !is_row(index + 1),
    })
}

pub(super) fn timeline_day(
    day: &str,
    caption: Option<&str>,
    facts: &[String],
    children: &[Node],
    mount: Option<&Mount>,
) -> AnyElement {
    view()
        .child(day_header(day, caption, facts, 0.0))
        .children(
            children
                .iter()
                .enumerate()
                .map(|(index, node)| timeline_cell(node, rail_at(children, index), 0.0, mount)),
        )
        .into_element()
}

/// Bounded day groups become a native measured list with sticky day cells.
/// The host scroll view owns the viewport; record identities survive pagination.
pub(super) fn timeline(children: &[Node], full_width: bool, mount: Option<&Mount>) -> AnyElement {
    struct Cell {
        key: String,
        node: Node,
        rail: Option<Rail>,
    }
    let mut cells = Vec::new();
    let mut sticky = Vec::new();
    for node in children {
        let Node::TimelineDay {
            day,
            caption,
            facts,
            children,
        } = node
        else {
            continue;
        };
        sticky.push(cells.len());
        cells.push(Cell {
            key: format!("day:{day}"),
            node: Node::TimelineDay {
                day: day.clone(),
                caption: caption.clone(),
                facts: facts.clone(),
                children: Vec::new(),
            },
            rail: None,
        });
        for (index, node) in children.iter().enumerate() {
            let identity = match node {
                Node::ActionRow { key: Some(key), .. } => format!("record:{key}"),
                Node::ActionRow { action, .. } | Node::ActionButton { action, .. } => {
                    format!("action:{action}")
                }
                _ => format!("node:{index}"),
            };
            cells.push(Cell {
                key: format!("{day}:{identity}"),
                node: node.clone(),
                rail: rail_at(children, index),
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
    let gutter = if full_width { space::GUTTER } else { 0.0 };
    virtual_list(
        move || count,
        move |at| {
            let cells = cells.clone();
            let mount = mount.clone();
            dynamic(move || {
                cells
                    .get(at.index())
                    .map(|cell| timeline_cell(&cell.node, cell.rail, gutter, mount.as_ref()))
            })
        },
    )
    .mx(px(-gutter))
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
