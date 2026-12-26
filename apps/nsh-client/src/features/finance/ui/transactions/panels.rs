//! The editor's secondary panels, each replacing the sheet body: account
//! and category choices, a new account, the calendar and details.

use navi_finance::{
    account::{Account, AccountKind, AccountPurpose},
    currency::Currency,
};
use nsh_core::prelude::*;

use super::{form::*, rows::*};
use crate::{
    features::finance::ledger as finance,
    i18n::s,
    ui::{
        Btn, Type, Typo, color,
        field::{choice_row, field, filter_matches, inline_text, list_filter},
        surface::row_button,
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Panel {
    Detail,
    Main,
    Own,
    Other,
    Category,
    Nature,
    Date,
    Details,
}

fn account_fields(form: Form, destination: bool) -> (Own, Option<Account>) {
    if destination {
        (form.other, form.own.account())
    } else {
        (
            form.own,
            (form.kind.get() == Kind::Transfer)
                .then(|| form.other.account())
                .flatten(),
        )
    }
}

pub(super) fn accounts_panel(
    form: Form,
    panel: Signal<Panel>,
    other: bool,
    incoming: bool,
) -> impl IntoElement {
    let (own, excluded) = account_fields(form, other);
    let accounts: Vec<_> = crate::features::finance::ui::account_purpose::daily_accounts()
        .into_iter()
        .filter(|a| a.is_cash() && Some(a) != excluded.as_ref())
        .collect();
    let (query, filter) = list_filter(accounts.len());
    view()
        .gap_1()
        .child(filter)
        .children(accounts.into_iter().map(move |a| {
            let chosen = own.account().as_ref() == Some(&a);
            let key = (
                crate::features::finance::ui::currency::account_label(&a),
                a.to_string(),
            );
            when(
                move || query.with(|q| filter_matches(q, &[&key.0, &key.1])),
                move || {
                    account_option(a.clone(), chosen, move |a| {
                        if incoming
                            && !other
                            && let Some(to) = form.other.account()
                        {
                            let from = own.account();
                            let was_foreign = from
                                .as_ref()
                                .is_some_and(|old| old.currency() != to.currency());
                            if a.currency() != to.currency() && !was_foreign {
                                form.received.set(form.amount.get_untracked());
                                form.amount.set(String::new());
                            } else if a.currency() == to.currency() && was_foreign {
                                form.amount.set(form.received.get_untracked());
                                form.received.set(String::new());
                            }
                        }
                        own.selected.set(a.to_string());
                        panel.set(Panel::Main);
                    })
                },
            )
        }))
        .child(
            (form.kind.get() == Kind::Transfer
                && own.account().zip(excluded).is_some_and(|(a, b)| {
                    a != b
                        && !finance::archived_accounts().contains(&a)
                        && !finance::archived_accounts().contains(&b)
                }))
            .then(|| {
                Btn::ghost()
                    .icon(crate::ui::Icon::Swap)
                    .label(|| crate::i18n::catalog::copy("Swap accounts", "交换账户").into())
                    .on_press(move || {
                        form.swap_accounts();
                        panel.set(Panel::Main);
                    })
            }),
        )
}

/// Opens the six purpose choices in the running account draft, preserving its other fields.
pub(crate) fn purpose_field(purpose: Signal<AccountPurpose>) -> impl IntoElement {
    let expanded = signal(false);
    let value = move || crate::features::finance::ui::account_purpose::label(purpose.get());
    nsh_base::collapsible()
        .open(expanded)
        .child(
            row_button(move || {
                dismiss_keyboard();
                expanded.update(|open| *open = !*open);
            })
            .accessibility_label(move || Some(format!("{}, {}", s().account_type, value()).into()))
            .expanded(move || Some(expanded.get()))
            .px_0()
            .min_h(px(crate::ui::compact::ROW))
            .border_b(px(1.0))
            .border_color(color::line())
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .style_when(
                        || window().width.0 / font_scale() < 350.0,
                        |s| s.flex_col().items_start().gap_1(),
                    )
                    .child(
                        text(|| s().account_type)
                            .typo(Type::Body)
                            .text_color(color::muted()),
                    )
                    .child(
                        text(value)
                            .typo(Type::Body)
                            .text_color(color::ink())
                            .flex_shrink_1(),
                    ),
            )
            .child(crate::ui::surface::disclosure_chevron(expanded)),
        )
        .content(dynamic(move || {
            crate::features::finance::ui::account_purpose::picker(
                Some(purpose.get()),
                None,
                move |p| {
                    purpose.set(p);
                    expanded.set(false);
                },
            )
        }))
}

/// Expense or income categories in the own account's currency.
pub(super) fn category_panel(form: Form, panel: Signal<Panel>) -> View {
    let categories: Vec<_> = finance::accounts_snapshot()
        .iter()
        .filter(|a| {
            a.kind()
                == if form.kind.get() == Kind::Income {
                    AccountKind::Income
                } else {
                    AccountKind::Expenses
                }
        })
        .map(|a| a.in_currency(form.own.account().map_or(Currency::CNY, |a| a.currency())))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let (query, filter) = list_filter(categories.len());
    view()
        .gap_1()
        .child(filter)
        .children(categories.into_iter().map(move |a| {
            let name = category_label(&a);
            let chosen = form.category.get() == a.as_str();
            let key = (name.clone(), a.to_string());
            when(
                move || query.with(|q| filter_matches(q, &[&key.0, &key.1])),
                move || {
                    let a = a.clone();
                    crate::ui::compact::option(name.clone(), chosen, move || {
                        form.category.set(a.to_string());
                        panel.set(Panel::Main);
                    })
                },
            )
        }))
}

/// Payee, note and time; a saved entry also offers Delete here.
pub(super) fn details_panel(form: Form) -> impl IntoElement {
    let mut recent_payees: Vec<String> = Vec::new();
    for t in finance::transactions_snapshot().iter() {
        let p = t.payee.trim();
        if !p.is_empty() && !recent_payees.iter().any(|x| x == p) {
            recent_payees.push(p.to_owned());
            if recent_payees.len() >= 6 {
                break;
            }
        }
    }
    view()
        .gap_4()
        .child((!recent_payees.is_empty()).then(|| {
            field(
                || crate::i18n::statement_import::copy("Recent payees", "常用商户"),
                nsh_base::toggle_group()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(6.0))
                    .children(recent_payees.into_iter().map(move |name| {
                        let label: SharedString = name.clone().into();
                        let chosen = stored(name.clone());
                        crate::ui::button::suggestion_chip(
                            move || label.clone(),
                            move || chosen.with(|c| form.payee.with(|p| p == c)),
                            move || form.payee.set(name.clone()),
                        )
                    })),
            )
        }))
        .child(inline_text(form.payee, || s().transaction_payee))
        .child(inline_text(form.memo, || s().transaction_note))
        .child(choice_row(
            || s().transaction_time,
            crate::ui::field::time_input(form.time, || s().transaction_time),
        ))
}
