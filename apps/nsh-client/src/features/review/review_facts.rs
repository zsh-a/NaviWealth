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
        review::{review_context::Context, review_reading::Fact},
    },
    i18n::{
        catalog::copy,
        money_format::{format, format_wide, signed},
    },
};
use navi_health::{meal::Day, recognition::Lang, review::Period};

/// The same opening and closing dates as the selected net worth report.
fn period_outcome(
    entries: &[navi_finance::journal::Transaction],
    (from, to): (Day, Day),
) -> Option<Outcome> {
    if entries.is_empty() {
        return None;
    }
    let start = from.plus_days(-1).0;
    let (book, rates) = (finance::holdings_snapshot(), finance::rates_snapshot());
    attribution::attribute(&book, entries, &rates, start, to.0)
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

/// Presentation shared by the native reading and the signed overview.
pub(crate) fn change_label(current: i128, previous: i128, lang: Lang) -> Option<String> {
    use review::RelativeChange::*;
    Some(match (review::relative_change(current, previous)?, lang) {
        (Increase(p), Lang::En) => format!("{p} more"),
        (Decrease(p), Lang::En) => format!("{p} less"),
        (Unchanged, Lang::En) => "unchanged".into(),
        (Increase(p), Lang::Zh) => format!("增加 {p}"),
        (Decrease(p), Lang::Zh) => format!("减少 {p}"),
        (Unchanged, Lang::Zh) => "持平".into(),
    })
}

/// Cite only the dates and currency shown in Review and used for follow-ups.
pub(crate) fn facts(context: Context) -> Vec<Fact> {
    let mut out = Vec::new();
    let (from, to) = context.current;
    let (pf, pt) = context.previous;
    let currency = context.currency;
    let entries = finance::transactions_snapshot();
    let money = |v: i128| format_wide(v, currency);
    let spent = review::flow_in(&entries, from.0, to.0, currency, review::FlowKind::Spending);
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
        let prev = review::flow_in(&entries, pf.0, pt.0, currency, review::FlowKind::Spending);
        if let Some(label) = change_label(spent.total, prev.total, crate::i18n::s().lang) {
            out.push(fact(
                "spend_change",
                copy("Spending vs the previous period", "支出比上一期"),
                label,
                vec![
                    format!("{from} – {to}: {}", money(spent.total)),
                    format!("{pf} – {pt}: {}", money(prev.total)),
                    format!(
                        "({} − {}) ÷ {}",
                        money(spent.total),
                        money(prev.total),
                        money(prev.total)
                    ),
                ],
            ));
        }
    }
    let income = review::flow_in(&entries, from.0, to.0, currency, review::FlowKind::Income);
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
                money(flow.kept.into()),
                vec![copy("Income − spending − holding buys", "收入 − 支出 − 买入持仓").into()],
            ));
        }
    }
    if let Some(Outcome::Complete(a)) = period_outcome(&entries, context.current) {
        out.push(fact(
            "net_worth_change",
            copy("Net worth change", "净资产变化"),
            signed(a.change(), Currency::CNY),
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
                    copy("Opening balances", "期初余额录入"),
                    signed(a.openings, Currency::CNY)
                ),
                format!(
                    "{} {}",
                    copy("Adjustments", "调整"),
                    signed(a.adjustments, Currency::CNY)
                ),
                format!(
                    "{} {}",
                    copy("Exchange rates", "汇率"),
                    signed(a.exchange, Currency::CNY)
                ),
            ],
        ));
        if let Some(label) = change_label(a.end.into(), a.start.into(), crate::i18n::s().lang) {
            out.push(fact(
                "net_worth_relative_change",
                copy("Net worth vs opening", "净资产较期初"),
                label,
                vec![
                    format!("{}: {}", from.plus_days(-1), format(a.start, Currency::CNY)),
                    format!("{to}: {}", format(a.end, Currency::CNY)),
                    format!(
                        "{} ÷ {}",
                        signed(a.change(), Currency::CNY),
                        format(a.start, Currency::CNY)
                    ),
                ],
            ));
        }
    }
    let history = weights::snapshot();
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
            context.period == Period::Week,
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
    for (id, label, (first, last)) in [
        (
            "intake_average",
            copy("Intake per three-meal day", "三餐覆盖日均摄入"),
            context.current,
        ),
        (
            "previous_intake_average",
            copy(
                "Previous intake per three-meal day",
                "对比期三餐覆盖日均摄入",
            ),
            context.previous,
        ),
    ] {
        let summaries: Vec<_> = meals::summaries_between(first, last)
            .into_iter()
            .map(|(_, summary)| summary)
            .collect();
        let intake = navi_health::review::intake(&summaries);
        let days = last.days_since(first) as usize + 1;
        if intake.logged_days > 0 {
            let value = format!(
                "{} / {} / {}",
                intake.three_meal_days,
                intake.logged_days - intake.three_meal_days,
                days - intake.logged_days
            );
            out.push(fact(
                &format!("{id}_coverage"),
                &format!(
                    "{first} – {last} · {}",
                    copy(
                        "Three meals / partial / unlogged days",
                        "三餐覆盖 / 部分 / 未记录天数"
                    )
                ),
                value,
                vec![
                    copy(
                        "Coverage reflects logged meals, not proof of all intake. Do not compare intake unless both periods have three meals logged every day.",
                        "三餐有记录不代表没有漏记。仅两期每天都有三餐记录时比较摄入。",
                    )
                    .into(),
                ],
            ));
        }
        if let Some(average) = intake.three_meal_average {
            let coverage = format!("{}/{}", intake.three_meal_days, days);
            out.push(fact(
                id,
                &format!("{label} ({coverage})"),
                format!("{:.0} kcal", average.kcal.round()),
                vec![
                    format!(
                        "{first} – {last}: {coverage} {}",
                        copy("days with three meals", "天有三餐记录")
                    ),
                    copy(
                        "Partial and missing days are excluded, never counted as zero.",
                        "不计入部分记录日和未记录日，也不按零计算。",
                    )
                    .into(),
                ],
            ));
        }
    }
    match crate::features::dining::report::Snapshot::capture(pf, to) {
        Ok(data) => {
            if let Some(dining) = data.review(context.current, context.previous, currency) {
                for (id, label, period, range) in [
                    (
                        "dining",
                        copy("Linked meal cost", "已关联餐费"),
                        dining.current,
                        context.current,
                    ),
                    (
                        "previous_dining",
                        copy("Previous linked meal cost", "对比期已关联餐费"),
                        dining.previous,
                        context.previous,
                    ),
                ] {
                    let group = period.all;
                    if let Some(mean) = group.mean_minor {
                        let basis = format!(
                            "{} – {} · {}/{} {}",
                            range.0,
                            range.1,
                            group.meals,
                            period.logged_meals,
                            copy("logged meals linked in this currency", "餐关联了该币种付款")
                        );
                        let lines = vec![
                            basis.clone(),
                            copy(
                                "Gross bill ÷ diners, then shared across linked meals by meal date. Not all food spending.",
                                "按用餐日统计，原付款先按人数、再按关联餐食均分，不代表全部餐饮支出。",
                            ).into()
                        ];
                        out.push(fact(
                            id,
                            &format!("{label} · {basis}"),
                            money(group.minor.parse().expect("native dining total")),
                            lines.clone(),
                        ));
                        out.push(fact(
                            &format!("{id}_mean"),
                            &format!("{label} · {}", copy("per meal", "每餐")),
                            money(mean.parse().expect("native dining mean")),
                            lines,
                        ));
                    }
                }
            }
        }
        Err(error) => log::warn!("review: linked meal totals unavailable: {error}"),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_and_overview_use_the_same_localized_direction() {
        assert_eq!(
            change_label(10, 30, Lang::En).as_deref(),
            Some("66.7% less")
        );
        assert_eq!(
            change_label(50, 30, Lang::Zh).as_deref(),
            Some("增加 66.7%")
        );
        assert_eq!(change_label(30, 30, Lang::Zh).as_deref(), Some("持平"));
        assert_eq!(change_label(30, 30, Lang::En).as_deref(), Some("unchanged"));
        assert_eq!(change_label(30, 0, Lang::En), None);
    }
}
