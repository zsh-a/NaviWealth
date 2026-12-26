use super::current;
use crate::{features::finance::ledger as finance, infrastructure::clock};
use navi_finance::{
    account::Account,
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
    let checked = navi_finance::assets::checked_days(&checks, today);
    // One with money left still counts, so it stays in the account list.
    Ok(accounts
        .iter()
        .filter(|account| !current::displayed_account(account, &accounts, &balances))
        .map(|account| {
            let known = balances.contains_key(account) || checked.contains_key(account);
            (account.clone(), known.then_some(0))
        })
        .collect())
}
