use navi_finance::{
    account::{Account, AccountKind, AccountPurpose},
    currency::Currency,
};
use nsh_core::prelude::*;

use crate::{
    features::finance::ledger as finance,
    i18n::s,
    ui::{Icon, Type, Typo, color, icon, surface::row_button},
};

pub(crate) use crate::features::records::record_labels::{
    account_description as description, purpose_label as label,
};

pub fn picker(
    selected: Option<AccountPurpose>,
    kind: Option<AccountKind>,
    choose: impl Fn(AccountPurpose) + Copy + 'static,
) -> impl IntoElement {
    view().gap_3().children(
        [AccountKind::Assets, AccountKind::Liabilities]
            .into_iter()
            .filter(move |group| kind.is_none_or(|k| *group == k))
            .map(move |group| {
                view()
                    .child(
                        text(if group == AccountKind::Assets {
                            s().cash_accounts
                        } else {
                            s().debt_accounts
                        })
                        .typo(Type::Subhead)
                        .text_color(color::muted())
                        .role(AccessibilityRole::Header),
                    )
                    .children(
                        AccountPurpose::ALL
                            .into_iter()
                            .filter(move |p| p.kind() == group)
                            .map(move |p| {
                                let checked = selected == Some(p);
                                row_button(move || choose(p))
                                    .px_0()
                                    .py_2()
                                    .min_h(px(48.0))
                                    .accessibility_label(Some(label(p).into()))
                                    .selected(checked)
                                    .child(
                                        text(label(p))
                                            .typo(Type::Body)
                                            .text_color(if checked {
                                                color::accent_ink()
                                            } else {
                                                color::ink()
                                            })
                                            .flex_1(),
                                    )
                                    .child(
                                        checked
                                            .then(|| icon(Icon::Check, 18.0, color::accent_ink())),
                                    )
                            }),
                    )
            }),
    )
}

/// Keep the ledger's name order within each preference group.
pub fn daily_accounts() -> Vec<Account> {
    let mut accounts: Vec<_> = finance::active_accounts()
        .into_iter()
        .filter(Account::is_cash)
        .collect();
    accounts.sort_by_cached_key(|account| match finance::account_purpose(account) {
        Some(
            AccountPurpose::Bank
            | AccountPurpose::Wallet
            | AccountPurpose::Cash
            | AccountPurpose::Credit,
        ) => 0,
        None => 1,
        Some(AccountPurpose::Brokerage | AccountPurpose::Loan) => 2,
    });
    accounts
}

pub fn settlement_accounts(currency: Currency) -> Vec<Account> {
    let mut accounts: Vec<_> = finance::active_accounts()
        .into_iter()
        .filter(|account| account.can_settle(currency, finance::account_purpose(account)))
        .collect();
    accounts.sort_by_cached_key(|a| match finance::account_purpose(a) {
        Some(AccountPurpose::Brokerage) => 0,
        Some(AccountPurpose::Bank) => 1,
        _ => 2,
    });
    accounts
}
