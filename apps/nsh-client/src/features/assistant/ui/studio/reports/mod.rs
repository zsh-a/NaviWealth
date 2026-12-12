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
            let day_group = matches!(
                request.group,
                Dimension::Day
                    | Dimension::Nutrition
                    | Dimension::Sleep
                    | Dimension::Weight
                    | Dimension::Steps
                    | Dimension::Protein
            );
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
                move || i < 4 || large.get(),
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
        .child(detail)
        .child(bar_rows)
        .child((r.group_count > 4).then(|| {
            Btn::ghost()
                .size(Size::Small)
                .label(move || {
                    if large.get() {
                        copy("Show less", "收起")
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
