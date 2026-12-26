//! Shared exact current valuation used by the portfolio and FX capabilities.
use jiff::civil::Date;
use navi_finance::{
    account::{Account, AccountKind},
    assets,
    currency::{Currency, FxRate, Reporting},
    holdings::{Book, Position, Security},
    journal::{self, Transaction},
    repository::BalanceCheck,
};
use std::{cmp::Reverse, collections::BTreeMap};

#[derive(Default, PartialEq)]
pub(crate) struct Excluded {
    pub cash: Vec<String>,
    pub debt: Vec<String>,
    pub holdings: Vec<String>,
}

#[derive(Default, PartialEq, Clone)]
pub(crate) struct GroupSubtotal {
    pub total_minor: i64,
    pub has_included: bool,
    pub excluded_currencies: Vec<Currency>,
}

#[derive(PartialEq)]
pub(crate) struct Overview {
    pub net: assets::Snapshot,
    pub has_values: bool,
    pub positions: Positions,
    pub balances: BTreeMap<Account, i64>,
    pub excluded: BTreeMap<Currency, Excluded>,
    pub cash_subtotal: GroupSubtotal,
    pub holdings_subtotal: GroupSubtotal,
    pub debt_subtotal: GroupSubtotal,
    pub has_open_holdings: bool,
    pub has_included_holdings: bool,
    pub at_cost: Vec<(String, String)>,
}

/// Native account-list visibility and value order are shared with the
/// paged Assets extension; unknown converted values rank last.
pub(crate) fn displayed_account(
    account: &Account,
    archived: &[Account],
    balances: &BTreeMap<Account, i64>,
) -> bool {
    account.is_cash()
        && (!archived.contains(account)
            || balances.get(account).is_some_and(|balance| *balance != 0))
}
fn rank_value(native: i64, currency: Currency, report: Reporting<'_>, day: Date) -> Option<i64> {
    report
        .rate(currency, day)
        .ok()
        .and_then(|rate| rate.convert(native).ok())
}
pub(crate) fn ranked_accounts<'a>(
    kind: AccountKind,
    accounts: &'a [Account],
    archived: &[Account],
    balances: &BTreeMap<Account, i64>,
    report: Reporting<'_>,
    day: Date,
) -> Vec<&'a Account> {
    let mut own = accounts
        .iter()
        .filter(|account| account.kind() == kind && displayed_account(account, archived, balances))
        .collect::<Vec<_>>();
    own.sort_by_cached_key(|account| {
        let native = assets::displayed(account, balances.get(account).copied().unwrap_or(0));
        (
            archived.contains(account),
            Reverse(rank_value(native, account.currency(), report, day)),
            account.name().to_owned(),
            account.as_str().to_owned(),
        )
    });
    own
}

#[derive(Debug, PartialEq)]
pub(crate) struct Positions {
    pub open: Vec<(Security, Position)>,
    pub closed_count: usize,
}
pub(crate) fn ranked_holdings(
    book: &Book,
    report: Reporting<'_>,
    day: Date,
) -> Result<Positions, String> {
    let mut open = Vec::new();
    let mut closed_count = 0;
    for security in &book.securities {
        let position = book
            .position(security, day)
            .map_err(|error| error.to_string())?;
        if position.quantity != 0 {
            open.push((security.clone(), position));
        } else if position.closed_at.is_some() {
            closed_count += 1;
        }
    }
    open.sort_by_cached_key(|(security, position)| {
        let native = position.value.unwrap_or(position.cost);
        (
            Reverse(rank_value(native, security.currency(), report, day)),
            security.name.clone(),
            security.id.clone(),
        )
    });
    Ok(Positions { open, closed_count })
}

fn summarize_group(
    by_currency: &BTreeMap<Currency, i128>,
    report: Reporting<'_>,
    day: Date,
    has_entries: bool,
) -> Option<GroupSubtotal> {
    let mut total_minor = 0_i128;
    let mut has_included = false;
    let mut excluded_currencies = Vec::new();
    for (&currency, &native) in by_currency {
        if native == 0 {
            continue;
        }
        let rate = match report.rate(currency, day) {
            Ok(rate) => rate,
            Err(code) => {
                if !excluded_currencies.contains(&code) {
                    excluded_currencies.push(code);
                }
                continue;
            }
        };
        let converted = rate.convert(i64::try_from(native).ok()?).ok()?;
        total_minor += i128::from(converted);
        has_included = true;
    }
    if !has_included && has_entries && excluded_currencies.is_empty() {
        has_included = true;
    }
    Some(GroupSubtotal {
        total_minor: i64::try_from(total_minor).ok()?,
        has_included,
        excluded_currencies,
    })
}

/// The same native valuation consumed by the UI context and by the
/// extension projection. This path is pure over captured domain inputs.
pub(crate) fn compute(
    entries: &[Transaction],
    book: &Book,
    rates: &[FxRate],
    checks: &[BalanceCheck],
    day: Date,
) -> Result<Overview, String> {
    compute_in(entries, book, Reporting::cny(rates), checks, day)
}

pub(crate) fn compute_in(
    entries: &[Transaction],
    book: &Book,
    report: Reporting<'_>,
    checks: &[BalanceCheck],
    day: Date,
) -> Result<Overview, String> {
    let balances =
        journal::own_balances_checked(entries.iter().filter(|entry| entry.at.date() <= day))
            .map_err(|_| "portfolio account balance exceeds native money range")?;
    let valued = book
        .overview_in(entries, day, report)
        .map_err(|error| error.to_string())?;
    let positions = ranked_holdings(book, report, day)?;
    let mut excluded: BTreeMap<_, _> = valued
        .missing
        .into_iter()
        .map(|currency| (currency, Excluded::default()))
        .collect();
    let mut cash_by_currency = BTreeMap::<Currency, i128>::new();
    let mut debt_by_currency = BTreeMap::<Currency, i128>::new();
    let mut has_cash_entries = false;
    let mut has_debt_entries = false;
    for (account, &value) in &balances {
        if !account.is_cash() {
            continue;
        }
        match account.kind() {
            AccountKind::Assets => {
                has_cash_entries = true;
                *cash_by_currency.entry(account.currency()).or_default() += i128::from(value);
            }
            AccountKind::Liabilities => {
                // Native displayed liability is a signed i64. Do not clip
                // the one value whose negation cannot be represented.
                value
                    .checked_neg()
                    .ok_or("portfolio debt exceeds native money range")?;
                has_debt_entries = true;
                *debt_by_currency.entry(account.currency()).or_default() -= i128::from(value);
            }
            _ => {}
        }
        if value != 0
            && let Err(code) = report.rate(account.currency(), day)
            && let Some(group) = excluded.get_mut(&code)
        {
            let names = if account.kind() == AccountKind::Liabilities {
                &mut group.debt
            } else {
                &mut group.cash
            };
            names.push(account.name().to_owned());
        }
    }
    let valid_checks = checks
        .iter()
        .filter(|check| check.day <= day)
        .collect::<Vec<_>>();
    for check in &valid_checks {
        if check.account.is_cash() {
            match check.account.kind() {
                AccountKind::Assets => has_cash_entries = true,
                AccountKind::Liabilities => has_debt_entries = true,
                _ => {}
            }
        }
    }
    let mut holdings_by_currency = BTreeMap::<Currency, i128>::new();
    let has_open_holdings = !positions.open.is_empty();
    let mut has_included_holdings = false;
    let mut at_cost = Vec::new();
    for (security, position) in &positions.open {
        *holdings_by_currency.entry(security.currency()).or_default() +=
            i128::from(position.value.unwrap_or(position.cost));
        if let Err(code) = report.rate(security.currency(), day) {
            let group = excluded.entry(code).or_default();
            group.holdings.push(security.name.clone());
        } else {
            has_included_holdings = true;
            if position.value.is_none() {
                at_cost.push((security.id.clone(), security.name.clone()));
            }
        }
    }
    let has_values = !balances.is_empty()
        || !valid_checks.is_empty()
        || book.trades.iter().any(|trade| trade.at.date() <= day);
    Ok(Overview {
        net: valued.snapshot,
        has_values,
        positions,
        balances,
        excluded,
        cash_subtotal: summarize_group(&cash_by_currency, report, day, has_cash_entries)
            .ok_or("cash subtotal exceeds native money range")?,
        debt_subtotal: summarize_group(&debt_by_currency, report, day, has_debt_entries)
            .ok_or("debt subtotal exceeds native money range")?,
        holdings_subtotal: summarize_group(&holdings_by_currency, report, day, has_open_holdings)
            .ok_or("holdings subtotal exceeds native money range")?,
        has_open_holdings,
        has_included_holdings,
        at_cost,
    })
}
