//! Typed charts use native plot/layout components; null observations remain distinct from zero.
use navi_extensions::{FlowLink, FlowNode, SparkPoint};
use nsh_base::plot::{Curve, Scale, dot, line, plot};
use nsh_core::{
    element::{RowAccessor, Rows},
    prelude::*,
};
use serde_json::Number;

use super::{Type, Typo, color, data_heading, number};
use crate::{
    domain::meal::Day,
    i18n::{catalog::copy, s},
    ui::{
        Btn,
        sankey::{self, Column, Link, Node, Side},
    },
};

fn measurement(value: Option<&Number>, unit: Option<&str>) -> String {
    match value {
        Some(value) => match unit {
            Some(unit) => format!("{value} {unit}"),
            None => value.to_string(),
        },
        None => copy("No record", "无记录").into(),
    }
}

fn disclosure(rows: Vec<(String, String)>) -> AnyElement {
    let open = signal(false);
    view()
        .gap_1()
        .child(
            Btn::ghost()
                .label(move || {
                    if open.get() {
                        copy("Hide data", "隐藏数据").into()
                    } else {
                        copy("Show data", "查看数据").into()
                    }
                })
                .on_press(move || open.set(!open.get())),
        )
        .child(dynamic(move || {
            open.get().then(|| {
                view().gap_1().children(
                    rows.iter().map(|(label, value)| {
                        data_heading(label.clone(), value.clone(), color::INK)
                    }),
                )
            })
        }))
        .into_element()
}

pub(super) fn sparkline(label: &str, unit: Option<&str>, points: &[SparkPoint]) -> AnyElement {
    let observed: Vec<_> = points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.value.as_ref().map(|v| (i, number(v))))
        .collect();
    let low = observed
        .iter()
        .map(|(_, v)| *v)
        .fold(f64::INFINITY, f64::min);
    let high = observed
        .iter()
        .map(|(_, v)| *v)
        .fold(f64::NEG_INFINITY, f64::max);
    let pad = ((high - low) * 0.14).max(0.01);
    let mut segments: Vec<Vec<(usize, f64)>> = vec![];
    for (i, v) in observed.iter().copied() {
        if segments
            .last()
            .and_then(|seg| seg.last())
            .is_none_or(|(prev, _)| *prev + 1 != i)
        {
            segments.push(vec![]);
        }
        segments.last_mut().unwrap().push((i, v));
    }
    let rows = |points: &[(usize, f64)]| {
        Rows::from_columns(
            points.len(),
            [
                (
                    "x".into(),
                    points.iter().map(|(i, _)| *i as f64).collect::<Vec<_>>(),
                ),
                (
                    "y".into(),
                    points.iter().map(|(_, v)| *v).collect::<Vec<_>>(),
                ),
            ],
        )
    };
    let marks = segments
        .iter()
        .filter(|segment| segment.len() > 1)
        .map(|segment| {
            line()
                .data(Some(rows(segment)))
                .x(Some(RowAccessor::from("x")))
                .y(Some(RowAccessor::from("y")))
                .curve(Curve::Linear)
                .stroke_width(px(1.5))
                .text_color(color::ACCENT)
        });
    let last = &points[observed.last().unwrap().0];
    let range = format!("{} – {}", points[0].day, points.last().unwrap().day);
    let latest = format!("{} {}", copy("Latest", "最近记录"), last.day);
    view()
        .test_id("extension-sparkline")
        .gap_2()
        .child(data_heading(
            label.into(),
            measurement(last.value.as_ref(), unit),
            color::INK,
        ))
        .child(
            view()
                .accessible(true)
                .role(AccessibilityRole::Image)
                .label(SharedString::from(format!(
                    "{label}, {latest}: {}, {range}, {} / {}",
                    measurement(last.value.as_ref(), unit),
                    observed.len(),
                    points.len()
                )))
                .child(
                    view().accessibility_elements_hidden(true).child(
                        plot()
                            .data(rows(&observed))
                            .x(Some(RowAccessor::from("x")))
                            .y(Some(RowAccessor::from("y")))
                            .h(px(80.0))
                            .interactive(false)
                            .x_scale(Scale::Linear {
                                domain: Some([-0.15, points.len() as f64 - 0.85]),
                                reverse: false,
                            })
                            .y_scale(Scale::Linear {
                                domain: Some([low - pad, high + pad]),
                                reverse: false,
                            })
                            .children(marks)
                            .child(
                                dot()
                                    .r(nsh_base::plot::DotRadius::Points(px(2.0)))
                                    .text_color(color::ACCENT),
                            ),
                    ),
                ),
        )
        .child(data_heading(
            latest,
            format!("{} / {}", observed.len(), points.len()),
            color::MUTED,
        ))
        .child(text(range).typo(Type::Caption).text_color(color::MUTED))
        .child(disclosure(
            points
                .iter()
                .map(|p| (p.day.clone(), measurement(p.value.as_ref(), unit)))
                .collect(),
        ))
        .into_element()
}

pub(super) fn heatmap(
    label: &str,
    unit: Option<&str>,
    start: &str,
    values: &[Option<Number>],
    max: &Number,
) -> AnyElement {
    let first: Day = start.parse().expect("validated date");
    let monday = s().week_start() == crate::domain::review::WeekStart::Monday;
    let offset = first.0.weekday().to_monday_zero_offset() as usize;
    let offset = if monday { offset } else { (offset + 1) % 7 };
    let week = first.plus_days(-(offset as i32));
    let headers = view().flex_row().gap_1().children((0..7).map(|i| {
        view().flex_1().items_center().child(
            text(s().weekday_short(week.plus_days(i)))
                .typo(Type::Caption)
                .text_color(color::MUTED),
        )
    }));
    let rows = (0..(offset + values.len()).div_ceil(7)).map(|r| {
        view().flex_row().gap_1().children((0..7).map(|c| {
            let index = (r * 7 + c)
                .checked_sub(offset)
                .filter(|i| *i < values.len());
            let cell = view()
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(34.0))
                .items_center()
                .justify_center()
                .rounded(px(6.0));
            let Some(index) = index else {
                return cell.into_element();
            };
            let day = first.plus_days(index as i32);
            let val = values[index].as_ref();
            let spoken = format!("{day}: {}", measurement(val, unit));
            let cell = match val {
                None => cell.border(px(1.0)).border_color(color::LINE_STRONG),
                Some(v) if number(v) == 0.0 => cell.bg(color::TRACK),
                Some(v) => {
                    cell.bg(color::HEAT.opacity((0.3 + 0.7 * number(v) / number(max)) as f32))
                }
            };
            cell.accessible(true)
                .role(AccessibilityRole::Image)
                .label(SharedString::from(spoken))
                .child(
                    text(day.0.day().to_string())
                        .typo(Type::Caption)
                        .text_color(color::INK),
                )
                .into_element()
        }))
    });
    view()
        .test_id("extension-heatmap")
        .gap_2()
        .child(data_heading(
            label.into(),
            format!("{first} – {}", first.plus_days(values.len() as i32 - 1)),
            color::MUTED,
        ))
        .child(headers)
        .children(rows)
        .child(
            text(format!(
                "{} · 0 · {} {}",
                copy("No record (outline)", "无记录（描边）"),
                copy("Max", "上限"),
                measurement(Some(max), unit)
            ))
            .typo(Type::Caption)
            .text_color(color::MUTED),
        )
        .child(disclosure(
            values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    (
                        first.plus_days(i as i32).to_string(),
                        measurement(v.as_ref(), unit),
                    )
                })
                .collect(),
        ))
        .into_element()
}

pub(super) fn flow(
    label: &str,
    unit: &str,
    columns: &[Vec<FlowNode>],
    links: &[FlowLink],
) -> AnyElement {
    let count = columns.len();
    let mut indices = std::collections::HashMap::new();
    let cols: Vec<_> = columns
        .iter()
        .enumerate()
        .map(|(i, nodes)| Column {
            x: if i == 0 {
                0.32
            } else if i == count - 1 {
                0.68
            } else {
                0.50
            },
            side: if i == 0 {
                Side::Left
            } else if i == count - 1 {
                Side::Right
            } else {
                Side::Top
            },
            nodes: nodes
                .iter()
                .enumerate()
                .map(|(j, n)| {
                    indices.insert(n.key.as_str(), (i, j));
                    Node {
                        key: n.key.clone(),
                        label: n.label.clone(),
                        sub: Some(format!("{} {unit}", n.value)),
                        value: n.value,
                        tint: color::ALLOCATION[j % color::ALLOCATION.len()],
                        pressable: true,
                    }
                })
                .collect(),
        })
        .collect();
    let edges = links
        .iter()
        .map(|l| {
            let from = indices[l.from.as_str()];
            let to = indices[l.to.as_str()];
            Link {
                from,
                to,
                value: l.value,
                tint: if from.0 == 0 {
                    cols[from.0].nodes[from.1].tint
                } else {
                    cols[to.0].nodes[to.1].tint
                },
            }
        })
        .collect();
    let rows = links
        .iter()
        .map(|l| {
            let from = indices[l.from.as_str()];
            let to = indices[l.to.as_str()];
            (
                format!(
                    "{} → {}",
                    columns[from.0][from.1].label, columns[to.0][to.1].label
                ),
                format!("{} {unit}", l.value),
            )
        })
        .collect();
    let total: i64 = columns[0].iter().map(|n| n.value).sum();
    view()
        .test_id("extension-sankey")
        .gap_2()
        .child(data_heading(
            label.into(),
            format!("{total} {unit}"),
            color::INK,
        ))
        .child(sankey::sankey(
            cols,
            edges,
            signal(None),
            label.to_owned(),
            None,
        ))
        .child(disclosure(rows))
        .into_element()
}
