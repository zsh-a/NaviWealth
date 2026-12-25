use super::*;
use crate::features::{
    goals,
    metrics::{Span, Spans, Spec, Unit},
};
use navi_health::meal::Day;
use nsh_core::{PanActivation, element::ImageSrc};
use views::{Checkpoint, Display, Observation};

fn caption(label: String) -> impl IntoElement {
    text(label)
        .typo(Type::Subhead)
        .tabular_nums()
        .text_color(color::muted())
}

pub(super) fn unavailable(target: Route) -> AnyElement {
    row_button(move || nav::push(target.clone()))
        .px_0()
        .gap_2()
        .child(
            text(copy("Source unavailable", "数据源不可用"))
                .typo(Type::Callout)
                .text_color(color::muted())
                .flex_1(),
        )
        .child(
            text(copy("Manage", "管理"))
                .typo(Type::Callout)
                .text_color(color::accent_ink()),
        )
        .child(icon(Icon::ChevronRight, 16., color::muted()))
        .into_element()
}

pub(super) fn progress(checkpoint: Option<Box<Checkpoint>>) -> impl IntoElement {
    dynamic(move || {
        let Some(p) = checkpoint
            .as_ref()
            .filter(|p| goals::all().is_ok_and(|g| p.allowed(&g)))
        else {
            let route = if checkpoint
                .as_ref()
                .is_some_and(|p| !p.goal.plan.spec.available())
            {
                Route::Extensions
            } else {
                Route::Goals(None)
            };
            return unavailable(route);
        };
        let id = p.goal.id.clone();
        row_button(move || goals::ui::open(id.clone()))
            .px_0()
            .gap_2()
            .test_id("view-progress")
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.))
                    .gap_1()
                    .child(goals::ui::reading(&p.goal.plan, p.progress.as_ref()))
                    .child(p.progress.as_ref().map(|r| caption(r.span.label()))),
            )
            .child(icon(Icon::ChevronRight, 16., color::muted()))
            .into_element()
    })
}

fn date_values(row: &Observation, span: Span, unit: Unit) -> Vec<(Day, Option<i128>)> {
    let first = span.to.plus_days(1 - row.values.len() as i32);
    row.values
        .iter()
        .enumerate()
        .map(|(i, n)| (first.plus_days(i as i32), n.and_then(|n| n.scaled(unit))))
        .collect()
}

fn table(spec: Spec, rows: Vec<(Day, Option<i128>)>) -> impl IntoElement {
    let count = rows.len();
    let limit = signal(7);
    let unit = spec.unit();
    dynamic(move || {
        let spec = spec.clone();
        view()
            .test_id("view-table")
            .children(rows.iter().rev().take(limit.get()).map(|&(day, n)| {
                let spec = spec.clone();
                row_button(move || spec.open_day(day))
                    .px_0()
                    .w_full()
                    .min_h(px(48.))
                    .gap_2()
                    .child(
                        text(s().short_date(day))
                            .typo(Type::Callout)
                            .text_color(color::muted())
                            .flex_1(),
                    )
                    .child(
                        text(n.map_or_else(|| "—".into(), |n| unit.display(n)))
                            .typo(Type::Callout)
                            .tabular_nums()
                            .text_color(color::ink())
                            .flex_shrink_1(),
                    )
                    .child(icon(Icon::ChevronRight, 15., color::muted()))
            }))
            .child((limit.get() < count).then(|| {
                action(copy("Show more", "查看更多").into(), move || {
                    limit.update(|n| *n += 14)
                })
            }))
    })
}

/// The readout always reserves one row. Missing observations break the
/// line, and the horizontal responder leaves vertical page scrolling alone.
fn trend(spec: Spec, rows: Vec<(Day, Option<i128>)>) -> impl IntoElement {
    let n = rows.len();
    let unit = spec.unit();
    let mut values = rows.iter().filter_map(|r| r.1);
    let Some(first) = values.next() else {
        return view();
    };
    let (lo, hi) = values.fold((first, first), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let mut svg_body = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 360 100" width="360" height="100" preserveAspectRatio="none">"#,
    );
    let mut last = None;
    for (i, (_, v)) in rows.iter().enumerate() {
        let Some(v) = *v else {
            last = None;
            continue;
        };
        let x = (i as f64 + 0.5) * 360. / n as f64;
        let y = if hi == lo {
            50.
        } else {
            90. - 80. * (v - lo) as f64 / (hi - lo) as f64
        };
        if let Some((a, b)) = last {
            svg_body.push_str(&format!(r#"<path d="M{a:.1} {b:.1}L{x:.1} {y:.1}" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/>"#));
        } else if !rows.get(i + 1).is_some_and(|r| r.1.is_some()) {
            svg_body.push_str(&format!(
                r#"<circle cx="{x:.1}" cy="{y:.1}" r="3" fill="currentColor"/>"#
            ));
        }
        last = Some((x, y));
    }
    svg_body.push_str("</svg>");
    let idx = signal(rows.iter().rposition(|r| r.1.is_some()).unwrap_or(n - 1));
    let values = stored(rows);
    let width = stored(0_f32);
    let focus = move |event: &ResponderEvent| {
        let w = width.get();
        if w > 0. {
            let i = ((event.location.x.0 / w * n as f32) as usize).min(n - 1);
            if idx.get_untracked() != i {
                idx.set(i);
            }
        }
    };
    let day = move || values.with(|rows| rows[idx.get()].0);
    let amount = move || {
        values.with(|rows| rows[idx.get()].1).map_or_else(
            || copy("No record", "未记录").to_owned(),
            |v| unit.display(v),
        )
    };
    view()
        .gap_1()
        .child(
            view()
                .test_id("view-trend")
                .accessibility_elements_hidden(true)
                .h(px(108.))
                .flex_row()
                .on_layout(move |b: &Bounds<Points>| {
                    width.replace(b.size.width.0);
                })
                .claim_touches(TouchClaim::on_pan(PanActivation::horizontal(
                    px(6.),
                    px(8.),
                )))
                .on_responder_grant(focus)
                .on_responder_move(focus)
                .on_responder_release(focus)
                .child(
                    view()
                        .absolute()
                        .top(px(0.))
                        .left(px(0.))
                        .right(px(0.))
                        .pointer_events(PointerEvents::None)
                        .child(
                            svg(ImageSrc::svg_markup(&svg_body))
                                .w_full()
                                .h(px(108.))
                                .text_color(color::accent_ink()),
                        ),
                )
                .children((0..n).map(move |i| {
                    nsh_base::button()
                        .flex_1()
                        .min_w(px(0.))
                        .items_center()
                        .on_press(move || idx.set(i))
                        .child(view().w(px(1.)).h_full().bg(move || {
                            if idx.get() == i {
                                color::accent_ink().opacity(0.55)
                            } else {
                                AdaptiveColor::TRANSPARENT
                            }
                        }))
                })),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .child(
                    IconBtn::new(Icon::ChevronLeft, || copy("Previous day", "前一天").into())
                        .disabled(move || idx.get() == 0)
                        .on_press(move || idx.update(|i| *i = i.saturating_sub(1))),
                )
                .child(
                    row_button(move || spec.open_day(day()))
                        .test_id("view-day")
                        .px_0()
                        .flex_1()
                        .min_w(px(0.))
                        .justify_center()
                        .gap_1()
                        .child(
                            text(move || format!("{} · {}", s().short_date(day()), amount()))
                                .typo(Type::Callout)
                                .tabular_nums()
                                .text_color(color::accent_ink())
                                .number_of_lines(1)
                                .shrink_to_fit(0.75)
                                .flex_shrink_1(),
                        ),
                )
                .child(
                    IconBtn::new(Icon::ChevronRight, || copy("Next day", "后一天").into())
                        .disabled(move || idx.get() + 1 >= n)
                        .on_press(move || idx.update(|i| *i = (*i + 1).min(n - 1))),
                ),
        )
}

fn comparison(row: &Observation, spans: Spans, unit: Unit, style: Display) -> Option<String> {
    let previous = row.previous.as_ref()?;
    let comparable = row
        .point
        .comparable(previous, spans.current, spans.previous);
    if !comparable {
        return Some(copy("Not enough comparable records", "可比记录不足").into());
    }
    let before = previous.value?.scaled(unit)?;
    let now = row.point.value?.scaled(unit)?;
    let delta = now.checked_sub(before)?;
    let sign = if delta > 0 { "+" } else { "" };
    let value = if unit == Unit::Percent {
        format!(
            "{} {}",
            unit.display(delta).trim_end_matches('%'),
            copy("pp", "个百分点")
        )
    } else {
        unit.display(delta)
    };
    let reference = if style == Display::Insight {
        format!("{} {}", copy("Change vs", "相比"), spans.previous.label())
    } else {
        format!("{} · {}", spans.previous.label(), unit.display(before))
    };
    Some(format!("{reference} · {sign}{value}"))
}

pub(super) fn observation(
    spec: Spec,
    row: Observation,
    style: Display,
    spans: Spans,
) -> impl IntoElement {
    let open = signal(false);
    dynamic(move || {
        if !row.allowed(&spec) {
            return unavailable(
                spec.event
                    .as_ref()
                    .map(|t| Route::ExtensionDetail(t.extension.clone()))
                    .unwrap_or(Route::Extensions),
            );
        }
        let unit = spec.unit();
        let source = spec.clone();
        let mut body = view()
            .gap_1()
            .child(
                row_button(move || open.update(|v| *v = !*v))
                    .test_id("view-measure")
                    .px_0()
                    .gap_2()
                    .style_when(
                        || window().width.0 / font_scale() < 340.,
                        |s| s.flex_col().items_start().gap_1(),
                    )
                    .child(
                        text(spec.reading_title(spans.current))
                            .typo(Type::Body)
                            .text_color(color::ink())
                            .min_w(px(0.))
                            .style_when(|| window().width.0 / font_scale() >= 340., |s| s.flex_1()),
                    )
                    .child(
                        text(if row.point.value.is_none() {
                            row.point.note(spans.current).unwrap_or_default()
                        } else {
                            row.point.display(unit)
                        })
                        .typo(Type::Headline)
                        .tabular_nums()
                        .text_color(color::ink())
                        .flex_shrink_1(),
                    )
                    .child(crate::ui::surface::disclosure_chevron(open)),
            )
            .child(
                row.point
                    .value
                    .and_then(|_| row.point.note(spans.current))
                    .map(caption),
            )
            .child(comparison(&row, spans, unit, style).map(caption))
            .child(when(
                move || open.get(),
                move || {
                    let target = source.clone();
                    let drill = source.clone();
                    view().gap_1().child(caption(source.basis())).child(
                        view()
                            .flex_row()
                            .flex_wrap()
                            .child(source.metric.can_target().then(|| {
                                let spec = target.clone();
                                Btn::link()
                                    .label(move || {
                                        if goals::ui::for_metric(&spec).is_some() {
                                            copy("View goal", "查看目标").into()
                                        } else {
                                            copy("Set a goal", "设为目标").into()
                                        }
                                    })
                                    .on_press(move || goals::ui::open_metric(&target))
                                    .test_id("set-metric-goal")
                            }))
                            .child(action(
                                copy("Day’s records", "当日记录").into(),
                                move || drill.open_day(spans.current.to),
                            )),
                    )
                },
            ));
        if !row.values.is_empty() {
            let rows = date_values(&row, spans.current, unit);
            if rows.len() < spans.current.days() as usize {
                body = body.child(caption(format!(
                    "{} – {}",
                    s().short_date(rows[0].0),
                    s().short_date(spans.current.to)
                )));
            }
            body = if style == Display::Trend {
                body.child(trend(spec.clone(), rows))
            } else {
                body.child(table(spec.clone(), rows))
            };
        }
        body.into_element()
    })
}
