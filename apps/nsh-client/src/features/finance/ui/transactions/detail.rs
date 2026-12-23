//! Read-only saved money record. Editing opens the existing explicit-save form;
//! the receipt always uses the original postings, including split and FX entries.

use navi_finance::journal::{ExpenseType, Source, Transaction};
use nsh_core::prelude::*;

use super::{
    form::{Kind, parts},
    panels::Panel,
    rows::{category_label, transaction_title},
};
use crate::{
    features::finance::ui::currency,
    i18n::{catalog::copy, s},
    infrastructure::clock,
    shell::{
        components::detail_kit::{fact, linked_fact},
        nav::Route,
        presentation,
        presentation::{Detail, Link},
    },
    ui::{
        Btn, Icon, Type, Typo, color,
        surface::{hairline, row_button},
    },
};
use navi_health::meal::Day;

fn channel(key: &str) -> &'static str {
    match key {
        "screen" => copy("Payment screen", "支付页面"),
        "notice" => copy("Payment notification", "支付通知"),
        "sms" => copy("Bank SMS", "银行短信"),
        "ocr" => copy("Screenshot OCR", "截图识别"),
        "shared" => copy("Shared text", "分享文本"),
        "file" => copy("Statement", "账单文件"),
        _ => copy("Payment receipt", "支付凭证"),
    }
}

/// When it happened and where the record came from, under its name.
pub(super) fn subtitle(entry: &Transaction) -> String {
    let date = format!(
        "{} {}",
        s().short_date(Day(entry.at.date())),
        clock::transaction_time(entry)
    );
    let proof = if matches!(entry.source, Source::Statement { .. }) {
        crate::features::finance::ledger::payment_proof(&entry.id)
            .ok()
            .flatten()
    } else {
        None
    };
    let source = match &entry.source {
        Source::Manual => String::new(),
        Source::Statement { provider, .. } => {
            let name = crate::i18n::statement_import::provider_name(provider);
            if let Some(proof) = &proof {
                let mode = match proof.mode.as_str() {
                    "auto" => copy("Auto-posted", "自动入账"),
                    "review" => copy("Reviewed", "人工确认"),
                    _ => copy("Statement import", "账单导入"),
                };
                format!("{mode} · {name}")
            } else if provider == "generic" {
                name
            } else {
                format!("{} · {name}", copy("Statement", "账单"))
            }
        }
        Source::Recognition { .. } => copy("AI recognition", "AI 识别").to_owned(),
        Source::Extension { id, version } => {
            format!("{} · {id} v{version}", copy("Extension", "扩展"))
        }
        Source::BalanceCheck | Source::Investment { .. } => {
            unreachable!("special records have their own detail")
        }
    };
    // An entry the owner typed is the ordinary case and needs no remark.
    if source.is_empty() {
        date
    } else {
        format!("{date} · {source}")
    }
}

pub(super) fn body(
    entry: Transaction,
    open: Signal<Option<String>>,
    panel: Signal<Panel>,
) -> impl IntoElement {
    let parsed = parts(&entry);
    let source_id = stored(entry.id.clone());
    let transfer = parsed.as_ref().is_some_and(|p| p.0 == Kind::Transfer);
    let mut postings = entry.own_postings().collect::<Vec<_>>();
    if transfer {
        postings.sort_by_key(|p| p.amount > 0);
    }
    let proof = if matches!(entry.source, Source::Statement { .. }) {
        crate::features::finance::ledger::payment_proof(&entry.id)
            .ok()
            .flatten()
    } else {
        None
    };
    let mut facts = Vec::new();
    let mut figures = Vec::new();
    for p in &postings {
        let account = p.account.to_string();
        let name = super::rows::selected_account_label(&p.account);
        let amount = currency::signed(p.amount, p.account.currency());
        let follow = move || {
            presentation::follow(
                Detail::Transaction(source_id.with(|id| id.clone())),
                Link::Page(Route::Account(account.clone())),
                move || open.set(None),
            );
        };
        if transfer {
            let direction = if p.amount < 0 {
                s().from_account
            } else {
                s().to_account
            };
            facts.push(
                row_button(follow)
                    .px_0()
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .gap_1()
                            .child(
                                text(format!("{direction} · {name}"))
                                    .typo(Type::Subhead)
                                    .text_color(color::muted()),
                            )
                            .child(currency::headline(amount, Type::Report, color::ink(), 28.0)),
                    )
                    .child(crate::ui::icon(Icon::ChevronRight, 15.0, color::muted()))
                    .into_element(),
            );
        } else {
            figures.push((amount.clone(), p.amount));
            let (label, value) = if postings.len() == 1 {
                (s().own_account.to_owned(), name)
            } else {
                (name, amount)
            };
            facts.push(linked_fact(label, value, follow).into_element());
        }
    }
    if let Some((kind, _, other, _)) = &parsed {
        if *kind != Kind::Transfer && !entry.payee.trim().is_empty() {
            facts.push(fact(s().category, category_label(other)).into_element());
        }
    } else {
        for p in entry.postings.iter().filter(|p| !p.account.is_cash()) {
            facts.push(
                fact(
                    category_label(&p.account),
                    currency::signed(p.amount, p.account.currency()),
                )
                .into_element(),
            );
        }
    }
    if let Some((Kind::Expense, _, _, _)) = &parsed {
        let nature = expense_type_label(entry.expense_type);
        let origin = if entry.category_corrected {
            copy("Corrected", "已修正分类")
        } else if proof.as_ref().is_some_and(|p| p.mode == "auto") {
            copy("Auto-categorized", "自动分类")
        } else if matches!(entry.source, Source::Manual) {
            ""
        } else {
            copy("Confirmed", "已确认分类")
        };
        facts.push(
            fact(
                copy("Spending", "支出性质"),
                if origin.is_empty() {
                    nature.to_owned()
                } else {
                    format!("{nature} · {origin}")
                },
            )
            .into_element(),
        );
        if let Ok(rules) = crate::features::finance::ledger::mapping_rules()
            && let Some(target) = rules.payees.get(&entry.payee)
        {
            let name = entry.payee.clone();
            facts.push(
                linked_fact(
                    copy("Merchant rule", "商户规则").to_owned(),
                    category_label(target),
                    move || {
                        presentation::follow(
                            Detail::Transaction(source_id.with(|v| v.clone())),
                            Link::Page(Route::PaymentRule {
                                provider: None,
                                name: name.clone(),
                            }),
                            move || open.set(None),
                        );
                    },
                )
                .into_element(),
            );
        }
    }
    if let Some(proof) = proof {
        let mut value = channel(&proof.channel).to_string();
        if !proof.method.is_empty() {
            value = format!("{value} · {}", proof.method)
        }
        facts.push(fact(copy("Payment evidence", "支付依据"), value).into_element());
    }
    {
        match crate::features::finance::ledger::linked_receipts(&entry.id) {
            Ok(receipts) => {
                for receipt in receipts {
                    let row = &receipt.rows[0];
                    let mut label =
                        crate::i18n::statement_import::provider_name(receipt.provider.key());
                    let kind = navi_finance::import::receipts::proof::channel(&receipt);
                    if kind == "sms" {
                        label = channel(kind).into();
                    }
                    if row.is_payment_notice() {
                        label.push_str(copy(" · notification time", " · 通知时间"));
                    }
                    let at = row.at;
                    let mut value = format!(
                        "{} {:02}:{:02}:{:02}",
                        s().short_date(Day(at.date())),
                        at.hour(),
                        at.minute(),
                        at.second()
                    );
                    if let Some(method) = &row.payment_method {
                        value = format!("{method} · {value}");
                    }
                    facts.push(fact(label, value).into_element());
                }
            }
            Err(_) => facts.push(
                fact(
                    copy("Linked receipts", "关联凭证"),
                    copy("Unavailable", "暂时无法读取").into(),
                )
                .into_element(),
            ),
        }
    }
    match crate::features::finance::ledger::refund_links(&entry.id) {
        Ok(links) if !links.is_empty() => {
            let journal = crate::features::finance::ledger::transactions_snapshot();
            for (refund, purchase) in links {
                let (label, id) = if entry.id == refund {
                    (copy("Original purchase", "原消费"), purchase)
                } else {
                    (copy("Refund", "关联退款"), refund)
                };
                if let Some(other) = journal.iter().find(|t| t.id == id)
                    && let Some(p) = other.own_postings().next()
                {
                    let value = format!(
                        "{} · {}",
                        s().short_date(Day(other.at.date())),
                        currency::signed(p.amount, p.account.currency())
                    );
                    facts.push(
                        linked_fact(label.into(), value, move || {
                            presentation::follow(
                                Detail::Transaction(source_id.with(|id| id.clone())),
                                Link::Detail(Detail::Transaction(id.clone())),
                                move || open.set(None),
                            )
                        })
                        .into_element(),
                    );
                }
            }
        }
        Err(_) => facts.push(
            fact(
                copy("Linked refunds", "关联退款"),
                copy("Unavailable", "暂时无法读取").into(),
            )
            .into_element(),
        ),
        _ => {}
    }
    if !entry.note.trim().is_empty() {
        facts.push(fact(copy("Note", "备注"), entry.note.clone()).into_element());
    }
    view()
        .gap_3()
        .children(figures.into_iter().map(|(value, amount)| {
            let tint = if amount > 0 && parsed.as_ref().is_some_and(|p| p.0 == Kind::Income) {
                color::positive()
            } else {
                color::ink()
            };
            currency::headline(value, Type::Display, tint, 0.0)
        }))
        .child((!transfer).then(|| hairline(0.0)))
        .child(divided(facts))
        .child(
            Btn::ghost()
                .icon(Icon::Conversation)
                .label(|| copy("Ask about this entry", "问问这笔记录").into())
                .on_press({
                    let lens = crate::features::assistant::studio::Lens::object(
                        "transaction",
                        format!("{} · {}", entry.at.date(), transaction_title(&entry)),
                        entry.id.clone(),
                    );
                    move || {
                        open.set(None);
                        if let Err(err) =
                            crate::features::assistant::ui::ask_context(String::new(), lens.clone())
                        {
                            crate::ui::toast::show_toast(err, None);
                        }
                    }
                })
                .self_start()
                .px_0(),
        )
        .child(record_extensions(entry.id.clone(), open, panel))
}

pub(super) fn expense_type_label(kind: ExpenseType) -> &'static str {
    match kind {
        ExpenseType::Routine => copy("Routine", "日常"),
        ExpenseType::Fixed => copy("Fixed", "固定支出"),
        ExpenseType::OneOff => copy("One-off", "一次性"),
    }
}

fn divided(rows: Vec<AnyElement>) -> impl IntoElement {
    view().children(
        rows.into_iter()
            .enumerate()
            .map(|(i, row)| view().child((i > 0).then(|| hairline(0.0))).child(row)),
    )
}

fn record_extensions(id: String, open: Signal<Option<String>>, panel: Signal<Panel>) -> AnyElement {
    crate::features::extensions::ui::extension_surfaces::record_slot(
        navi_extensions::Scope::Record { id: id.clone() },
        move || {
            open.try_get()
                .is_some_and(|selected| selected.as_ref() == Some(&id))
                && panel.try_get() == Some(Panel::Detail)
                && crate::features::finance::ledger::transactions_snapshot()
                    .iter()
                    .any(|t| t.id == id)
        },
    )
}
