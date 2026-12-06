//! The Sankey shared by the asset breakdown and the monthly cash flow (V5). Ribbons and node bars
//! are one canvas; labels are views laid over it, so they scale with the font, keep 44 pt targets
//! and stay readable to screen readers. Node heights follow exact minor amounts with a 3 pt floor.
//! Pressing a node focuses it: its ribbons stay, everything else dims; pressing it again clears.

use std::rc::Rc;

use nsh_core::prelude::*;

use nsh_core::element::AdaptiveColor;

use super::{
    Typo,
    theme::{Type, color},
};

/// Where a column's labels sit: left of its bars, right of them, or above (a single total).
#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Left,
    Top,
    Right,
}

#[derive(Clone, PartialEq)]
pub struct Node {
    pub key: String,
    pub label: String,
    pub sub: Option<String>,
    pub value: i64,
    pub tint: AdaptiveColor,
    /// Whether pressing the label focuses the node (a plain label otherwise).
    pub pressable: bool,
}

#[derive(Clone, PartialEq)]
pub struct Column {
    /// The bars' left edge as a fraction of the width.
    pub x: f32,
    pub side: Side,
    pub nodes: Vec<Node>,
}

#[derive(Clone, PartialEq)]
pub struct Link {
    pub from: (usize, usize),
    pub to: (usize, usize),
    pub value: i64,
    pub tint: AdaptiveColor,
}

/// Called with the pressed node's key.
pub type OnPress = Rc<dyn Fn(&str)>;

const NODE_W: f32 = 8.0;

fn pt(x: f32, y: f32) -> Point<Points> {
    point(px(x), px(y))
}
const GAP: f32 = 6.0;
const VALUE_HEIGHT: f32 = 250.0;

struct Geometry {
    top: f32,
    height: Option<f32>,
    left: f32,
    width: f32,
    align: Side,
}

fn place<E: Styled>(e: E, g: &Geometry) -> E {
    let e = e
        .absolute()
        .top(px(g.top))
        .left(px(g.left))
        .w(px(g.width))
        .justify_center();
    let e = match g.height {
        Some(h) => e.h(px(h)),
        None => e,
    };
    match g.align {
        Side::Left => e.items_end(),
        Side::Right => e.items_start(),
        Side::Top => e.items_center(),
    }
}

struct Placed {
    y: f32,
    h: f32,
}

struct Layout {
    height: f32,
    nodes: Vec<Vec<Placed>>,
    /// Per link: source band top, target band top, source and target band heights.
    bands: Vec<(f32, f32, f32, f32)>,
}

fn layout(columns: &[Column], links: &[Link], label_min: f32, top_pad: f32) -> Layout {
    let total = columns
        .iter()
        .map(|c| c.nodes.iter().map(|n| n.value.max(0)).sum::<i64>())
        .max()
        .unwrap_or(0)
        .max(1) as f64;
    let mut nodes = Vec::new();
    let mut spans = Vec::new();
    for c in columns {
        let placed: Vec<(f32, f32)> = c
            .nodes
            .iter()
            .map(|n| {
                let h = ((n.value.max(0) as f64 / total) as f32 * VALUE_HEIGHT).max(3.0);
                let slot = if c.side == Side::Top {
                    h
                } else {
                    h.max(label_min)
                };
                (h, slot)
            })
            .collect();
        let span = placed.iter().map(|(_, s)| s).sum::<f32>()
            + GAP * placed.len().saturating_sub(1) as f32;
        spans.push(span);
        nodes.push(placed);
    }
    let height = spans.iter().copied().fold(0.0, f32::max).ceil() + top_pad;
    let nodes: Vec<Vec<Placed>> = nodes
        .into_iter()
        .zip(spans)
        .map(|(placed, span)| {
            let mut y = top_pad + (height - top_pad - span) / 2.0;
            placed
                .into_iter()
                .map(|(h, slot)| {
                    let p = Placed {
                        y: y + (slot - h) / 2.0,
                        h,
                    };
                    y += slot + GAP;
                    p
                })
                .collect()
        })
        .collect();
    // Source cursors advance in target order and target cursors in source order: fewer crossings.
    let mut order: Vec<usize> = (0..links.len()).collect();
    order.sort_by(|a, b| {
        let y = |l: &Link| nodes[l.to.0][l.to.1].y;
        y(&links[*a]).total_cmp(&y(&links[*b]))
    });
    let mut out: Vec<Vec<f32>> = nodes
        .iter()
        .map(|c| c.iter().map(|n| n.y).collect())
        .collect();
    let mut inn = out.clone();
    let mut bands = vec![(0.0, 0.0, 0.0, 0.0); links.len()];
    for i in order {
        let l = &links[i];
        let (s, t) = (
            &columns[l.from.0].nodes[l.from.1],
            &columns[l.to.0].nodes[l.to.1],
        );
        let share = |n: &Node, h: f32| {
            if n.value > 0 {
                h * (l.value.max(0) as f64 / n.value as f64) as f32
            } else {
                0.0
            }
        };
        let bs = share(s, nodes[l.from.0][l.from.1].h);
        let bt = share(t, nodes[l.to.0][l.to.1].h);
        let (ys, yt) = (out[l.from.0][l.from.1], inn[l.to.0][l.to.1]);
        out[l.from.0][l.from.1] += bs;
        inn[l.to.0][l.to.1] += bt;
        bands[i] = (ys, yt, bs, bt);
    }
    Layout {
        height,
        nodes,
        bands,
    }
}

/// A Sankey of `columns` joined by `links`; `focus` holds the focused node's key. `label` names
/// the whole figure for assistive technology (labels carry the figures).
pub fn sankey(
    columns: Vec<Column>,
    links: Vec<Link>,
    focus: Signal<Option<String>>,
    label: String,
    on_press: Option<OnPress>,
) -> AnyElement {
    let width = signal(0.0_f32);
    let columns = Rc::new(columns);
    let links = Rc::new(links);
    let focused_keys = {
        let (columns, links) = (columns.clone(), links.clone());
        move |key: &str| -> Vec<String> {
            let mut on = vec![key.to_owned()];
            for l in links.iter() {
                let (s, t) = (
                    &columns[l.from.0].nodes[l.from.1].key,
                    &columns[l.to.0].nodes[l.to.1].key,
                );
                if s == key || t == key {
                    on.push(s.clone());
                    on.push(t.clone());
                }
            }
            on
        }
    };
    let lit = Rc::new(focused_keys);
    let has_top = columns.iter().any(|c| c.side == Side::Top);
    // A top total may wrap to two title lines plus its value. Reserve a
    // separate, full-height label above the ribbons, including at large text.
    let top_label_height = || (48.0 * font_scale()).ceil().max(44.0);
    let top_pad = move || {
        if has_top {
            top_label_height() + 6.0
        } else {
            0.0
        }
    };
    let label_min = || 44.0_f32.max((40.0 * font_scale()).round());
    let figure = {
        let (columns, links) = (columns.clone(), links.clone());
        move || layout(&columns, &links, label_min(), top_pad())
    };
    let height = {
        let figure = figure.clone();
        move || figure().height
    };
    let paint = {
        let (columns, links, lit, figure) =
            (columns.clone(), links.clone(), lit.clone(), figure.clone());
        move || {
            let w = width.get();
            let f = figure();
            let focus = focus.get();
            let on = focus.as_deref().map(|k| lit(k));
            let dim = |key: &str| {
                on.as_ref()
                    .is_some_and(|keys| !keys.iter().any(|k| k == key))
            };
            let mut p = Painter::new();
            for (i, l) in links.iter().enumerate() {
                let (ys, yt, bs, bt) = f.bands[i];
                let x0 = columns[l.from.0].x * w + NODE_W;
                let x1 = columns[l.to.0].x * w;
                let cx = (x0 + x1) / 2.0;
                let (sk, tk) = (
                    &columns[l.from.0].nodes[l.from.1].key,
                    &columns[l.to.0].nodes[l.to.1].key,
                );
                let link_on = focus.as_deref().is_some_and(|k| k == sk || k == tk);
                let alpha = match (&focus, link_on) {
                    (None, _) => 0.34,
                    (Some(_), true) => 0.55,
                    (Some(_), false) => 0.10,
                };
                p = p
                    .fill_color(nsh_core::prelude::color(l.tint.opacity(alpha)))
                    .begin_path()
                    .move_to(x0, ys)
                    .bezier_curve_to(pt(cx, ys), pt(cx, yt), pt(x1, yt))
                    .line_to(x1, yt + bt)
                    .bezier_curve_to(pt(cx, yt + bt), pt(cx, ys + bs), pt(x0, ys + bs))
                    .close_path()
                    .fill();
            }
            for (c, column) in columns.iter().enumerate() {
                for (n, node) in column.nodes.iter().enumerate() {
                    let placed = &f.nodes[c][n];
                    let tint = if dim(&node.key) {
                        node.tint.opacity(0.25)
                    } else {
                        node.tint
                    };
                    p = p
                        .fill_color(nsh_core::prelude::color(tint))
                        .begin_path()
                        .round_rect(
                            Bounds {
                                origin: point(px(column.x * w), px(placed.y)),
                                size: size(px(NODE_W), px(placed.h)),
                            },
                            px(2.0),
                        )
                        .fill();
                }
            }
            p
        }
    };
    let labels = {
        let (columns, lit, figure) = (columns.clone(), lit.clone(), figure.clone());
        dynamic(move || {
            let w = width.get();
            let f = figure();
            let current = focus.get();
            let on = current.as_deref().map(|k| lit(k));
            let mut out = Vec::new();
            for (c, column) in columns.iter().enumerate() {
                for (n, node) in column.nodes.iter().enumerate() {
                    let placed = &f.nodes[c][n];
                    let dimmed = on.as_ref().is_some_and(|keys| !keys.contains(&node.key));
                    let x = column.x * w;
                    let body = view()
                        .child(
                            text(node.label.clone())
                                .typo(Type::Caption)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(color::BODY)
                                .number_of_lines(2),
                        )
                        .children(node.sub.clone().map(|s| {
                            text(s)
                                .typo(Type::Caption)
                                .tabular_nums()
                                .text_color(color::MUTED)
                                .number_of_lines(1)
                        }));
                    let slot = label_min().max(placed.h);
                    let center = placed.y + placed.h / 2.0;
                    let g = match column.side {
                        Side::Left => Geometry {
                            top: center - slot / 2.0,
                            height: Some(slot),
                            left: 0.0,
                            width: (x - 8.0).max(0.0),
                            align: Side::Left,
                        },
                        Side::Right => Geometry {
                            top: center - slot / 2.0,
                            height: Some(slot),
                            left: x + NODE_W + 8.0,
                            width: (w - x - NODE_W - 8.0).max(0.0),
                            align: Side::Right,
                        },
                        Side::Top => Geometry {
                            top: (placed.y - top_label_height() - 6.0).max(0.0),
                            height: Some(top_label_height()),
                            left: (x - 40.0).max(0.0),
                            width: 80.0 + NODE_W,
                            align: Side::Top,
                        },
                    };
                    let dim = if dimmed { 0.45 } else { 1.0 };
                    let element = if node.pressable {
                        let key = node.key.clone();
                        let on_press = on_press.clone();
                        let name = match &node.sub {
                            Some(sub) => format!("{}, {sub}", node.label),
                            None => node.label.clone(),
                        };
                        place(nsh_base::button(), &g)
                            .opacity(dim)
                            .child(body)
                            .accessibility_label(move || Some(name.clone().into()))
                            .on_press(move || {
                                focus.update(|f| {
                                    *f = if f.as_deref() == Some(key.as_str()) {
                                        None
                                    } else {
                                        Some(key.clone())
                                    }
                                });
                                if let Some(handler) = &on_press {
                                    handler(&key);
                                }
                            })
                            .into_element()
                    } else {
                        place(view(), &g).opacity(dim).child(body).into_element()
                    };
                    out.push(element);
                }
            }
            out
        })
    };
    view()
        .test_id("sankey")
        .relative()
        .w_full()
        .h(move || px(height()))
        .label(move || SharedString::from(label.clone()))
        .on_layout(move |bounds: &Bounds<Points>| {
            if (width.get_untracked() - bounds.size.width.0).abs() > 0.5 {
                width.set(bounds.size.width.0);
            }
        })
        .child(
            canvas(paint)
                .absolute()
                .inset_0()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        .child(labels)
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(key: &str, value: i64) -> Node {
        Node {
            key: key.into(),
            label: key.into(),
            sub: None,
            value,
            tint: color::ACCENT,
            pressable: true,
        }
    }

    #[test]
    fn bands_split_each_node_by_exact_shares_without_overlap() {
        let columns = vec![
            Column {
                x: 0.2,
                side: Side::Left,
                nodes: vec![node("a", 300), node("b", 100)],
            },
            Column {
                x: 0.7,
                side: Side::Right,
                nodes: vec![node("x", 200), node("y", 200)],
            },
        ];
        let link = |from, to, value| Link {
            from,
            to,
            value,
            tint: color::ACCENT,
        };
        let links = vec![
            link((0, 0), (1, 0), 200),
            link((0, 0), (1, 1), 100),
            link((0, 1), (1, 1), 100),
        ];
        let f = layout(&columns, &links, 44.0, 0.0);
        let a = &f.nodes[0][0];
        assert!((a.h - VALUE_HEIGHT * 0.75).abs() < 0.01);
        // a's two bands fill it exactly, in target order.
        let (y0, _, h0, _) = f.bands[0];
        let (y1, _, h1, _) = f.bands[1];
        assert!((y0 - a.y).abs() < 0.01 && (y1 - (a.y + h0)).abs() < 0.01);
        assert!((h0 + h1 - a.h).abs() < 0.01);
        // y receives from a then b without overlap.
        let (_, t1, _, g1) = f.bands[1];
        let (_, t2, _, _) = f.bands[2];
        assert!((t2 - (t1 + g1)).abs() < 0.01);
        assert!(f.height >= a.h);
    }
}
