//! Compact spending review and the exact editable rows behind it.
use crate::{
    data::{clock, finance},
    domain::meal::Day,
    i18n::{
        catalog::{copy, is_zh},
        s,
    },
    nav::{self, Route},
    pages::rows::PRESS_BLEED,
    ui::{
        Btn, Icon, Type, Typo, chip, color,
        figures::counted,
        icon, radius, space,
        surface::{disclosure_chevron, hairline, row_button, section},
    },
};
use navi_finance::{account::Account, currency::Currency, review};
use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

/// Currencies present in accounts (always including CNY), as chips beside the card title.
fn currency_chips(selected: Signal<Currency>, available: Vec<Currency>) -> impl IntoElement {
    nsh_base::toggle_group()
        .flex_row()
        .gap_2()
        .children(available.into_iter().map(move |c| {
            chip(
                move || c.code().into(),
                move || selected.get() == c,
                move || selected.set(c),
            )
        }))
}

/// Optional monthly total budget progress bar (CNY only), with an elapsed-day pacing tick.
fn monthly_budget_bar(
    spent: i64,
    budget: i64,
    from: Day,
    full_end: jiff::civil::Date,
    today: jiff::civil::Date,
) -> impl IntoElement {
    let ratio = if budget > 0 {
        (spent as f64 / budget as f64).max(0.0)
    } else {
        0.0
    };
    let fill_frac = ratio.min(1.0) as f32;
    let over = spent > budget;
    let fill_color = if over { color::CAUTION } else { color::ACCENT };
    let status_text = if over {
        let diff = crate::ui::currency::format(spent - budget, Currency::CNY);
        if is_zh() {
            format!("月预算已超 {diff}")
        } else {
            format!("Over budget by {diff}")
        }
    } else {
        let left = crate::ui::currency::format(budget - spent, Currency::CNY);
        let pct = (ratio * 100.0).round() as i64;
        if is_zh() {
            format!("月预算 {pct}% · 剩余 {left}")
        } else {
            format!("{pct}% of budget · {left} left")
        }
    };
    let budget_cap = crate::ui::currency::format(budget, Currency::CNY);
    let pace = (today >= from.0 && today <= full_end).then(|| {
        let total_days = from
            .0
            .until(full_end)
            .map(|s| s.get_days() + 1)
            .unwrap_or(30)
            .max(1);
        let elapsed = from
            .0
            .until(today)
            .map(|s| s.get_days() + 1)
            .unwrap_or(1)
            .clamp(1, total_days);
        let frac = (elapsed as f32 / total_days as f32).clamp(0.02, 0.98);
        let label = if is_zh() {
            format!("第 {elapsed}/{total_days} 天")
        } else {
            format!("Day {elapsed}/{total_days}")
        };
        (frac, label)
    });
    let cap_line = match &pace {
        Some((_, day_label)) => format!("{day_label} · {budget_cap}"),
        None => budget_cap,
    };
    view()
        .pt_2()
        .gap(px(6.0))
        .child(
            view()
                .flex_row()
                .items_baseline()
                .justify_between()
                .gap_2()
                .child(
                    text(status_text)
                        .typo(Type::Caption)
                        .tabular_nums()
                        .text_color(if over { color::CAUTION } else { color::MUTED }),
                )
                .child(
                    text(cap_line)
                        .typo(Type::Caption)
                        .tabular_nums()
                        .text_color(color::MUTED),
                ),
        )
        .child(
            view()
                .relative()
                .h(px(6.0))
                .rounded_full()
                .bg(color::TRACK)
                .child(
                    view()
                        .h_full()
                        .w(relative(fill_frac))
                        .rounded_full()
                        .bg(fill_color),
                )
                .child(pace.map(|(p, _)| {
                    view()
                        .absolute()
                        .top(px(-2.0))
                        .bottom(px(-2.0))
                        .left(relative(p))
                        .w(px(2.0))
                        .rounded_full()
                        .bg(color::INK)
                        .opacity(0.45)
                        .accessibility_elements_hidden(true)
                })),
        )
}

pub fn spending_section(
    days: Memo<Vec<Day>>,
    before: Memo<Vec<Day>>,
    period: Signal<crate::domain::review::Period>,
    selected: Signal<Currency>,
    first_in_chapter: bool,
) -> impl IntoElement {
    let more = signal(false);
    // The card's figure lives above the rebuild boundary so an edited
    // ledger rolls the number instead of jumping it.
    let total = computed(move || {
        let d = days.get();
        let from = d[0];
        let to = Day(d[d.len() - 1].0.min(clock::today().0));
        review::spending_in(
            &finance::transactions_snapshot(),
            from.0,
            to.0,
            selected.get(),
        )
        .total
    });
    let shown = counted(move || total.get() as f64);
    when(
        || !finance::transactions_snapshot().is_empty(),
        move || {
            dynamic(move || {
                let d = days.get();
                let p = before.get();
                let from = d[0];
                let to = Day(d[d.len() - 1].0.min(clock::today().0));
                let full_end = match period.get() {
                    crate::domain::review::Period::Week => from.plus_days(6).0,
                    crate::domain::review::Period::Month => from.0.last_of_month(),
                };
                let previous_to = review::comparison_end(
                    from.0,
                    full_end,
                    p[0].0,
                    p[p.len() - 1].0,
                    clock::today().0,
                );
                let currency = selected.get();
                let entries = finance::transactions_snapshot();
                let accounts = finance::accounts_snapshot();
                let available_currencies: Vec<Currency> = Currency::ALL
                    .into_iter()
                    .filter(|&c| {
                        c == Currency::CNY
                            || accounts.iter().any(|a| a.currency() == c)
                            || entries
                                .iter()
                                .any(|e| e.postings.iter().any(|p| p.account.currency() == c))
                    })
                    .collect();
                let current = review::spending_in(&entries, from.0, to.0, currency);
                let previous = review::spending_in(&entries, p[0].0, previous_to, currency);
                let budget = (period.get() == crate::domain::review::Period::Month
                    && currency == Currency::CNY)
                    .then(crate::data::settings::monthly_budget)
                    .flatten();
                let today_date = clock::today().0;
                let expanded = more.get();
                // One caption: the delta sentence names the compared span
                // instead of a second line under it.
                let mut comparison = s().spending_comparison(
                    current.total,
                    (previous.records > 0).then_some(previous.total),
                    currency,
                );
                if previous.records > 0 {
                    comparison.push_str(&format!(" · {}", s().week_span(p[0], Day(previous_to))));
                }
                let prev_by_cat: std::collections::BTreeMap<String, i64> =
                    previous.categories.into_iter().collect();
                let has_prior = previous.records > 0;
                let total_categories = current.categories.len();
                let remaining = total_categories.saturating_sub(3);
                untracked(move || {
                    let container = if first_in_chapter {
                        view().pt_1()
                    } else {
                        section()
                    };
                    container
                        .gap_3()
                        .child(
                            view()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(
                                    text(s().recorded_spending())
                                        .typo(Type::Headline)
                                        .text_color(color::INK)
                                        .flex_1()
                                        .role(AccessibilityRole::Header),
                                )
                                .child((available_currencies.len() > 1).then(move || {
                                    currency_chips(selected, available_currencies.clone())
                                })),
                        )
                        .child(if current.records == 0 {
                            text(s().spending_empty())
                                .typo(Type::Subhead)
                                .text_color(color::MUTED)
                                .into_element()
                        } else {
                            view()
                                .gap_3()
                                .child(
                                    view()
                                        .gap(px(2.0))
                                        .child(
                                            row_button(move || {
                                                nav::push(Route::Spending {
                                                    from,
                                                    to,
                                                    category: None,
                                                    currency,
                                                })
                                            })
                                            .mx(px(-PRESS_BLEED))
                                            .px(px(PRESS_BLEED))
                                            .py(px(4.0))
                                            .min_h(px(48.0))
                                            .rounded(px(radius::FIELD))
                                            .gap_2()
                                            .child(
                                                text(move || {
                                                    crate::ui::currency::format(
                                                        shown.get() as i64,
                                                        currency,
                                                    )
                                                })
                                                .typo(Type::Lead)
                                                .tabular_nums()
                                                .text_color(color::INK)
                                                .flex_1(),
                                            )
                                            .child(
                                                view()
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(2.0))
                                                    .child(
                                                        text(|| copy("Details", "明细"))
                                                            .typo(Type::Subhead)
                                                            .text_color(color::MUTED),
                                                    )
                                                    .child(icon(
                                                        Icon::ChevronRight,
                                                        15.0,
                                                        color::FAINT,
                                                    )),
                                            ),
                                        )
                                        .child(
                                            text(comparison)
                                                .typo(Type::Caption)
                                                .tabular_nums()
                                                .text_color(color::MUTED),
                                        )
                                        .child(budget.map(|b| {
                                            // The budget line edits the budget in place.
                                            nsh_base::button()
                                                .on_press(|| nav::push(Route::EditBudget))
                                                .accessibility_label(Some(
                                                    copy("Monthly budget, edit", "每月预算，修改").into(),
                                                ))
                                                .child(monthly_budget_bar(
                                                    current.total,
                                                    b,
                                                    from,
                                                    full_end,
                                                    today_date,
                                                ))
                                        })),
                                )
                                .child(
                                    view().children(
                                        current
                                            .categories
                                            .into_iter()
                                            .take(if expanded { usize::MAX } else { 3 })
                                            .enumerate()
                                            .map(move |(index, (category, amount))| {
                                                let title = Account::parse(&category)
                                                    .map(|a| super::finance::category_label(&a))
                                                    .unwrap_or_else(|_| category.clone());
                                                let share = if current.total > 0 && amount > 0 {
                                                    (amount as f64 / current.total as f64)
                                                        .clamp(0.0, 1.0)
                                                        as f32
                                                } else {
                                                    0.0
                                                };
                                                let meta_text = {
                                                    let mut parts = Vec::new();
                                                    if current.total > 0 && amount > 0 {
                                                        parts.push(format!("{:.0}%", share * 100.0));
                                                    }
                                                    if has_prior {
                                                        let prev_amt = prev_by_cat
                                                            .get(&category)
                                                            .copied()
                                                            .unwrap_or(0);
                                                        let delta =
                                                            i128::from(amount) - i128::from(prev_amt);
                                                        if delta != 0 {
                                                            let mag = crate::ui::currency::difference_magnitude(
                                                                amount, prev_amt, currency,
                                                            );
                                                            let sign = if delta > 0 { "+" } else { "−" };
                                                            parts.push(format!("{sign}{mag}"));
                                                        }
                                                    }
                                                    (!parts.is_empty()).then(|| parts.join(" · "))
                                                };
                                                // Quiet neutral graphite ramp so top expense categories
                                                // never compete with the cobalt budget bar or "now" accent.
                                                let fill = match index {
                                                    0 => color::INK.opacity(0.46),
                                                    1 => color::INK.opacity(0.32),
                                                    2 => color::INK.opacity(0.22),
                                                    _ => color::INK.opacity(0.15),
                                                };
                                                let show_bar = current.total > 0 && amount > 0;
                                                view()
                                                    .child((index > 0).then(|| hairline(0.0)))
                                                    .child(
                                                        row_button(move || {
                                                            nav::push(Route::Spending {
                                                                from,
                                                                to,
                                                                category: Some(category.clone()),
                                                                currency,
                                                            })
                                                        })
                                                        .flex_col()
                                                        .items_stretch()
                                                        .mx(px(-PRESS_BLEED))
                                                        .px(px(PRESS_BLEED))
                                                        .py(px(10.0))
                                                        .min_h(px(52.0))
                                                        .rounded(px(radius::FIELD))
                                                        .gap(px(7.0))
                                                        .child(
                                                            view()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap_2()
                                                                .child(
                                                                    text(title)
                                                                        .typo(Type::Body)
                                                                        .text_color(color::INK)
                                                                        .flex_1()
                                                                        .min_w(px(0.0)),
                                                                )
                                                                .child(meta_text.map(|p| {
                                                                    text(p)
                                                                        .typo(Type::Caption)
                                                                        .tabular_nums()
                                                                        .text_color(color::MUTED)
                                                                }))
                                                                .child(
                                                                    text(
                                                                        crate::ui::currency::format(
                                                                            amount, currency,
                                                                        ),
                                                                    )
                                                                    .typo(Type::Subhead)
                                                                    .font_weight(
                                                                        FontWeight::SEMIBOLD,
                                                                    )
                                                                    .tabular_nums()
                                                                    .text_color(color::INK),
                                                                )
                                                                .child(icon(
                                                                    Icon::ChevronRight,
                                                                    14.0,
                                                                    color::FAINT,
                                                                )),
                                                        )
                                                        .child(show_bar.then(|| {
                                                            view()
                                                                .h(px(3.0))
                                                                .flex_row()
                                                                .rounded_full()
                                                                .overflow_hidden()
                                                                .bg(color::TRACK)
                                                                .accessibility_elements_hidden(true)
                                                                .child(
                                                                    view()
                                                                        .h_full()
                                                                        .basis(px(0.0))
                                                                        .flex_grow(share)
                                                                        .rounded_full()
                                                                        .bg(fill),
                                                                )
                                                                .child(
                                                                    view()
                                                                        .h_full()
                                                                        .basis(px(0.0))
                                                                        .flex_grow(1.0 - share),
                                                                )
                                                        })),
                                                    )
                                            }),
                                    ),
                                )
                                .child((total_categories > 3).then(|| {
                                    row_button(move || more.update(|m| *m = !*m))
                                        .mx(px(-PRESS_BLEED))
                                        .px(px(PRESS_BLEED))
                                        .py(px(6.0))
                                        .min_h(px(48.0))
                                        .rounded(px(radius::FIELD))
                                        .justify_between()
                                        .child(
                                            text(move || {
                                                if more.get() {
                                                    copy("Show fewer", "收起分类").to_owned()
                                                } else {
                                                    format!("{} ({remaining})", s().spending_more())
                                                }
                                            })
                                            .typo(Type::Subhead)
                                            .text_color(color::MUTED),
                                        )
                                        .child(disclosure_chevron(more))
                                }))
                                .into_element()
                        })
                        .child((current.records > 0).then(|| {
                            text(|| s().spending_basis())
                                .typo(Type::Caption)
                                .text_color(color::MUTED)
                        }))
                })
            })
        },
    )
}

pub fn spending_page(from: Day, to: Day, category: Option<String>, currency: Currency) -> NavPage {
    let edit = signal(None::<String>);
    let shown = signal(50usize);
    let title = category
        .as_deref()
        .and_then(|c| Account::parse(c).ok())
        .map(|a| super::finance::category_label(&a))
        .unwrap_or_else(|| s().recorded_spending().into());
    nav_page()
        .title(title.clone())
        .header_visible(false)
        .status_bar(super::parts::status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(super::parts::top_bar(
                    move || title.clone().into(),
                    nav::pop,
                    None,
                ))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pb_safe_area_plus(px(32.0))
                            .gap_3()
                            .child(dynamic(move || {
                                let entries = review::transactions_in(
                                    &finance::transactions(),
                                    from.0,
                                    to.0,
                                    category.as_deref(),
                                    currency,
                                );
                                let total_minor: i64 = entries
                                    .iter()
                                    .flat_map(|t| t.postings.iter())
                                    .filter(|p| {
                                        p.account.kind()
                                            == navi_finance::account::AccountKind::Expenses
                                            && p.account.currency() == currency
                                            && category
                                                .as_deref()
                                                .is_none_or(|c| p.account.to_string() == c)
                                    })
                                    .map(|p| p.amount)
                                    .sum();
                                let count = entries.len();
                                let more = count > shown.get();
                                let limit = shown.get();
                                let count_label = if is_zh() {
                                    format!("{count} 笔 · {}", s().week_span(from, to))
                                } else {
                                    format!(
                                        "{count} {} · {}",
                                        if count == 1 { "record" } else { "records" },
                                        s().week_span(from, to)
                                    )
                                };
                                untracked(move || {
                                    let visible: Vec<_> = entries.into_iter().take(limit).collect();
                                    let mut grouped: Vec<(Day, Vec<_>)> = Vec::new();
                                    for t in visible {
                                        let day = Day(t.at.date());
                                        if let Some((last_day, list)) = grouped.last_mut()
                                            && *last_day == day
                                        {
                                            list.push(t);
                                        } else {
                                            grouped.push((day, vec![t]));
                                        }
                                    }
                                    view()
                                        .gap_3()
                                        .child((count > 0).then(|| {
                                            view()
                                                .gap(px(2.0))
                                                .pb_2()
                                                .border_b(px(crate::ui::surface::HAIRLINE))
                                                .border_color(color::LINE)
                                                .child(
                                                    text(crate::ui::currency::format(
                                                        total_minor,
                                                        currency,
                                                    ))
                                                    .typo(Type::Lead)
                                                    .tabular_nums()
                                                    .text_color(color::INK),
                                                )
                                                .child(
                                                    text(count_label)
                                                        .typo(Type::Caption)
                                                        .tabular_nums()
                                                        .text_color(color::MUTED),
                                                )
                                        }))
                                        .child((count == 0).then(|| {
                                            text(s().spending_empty())
                                                .typo(Type::Body)
                                                .text_color(color::MUTED)
                                        }))
                                        .children(grouped.into_iter().map(move |(day, rows)| {
                                            view()
                                                .gap(px(2.0))
                                                .child(
                                                    text(s().long_date(day))
                                                        .pt_1()
                                                        .typo(Type::Caption)
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .tabular_nums()
                                                        .text_color(color::MUTED),
                                                )
                                                .children(rows.into_iter().enumerate().map(
                                                    move |(idx, t)| {
                                                        let id = t.id.clone();
                                                        view()
                                                            .child((idx > 0).then(|| {
                                                                super::rows::divider(
                                                                    super::rows::text_inset(
                                                                        super::rows::ICON_COLUMN,
                                                                    ),
                                                                )
                                                            }))
                                                            .child(super::finance::transaction_row(
                                                                t,
                                                                super::rows::ICON_COLUMN,
                                                                move || edit.set(Some(id.clone())),
                                                            ))
                                                    },
                                                ))
                                        }))
                                        .child(more.then(|| {
                                            Btn::secondary()
                                                .label(|| s().show_earlier.into())
                                                .on_press(move || shown.update(|n| *n += 50))
                                        }))
                                })
                            })),
                    ),
                )
                .child(super::finance::finance_editor(edit)),
        )
}
