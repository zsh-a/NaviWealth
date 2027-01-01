//! Untrusted recognition drafts. Missing information stays missing; only an
//! explicitly confirmed, complete draft can become balanced journal postings.

use crate::{
    account::{Account, AccountKind, defaults},
    journal::{self, Entry, Transaction},
    money,
};
use jiff::civil::{Date, Time};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Expense,
    Income,
    Transfer,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoneyDraft {
    pub kind: Kind,
    /// Decimal text in `currency`, never a floating-point approximation.
    pub amount: Option<String>,
    pub currency: String,
    pub account: Option<Account>,
    pub other_account: Option<Account>,
    pub category: Option<Account>,
    pub time: Option<Time>,
    pub payee: String,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Missing {
    #[error("invalid recognition values")]
    Invalid,
    #[error("amount")]
    Amount,
    #[error("account")]
    Account,
    #[error("category")]
    Category,
    #[error("destination account")]
    OtherAccount,
}

impl MoneyDraft {
    /// Reject invalid values; null is allowed so the UI can ask only for what
    /// is missing. Currency must match every selected account; equity is forbidden.
    pub fn valid(&self) -> bool {
        crate::currency::Currency::parse(&self.currency).is_some()
            && if self.kind == Kind::Transfer {
                self.category.is_none()
            } else {
                self.other_account.is_none()
            }
            && self
                .amount
                .as_ref()
                .is_none_or(|v| money::parse(v, false).is_some_and(|n| n > 0))
            && self
                .account
                .as_ref()
                .is_none_or(|a| a.is_cash() && a.currency().code() == self.currency)
            && self
                .other_account
                .as_ref()
                .is_none_or(|a| a.is_cash() && a.currency().code() == self.currency)
            && self.category.as_ref().is_none_or(|a| {
                a.kind()
                    == if self.kind == Kind::Income {
                        AccountKind::Income
                    } else {
                        AccountKind::Expenses
                    }
                    && defaults::all()
                        .iter()
                        .any(|d| d.kind() == a.kind() && d.name() == a.name())
                    && a.currency().code() == self.currency
            })
            && self.payee.chars().count() <= 120
            && self.note.chars().count() <= 500
    }

    pub fn transaction(&self, mut entry: Entry, day: Date) -> Result<Transaction, Missing> {
        if !self.valid() {
            return Err(Missing::Invalid);
        }
        let amount = self
            .amount
            .as_ref()
            .and_then(|v| money::parse(v, false))
            .filter(|n| *n > 0)
            .ok_or(Missing::Amount)?;
        let account = self
            .account
            .as_ref()
            .filter(|a| a.is_cash() && a.currency().code() == self.currency)
            .ok_or(Missing::Account)?;
        entry.at = day.to_datetime(self.time.unwrap_or(entry.at.time()));
        entry.payee.clone_from(&self.payee);
        entry.note.clone_from(&self.note);
        match self.kind {
            Kind::Transfer => {
                let other = self.other_account.as_ref().ok_or(Missing::OtherAccount)?;
                journal::transfer(entry, account, other, amount).map_err(|_| Missing::OtherAccount)
            }
            Kind::Expense | Kind::Income => {
                let category = self.category.as_ref().ok_or(Missing::Category)?;
                if self.kind == Kind::Expense {
                    journal::spend(entry, account, category, amount)
                } else {
                    journal::receive(entry, account, category, amount)
                }
                .map_err(|_| Missing::Category)
            }
        }
    }
}
