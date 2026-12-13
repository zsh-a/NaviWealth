//! Report presentation and live evidence disclosure.
use super::*;
mod explain;

pub(super) fn analysis(r: Report, historical: bool) -> impl IntoElement {
    let request = r.request.clone();
    let figure = r.now.figure(&request);
    let current = request.current;
    let previous = request.previous;
    let mut comparison = format!(
        "{} – {}   ·   {}",
        previous.from,
        previous.to,
        r.before.figure(&request)
    );
    if !request.group.health() && r.now.count > 0 && r.before.count > 0 {
        let delta = i128::from(r.now.value) - i128::from(r.before.value);
        comparison.push_str(&format!(
            "   ({}{})",
            if delta > 0 { "+" } else { "" },
            crate::i18n::money_format::format_wide(delta, request.currency)
        ));
    }
    let open = signal(false);
    let prior = signal(false);
    let key = signal(None::<String>);
    let limit = signal(10usize);
    let report = stored(r.clone());
    let health_scale = request.group.health();
    let magnitude = move |v: &Total| {
        if health_scale {
            v.value.unsigned_abs() / v.count.max(1) as u64
        } else {
            v.value.unsigned_abs()
        }
    };
    let scale = r
        .groups
        .iter()
        .map(|g| magnitude(&g.now))
        .max()
        .unwrap_or(0)
        .max(1);
    let sources = if request.group.health() && r.now.count == 1 {
        copy("day logged", "个记录日")
    } else if request.group.health() {
        copy("days logged", "个记录日")
    } else if r.now.count == 1 {
        copy("entry", "笔记录")
    } else {
        copy("entries", "笔记录")
    };
    let mut label = format!(
        "{} – {} · {} {}",
        current.from, current.to, r.now.count, sources
    );
    if let Some(summary) = request.spending.summary() {
        label.push_str(&format!(" · {summary}"));
    }
    let large = signal(false);
    let alternate = if request.group == Dimension::Paired {
        Dimension::Sleep
    } else if request.group.health() {
        Dimension::Paired
    } else if request.group == Dimension::Merchant {
        Dimension::Category
    } else {
        Dimension::Merchant
    };
    let next = Request {
        group: alternate,
        ..request.clone()
    };
    let health = request.group.health();
    let missing = r.now.count == 0 && r.before.count == 0;
    let omit = request.clone();
    let detail = (!missing).then(|| explain::button(report, health));
    // The latest seven calendar slots retain gaps. Use the same evidence key
    // as the table; only the drawing scales, never the accounting totals.
    let daily = matches!(
        request.group,
        Dimension::Day
            | Dimension::Nutrition
            | Dimension::Weight
            | Dimension::Sleep
            | Dimension::Protein
            | Dimension::Steps
    );
    let trend = (daily
        && current.to > current.from
        && r.groups
            .iter()
            .any(|g| g.name >= current.to.plus_days(-6).to_string()))
    .then(|| {
        let days = current.to.days_since(current.from).min(6);
        let selected = signal(None::<String>);
        let negative = r.groups.iter().any(|g| g.now.value < 0);
        view()
            .gap_1()
            .child(
                text(move || {
                    selected
                        .get()
                        .filter(|_| open.get() && key.with(Option::is_some))
                        .unwrap_or_else(|| {
                            format!("{} – {}", current.to.plus_days(-days), current.to)
                        })
                })
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(color::accent_ink()),
            )
            .child(
                view()
                    .flex_row()
                    .gap_1()
                    .children((0..=days).rev().map(|offset| {
                        let day = current.to.plus_days(-offset).to_string();
                        let total = r.groups.iter().find(|g| g.name == day).map(|g| &g.now);
                        let below = total.is_some_and(|v| v.value < 0);
                        let height = total
                            .map_or(0., |v| (magnitude(v) as f32 / scale as f32 * 72.).max(2.));
                        let label = total.map_or_else(
                            || format!("{} · {}", day, copy("No data", "无记录")),
                            |v| format!("{} · {}", day, v.figure(&request)),
                        );
                        let name = day.clone();
                        let caption = day.rsplit('-').next().unwrap_or_default().to_owned();
                        let a11y = label.clone();
                        nsh_base::button()
                            .flex_1()
                            .min_w(px(0.))
                            .gap_1()
                            .items_center()
                            .accessibility_label(move || Some(a11y.clone().into()))
                            .disabled(total.is_none())
                            .on_press(move || {
                                haptic(nsh_core::Haptic::Selection);
                                selected.set(Some(label.clone()));
                                key.set(Some(name.clone()));
                                prior.set(false);
                                limit.set(10);
                                open.set(true);
                            })
                            .active(|s| s.opacity(0.6))
                            .child(
                                view().h(px(76.)).justify_end().child(
                                    view()
                                        .w(px(16.))
                                        .h(px(if below { 0. } else { height }))
                                        .rounded(px(5.))
                                        .bg(move || {
                                            if key.with(|v| v.as_ref() == Some(&day)) {
                                                color::accent()
                                            } else {
                                                color::accent().opacity(0.55)
                                            }
                                        }),
                                ),
                            )
                            .child(view().h(px(1.)).w_full().bg(color::surface_2()))
                            .child(negative.then(|| {
                                view().h(px(76.)).child(
                                    view()
                                        .w(px(16.))
                                        .rounded(px(5.))
                                        .h(px(if below { height } else { 0. }))
                                        .bg(color::caution()),
                                )
                            }))
                            .child(text(caption).typo(Type::Caption).text_color(
                                if total.is_some() {
                                    color::ink()
                                } else {
                                    color::muted()
                                },
                            ))
                    })),
            )
    });
    let charted = trend.is_some();
    let bar_rows = view()
        .gap_1()
        .children(r.groups.into_iter().enumerate().map(move |(i, g)| {
            let mut line = g.now.figure(&request);
            if matches!(request.group, Dimension::Repeat | Dimension::Paired) {
                line = format!(
                    "{} {}  ·  {line}",
                    g.now.count,
                    if health {
                        copy("days", "天")
                    } else {
                        copy("visits", "笔")
                    }
                );
            }
            let name = if g.name.is_empty() {
                copy("Unspecified", "未填写").to_owned()
            } else {
                g.name.clone()
            };
            let amount = magnitude(&g.now) as f32 / scale as f32;
            let percent = relative(amount);
            let name_key = g.name.clone();
            let day_group = daily;
            let before = (!day_group && g.before.count > 0).then(|| {
                let mut label =
                    format!("{} {}", copy("Previous", "上期"), g.before.figure(&request));
                if !health && g.now.count > 0 {
                    let delta = i128::from(g.now.value) - i128::from(g.before.value);
                    label.push_str(&format!(
                        "  ·  {}{}",
                        if delta > 0 { "+" } else { "" },
                        crate::i18n::money_format::format_wide(delta, request.currency)
                    ));
                }
                label
            });
            when(
                move || (!charted && i < 4) || large.get(),
                move || {
                    row_button({
                        let name_key = name_key.clone();
                        move || {
                            key.set(Some(name_key.clone()));
                            open.set(true);
                            prior.set(g.now.count == 0);
                            limit.set(10);
                        }
                    })
                    .px_0()
                    .py_1()
                    .min_h(px(48.))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.))
                            .gap_1()
                            .child(
                                view()
                                    .flex_row()
                                    .gap_2()
                                    .items_center()
                                    .justify_between()
                                    .style_when(
                                        || window().width.0 / font_scale() < 350.,
                                        |s| s.flex_col().items_start(),
                                    )
                                    .child(
                                        text(name.clone())
                                            .typo(Type::Body)
                                            .text_color(color::ink())
                                            .flex_shrink(1.)
                                            .min_w(px(0.)),
                                    )
                                    .child(
                                        text(line.clone())
                                            .typo(Type::Amount)
                                            .tabular_nums()
                                            .text_color(color::ink()),
                                    ),
                            )
                            .child(before.clone().map(note))
                            .child((g.now.count > 0).then(|| {
                                view()
                                    .h(px(4.))
                                    .bg(color::surface_2())
                                    .rounded(px(2.))
                                    .child(
                                        view()
                                            .h_full()
                                            .w(percent)
                                            .min_w(px(2.))
                                            .rounded(px(2.))
                                            .bg(color::accent()),
                                    )
                            })),
                    )
                },
            )
        }));
    let info = match omit.group {
        Dimension::Repeat => copy(
            "Total includes all matches. Only merchants with multiple entries are listed.",
            "总额包含全部匹配记录，仅列出任一期有多笔记录的商家。",
        ),
        Dimension::Paired => copy(
            "Only days with both observations. Grouped by sleep duration, not causality.",
            "只比较同时有饮食与睡眠记录的日期，分组差异不代表因果。",
        ),
        Dimension::Nutrition
        | Dimension::Sleep
        | Dimension::Weight
        | Dimension::Steps
        | Dimension::Protein => copy(
            "Unlogged days are excluded from the average.",
            "仅按有记录的天数计算日均值。",
        ),
        _ => copy(
            "Refunds reduce spending. Missing records are not zero.",
            "退款抵减支出，未记录不代表零支出。",
        ),
    };
    view()
        .gap_2()
        .test_id("assistant-report")
        .child(note(label))
        .child(
            row_button(move || {
                key.set(None);
                open.update(|v| *v = !*v);
            })
            .min_h(px(48.))
            .px_0()
            .child(
                text(figure)
                    .typo(Type::Lead)
                    .tabular_nums()
                    .text_color(color::ink())
                    .flex_1()
                    .min_w(px(0.))
                    .shrink_to_fit(0.75),
            )
            .child(crate::ui::surface::disclosure_chevron(open)),
        )
        .child(note(format!("{}  {comparison}", copy("Previous", "上期"))))
        .child(note(
            if missing {
                copy(
                    "No matching records in either period. Try a wider range.",
                    "两个期间都没有匹配的记录，请扩大范围。",
                )
            } else {
                info
            }
            .into(),
        ))
        .child(trend)
        .child(detail)
        .child(bar_rows)
        .child((charted || r.group_count > 4).then(|| {
            Btn::ghost()
                .size(Size::Small)
                .label(move || {
                    if large.get() {
                        copy("Show less", "收起")
                    } else if charted {
                        copy("Daily figures", "每日数据")
                    } else {
                        copy("Show more", "展开更多")
                    }
                    .into()
                })
                .on_press(move || large.update(|v| *v = !*v))
                .min_h(px(48.))
        }))
        .child((r.group_count > 20).then(|| {
            note(format!(
                "{} 20 / {}",
                copy("Shown", "已展示"),
                r.group_count
            ))
        }))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .child(action(
                    copy("Source records", "原始记录").into(),
                    move || {
                        key.set(None);
                        open.update(|v| *v = !*v);
                    },
                ))
                .child((!historical && !missing).then(|| {
                    when(assistant::ready, move || {
                        action(
                            copy("Ask about this", "追问这份报告").into(),
                            move || report.with(|r| show(work::follow_up(&r.request))),
                        )
                    })
                }))
                .child(action(alternate.title(), move || {
                    show(work::local_report(next.clone()))
                }))
                .child(
                    (!health
                        && (omit.spending.omit_largest || r.now.count > 1 || r.before.count > 1))
                        .then(|| {
                            action(
                                if omit.spending.omit_largest {
                                    copy("Include largest", "计入最大一笔")
                                } else {
                                    copy("Omit largest", "排除最大一笔")
                                }
                                .into(),
                                move || {
                                    show(work::local_report(Request {
                                        spending: work::Spending {
                                            omit_largest: !omit.spending.omit_largest,
                                            ..omit.spending.clone()
                                        },
                                        ..omit.clone()
                                    }))
                                },
                            )
                        }),
                ),
        )
        .child(when(
            move || open.get(),
            move || {
                view()
                    .gap_1()
                    .child(hairline(0.))
                    .child(
                        view()
                            .flex_row()
                            .child(action(copy("Current", "本期").into(), move || {
                                prior.set(false);
                                limit.set(10);
                            }))
                            .child(action(copy("Previous", "上期").into(), move || {
                                prior.set(true);
                                limit.set(10);
                            })),
                    )
                    .child(dynamic(move || {
                        report.with(|r| {
                            let req = &r.request;
                            let Some([current, previous]) = r.verified_rows() else {
                                return explain::stale(req.clone(), move || open.set(false))
                                    .into_element();
                            };
                            let span = if prior.get() {
                                req.previous
                            } else {
                                req.current
                            };
                            let selected = key.get();
                            let rows = (if prior.get() { previous } else { current })
                                .into_iter()
                                .filter(|row| selected.as_ref().is_none_or(|k| k == &row.key))
                                .collect::<Vec<_>>();
                            let count = rows.len();
                            view()
                                .gap_1()
                                .child(heading(if prior.get() {
                                    copy("Previous period", "上期明细")
                                } else {
                                    copy("Current period", "本期明细")
                                }))
                                .child(selected.filter(|s| !s.is_empty()).map(note))
                                .child(note(format!("{} – {} · {count}", span.from, span.to)))
                                .children(rows.into_iter().take(limit.get()).map(|row| {
                                    let amount = Total {
                                        count: 1,
                                        value: row.value,
                                    }
                                    .figure(req);
                                    let label = if health {
                                        format!("{} · {amount}", row.day)
                                    } else {
                                        format!("{} · {} · {amount}", row.day, row.label)
                                    };
                                    row_button(move || {
                                        if let Some(id) = &row.id {
                                            crate::features::finance::ui::transactions::open_record(
                                                id.clone(),
                                            )
                                        } else {
                                            nav::open_records_day(row.day, nav::RecordsFocus::All)
                                        }
                                    })
                                    .px_0()
                                    .child(
                                        text(label)
                                            .typo(Type::Body)
                                            .text_color(color::ink())
                                            .min_w(px(0.))
                                            .flex_1(),
                                    )
                                    .child(icon(
                                        Icon::ChevronRight,
                                        16.,
                                        color::muted(),
                                    ))
                                }))
                                .child((limit.get() < count).then(|| {
                                    action(copy("Show more", "加载更多").into(), move || {
                                        limit.update(|n| *n += 10)
                                    })
                                }))
                                .into_element()
                        })
                    }))
            },
        ))
}
