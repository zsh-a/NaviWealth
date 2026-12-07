//! Typed charts use native plot/layout components; null observations remain distinct from zero.
use navi_extensions::{
    CalendarDayAction, FlowLink, FlowNode, ReviewCurrency, SparkPoint, SparkReference,
};
use nsh_base::plot::{Curve, Scale, area, dot, line, plot};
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

pub(super) struct Sparkline<'a> {
    pub label: &'a str,
    pub unit: Option<&'a str>,
    pub points: &'a [SparkPoint],
    pub reference: Option<&'a SparkReference>,
    pub connect_observed: bool,
    pub inspect: bool,
    pub compact: bool,
}

pub(super) fn sparkline(spec: Sparkline<'_>) -> AnyElement {
    let Sparkline {
        label,
        unit,
        points,
        reference,
        connect_observed,
        inspect,
        compact,
    } = spec;
    let observed: Vec<_> = points
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.value.as_ref().map(|v| (i, number(v))))
        .collect();
    let reference_value = reference.map(|r| number(&r.value));
    let mut low = observed
        .iter()
        .map(|(_, v)| *v)
        .fold(f64::INFINITY, f64::min);
    let mut high = observed
        .iter()
        .map(|(_, v)| *v)
        .fold(f64::NEG_INFINITY, f64::max);
    if let Some(reference) = reference_value {
        low = low.min(reference);
        high = high.max(reference);
    }
    let pad = ((high - low) * 0.14).max(0.01);
    let domain = [low - pad, high + pad];
    let data = || {
        disclosure(
            points
                .iter()
                .map(|p| (p.day.clone(), measurement(p.value.as_ref(), unit)))
                .collect(),
        )
    };
    let caption = reference.map(|r| format!("{} · {}", r.label, measurement(Some(&r.value), unit)));
    let range = format!("{} – {}", points[0].day, points.last().unwrap().day);
    let gap_note = (connect_observed && observed.len() != points.len()).then(|| {
        text(copy(
            "Lines connect recorded dates; gaps are unmeasured.",
            "仅连接实测日期；间隔内没有实测值。",
        ))
        .typo(Type::Caption)
        .text_color(color::MUTED)
    });
    if inspect {
        use crate::ui::trend::{InspectionPlot, Sample, date_caption};
        let view_from = points[0].day.parse::<Day>().expect("validated date").0;
        let view_to = points
            .last()
            .unwrap()
            .day
            .parse::<Day>()
            .expect("validated date")
            .0;
        let samples = points
            .iter()
            .filter(|p| !connect_observed || p.value.is_some())
            .map(|p| {
                let day = p.day.parse::<Day>().expect("validated date").0;
                Sample {
                    day,
                    y: p.value.as_ref().map(number),
                    caption: date_caption(day, view_from, view_to),
                    value: measurement(p.value.as_ref(), unit),
                }
            })
            .collect();
        let expanded = signal(false);
        let height =
            crate::ui::figures::counted(move || if expanded.get() { 196.0 } else { 112.0 });
        return view()
            .test_id("extension-sparkline")
            .gap_2()
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        text(label.to_owned())
                            .typo(Type::Subhead)
                            .text_color(color::INK)
                            .flex_1(),
                    )
                    .child(
                        Btn::ghost()
                            .size(crate::ui::Size::Small)
                            .label(move || {
                                if expanded.get() {
                                    copy("Collapse", "收起")
                                } else {
                                    copy("Expand chart", "展开图表")
                                }
                                .into()
                            })
                            .on_press(move || expanded.update(|open| *open = !*open)),
                    ),
            )
            .child(
                InspectionPlot {
                    title: label.to_owned(),
                    from: view_from,
                    end: view_to,
                    domain,
                    samples,
                    color: color::ACCENT,
                    goal: reference_value,
                }
                .draw(move || height.get() as f32),
            )
            .children(caption.map(|value| text(value).typo(Type::Caption).text_color(color::MUTED)))
            .child(text(range).typo(Type::Caption).text_color(color::MUTED))
            .children(gap_note)
            .child(data())
            .into_element();
    }
    let mut segments: Vec<Vec<(usize, f64)>> = vec![];
    for (i, v) in observed.iter().copied() {
        if segments
            .last()
            .and_then(|seg| seg.last())
            .is_none_or(|(prev, _)| !connect_observed && *prev + 1 != i)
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
    let tint = if compact { color::INK } else { color::ACCENT };
    let mut marks = Vec::new();
    for segment in segments.iter().filter(|segment| segment.len() > 1) {
        if compact {
            marks.push(
                area()
                    .data(Some(rows(segment)))
                    .x(Some(RowAccessor::from("x")))
                    .y1(Some(RowAccessor::from("y")))
                    .y0(Some(domain[0].into()))
                    .curve(Curve::Linear)
                    .background_style(move |s| {
                        s.bg_linear_to_b()
                            .gradient_from(tint.opacity(0.14))
                            .gradient_to(tint.opacity(0.0))
                    })
                    .into_element(),
            );
        }
        marks.push(
            line()
                .data(Some(rows(segment)))
                .x(Some(RowAccessor::from("x")))
                .y(Some(RowAccessor::from("y")))
                .curve(Curve::Linear)
                .stroke_width(px(if compact { 2.0 } else { 1.5 }))
                .text_color(tint)
                .into_element(),
        );
    }
    if compact {
        let mut endpoints: Vec<_> = segments
            .iter()
            .filter(|run| run.len() == 1)
            .map(|run| run[0])
            .collect();
        let last = *observed.last().unwrap();
        if endpoints.last() != Some(&last) {
            endpoints.push(last);
        }
        for point in endpoints {
            marks.push(
                line()
                    .data(Some(rows(&[point])))
                    .x(Some(RowAccessor::from("x")))
                    .y(Some(RowAccessor::from("y")))
                    .dot(true)
                    .dot_style(move |s| s.size(px(5.0)).rounded_full().bg(tint))
                    .text_color(tint)
                    .into_element(),
            );
        }
    }
    let last = &points[observed.last().unwrap().0];
    let latest = format!("{} {}", copy("Latest", "最近记录"), last.day);
    view()
        .test_id("extension-sparkline")
        .gap_2()
        .children((!compact).then(|| {
            data_heading(
                label.into(),
                measurement(last.value.as_ref(), unit),
                color::INK,
            )
        }))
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
                                domain: Some(domain),
                                reverse: false,
                            })
                            .children(reference_value.map(|value| {
                                line()
                                    .data(Some(rows(&[(0, value), (points.len() - 1, value)])))
                                    .x(Some(RowAccessor::from("x")))
                                    .y(Some(RowAccessor::from("y")))
                                    .stroke_width(px(1.0))
                                    .text_color(color::CARBS)
                            }))
                            .children(marks)
                            .children((!compact).then(|| {
                                dot()
                                    .r(nsh_base::plot::DotRadius::Points(px(2.0)))
                                    .text_color(tint)
                            })),
                    ),
                ),
        )
        .children((!compact).then(|| {
            data_heading(
                latest,
                format!("{} / {}", observed.len(), points.len()),
                color::MUTED,
            )
        }))
        .children(caption.map(|value| text(value).typo(Type::Caption).text_color(color::MUTED)))
        .child(text(range).typo(Type::Caption).text_color(color::MUTED))
        .children(gap_note)
        .children((!compact).then(data))
        .into_element()
}

/// Generic calendar chart with optional marker and explicitly declared
/// per-day actions. A marked missing value still has no numeric observation.
pub(super) struct Heatmap<'a> {
    pub label: &'a str,
    pub unit: Option<&'a str>,
    pub start: &'a str,
    pub values: &'a [Option<Number>],
    pub max: &'a Number,
    pub day_actions: &'a [CalendarDayAction],
    pub marks: &'a [String],
    pub mark_label: Option<&'a str>,
}

pub(super) fn heatmap(spec: Heatmap<'_>, mount: Option<&super::controls::Mount>) -> AnyElement {
    let Heatmap {
        label,
        unit,
        start,
        values,
        max,
        day_actions,
        marks,
        mark_label,
    } = spec;
    let first: Day = start.parse().expect("validated date");
    let monday = s().week_start() == crate::domain::review::WeekStart::Monday;
    let offset = first.0.weekday().to_monday_zero_offset() as usize;
    let offset = if monday { offset } else { (offset + 1) % 7 };
    let week = first.plus_days(-(offset as i32));
    let height = if day_actions.is_empty() { 34.0 } else { 44.0 };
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
                .min_h(px(height))
                .items_center()
                .justify_center()
                .rounded(px(6.0));
            let Some(index) = index else {
                return cell.into_element();
            };
            let day = first.plus_days(index as i32);
            let date = day.to_string();
            let val = values[index].as_ref();
            let marked = marks.contains(&date);
            let amount = if val.is_none() && marked {
                copy("No value", "无此数值").into()
            } else {
                measurement(val, unit)
            };
            let mut spoken = format!("{day}: {amount}");
            if marked && let Some(marker) = mark_label {
                spoken.push_str(" · ");
                spoken.push_str(marker);
            }
            let cell = match val {
                None => cell.border(px(1.0)).border_color(color::LINE_STRONG),
                Some(v) if number(v) == 0.0 => cell.bg(color::TRACK),
                Some(v) => {
                    cell.bg(color::HEAT.opacity((0.3 + 0.7 * number(v) / number(max)) as f32))
                }
            };
            let cell = cell
                .child(
                    text(day.0.day().to_string())
                        .typo(Type::Caption)
                        .text_color(color::INK),
                )
                .children((!marks.is_empty()).then(|| {
                    view().size(px(5.0)).rounded_full().bg(if marked {
                        color::ACCENT_INK
                    } else {
                        color::ACCENT_INK.opacity(0.0)
                    })
                }));
            if let Some(action) = day_actions.iter().find(|action| action.day == date) {
                let target = super::action_target(mount, &action.action);
                let enabled = target.is_some();
                nsh_base::button()
                    .flex_1()
                    .min_w(px(0.0))
                    .min_h(px(height))
                    .disabled(move || !enabled)
                    .accessibility_label(move || Some(spoken.clone().into()))
                    .on_press(move || {
                        if let Some(target) = &target {
                            super::invoke_action(target);
                        }
                    })
                    .test_id(&format!("extension-action-{}", action.action))
                    .child(cell.w_full().accessibility_elements_hidden(true))
                    .into_element()
            } else {
                cell.accessible(true)
                    .role(AccessibilityRole::Image)
                    .label(SharedString::from(spoken))
                    .into_element()
            }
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
                if marks.is_empty() {
                    copy("No record (outline)", "无记录（描边）")
                } else {
                    copy("No value (outline)", "无此数值（描边）")
                },
                copy("Max", "上限"),
                measurement(Some(max), unit)
            ))
            .typo(Type::Caption)
            .text_color(color::MUTED),
        )
        .children(mark_label.filter(|_| !marks.is_empty()).map(|label| {
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(view().size(px(5.0)).rounded_full().bg(color::ACCENT_INK))
                .child(
                    text(label.to_owned())
                        .typo(Type::Caption)
                        .text_color(color::MUTED),
                )
        }))
        .child(disclosure(
            values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let date = first.plus_days(i as i32).to_string();
                    let mut value = if v.is_none() && marks.contains(&date) {
                        copy("No value", "无此数值").into()
                    } else {
                        measurement(v.as_ref(), unit)
                    };
                    if marks.contains(&date)
                        && let Some(marker) = mark_label
                    {
                        value.push_str(" · ");
                        value.push_str(marker);
                    }
                    (date, value)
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
    currency: Option<ReviewCurrency>,
) -> AnyElement {
    let amount = |minor: i64| {
        if let Some(currency) = currency {
            use navi_finance::currency::Currency;
            let currency = match currency {
                ReviewCurrency::Cny => Currency::CNY,
                ReviewCurrency::Hkd => Currency::HKD,
                ReviewCurrency::Usd => Currency::USD,
            };
            crate::ui::currency::format(minor, currency)
        } else {
            format!("{minor} {unit}")
        }
    };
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
                        sub: Some(amount(n.value)),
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
                amount(l.value),
            )
        })
        .collect();
    let total: i64 = columns[0].iter().map(|n| n.value).sum();
    view()
        .test_id("extension-sankey")
        .gap_2()
        .child(data_heading(label.into(), amount(total), color::INK))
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
