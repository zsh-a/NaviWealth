//! Keep the conversation compact. Recheck the report before showing any
//! breakdown; changing a scenario never writes to the ledger.
use super::*;
use crate::ui::{
    segmented::{Segment, segmented},
    sheet::{SheetMode, retained, sheet_header, task_sheet},
};

pub(super) fn stale(request: Request, close: impl Fn() + Copy + 'static) -> impl IntoElement {
    view()
        .child(note(
            copy(
                "Source records no longer match this report.",
                "报告生成后，相关记录已变化。",
            )
            .into(),
        ))
        .child(action(
            copy("Recalculate", "重新计算").into(),
            move || {
                close();
                show(work::local_report(request.clone()))
            },
        ))
}

fn line(label: String) -> impl IntoElement {
    text(label)
        .typo(Type::Body)
        .tabular_nums()
        .text_color(color::ink())
}

fn scenario(details: work::Explanation, req: Request) -> impl IntoElement {
    let selected = signal(req.reduce_percent.unwrap_or(20));
    let mut values = vec![10, 20, 30];
    if !values.contains(&selected.get_untracked()) {
        values.push(selected.get_untracked());
        values.sort_unstable();
    }
    let choices = values
        .into_iter()
        .map(|pct| Segment::new(pct, move || format!("{pct}%").into()))
        .collect();
    view()
        .gap_2()
        .child(heading(copy("What if I spent less?", "如果少花一点")))
        .child(note(
            copy(
                "Reduce matching purchases only. Refunds and saved records stay unchanged.",
                "只减少当前范围内的正支出，退款不变。不会修改账本。",
            )
            .into(),
        ))
        .child(segmented(
            choices,
            move || selected.get(),
            move |p| selected.set(p),
        ))
        .child(dynamic(move || {
            let pct = selected.get();
            view()
                .gap_1()
                .child(details.scenario(&req, pct).map(line))
                .child(details.budget_left(&req, pct).map(note))
        }))
}

fn body(
    report: &Report,
    details: work::Explanation,
    close: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let req = &report.request;
    let mut section = view()
        .gap_3()
        .child(note(details.quality.clone()))
        .child(details.trend.clone().map(line));
    if let Some(parts) = details.changes(req) {
        let delta = i128::from(report.now.value) - i128::from(report.before.value);
        let method = copy(
            "Count uses the previous average. The remaining change in purchases reflects the average payment.",
            "按上期单笔均额计算笔数影响，其余正支出变化归入单笔均额。",
        );
        section = section
            .child(heading(copy("Change in net spending", "净支出变化")))
            .child(
                text(crate::domain::money_format::format_wide(
                    delta,
                    req.currency,
                ))
                .typo(Type::Title)
                .tabular_nums()
                .text_color(color::ink()),
            )
            .children(parts.map(line))
            .child(note(method.into()));
    } else if !req.group.health() {
        section = section.child(note(
            copy(
                "Both periods need positive purchases to compare frequency and average size.",
                "两期都需要有正支出，才能拆解笔数和单笔均额的影响。",
            )
            .into(),
        ));
    }
    if !details.contributors.is_empty() {
        section = section
            .child(hairline(0.))
            .child(heading(copy(
                "Contributions to the change",
                "各项对变化的贡献",
            )))
            .children(details.contributors.iter().cloned().map(line));
    }
    if let Some(large) = details.outliers(req) {
        section = section.child(line(large)).child(note(
            copy(
                "Large: at least three times the previous median and 50 currency units above it.",
                "大额标准：至少为上期中位数的三倍，且高出至少 50 个货币单位。",
            )
            .into(),
        ));
    }
    if !details.recurring.is_empty() {
        section = section.child(hairline(0.)).child(heading(copy("Possible recurring payments","可能的周期扣款")))
            .child(note(copy("Same payee and amount across both periods, at weekly or monthly intervals. Check before treating as a subscription.",
                "在两期记录中查找同商家、同金额的每周或每月扣款。是否订阅仍需核实。").into()))
            .children(details.recurring.iter().cloned().map(line));
    }
    if !details.repeats.is_empty() {
        section = section
            .child(hairline(0.))
            .child(heading(copy("Same-day matches", "同日同额记录")))
            .child(note(
                copy(
                    "Same payee and amount. Review before treating them as duplicates.",
                    "商家和金额相同，可能是多次消费。点日期核对记录。",
                )
                .into(),
            ));
        for (day, label) in &details.repeats {
            let day = *day;
            section = section.child(
                row_button(move || {
                    close();
                    nav::open_records_day(day, nav::RecordsFocus::All);
                })
                .px_0()
                .min_h(px(48.))
                .child(line(format!("{day} · {label}"))),
            );
        }
    }
    if details.scenario(req, 20).is_some() {
        section = section
            .child(hairline(0.))
            .child(scenario(details, req.clone()));
    }
    section
}

pub(super) fn button(report: Stored<Report>, health: bool) -> impl IntoElement {
    let opened = signal(false);
    let close = move || opened.set(false);
    let title = if health {
        copy("Trend and coverage", "趋势与记录覆盖")
    } else {
        copy("Spending breakdown", "支出拆解与模拟")
    };
    view()
        .child(
            row_button(move || opened.set(true))
                .test_id("explain-report")
                .min_h(px(48.))
                .px_0()
                .gap_2()
                .child(icon(Icon::Chart, 16., color::accent_ink()))
                .child(
                    text(title)
                        .typo(Type::Callout)
                        .text_color(color::accent_ink())
                        .flex_1(),
                )
                .child(icon(Icon::ChevronRight, 15., color::muted())),
        )
        .child(retained(
            move || opened.get().then_some(()),
            move |_| {
                let content = dynamic(move || {
                    report.with(|r| match r.explanation() {
                        Some(details) => body(r, details, close).into_element(),
                        None => stale(r.request.clone(), close).into_element(),
                    })
                });
                task_sheet(
                    move || opened.get(),
                    close,
                    || SheetMode::Detail,
                    sheet_header(move || title.into(), None, || s().close.into(), close),
                    content,
                    view(),
                )
                .into_element()
            },
        ))
}
