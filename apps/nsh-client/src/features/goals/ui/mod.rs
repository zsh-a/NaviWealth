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

mod detail;
mod editor;
pub(crate) mod entry;
mod measure;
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
        crate::shell::presentation::present(crate::shell::presentation::Task::SetGoal(spec.clone()))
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
            (Some(from), Some(to)) => Some(crate::features::metrics::Span { from, to }.label()),
            (Some(d), None) => Some(format!(
                "{} {}",
                copy("Starts", "从"),
                s().axis_date(d, true)
            )),
            (None, Some(d)) => Some(format!(
                "{} {}",
                copy("Until", "截止"),
                s().axis_date(d, true)
            )),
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

/// A shortcut from a reading stays over the originating report.
pub(crate) fn new_goal(spec: Spec, closed: impl Fn() + 'static) -> impl IntoElement {
    editor::host(
        signal(Some(Draft::new(spec))),
        |change| {
            manual(change)?;
            show_toast(copy("Goal saved", "目标已保存"), None);
            Ok(())
        },
        closed,
    )
}

/// No model account is needed to review or change an active target.
pub(crate) fn page(id: Option<String>) -> NavPage {
    let is_detail = id.is_some();
    let id = stored(id);
    let edit = signal(None);
    let inactive = signal(false);
    let list = computed(all);
    let selected = computed(move || {
        let id = id.get()?;
        list.with(|result| result.as_ref().ok()?.iter().find(|g| g.id == id).cloned())
    });
    let back = move || {
        if inactive.get_untracked() {
            inactive.set(false);
        } else {
            nav::pop()
        }
    };
    let title = move || -> SharedString {
        if let Some(goal) = selected.get() {
            return detail::title(&goal.plan).into();
        }
        if is_detail {
            copy("Goal", "目标")
        } else if inactive.get() {
            copy("Goal history", "历史目标")
        } else {
            copy("My goals", "我的目标")
        }
        .into()
    };
    let add = move || edit.set(Some(Draft::new(Spec::new(Metric::Protein))));
    let current = |g: &Goal| {
        matches!(g.plan.state, State::Active | State::Paused)
            && g.plan.deadline.is_none_or(|d| d >= clock::today())
    };
    let actions = dynamic(move || {
        if let Some(goal) = selected.get() {
            Some(
                ToolbarIcon::new(Icon::Pencil, || copy("Edit goal", "编辑目标").into())
                    .on_press(move || edit.set(Some(Draft::edit(goal.clone()))))
                    .test_id("goal-edit"),
            )
        } else if !is_detail
            && !inactive.get()
            && list.with(|result| result.as_ref().is_ok_and(|rows| rows.iter().any(current)))
        {
            Some(
                ToolbarIcon::new(Icon::Plus, || copy("New goal", "新增目标").into())
                    .on_press(add)
                    .test_id("goal-add"),
            )
        } else {
            None
        }
    });
    let basis = signal(false);
    let history_open = signal(false);
    let body = dynamic(move || {
        let Ok(rows) = list.get() else {
            return secondary(copy("Couldn’t load goals.", "暂时无法读取目标。").into())
                .into_element();
        };
        if is_detail {
            return match selected.get() {
                Some(goal) => detail::content(goal, basis, history_open).into_element(),
                None => secondary(copy("Goal no longer available", "目标已不可用").into())
                    .into_element(),
            };
        }
        let (active, past): (Vec<_>, _) = rows.into_iter().partition(current);
        let older = !past.is_empty();
        let rows = if inactive.get() { past } else { active };
        let empty = rows.is_empty();
        let mut windows = Windows::default();
        view()
            .children(rows.into_iter().map(move |g| {
                let id = g.id.clone();
                row(g, &mut windows, move || open(id.clone()))
            }))
            .child((empty && !inactive.get()).then(|| {
                crate::ui::feedback::empty_state(Icon::Target, || {
                    copy("No active goals", "暂无进行中的目标").into()
                })
                .action(
                    Btn::tonal()
                        .icon(Icon::Plus)
                        .label(|| copy("Set a goal", "设定目标").into())
                        .on_press(add)
                        .test_id("goal-add"),
                )
            }))
            .child((older && !inactive.get()).then(move || {
                Btn::link()
                    .label(|| copy("Goal history", "历史目标").into())
                    .on_press(move || inactive.set(true))
                    .test_id("goals-past")
            }))
            .into_element()
    });
    let created = stored(None);
    nav_page()
        .title(title)
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(move || !inactive.get())
        .on_back_press(back)
        .child(
            viewport()
                .child(top_bar(title, back, Some(actions.into_element())))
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
                                .child(body),
                        ),
                )
                .child(editor::host(
                    edit,
                    move |change| {
                        let after = change.after.id.clone();
                        manual(change)?;
                        if !is_detail {
                            created.replace(Some(after));
                        }
                        Ok(())
                    },
                    move || {
                        if let Some(id) = created.replace(None) {
                            open(id);
                        }
                    },
                ))
                .child(crate::ui::toast::page_notice()),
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
