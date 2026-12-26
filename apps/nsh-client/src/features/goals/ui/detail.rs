//! Progress comes first. The reporting basis and change log stay one tap away.
use super::*;
use crate::{
    features::{
        goals::{Native, completed_days},
        metrics::Unit,
    },
    shell::components::detail_kit::fact,
    ui::surface::{disclosure, hairline},
};

pub(super) fn title(p: &Plan) -> String {
    let label = p.label();
    if !p.title.is_empty() || p.native() == Some(Native::Budget) {
        label
    } else {
        format!("{label}{}", copy(" goal", "目标"))
    }
}

fn amount(unit: Unit, progress: Option<&Progress>) -> AnyElement {
    let value = progress.and_then(|r| r.amount(unit));
    match (unit, value) {
        (Unit::Money(_), Some(n)) => crate::features::finance::ui::currency::headline(
            unit.display(n),
            Type::Display,
            color::ink(),
            0.,
        )
        .into_element(),
        (Unit::Seconds | Unit::Count, Some(n)) => text(unit.display(n))
            .typo(Type::Report)
            .tabular_nums()
            .text_color(color::ink())
            .into_element(),
        _ => crate::ui::figures::stat(
            move || {
                value
                    .and_then(|n| i64::try_from(n).ok())
                    .map(|n| unit.input(n))
            },
            move || unit.suffix().into(),
        )
        .into_element(),
    }
}

pub(super) fn content(
    goal: Goal,
    info: Signal<bool>,
    history_open: Signal<bool>,
) -> impl IntoElement {
    let p = &goal.plan;
    let day = clock::today();
    let progress = goal.progress(day);
    let unit = p.spec.unit();
    let mut line = if p.kind == Kind::Reach {
        format!("{} {}", copy("Target", "目标"), p.target())
    } else {
        p.condition()
    };
    if let Some(gap) = progress.as_ref().and_then(|r| r.difference(p)) {
        line.push_str(" · ");
        line.push_str(&gap);
    }
    let mut summary = view()
        .gap_2()
        .pt_3()
        .pb_4()
        .child(amount(unit, progress.as_ref()))
        .child(
            text(line)
                .typo(Type::Body)
                .tabular_nums()
                .text_color(color::ink()),
        );
    if !p.active(day) {
        summary = summary.child(secondary(p.status(day).into()));
    }
    if let Some(end) = p.deadline {
        summary = summary.child(secondary(format!(
            "{} {}",
            copy("Deadline", "截止"),
            s().axis_date(end, true)
        )));
    }
    if let Some(r) = &progress {
        let measured = match &r.point.evidence {
            Evidence::Measurement {
                last: Some(date), ..
            } if *date != day => Some(format!(
                "{} {}",
                copy("Measured", "测于"),
                s().axis_date(*date, date.0.year() != day.0.year())
            )),
            _ if p.cycle != Cycle::Once => Some(r.span.label()),
            _ => None,
        };
        summary = summary
            .child(measured.map(secondary))
            .child(r.point.note(r.span).map(secondary));
    }
    let mut body = view().child(summary).child(hairline(0.));
    if let Some(r) = &progress {
        if let Some(event) = &p.spec.event {
            if !matches!(r.point.evidence, Evidence::Unavailable) {
                let days: std::collections::BTreeSet<_> = crate::extension_host::event_dates(
                    &event.extension,
                    &event.tracker,
                    r.span.from,
                    r.span.to,
                )
                .into_iter()
                .collect();
                body = body.child(view().flex_row().flex_wrap().children(days.into_iter().map(
                    |d| {
                        Btn::link()
                            .label(move || s().short_date(d).into())
                            .on_press(move || nav::open_records_day(d, nav::RecordsFocus::Event))
                    },
                )));
            } else {
                let extension = event.extension.clone();
                body = body.child(
                    Btn::link()
                        .label(|| copy("Manage tracker", "管理追踪").into())
                        .on_press(move || nav::push(Route::ExtensionDetail(extension.clone()))),
                );
            }
        } else if let Some(date) = match r.point.evidence {
            Evidence::Measurement { last, .. } => last,
            _ if r.span.days() == 1 => Some(r.span.to),
            _ => None,
        } {
            let spec = p.spec.clone();
            body = body.child(
                Btn::link()
                    .label(|| copy("Day’s records", "当日记录").into())
                    .on_press(move || spec.open_day(date)),
            );
        }
    }
    let versions = history(&goal.id).unwrap_or_default();
    if p.cycle == Cycle::Day && p.active(day) && !versions.is_empty() {
        let (met, known) = completed_days(&versions, day, 7);
        if known > 0 {
            body = body.child(secondary(format!(
                "{} · {} {known} {} · {} {met} {}",
                copy("Previous 7 days", "过去 7 天"),
                copy("Measured", "可判断"),
                copy("days", "天"),
                copy("Reached", "达标"),
                copy("days", "天")
            )));
        }
    }
    if p.active(day) && p.spec.available() {
        body = body.child(crate::features::reminders::ui::goal_action(&goal));
    }
    let plan = p.clone();
    body = body
        .child(hairline(0.))
        .child(
            disclosure(info, || copy("How it’s tracked", "统计口径").into()).test_id("goal-basis"),
        )
        .child(when(
            move || info.get(),
            move || {
                let plan = &plan;
                view()
                    .pb_2()
                    .child(fact(copy("Measure", "统计指标"), plan.spec.basis()))
                    .child(
                        plan.start
                            .map(|d| fact(copy("Starts", "起始日"), s().axis_date(d, true))),
                    )
                    .child(
                        plan.baseline
                            .map(|n| fact(copy("Starting point", "起点"), unit.display(n.into()))),
                    )
                    .child(
                        plan.native()
                            .map(|n| fact(copy("Linked setting", "同步设置"), n.label().into())),
                    )
            },
        ));
    if versions.len() > 1 {
        body = body
            .child(hairline(0.))
            .child(
                disclosure(history_open, || copy("History", "调整记录").into())
                    .test_id("goal-history"),
            )
            .child(when(
                move || history_open.get(),
                move || {
                    view().children(versions.iter().map(|g| {
                        let date = g
                            .effective
                            .map_or_else(String::new, |d| s().axis_date(d, true));
                        let mut label = g.plan.condition();
                        if g.plan.state != State::Active {
                            label.push_str(" · ");
                            label.push_str(g.plan.status(day));
                        }
                        fact(date, label)
                    }))
                },
            ));
    }
    body
}
