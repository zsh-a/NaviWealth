//! Account observations, activity, and receipt provenance shared by the
//! native detail page and the extension projection. Future entries are not
//! today's observations, and money is narrowed only at the exact boundary.
use jiff::civil::Date;
use navi_finance::{
    account::{Account, AccountKind, defaults},
    journal::{Source, Transaction},
    repository::BalanceCheck,
};

pub(crate) fn touches(transaction: &Transaction, account: &Account) -> bool {
    transaction.postings.iter().any(|p| &p.account == account)
}

fn movement(transaction: &Transaction, account: &Account) -> i128 {
    transaction
        .postings
        .iter()
        .filter(|p| &p.account == account)
        .map(|p| i128::from(p.amount))
        .sum()
}

fn displayed(account: &Account, book: i128) -> Result<i64, String> {
    let amount = i64::try_from(book).map_err(|_| "account amount exceeds native money range")?;
    if account.kind() == AccountKind::Liabilities {
        amount
            .checked_neg()
            .ok_or_else(|| "account amount exceeds native money range".into())
    } else {
        Ok(amount)
    }
}

pub(crate) fn amount(transaction: &Transaction, account: &Account) -> Result<i64, String> {
    displayed(account, movement(transaction, account))
}

pub(crate) fn activity<'a>(
    account: &Account,
    entries: &'a [Transaction],
    today: Date,
) -> Vec<&'a Transaction> {
    let mut rows = entries
        .iter()
        .filter(|entry| entry.at.date() <= today && touches(entry, account))
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| (b.at, &b.id).cmp(&(a.at, &a.id)));
    rows
}

pub(crate) fn checks<'a>(
    account: &Account,
    checks: &'a [BalanceCheck],
    today: Date,
) -> Vec<&'a BalanceCheck> {
    let mut rows = checks
        .iter()
        .filter(|check| &check.account == account && check.day <= today)
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| (b.day, b.checked_at, &b.id).cmp(&(a.day, a.checked_at, &a.id)));
    rows
}

pub(crate) fn observed(
    account: &Account,
    entries: &[Transaction],
    checks: &[BalanceCheck],
    today: Date,
) -> bool {
    entries
        .iter()
        .any(|entry| entry.at.date() <= today && touches(entry, account))
        || checks
            .iter()
            .any(|check| &check.account == account && check.day <= today)
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Observation {
    pub opening: Option<(Date, i64)>,
    pub checked_day: Option<Date>,
    pub balance: Option<i64>,
    pub change_30d: Option<i128>,
    pub trend: Vec<(Date, Option<i64>)>,
}

/// Every day's closing balance from the start chosen for the first observation.
/// Days before that observation have no value.
pub(crate) fn balances(
    account: &Account,
    entries: &[Transaction],
    saved_checks: &[BalanceCheck],
    today: Date,
    start: impl FnOnce(Option<Date>) -> Date,
) -> Result<Vec<(Date, Option<i64>)>, String> {
    let activity = activity(account, entries, today);
    let first = activity
        .last()
        .map(|entry| entry.at.date())
        .into_iter()
        .chain(
            checks(account, saved_checks, today)
                .last()
                .map(|check| check.day),
        )
        .min();
    let mut chronological = activity.iter().rev().peekable();
    let mut book = 0_i128;
    let mut trend = Vec::new();
    for day in std::iter::successors(Some(start(first)), |day| day.tomorrow().ok())
        .take_while(|day| *day <= today)
    {
        while chronological
            .peek()
            .is_some_and(|entry| entry.at.date() <= day)
        {
            book += movement(chronological.next().expect("checked next entry"), account);
        }
        let value = first
            .filter(|first| *first <= day)
            .map(|_| displayed(account, book))
            .transpose()?;
        trend.push((day, value));
    }
    Ok(trend)
}

pub(crate) fn observation(
    account: &Account,
    entries: &[Transaction],
    saved_checks: &[BalanceCheck],
    today: Date,
) -> Result<Observation, String> {
    let activity = activity(account, entries, today);
    let checks = checks(account, saved_checks, today);
    let equity = defaults::opening().in_currency(account.currency());
    let opening = if let Some(entry) = activity.iter().rev().find(|entry| {
        movement(entry, account) != 0 && entry.postings.iter().any(|p| p.account == equity)
    }) {
        Some((entry.at.date(), amount(entry, account)?))
    } else {
        checks
            .last()
            .filter(|check| {
                check.actual == 0
                    && activity
                        .iter()
                        .all(|entry| movement(entry, account) == 0 || entry.at.date() > check.day)
            })
            .map(|check| (check.day, 0))
    };
    let from = today
        .checked_sub(jiff::Span::new().days(30))
        .map_err(|e| e.to_string())?;
    let trend = balances(account, entries, saved_checks, today, |_| from)?;
    let balance = trend.last().and_then(|(_, value)| *value);
    let change_30d = balance
        .zip(trend.first().and_then(|(_, value)| *value))
        .map(|(last, first)| i128::from(last) - i128::from(first));
    Ok(Observation {
        opening,
        checked_day: checks
            .first()
            .map(|check| check.day)
            .max(opening.map(|(day, _)| day)),
        balance,
        change_30d,
        trend,
    })
}

/// A check with no original linked posting matched at that moment. A linked
/// row is a correction only when its provenance, account still match and its effective day is visible today
///; do not infer historical differences from today's journal.
pub(crate) enum CheckOutcome<'a> {
    Matched,
    Adjusted { entry: &'a Transaction, minor: i64 },
    Unavailable,
}

pub(crate) fn check_outcome<'a>(
    check: &BalanceCheck,
    linked: Option<&'a Transaction>,
    today: Date,
) -> Result<CheckOutcome<'a>, String> {
    match linked {
        None => Ok(CheckOutcome::Matched),
        Some(entry)
            if entry.id == check.id
                && matches!(entry.source, Source::BalanceCheck)
                && entry.at.date() <= today
                && touches(entry, &check.account) =>
        {
            let minor = amount(entry, &check.account)?;
            if minor == 0 {
                Ok(CheckOutcome::Unavailable)
            } else {
                Ok(CheckOutcome::Adjusted { entry, minor })
            }
        }
        _ => Ok(CheckOutcome::Unavailable),
    }
}

pub(crate) fn check_amount(check: &BalanceCheck) -> Result<i64, String> {
    displayed(&check.account, i128::from(check.actual))
}
