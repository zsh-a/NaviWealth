//! The month's cash flow on Review (V5, authorized 2026-12-05): income sources flow into the
//! month and out to spending categories, holding buys and what was kept; when spending and buys
//! exceed income, drawing on savings appears as a source. Exact minor units from confirmed
//! records (`navi_finance::review::cash_flow`); both sides add up to the same total.

use navi_finance::{account::Account, currency::Currency, review};
use nsh_core::prelude::*;

use crate::{
    data::{clock, finance},
    domain::{meal::Day, review::Period},
    i18n::catalog::copy,
    ui::{
        Typo,
        currency::format,
        sankey::{Column, Link, Node, Side, sankey},
        surface::section_header,
        theme::{Type, color},
    },
};

fn category(name: &str) -> String {
    Account::parse(name)
        .map(|a| crate::pages::finance::rows::category_label(&a))
        .unwrap_or_else(|_| name.to_owned())
}

/// The section for `days` in `currency`: the Sankey for a month, a link to it for a week.
pub fn cash_flow_section(
    period: Signal<Period>,
    days: Memo<Vec<Day>>,
    currency: Signal<Currency>,
) -> impl IntoElement {
    let focus = signal(None::<String>);
    dynamic(move || {
        if period.get() != Period::Month {
            return crate::ui::Btn::ghost()
                .label(|| copy("Where money went, by month", "资金流向按月查看").into())
                .on_press(move || period.set(Period::Month))
                .into_element();
        }
        let days = days.get();
        let (from, to) = (days[0], Day(days[days.len() - 1].0.min(clock::today().0)));
        let currency = currency.get();
        let flow = review::cash_flow(&finance::transactions_snapshot(), from.0, to.0, currency);
        untracked(move || match flow {
            Ok(flow) => figure(flow, currency, focus),
            Err(_) => view()
                .gap_2()
                .child(section_header(
                    || SharedString::from(copy("Where this month's money went", "本月资金流向")),
                    None,
                ))
                .child(
                    text(copy(
                        "Cash flow is unavailable: amount exceeds its supported range.",
                        "资金流向暂不可用：金额超出支持范围。",
                    ))
                    .typo(Type::Subhead)
                    .text_color(color::CAUTION),
                )
                .into_element(),
        })
    })
}

fn figure(flow: review::CashFlow, currency: Currency, focus: Signal<Option<String>>) -> AnyElement {
    if flow.is_empty() {
        return view().into_element();
    }
    let money = |v: i64| format(v, currency);
    let total = flow.total();
    let ramp = color::ALLOCATION;
    let mut sources: Vec<Node> = flow
        .sources
        .iter()
        .enumerate()
        .map(|(i, (name, v))| Node {
            key: format!("s{i}"),
            label: category(name),
            sub: Some(money(*v)),
            value: *v,
            tint: ramp[0],
            pressable: true,
        })
        .collect();
    if flow.drawn > 0 {
        sources.push(Node {
            key: "drawn".into(),
            label: copy("From savings", "动用结余").into(),
            sub: Some(money(flow.drawn)),
            value: flow.drawn,
            tint: color::CAUTION,
            pressable: true,
        });
    }
    let mut uses: Vec<Node> = flow
        .uses
        .iter()
        .enumerate()
        .map(|(i, (name, v))| Node {
            key: format!("u{i}"),
            label: category(name),
            sub: Some(money(*v)),
            value: *v,
            tint: ramp[2],
            pressable: true,
        })
        .collect();
    if flow.buys > 0 {
        uses.push(Node {
            key: "buys".into(),
            label: copy("Holding buys", "买入持仓").into(),
            sub: Some(money(flow.buys)),
            value: flow.buys,
            tint: ramp[1],
            pressable: true,
        });
    }
    if flow.kept > 0 {
        uses.push(Node {
            key: "kept".into(),
            label: copy("Kept", "留存").into(),
            sub: Some(money(flow.kept)),
            value: flow.kept,
            tint: color::POSITIVE,
            pressable: true,
        });
    }
    let links: Vec<Link> = sources
        .iter()
        .enumerate()
        .map(|(i, n)| Link {
            from: (0, i),
            to: (1, 0),
            value: n.value,
            tint: n.tint,
        })
        .chain(uses.iter().enumerate().map(|(i, n)| Link {
            from: (1, 0),
            to: (2, i),
            value: n.value,
            tint: n.tint,
        }))
        .collect();
    let income: i64 = flow.sources.iter().map(|(_, v)| v).sum();
    let summary = if flow.drawn > 0 {
        format!(
            "{} {}",
            copy("Spending and buys exceeded income by", "支出与买入超过收入"),
            money(flow.drawn)
        )
    } else {
        format!(
            "{} {} · {} {}",
            copy("Income", "收入"),
            money(income),
            copy("kept", "留存"),
            money(flow.kept)
        )
    };
    let columns = vec![
        Column {
            x: 0.30,
            side: Side::Left,
            nodes: sources,
        },
        Column {
            x: 0.48,
            side: Side::Top,
            nodes: vec![Node {
                key: "month".into(),
                label: copy("This month", "本月").into(),
                sub: None,
                value: total,
                tint: color::ACCENT,
                pressable: false,
            }],
        },
        Column {
            x: 0.66,
            side: Side::Right,
            nodes: uses,
        },
    ];
    view()
        .test_id("cash-flow")
        .gap_2()
        .child(section_header(
            || SharedString::from(copy("Where this month's money went", "本月资金流向")),
            None,
        ))
        .child(
            text(summary.clone())
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(if flow.drawn > 0 {
                    color::CAUTION
                } else {
                    color::BODY
                }),
        )
        .child(sankey(columns, links, focus, summary, None))
        .child(
            text(|| {
                copy(
                    "From confirmed income, spending and trades; transfers are not counted. Tap an item to highlight it.",
                    "来自已确认的收支与交易记录；转账不计入。点一项突出它的来去。",
                )
            })
            .typo(Type::Caption)
            .text_color(color::MUTED),
        )
        .into_element()
}
