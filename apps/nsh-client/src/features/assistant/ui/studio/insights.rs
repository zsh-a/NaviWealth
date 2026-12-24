//! One ranked observation on Today; details and controls stay in context.
use super::*;
use crate::features::settings::preferences as settings;
use work::insights::{Feedback, Finding, Kind, Rating, Target, watch};

fn feedback(kind: Kind, choice: Feedback) {
    show(settings::edit_insight_options(|o| {
        o.respond(kind, choice, clock::today())
    }));
}

fn response_controls(
    kind: Kind,
    expanded: Signal<Option<Kind>>,
    opened: Signal<bool>,
) -> impl IntoElement {
    when(
        move || opened.get(),
        move || {
            let respond = move |choice| {
                expanded.set(None);
                feedback(kind, choice);
            };
            let preferred = settings::insight_options()
                .rules
                .get(&kind)
                .is_some_and(|r| r.preferred);
            view()
                .gap_1()
                .child(hairline(0.))
                .child(
                    view().flex_row().flex_wrap().children(
                        [
                            (copy("Helpful", "有帮助"), Feedback::Rate(Rating::Helpful)),
                            (copy("Less often", "少提醒"), Feedback::Rate(Rating::Less)),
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
                            (copy("Recheck in 7 days", "七天后再看"), Feedback::FollowUp),
                        ]
                        .into_iter()
                        .map(move |(title, choice)| action(title.into(), move || respond(choice))),
                    ),
                )
                .child(hairline(0.))
                .child(
                    view().flex_row().flex_wrap().children(
                        [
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
                        .map(move |(title, choice)| action(title.into(), move || respond(choice))),
                    ),
                )
        },
    )
}

fn dismiss_today() {
    show(settings::edit_insight_options(|o| {
        o.dismissed = Some(clock::today())
    }));
}

fn open_source(target: &Target, home: bool) {
    match target {
        Target::Report(r) => {
            if let Err(e) = work::local_report(r.clone()) {
                show_toast(e, None);
                return;
            }
            if home {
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

fn row(item: &Finding, home: bool, expanded: Signal<Option<Kind>>) -> impl IntoElement + use<> {
    let kind = item.kind;
    let active = move || expanded.get() == Some(kind);
    let toggle = move || expanded.update(|s| *s = if *s == Some(kind) { None } else { Some(kind) });
    let follow_up = settings::insight_options()
        .rules
        .get(&kind)
        .is_some_and(|r| r.due(clock::today()));
    let head = row_button(toggle)
        .test_id(if home {
            "today-insight"
        } else {
            "review-insight"
        })
        .expanded(move || Some(active()))
        .flex_1()
        .min_w(px(0.))
        .px_0()
        .min_h(px(56.))
        .gap_2()
        .child(icon(Icon::Chart, 18., color::accent_ink()))
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .gap_1()
                .child(
                    text(if follow_up {
                        format!("{} · {}", copy("Follow-up", "追踪"), item.title)
                    } else {
                        item.title.clone()
                    })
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
        }));
    let detail = item.detail.clone();
    let basis = item.basis.clone();
    let target = item.target.clone();
    let rows = item.evidence.clone();
    view()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .child(head)
                .child(home.then(|| {
                    IconBtn::new(Icon::Close, || {
                        copy("Hide for today", "今天不再显示").into()
                    })
                    .on_press(dismiss_today)
                })),
        )
        .child(when(active, move || {
            let limit = signal(4usize);
            let feedback_open = signal(false);
            let action_label = match target {
                Target::Report(_) => copy("Explore report", "查看报告"),
                Target::Assets => copy("View assets", "查看资产"),
                Target::Account(_) => copy("View account", "查看账户"),
                Target::Days => copy("Done", "看完了"),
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
                            let line = format!("{day} · {value}");
                            when(
                                move || i < limit.get(),
                                move || {
                                    row_button(move || {
                                        nav::open_records_day(day, nav::RecordsFocus::All)
                                    })
                                    .min_h(px(46.))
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
                                open_source(&target, home)
                            }),
                        )
                        .child(
                            Btn::quiet()
                                .label(|| copy("Feedback", "反馈").into())
                                .on_press(move || feedback_open.update(|v| *v = !*v))
                                .expanded(move || Some(feedback_open.get())),
                        ),
                )
                .child(response_controls(kind, expanded, feedback_open))
        }))
}

pub(crate) fn today_insight(
    limit: Memo<usize>,
    count: impl Fn(usize) + 'static,
) -> impl IntoElement {
    let summary = watch();
    let expanded = signal(None::<Kind>);
    let first = computed(move || {
        settings::insight_options()
            .ranked(&summary.get().findings, clock::today(), true)
            .first()
            .map(|f| (*f).clone())
    });
    effect(move || count(usize::from(first.with(Option::is_some))));
    dynamic(move || {
        first
            .get()
            .filter(|_| limit.get() > 0)
            .map(|f| row(&f, true, expanded))
    })
}

pub(super) fn studio_panel() -> impl IntoElement {
    let summary = watch();
    let expanded = signal(None::<Kind>);
    dynamic(move || {
        let overview = summary.get();
        let today = clock::today();
        let options = settings::insight_options();
        let ranked = options.ranked(&overview.findings, today, false);
        let disabled = options.disabled;
        let mut panel = view()
            .gap_3()
            .test_id("insight-profile")
            .child(disabled.then(|| heading(copy("Local insights off", "本机洞察已关闭"))));
        if !disabled {
            let description = copy(
                "Health: averages on logged days in the 28 days before the latest full week. Unlogged days are excluded.",
                "健康基线取最近 7 个完整日之前的 28 天，仅按有记录的日期计算。",
            );
            panel = panel
                .children(ranked.into_iter().map(|f| row(f, false, expanded)))
                .child(hairline(0.))
                .child(heading(copy("Personal baseline", "个人基线")))
                .child(note(description.into()))
                .children(overview.profile.iter().map(|(_, line)| {
                    text(line.clone())
                        .typo(Type::Subhead)
                        .text_color(color::body())
                        .tabular_nums()
                }))
                .child(overview.profile.is_empty().then(|| {
                    note(
                        copy(
                            "More recorded days are needed.",
                            "记录天数不足，暂不作比较。",
                        )
                        .into(),
                    )
                }));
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
                format!("{} {day}", copy("Paused through", "暂停至"))
            } else if let Some(date) = rule.follow_up.filter(|d| today.days_since(*d) < 7) {
                format!("{} {date}", copy("Recheck from", "追踪日期"))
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
        panel.child(action(
            if disabled {
                copy("Enable local insights", "开启本机洞察")
            } else {
                copy("Disable local insights", "关闭本机洞察")
            }
            .into(),
            move || show(settings::edit_insight_options(|s| s.disabled = !disabled)),
        ))
    })
}
