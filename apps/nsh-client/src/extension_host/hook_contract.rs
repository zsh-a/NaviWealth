//! Exact CNY projection shared by live import hooks and feature-independent
//! encrypted-backup validation. Only one owned cash posting can identify an
//! account; transfers, openings and foreign/split rows are never invented.
use navi_extensions::{MAX_SAFE_INTEGER, Txn};
use navi_finance::{
    account::AccountKind,
    currency::Currency,
    journal::{Source, Transaction},
};
use std::collections::HashMap;

pub(crate) fn exact_row(t: &Transaction) -> Option<Txn> {
    if t.payee.len() > 1024
        || t.payee.chars().any(char::is_control)
        || t.id.is_empty()
        || t.id.len() > 4096
        || t.id.chars().any(char::is_control)
        || t.postings.iter().any(|posting| {
            posting.account.currency() != Currency::CNY
                || !(posting.account.is_cash()
                    || matches!(
                        posting.account.kind(),
                        AccountKind::Expenses | AccountKind::Income
                    ))
        })
    {
        return None;
    }
    let mut own = t.own_postings();
    let posting = own.next()?;
    if own.next().is_some()
        || !posting.account.is_cash()
        || posting.amount == 0
        || !(-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&posting.amount)
    {
        return None;
    }
    let account = posting.account.to_string();
    if account.len() > 1024 || account.chars().any(char::is_control) {
        return None;
    }
    Some(Txn {
        day: t.at.date().to_string(),
        payee: t.payee.clone(),
        minor: posting.amount,
        income: None,
        account: Some(account),
        id: Some(t.id.clone()),
    })
}
pub(crate) fn current_rows(journal: &[Transaction], rows: &[Txn]) -> bool {
    let by_id = journal
        .iter()
        .filter(|t| matches!(t.source, Source::Statement { .. }))
        .map(|t| (&t.id, t))
        .collect::<HashMap<_, _>>();
    rows.iter().all(|row| {
        row.id
            .as_ref()
            .and_then(|id| by_id.get(id))
            .and_then(|t| exact_row(t))
            .as_ref()
            == Some(row)
    })
}
