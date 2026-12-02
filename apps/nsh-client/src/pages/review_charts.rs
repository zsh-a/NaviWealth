//! The Review tab's charts: an interactive bar per day against the goal,
//! and dated health trend curves.

use nsh_base::button;
use nsh_core::prelude::*;

use crate::{
    data::clock,
    domain::{format, meal::Day},
    i18n::{catalog::copy, s},
    ui::{
        Btn, Type, Typo, color,
        figures::{counted, grown},
        trend::{InspectionPlot, Sample, date_caption},
    },
};

/// The weekly bar chart's height.
const CHART: f32 = 128.0;

/// A bar per day against the goal's line; amber past it, cobalt for today,
/// a blank track for a day without meals (never a zero bar). Tapping any
/// logged day reveals its exact readout above the plot; tapping again clears it.
pub fn chart(days: Vec<Day>, kcal: Vec<Option<f64>>, goal: Option<f64>) -> impl IntoElement {
    let today = untracked(clock::today);
    let selected = signal(None::<usize>);
    let top = kcal
        .iter()
        .flatten()
        .copied()
        .chain(goal)
        .fold(1.0_f64, f64::max)
        * 1.18;
    let month = days.len() > 7;
    let gap = if month { 3.0 } else { 10.0 };
    let inspected_days = stored(days.clone());
    let inspected_kcal = stored(kcal.clone());
    let bars = days
        .iter()
        .zip(&kcal)
        .enumerate()
        .map(|(index, (day, kcal_opt))| {
            let day = *day;
            let kcal_opt = *kcal_opt;
            let bar_color = match (kcal_opt, goal) {
                _ if day == today => color::ACCENT,
                (Some(k), Some(g)) if k > g => color::CAUTION,
                _ => color::INK.opacity(0.42),
            };
            let reading = kcal_opt.map_or_else(
                || s().no_records.to_owned(),
                |k| format!("{} {}", format::kcal(k), s().kcal),
            );
            // Every day keeps a faint track so a sparse week still reads as a
            // week; only logged days get a filled bar (no meals is never zero).
            let rise = grown((index.min(14) * 20) as u32);
            let is_dimmed = move || selected.get().is_some_and(|i| i != index);
            let track = view()
                .w_full()
                .h_full()
                .justify_end()
                .bg(color::TRACK.opacity(0.7))
                .rounded(px(if month { 3.0 } else { 6.0 }))
                .overflow_hidden()
                .style_when(is_dimmed, |s| s.opacity(0.38))
                .child(kcal_opt.map(move |k| {
                    view()
                        .h(move || px(((k / top) as f32 * CHART).max(2.0) * rise.get()))
                        .rounded(px(if month { 3.0 } else { 6.0 }))
                        .bg(bar_color)
                }));
            let label = format!("{}, {reading}", s().short_date(day));
            if kcal_opt.is_some() {
                button()
                    .flex_1()
                    .h_full()
                    .accessibility_label(move || Some(label.clone().into()))
                    .on_press(move || {
                        selected.update(|cur| {
                            *cur = if *cur == Some(index) {
                                None
                            } else {
                                Some(index)
                            };
                        });
                    })
                    .child(track)
                    .into_element()
            } else {
                track.flex_1().accessible(true).label(label).into_element()
            }
        });
    let labels = days.iter().enumerate().map(move |(i, day)| {
        let day = *day;
        let is_today = day == today;
        let shown = !month || i % 7 == 0;
        let label = if shown {
            if month {
                day.0.day().to_string()
            } else {
                s().weekday_short(day).to_owned()
            }
        } else {
            String::new()
        };
        text(label)
            .typo(Type::Caption)
            .tabular_nums()
            .style_when(
                move || selected.get() == Some(i) || is_today,
                |s| s.font_weight(FontWeight::SEMIBOLD),
            )
            .text_color(move || {
                if selected.get() == Some(i) {
                    color::INK
                } else if is_today {
                    color::ACCENT_INK
                } else {
                    color::MUTED
                }
            })
            .text_center()
            .number_of_lines(1)
            .flex_1()
    });
    let inspected_line = move || {
        let idx = selected.get()?;
        let day = inspected_days.with(|d| d.get(idx).copied())?;
        let k = inspected_kcal.with(|v| v.get(idx).copied().flatten())?;
        let mut line = format!("{} · {} {}", s().short_date(day), format::kcal(k), s().kcal);
        if let Some(g) = goal.filter(|g| *g > 0.0) {
            let diff = k - g;
            if diff > 0.5 {
                line.push_str(&format!(" · {} {}", copy("+", "超 "), format::kcal(diff)));
            }
        }
        Some(line)
    };
    let show_meta = move || goal.is_some() || selected.get().is_some();
    view()
        .gap(px(8.0))
        .child(when(show_meta, move || {
            view()
                .flex_row()
                .items_baseline()
                .justify_between()
                .gap_2()
                .child(
                    text(move || inspected_line().unwrap_or_default())
                        .typo(Type::Caption)
                        .font_weight(FontWeight::SEMIBOLD)
                        .tabular_nums()
                        .text_color(color::INK)
                        .flex_1(),
                )
                .child(goal.map(|g| {
                    text(format!("{} {}", s().chart_goal, format::kcal(g)))
                        .typo(Type::Caption)
                        .tabular_nums()
                        .text_color(color::MUTED)
                        .text_right()
                }))
        }))
        .child(
            view()
                .h(px(CHART))
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .flex_row()
                        .items_end()
                        .gap(px(gap))
                        .children(bars),
                )
                .child(goal.map(|g| {
                    view()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(px((g / top) as f32 * CHART))
                        .flex_row()
                        .gap_1()
                        .children(
                            (0..30).map(|_| {
                                view().flex_1().h(px(1.25)).bg(color::MUTED.opacity(0.45))
                            }),
                        )
                        .pointer_events(PointerEvents::None)
                })),
        )
        .child(view().flex_row().gap(px(gap)).children(labels))
}

/// Health keeps its selected review period and original measured precision.
#[allow(clippy::too_many_arguments)]
pub fn health_trend(
    title: String,
    first: Day,
    last: Day,
    points: Vec<(Day, Option<f64>)>,
    goal: Option<f64>,
    tint: AdaptiveColor,
    format: fn(f64) -> String,
    summary_note: Option<String>,
) -> AnyElement {
    let mut values = points.iter().filter_map(|p| p.1);
    let Some(initial) = values.next() else {
        return view().into_element();
    };
    let (low, high) = values.fold((initial, initial), |(l, h), v| (l.min(v), h.max(v)));
    let pad = ((1.0 - (high - low)) / 2.0).max(0.0) + 0.2;
    let last_index = points.len().saturating_sub(1);
    let samples = points
        .into_iter()
        .enumerate()
        .map(|(idx, (day, y))| {
            let mut caption = date_caption(day.0, first.0, last.0);
            if idx == last_index
                && let Some(note) = summary_note.as_deref()
            {
                caption = format!("{caption} · {note}");
            }
            Sample {
                day: day.0,
                y,
                caption,
                value: y.map(format).unwrap_or_else(|| "—".into()),
            }
        })
        .collect();
    let expanded = signal(false);
    // Expanding springs the plot's own height; the reveal reads as one
    // motion, not a relayout. `counted` owns the animation so the same
    // figure rolls both ways.
    let height = counted(move || if expanded.get() { 196.0 } else { 112.0 });
    view()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    text(title.clone())
                        .typo(Type::Caption)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color::MUTED)
                        .flex_1(),
                )
                .child(
                    Btn::ghost()
                        .label(move || {
                            if expanded.get() {
                                copy("Collapse", "收起")
                            } else {
                                copy("Expand chart", "展开图表")
                            }
                            .into()
                        })
                        .on_press(move || expanded.update(|v| *v = !*v)),
                ),
        )
        .child(
            InspectionPlot {
                title,
                from: first.0,
                end: last.0,
                domain: [low - pad, high + pad],
                samples,
                color: tint,
                goal,
            }
            .draw(move || height.get() as f32),
        )
        .into_element()
}
