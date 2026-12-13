//! The edit draft: its fields, the remembered values that decide
//! whether closing needs a confirmation, and its translation to and from the
//! supported two-posting (or exchange) transactions.

use jiff::civil::{Date, Time};
use navi_finance::{
    account::Account,
    journal::{self, Entry, Source, Transaction},
    money,
};
use nsh_core::prelude::*;

use crate::i18n::s;

pub(super) use crate::features::records::record_labels::{Kind, parts};

#[derive(Clone, Copy)]
pub(super) struct Own {
    pub(super) selected: Signal<String>,
}

impl Own {
    pub(super) fn new(account: Option<Account>) -> Self {
        Self {
            selected: signal(account.map(|a| a.to_string()).unwrap_or_default()),
        }
    }

    pub(super) fn account(self) -> Option<Account> {
        Account::parse(&self.selected.get())
            .ok()
            .filter(|a| a.is_cash())
    }
}

#[derive(Clone, Copy)]
pub(super) struct Form {
    pub(super) kind: Signal<Kind>,
    pub(super) amount: Signal<String>,
    pub(super) received: Signal<String>,
    pub(super) day: Signal<String>,
    pub(super) time: Signal<String>,
    pub(super) own: Own,
    pub(super) other: Own,
    pub(super) category: Signal<String>,
    pub(super) payee: Signal<String>,
    pub(super) memo: Signal<String>,
}

#[derive(PartialEq)]
pub(super) struct Values {
    kind: Kind,
    amount: String,
    received: String,
    day: String,
    time: String,
    own: String,
    other: String,
    category: String,
    payee: String,
    memo: String,
}

impl Form {
    pub(super) fn restore(self, saved: &Values) {
        self.kind.set(saved.kind);
        self.amount.set(saved.amount.clone());
        self.received.set(saved.received.clone());
        self.day.set(saved.day.clone());
        self.time.set(saved.time.clone());
        self.own.selected.set(saved.own.clone());
        self.other.selected.set(saved.other.clone());
        self.category.set(saved.category.clone());
        self.payee.set(saved.payee.clone());
        self.memo.set(saved.memo.clone());
    }

    pub(super) fn swap_accounts(self) {
        let Some((from, to)) = self.own.account().zip(self.other.account()) else {
            return;
        };
        fn swap<T: Clone + 'static>(a: Signal<T>, b: Signal<T>) {
            let previous = a.get_untracked();
            a.set(b.get_untracked());
            b.set(previous);
        }
        batch(|| {
            swap(self.own.selected, self.other.selected);
            if from.currency() != to.currency() {
                swap(self.amount, self.received);
            }
        });
    }

    pub(super) fn values(self) -> Values {
        Values {
            kind: self.kind.get(),
            amount: self.amount.get(),
            received: self.received.get(),
            day: self.day.get(),
            time: self.time.get(),
            own: self.own.selected.get(),
            other: self.other.selected.get(),
            category: self.category.get(),
            payee: self.payee.get(),
            memo: self.memo.get(),
        }
    }

    pub(super) fn build(self, id: String, source: Source) -> Result<Transaction, &'static str> {
        let amount = money::parse(&self.amount.get(), false)
            .filter(|n| *n > 0)
            .ok_or(s().error_money)?;
        let day: Date = self
            .day
            .get()
            .trim()
            .parse()
            .map_err(|_| s().error_transaction_date)?;
        let time: Time = self
            .time
            .get()
            .trim()
            .parse()
            .map_err(|_| s().error_transaction_date)?;
        let own = self.own.account().ok_or(s().error_account)?;
        let entry = Entry {
            id,
            at: day.to_datetime(time),
            payee: self.payee.get().trim().to_owned(),
            note: self.memo.get().trim().to_owned(),
            source,
        };
        match self.kind.get() {
            Kind::Expense => {
                let category =
                    Account::parse(&self.category.get()).map_err(|_| s().error_account)?;
                journal::spend(entry, &own, &category.in_currency(own.currency()), amount)
                    .map_err(|_| s().error_account)
            }
            Kind::Income => {
                let category =
                    Account::parse(&self.category.get()).map_err(|_| s().error_account)?;
                journal::receive(entry, &own, &category.in_currency(own.currency()), amount)
                    .map_err(|_| s().error_account)
            }
            Kind::Transfer => {
                let other = self.other.account().ok_or(s().error_account)?;
                if own.currency() == other.currency() {
                    journal::transfer(entry, &own, &other, amount)
                } else {
                    let received = money::parse(&self.received.get(), false)
                        .filter(|v| *v > 0)
                        .ok_or(s().error_money)?;
                    journal::exchange(entry, &own, &other, amount, received)
                }
                .map_err(|_| s().error_transfer)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use navi_finance::account::{AccountKind, defaults};

    use super::*;

    #[test]
    fn simple_editor_round_trips_all_three_posting_directions() {
        let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
        let card = Account::new(AccountKind::Liabilities, "Card").unwrap();
        let entry = || Entry {
            id: "t".into(),
            at: "2026-11-14T12:30:00".parse().unwrap(),
            payee: "Shop".into(),
            note: String::new(),
            source: Source::Manual,
        };
        let expense = journal::spend(entry(), &card, &defaults::expense("餐饮"), 3150).unwrap();
        assert_eq!(
            parts(&expense),
            Some((Kind::Expense, card.clone(), defaults::expense("餐饮"), 3150))
        );
        let income = journal::receive(entry(), &cash, &defaults::income("工资"), 10000).unwrap();
        assert_eq!(
            parts(&income),
            Some((Kind::Income, cash.clone(), defaults::income("工资"), 10000))
        );
        let repayment = journal::transfer(entry(), &cash, &card, 3150).unwrap();
        assert_eq!(parts(&repayment), Some((Kind::Transfer, cash, card, 3150)));
    }

    #[test]
    fn opening_balance_is_not_silently_rewritten_as_spending() {
        let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
        let entry = Entry {
            id: "t".into(),
            at: "2026-11-14T12:30:00".parse().unwrap(),
            payee: String::new(),
            note: String::new(),
            source: Source::Manual,
        };
        assert!(parts(&journal::opening(entry, &cash, 10000).unwrap()).is_none());
    }
}
