//! The Review tab's charts: an interactive bar per day against the goal,
//! and dated health trend curves.

use nsh_base::button;
use nsh_core::prelude::*;

use crate::{
    data::clock,
    domain::{format, meal::Day},
    i18n::{catalog::copy, s},
    nav::{self, Tab},
    pages::home::Sheets,
    ui::{
        Btn, Icon, Size, Type, Typo, color,
        figures::{counted, grown},
        icon,
        trend::{InspectionPlot, Sample, date_caption},
    },
};

/// The weekly bar chart's height.
const CHART: f32 = 128.0;

/// A bar per day against the goal's line; amber past it, cobalt for today,
/// a quiet baseline tick for a day without meals (never a zero bar). Week view
/// always renders a full 7-column grid so Monday–Friday never stretch into
/// oversized slabs. Tapping any logged day reveals its exact readout in a
/// reserved header strip (zero vertical jump); tapping again clears it.
pub fn chart(
    mut days: Vec<Day>,
    mut kcal: Vec<Option<f64>>,
    goal: Option<f64>,
) -> impl IntoElement {
    let today = untracked(clock::today);
    let month = days.len() > 7;
    if !month && !days.is_empty() && days.len() < 7 {
        let mut next = days[days.len() - 1].plus_days(1);
        while days.len() < 7 {
            days.push(next);
            kcal.push(None);
            next = next.plus_days(1);
        }
    }
    let selected = signal(None::<usize>);
    let sheets = use_context::<Sheets>();
    let top = kcal
        .iter()
        .flatten()
        .copied()
        .chain(goal)
        .fold(1.0_f64, f64::max)
        * 1.18;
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
            let is_future = day > today;
            // Over-goal amber always wins over Today cobalt so an over-goal
            // Today never looks "on target". Today stays marked on its axis label.
            let bar_color = match (kcal_opt, goal) {
                (Some(k), Some(g)) if k > g => color::CAUTION,
                _ if day == today => color::ACCENT,
                _ => color::INK.opacity(0.45),
            };
            let reading = kcal_opt.map_or_else(
                || s().no_records.to_owned(),
                |k| format!("{} {}", format::kcal(k), s().kcal),
            );
            let rise = grown((index.min(14) * 20) as u32);
            let is_dimmed = move || selected.get().is_some_and(|i| i != index);
            let col = view()
                .w_full()
                .h_full()
                .justify_end()
                .style_when(is_dimmed, |s| s.opacity(0.32))
                .child(match kcal_opt {
                    Some(k) => view()
                        .w_full()
                        .h(move || px(((k / top) as f32 * CHART).max(3.0) * rise.get()))
                        .rounded_t(px(if month { 3.0 } else { 6.0 }))
                        .rounded_b(px(2.0))
                        .bg(bar_color)
                        .into_element(),
                    None => view()
                        .w_full()
                        .h(px(2.0))
                        .rounded_full()
                        .bg(if is_future {
                            color::LINE.opacity(0.55)
                        } else {
                            color::TRACK
                        })
                        .into_element(),
                });
            let label = format!("{}, {reading}", s().short_date(day));
            if kcal_opt.is_some() {
                button()
                    .flex_1()
                    .h_full()
                    .accessibility_label(move || Some(label.clone().into()))
                    .on_press(move || {
                        haptic(Haptic::Selection);
                        selected.update(|cur| {
                            *cur = if *cur == Some(index) {
                                None
                            } else {
                                Some(index)
                            };
                        });
                    })
                    .child(col)
                    .into_element()
            } else {
                col.flex_1().accessible(true).label(label).into_element()
            }
        });
    let labels = days.iter().enumerate().map(move |(i, day)| {
        let day = *day;
        let is_today = day == today;
        let is_future = day > today;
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
        view()
            .flex_1()
            .items_center()
            .gap(px(3.0))
            .child(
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
                        } else if is_future {
                            color::FAINT
                        } else {
                            color::MUTED
                        }
                    })
                    .text_center()
                    .number_of_lines(1),
            )
            .child(is_today.then(|| {
                view()
                    .size(px(3.5))
                    .rounded_full()
                    .bg(color::ACCENT)
                    .accessibility_elements_hidden(true)
            }))
    });
    let inspected_day = move || {
        let idx = selected.get()?;
        inspected_days.with(|d| d.get(idx).copied())
    };
    let inspected_line = move || {
        let idx = selected.get()?;
        let day = inspected_days.with(|d| d.get(idx).copied())?;
        let k = inspected_kcal.with(|v| v.get(idx).copied().flatten())?;
        let mut line = format!("{} · {} {}", s().short_date(day), format::kcal(k), s().kcal);
        if let Some(g) = goal.filter(|g| *g > 0.0) {
            let diff = k - g;
            if diff > 0.5 {
                line.push_str(&format!(" ({}{})", copy("+", "超 "), format::kcal(diff)));
            } else if diff < -0.5 {
                line.push_str(&format!(" (−{})", format::kcal(-diff)));
            }
        }
        Some(line)
    };
    view()
        .gap(px(8.0))
        // Fixed-height meta strip: tapping any bar swaps text in place with
        // zero vertical layout shift.
        .child(
            view()
                .min_h(px(26.0))
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    text(move || {
                        inspected_line().unwrap_or_else(|| {
                            copy("Tap a bar to inspect", "点按柱条查看单日").to_owned()
                        })
                    })
                    .typo(Type::Caption)
                    .tabular_nums()
                    .style_when(
                        move || selected.get().is_some(),
                        |s| s.font_weight(FontWeight::SEMIBOLD),
                    )
                    .text_color(move || {
                        if selected.get().is_some() {
                            color::INK
                        } else {
                            color::FAINT
                        }
                    })
                    .flex_1(),
                )
                .child(dynamic(move || {
                    if let (Some(day), Some(sheets)) = (inspected_day(), sheets) {
                        button()
                            .flex_row()
                            .items_center()
                            .gap(px(2.0))
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded_full()
                            .on_press(move || {
                                sheets.jump_to.set(Some(day));
                                nav::select(Tab::Records);
                            })
                            .child(
                                text(|| copy("Records", "查看记录"))
                                    .typo(Type::Caption)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::ACCENT_INK),
                            )
                            .child(icon(Icon::ChevronRight, 13.0, color::ACCENT_INK))
                            .into_element()
                    } else if let Some(g) = goal {
                        text(format!("{} {}", s().chart_goal, format::kcal(g)))
                            .typo(Type::Caption)
                            .tabular_nums()
                            .text_color(color::MUTED)
                            .text_right()
                            .into_element()
                    } else {
                        view().into_element()
                    }
                })),
        )
        .child(
            view()
                .h(px(CHART))
                // Quiet 0.5pt horizontal instrument guides (mid + baseline).
                .child(
                    view()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(CHART * 0.5))
                        .h(px(0.5))
                        .bg(color::LINE.opacity(0.65))
                        .pointer_events(PointerEvents::None),
                )
                .child(
                    view()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(0.5))
                        .bg(color::LINE)
                        .pointer_events(PointerEvents::None),
                )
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
                        .h(px(1.0))
                        .bg(color::MUTED.opacity(0.42))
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
    let mut domain_low = low - pad;
    let mut domain_high = high + pad;
    // Pull goal into the plotted domain when reasonably close so the goal
    // reference line stays visible rather than silently clipped.
    if let Some(g) = goal {
        if g < domain_low && (low - g) <= 2.5 {
            domain_low = g - 0.3;
        } else if g > domain_high && (g - high) <= 2.5 {
            domain_high = g + 0.3;
        }
    }
    let offscale_goal = goal.and_then(|g| {
        if g < domain_low {
            Some(format!("↓ {} {}", s().chart_goal, format(g)))
        } else if g > domain_high {
            Some(format!("↑ {} {}", s().chart_goal, format(g)))
        } else {
            None
        }
    });
    let range_caption = ((high - low) > 0.05)
        .then(|| format!("{} {} – {}", s().value_range, format(low), format(high)));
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
                        .size(Size::Small)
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
                domain: [domain_low, domain_high],
                samples,
                color: tint,
                goal,
            }
            .draw(move || height.get() as f32),
        )
        .child(
            (range_caption.is_some() || offscale_goal.is_some()).then(|| {
                view()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .pt_1()
                    .child(range_caption.map(|r| {
                        text(r)
                            .typo(Type::Caption)
                            .tabular_nums()
                            .text_color(color::MUTED)
                    }))
                    .child(offscale_goal.map(|g| {
                        text(g)
                            .typo(Type::Caption)
                            .tabular_nums()
                            .text_color(color::MUTED)
                    }))
            }),
        )
        .into_element()
}
