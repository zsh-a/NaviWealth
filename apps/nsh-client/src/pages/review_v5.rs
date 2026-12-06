//! Review's V5 structure (the prototype's `review.png`): three period tabs with their dates, a
//! row of key figures, then — below the reading and the ask bar — a glass sheet folding the
//! charts into Finance and Body, each opening its page.

use std::cell::Cell;

use navi_finance::{attribution::Outcome, currency::Currency, review};
use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

use super::parts::{status_bar, top_bar};
use crate::{
    data::{clock, finance, meals, settings, weights},
    domain::{meal::Day, review::Period},
    i18n::{catalog::copy, s},
    nav::{self, Route},
    ui::{
        Icon, Type, Typo, color,
        currency::format,
        icon, space,
        surface::{card, hairline, row_button},
    },
};

/// The tab's period, offset and currency, shared with the Finance and Body pages.
type Shared = (Signal<Period>, Signal<i32>, Signal<Currency>);

thread_local! {
    static STATE: Cell<Option<Shared>> = const { Cell::new(None) };
}

pub(super) fn share(period: Signal<Period>, back: Signal<i32>, currency: Signal<Currency>) {
    STATE.set(Some((period, back, currency)));
}

fn shared() -> Shared {
    STATE.get().unwrap_or_else(|| {
        let state = (signal(Period::Week), signal(1), signal(Currency::CNY));
        STATE.set(Some(state));
        state
    })
}

fn days_of(period: Period, back: i32) -> Vec<Day> {
    crate::domain::review::period_days_starting(period, clock::today(), back, s().week_start())
}

/// A compact span: "11月23日—29日" / "Nov 23 – 29", naming the month again only when it changes.
fn range(days: &[Day]) -> String {
    let Some((a, b)) = super::review_facts::span(days) else {
        return String::new();
    };
    let (a, b) = (a.0, b.0);
    if crate::i18n::catalog::is_zh() {
        if a == b {
            format!("{}月{}日", a.month(), a.day())
        } else if a.month() == b.month() {
            format!("{}月{}日—{}日", a.month(), a.day(), b.day())
        } else {
            format!("{}月{}日—{}月{}日", a.month(), a.day(), b.month(), b.day())
        }
    } else if a == b {
        a.strftime("%b %-d").to_string()
    } else if a.month() == b.month() {
        format!("{} – {}", a.strftime("%b %-d"), b.day())
    } else {
        format!("{} – {}", a.strftime("%b %-d"), b.strftime("%b %-d"))
    }
}

fn month_name(days: &[Day]) -> String {
    let Some(first) = days.first() else {
        return String::new();
    };
    if crate::i18n::catalog::is_zh() {
        format!("{}月", first.0.month())
    } else {
        first.0.strftime("%B").to_string()
    }
}

/// The three periods: the week in progress, the last complete week, the last complete month.
pub(super) fn period_tabs(period: Signal<Period>, back: Signal<i32>) -> impl IntoElement {
    let tab = move |p: Period, slot: i32| {
        // A detail page or dated receipt can select a period outside the
        // three defaults. Keep that period visible in its corresponding slot.
        let offset = move || {
            if slot == 1 && period.get() == p && (p == Period::Month || back.get() > 0) {
                back.get()
            } else {
                slot
            }
        };
        let selected = move || period.get() == p && back.get() == offset();
        // Labels follow the language and the day as they change.
        let title = move || match (p, offset()) {
            (Period::Week, 0) => copy("This week", "本周").to_owned(),
            (Period::Week, 1) => copy("Last week", "上周").to_owned(),
            (Period::Week, _) => copy("Earlier week", "较早一周").to_owned(),
            _ => month_name(&days_of(p, offset())),
        };
        let dates = move || range(&days_of(p, offset()));
        nsh_base::button()
            .on_press(move || {
                let b = offset();
                batch(|| {
                    period.set(p);
                    back.set(b);
                })
            })
            .accessibility_label(move || {
                let status = if offset() == 0 {
                    copy(", in progress", "，进行中")
                } else {
                    ""
                };
                Some(format!("{}, {}{status}", title(), dates()).into())
            })
            .selected(selected)
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(48.0))
            .gap_1()
            .child(
                view()
                    .gap(px(2.0))
                    .flex_1()
                    .child(
                        text(title)
                            .typo(Type::Headline)
                            .text_color(move || if selected() { color::INK } else { color::MUTED }),
                    )
                    .child(text(dates).typo(Type::Caption).text_color(color::MUTED))
                    .child(when(
                        move || offset() == 0,
                        || {
                            text(copy("In progress", "进行中"))
                                .typo(Type::Caption)
                                .text_color(color::MUTED)
                        },
                    )),
            )
            .child(view().w(px(20.0)).h(px(2.0)).rounded_full().bg(move || {
                if selected() {
                    color::INK
                } else {
                    color::INK.opacity(0.0)
                }
            }))
    };
    view()
        .test_id("period-strip")
        .flex_row()
        .items_stretch()
        .gap_3()
        .child(tab(Period::Week, 0))
        .child(tab(Period::Week, 1))
        .child(tab(Period::Month, 1))
}

struct Figures {
    spend: Option<i64>,
    net: Option<i64>,
    weight: Option<f64>,
    kcal: Option<f64>,
}

fn figures_of(days: &[Day], currency: Currency) -> Figures {
    let Some((first, to)) = super::review_facts::span(days) else {
        return Figures {
            spend: None,
            net: None,
            weight: None,
            kcal: None,
        };
    };
    let spent = review::spending_in(&finance::transactions_snapshot(), first.0, to.0, currency);
    let net = match super::net_worth_review::period_outcome(days) {
        Some(Outcome::Complete(a)) => Some(a.end - a.start),
        _ => None,
    };
    let weight = navi_health::review::weight_change(&weights::all(), first, to);
    let summaries: Vec<_> = days
        .iter()
        .copied()
        .filter(|day| *day <= to)
        .map(meals::summary)
        .collect();
    let kcal = navi_health::review::intake(&summaries)
        .average
        .map(|a| a.kcal);
    Figures {
        spend: (spent.records > 0).then_some(spent.total),
        net,
        weight,
        kcal,
    }
}

fn weight_text(change: f64) -> String {
    format!(
        "{}{:.1} kg",
        if change < 0.0 { "−" } else { "+" },
        change.abs()
    )
}

/// Key figures of the period: spending, net worth change, weight change and average intake.
pub(super) fn figures(days: Memo<Vec<Day>>, currency: Signal<Currency>) -> impl IntoElement {
    let cell = |value: String, label: &'static str, tint: AdaptiveColor| {
        view()
            .flex_1()
            .min_w(px(0.0))
            .gap(px(2.0))
            .child(
                text(value)
                    .typo(Type::Headline)
                    .tabular_nums()
                    .text_color(tint),
            )
            .child(text(label).typo(Type::Caption).text_color(color::MUTED))
    };
    view().test_id("review-figures").child(dynamic(move || {
        let (d, c) = (days.get(), currency.get());
        let f = figures_of(&d, c);
        let large = font_scale() > 1.2;
        // Read here so the labels follow the language.
        let labels = (
            copy("Spending", "支出"),
            copy("Net worth", "净资产"),
            copy("Weight", "体重"),
            copy("Daily kcal", "日均 kcal"),
        );
        untracked(move || {
            let mut cells = [
                cell(
                    f.spend.map_or("—".into(), |v| format(v, c)),
                    labels.0,
                    color::INK,
                ),
                cell(
                    f.net.map_or("—".into(), |v| {
                        crate::ui::currency::signed(v, Currency::CNY)
                    }),
                    labels.1,
                    if f.net.is_some_and(|v| v > 0) {
                        color::POSITIVE
                    } else {
                        color::INK
                    },
                ),
                cell(
                    f.weight.map_or("—".into(), weight_text),
                    labels.2,
                    color::INK,
                ),
                cell(
                    f.kcal.map_or("—".into(), |k| format!("{k:.0}")),
                    labels.3,
                    color::INK,
                ),
            ]
            .into_iter();
            if large {
                view()
                    .gap_3()
                    .child(view().flex_row().gap_3().children(cells.by_ref().take(2)))
                    .child(view().flex_row().gap_3().children(cells))
                    .into_element()
            } else {
                view().flex_row().gap_3().children(cells).into_element()
            }
        })
    }))
}

fn domain_row(title: &'static str, summary: String, route: Route) -> impl IntoElement {
    let name = format!("{title}, {summary}");
    row_button(move || nav::push(route.clone()))
        .min_h(px(64.0))
        .px(px(space::CARD))
        .gap_3()
        .accessibility_label(move || Some(name.clone().into()))
        .child(
            view()
                .flex_1()
                .gap(px(2.0))
                .child(text(title).typo(Type::Headline).text_color(color::INK))
                .child(
                    text(summary)
                        .typo(Type::Subhead)
                        .tabular_nums()
                        .text_color(color::MUTED)
                        .number_of_lines(1),
                ),
        )
        .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
}

/// The charts, folded into Finance and Body with a one-line summary each.
pub(super) fn domains(
    period: Signal<Period>,
    days: Memo<Vec<Day>>,
    currency: Signal<Currency>,
) -> impl IntoElement {
    card()
        .test_id("review-domains")
        .overflow_hidden()
        .child(dynamic(move || {
            let (p, d, c) = (period.get(), days.get(), currency.get());
            let f = figures_of(&d, c);
            let budget =
                settings::monthly_budget().filter(|_| p == Period::Month && c == Currency::CNY);
            let words = (
                copy("Spending", "支出"),
                copy("budget used", "预算用了"),
                copy("Weight", "体重"),
                copy("daily", "日均"),
                copy("Finance", "财务"),
                copy("Body", "身体"),
            );
            untracked(move || {
                let mut finance = format!(
                    "{} {}",
                    words.0,
                    f.spend.map_or("—".into(), |v| format(v, c))
                );
                if let (Some(b), Some(spent)) = (budget, f.spend)
                    && b > 0
                {
                    finance.push_str(&format!(
                        " · {} {}%",
                        words.1,
                        (i128::from(spent) * 100 / i128::from(b)).max(0)
                    ));
                }
                let body = format!(
                    "{} {} · {} {}",
                    words.2,
                    f.weight.map_or("—".into(), weight_text),
                    words.3,
                    f.kcal.map_or("—".into(), |k| format!("{k:.0} kcal"))
                );
                view()
                    .child(domain_row(words.4, finance, Route::ReviewFinance))
                    .child(hairline(space::CARD))
                    .child(domain_row(words.5, body, Route::ReviewBody))
                    .into_element()
            })
        }))
}

/// On the Finance and Body pages: any week or month, older ones included.
fn period_controls(
    period: Signal<Period>,
    back: Signal<i32>,
    days: Memo<Vec<Day>>,
) -> impl IntoElement {
    use crate::ui::{
        IconBtn,
        segmented::{Segment, pill_segmented},
    };
    let month = move || period.get() == Period::Month;
    view()
        .gap_2()
        .child(pill_segmented(
            vec![
                Segment::new(Period::Week, || copy("Week", "周").into()),
                Segment::new(Period::Month, || copy("Month", "月").into()),
            ],
            move || period.get(),
            move |p| {
                if p != period.get_untracked() {
                    batch(|| {
                        period.set(p);
                        back.set(0);
                    })
                }
            },
        ))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    IconBtn::new(Icon::ChevronLeft, move || {
                        if month() {
                            copy("Previous month", "上个月")
                        } else {
                            copy("Previous week", "上一周")
                        }
                        .into()
                    })
                    .on_press(move || back.update(|b| *b += 1)),
                )
                .child(
                    text(move || range(&days.get()))
                        .typo(Type::Headline)
                        .tabular_nums()
                        .text_color(color::INK),
                )
                .child(
                    IconBtn::new(Icon::ChevronRight, move || {
                        if month() {
                            copy("Next month", "下个月")
                        } else {
                            copy("Next week", "下一周")
                        }
                        .into()
                    })
                    .disabled(move || back.get() == 0)
                    .on_press(move || back.update(|b| *b = (*b - 1).max(0))),
                ),
        )
}

fn detail_page(
    title: &'static str,
    body: impl Fn(Signal<Period>, Memo<Vec<Day>>, Memo<Vec<Day>>, Signal<Currency>) -> AnyElement
    + 'static,
) -> NavPage {
    let (period, back, currency) = shared();
    let days = computed(move || days_of(period.get(), back.get()));
    let before = computed(move || days_of(period.get(), back.get() + 1));
    nav_page()
        .title(move || SharedString::from(title))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(top_bar(move || title.into(), nav::pop, None))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pt_2()
                            .pb(move || px(safe_area().bottom.0 + 32.0))
                            .gap(px(20.0))
                            .child(period_controls(period, back, days))
                            .child(body(period, days, before, currency)),
                    ),
                ),
        )
}

fn finance_body(
    period: Signal<Period>,
    days: Memo<Vec<Day>>,
    before: Memo<Vec<Day>>,
    currency: Signal<Currency>,
) -> AnyElement {
    view()
        .gap(px(20.0))
        .child(super::finance_review::spending_section(
            days, before, period, currency, true,
        ))
        .child(super::review_cashflow::cash_flow_section(
            period, days, currency,
        ))
        .child(super::net_worth_review::net_worth_section(days))
        .into_element()
}

fn body_body(period: Signal<Period>, days: Memo<Vec<Day>>, before: Memo<Vec<Day>>) -> AnyElement {
    let has_ledger = computed(|| !finance::transactions_snapshot().is_empty());
    view()
        .gap(px(20.0))
        .child(super::week_review::intake_section(period, days, has_ledger))
        .child(when(
            move || !weights::all().is_empty(),
            move || super::week_review::weight_section(days),
        ))
        .child(when(
            || crate::data::garmin::connected() || crate::data::garmin::has_any_data(),
            move || super::week_review::recovery_section(days, before),
        ))
        .into_element()
}

/// Finance: recorded spending, the month's cash flow and the net worth change.
pub fn finance_page() -> NavPage {
    detail_page(copy("Finance", "财务"), finance_body)
}

/// Body: intake, weight and recovery.
pub fn body_page() -> NavPage {
    detail_page(copy("Body", "身体"), |period, days, before, _| {
        body_body(period, days, before)
    })
}

/// The selected extension owns period/currency navigation. Opening a native
/// workflow carries its exact selection, rather than reading the native
/// tab's previous shared signals. Back returns to the same extension period.
#[cfg(feature = "extensions")]
pub fn extension_review_page(
    selection: navi_extensions::ReviewSelection,
    area: navi_extensions::ReviewArea,
) -> NavPage {
    use navi_extensions::{ReviewArea, ReviewCurrency, ReviewPeriod};
    let period = signal(match selection.period {
        ReviewPeriod::Week => Period::Week,
        ReviewPeriod::Month => Period::Month,
    });
    let back = signal(i32::from(selection.back));
    let currency = signal(match selection.currency {
        ReviewCurrency::Cny => Currency::CNY,
        ReviewCurrency::Hkd => Currency::HKD,
        ReviewCurrency::Usd => Currency::USD,
    });
    let days = computed(move || days_of(period.get(), back.get()));
    let before = computed(move || days_of(period.get(), back.get() + 1));
    let title = match area {
        ReviewArea::Finance => copy("Finance", "财务"),
        ReviewArea::Body => copy("Body", "身体"),
        ReviewArea::Events => copy("Events and extensions", "事件与扩展"),
        ReviewArea::Notes => copy("Review notes", "回顾笔记"),
        ReviewArea::Reading => copy("Period reading", "周期解读"),
    };
    nav_page()
        .title(move || SharedString::from(title))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(top_bar(move || title.into(), nav::pop, None))
                .child(
                    scroll().flex_1().child(
                        view()
                            .px(px(space::GUTTER))
                            .pt_2()
                            .pb(move || px(safe_area().bottom.0 + 32.0))
                            .gap(px(20.0))
                            .child(
                                text(move || range(&days.get()))
                                    .typo(Type::Headline)
                                    .tabular_nums()
                                    .text_color(color::INK),
                            )
                            .child(match area {
                                ReviewArea::Finance => finance_body(period, days, before, currency),
                                ReviewArea::Body => body_body(period, days, before),
                                ReviewArea::Notes => {
                                    super::review_note::note_editor(days).into_element()
                                }
                                ReviewArea::Events => view()
                                    .gap_4()
                                    .children(super::week_review::extension_review(
                                        days,
                                        before,
                                        Some((selection, area)),
                                    ))
                                    .into_element(),
                                ReviewArea::Reading => view()
                                    .gap_4()
                                    .child(super::review_reading::reading_section(
                                        period, back, days, before, currency,
                                    ))
                                    .child(super::review_reading::ask_bar(
                                        period, days, before, currency,
                                    ))
                                    // The same scoped Review contributions participate in
                                    // native fact collection; no extension can author a number.
                                    .children(super::week_review::extension_review(
                                        days,
                                        before,
                                        Some((selection, area)),
                                    ))
                                    .into_element(),
                            }),
                    ),
                ),
        )
}
