//! Explain the posted net without confusing refunds with purchase frequency.
use crate::{
    account::AccountKind,
    currency::Currency,
    journal::{ExpenseType, Transaction},
};
use jiff::civil::Date;
use std::{collections::BTreeMap, ops::RangeInclusive};

#[derive(Default, Debug, PartialEq)]
pub struct Mix {
    pub purchases: usize,
    pub routine: i128,
    pub fixed: i128,
    pub one_off: i128,
    pub refunds: i128,
}
impl Mix {
    pub fn net(&self) -> i128 {
        self.routine + self.fixed + self.one_off - self.refunds
    }
    fn add(&mut self, expense_type: ExpenseType, n: i128) {
        self.purchases += usize::from(n > 0);
        if n < 0 {
            self.refunds -= n
        } else {
            match expense_type {
                ExpenseType::Routine => self.routine += n,
                ExpenseType::Fixed => self.fixed += n,
                ExpenseType::OneOff => self.one_off += n,
            }
        }
    }
}
#[derive(Default)]
pub struct Period<'a> {
    pub total: Mix,
    pub categories: BTreeMap<&'a str, Mix>,
    pub merchants: BTreeMap<&'a str, i128>,
}

pub fn period<'a>(
    entries: &'a [Transaction],
    days: RangeInclusive<Date>,
    currency: Currency,
) -> Period<'a> {
    let mut result = Period::default();
    for entry in entries.iter().filter(|t| days.contains(&t.at.date())) {
        // As in drivers::compare, net splits within each entry before counting payments.
        let mut postings = BTreeMap::<_, i128>::new();
        for p in entry.postings.iter().filter(|p| {
            p.account.kind() == AccountKind::Expenses && p.account.currency() == currency
        }) {
            *postings.entry(p.account.as_str()).or_default() += i128::from(p.amount);
        }
        let net = postings.values().sum();
        result.total.add(entry.expense_type, net);
        for (name, amount) in postings {
            result
                .categories
                .entry(name)
                .or_default()
                .add(entry.expense_type, amount);
        }
        if net > 0 && !entry.payee.trim().is_empty() {
            *result.merchants.entry(entry.payee.as_str()).or_default() += net;
        }
    }
    result
}

impl<'a> Period<'a> {
    /// Rank comparable categories by absolute movement in the direction of the
    /// overall change. An unobserved category has no comparable baseline.
    pub fn driver<'b>(&'b self, prior: &'b Period<'a>) -> Option<(&'a str, &'b Mix, &'b Mix)> {
        let direction = self.total.net().cmp(&prior.total.net());
        self.categories
            .iter()
            .filter_map(|(&name, now)| {
                let before = prior.categories.get(name)?;
                (now.net() != before.net() && now.net().cmp(&before.net()) == direction)
                    .then_some((name, now, before))
            })
            .max_by_key(|(_, now, before)| now.net().abs_diff(before.net()))
    }
    pub fn new_merchants(&self, prior: &Self) -> (usize, i128) {
        if prior.categories.is_empty() {
            return (0, 0);
        }
        self.merchants
            .iter()
            .filter(|(name, _)| !prior.merchants.contains_key(**name))
            .fold((0, 0), |(count, amount), (_, n)| (count + 1, amount + n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        account::{Account, defaults},
        journal::{self, Entry, Source},
        review::{FlowKind, flow_in},
    };
    #[test]
    fn compare_posted_purchases_and_refunds_without_mixing_currencies() {
        let day = "2026-06-02".parse::<Date>().unwrap();
        let prev = day.yesterday().unwrap();
        let buy = |at: Date, name: &str, amount: i64, kind| {
            let e = Entry {
                id: format!("{name}-{amount}"),
                payee: name.into(),
                note: String::new(),
                source: Source::Manual,
                at: at.at(8, 0, 0, 0),
            };
            let mut t = journal::spend(
                e,
                &Account::parse("资产:Wallet").unwrap(),
                &defaults::expense("餐饮"),
                amount.abs(),
            )
            .unwrap();
            if amount < 0 {
                for p in &mut t.postings {
                    p.amount = -p.amount;
                }
            }
            t.expense_type = kind;
            t
        };
        use ExpenseType::*;
        let entries = vec![
            buy(prev, "Tea", 1500, Routine),
            buy(day, "Tea", 1800, Routine),
            buy(day, "Tea", -500, Routine),
            buy(day, "Lunch", 700, Fixed),
            buy(day, "Travel", 23000, OneOff),
        ];
        let a = period(&entries, day..=day, Currency::CNY);
        let b = period(&entries, prev..=prev, Currency::CNY);
        assert_eq!(
            a.total,
            Mix {
                purchases: 3,
                routine: 1800,
                fixed: 700,
                one_off: 23000,
                refunds: 500
            }
        );
        assert_eq!(
            a.total.net(),
            flow_in(&entries, day, day, Currency::CNY, FlowKind::Spending).total
        );
        assert_eq!(a.new_merchants(&b), (2, 23700));
        assert_eq!(a.driver(&b).unwrap().2.purchases, 1);
        assert_eq!(
            period(&entries, day..=day, Currency::USD).total,
            Mix::default()
        );
    }
}
