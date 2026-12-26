//! Owner-entered reserves and estimated debt schedules. Only confirmed journal
//! postings advance a schedule. No entry or calendar notification is created here.
use crate::{
    account::{Account, AccountKind, AccountPurpose, defaults},
    assets::balance_dates,
    journal::{Transaction, balance_on_checked},
    money::Minor,
    repository::{self, BalanceCheck, Error},
};
use jiff::{Span, civil::Date};
use navi_storage::sqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Terms {
    Reserve {
        minor: Minor,
    },
    Card {
        statement_day: i8,
        due_day: i8,
    },
    /// Fixed principal and estimated interest per month. The last payment
    /// uses the actual outstanding principal instead of inventing a write-off.
    Loan {
        first_due: Date,
        installments: u16,
        principal: Minor,
        interest: Minor,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub terms: Terms,
    pub funding: Option<Account>,
}
pub type Plans = BTreeMap<Account, Plan>;

impl Plan {
    pub fn accepts(&self, purpose: Option<AccountPurpose>) -> bool {
        match self.terms {
            Terms::Reserve { .. } => purpose.is_none_or(|p| p.kind() == AccountKind::Assets),
            Terms::Card { .. } => purpose.is_none_or(|p| p == AccountPurpose::Credit),
            Terms::Loan { .. } => purpose.is_none_or(|p| p == AccountPurpose::Loan),
        }
    }

    pub fn valid_for(&self, own: &Account, purpose: Option<AccountPurpose>) -> bool {
        if !own.is_cash()
            || !self.accepts(purpose)
            || self
                .funding
                .as_ref()
                .is_some_and(|a| !a.is_settlement_cash(own.currency()))
        {
            return false;
        }
        match self.terms {
            Terms::Reserve { minor } => {
                own.kind() == AccountKind::Assets && self.funding.is_none() && minor > 0
            }
            Terms::Card {
                statement_day,
                due_day,
            } => {
                own.kind() == AccountKind::Liabilities
                    && (1..=31).contains(&statement_day)
                    && (1..=31).contains(&due_day)
            }
            Terms::Loan {
                first_due,
                installments,
                principal,
                interest,
            } => {
                own.kind() == AccountKind::Liabilities
                    && (1..=600).contains(&installments)
                    && principal > 0
                    && interest >= 0
                    && principal.checked_add(interest).is_some()
                    && month(first_due, i32::from(installments) - 1, first_due.day()).is_some()
                    && month(first_due, -1, first_due.day()).is_some()
            }
        }
    }
}

pub fn load(c: &Connection) -> Result<Plans, Error> {
    let mut query = c.prepare("SELECT account,funding,terms FROM finance_account_plans")?;
    let mut rows = query.query([])?;
    let mut result = Plans::new();
    let accounts = repository::accounts(c)?;
    let purposes = repository::account_purposes(c)?;
    while let Some(row) = rows.next()? {
        let own = repository::account(&row.get::<_, String>(0)?)?;
        let plan = Plan {
            funding: row
                .get::<_, Option<String>>(1)?
                .as_deref()
                .map(repository::account)
                .transpose()?,
            terms: serde_json::from_str(&row.get::<_, String>(2)?)?,
        };
        if !accounts.contains(&own)
            || plan.funding.as_ref().is_some_and(|a| !accounts.contains(a))
            || !plan.valid_for(&own, purposes.get(&own).copied())
            || result.insert(own, plan).is_some()
        {
            return Err(Error::Invalid("account plan"));
        }
    }
    Ok(result)
}

pub fn save(c: &Connection, own: &Account, plan: Option<&Plan>) -> Result<(), Error> {
    let Some(plan) = plan else {
        c.execute(
            "DELETE FROM finance_account_plans WHERE account=?1",
            [own.as_str()],
        )?;
        return Ok(());
    };
    let accounts = repository::accounts(c)?;
    let archived = repository::archived_accounts(c)?;
    if !accounts.contains(own)
        || archived.contains(own)
        || plan
            .funding
            .as_ref()
            .is_some_and(|a| !accounts.contains(a) || archived.contains(a))
        || !plan.valid_for(own, repository::account_purposes(c)?.get(own).copied())
    {
        return Err(Error::Invalid("account plan"));
    }
    c.execute(
        "INSERT INTO finance_account_plans(account,funding,terms) VALUES(?1,?2,?3)
        ON CONFLICT(account) DO UPDATE SET funding=excluded.funding,terms=excluded.terms",
        params![
            own.as_str(),
            plan.funding.as_ref().map(Account::as_str),
            serde_json::to_string(&plan.terms)?
        ],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Due {
    pub day: Date,
    pub statement: Option<Date>,
    pub installments: Option<u16>,
    /// None when there is no checked balance for the relevant date.
    pub amounts: Option<Payment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Payment {
    pub billed: Minor,
    pub paid: Minor,
    pub principal: Minor,
    pub interest: Minor,
    /// Unpaid principal and interest through today + 30 days, including arrears.
    pub upcoming: Minor,
}

pub(crate) fn month(date: Date, step: i32, day: i8) -> Option<Date> {
    let d = date
        .first_of_month()
        .checked_add(Span::new().months(step))
        .ok()?;
    Date::new(d.year(), d.month(), day.min(d.last_of_month().day())).ok()
}

fn debt(
    entries: &[Transaction],
    checks: &[BalanceCheck],
    account: &Account,
    day: Date,
) -> Option<Minor> {
    if !balance_dates(entries, checks, day).contains_key(account) {
        return None;
    }
    balance_on_checked(entries, account, day)
        .ok()?
        .min(0)
        .checked_neg()
}

/// Credits reduce a statement balance, but opening entries and balance
/// corrections are not repayments. Loans only advance on funded transfers.
fn credits<'a>(
    entries: &'a [Transaction],
    account: &'a Account,
    after: Date,
    day: Date,
    card: bool,
) -> impl Iterator<Item = (&'a Transaction, i64)> {
    entries.iter().filter_map(move |t| {
        if t.at.date() <= after || t.at.date() > day {
            return None;
        }
        let paid = t.amount_in(account);
        (paid > 0
            && t.postings.iter().any(|p| {
                p.amount < 0
                    && (p.account.is_settlement_cash(account.currency())
                        || (card && p.account.kind() == AccountKind::Expenses))
            }))
        .then_some((t, paid))
    })
}

impl Plan {
    pub fn due(
        &self,
        account: &Account,
        entries: &[Transaction],
        checks: &[BalanceCheck],
        today: Date,
    ) -> Option<Due> {
        self.schedule(
            account,
            entries,
            checks,
            today,
            today.checked_add(Span::new().days(30)).ok()?,
            |_, _| {},
        )
    }

    /// Share installment allocation, partial payments and end-of-month clamping
    /// between the editor, the availability figure and dated forecasts.
    pub(crate) fn schedule(
        &self,
        account: &Account,
        entries: &[Transaction],
        checks: &[BalanceCheck],
        today: Date,
        through: Date,
        mut emit: impl FnMut(Date, Minor),
    ) -> Option<Due> {
        if !self.valid_for(account, None) {
            return None;
        }
        let horizon = today.checked_add(Span::new().days(30)).ok()?;
        match self.terms {
            Terms::Reserve { .. } => None,
            Terms::Card {
                statement_day,
                due_day,
            } => {
                let mut end = month(today, 0, statement_day)?;
                if end > today {
                    end = month(today, -1, statement_day)?;
                }
                let mut day = month(end, 0, due_day)?;
                if day <= end {
                    day = month(end, 1, due_day)?;
                }
                let amounts = (|| {
                    let billed = debt(entries, checks, account, end)?;
                    let paid = credits(entries, account, end, today, true)
                        .map(|(_, n)| i128::from(n))
                        .sum::<i128>()
                        .min(i128::from(billed)) as i64;
                    let principal = (billed - paid).min(debt(entries, checks, account, today)?);
                    if day <= through && principal > 0 {
                        emit(day, principal);
                    }
                    Some(Payment {
                        billed,
                        paid,
                        principal,
                        interest: 0,
                        upcoming: if day <= horizon { principal } else { 0 },
                    })
                })();
                Some(Due {
                    day,
                    statement: Some(end),
                    amounts,
                    installments: None,
                })
            }
            Terms::Loan {
                first_due,
                installments,
                principal,
                interest,
            } => {
                let Some(outstanding) = debt(entries, checks, account, today) else {
                    return Some(Due {
                        day: first_due,
                        statement: None,
                        amounts: None,
                        installments: Some(installments),
                    });
                };
                let previous = month(first_due, -1, first_due.day())?;
                let mut payments: Vec<_> =
                    credits(entries, account, previous, today, false).collect();
                payments.sort_by_key(|(t, _)| (t.at, &t.id));
                let category = defaults::expense("利息").in_currency(account.currency());
                let mut partial = 0_i64;
                let mut paid_interest = 0_i64;
                let mut completed = 0_u16;
                for (t, amount) in payments {
                    partial = partial.checked_add(amount)?;
                    paid_interest =
                        (paid_interest.saturating_add(t.amount_in(&category).max(0))).min(interest);
                    while partial >= principal && completed + 1 < installments {
                        partial -= principal;
                        completed += 1;
                        paid_interest = 0;
                    }
                }
                let covered =
                    (i128::from(outstanding) + i128::from(partial) + i128::from(principal) - 1)
                        / i128::from(principal);
                let remaining = if outstanding == 0 {
                    0
                } else {
                    covered.min(i128::from(installments - completed)) as u16
                };
                let part = if remaining <= 1 {
                    outstanding
                } else {
                    (principal - partial).min(outstanding)
                };
                let charges = if part == 0 {
                    0
                } else {
                    interest - paid_interest
                };
                let day = month(first_due, completed.into(), first_due.day())?;
                let mut upcoming = 0_i64;
                let mut balance = outstanding;
                for i in 0..remaining {
                    let date = month(first_due, (completed + i).into(), first_due.day())?;
                    if date > through.max(horizon) {
                        break;
                    }
                    let (p, fee) = if i == 0 {
                        (part, charges)
                    } else {
                        (
                            if i + 1 == remaining {
                                balance
                            } else {
                                principal.min(balance)
                            },
                            interest,
                        )
                    };
                    balance -= p;
                    let debit = p.checked_add(fee)?;
                    if date <= horizon {
                        upcoming = upcoming.checked_add(debit)?;
                    }
                    if date <= through {
                        emit(date, debit);
                    }
                    if balance == 0 {
                        break;
                    }
                }
                let amounts = part
                    .checked_add(partial)
                    .and_then(|n| n.checked_add(if outstanding > 0 { interest } else { 0 }))
                    .map(|billed| Payment {
                        billed,
                        paid: billed - part - charges,
                        principal: part,
                        interest: charges,
                        upcoming,
                    });
                Some(Due {
                    day,
                    statement: None,
                    amounts,
                    installments: Some(remaining),
                })
            }
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Liquidity {
    pub cash: Option<Minor>,
    pub reserved: Option<Minor>,
    pub upcoming: Option<Minor>,
    pub available: Option<Minor>,
    pub items: Vec<Commitment>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commitment {
    pub account: Account,
    /// None for reserves. An amount with a due date spans the next 30 days.
    pub due: Option<Date>,
    pub native: Option<Minor>,
}

/// Subtract independent reserves and unpaid installments from checked, active
/// cash only. Do not mix securities, ledger movement or unconverted balances
/// into a number presented as available to spend.
pub fn liquidity(
    plans: &Plans,
    entries: &[Transaction],
    checks: &[BalanceCheck],
    archived: &[Account],
    today: Date,
    report: crate::currency::Reporting<'_>,
) -> Option<Liquidity> {
    let mut items = Vec::new();
    let mut cash = None::<i128>;
    let mut reserve = Some(0_i128);
    let mut upcoming = Some(0_i128);
    let convert = |account: &Account, amount: Minor| {
        if amount == 0 {
            return Some(0_i128);
        }
        report
            .rate(account.currency(), today)
            .ok()?
            .convert(amount)
            .ok()
            .map(i128::from)
    };
    let checked = balance_dates(entries, checks, today);
    if let Ok(balances) =
        crate::journal::own_balances_checked(entries.iter().filter(|t| t.at.date() <= today))
    {
        for account in checked
            .keys()
            .copied()
            .filter(|a| a.kind() == AccountKind::Assets && a.is_cash() && !archived.contains(a))
        {
            let Some(value) = convert(account, balances.get(account).copied().unwrap_or(0)) else {
                cash = None;
                break;
            };
            cash = Some(cash.unwrap_or(0) + value);
        }
    }
    for (account, plan) in plans.iter().filter(|(a, _)| !archived.contains(a)) {
        if let Terms::Reserve { minor } = plan.terms {
            reserve = reserve.zip(convert(account, minor)).map(|(n, v)| n + v);
            items.push(Commitment {
                account: account.clone(),
                due: None,
                native: Some(minor),
            });
        } else {
            let due = plan.due(account, entries, checks, today);
            let amount = due.and_then(|d| d.amounts.map(|p| p.upcoming));
            if amount == Some(0) {
                continue;
            }
            upcoming = upcoming
                .zip(amount.and_then(|v| convert(account, v)))
                .map(|(n, v)| n + v);
            items.push(Commitment {
                account: account.clone(),
                due: due.map(|d| d.day),
                native: amount,
            });
        }
    }
    if cash.is_none() && items.is_empty() {
        return None;
    }
    items.sort_by_key(|row| row.due.unwrap_or(Date::MAX));
    let minor = |v: Option<i128>| v.and_then(|amount| i64::try_from(amount).ok());
    let available = minor(cash.zip(reserve).zip(upcoming).map(|((a, b), c)| a - b - c));
    Some(Liquidity {
        cash: minor(cash),
        reserved: minor(reserve),
        upcoming: minor(upcoming),
        available,
        items,
    })
}
