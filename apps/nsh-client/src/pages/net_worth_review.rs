//! Review's net-worth change: the close before the period against the close
//! of its last day (today for the current period), split into recorded
//! income and spending, investments, opening balances, balance corrections
//! and exchange rates ([`navi_finance::attribution`]). Investments open per
//! holding; corrections list their entries, which open in the editor. A
//! missing rate says so instead of showing a partial split.

use navi_finance::{
    attribution::{self, Attribution, Outcome, Part},
    currency::Currency,
};
use nsh_core::prelude::*;

use crate::{
    data::{clock, finance},
    domain::meal::Day,
    i18n::{catalog::copy, s},
    pages::rows::PRESS_BLEED,
    ui::{
        Icon, Type, Typo, color,
        currency::{format, signed},
        figures::counted,
        icon, radius,
        surface::{disclosure_chevron, hairline, row_button, section},
    },
};

/// The attribution of `days` (a period up to today), or `None` without a
/// ledger. Reads the ledger, holdings and rates, so callers track them.
pub(super) fn period_outcome(days: &[Day]) -> Option<Outcome> {
    let entries = finance::transactions_snapshot();
    if entries.is_empty() {
        return None;
    }
    let start = days.first()?.plus_days(-1).0;
    let end = days.last()?.0.min(clock::today().0);
    let (book, rates) = (finance::holdings_snapshot(), finance::rates_snapshot());
    attribution::attribute(&book, &entries, &rates, start, end)
        .inspect_err(|error| log::warn!("review: no net worth attribution: {error}"))
        .ok()
}

/// The disclosure chevron's width (`disclosure_chevron`).
const CHEVRON: f32 = 18.0;

/// What one part is made of: a holding, or an entry that opens the editor.
struct Detail {
    title: String,
    amount: i64,
    transaction: Option<String>,
    holding: Option<String>,
}

pub fn net_worth_section(days: Memo<Vec<Day>>) -> impl IntoElement {
    let edit = signal(None::<String>);
    // The change figure lives above the rebuild boundary so a confirmed
    // entry rolls the number instead of jumping it.
    let change = computed(move || {
        period_outcome(&days.get()).and_then(|outcome| match outcome {
            Outcome::Complete(a) => Some(a.change()),
            _ => None,
        })
    });
    let shown = counted(move || change.get().map(|v| v as f64).unwrap_or(0.0));
    view()
        .child(dynamic(move || {
            let days = days.get();
            let outcome = period_outcome(&days);
            let from = days[0];
            let to = Day(days[days.len() - 1].0.min(clock::today().0));
            let start_day = from.plus_days(-1);
            untracked(move || match outcome {
                None => view().into_element(),
                Some(Outcome::Missing(missing)) => {
                    let first_missing = missing.first().copied();
                    frame()
                        .child(
                            row_button(move || {
                                crate::nav::push(match first_missing {
                                    Some(currency) => crate::nav::Route::ExchangeRate(currency),
                                    None => crate::nav::Route::PricesAndRates(None),
                                });
                            })
                            .mx(px(-PRESS_BLEED))
                            .px(px(PRESS_BLEED))
                            .min_h(px(48.0))
                            .py_2()
                            .rounded(px(radius::FIELD))
                            .child(
                                text(s().net_worth_missing(&missing))
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .typo(Type::Subhead)
                                    .text_color(color::CAUTION),
                            )
                            .child(icon(
                                Icon::ChevronRight,
                                15.0,
                                color::FAINT,
                            )),
                        )
                        .into_element()
                }
                Some(Outcome::Complete(a)) => {
                    complete(a, start_day, (from, to), edit, shown).into_element()
                }
            })
        }))
        .child(super::finance::finance_editor(edit))
}

fn frame() -> View {
    section().gap_3().child(
        text(|| s().net_worth_change())
            .typo(Type::Headline)
            .text_color(color::INK)
            .role(AccessibilityRole::Header),
    )
}

fn complete(
    a: Attribution,
    start_day: Day,
    period_span: (Day, Day),
    edit: Signal<Option<String>>,
    shown: Signal<f64>,
) -> View {
    let cny = |amount| format(amount, Currency::CNY);
    frame()
        .child(
            view()
                .gap(px(2.0))
                .child(
                    row_button(move || {
                        crate::nav::push(crate::nav::Route::AssetHistory {
                            comparison: Some((start_day, period_span.1)),
                        });
                    })
                    .mx(px(-PRESS_BLEED))
                    .px(px(PRESS_BLEED))
                    .py(px(4.0))
                    .min_h(px(48.0))
                    .rounded(px(radius::FIELD))
                    .gap_2()
                    .child(
                        text(move || signed(shown.get().round() as i64, Currency::CNY))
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
                                text(|| copy("Trend", "走势"))
                                    .typo(Type::Subhead)
                                    .text_color(color::MUTED),
                            )
                            .child(icon(Icon::ChevronRight, 15.0, color::FAINT)),
                    ),
                )
                .child(
                    text(s().net_worth_span(start_day, &cny(a.start), &cny(a.end)))
                        .typo(Type::Caption)
                        .tabular_nums()
                        .text_color(color::MUTED),
                ),
        )
        .child(breakdown_with_span(&a, Some(period_span), edit))
}

/// Both Review and the dated Assets chart present the same six journal parts.
pub(super) fn breakdown(a: &Attribution, edit: Signal<Option<String>>) -> View {
    breakdown_with_span(a, None, edit)
}

fn breakdown_with_span(
    a: &Attribution,
    period_span: Option<(Day, Day)>,
    edit: Signal<Option<String>>,
) -> View {
    let mut economic = Vec::new();
    let mut bookkeeping = Vec::new();
    for (part, amount) in a.parts() {
        if amount == 0 {
            continue;
        }
        let item = (part, amount, details(a, part, period_span));
        match part {
            Part::Openings | Part::Adjustments => bookkeeping.push(item),
            Part::Income | Part::Spending | Part::Investment | Part::Exchange => {
                economic.push(item)
            }
        }
    }
    let has_bookkeeping = !bookkeeping.is_empty();
    let econ_max = economic
        .iter()
        .map(|(_, amount, _)| amount.unsigned_abs())
        .max()
        .unwrap_or(1)
        .max(1);
    view()
        .gap_2()
        .child(if economic.is_empty() && bookkeeping.is_empty() {
            text(|| s().net_worth_unchanged())
                .typo(Type::Subhead)
                .text_color(color::MUTED)
                .into_element()
        } else {
            view()
                .children(economic.into_iter().enumerate().map(
                    move |(index, (part, amount, details))| {
                        let share = (amount.unsigned_abs() as f64 / econ_max as f64)
                            .clamp(0.04, 1.0) as f32;
                        view()
                            .child((index > 0).then(|| hairline(0.0)))
                            .child(part_row(part, amount, Some(share), details, period_span, edit))
                    },
                ))
                .child(has_bookkeeping.then(|| {
                    view()
                        .pt(px(if a.income != 0
                            || a.spending != 0
                            || a.investment != 0
                            || a.exchange != 0
                        {
                            8.0
                        } else {
                            0.0
                        }))
                        .child(
                            (a.income != 0
                                || a.spending != 0
                                || a.investment != 0
                                || a.exchange != 0)
                                .then(|| hairline(0.0)),
                        )
                        .child(
                            text(|| copy("Bookkeeping", "账务调整"))
                                .pt(px(10.0))
                                .pb(px(2.0))
                                .typo(Type::Label)
                                .text_color(color::MUTED),
                        )
                        .children(bookkeeping.into_iter().enumerate().map(
                            move |(index, (part, amount, details))| {
                                view()
                                    .child((index > 0).then(|| hairline(0.0)))
                                    .child(part_row(part, amount, None, details, period_span, edit))
                            },
                        ))
                }))
                .into_element()
        })
        .child(has_bookkeeping.then(|| {
            text(|| {
                copy(
                    "Opening balances and corrections are bookkeeping entries, not investment gains.",
                    "期初余额与余额校准属于账务登记，不计入收支或投资盈亏。",
                )
            })
            .typo(Type::Caption)
            .text_color(color::MUTED)
        }))
        .child(
            (a.exchange != 0 && (a.income != 0 || a.spending != 0)).then(|| {
                text(|| s().net_worth_basis())
                    .typo(Type::Caption)
                    .text_color(color::MUTED)
            }),
        )
}

fn details(a: &Attribution, part: Part, period_span: Option<(Day, Day)>) -> Vec<Detail> {
    match part {
        Part::Investment => {
            let book = finance::holdings_snapshot();
            a.holdings
                .iter()
                .map(|(id, amount)| {
                    let found = book.securities.iter().find(|security| security.id == *id);
                    Detail {
                        title: found.map_or_else(
                            || s().net_worth_other_investments().to_owned(),
                            |security| security.name.clone(),
                        ),
                        amount: *amount,
                        transaction: None,
                        holding: found.map(|security| security.id.clone()),
                    }
                })
                .collect()
        }
        Part::Openings | Part::Adjustments => {
            let entries = finance::transactions_snapshot();
            a.corrections
                .iter()
                .filter(|c| c.part == part)
                .map(|c| {
                    let title = entries
                        .iter()
                        .find(|t| t.id == c.transaction)
                        .map(super::finance::transaction_title)
                        .unwrap_or_default();
                    Detail {
                        title: format!("{title} · {}", s().short_date(Day(c.day))),
                        amount: c.amount,
                        transaction: Some(c.transaction.clone()),
                        holding: None,
                    }
                })
                .collect()
        }
        Part::Income => {
            let Some((from, to)) = period_span else {
                return Vec::new();
            };
            let entries = finance::transactions_snapshot();
            entries
                .iter()
                .filter(|t| t.at.date() >= from.0 && t.at.date() <= to.0)
                .filter_map(|t| {
                    // Only surface ordinary CNY income rows that can open in the editor.
                    let amount: i64 = t
                        .postings
                        .iter()
                        .filter(|p| {
                            p.account.kind() == navi_finance::account::AccountKind::Income
                                && p.account.currency() == Currency::CNY
                        })
                        .map(|p| -p.amount)
                        .sum();
                    if amount == 0 {
                        return None;
                    }
                    let title = super::finance::transaction_title(t);
                    Some(Detail {
                        title: format!("{title} · {}", s().short_date(Day(t.at.date()))),
                        amount,
                        transaction: Some(t.id.clone()),
                        holding: None,
                    })
                })
                .collect()
        }
        Part::Spending | Part::Exchange => Vec::new(),
    }
}

fn line(
    label: String,
    count: Option<usize>,
    amount: i64,
    style: Type,
    tint: AdaptiveColor,
) -> View {
    view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_baseline()
        .gap_2()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_baseline()
                .gap(px(6.0))
                .child(text(label).typo(style).text_color(tint))
                .child(count.map(|n| {
                    text(format!("{n}"))
                        .typo(Type::Caption)
                        .tabular_nums()
                        .text_color(color::MUTED)
                })),
        )
        .child(
            text(signed(amount, Currency::CNY))
                .typo(Type::Subhead)
                .font_weight(FontWeight::SEMIBOLD)
                .tabular_nums()
                .text_color(color::INK),
        )
}

fn magnitude_bar(share: f32, positive: bool) -> View {
    // Neutral Instrument ink ramp: financial gains/losses never use accent ink.
    let fill = if positive {
        color::INK.opacity(0.52)
    } else {
        color::INK.opacity(0.22)
    };
    view()
        .h(px(2.5))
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
                .flex_grow((1.0 - share).max(0.0)),
        )
}

/// One part; a part with details is a visible disclosure, and Spending links
/// directly to its period ledger when a span is known.
fn part_row(
    part: Part,
    amount: i64,
    share: Option<f32>,
    details: Vec<Detail>,
    period_span: Option<(Day, Day)>,
    edit: Signal<Option<String>>,
) -> AnyElement {
    let label = s().net_worth_part(part);
    let positive = amount >= 0;
    if details.is_empty() {
        if part == Part::Spending
            && let Some((from, to)) = period_span
        {
            return row_button(move || {
                crate::nav::push(crate::nav::Route::Spending {
                    from,
                    to,
                    category: None,
                    currency: Currency::CNY,
                });
            })
            .flex_col()
            .items_stretch()
            .mx(px(-PRESS_BLEED))
            .px(px(PRESS_BLEED))
            .min_h(px(50.0))
            .py(px(10.0))
            .rounded(px(radius::FIELD))
            .gap(px(6.0))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(line(label.to_owned(), None, amount, Type::Body, color::INK))
                    .child(icon(Icon::ChevronRight, 15.0, color::FAINT)),
            )
            .child(share.map(|s| magnitude_bar(s, positive)))
            .into_element();
        }
        // The chevron's width keeps amounts aligned in one right column.
        return view()
            .min_h(px(50.0))
            .py(px(10.0))
            .gap(px(6.0))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(line(label.to_owned(), None, amount, Type::Body, color::INK))
                    .child(view().w(px(CHEVRON))),
            )
            .child(share.map(|s| magnitude_bar(s, positive)))
            .into_element();
    }
    let count = Some(details.len());
    let open = signal(false);
    nsh_base::collapsible()
        .open(open)
        .child(
            row_button(move || open.update(|o| *o = !*o))
                .flex_col()
                .items_stretch()
                .mx(px(-PRESS_BLEED))
                .px(px(PRESS_BLEED))
                .py(px(10.0))
                .min_h(px(50.0))
                .rounded(px(radius::FIELD))
                .gap(px(6.0))
                .accessibility_label(move || {
                    Some(
                        format!(
                            "{label}, {}, {}",
                            signed(amount, Currency::CNY),
                            s().net_worth_details(open.get())
                        )
                        .into(),
                    )
                })
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(line(
                            label.to_owned(),
                            count,
                            amount,
                            Type::Body,
                            color::INK,
                        ))
                        .child(disclosure_chevron(open)),
                )
                .child(share.map(|s| magnitude_bar(s, positive))),
        )
        .content(dynamic(move || {
            view()
                .pl(px(12.0))
                .pb(px(4.0))
                .children(details.iter().map(|d| {
                    let row = line(d.title.clone(), None, d.amount, Type::Subhead, color::BODY);
                    match (d.transaction.clone(), d.holding.clone()) {
                        (Some(id), _) => row_button(move || edit.set(Some(id.clone())))
                            .mx(px(-PRESS_BLEED))
                            .px(px(PRESS_BLEED))
                            .min_h(px(48.0))
                            .py(px(6.0))
                            .rounded(px(radius::FIELD))
                            .child(row)
                            .into_element(),
                        (None, Some(holding_id)) => row_button(move || {
                            crate::nav::push(crate::nav::Route::Holding(holding_id.clone()));
                        })
                        .mx(px(-PRESS_BLEED))
                        .px(px(PRESS_BLEED))
                        .min_h(px(48.0))
                        .py(px(6.0))
                        .rounded(px(radius::FIELD))
                        .child(row)
                        .child(crate::ui::icon(
                            crate::ui::Icon::ChevronRight,
                            15.0,
                            color::FAINT,
                        ))
                        .into_element(),
                        (None, None) => view()
                            .min_h(px(40.0))
                            .flex_row()
                            .items_center()
                            .child(row)
                            .into_element(),
                    }
                }))
        }))
        .into_element()
}
