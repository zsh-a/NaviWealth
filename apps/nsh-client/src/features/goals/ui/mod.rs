//! The same editor and preview are used from Review, a metric and a conversation.
use super::{Change, Cycle, Goal, Kind, Plan, Progress, State, all, history, manual, prepare};
use crate::{
    features::metrics::{Evidence, Metric, Spec, Windows},
    i18n::{catalog::copy, s},
    infrastructure::clock,
    shell::{
        components::parts::{status_bar, top_bar},
        nav::{self, Route},
    },
    ui::{
        Btn, Icon, IconBtn, Type, Typo, color, icon,
        sheet::{self, SheetMode},
        space,
        surface::{self, form_scroll, row_button, viewport},
        toast::show_toast,
        toolbar::ToolbarIcon,
    },
};
use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

mod editor;
pub(crate) mod entry;
mod proposal;
pub(crate) mod related;
use editor::Draft;
pub(crate) use proposal::proposal;

fn problem(key: &str) -> &'static str {
    match key {
        "goal_unchanged" => copy("This goal is already set.", "目标未变化。"),
        "goal_changed" => copy(
            "This goal has changed. Reopen it to review.",
            "目标已变化，请重新打开核对。",
        ),
        "goal_expired" => copy(
            "Choose a deadline from today onwards.",
            "请将截止日设为今天或之后。",
        ),
        "allocation_total" => copy(
            "Allocation targets add up to more than 100%.",
            "配置目标合计超过 100%。",
        ),
        "allocation_unavailable" => copy(
            "Enable the Assets overview to edit allocation.",
            "请先启用资产总览再修改配置。",
        ),
        "tracker_unavailable" => copy("Enable this data source first.", "请先启用对应的数据源。"),
        "duplicate_goal" => copy(
            "Edit the existing goal instead.",
            "目标已存在，请直接编辑。",
        ),
        "invalid_goal" => copy(
            "Check the target, unit and dates.",
            "请核对目标值、单位和日期。",
        ),
        _ => copy("Couldn’t save. Try again.", "保存失败，请重试。"),
    }
}

pub(crate) fn open(id: String) {
    nav::push(Route::Goals(Some(id)));
}

pub(crate) fn for_metric(spec: &Spec) -> Option<Goal> {
    all()
        .ok()?
        .into_iter()
        .find(|g| &g.plan.spec == spec && g.plan.active(clock::today()))
}

pub(crate) fn open_metric(spec: &Spec) {
    if let Some(goal) = for_metric(spec) {
        open(goal.id)
    } else {
        nav::push(Route::SetGoal(spec.clone()))
    }
}

fn secondary(value: String) -> impl IntoElement {
    text(value)
        .typo(Type::Subhead)
        .tabular_nums()
        .text_color(color::muted())
}

impl Plan {
    fn source(&self) -> Option<String> {
        self.native()
            .map(|n| format!("{} · {}", copy("Linked setting", "同步设置"), n.label()))
    }

    fn dates(&self) -> Option<String> {
        match (self.start, self.deadline) {
            (Some(a), Some(b)) => Some(format!("{a} – {b}")),
            (Some(d), None) => Some(format!("{} {d}", copy("Starts", "从"))),
            (None, Some(d)) => Some(format!("{} {d}", copy("Until", "截止"))),
            _ => None,
        }
    }
}

pub(crate) fn reading(plan: &Plan, progress: Option<&Progress>) -> View {
    let unit = plan.spec.unit();
    let line = progress.filter(|p| p.point.value.is_some()).map(|p| {
        let mut value = p.point.display(unit);
        if let Some(gap) = p.difference(plan) {
            value.push_str(" · ");
            value.push_str(&gap);
        }
        value
    });
    view()
        .min_w(px(0.))
        .gap_1()
        .child(
            text(plan.label())
                .typo(Type::Headline)
                .text_color(color::ink()),
        )
        .child(line.map(|line| {
            text(line)
                .typo(Type::Body)
                .tabular_nums()
                .text_color(color::ink())
        }))
        .child(secondary(plan.condition()))
        .child(progress.and_then(|p| p.point.note(p.span)).map(secondary))
}

fn row(goal: Goal, windows: &mut Windows, select: impl Fn() + 'static) -> nsh_base::ButtonElement {
    let day = clock::today();
    let p = &goal.plan;
    let progress = p
        .active(day)
        .then(|| goal.progress_in(day, windows))
        .flatten();
    row_button(select)
        .test_id("goal-row")
        .px_0()
        .py_3()
        .gap_2()
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .gap_1()
                .child(reading(p, progress.as_ref()))
                .child((!p.active(day)).then(|| secondary(p.status(day).into()))),
        )
        .child(icon(Icon::ChevronRight, 16., color::muted()))
}

fn detail(goal: Goal, edit: Signal<Option<Draft>>) -> impl IntoElement {
    let day = clock::today();
    let p = &goal.plan;
    let progress = goal.progress(day);
    let mut body = view()
        .gap_3()
        .child(reading(p, progress.as_ref()))
        .child((p.spec.basis() != p.label()).then(|| secondary(p.spec.basis())))
        .child(p.dates().map(secondary))
        .child(p.baseline.map(|v| {
            secondary(format!(
                "{} {}",
                copy("Starting point", "起点"),
                p.spec.unit().display(i128::from(v))
            ))
        }))
        .child(p.source().map(secondary));
    if let Some(r) = &progress {
        body = body.child(secondary(if p.active(day) {
            r.span.label()
        } else {
            format!("{} · {}", p.status(day), r.span.label())
        }));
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
        let (met, known) = super::completed_days(&versions, day, 7);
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
    let draft = Draft::edit(goal.clone());
    body = body.child(
        Btn::primary()
            .label(|| copy("Edit goal", "编辑目标").into())
            .on_press(move || edit.set(Some(draft.clone())))
            .test_id("goal-edit"),
    );
    if p.active(day) && p.spec.available() {
        body = body.child(crate::features::reminders::ui::goal_action(&goal));
    }
    if !versions.is_empty() {
        body = body
            .child(
                text(copy("History", "调整记录"))
                    .typo(Type::Headline)
                    .mt_3()
                    .text_color(color::ink()),
            )
            .children(versions.into_iter().map(|g| {
                let date = g.effective.map_or_else(String::new, |d| d.to_string());
                let mut label = g.plan.condition();
                if g.plan.state != State::Active {
                    label.push_str(" · ");
                    label.push_str(g.plan.status(day));
                }
                view().gap_1().child(secondary(date)).child(
                    text(label)
                        .typo(Type::Callout)
                        .tabular_nums()
                        .text_color(color::ink()),
                )
            }));
    }
    body
}

/// No model account is needed to review or change an active target.
pub(crate) fn page(id: Option<String>, new: Option<Spec>) -> NavPage {
    let direct = id.is_some();
    let selected = signal(id);
    let edit = signal(new.map(Draft::new));
    let inactive = signal(false);
    let list = computed(all);
    let back = move || {
        if direct {
            nav::pop();
        } else if selected.with_untracked(Option::is_some) {
            selected.set(None)
        } else if inactive.get_untracked() {
            inactive.set(false)
        } else {
            nav::pop()
        }
    };
    let title = move || {
        if selected.with(Option::is_some) {
            copy("Goal", "目标")
        } else if inactive.get() {
            copy("Goal history", "历史目标")
        } else {
            copy("My goals", "我的目标")
        }
    };
    let add = move || edit.set(Some(Draft::new(Spec::new(Metric::Protein))));
    let actions = when(
        move || selected.with(Option::is_none) && !inactive.get(),
        move || {
            ToolbarIcon::new(Icon::Plus, || copy("New goal", "新增目标").into())
                .on_press(add)
                .test_id("goal-add")
        },
    );
    nav_page()
        .title(move || SharedString::from(title()))
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(false)
        .on_back_press(back)
        .child(
            viewport()
                .child(top_bar(
                    move || title().into(),
                    back,
                    Some(actions.into_element()),
                ))
                .child(
                    form_scroll()
                        .test_id("goals-scroll")
                        .flex_1()
                        .min_h(px(0.))
                        .child(
                            view()
                                .px(px(space::GUTTER))
                                .pt_2()
                                .pb_safe_area_plus(px(24.))
                                .child(dynamic(move || {
                                    let Ok(rows) = list.get() else {
                                        return secondary(
                                            copy("Couldn’t load goals.", "暂时无法读取目标。")
                                                .into(),
                                        )
                                        .into_element();
                                    };
                                    if let Some(id) = selected.get() {
                                        return match rows.into_iter().find(|g| g.id == id) {
                                            Some(g) => detail(g, edit).into_element(),
                                            None => secondary(
                                                copy("Goal no longer available", "目标已不可用")
                                                    .into(),
                                            )
                                            .into_element(),
                                        };
                                    }
                                    let day = clock::today();
                                    let (current, past): (Vec<_>, _) =
                                        rows.into_iter().partition(|g| {
                                            matches!(g.plan.state, State::Active | State::Paused)
                                                && g.plan.deadline.is_none_or(|d| d >= day)
                                        });
                                    let older = !past.is_empty();
                                    let rows = if inactive.get() { past } else { current };
                                    let empty = rows.is_empty();
                                    let mut windows = Windows::default();
                                    view()
                                        .children(rows.into_iter().map(move |g| {
                                            let id = g.id.clone();
                                            row(g, &mut windows, move || {
                                                selected.set(Some(id.clone()))
                                            })
                                        }))
                                        .child((empty && !inactive.get()).then(|| {
                                            Btn::link()
                                                .icon(Icon::Plus)
                                                .label(|| copy("Set a goal", "设定目标").into())
                                                .on_press(add)
                                        }))
                                        .child((older && !inactive.get()).then(move || {
                                            Btn::link()
                                                .label(|| copy("Goal history", "历史目标").into())
                                                .on_press(move || inactive.set(true))
                                                .test_id("goals-past")
                                        }))
                                        .into_element()
                                })),
                        ),
                )
                .child(editor::host(edit, move |change| {
                    let id = change.after.id.clone();
                    manual(change)?;
                    selected.set(Some(id));
                    Ok(())
                })),
        )
}

pub(crate) fn today() -> impl IntoElement {
    let targets = computed(|| {
        let day = clock::today();
        all()
            .unwrap_or_default()
            .into_iter()
            .filter(|g| g.plan.active(day))
            .collect::<Vec<_>>()
    });
    let expanded = signal(false);
    when(
        move || {
            targets.with(|goals| {
                goals
                    .iter()
                    .any(|g| g.plan.native().is_none() || g.revision > 0)
            })
        },
        move || {
            view()
                .test_id("today-goals")
                .child(
                    row_button(move || expanded.update(|open| *open = !*open))
                        .px_0()
                        .gap_2()
                        .child(icon(Icon::Target, 18., color::accent_ink()))
                        .child(
                            text(|| copy("My goals", "我的目标"))
                                .typo(Type::Headline)
                                .text_color(color::ink())
                                .flex_1(),
                        )
                        .child(
                            text(move || targets.with(Vec::len).to_string())
                                .typo(Type::Callout)
                                .tabular_nums()
                                .text_color(color::muted()),
                        )
                        .child(dynamic(move || {
                            icon(
                                if expanded.get() {
                                    Icon::ChevronDown
                                } else {
                                    Icon::ChevronRight
                                },
                                16.,
                                color::muted(),
                            )
                        })),
                )
                .child(when(
                    move || expanded.get(),
                    move || {
                        dynamic(move || {
                            let mut windows = Windows::default();
                            view()
                                .children(targets.get().into_iter().take(3).map(|g| {
                                    let id = g.id.clone();
                                    row(g, &mut windows, move || open(id.clone()))
                                }))
                                .child(
                                    Btn::link()
                                        .label(|| copy("All goals", "全部目标").into())
                                        .on_press(|| nav::push(Route::Goals(None))),
                                )
                        })
                    },
                ))
        },
    )
}
