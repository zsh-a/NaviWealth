use super::current;
use crate::{features::finance::ledger as finance, infrastructure::clock};
use navi_finance::{
    account::{Account, AccountKind},
    holdings::{self, Security},
    journal,
};

pub(crate) fn closed_holdings() -> Vec<(jiff::civil::DateTime, Security)> {
    let book = finance::holdings_snapshot();
    let day = clock::today();
    let mut closed: Vec<_> = book
        .securities
        .iter()
        .filter_map(|security| {
            let (position, _) =
                holdings::replay(security, &book.trades, day.0).expect("validated holdings");
            Some((position.closed_at?, security.clone()))
        })
        .collect();
    closed.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    closed
}

/// Exact projection for the paginated extension; an unobserved account
/// stays unknown, unlike a checked zero.
pub(crate) fn archived_rows() -> Result<Vec<(Account, Option<i64>)>, String> {
    let accounts = finance::archived_accounts();
    let entries = finance::transactions_snapshot();
    let today = clock::today().0;
    let balances = journal::own_balances_checked(entries.iter().filter(|t| t.at.date() <= today))
        .map_err(|_| "account balance exceeds native money range")?;
    let checks = finance::checks_snapshot();
    let checked = current::checked_days(&checks, today);
    accounts
        .iter()
        .map(|account| {
            let balance = balances
                .get(account)
                .copied()
                .or_else(|| checked.contains_key(account).then_some(0));
            let displayed = balance
                .map(|value| {
                    if account.kind() == AccountKind::Liabilities {
                        value
                            .checked_neg()
                            .ok_or("account balance exceeds native money range")
                    } else {
                        Ok(value)
                    }
                })
                .transpose()?;
            Ok((account.clone(), displayed))
        })
        .collect()
}
