//! Report presentation and live evidence disclosure.
use super::*;
mod explain;

pub(super) fn analysis(r: Report, historical: bool) -> impl IntoElement {
    render(r, historical, None)
}

pub(super) fn reading(r: Report, style: work::views::Style) -> impl IntoElement {
    render(r, false, Some(style))
}

fn render(r: Report, historical: bool, style: Option<work::views::Style>) -> impl IntoElement {
    use work::{Block, views::Style};
    let compact = style.is_some();
    let blocks = if let Some(style) = style {
        match style {
            Style::Metric => vec![],
            Style::Comparison => vec![Block::Comparison],
            Style::Breakdown | Style::Ranking => vec![Block::Groups],
            Style::Trend => vec![Block::Trend],
        }
    } else if r.blocks.is_empty() {
        vec![
            Block::Comparison,
            Block::Nutrients,
            Block::Trend,
            Block::Groups,
        ]
    } else {
        r.blocks.clone()
    };
    let explanation = blocks
        .iter()
        .any(|b| matches!(b, Block::Drivers | Block::Scenario))
        .then(|| r.explanation())
        .flatten();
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
    let period = if compact && current.from == current.to {
        current.to.to_string()
    } else {
        format!("{} – {}", current.from, current.to)
    };
    let mut label = format!("{period} · {} {sources}", r.now.count);
    if let Some(summary) = request.spending.summary() {
        label.push_str(&format!(" · {summary}"));
    }
    if compact
        && matches!(
            request.group,
            Dimension::Nutrition | Dimension::Protein | Dimension::Paired
        )
    {
        label.push_str(copy(" · includes partial days", " · 含部分记录日"));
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
    let detail = (!compact && !missing).then(|| explain::button(report, health));
    // The latest seven calendar slots retain gaps. Use the same evidence key
    // as the table; only the drawing scales, never the accounting totals.
    let mut trend = (blocks.contains(&Block::Trend)
        && request.group.daily()
        && current.to > current.from
        && r.groups
            .iter()
            .any(|g| g.key >= current.to.plus_days(-6).to_string()))
    .then(|| {
        let days = current.to.days_since(current.from).min(6);
        let selected = signal(None::<String>);
        let weight = request.group == Dimension::Weight;
        let negative = r.groups.iter().any(|g| g.now.value < 0);
        let range = (!compact || current.to.days_since(current.from) > 6)
            .then(|| format!("{} – {}", current.to.plus_days(-days), current.to));
        view()
            .gap_1()
            .child(dynamic(move || {
                selected
                    .get()
                    .filter(|_| open.get() && key.with(Option::is_some))
                    .or_else(|| range.clone())
                    .map(|label| {
                        text(label)
                            .typo(Type::Subhead)
                            .tabular_nums()
                            .text_color(color::accent_ink())
                    })
            }))
            .child(
                view()
                    .flex_row()
                    .gap_1()
                    .child(weight.then(|| {
                        view()
                            .absolute()
                            .top(px(0.))
                            .left(px(0.))
                            .right(px(0.))
                            .pointer_events(PointerEvents::None)
                            .child(weight_line(&r, days))
                    }))
                    .children((0..=days).rev().map(|offset| {
                        let day = current.to.plus_days(-offset).to_string();
                        let total = r.groups.iter().find(|g| g.key == day).map(|g| &g.now);
                        let below = total.is_some_and(|v| v.value < 0);
                        let height = total
                            .map_or(0., |v| (magnitude(v) as f32 / scale as f32 * 72.).max(2.));
                        let label = total.map_or_else(
                            || format!("{} · {}", day, copy("No data", "无记录")),
                            |v| format!("{} · {}", day, v.figure(&request)),
                        );
                        let name = day.clone();
                        let selected_day = day.clone();
                        let caption = day.rsplit('-').next().unwrap_or_default().to_owned();
                        let a11y = label.clone();
                        nsh_base::button()
                            .flex_1()
                            .min_w(px(0.))
                            .gap_1()
                            .items_center()
                            .accessibility_label(move || Some(a11y.clone().into()))
                            .disabled(total.is_none())
                            .rounded(px(10.))
                            .style_when(
                                move || {
                                    key.with(|v| v.as_ref() == Some(&selected_day)) && open.get()
                                },
                                |s| s.bg(color::accent().opacity(0.10)),
                            )
                            .on_press(move || {
                                if key.get_untracked().as_ref() != Some(&name) {
                                    crate::ui::haptics::selection();
                                }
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
                                        .h(px(if below || weight { 0. } else { height }))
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
    let ranked = style == Some(Style::Ranking);
    let mut groups = r.groups;
    if ranked {
        groups.retain(|g| g.now.count > 0);
        groups.sort_by_key(|g| std::cmp::Reverse(g.now.value));
    }
    let bar_rows = view()
        .gap_1()
        .children(groups.into_iter().enumerate().map(move |(i, g)| {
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
            let mut name = request.group.group_label(&g.key);
            if ranked {
                name = format!("{}. {name}", i + 1);
            }
            let amount = magnitude(&g.now) as f32 / scale as f32;
            let percent = relative(amount);
            let name_key = g.key.clone();
            let day_group = request.group.daily();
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
                                            .flex_shrink_1()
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
        Dimension::Nutrition | Dimension::Protein => copy(
            "Logged-day average includes partial logs. See Review for meal coverage.",
            "记录日均值含部分记录日。可在回顾中查看三餐覆盖情况。",
        ),
        Dimension::Sleep | Dimension::Weight | Dimension::Steps => copy(
            "Unlogged days are excluded from the average.",
            "仅按有记录的天数计算日均值。",
        ),
        _ => copy(
            "Refunds reduce spending. Missing records are not zero.",
            "退款抵减支出，未记录不代表零支出。",
        ),
    };
    let mut group_view = Some(
        view()
            .gap_2()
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
            })),
    );
    let ordered = blocks
        .into_iter()
        .filter_map(|block| match block {
            Block::Comparison => {
                Some(note(format!("{}  {comparison}", copy("Previous", "上期"))).into_element())
            }
            Block::Nutrients => r
                .nutrition
                .clone()
                .map(|n| nutrition(n, &r.now).into_element()),
            Block::Trend => trend.take().map(IntoElement::into_element),
            Block::Groups => group_view.take().map(IntoElement::into_element),
            Block::Drivers | Block::Scenario => {
                let key = if block == Block::Drivers {
                    "drivers"
                } else {
                    "scenario"
                };
                explanation
                    .as_ref()?
                    .highlight(&r.request, key)
                    .map(|line| {
                        text(line)
                            .typo(Type::Body)
                            .tabular_nums()
                            .text_color(color::ink())
                            .into_element()
                    })
            }
        })
        .collect::<Vec<_>>();
    let title = r.request.reading_title();
    view()
        .gap_2()
        .test_id(if compact {
            "view-reading"
        } else {
            "assistant-report"
        })
        .child((!compact).then(|| note(label.clone())))
        .child(
            row_button(move || {
                key.set(None);
                open.update(|v| *v = !*v);
            })
            .min_h(px(48.))
            .px_0()
            .child(compact.then(|| {
                text(title)
                    .typo(Type::Body)
                    .text_color(color::ink())
                    .flex_1()
                    .min_w(px(0.))
            }))
            .child(
                text(figure)
                    .typo(if compact { Type::Headline } else { Type::Lead })
                    .style_when(move || compact, |s| s.text_right())
                    .tabular_nums()
                    .text_color(color::ink())
                    .flex_1()
                    .min_w(px(0.))
                    .shrink_to_fit(0.75),
            )
            .child(crate::ui::surface::disclosure_chevron(open)),
        )
        .child(compact.then(|| note(label)))
        .child((!compact || missing).then(|| {
            note(
                if missing {
                    copy(
                        "No matching records in either period. Try a wider range.",
                        "两个期间都没有匹配的记录，请扩大范围。",
                    )
                } else {
                    info
                }
                .into(),
            )
        }))
        .children(ordered)
        .child(detail)
        .child((!compact).then(|| {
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
                )
        }))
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
                                .child(selected.map(|key| note(req.group.group_label(&key))))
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
                                            nav::open_records_day(row.day, nav::RecordFocus::All)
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

fn progress_bar(ratio: f32, tint: AdaptiveColor) -> View {
    view()
        .h(px(5.))
        .rounded_full()
        .bg(color::surface_2())
        .child(
            view()
                .h_full()
                .w(relative(ratio.clamp(0., 1.)))
                .rounded_full()
                .bg(tint),
        )
}

fn metric(label: &'static str, figure: String) -> View {
    view()
        .gap_1()
        .min_w(px(0.))
        .flex_1()
        .child(text(label).typo(Type::Caption).text_color(color::muted()))
        .child(
            text(figure)
                .typo(Type::Amount)
                .tabular_nums()
                .text_color(color::ink())
                .shrink_to_fit(0.7),
        )
}

pub(super) fn portfolio(p: work::Portfolio) -> View {
    use crate::i18n::money_format::{format, format_wide};
    let money = |v| format(v, p.currency);
    let detail = signal(false);
    let mut card = view()
        .gap_3()
        .test_id("assistant-portfolio")
        .child(note(format!(
            "{} – {} · {}",
            p.span.from, p.span.to, p.currency
        )));
    if let Some(net) = p.net {
        card = card
            .child(
                text(money(net))
                    .typo(Type::Lead)
                    .tabular_nums()
                    .text_color(color::ink())
                    .shrink_to_fit(0.75),
            )
            .child(
                view()
                    .flex_row()
                    .gap_3()
                    .child(metric(
                        copy("Change", "期间变化"),
                        p.opening
                            .map(|start| {
                                format_wide(i128::from(net) - i128::from(start), p.currency)
                            })
                            .unwrap_or_else(|| "—".into()),
                    ))
                    .child(metric(
                        copy("Debt", "负债"),
                        p.debt.map(money).unwrap_or_else(|| "—".into()),
                    )),
            );
        if !p.allocation.is_empty() {
            card = card.child(crate::ui::surface::reveal(
                detail,
                view()
                    .gap_3()
                    .children(p.allocation.into_iter().map(|(label, amount, share)| {
                        view()
                            .gap_2()
                            .child(
                                view()
                                    .flex_row()
                                    .gap_2()
                                    .child(
                                        text(label)
                                            .typo(Type::Subhead)
                                            .text_color(color::ink())
                                            .flex_1(),
                                    )
                                    .child(
                                        text(format!(
                                            "{}  ·  {}.{}%",
                                            money(amount),
                                            share / 10,
                                            share % 10
                                        ))
                                        .typo(Type::Subhead)
                                        .tabular_nums()
                                        .text_color(color::ink()),
                                    ),
                            )
                            .child(progress_bar(f32::from(share) / 1000., color::accent()))
                    })),
                crate::ui::surface::disclosure(detail, || {
                    copy("Positive asset allocation", "正资产配置").into()
                }),
            ));
        }
        let mut basis = copy("Prices and FX at close", "按期末价格与汇率估值").to_owned();
        if p.at_cost > 0 {
            basis.push_str(&format!(
                " · {} {}",
                p.at_cost,
                copy("holdings at cost", "项持仓按成本计")
            ));
        }
        card = card.child(note(basis));
    } else if !p.missing.is_empty() {
        card = card.child(note(format!(
            "{} · {}",
            copy("Missing FX rates", "缺少汇率"),
            p.missing
                .iter()
                .map(|v| v.code())
                .collect::<Vec<_>>()
                .join(" / ")
        )));
    } else {
        card = card.child(note(
            copy("No records at this close", "期末尚无记录").into(),
        ));
    }
    if let Some((limit, spent)) = p.budget.filter(|(limit, _)| *limit > 0) {
        let remaining = i128::from(limit) - i128::from(spent);
        card = card
            .child(hairline(0.))
            .child(
                view()
                    .flex_row()
                    .gap_3()
                    .child(metric(copy("Monthly budget", "本月预算"), money(limit)))
                    .child(metric(
                        if remaining < 0 {
                            copy("Over budget", "已超支")
                        } else {
                            copy("Remaining", "剩余预算")
                        },
                        format_wide(remaining.abs(), Currency::CNY),
                    )),
            )
            .child(progress_bar(
                spent as f32 / limit as f32,
                if remaining < 0 {
                    color::caution()
                } else {
                    color::accent()
                },
            ))
            .child(note(format!(
                "{} {}",
                copy("Net spending this month", "本月净支出"),
                money(spent)
            )));
    }
    card
}

fn nutrition(n: work::Nutrition, total: &Total) -> View {
    let mut content = view().gap_2().py_2().child(
        view()
            .flex_row()
            .gap_2()
            .child(metric(
                copy("Protein", "蛋白质"),
                format!("{} g", n.protein),
            ))
            .child(metric(copy("Carbs", "碳水"), format!("{} g", n.carbs)))
            .child(metric(copy("Fat", "脂肪"), format!("{} g", n.fat))),
    );
    if let Some(goal) = n.goal.filter(|v| *v > 0)
        && total.count > 0
    {
        content = content
            .child(progress_bar(
                total.value as f32 / total.count as f32 / goal as f32,
                color::accent(),
            ))
            .child(note(format!(
                "{} · {goal} kcal",
                copy("Current daily goal", "当前每日目标")
            )));
    }
    content
}

// Render only consecutive observations as connected. A missing day is
// neither a zero measurement nor a line interpolating over the gap.
fn weight_line(r: &Report, days: i32) -> impl IntoElement {
    use nsh_core::element::ImageSrc;
    let values = (0..=days)
        .rev()
        .map(|i| {
            let key = r.request.current.to.plus_days(-i).to_string();
            r.groups
                .iter()
                .find(|g| g.key == key)
                .map(|g| g.now.value as f64 / g.now.count.max(1) as f64)
        })
        .collect::<Vec<_>>();
    let min = values
        .iter()
        .flatten()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let max = values
        .iter()
        .flatten()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);
    let mut markup = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="350" height="76" viewBox="0 0 350 76" preserveAspectRatio="none">"#,
    );
    let mut previous = None;
    for (i, value) in values.iter().enumerate() {
        let Some(v) = value else {
            previous = None;
            continue;
        };
        let x = (i as f64 + 0.5) * 350. / values.len() as f64;
        let y = 38. - (v - (min + max) / 2.) * 52. / (max - min).max(5.);
        if let Some((a, b)) = previous {
            markup.push_str(&format!(r#"<path d="M{a:.2} {b:.2}L{x:.2} {y:.2}" stroke="currentColor" stroke-width="2.5" fill="none"/>"#));
        }
        markup.push_str(&format!(
            r#"<circle cx="{x:.2}" cy="{y:.2}" r="4.5" fill="currentColor"/>"#
        ));
        previous = Some((x, y));
    }
    markup.push_str("</svg>");
    svg(ImageSrc::svg_markup(&markup))
        .w_full()
        .h(px(76.))
        .text_color(color::accent_ink())
        .accessibility_elements_hidden(true)
}
