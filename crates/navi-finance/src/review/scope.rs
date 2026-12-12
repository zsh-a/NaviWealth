//! Select expense postings once, independently of presentation and grouping.
use super::*;
use crate::account::Account;

pub struct ExpenseScope<'a> {
    pub dates: std::ops::RangeInclusive<Date>,
    pub currency: Currency,
    pub filter: &'a str,
    pub exclude: &'a str,
    pub omit_largest: bool,
    pub merchant: Option<&'a str>,
    pub category: Option<&'a Account>,
}

pub struct Expense<'a> {
    pub transaction: &'a Transaction,
    pub accounts: String,
    pub parts: Vec<(&'a Account, Minor)>,
}

impl ExpenseScope<'_> {
    /// Use stable aliases for free text, never the currently selected UI language.
    /// A drill-down must omit the same transaction as its parent report.
    pub fn select<'a>(
        &self,
        entries: &'a [Transaction],
        alias: impl Fn(&Account) -> String,
    ) -> Vec<Expense<'a>> {
        let filter = self.filter.to_lowercase();
        let exclude = self
            .exclude
            .split([',', '，'])
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        let mut rows = Vec::new();
        let mut largest = None;
        for t in entries
            .iter()
            .rev()
            .filter(|t| self.dates.contains(&t.at.date()))
        {
            let accounts = t
                .own_postings()
                .map(|p| p.account.name())
                .collect::<Vec<_>>()
                .join(" / ");
            let merchant = t.payee.trim();
            let mut parts = Vec::new();
            let mut total = 0i128;
            for p in &t.postings {
                if p.account.kind() != AccountKind::Expenses
                    || p.account.currency() != self.currency
                {
                    continue;
                }
                if !filter.is_empty() || !exclude.is_empty() {
                    let label = format!(
                        "{merchant} {} {} {accounts} {}",
                        p.account.as_str(),
                        alias(&p.account),
                        t.note
                    )
                    .to_lowercase();
                    if !label.contains(&filter) || exclude.iter().any(|e| label.contains(e)) {
                        continue;
                    }
                }
                total += i128::from(p.amount);
                if self.category.is_none_or(|a| a == &p.account) {
                    parts.push((&p.account, p.amount));
                }
            }
            if self.omit_largest && total > 0 {
                largest = largest.max(Some((total, t.id.as_str())));
            }
            if !parts.is_empty() && self.merchant.is_none_or(|name| name == merchant) {
                rows.push(Expense {
                    transaction: t,
                    accounts,
                    parts,
                });
            }
        }
        if let Some((_, id)) = largest {
            rows.retain(|row| row.transaction.id != id);
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        account::defaults,
        journal::{Entry, Source, spend},
    };

    #[test]
    fn bilingual_exclusions_and_largest_survive_drill_down() {
        let date = "2026-12-01".parse::<Date>().unwrap();
        let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
        let meal = defaults::expense("餐饮");
        let purchase = |id: &str, amount| {
            spend(
                Entry {
                    id: id.into(),
                    at: date.at(12, 0, 0, 0),
                    payee: id.into(),
                    note: String::new(),
                    source: Source::Manual,
                },
                &cash,
                &meal,
                amount,
            )
            .unwrap()
        };
        let ledger = [purchase("cafe", 100), purchase("hotel", 200)];
        let mut scope = ExpenseScope {
            dates: date..=date,
            currency: Currency::CNY,
            filter: "",
            exclude: "Dining",
            omit_largest: true,
            merchant: Some("cafe"),
            category: Some(&meal),
        };
        let alias = |_: &Account| String::from("Dining");
        assert!(scope.select(&ledger, alias).is_empty());
        scope.exclude = "餐饮";
        assert!(scope.select(&ledger, alias).is_empty());
        scope.exclude = "";
        assert_eq!(scope.select(&ledger, alias)[0].transaction.id, "cafe");
    }
}
