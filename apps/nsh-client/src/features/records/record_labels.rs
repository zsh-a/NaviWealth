//! Shared transaction classification and localized record labels for native rows and extension projections.
use crate::{
    features::finance::ledger as finance,
    i18n::{Strings, catalog::copy, s},
};
use navi_finance::{
    account::{Account, AccountKind, AccountPurpose, defaults},
    journal::{self, Entry, Source, Transaction},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Expense,
    Income,
    Transfer,
}

impl Kind {
    pub(crate) fn label(self, strings: &Strings) -> &'static str {
        match self {
            Self::Expense => strings.spending,
            Self::Income => strings.income,
            Self::Transfer => strings.transfer,
        }
    }
}

/// The supported two-posting forms. Split postings and equity entries are never
/// flattened into a two-posting transaction by merely opening the editor.
pub(crate) fn parts(t: &Transaction) -> Option<(Kind, Account, Account, i64)> {
    if t.validate().is_ok() && t.postings.len() == 4 {
        let from = t.own_postings().find(|p| p.amount < 0)?;
        let to = t.own_postings().find(|p| p.amount > 0)?;
        let amount = from.amount.checked_neg()?;
        let expected = journal::exchange(
            Entry {
                id: t.id.clone(),
                at: t.at,
                payee: t.payee.clone(),
                note: t.note.clone(),
                source: t.source.clone(),
            },
            &from.account,
            &to.account,
            amount,
            to.amount,
        )
        .ok()?;
        let sorted = |postings: &[journal::Posting]| {
            let mut values: Vec<_> = postings
                .iter()
                .map(|p| (p.account.clone(), p.amount))
                .collect();
            values.sort();
            values
        };
        if sorted(&expected.postings) == sorted(&t.postings) {
            return Some((
                Kind::Transfer,
                from.account.clone(),
                to.account.clone(),
                amount,
            ));
        }
    }
    if t.postings.len() != 2 || t.validate().is_err() {
        return None;
    }
    let positive = t.postings.iter().find(|p| p.amount > 0)?;
    let negative = t.postings.iter().find(|p| p.amount < 0)?;
    match (positive.account.kind(), negative.account.kind()) {
        (AccountKind::Expenses, own) if own.is_own() => Some((
            Kind::Expense,
            negative.account.clone(),
            positive.account.clone(),
            positive.amount,
        )),
        (own, AccountKind::Income) if own.is_own() => Some((
            Kind::Income,
            positive.account.clone(),
            negative.account.clone(),
            positive.amount,
        )),
        (a, b) if a.is_own() && b.is_own() => Some((
            Kind::Transfer,
            negative.account.clone(),
            positive.account.clone(),
            positive.amount,
        )),
        _ => None,
    }
}

pub(crate) fn category_label(account: &Account) -> String {
    category_label_for(account, s().lang)
}

pub(crate) fn category_label_for(
    account: &Account,
    lang: navi_health::recognition::Lang,
) -> String {
    if lang == navi_health::recognition::Lang::Zh {
        return account.name().to_owned();
    }
    match account.name() {
        "餐饮" => "Dining",
        "买菜日用" => "Groceries",
        "交通" => "Transport",
        "居住" => "Housing",
        "购物" => "Shopping",
        "娱乐" => "Entertainment",
        "医疗" => "Health",
        "人情" => "Gifts",
        "其他" => "Other",
        "工资" => "Salary",
        other => other,
    }
    .to_owned()
}

pub(crate) fn transaction_title(t: &Transaction) -> String {
    transaction_title_for(t, &finance::holdings_snapshot(), s())
}

/// Same title projection for immutable background queries and native rows.
pub(crate) fn transaction_title_for(
    t: &Transaction,
    book: &navi_finance::holdings::Book,
    strings: &crate::i18n::Strings,
) -> String {
    if let Source::Investment { trade_id } = &t.source {
        let label = book
            .trades
            .iter()
            .find(|t| t.id == *trade_id)
            .map(|t| holding_kind_label(t.kind, strings))
            .unwrap_or(strings.record_trade);
        return format!("{label} · {}", t.payee);
    }
    let parsed = parts(t);
    if t.payee.trim().is_empty() {
        parsed
            .as_ref()
            .map(|p| {
                if p.0 == Kind::Transfer {
                    strings.transfer.to_owned()
                } else {
                    category_label_for(&p.2, strings.lang)
                }
            })
            .unwrap_or_else(|| {
                balance_title_for(t, strings)
                    .unwrap_or(strings.transactions)
                    .to_owned()
            })
    } else {
        t.payee.clone()
    }
}

pub(crate) fn balance_title_for(
    t: &Transaction,
    strings: &crate::i18n::Strings,
) -> Option<&'static str> {
    if t.postings
        .iter()
        .any(|p| p.account == defaults::opening().in_currency(p.account.currency()))
    {
        Some(strings.opening_balance)
    } else if t
        .postings
        .iter()
        .any(|p| p.account == defaults::adjustment().in_currency(p.account.currency()))
    {
        Some(strings.balance_adjustment)
    } else {
        None
    }
}

pub(crate) fn holding_kind_label(
    kind: navi_finance::holdings::Kind,
    strings: &crate::i18n::Strings,
) -> &'static str {
    match kind {
        navi_finance::holdings::Kind::Opening => strings.opening_holding,
        navi_finance::holdings::Kind::Buy => strings.buy,
        navi_finance::holdings::Kind::Sell => strings.sell,
        navi_finance::holdings::Kind::Dividend => strings.dividend,
        navi_finance::holdings::Kind::Shares { change, .. } => {
            use navi_finance::holdings::ShareChange;
            match change {
                ShareChange::Split => copy("Split", "拆股"),
                ShareChange::Consolidation => copy("Reverse split", "合股"),
                ShareChange::Bonus => copy("Bonus shares", "送股"),
            }
        }
    }
}

pub(crate) fn purpose_label(purpose: AccountPurpose) -> &'static str {
    match purpose {
        AccountPurpose::Cash => copy("Cash", "现金"),
        AccountPurpose::Bank => copy("Bank account", "银行账户"),
        AccountPurpose::Wallet => copy("Digital wallet", "电子钱包"),
        AccountPurpose::Brokerage => copy("Brokerage cash", "证券资金"),
        AccountPurpose::Credit => copy("Consumer credit", "消费信用"),
        AccountPurpose::Loan => copy("Loan", "借款"),
    }
}

pub(crate) fn account_description(
    account: &Account,
    purpose: Option<AccountPurpose>,
) -> &'static str {
    match purpose {
        Some(purpose) => purpose_label(purpose),
        None if account.kind() == AccountKind::Liabilities => s().liability_account,
        None => s().asset_account,
    }
}
