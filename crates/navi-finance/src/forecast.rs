//! Dated, non-posting cash projections. Balance checks and transfers belong
//! to the journal; the schedule never changes an account or earns income.
use crate::{
    account::{Account, AccountKind},
    assets::balance_dates,
    currency::Currency,
    journal::{Transaction, own_balances_checked},
    money::Minor,
    plans::{Plans, Terms, month},
    repository::BalanceCheck,
};
use jiff::{Span, civil::Date};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Income,
    Expense,
    Repayment,
}

/// A confirmed recurring plan, advanced by the publisher past matched payments.
/// The key identifies its next due reminder, independent of changing balances.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fixed {
    pub key: String,
    pub name: String,
    pub kind: Kind,
    pub account: Option<Account>,
    /// The liability being paid, not the bank account supplying cash.
    pub debt: Option<Account>,
    pub amount: Minor,
    /// Applies only to the occurrence at `due`.
    pub first_amount: Option<Minor>,
    pub end: Option<Date>,
    pub due: Date,
    pub months: u8,
    pub anchor: i8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Fixed {
        name: String,
        key: String,
        kind: Kind,
    },
    /// The purchase date is known, but there is no card billing schedule yet.
    CardPurchase { name: String, account: Account },
    Debt {
        account: Account,
        estimated_bill: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// Overdue debts keep the original due date and are applied to today's close.
    pub day: Date,
    pub amount: Option<Minor>,
    pub source: Source,
}

impl Event {
    pub fn currency(&self) -> Currency {
        match &self.source {
            Source::Debt { account, .. } | Source::CardPurchase { account, .. } => {
                account.currency()
            }
            Source::Fixed { .. } => Currency::CNY,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Balance {
    pub day: Date,
    pub minor: Minor,
}

#[derive(Debug, Default, Clone)]
pub struct AccountFlow {
    pub basis: Option<Date>,
    pub opening: Option<Minor>,
    pub reserved: Minor,
    pub events: Vec<Event>,
    pub low: Option<Balance>,
    pub first_gap: Option<Balance>,
    pub closing: Option<Minor>,
    // Sparse closes: a portfolio with many idle accounts needs no daily arrays.
    changes: Vec<(Date, Option<Minor>)>,
}

#[derive(Debug)]
pub struct Forecast {
    pub today: Date,
    pub through: Date,
    pub accounts: BTreeMap<Account, AccountFlow>,
    /// A plan without a live funding account cannot be assigned to a wallet.
    pub unassigned: Vec<Event>,
    /// Ordinary due notices superseded by actual or native repayments.
    pub covered: Vec<String>,
}

/// A one-occurrence change, not a new payment or a plan revision.
pub struct ExpenseScenario {
    pub before: Minor,
    pub after: Minor,
    pub projection: AccountFlow,
}

impl Forecast {
    /// Change the cost of one uniquely identified fixed expense. A negative
    /// change lowers spending. No other occurrence, debt or wallet moves.
    pub fn change_expense(
        &self,
        account: &Account,
        day: Date,
        name: &str,
        change: Minor,
    ) -> Result<ExpenseScenario, &'static str> {
        let original = self.accounts.get(account).ok_or("account_unavailable")?;
        let mut matches=original.events.iter().enumerate().filter(|(_,event)| {
            event.day==day && matches!(&event.source,Source::Fixed{name:label,kind:Kind::Expense,..} if label==name)
        });
        let Some((index, event)) = matches.next() else {
            return Err("expense_not_found");
        };
        if matches.next().is_some() {
            return Err("ambiguous_expense");
        }
        let before = event
            .amount
            .and_then(i64::checked_neg)
            .ok_or("expense_amount_unknown")?;
        let after = before
            .checked_add(change)
            .filter(|&n| n >= 0 && n != before)
            .ok_or("invalid_expense_change")?;
        let mut projection = AccountFlow {
            basis: original.basis,
            opening: original.opening,
            reserved: original.reserved,
            events: original.events.clone(),
            ..Default::default()
        };
        if after == 0 {
            projection.events.remove(index);
        } else {
            projection.events[index].amount = Some(-after);
        }
        projection.summarize(self.today)?;
        Ok(ExpenseScenario {
            before,
            after,
            projection,
        })
    }

    /// One close per calendar day, not one observation per payment.
    pub fn series(&self, account: &Account) -> Vec<Balance> {
        let Some(flow) = self.accounts.get(account) else {
            return vec![];
        };
        let Some(mut amount) = flow.opening else {
            return vec![];
        };
        let mut changes = flow.changes.iter().peekable();
        let mut points = vec![];
        let mut day = self.today;
        loop {
            if let Some((_, close)) = changes.next_if(|(date, _)| *date == day) {
                let Some(close) = close else {
                    break;
                };
                amount = *close;
            }
            points.push(Balance { day, minor: amount });
            if day == self.through {
                break;
            }
            day = day.tomorrow().expect("date precedes forecast end");
        }
        points
    }

    fn add(&mut self, funding: Option<&Account>, event: Event) {
        if event.day > self.through || event.amount == Some(0) {
            return;
        }
        match funding.and_then(|account| self.accounts.get_mut(account)) {
            Some(row) => row.events.push(event),
            None => self.unassigned.push(event),
        }
    }
}

impl AccountFlow {
    /// Closing balance on a day within the forecast. Unknown changes
    /// propagate forward, including across days with no events.
    pub fn close_on(&self, day: Date) -> Option<Minor> {
        self.changes
            .iter()
            .rev()
            .find(|(date, _)| *date <= day)
            .map_or(self.opening, |(_, close)| *close)
    }

    fn summarize(&mut self, today: Date) -> Result<(), &'static str> {
        self.events.sort_by_key(|e| e.day);
        let Some(mut amount) = self.opening else {
            return Ok(());
        };
        let mut events = self.events.iter().peekable();
        if events.peek().is_none_or(|e| e.day > today) {
            self.low = Some(Balance {
                day: today,
                minor: amount,
            });
        }
        while let Some(first) = events.peek() {
            let day = first.day.max(today);
            let mut net = 0_i128;
            while let Some(event) = events.next_if(|e| e.day <= day) {
                let Some(delta) = event.amount else {
                    // Later lows are unknown, but an earlier shortfall still happened.
                    self.changes.push((day, None));
                    self.low = None;
                    return Ok(());
                };
                net += i128::from(delta);
            }
            amount = i64::try_from(i128::from(amount) + net).map_err(|_| "cash flow overflow")?;
            self.changes.push((day, Some(amount)));
            let close = Balance { day, minor: amount };
            if self.low.is_none_or(|p| amount < p.minor) {
                self.low = Some(close);
            }
            // A negative opening alone is for balance reconciliation, not a due notice.
            if amount < 0 && net < 0 && self.first_gap.is_none() {
                self.first_gap = Some(close);
            }
        }
        self.closing = Some(amount);
        Ok(())
    }
}

pub struct Ledger<'a> {
    pub accounts: &'a [Account],
    pub archived: &'a [Account],
    pub entries: &'a [Transaction],
    pub checks: &'a [BalanceCheck],
    pub plans: &'a Plans,
}

/// The first statement that includes a charge, followed by its payment day.
/// Short months clamp independently; a February charge cannot move March's anchor.
fn card_day(charge: Date, statement: i8, due: i8) -> Option<Date> {
    let close = month(charge, 0, statement)?;
    let close = if charge > close {
        month(close, 1, statement)?
    } else {
        close
    };
    let payment = month(close, 0, due)?;
    if payment > close {
        Some(payment)
    } else {
        month(close, 1, due)
    }
}

impl Ledger<'_> {
    /// Today is the opening point (including arrears); N days ahead is inclusive,
    /// the same cutoff as the account's upcoming payments.
    pub fn forecast(
        &self,
        today: Date,
        days: u8,
        fixed: &[Fixed],
    ) -> Result<Forecast, &'static str> {
        if !matches!(days, 7 | 30 | 90) {
            return Err("invalid cash flow horizon");
        }
        let through = today
            .checked_add(Span::new().days(days))
            .map_err(|_| "invalid cash flow end")?;
        let balances = own_balances_checked(self.entries.iter().filter(|t| t.at.date() <= today))
            .map_err(|_| "cash balance overflow")?;
        let checked = balance_dates(self.entries, self.checks, today);
        let mut accounts = BTreeMap::new();
        for a in self
            .accounts
            .iter()
            .filter(|a| a.is_settlement_cash(a.currency()) && !self.archived.contains(a))
        {
            let basis = checked.get(a).copied();
            let reserved = match self.plans.get(a).map(|p| p.terms) {
                Some(Terms::Reserve { minor }) => minor,
                _ => 0,
            };
            accounts.insert(
                a.clone(),
                AccountFlow {
                    basis,
                    reserved,
                    opening: basis.map(|_| balances.get(a).copied().unwrap_or_default()),
                    ..Default::default()
                },
            );
        }
        let mut result = Forecast {
            today,
            through,
            accounts,
            unassigned: vec![],
            covered: vec![],
        };
        for (a, plan) in self.plans {
            if self.archived.contains(a) || matches!(plan.terms, Terms::Reserve { .. }) {
                continue;
            }
            let funding = plan.funding.as_ref();
            let mut scheduled = Vec::new();
            let due = plan
                .schedule(
                    a,
                    self.entries,
                    self.checks,
                    today,
                    through,
                    |day, amount| {
                        scheduled.push((day, amount));
                    },
                )
                .ok_or("invalid repayment schedule")?;
            let debit = |day, amount: Option<Minor>, estimated_bill| Event {
                day,
                amount: amount.map(|v| -v),
                source: Source::Debt {
                    account: a.clone(),
                    estimated_bill,
                },
            };
            let Some(payment) = due.amounts else {
                result.add(funding, debit(due.day, None, false));
                continue;
            };
            for (day, amount) in scheduled {
                result.add(funding, debit(day, Some(amount), false));
            }
            if let Terms::Card {
                statement_day,
                due_day,
            } = plan.terms
            {
                let outstanding = balances
                    .get(a)
                    .copied()
                    .unwrap_or_default()
                    .min(0)
                    .checked_neg()
                    .ok_or("card balance overflow")?;
                let unbilled = outstanding - payment.principal;
                if unbilled > 0 {
                    let next =
                        card_day(today, statement_day, due_day).ok_or("invalid card due date")?;
                    result.add(funding, debit(next, Some(unbilled), true));
                }
            }
        }
        let mut matched_postings = BTreeSet::new();
        for plan in fixed {
            if !matches!(plan.months, 1 | 3 | 12)
                || !(1..=31).contains(&plan.anchor)
                || plan.due < today
                || plan.amount <= 0
                || plan.first_amount.is_some_and(|n| n <= 0)
                || plan.end.is_some_and(|day| day < plan.due)
                || plan.debt.as_ref().is_some_and(|a| {
                    plan.kind != Kind::Repayment
                        || a.kind() != AccountKind::Liabilities
                        || a.currency() != Currency::CNY
                        || !a.is_cash()
                })
                || plan.account.as_ref().is_some_and(|a| {
                    a.currency() != Currency::CNY
                        || !a.is_cash()
                        || (a.kind() == AccountKind::Liabilities && plan.kind != Kind::Expense)
                })
            {
                return Err("invalid fixed cash plan");
            }
            // A linked card's live billing schedule owns its payments, including
            // partial credits and uncertain statements. Equal amounts on the
            // same day, even from the same bank, do not identify a card.
            if let Some(card) = &plan.debt
                && !self.archived.contains(card)
                && self
                    .plans
                    .get(card)
                    .is_some_and(|p| matches!(p.terms, Terms::Card { .. }))
            {
                result.covered.push(plan.key.clone());
                continue;
            }
            let mut day = plan.due;
            for n in 0.. {
                if day > through || plan.end.is_some_and(|end| day > end) {
                    break;
                }
                let account = plan.account.as_ref();
                let mut funding = account;
                let amount = if n == 0 {
                    plan.first_amount.unwrap_or(plan.amount)
                } else {
                    plan.amount
                };
                let mut event = Event {
                    day,
                    amount: Some(if plan.kind == Kind::Income {
                        amount
                    } else {
                        -amount
                    }),
                    source: Source::Fixed {
                        name: plan.name.clone(),
                        key: plan.key.clone(),
                        kind: plan.kind,
                    },
                };
                let mut mirrored = false;
                if let Some(card) = account.filter(|a| a.kind() == AccountKind::Liabilities) {
                    // A credit purchase never debits cash on the purchase day.
                    let billing = self
                        .plans
                        .get(card)
                        .filter(|_| !self.archived.contains(card));
                    if let Some(Terms::Card {
                        statement_day,
                        due_day,
                    }) = billing.map(|p| p.terms)
                    {
                        funding = billing.and_then(|p| p.funding.as_ref());
                        event.day =
                            card_day(day, statement_day, due_day).ok_or("invalid card due date")?;
                    } else {
                        funding = None;
                        event.source = Source::CardPurchase {
                            name: plan.name.clone(),
                            account: card.clone(),
                        };
                    }
                } else if let Some(debt) = &plan.debt {
                    if !self.accounts.contains(debt) || self.archived.contains(debt) {
                        funding = None;
                    } else if n == 0
                        && let Some(bank) = funding
                        && let Some(id) = self.posted_repayment(bank, debt, amount, plan.due, today)
                    {
                        mirrored = matched_postings.insert(id);
                    }
                }
                if !mirrored {
                    result.add(funding, event);
                } else if n == 0 {
                    result.covered.push(plan.key.clone());
                }
                let Some(next) = month(plan.due, (n + 1) * i32::from(plan.months), plan.anchor)
                    .filter(|next| *next > day)
                else {
                    break;
                };
                day = next;
            }
        }
        for flow in result.accounts.values_mut() {
            flow.summarize(today)?;
        }
        result.unassigned.sort_by_key(|event| event.day);
        Ok(result)
    }

    fn posted_repayment(
        &self,
        bank: &Account,
        debt: &Account,
        amount: Minor,
        due: Date,
        today: Date,
    ) -> Option<&str> {
        if due.since(today).ok()?.get_days() > 3 {
            return None;
        }
        let mut matches = self.entries.iter().filter(|t| {
            let at = t.at.date();
            at <= today
                && due.since(at).is_ok_and(|s| s.get_days() <= 3)
                && t.amount_in(bank) == -amount
                && t.amount_in(debt) == amount
        });
        let paid = matches.next()?;
        matches.next().is_none().then_some(&paid.id)
    }
}
