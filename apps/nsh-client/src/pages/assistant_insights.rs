//! One ranked observation on Today; details and controls stay in context.
use super::*;
use crate::data::settings;
use work::insights::{Feedback, Finding, Kind, Target, watch};

fn feedback(kind: Kind, choice: Feedback) {
    show(settings::edit_insight_options(|o| {
        o.respond(kind, choice, clock::today())
    }));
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
    let head = row_button(toggle)
        .test_id(if home {
            "today-insight"
        } else {
            "review-insight"
        })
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
                    text(item.title.clone())
                        .typo(Type::Callout)
                        .tabular_nums()
                        .text_color(color::ink()),
                )
                .child(note(item.detail.clone())),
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
            let preferred = settings::insight_options()
                .rules
                .get(&kind)
                .is_some_and(|r| r.preferred);
            let action_label = match target {
                Target::Report(_) => copy("Explore report", "查看报告"),
                Target::Assets => copy("View assets", "查看资产"),
                Target::Account(_) => copy("View account", "查看账户"),
                Target::Days => copy("Done", "看完了"),
            };
            let target = target.clone();
            let count = rows.len();
            view()
                .gap_1()
                .child(note(basis.clone()))
                .children(rows.iter().enumerate().map(|(i, (day, value))| {
                    let day = *day;
                    let line = format!("{day} · {value}");
                    when(
                        move || i < limit.get(),
                        move || {
                            row_button(move || nav::open_records_day(day, nav::RecordsFocus::All))
                                .min_h(px(46.))
                                .px_0()
                                .child(
                                    text(line.clone())
                                        .typo(Type::Subhead)
                                        .text_color(color::body())
                                        .tabular_nums()
                                        .flex_1(),
                                )
                                .child(icon(Icon::ChevronRight, 14., color::muted()))
                        },
                    )
                }))
                .child(when(
                    move || limit.get() < count,
                    move || {
                        action(copy("More days", "更多日期").into(), move || {
                            limit.update(|n| *n += 7)
                        })
                    },
                ))
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .child(
                            Btn::tonal()
                                .size(Size::Small)
                                .disabled(assistant::busy)
                                .label(move || action_label.into())
                                .on_press(move || {
                                    expanded.set(None);
                                    open_source(&target, home)
                                })
                                .min_h(px(48.)),
                        )
                        .child(action(
                            if preferred {
                                copy("Unpin", "取消优先")
                            } else {
                                copy("Prioritize", "优先显示")
                            }
                            .into(),
                            move || {
                                feedback(kind, Feedback::Prefer);
                                expanded.set(None)
                            },
                        ))
                        .child(action(
                            copy("Pause 7 days", "暂停七天").into(),
                            move || feedback(kind, Feedback::Pause),
                        ))
                        .child(action(
                            copy("Hide this type", "关闭此类").into(),
                            move || feedback(kind, Feedback::Hide),
                        )),
                )
        }))
}

pub(crate) fn today_notice() -> impl IntoElement {
    let summary = watch();
    let expanded = signal(None::<Kind>);
    dynamic(move || {
        let options = settings::insight_options();
        let overview = summary.get();
        options
            .ranked(&overview.findings, clock::today(), true)
            .first()
            .map(|f| row(f, true, expanded))
    })
}

pub(super) fn studio_panel() -> impl IntoElement {
    let summary = watch();
    let opened = signal(false);
    let expanded = signal(None::<Kind>);
    dynamic(move || {
        let overview = summary.get();
        let today = clock::today();
        let options = settings::insight_options();
        let ranked = options.ranked(&overview.findings, today, false);
        let disabled = options.disabled;
        let label = if disabled {
            copy("Local insights off", "本机洞察已关闭").to_owned()
        } else if ranked.is_empty() {
            copy("My patterns and goals", "我的习惯与目标").into()
        } else {
            format!("{} · {}", copy("Local insights", "本机洞察"), ranked.len())
        };
        let mut panel = view().gap_2().child(
            row_button(move || opened.update(|v| *v = !*v))
                .test_id("insight-profile")
                .px_0()
                .min_h(px(48.))
                .child(
                    text(label)
                        .typo(Type::Headline)
                        .text_color(color::ink())
                        .flex_1(),
                )
                .child(icon(
                    if opened.get() {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    16.,
                    color::muted(),
                )),
        );
        if !opened.get() {
            return panel;
        }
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
                .children(overview.profile.iter().map(|line| {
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
            if !work::workspace().pause_memory {
                let prefs = assistant::active_preferences();
                if !prefs.is_empty() {
                    panel = panel
                        .child(heading(copy("Saved preferences", "已确认的偏好")))
                        .children(prefs.into_iter().map(note))
                        .child(action(
                            copy("Manage memories", "管理记忆").into(),
                            || nav::push(Route::SavedMemories),
                        ));
                }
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
                format!("{} {day}", copy("Paused through", "暂停至"))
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
