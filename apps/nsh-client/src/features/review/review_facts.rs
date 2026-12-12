//! The facts a Review reading may cite: every figure computed here from confirmed records, with
//! the lines that show how. The model sees ids, labels and these exact values, never a record.

use navi_finance::{
    attribution::{self, Outcome},
    currency::Currency,
    review,
};

use crate::{
    features::{
        finance::ledger as finance,
        health::{meals, weights},
        review::review_reading::Fact,
    },
    i18n::{
        catalog::copy,
        money_format::{format, signed},
    },
    infrastructure::clock,
};
use navi_health::{meal::Day, review::Period};

/// The attribution of `days` (a period up to today), or `None` without a
/// ledger. Reads the ledger, holdings and rates, so callers track them.
pub(crate) fn period_outcome(days: &[Day]) -> Option<Outcome> {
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

fn fact(id: &str, label: &str, value: String, lines: Vec<String>) -> Fact {
    Fact {
        id: id.into(),
        label: label.into(),
        value,
        lines,
    }
}

/// An exact one-decimal percentage of `part` over `whole`, in integer arithmetic.
fn percent(part: i64, whole: i64) -> String {
    let tenths = (i128::from(part.abs()) * 1000 + i128::from(whole.abs()) / 2)
        / i128::from(whole.abs().max(1));
    format!("{}.{}%", tenths / 10, tenths % 10)
}

pub(crate) fn span(days: &[Day]) -> Option<(Day, Day)> {
    let first = *days.first()?;
    let last = Day(days.last()?.0.min(clock::today().0));
    (first <= last).then_some((first, last))
}
/// Finance's comparison rule: current periods compare only elapsed days;
/// completed periods compare their full calendar predecessor.
pub(crate) fn comparison_span(period: Period, days: &[Day], before: &[Day]) -> Option<(Day, Day)> {
    let (from, _) = span(days)?;
    let (pf, pt) = span(before)?;
    let full_end = match period {
        Period::Week => from.plus_days(6).0,
        Period::Month => from.0.last_of_month(),
    };
    Some((
        pf,
        Day(review::comparison_end(
            from.0,
            full_end,
            pf.0,
            pt.0,
            clock::today().0,
        )),
    ))
}

pub fn pending(days: &[Day]) -> bool {
    span(days).is_some_and(|(from, to)| crate::extension_host::review_pending(from, to))
}

/// Facts for `days` against the preceding `before`, money in `currency`.
pub fn facts(period: Period, days: &[Day], before: &[Day], currency: Currency) -> Vec<Fact> {
    let mut out = Vec::new();
    let Some((from, to)) = span(days) else {
        return out;
    };
    let entries = finance::transactions_snapshot();
    let money = |v: i64| format(v, currency);
    let spent = review::spending_in(&entries, from.0, to.0, currency);
    if spent.records > 0 {
        out.push(fact(
            "spend",
            copy("Spending", "支出"),
            money(spent.total),
            vec![format!(
                "{} {} ({} {})",
                copy("Confirmed spending", "已确认支出合计"),
                money(spent.total),
                spent.records,
                copy("records", "笔")
            )],
        ));
        if let Some((name, amount)) = spent.categories.first() {
            let label = navi_finance::account::Account::parse(name)
                .map(|a| crate::features::records::record_labels::category_label(&a))
                .unwrap_or_else(|_| name.clone());
            out.push(fact(
                "top_category",
                &format!("{}: {label}", copy("Largest category", "最大支出类别")),
                money(*amount),
                vec![format!("{label} {}", money(*amount))],
            ));
        }
        if let Some((pf, pt)) = comparison_span(period, days, before) {
            let prev = review::spending_in(&entries, pf.0, pt.0, currency);
            if prev.records > 0 && prev.total > 0 {
                let delta = spent.total - prev.total;
                let word = if delta <= 0 {
                    copy("less", "减少")
                } else {
                    copy("more", "增加")
                };
                out.push(fact(
                    "spend_change",
                    copy("Spending vs the previous period", "支出比上一期"),
                    format!("{} {word}", percent(delta, prev.total)),
                    vec![
                        format!(
                            "{} − {} = {}",
                            money(spent.total),
                            money(prev.total),
                            signed(delta, currency)
                        ),
                        format!("÷ {} = {}", money(prev.total), percent(delta, prev.total)),
                    ],
                ));
            }
        }
    }
    let income = review::income_in(&entries, from.0, to.0, currency);
    if income.records > 0 {
        out.push(fact(
            "income",
            copy("Income", "收入"),
            money(income.total),
            vec![format!(
                "{} {}",
                copy("Confirmed income", "已确认收入合计"),
                money(income.total)
            )],
        ));
        if let Ok(flow) = review::cash_flow(&entries, from.0, to.0, currency)
            && flow.kept > 0
        {
            out.push(fact(
                "kept",
                copy("Kept", "留存"),
                money(flow.kept),
                vec![copy("Income − spending − holding buys", "收入 − 支出 − 买入持仓").into()],
            ));
        }
    }
    if let Some(Outcome::Complete(a)) = period_outcome(days) {
        out.push(fact(
            "net_worth_change",
            copy("Net worth change", "净资产变化"),
            signed(a.end - a.start, Currency::CNY),
            vec![
                format!(
                    "{} {}",
                    copy("Income", "收入"),
                    signed(a.income, Currency::CNY)
                ),
                format!(
                    "{} {}",
                    copy("Spending", "支出"),
                    signed(a.spending, Currency::CNY)
                ),
                format!(
                    "{} {}",
                    copy("Investments", "投资"),
                    signed(a.investment, Currency::CNY)
                ),
                format!(
                    "{} {}",
                    copy("Exchange rates", "汇率"),
                    signed(a.exchange, Currency::CNY)
                ),
            ],
        ));
    }
    let history = weights::all();
    if let Some(change) = navi_health::review::weight_change(&history, from, to)
        && let Some(first) = navi_health::weight::records::trend_weight(&history, from)
        && let Some(last) = navi_health::weight::records::trend_weight(&history, to)
    {
        out.push(fact(
            "weight_change",
            copy("Weight trend change", "体重趋势变化"),
            format!(
                "{}{:.1} kg",
                if change < 0.0 { "−" } else { "+" },
                change.abs()
            ),
            vec![
                copy("Trailing seven-calendar-day means at the period's start and end.", "期初和期末各自向前七个自然日的平均体重。").into(),
                format!("{from}: {first:.2} kg → {to}: {last:.2} kg"),
                copy("At least three measured days, including a recent weigh-in, at each endpoint. Missing days are not filled in.", "两端各需至少三个实测日且近期有称重；缺测日期不补值。").into(),
            ],
        ));
    }
    for (id, name, f) in crate::extension_host::facts_for_period(from, to)
        .into_iter()
        .chain(crate::extension_host::event_facts(
            from,
            to,
            days.len() <= 7,
        ))
    {
        let value = match f.unit {
            navi_extensions::FactUnit::CnyMinor => format(f.value, Currency::CNY),
            navi_extensions::FactUnit::Count => f.value.to_string(),
            navi_extensions::FactUnit::Milligrams => format!("{} mg", f.value),
            navi_extensions::FactUnit::MilligramsPerCup => {
                format!("{} mg/{}", f.value, copy("cup", "杯"))
            }
        };
        out.push(fact(
            &format!("ext:{id}.{}", f.id),
            &format!("{} · {name}", f.label),
            value,
            vec![format!(
                "{} {name}",
                copy("Published by the extension", "来自扩展")
            )],
        ));
    }
    let summaries: Vec<_> = days.iter().copied().map(meals::summary).collect();
    let intake = navi_health::review::intake(&summaries);
    if let Some(average) = intake.average {
        out.push(fact(
            "intake_average",
            copy("Average intake on logged days", "有记录日的平均摄入"),
            format!("{:.0} kcal", average.kcal),
            vec![format!(
                "{} {} / {}",
                intake.logged_days,
                copy("logged days of", "天有记录，共"),
                days.len()
            )],
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn percentages_round_exactly_in_integers() {
        assert_eq!(super::percent(-150, 1000), "15.0%");
        assert_eq!(super::percent(1, 3), "33.3%");
        assert_eq!(super::percent(2, 3), "66.7%");
    }
}
