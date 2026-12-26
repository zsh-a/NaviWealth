//! Explicit local account selection updates only the draft, never the ledger.
use navi_finance::{
    account::{Account, AccountKind},
    recognition::Kind,
};
use nsh_core::prelude::*;

use crate::{
    features::{
        capture::{
            model::{Draft, Record, Status},
            workflow as capture,
        },
        finance::ledger as finance,
    },
    i18n::{catalog::copy, s},
    ui::{
        Type, Typo, color,
        field::{filter_matches, list_filter},
    },
};

#[derive(Clone, Copy, PartialEq)]
pub enum Choice {
    Account { index: usize, destination: bool },
    Category(usize),
    Value(usize),
}

/// A picker opened directly from the preview changes the stored draft.
/// A picker inside a value edit changes only its local working copy.
pub fn commit_choice(
    draft: Signal<Draft>,
    input: Signal<String>,
    error: Signal<Option<String>>,
    choosing: Signal<Option<Choice>>,
) -> impl Fn(Draft) + Copy {
    move |mut next: Draft| {
        next.correction = input.get_untracked();
        match capture::put(next.clone()) {
            Ok(()) => {
                error.set(None);
                draft.set(next);
                choosing.set(None);
            }
            Err(cause) => {
                log::error!("capture: account selection could not be kept: {cause}");
                error.set(Some(s().error_transaction_storage.into()));
            }
        }
    }
}

pub fn picker(
    draft: Signal<Draft>,
    save: impl Fn(Draft) + Copy + 'static,
    index: usize,
    destination: bool,
) -> impl IntoElement {
    let current = draft.get_untracked();
    let Some(record) = current.records.get(index) else {
        return view().into_element();
    };
    let (field, selected) = match record {
        Record::Money { draft, .. } if destination => {
            ("other_account", draft.other_account.as_ref())
        }
        Record::Money { draft, .. } => ("account", draft.account.as_ref()),
        Record::Trade { cash, .. } if !destination => ("cash", cash.as_ref()),
        Record::Balance { account, .. } if !destination => ("account", Some(account)),
        _ => return view().into_element(),
    };
    let active = match record {
        Record::Trade { currency, .. } => {
            crate::features::finance::ui::account_purpose::settlement_accounts(*currency)
        }
        Record::Money { draft, .. } if draft.kind == Kind::Expense => {
            crate::features::finance::ui::account_purpose::daily_accounts()
        }
        _ => finance::active_accounts(),
    };
    let selected = selected
        .filter(|_| !current.account_needs_approval(index, field, &active))
        .cloned();
    let swap = can_swap(record);
    let accounts: Vec<_> = active
        .into_iter()
        .filter(|a| capture::accepts_account(record, destination, a))
        .collect();
    let account_row = move |account: Account, checked: bool| {
        crate::features::finance::ui::transactions::account_option(
            account,
            checked,
            move |account| {
                let mut next = draft.get_untracked();
                if next.status != Status::Ready || !finance::active_accounts().contains(account) {
                    return;
                }
                let Some(record) = next.records.get_mut(index) else {
                    return;
                };
                if !capture::accepts_account(record, destination, account) {
                    return;
                }
                match record {
                    Record::Money { draft, .. } if destination => {
                        draft.other_account = Some(account.clone())
                    }
                    Record::Money { draft, .. } => draft.account = Some(account.clone()),
                    Record::Trade { cash, .. } => *cash = Some(account.clone()),
                    Record::Balance {
                        account: target, ..
                    } => *target = account.clone(),
                    _ => return,
                }
                next.mark_owner_field(index, field);
                save(next);
            },
        )
    };
    view()
        .gap_2()
        .child(
            text(if destination {
                s().capture_need_destination
            } else {
                s().capture_need_account
            })
            .typo(Type::Body)
            .text_color(color::muted()),
        )
        .child(accounts.is_empty().then(|| {
            text(s().capture_no_accounts)
                .typo(Type::Body)
                .text_color(color::muted())
        }))
        .child(options(
            accounts,
            selected,
            false,
            crate::features::finance::ui::currency::account_label,
            move |account, _, checked| account_row(account, checked).into_element(),
        ))
        .child(swap.then(|| {
            crate::ui::Btn::ghost()
                .icon(crate::ui::Icon::Swap)
                .label(|| crate::i18n::catalog::copy("Swap accounts", "交换账户").into())
                .on_press(move || {
                    let mut next = draft.get_untracked();
                    if next.status != Status::Ready
                        || !next.records.get(index).is_some_and(can_swap)
                    {
                        return;
                    }
                    next.swap_transfer_accounts(index);
                    save(next);
                })
        }))
        .into_element()
}

fn can_swap(record: &Record) -> bool {
    let Record::Money { draft, .. } = record else {
        return false;
    };
    draft.kind == Kind::Transfer
        && draft
            .account
            .as_ref()
            .zip(draft.other_account.as_ref())
            .is_some_and(|(from, to)| {
                capture::accepts_account(record, false, from)
                    && capture::accepts_account(record, true, to)
            })
}

/// Chooses the category of a recognized spending or income record from the
/// existing categories in its currency; the draft alone changes.
pub fn category_picker(
    draft: Signal<Draft>,
    save: impl Fn(Draft) + Copy + 'static,
    index: usize,
) -> impl IntoElement {
    let current = draft.get_untracked();
    let Some(Record::Money { draft: money, .. }) = current.records.get(index) else {
        return view().into_element();
    };
    let kind = if money.kind == Kind::Income {
        AccountKind::Income
    } else {
        AccountKind::Expenses
    };
    let currency = navi_finance::currency::Currency::parse(&money.currency)
        .unwrap_or(navi_finance::currency::Currency::CNY);
    let selected = money.category.clone();
    let categories: std::collections::BTreeSet<Account> = finance::accounts_snapshot()
        .iter()
        .filter(|a| a.kind() == kind)
        .map(|a| a.in_currency(currency))
        .collect();
    options(
        categories.into_iter().collect(),
        selected,
        true,
        crate::features::finance::ui::transactions::category_label,
        move |category, name, checked| {
            crate::ui::compact::option(name, checked, move || {
                let mut next = draft.get_untracked();
                if next.status != Status::Ready {
                    return;
                }
                let Some(Record::Money { draft: money, .. }) = next.records.get_mut(index) else {
                    return;
                };
                money.category = Some(category.clone());
                next.mark_owner_field(index, "category");
                save(next);
            })
            .into_element()
        },
    )
    .into_element()
}

/// Keep the filter mounted as its results change. Short categories can share
/// a line; account details, long names and enlarged text get the full rail.
fn options(
    accounts: Vec<Account>,
    selected: Option<Account>,
    categories: bool,
    label: impl Fn(&Account) -> String,
    option: impl Fn(Account, String, bool) -> AnyElement + 'static,
) -> View {
    let (query, filter) = list_filter(accounts.len());
    let items: Vec<_> = accounts
        .into_iter()
        .map(|a| {
            let checked = selected.as_ref() == Some(&a);
            let name = label(&a);
            let key = a.to_string();
            (a, name, key, checked)
        })
        .collect();
    view().gap_1().child(filter).child(dynamic(move || {
        let term = query.get();
        let mut matches = items
            .iter()
            .filter(|(_, name, key, _)| filter_matches(&term, &[name, key]))
            .peekable();
        if matches.peek().is_none() && !term.trim().is_empty() {
            return view()
                .py_2()
                .items_center()
                .child(
                    text(copy("No matches", "未找到匹配项"))
                        .typo(Type::Body)
                        .text_color(color::muted()),
                )
                .child(
                    crate::ui::Btn::ghost()
                        .label(|| copy("Clear filter", "清空筛选").into())
                        .on_press(move || query.set(String::new())),
                );
        }
        let room =
            (window().width.0 - 2.0 * (crate::ui::space::GUTTER + crate::ui::space::CARD)) / 2.0;
        view()
            .flex_row()
            .flex_wrap()
            .children(matches.map(|(a, name, _, checked)| {
                let units: usize = name.chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum();
                let short = categories
                    && font_scale() <= 1.2
                    && units as f32 * 8.0 * font_scale() + 52.0 <= room;
                view()
                    .w(relative(if short { 0.5 } else { 1.0 }))
                    .py(px(2.0))
                    .child(option(a.clone(), name.clone(), *checked))
            }))
    }))
}
