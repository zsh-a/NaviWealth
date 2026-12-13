//! Ledger rows and labels shared by Today, Records, Review, Assets and
//! capture: category names, transaction titles and the transaction row.

use navi_finance::{
    account::{Account, AccountPurpose},
    currency::Currency,
    journal::{Source, Transaction},
};
use nsh_core::prelude::*;

use super::form::*;
pub(crate) use crate::features::records::record_labels::{category_label, transaction_title};
use crate::{
    features::finance::ledger as finance,
    i18n::s,
    infrastructure::clock,
    ui::{Type, Typo, color, surface::row_button},
};

fn account_type(account: &Account) -> &'static str {
    crate::features::finance::ui::account_purpose::description(
        account,
        finance::account_purpose(account),
    )
}

/// Selected values stay compact, with their type added for names shared by a card and a wallet.
pub(crate) fn selected_account_label(account: &Account) -> String {
    let label = crate::features::finance::ui::currency::account_label(account);
    if finance::accounts_snapshot().iter().any(|other| {
        other.is_cash()
            && other.name() == account.name()
            && other.currency() == account.currency()
            && other.kind() != account.kind()
    }) {
        format!("{label} · {}", account_type(account))
    } else {
        label
    }
}

pub(crate) fn account_option(
    account: Account,
    selected: bool,
    choose: impl Fn(&Account) + 'static,
) -> impl IntoElement {
    let purpose = finance::account_purpose(&account);
    account_option_with_purpose(account, purpose, selected, choose)
}

pub(crate) fn account_option_with_purpose(
    account: Account,
    purpose: Option<AccountPurpose>,
    selected: bool,
    choose: impl Fn(&Account) + 'static,
) -> impl IntoElement {
    let name = account.name().to_owned();
    let detail = format!(
        "{} · {}",
        crate::features::finance::ui::account_purpose::description(&account, purpose),
        account.currency()
    );
    row_button(move || choose(&account))
        .accessibility_label(Some(format!("{name}, {detail}").into()))
        .selected(selected)
        .rounded(px(crate::ui::radius::FIELD))
        .style_when(move || selected, |s| s.bg(color::accent_soft()))
        .px_2()
        .min_h(px(56.0))
        .py_2()
        .gap_2()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap_1()
                .child(text(name).typo(Type::Body).text_color(color::ink()))
                .child(text(detail).typo(Type::Subhead).text_color(color::muted())),
        )
        .child(selected.then(|| crate::ui::icon(crate::ui::Icon::Check, 18.0, color::accent_ink())))
}

/// A ledger row for Today and Records. Transfers explicitly say Transfer and
/// never acquire a spending sign merely because money leaves one own account.
pub fn transaction_row(
    t: Transaction,
    _leading: f32,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let investment = matches!(t.source, Source::Investment { .. });
    let system_record = crate::features::finance::ui::assets::balance_title(&t).is_some();
    let investment_cash = match &t.source {
        Source::Investment { trade_id } => finance::holdings_snapshot()
            .trades
            .iter()
            .find(|trade| trade.id == *trade_id)
            .and_then(|trade| trade.cash.clone()),
        _ => None,
    };
    let parsed = if investment { None } else { parts(&t) };
    let amount = parsed
        .as_ref()
        .map(|p| {
            format!(
                "{}{}",
                match p.0 {
                    Kind::Expense => "−",
                    Kind::Income => "+",
                    Kind::Transfer => "",
                },
                crate::features::finance::ui::currency::grouped(p.3)
            )
        })
        .unwrap_or_else(|| {
            if let Some(cash) = &investment_cash {
                return crate::features::finance::ui::currency::grouped(
                    t.postings
                        .iter()
                        .find(|p| p.account == *cash)
                        .map_or(0, |p| p.amount),
                );
            }
            t.own_postings()
                .next()
                .map(|p| crate::features::finance::ui::currency::grouped(p.amount))
                .unwrap_or_else(|| "—".into())
        });
    let kind = parsed.as_ref().map_or_else(
        || crate::features::finance::ui::assets::balance_title(&t).unwrap_or(s().transactions),
        |p| p.0.label(s()),
    );
    let accounts = parsed
        .as_ref()
        .map(|p| {
            if p.0 == Kind::Transfer {
                format!(
                    "{} → {}",
                    crate::features::finance::ui::currency::account_label(&p.1),
                    crate::features::finance::ui::currency::account_label(&p.2)
                )
            } else {
                p.1.name().to_owned()
            }
        })
        .unwrap_or_else(|| {
            if investment {
                return investment_cash
                    .as_ref()
                    .map(|account| account.name().to_owned())
                    .unwrap_or_else(|| s().opening_holding.to_owned());
            }
            t.own_postings()
                .next()
                .map(|p| p.account.name().to_owned())
                .unwrap_or_default()
        });
    let time = clock::clock_time(t.at.hour() as u8, t.at.minute() as u8);
    let transfer = parsed.as_ref().is_some_and(|p| p.0 == Kind::Transfer);
    // The amount's sign and the leading icon already say "spending"; the
    // account leads so narrow rows truncate the time, not the account.
    let expense = parsed.as_ref().is_some_and(|p| p.0 == Kind::Expense);
    let (title, sub, spoken_sub) = if transfer {
        let payee = t.payee.trim();
        let sub = if payee.is_empty() || payee == kind {
            format!("{kind} · {time}")
        } else {
            format!("{kind} · {time} · {payee}")
        };
        (accounts, sub.clone(), sub)
    } else if expense {
        (
            transaction_title(&t),
            accounts.clone(),
            format!("{kind} · {accounts} · {time}"),
        )
    } else {
        let sub = format!("{kind} · {accounts}");
        (
            transaction_title(&t),
            sub,
            format!("{kind} · {accounts} · {time}"),
        )
    };
    let currency = parsed
        .as_ref()
        .map(|p| p.1.currency())
        .or_else(|| investment_cash.as_ref().map(|a| a.currency()))
        .or_else(|| t.own_postings().next().map(|p| p.account.currency()))
        .unwrap_or(Currency::CNY);
    let accessibility = format!(
        "{title}, {}, {spoken_sub}",
        crate::features::finance::ui::currency::decorate(&amount, currency)
    );
    // Keep the amount with its native currency on one baseline when it
    // fits. Larger system text moves it below the record's metadata.
    let amount_chars = amount.len();
    let stacked = move || font_scale() > 1.2 || window().width.0 < 360.0 || amount_chars > 12;
    let inline_amount = amount.clone();
    let amount_style = if system_record {
        Type::Body
    } else {
        Type::Headline
    };
    let title_style = if system_record {
        Type::Callout
    } else {
        Type::Headline
    };
    let tint = if system_record {
        color::muted()
    } else {
        color::ink()
    };
    row_button(on_press)
        .mx(px(-crate::shell::components::rows::PRESS_BLEED))
        .px(px(
            crate::shell::components::rows::INSET + crate::shell::components::rows::PRESS_BLEED
        ))
        .py(px(if system_record { 8.0 } else { 10.0 }))
        .rounded(px(crate::ui::radius::FIELD))
        .min_h(px(if system_record { 60.0 } else { 72.0 }))
        .gap(px(14.0))
        .accessibility_label(move || Some(accessibility.clone().into()))
        .child(crate::shell::components::rows::time_marker(time.clone()))
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(3.0))
                .child(
                    text(title)
                        .typo(title_style)
                        .text_color(tint)
                        .number_of_lines(if transfer { 2 } else { 1 }),
                )
                .child(
                    text(sub)
                        .typo(Type::Subhead)
                        .tabular_nums()
                        .text_color(color::muted())
                        .number_of_lines(1),
                )
                .child(when(stacked, move || {
                    crate::features::finance::ui::currency::amount(
                        amount.clone(),
                        currency,
                        amount_style,
                        tint,
                    )
                })),
        )
        .child(when(
            move || !stacked(),
            move || {
                crate::features::finance::ui::currency::amount(
                    inline_amount.clone(),
                    currency,
                    amount_style,
                    tint,
                )
                .justify_end()
                .max_w(px(156.0))
            },
        ))
}
