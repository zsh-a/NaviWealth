//! One ranked observation on Today; details and controls stay in context.
use super::*;
use crate::features::settings::preferences as settings;
use crate::shell::attention::Panel;
use work::insights::{Feedback, Finding, Kind, Rating, Target, watch};

fn feedback(kind: Kind, choice: Feedback) {
    show(settings::edit_insight_options(|o| {
        o.respond(kind, choice, clock::today())
    }));
}

/// Per-item quieting is immediate. Preferences affect the entire kind, so
/// name it and keep the longer decisions in their own sheet.
fn response_controls(
    item: Stored<Finding>,
    expanded: Signal<Option<String>>,
    opened: Signal<bool>,
    home: bool,
) -> impl IntoElement {
    use crate::ui::sheet::{self, SheetMode};
    let kind = item.with(|v| v.kind);
    let more = signal(false);
    let pending = stored(None::<Box<dyn FnOnce()>>);
    let close = move || more.set(false);
    let defer = move |ignore| {
        expanded.set(None);
        show(settings::edit_insight_options(|o| {
            o.defer(&item.get(), clock::today(), clock::now_ms(), ignore)
        }));
    };
    view()
        .child(when(
            move || opened.get(),
            move || {
                view().child(hairline(0.)).child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            Btn::inline()
                                .label(|| copy("In 2 hours", "两小时后再看").into())
                                .on_press(move || defer(false))
                                .test_id("insight-later"),
                        )
                        .child(
                            Btn::quiet()
                                .label(|| copy("Ignore this", "忽略这条").into())
                                .on_press(move || defer(true))
                                .test_id("insight-ignore"),
                        )
                        .child(
                            Btn::quiet()
                                .icon(Icon::More)
                                .label(|| copy("More", "更多").into())
                                .on_press(move || more.set(true))
                                .test_id("insight-more"),
                        ),
                )
            },
        ))
        .child(sheet::retained_after_close(
            move || more.get().then_some(()),
            move |_| {
                let preferred = settings::insight_options()
                    .rules
                    .get(&kind)
                    .is_some_and(|r| r.preferred);
                let option = move |(label, choice): (&'static str, Feedback)| {
                    row_button(move || {
                        pending.replace(Some(Box::new(move || feedback(kind, choice))));
                        close();
                    })
                    .min_h(px(48.))
                    .px_0()
                    .child(text(label).typo(Type::Body).text_color(color::ink()))
                };
                let body = view()
                    .child(heading(copy("Feedback", "反馈原因")))
                    .children(
                        [
                            (copy("Helpful", "有帮助"), Feedback::Rate(Rating::Helpful)),
                            (
                                copy("Handled · 3d off", "已处理，停三天"),
                                Feedback::Rate(Rating::Handled),
                            ),
                            (
                                copy("Inaccurate · 7d off", "不准确，停七天"),
                                Feedback::Rate(Rating::Inaccurate),
                            ),
                            (
                                copy("Unusual week · 7d off", "特殊情况，停七天"),
                                Feedback::Rate(Rating::Exception),
                            ),
                        ]
                        .into_iter()
                        .map(option),
                    )
                    .child(hairline(0.))
                    .child(
                        view()
                            .mt_4()
                            .child(heading(copy("This type of insight", "同类提示"))),
                    )
                    .children(
                        [
                            (copy("Less often", "少提醒"), Feedback::Rate(Rating::Less)),
                            (
                                copy("Follow up in 7 days", "七天后追踪"),
                                Feedback::FollowUp,
                            ),
                            (
                                if preferred {
                                    copy("Unpin", "取消优先")
                                } else {
                                    copy("Prioritize", "优先显示")
                                },
                                Feedback::Prefer,
                            ),
                            (copy("Pause 7 days", "暂停七天"), Feedback::Pause),
                            (copy("Hide this type", "关闭此类"), Feedback::Hide),
                        ]
                        .into_iter()
                        .map(option),
                    )
                    .child(home.then(|| {
                        view().child(hairline(0.)).child(
                            Btn::quiet()
                                .label(|| {
                                    copy("Hide insights for today", "今天不在首页显示洞察").into()
                                })
                                .on_press(move || {
                                    pending.replace(Some(Box::new(dismiss_today)));
                                    close();
                                })
                                .test_id("insight-hide-today"),
                        )
                    }));
                sheet::task_sheet(
                    move || more.get(),
                    close,
                    || SheetMode::Compact,
                    sheet::sheet_header(
                        move || kind.title().into(),
                        None,
                        || s().close.into(),
                        close,
                    ),
                    body,
                    view(),
                )
                .into_element()
            },
            move || {
                if let Some(action) = pending.replace(None) {
                    expanded.set(None);
                    action();
                }
            },
        ))
}

fn dismiss_today() {
    show(settings::edit_insight_options(|o| {
        o.dismissed = Some(clock::today())
    }));
}

pub(crate) fn open_source(target: &Target, home: bool) {
    match target {
        Target::MissingMeal { day, meal } => {
            use navi_health::meal::MealSlot;
            let slot = match meal {
                navi_extensions::TodayMeal::Breakfast => MealSlot::Breakfast,
                navi_extensions::TodayMeal::Lunch => MealSlot::Lunch,
                navi_extensions::TodayMeal::Dinner => MealSlot::Dinner,
            };
            crate::features::assistant::ui::log_meal(*day, slot);
            return;
        }
        Target::Goal { id, .. } => return crate::features::goals::ui::open(id.clone()),
        Target::Report(r) => {
            if let Err(e) = work::local_report(r.clone()) {
                show_toast(e, None);
                return;
            }
            if home || matches!(nav::open().last(), Some(Route::Insights)) {
                nav::push(Route::Assistant);
            } else {
                nav::pop();
            }
        }
        Target::Account(id) => nav::push(Route::Account(id.clone())),
        Target::Assets => {
            nav::truncate(0);
            nav::select(nav::Tab::Assets);
        }
        Target::Days => {}
    }
    if home {
        dismiss_today();
    }
}

pub(crate) fn symbol(kind: Kind) -> Icon {
    match kind {
        Kind::MissingMeal => Icon::Utensils,
        Kind::Goal => Icon::Target,
        Kind::Shortfall | Kind::Valuation => Icon::Alert,
        _ => Icon::Chart,
    }
}

pub(crate) fn headline(item: &Finding) -> String {
    if settings::insight_options()
        .rules
        .get(&item.kind)
        .is_some_and(|r| r.due(clock::today()))
    {
        format!("{} · {}", copy("Follow-up", "追踪"), item.title)
    } else {
        item.title.clone()
    }
}

pub(crate) fn row(
    item: &Finding,
    panel: Option<Panel>,
    expanded: Signal<Option<String>>,
) -> impl IntoElement + use<> {
    let home = panel.is_some();
    let focused = panel.is_some_and(Panel::focused);
    let key = stored(item.key());
    let active = move || focused || expanded.with(|s| s.as_ref() == Some(&key.get()));
    let toggle = move || expanded.set((!active()).then(|| key.get()));
    let subject = stored(item.clone());
    let head = (!focused).then(|| {
        row_button(toggle)
            .test_id(if home {
                "today-insight"
            } else {
                "review-insight"
            })
            .expanded(move || Some(active()))
            .min_w(px(0.))
            .px_0()
            .min_h(px(56.))
            .gap_2()
            .child(icon(symbol(item.kind), 18., color::accent_ink()))
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.))
                    .gap_1()
                    .child(
                        text(headline(item))
                            .typo(Type::Callout)
                            .tabular_nums()
                            .text_color(color::ink()),
                    )
                    .child((!home).then(|| note(item.detail.clone()))),
            )
            .child(dynamic(move || {
                icon(
                    if active() {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    15.,
                    color::muted(),
                )
            }))
    });
    let detail = item.detail.clone();
    let basis = item.basis.clone();
    let target = item.target.clone();
    let rows = item.evidence.clone();
    view().gap_1().child(head).child(when(active, move || {
        let limit = signal(4usize);
        let feedback_open = signal(false);
        let action_label = match target {
            Target::MissingMeal { .. } => copy("Log meal", "补记餐食"),
            Target::Goal { .. } => copy("View goal", "查看目标"),
            Target::Report(_) => copy("Explore report", "查看报告"),
            Target::Assets => copy("View assets", "查看资产"),
            Target::Account(_) => copy("View account", "查看账户"),
            Target::Days => copy("Done", "看完了"),
        };
        let daily = match &target {
            Target::MissingMeal { meal, .. } => {
                let meal = *meal;
                Some(
                    Btn::link()
                        .label(|| copy("Daily reminder", "每天提醒").into())
                        .on_press(move || {
                            Panel::leave(panel, move || {
                                crate::features::reminders::ui::remind_meal(meal)
                            })
                        })
                        .test_id("remind-missing-meal"),
                )
            }
            _ => None,
        };
        let target = target.clone();
        // The report owns the full statistical evidence. Keep non-report
        // sources reachable even when Today is the only drill-down.
        let report = home && matches!(target, Target::Report(_));
        let count = if report { 0 } else { rows.len() };
        view()
            .gap_1()
            .child(home.then(|| note(detail.clone())))
            .child((!report).then(|| {
                view()
                    .gap_1()
                    .children(basis.lines().map(|line| note(line.into())))
            }))
            .children(
                rows.iter()
                    .take(count)
                    .enumerate()
                    .map(|(i, (day, value))| {
                        let day = *day;
                        let line = format!(
                            "{} · {value}",
                            s().axis_date(day, day.0.year() != clock::today().0.year())
                        );
                        when(
                            move || i < limit.get(),
                            move || {
                                row_button(move || {
                                    Panel::leave(panel, move || {
                                        nav::open_records_day(day, nav::RecordsFocus::All)
                                    })
                                })
                                .min_h(px(48.))
                                .px_0()
                                .child(
                                    text(line.clone())
                                        .typo(Type::Subhead)
                                        .text_color(color::body())
                                        .tabular_nums()
                                        .flex_1(),
                                )
                                .child(icon(
                                    Icon::ChevronRight,
                                    14.,
                                    color::muted(),
                                ))
                            },
                        )
                    }),
            )
            .child(when(
                move || limit.get() < count,
                move || {
                    Btn::inline()
                        .label(|| copy("More days", "更多日期").into())
                        .on_press(move || limit.update(|n| *n += 7))
                },
            ))
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .justify_between()
                    .gap_3()
                    .child(
                        (if matches!(target, Target::Days) {
                            Btn::inline()
                        } else {
                            Btn::link()
                        })
                        .disabled(assistant::busy)
                        .label(move || action_label.into())
                        .on_press(move || {
                            expanded.set(None);
                            let target = target.clone();
                            Panel::leave(panel, move || open_source(&target, home))
                        }),
                    )
                    .child(daily)
                    .child(
                        Btn::quiet()
                            .label(|| copy("Feedback", "反馈").into())
                            .on_press(move || feedback_open.update(|v| *v = !*v))
                            .expanded(move || Some(feedback_open.get())),
                    ),
            )
            .child(response_controls(subject, expanded, feedback_open, home))
    }))
}

pub(crate) fn today() -> Memo<Option<Finding>> {
    let summary = watch();
    computed(move || {
        clock::foreground_ms();
        settings::insight_options()
            .ranked(&summary.get().findings, clock::today(), true)
            .first()
            .map(|f| (*f).clone())
    })
}

pub(super) fn studio_panel() -> impl IntoElement {
    let summary = watch();
    let expanded = signal(None::<String>);
    dynamic(move || {
        let overview = summary.get();
        clock::foreground_ms();
        let today = clock::today();
        let options = settings::insight_options();
        let ranked = options.ranked(&overview.findings, today, false);
        let disabled = options.disabled;
        let mut panel = view()
            .gap_3()
            .test_id("insight-profile")
            .child(disabled.then(|| heading(copy("Local insights off", "本机洞察已关闭"))));
        if !disabled {
            let empty = ranked.is_empty();
            panel = panel.children(ranked.into_iter().map(|f| row(f, None, expanded)));
            if !overview.profile.is_empty() {
                panel = panel
                    .child((!empty).then(|| hairline(0.)))
                    .child(heading(copy("Personal baseline", "个人基线")))
                    .child(
                        overview
                            .profile
                            .iter()
                            .any(|(kind, _)| {
                                matches!(
                                    kind,
                                    Kind::Energy
                                        | Kind::Protein
                                        | Kind::Weight
                                        | Kind::Sleep
                                        | Kind::Steps
                                )
                            })
                            .then(|| {
                                note(copy(
                            "Health: recorded days in the 28 days before the latest full week.",
                            "健康基线取最近 7 个完整日之前的 28 天，仅按有记录的日期计算。",
                        ).into())
                            }),
                    )
                    .children(overview.profile.iter().map(|(_, line)| {
                        text(line.clone())
                            .typo(Type::Subhead)
                            .text_color(color::body())
                            .tabular_nums()
                    }));
            } else if empty {
                panel = panel.child(note(
                    copy("No changes to review.", "暂无需要关注的变化。").into(),
                ));
            }
        }
        if !disabled && options.dismissed == Some(today) {
            panel = panel.child(action(
                copy("Show on Today again", "恢复今天的提醒").into(),
                || {
                    show(settings::edit_insight_options(|o| o.dismissed = None));
                },
            ));
        }
        for (&kind, rule) in &options.rules {
            let status = if rule.hidden {
                copy("Hidden", "已关闭").into()
            } else if let Some(day) = rule.paused_until.filter(|d| *d >= today) {
                format!(
                    "{} {}",
                    copy("Paused through", "暂停至"),
                    s().axis_date(day, true)
                )
            } else if let Some(date) = rule.follow_up.filter(|d| today.days_since(*d) < 7) {
                format!(
                    "{} {}",
                    copy("Recheck from", "追踪日期"),
                    s().axis_date(date, true)
                )
            } else if let Some(rating) = rule
                .rating
                .filter(|r| matches!(r, Rating::Less | Rating::Inaccurate | Rating::Helpful))
            {
                match rating {
                    Rating::Helpful => copy("Helpful", "有帮助"),
                    Rating::Inaccurate => copy("Flagged inaccurate", "曾标为不准确"),
                    _ => copy("Less often", "减少提醒"),
                }
                .into()
            } else if rule.preferred {
                copy("Prioritized", "优先显示").into()
            } else {
                continue;
            };
            panel = panel.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(format!("{} · {status}", kind.title()))
                            .typo(Type::Subhead)
                            .text_color(color::body())
                            .flex_1(),
                    )
                    .child(action(copy("Reset", "重置").into(), move || {
                        feedback(kind, Feedback::Reset)
                    })),
            );
        }
        panel.child(disabled.then(|| {
            action(
                copy("Enable local insights", "开启本机洞察").into(),
                || show(settings::edit_insight_options(|s| s.disabled = false)),
            )
        }))
    })
}

pub(super) fn settings_menu() -> impl IntoElement {
    when(
        || !settings::insight_options().disabled,
        || {
            crate::ui::toolbar::more_menu(
                "insight-menu",
                vec![(
                    Icon::EyeOff,
                    copy("Disable local insights", "关闭本机洞察"),
                    "insight-disable",
                    std::rc::Rc::new(|| {
                        show(settings::edit_insight_options(|s| s.disabled = true))
                    }),
                )],
            )
        },
    )
}

pub(crate) fn page() -> NavPage {
    use crate::shell::components::parts::{status_bar, top_bar};
    use crate::ui::{
        space,
        surface::{form_scroll, viewport},
    };
    let title = || copy("Insights", "洞察").into();
    nsh_base::nav_page()
        .title(title)
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            viewport()
                .child(top_bar(
                    title,
                    nav::pop,
                    Some(settings_menu().into_element()),
                ))
                .child(
                    form_scroll().test_id("insights-scroll").flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pb_safe_area_plus(px(24.))
                            .child(super::super::learning::panel())
                            .child(studio_panel()),
                    ),
                )
                .child(crate::ui::toast::page_notice()),
        )
}
