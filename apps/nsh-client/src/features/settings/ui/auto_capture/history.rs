//! Reconciliation is local account history, independent of diagnostic retention.
use super::{
    Btn, Icon, Type, Typo, clock, color, copy, hairline, nav, settings_kit, statement_import,
};
use crate::{
    features::finance::{ledger, ui::transactions},
    infrastructure::database,
    ui::compact,
};
use navi_finance::import::audit::history::{self, Difference, Reason, Reconciliation};
use nsh_core::prelude::*;

#[derive(Clone, Copy, PartialEq)]
struct Page {
    count: usize,
    expanded: Option<i64>,
    differences: usize,
    uncaptured: bool,
}

pub(super) fn section() -> impl IntoElement {
    let page = signal(Page {
        count: 4,
        expanded: None,
        differences: 12,
        uncaptured: false,
    });
    let results = signal(None);
    let generation = std::rc::Rc::new(std::cell::Cell::new(0u64));
    effect(move || {
        if !matches!(nav::open().last(), Some(nav::Route::AutoCaptureSettings)) {
            return;
        }
        let current = page.get();
        ledger::transactions_snapshot();
        statement_import::generation();
        let request = generation.get() + 1;
        generation.set(request);
        let generation = generation.clone();
        spawn(async move {
            let result = database::read(move |c| {
                history::recent(c, current.count + 1, current.expanded, current.differences)
                    .map_err(|err| err.to_string())
            })
            .await;
            if generation.get() == request {
                results.try_set(Some((current, result)));
            }
        });
    });
    settings_kit::section(
        || copy("Reconciliation history", "账单核对历史"),
        dynamic(move || {
            let Some((current, result)) = results.get() else {
                return view().py_3().child(super::note(|| {
                    copy("Checking the ledger…", "正在核对账本…")
                }));
            };
            let Ok(mut records) = result else {
                return view().py_3().child(super::note(|| {
                    copy("Could not load reconciliations.", "暂时无法读取核对历史。")
                }));
            };
            if records.is_empty() {
                return view().py_3().child(super::note(|| copy(
                    "Save a comparison when reviewing a complete statement to see how many purchases had a captured receipt.",
                    "导入完整账单时，在「查看差异」中保存核对结果，即可查看哪些支出有采集凭证。",
                )));
            }
            let more = records.len() > current.count;
            records.truncate(current.count);
            let mut list = view().overflow_hidden();
            for (index, record) in records.into_iter().enumerate() {
                if index > 0 {
                    list = list.child(hairline(0.0));
                }
                let expanded = current.expanded == Some(record.id);
                list = list.child(comparison(record, expanded, current.uncaptured, page));
            }
            list.child(more.then(|| {
                Btn::inline()
                    .label(|| copy("Older reconciliations", "更早的核对结果").into())
                    .on_press(move || page.update(|p| p.count += 4))
            }))
        }),
    )
}

fn comparison(
    record: Reconciliation,
    expanded: bool,
    uncaptured: bool,
    page: Signal<Page>,
) -> impl IntoElement {
    let id = record.id;
    let provider = crate::i18n::statement_import::provider_name(&record.provider);
    let period = if record.first == record.last {
        record.first.to_string()
    } else {
        format!("{} – {}", record.first, record.last)
    };
    let status = if record.outstanding == 0 {
        copy("No differences", "已核平").to_owned()
    } else {
        format!("{} {}", copy("To check", "待核对"), record.outstanding)
    };
    let coverage = if record.expenses == 0 {
        copy("No purchases", "无支出").to_owned()
    } else {
        format!(
            "{} {}/{}",
            copy("Captured purchases", "支出采集覆盖"),
            record.captured,
            record.expenses
        )
    };
    let row = compact::row(move || {
        page.update(|p| {
            p.expanded = (!expanded).then_some(id);
            p.differences = 12;
            p.uncaptured = false;
        })
    })
    .expanded(move || Some(expanded))
    .child(
        view()
            .flex_1()
            .min_w(px(0.))
            .gap_1()
            .child(
                text(format!("{provider} · {}", record.account.name()))
                    .typo(Type::Callout)
                    .text_color(color::ink()),
            )
            .child(text(period).typo(Type::Subhead).text_color(color::muted()))
            .child(
                text(format!("{coverage} · {status}"))
                    .typo(Type::Subhead)
                    .text_color(if record.outstanding > 0 {
                        color::caution()
                    } else {
                        color::body()
                    }),
            ),
    )
    .child(crate::ui::icon(
        if expanded {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        },
        15.,
        color::faint(),
    ));
    let mut body = view().child(row);
    if expanded {
        let saved = clock::zoned(record.checked * 1000);
        let mut details = view().pb_3().gap_2().child(
            text(format!(
                "{} {:02}:{:02} · {} {}/{}",
                saved.date(),
                saved.hour(),
                saved.minute(),
                copy("Matched when checked", "核对时匹配"),
                record.matched_then,
                record.total
            ))
            .typo(Type::Subhead)
            .text_color(color::body()),
        );
        if record.expenses > 0 {
            details = details.child(super::note(|| {
                copy(
                    "Coverage counts purchases with screen, notification or SMS evidence at the time of the check.",
                    "只统计核对时有支付页面、通知或短信采集凭证的支出。",
                )
            }));
        }
        if record.changed {
            details = details.child(
                text(copy(
                    "Ledger changed since this check. Differences reflect the current ledger.",
                    "核对后账本有变化，差异已按当前账本更新。",
                ))
                .typo(Type::Subhead)
                .text_color(color::body()),
            );
        }
        let gaps = record.expenses - record.captured;
        if gaps > 0 {
            let title = if uncaptured {
                copy("Show ledger differences", "查看账本差异").to_owned()
            } else {
                format!(
                    "{} · {gaps}",
                    copy("Purchases without capture evidence", "无采集凭证的支出")
                )
            };
            details = details.child(Btn::inline().label(move || title.clone().into()).on_press(
                move || {
                    page.update(|p| {
                        p.uncaptured = !uncaptured;
                        p.differences = 12;
                    })
                },
            ));
        }
        let (items, total) = if uncaptured {
            (record.uncaptured, gaps)
        } else {
            (record.differences, record.outstanding)
        };
        let more = items.len() < total;
        for difference in items {
            details = details.child(difference_row(difference, record.account.currency().code()));
        }
        body = body.child(details.child(more.then(|| {
            Btn::inline()
                .label(|| copy("Show more", "查看更多").into())
                .on_press(move || page.update(|p| p.differences += 12))
        })));
    }
    body
}

fn difference_row(item: Difference, currency: &str) -> impl IntoElement {
    let issue = match item.reason {
        Reason::Unmatched => copy("Unmatched · View day", "未匹配 · 查看当天"),
        Reason::Different => copy("Account, date or amount differs", "账户、日期或金额不符"),
        Reason::LedgerOnly => copy("Only in ledger", "仅在账本中"),
        Reason::NoCapture if item.transaction.is_some() => {
            copy("No capture evidence · View record", "无采集凭证 · 查看记录")
        }
        Reason::NoCapture => copy("No capture evidence · View day", "无采集凭证 · 查看当天"),
    };
    compact::row(move || {
        if let Some(id) = &item.transaction {
            transactions::open_record(id.clone());
        } else {
            nav::open_records_day(
                navi_health::meal::Day(item.day),
                nav::RecordsFocus::Transactions,
            );
        }
    })
    .child(
        view()
            .flex_1()
            .min_w(px(0.))
            .gap_1()
            .child(
                text(format!(
                    "{} · {currency} {}",
                    item.name,
                    navi_finance::money::format(item.amount)
                ))
                .typo(Type::Callout)
                .text_color(color::ink()),
            )
            .child(
                text(format!("{} · {issue}", item.day))
                    .typo(Type::Subhead)
                    .text_color(color::muted()),
            ),
    )
    .child(crate::ui::icon(Icon::ChevronRight, 15., color::faint()))
}
