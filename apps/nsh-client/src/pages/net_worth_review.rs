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
    i18n::s,
    pages::rows::PRESS_BLEED,
    ui::{
        Type, Typo, color,
        currency::{format, signed},
        figures::counted,
        radius,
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
            let start_day = days[0].plus_days(-1);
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
                            .child(crate::ui::icon(
                                crate::ui::Icon::ChevronRight,
                                15.0,
                                color::FAINT,
                            )),
                        )
                        .into_element()
                }
                Some(Outcome::Complete(a)) => complete(a, start_day, edit, shown).into_element(),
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
    edit: Signal<Option<String>>,
    shown: Signal<f64>,
) -> View {
    let cny = |amount| format(amount, Currency::CNY);
    frame()
        .child(
            view()
                .gap(px(2.0))
                .child(
                    text(move || signed(shown.get().round() as i64, Currency::CNY))
                        .typo(Type::Lead)
                        .tabular_nums()
                        .text_color(color::INK),
                )
                .child(
                    text(s().net_worth_span(start_day, &cny(a.start), &cny(a.end)))
                        .typo(Type::Caption)
                        .tabular_nums()
                        .text_color(color::MUTED),
                ),
        )
        .child(breakdown(&a, edit))
}

/// Both Review and the dated Assets chart present the same six journal parts.
pub(super) fn breakdown(a: &Attribution, edit: Signal<Option<String>>) -> View {
    let parts: Vec<_> = a
        .parts()
        .into_iter()
        .filter(|(_, amount)| *amount != 0)
        .map(|(part, amount)| (part, amount, details(a, part)))
        .collect();
    let max_abs = parts
        .iter()
        .map(|(_, amount, _)| amount.unsigned_abs())
        .max()
        .unwrap_or(1)
        .max(1);
    view()
        .gap_2()
        .child(if parts.is_empty() {
            text(|| s().net_worth_unchanged())
                .typo(Type::Subhead)
                .text_color(color::MUTED)
                .into_element()
        } else {
            view()
                .children(parts.into_iter().enumerate().map(
                    move |(index, (part, amount, details))| {
                        let share =
                            (amount.unsigned_abs() as f64 / max_abs as f64).clamp(0.04, 1.0) as f32;
                        view()
                            .child((index > 0).then(|| hairline(0.0)))
                            .child(part_row(part, amount, share, details, edit))
                    },
                ))
                .into_element()
        })
        .child(
            (a.exchange != 0 && (a.income != 0 || a.spending != 0)).then(|| {
                text(|| s().net_worth_basis())
                    .typo(Type::Caption)
                    .text_color(color::MUTED)
            }),
        )
}

fn details(a: &Attribution, part: Part) -> Vec<Detail> {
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
        Part::Income | Part::Spending | Part::Exchange => Vec::new(),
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
    // Subtle proportional indicator: cobalt for positive drivers, graphite for outflows.
    let fill = if positive {
        color::ACCENT.opacity(0.6)
    } else {
        color::INK.opacity(0.28)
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

/// One part; a part with details is a visible disclosure.
fn part_row(
    part: Part,
    amount: i64,
    share: f32,
    details: Vec<Detail>,
    edit: Signal<Option<String>>,
) -> AnyElement {
    let label = s().net_worth_part(part);
    let positive = amount >= 0;
    if details.is_empty() {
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
            .child(magnitude_bar(share, positive))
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
                .child(magnitude_bar(share, positive)),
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
