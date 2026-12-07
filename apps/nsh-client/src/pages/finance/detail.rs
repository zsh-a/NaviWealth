//! Read-only saved money record. Editing opens the existing explicit-save form;
//! the receipt always uses the original postings, including split and FX entries.

use navi_finance::journal::{Source, Transaction};
use nsh_core::prelude::*;

use super::{
    form::{Kind, parts},
    panels::Panel,
    rows::{category_label, transaction_title},
};
use crate::{
    data::{clock, meals},
    domain::{format, meal::Day},
    i18n::{catalog::copy, s},
    nav::Route,
    pages::detail_kit,
    presentation::{self, Detail, Link},
    ui::{
        Icon, Type, Typo, color, currency, icon,
        surface::{hairline, row_button},
    },
};

pub(super) fn body(
    entry: Transaction,
    open: Signal<Option<String>>,
    panel: Signal<Panel>,
) -> impl IntoElement {
    let parsed = parts(&entry);
    let source_id = stored(entry.id.clone());
    let sub = parsed
        .as_ref()
        .map(|(kind, own, other, _)| {
            format!(
                "{} · {}",
                currency::account_label(own),
                if *kind == Kind::Transfer {
                    currency::account_label(other)
                } else {
                    category_label(other)
                }
            )
        })
        .unwrap_or_else(|| s().transactions.to_owned());
    let figures: Vec<_> = entry
        .own_postings()
        .map(|p| (currency::signed(p.amount, p.account.currency()), p.amount))
        .collect();
    let date = format!(
        "{} {}",
        s().short_date(Day(entry.at.date())),
        clock::clock_time(entry.at.hour() as u8, entry.at.minute() as u8)
    );
    let source = match &entry.source {
        Source::Manual => copy("Manual record", "手动记录").to_owned(),
        Source::Statement { provider, .. } => format!("{} · {provider}", copy("Statement", "账单")),
        Source::Recognition { model, .. } => {
            format!("{} · {model}", copy("AI recognition", "AI 识别"))
        }
        Source::Extension { id, version } => {
            format!("{} · {id} v{version}", copy("Extension", "扩展"))
        }
        Source::BalanceCheck | Source::Investment { .. } => {
            unreachable!("special records have their own detail")
        }
    };
    let mut facts = Vec::new();
    for p in entry.own_postings() {
        let account = p.account.to_string();
        let label = currency::account_label(&p.account);
        let value = currency::signed(p.amount, p.account.currency());
        facts.push(
            row_button(move || {
                presentation::follow(
                    Detail::Transaction(source_id.with(|id| id.clone())),
                    Link::Page(Route::Account(account.clone())),
                    move || open.set(None),
                );
            })
            .min_h(px(44.0))
            .px_0()
            .gap_2()
            .child(
                text(label)
                    .typo(Type::Subhead)
                    .text_color(color::BODY)
                    .flex_1(),
            )
            .child(
                text(value)
                    .typo(Type::Subhead)
                    .tabular_nums()
                    .text_color(color::INK),
            )
            .child(icon(Icon::ChevronRight, 14.0, color::MUTED))
            .into_element(),
        );
    }
    if let Some((kind, _, other, _)) = &parsed {
        if *kind != Kind::Transfer {
            facts.push(fact(s().category, category_label(other)).into_element());
        }
        facts.push(fact(copy("Type", "类型"), kind.label(s()).to_owned()).into_element());
    } else {
        for p in entry.postings.iter().filter(|p| !p.account.is_cash()) {
            facts.push(
                fact(
                    &category_label(&p.account),
                    currency::signed(p.amount, p.account.currency()),
                )
                .into_element(),
            );
        }
    }
    if !entry.note.trim().is_empty() {
        facts.push(fact(s().transaction_details, entry.note.clone()).into_element());
    }
    let time = i64::from(entry.at.hour()) * 60 + i64::from(entry.at.minute());
    let related: Vec<_> = meals::all()
        .into_iter()
        .filter(|m| {
            let at = clock::zoned(m.logged_at_ms);
            m.day.0 == entry.at.date()
                && at.date() == entry.at.date()
                && (i64::from(at.hour()) * 60 + i64::from(at.minute()) - time).abs() <= 15
        })
        .collect();
    view()
        .gap_3()
        .child(detail_kit::identity(
            Icon::Wallet,
            transaction_title(&entry),
            sub,
        ))
        .children(figures.into_iter().map(|(value, amount)| {
            text(value)
                .typo(Type::Display)
                .tabular_nums()
                .number_of_lines(1)
                .shrink_to_fit(0.75)
                .text_color(
                    if amount > 0 && parsed.as_ref().is_some_and(|p| p.0 == Kind::Income) {
                        color::POSITIVE
                    } else {
                        color::INK
                    },
                )
        }))
        .child(
            text(format!("{date} · {source}"))
                .typo(Type::Subhead)
                .text_color(color::MUTED),
        )
        .child(detail_kit::group(copy("Details", "详情"), divided(facts)))
        .children(record_extensions(entry.id.clone(), open, panel))
        .child((!related.is_empty()).then(|| {
            detail_kit::group(
                copy("Around the same time", "同一时间"),
                divided(
                    related
                        .into_iter()
                        .map(|m| {
                            let title = crate::pages::today::meal_title(&m);
                            let value = format!(
                                "{} · {} {}",
                                clock::time_label(m.logged_at_ms),
                                format::kcal(m.total().kcal),
                                s().kcal
                            );
                            row_button(move || {
                                presentation::follow(
                                    Detail::Transaction(source_id.with(|id| id.clone())),
                                    Link::Detail(Detail::Meal(m.id.clone())),
                                    move || open.set(None),
                                );
                            })
                            .min_h(px(44.0))
                            .px_0()
                            .gap_2()
                            .child(
                                text(title)
                                    .typo(Type::Subhead)
                                    .text_color(color::BODY)
                                    .flex_1(),
                            )
                            .child(text(value).typo(Type::Subhead).text_color(color::INK))
                            .child(icon(Icon::ChevronRight, 14.0, color::MUTED))
                            .into_element()
                        })
                        .collect(),
                ),
            )
        }))
}

pub(super) fn delete_section(
    delete: impl Fn() + 'static,
    asking: Signal<bool>,
) -> impl IntoElement {
    view()
        .gap_1()
        .child(hairline(0.0))
        .child(detail_kit::delete_action(
            || s().delete_transaction.into(),
            move || asking.get(),
            delete,
        ))
        .child(
            text(|| {
                copy(
                    "Deleting recalculates the account balance and net worth. You can undo it.",
                    "删除后账户余额与净资产会一起重新计算，可撤销。",
                )
            })
            .typo(Type::Caption)
            .text_color(color::MUTED)
            .text_center(),
        )
}

fn fact(label: &str, value: String) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .min_h(px(44.0))
        .child(
            text(label.to_owned())
                .typo(Type::Subhead)
                .text_color(color::MUTED)
                .flex_1(),
        )
        .child(
            text(value)
                .typo(Type::Subhead)
                .text_color(color::INK)
                .text_right()
                .flex_shrink(1.0),
        )
}

fn divided(rows: Vec<AnyElement>) -> impl IntoElement {
    view().children(
        rows.into_iter()
            .enumerate()
            .map(|(i, row)| view().child((i > 0).then(|| hairline(0.0))).child(row)),
    )
}

fn record_extensions(
    id: String,
    open: Signal<Option<String>>,
    panel: Signal<Panel>,
) -> Option<AnyElement> {
    #[cfg(feature = "extensions")]
    return Some(crate::ui::extension_surfaces::record_slot(
        navi_extensions::Scope::Record { id: id.clone() },
        move || {
            open.try_get()
                .is_some_and(|selected| selected.as_ref() == Some(&id))
                && panel.try_get() == Some(Panel::Detail)
                && crate::data::finance::transactions_snapshot()
                    .iter()
                    .any(|t| t.id == id)
        },
    ));
    #[cfg(not(feature = "extensions"))]
    {
        let _ = (id, open, panel);
        None
    }
}
