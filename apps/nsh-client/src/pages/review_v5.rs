//! Native Review workflows opened for an explicitly scoped selection.

use navi_finance::currency::Currency;
use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

use super::parts::{status_bar, top_bar};
use crate::{
    data::{clock, finance, weights},
    domain::{meal::Day, review::Period},
    i18n::{catalog::copy, s},
    nav,
    ui::{Type, Typo, color, space},
};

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
