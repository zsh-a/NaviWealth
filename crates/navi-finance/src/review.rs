//! Recorded spending, derived exclusively from expense postings.
use crate::{
    account::AccountKind,
    currency::Currency,
    journal::Transaction,
    money::{self, Minor},
};
use jiff::civil::Date;
use std::collections::BTreeMap;

pub mod drivers;
pub mod mix;
pub mod scope;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spending {
    pub total: Minor,
    /// Expense records, including refunds; absence is distinct from zero.
    pub records: usize,
    /// Largest net categories first, with stable alphabetical ties.
    pub categories: Vec<(String, Minor)>,
}

/// Recorded income in its native currency, including reversals. This is the
/// income-account view of the journal, not net-worth attribution (which moves
/// investment income into the investment contribution).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Income {
    pub total: Minor,
    pub records: usize,
    pub categories: Vec<(String, Minor)>,
}

/// One shared category calculation for native figures and exact paged
/// projections. Keep wide sums until the caller applies its numeric contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowKind {
    Spending,
    Income,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowTotals {
    pub total: i128,
    pub records: usize,
    /// All observed categories, including net-zero, largest first.
    pub categories: Vec<(String, i128)>,
}

/// A comparison against a positive recorded baseline. Direction comes from
/// the amounts, never from the rounded display percentage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelativeChange {
    Increase(String),
    Decrease(String),
    Unchanged,
}

/// Round the absolute change to tenths of a percent, ties away from zero.
/// Keep sub-resolution changes distinct from exact equality.
pub fn relative_change(current: i128, previous: i128) -> Option<RelativeChange> {
    if previous <= 0 {
        return None;
    }
    if current == previous {
        return Some(RelativeChange::Unchanged);
    }
    let base = previous as u128;
    let tenths = current
        .abs_diff(previous)
        .checked_mul(1000)?
        .checked_add(base / 2)?
        / base;
    let percent = if tenths == 0 {
        "<0.1%".to_owned()
    } else {
        format!("{}.{}%", tenths / 10, tenths % 10)
    };
    Some(if current > previous {
        RelativeChange::Increase(percent)
    } else {
        RelativeChange::Decrease(percent)
    })
}

pub fn flow_in(
    entries: &[Transaction],
    from: Date,
    to: Date,
    currency: Currency,
    kind: FlowKind,
) -> FlowTotals {
    flow_in_refs(entries, from, to, currency, kind)
}

/// The same accounting rule over borrowed rows selected by a projection.
/// This avoids cloning complete transactions only to aggregate one day.
pub fn flow_in_refs<'a>(
    entries: impl IntoIterator<Item = &'a Transaction>,
    from: Date,
    to: Date,
    currency: Currency,
    kind: FlowKind,
) -> FlowTotals {
    let (account_kind, sign) = match kind {
        FlowKind::Spending => (AccountKind::Expenses, 1),
        FlowKind::Income => (AccountKind::Income, -1),
    };
    let mut categories = BTreeMap::<String, i128>::new();
    let mut records = 0;
    for entry in entries
        .into_iter()
        .filter(|t| t.at.date() >= from && t.at.date() <= to)
    {
        let mut present = false;
        for posting in &entry.postings {
            if posting.account.kind() == account_kind && posting.account.currency() == currency {
                // Income is credited; expense is debited.
                *categories.entry(posting.account.to_string()).or_default() +=
                    sign * i128::from(posting.amount);
                present = true;
            }
        }
        records += usize::from(present);
    }
    let total = categories.values().copied().sum();
    let mut categories: Vec<_> = categories.into_iter().collect();
    categories.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    FlowTotals {
        total,
        records,
        categories,
    }
}

impl FlowTotals {
    fn saturated(self) -> (Minor, usize, Vec<(String, Minor)>) {
        let mut categories: Vec<_> = self
            .categories
            .into_iter()
            .map(|(name, value)| (name, money::saturate(value)))
            .collect();
        // Existing native totals use minor-unit saturation; retain their
        // alphabetical tie ordering after projection.
        categories.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        (money::saturate(self.total), self.records, categories)
    }
}

pub fn income_in(entries: &[Transaction], from: Date, to: Date, currency: Currency) -> Income {
    let (total, records, categories) =
        flow_in(entries, from, to, currency, FlowKind::Income).saturated();
    Income {
        total,
        records,
        categories,
    }
}

pub fn spending(entries: &[Transaction], from: Date, to: Date) -> Spending {
    spending_in(entries, from, to, Currency::CNY)
}

pub fn spending_in(entries: &[Transaction], from: Date, to: Date, currency: Currency) -> Spending {
    let (total, records, categories) =
        flow_in(entries, from, to, currency, FlowKind::Spending).saturated();
    Spending {
        total,
        records,
        categories,
    }
}

/// The exact rows behind a total/category. Newest first, including refunds.
pub fn transactions(
    entries: &[Transaction],
    from: Date,
    to: Date,
    category: Option<&str>,
) -> Vec<Transaction> {
    transactions_in(entries, from, to, category, Currency::CNY)
}

pub fn transactions_in(
    entries: &[Transaction],
    from: Date,
    to: Date,
    category: Option<&str>,
    currency: Currency,
) -> Vec<Transaction> {
    let mut rows: Vec<_> = entries
        .iter()
        .filter(|t| {
            t.at.date() >= from
                && t.at.date() <= to
                && t.postings.iter().any(|p| {
                    p.account.kind() == AccountKind::Expenses
                        && p.account.currency() == currency
                        && category.is_none_or(|c| p.account.as_str() == c)
                })
        })
        .cloned()
        .collect();
    rows.sort_by(|a, b| b.at.cmp(&a.at).then(a.id.cmp(&b.id)));
    rows
}

/// Current periods compare the same number of elapsed calendar days;
/// completed periods compare their full predecessor (including short months).
pub fn comparison_end(
    from: Date,
    to: Date,
    previous_from: Date,
    previous_to: Date,
    today: Date,
) -> Date {
    if today > to {
        return previous_to;
    }
    let elapsed = (today - from).get_days().max(0);
    previous_from
        .checked_add(jiff::Span::new().days(elapsed))
        .unwrap_or(previous_to)
        .min(previous_to)
}

/// A period's cash flow in one currency for the Review Sankey: where money came from and where
/// it went, from confirmed income and expense postings and holding buys. Transfers between own
/// accounts and balance-check corrections move nothing here. Both sides sum to [`CashFlow::total`]
/// exactly: a net refund category counts as a source, a net income reversal as a use, and when
/// uses exceed sources the difference is drawn from savings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CashFlow {
    /// Income categories (and net refunds), largest first.
    pub sources: Vec<(String, Minor)>,
    /// Spending categories (and net income reversals), largest first.
    pub uses: Vec<(String, Minor)>,
    /// Cost of holdings bought.
    pub buys: Minor,
    /// What stayed: sources minus uses and buys, when positive.
    pub kept: Minor,
    /// Drawn from savings: uses and buys beyond the sources, when positive.
    pub drawn: Minor,
}

impl CashFlow {
    /// The exact total of each side.
    pub fn total(&self) -> Minor {
        let sources: Minor = self.sources.iter().map(|(_, v)| v).sum();
        sources + self.drawn
    }

    pub fn is_empty(&self) -> bool {
        self.sources.is_empty() && self.uses.is_empty() && self.buys == 0
    }
}

/// Cash-flow amounts and both full sides must fit in native minor units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("cash flow exceeds native money range")]
pub struct CashFlowOverflow;

pub fn cash_flow(
    entries: &[Transaction],
    from: Date,
    to: Date,
    currency: Currency,
) -> Result<CashFlow, CashFlowOverflow> {
    let project = |value| i64::try_from(value).map_err(|_| CashFlowOverflow);
    let mut categories = BTreeMap::<String, i128>::new();
    let mut buys: i128 = 0;
    for entry in entries
        .iter()
        .filter(|t| t.at.date() >= from && t.at.date() <= to)
        .filter(|t| !matches!(t.source, crate::journal::Source::BalanceCheck))
    {
        let investment = matches!(entry.source, crate::journal::Source::Investment { .. });
        for p in entry
            .postings
            .iter()
            .filter(|p| p.account.currency() == currency)
        {
            match p.account.kind() {
                // Positive: money received (income is credited); negative: money spent.
                AccountKind::Income => {
                    *categories.entry(p.account.to_string()).or_default() -= i128::from(p.amount)
                }
                AccountKind::Expenses => {
                    *categories.entry(p.account.to_string()).or_default() -= i128::from(p.amount)
                }
                _ if investment && p.account.is_holding() && p.amount > 0 => {
                    buys += i128::from(p.amount)
                }
                _ => {}
            }
        }
    }
    let mut sources = Vec::new();
    let mut uses = Vec::new();
    for (name, value) in categories {
        match value.cmp(&0) {
            std::cmp::Ordering::Greater => sources.push((name, project(value)?)),
            std::cmp::Ordering::Less => uses.push((name, project(-value)?)),
            std::cmp::Ordering::Equal => {}
        }
    }
    for list in [&mut sources, &mut uses] {
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    }
    let income: i128 = sources.iter().map(|(_, v)| i128::from(*v)).sum();
    let spent: i128 = uses.iter().map(|(_, v)| i128::from(*v)).sum::<i128>() + buys;
    let left = income - spent;
    // A representable category may still contribute to an unrepresentable
    // full side, even when all individual buckets fit.
    project(income.max(spent))?;
    Ok(CashFlow {
        sources,
        uses,
        buys: project(buys)?,
        kept: project(left.max(0))?,
        drawn: project((-left).max(0))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        account::Account,
        journal::{Posting, Source},
    };

    #[test]
    fn relative_changes_round_in_minor_units_without_losing_direction() {
        use RelativeChange::*;
        for (current, previous, expected) in [
            (50, 30, Increase("66.7%".into())),
            (10, 30, Decrease("66.7%".into())),
            (30, 30, Unchanged),
            (0, 30, Decrease("100.0%".into())),
            (-3, 3, Decrease("200.0%".into())),
            (2001, 2000, Increase("0.1%".into())),
            (1999, 2000, Decrease("0.1%".into())),
            (3001, 3000, Increase("<0.1%".into())),
            (2999, 3000, Decrease("<0.1%".into())),
            (
                i128::from(i64::MIN),
                i128::from(i64::MAX),
                Decrease("200.0%".into()),
            ),
        ] {
            assert_eq!(relative_change(current, previous), Some(expected));
        }
        assert_eq!(relative_change(0, 0), None);
        assert_eq!(relative_change(20, -10), None);
    }

    #[test]
    fn income_is_exact_native_currency_and_reversals_reduce_it() {
        let entry = |id: &str, day: &str, currency: Currency, amount: i64| Transaction {
            expense_type: Default::default(),
            category_corrected: false,
            original_at: None,
            time_unknown: false,
            id: id.into(),
            at: format!("{day}T12:00:00").parse().unwrap(),
            payee: String::new(),
            note: String::new(),
            source: Source::Manual,
            postings: vec![
                Posting {
                    account: Account::new_in(AccountKind::Income, "Salary", currency).unwrap(),
                    amount: -amount,
                },
                Posting {
                    account: Account::new_in(AccountKind::Assets, "Bank", currency).unwrap(),
                    amount,
                },
            ],
        };
        let rows = vec![
            entry("salary", "2026-11-01", Currency::CNY, 9007199254740993),
            entry("reversal", "2026-11-02", Currency::CNY, -100),
            entry("dollars", "2026-11-02", Currency::USD, 500),
            entry("outside", "2026-12-01", Currency::CNY, 1000),
        ];
        for row in &rows {
            row.validate().unwrap();
        }
        let (from, to) = ("2026-11-01".parse().unwrap(), "2026-11-30".parse().unwrap());
        let result = income_in(&rows, from, to, Currency::CNY);
        assert_eq!(result.total, 9007199254740893);
        assert_eq!(result.records, 2);
        assert_eq!(
            result.categories,
            vec![("收入:Salary".into(), 9007199254740893)]
        );
        assert_eq!(income_in(&rows, from, to, Currency::USD).total, 500);
        assert_eq!(income_in(&rows, from, to, Currency::HKD).records, 0);
    }

    #[test]
    fn cash_flow_sides_sum_exactly_and_ignore_transfers_and_corrections() {
        let at = |day: &str| format!("{day}T12:00:00").parse().unwrap();
        let acct = |kind, name: &str| Account::new_in(kind, name, Currency::CNY).unwrap();
        let bank = acct(AccountKind::Assets, "Bank");
        let row = |id: &str, source: Source, postings: Vec<(Account, i64)>| Transaction {
            expense_type: Default::default(),
            category_corrected: false,
            original_at: None,
            time_unknown: false,
            id: id.into(),
            at: at("2026-11-10"),
            payee: String::new(),
            note: String::new(),
            source,
            postings: postings
                .into_iter()
                .map(|(account, amount)| Posting { account, amount })
                .collect(),
        };
        let salary = acct(AccountKind::Income, "Salary");
        let food = acct(AccountKind::Expenses, "Food");
        let shop = acct(AccountKind::Expenses, "Shop");
        let wallet = acct(AccountKind::Assets, "Wallet");
        let fund = acct(
            AccountKind::Assets,
            &format!("{}fund", crate::holdings::ACCOUNT_PREFIX),
        );
        assert!(fund.is_holding());
        let mut rows = vec![
            row(
                "pay",
                Source::Manual,
                vec![(salary.clone(), -10_000), (bank.clone(), 10_000)],
            ),
            row(
                "eat",
                Source::Manual,
                vec![(food.clone(), 3_000), (bank.clone(), -3_000)],
            ),
            row(
                "refund",
                Source::Manual,
                vec![(shop.clone(), -500), (bank.clone(), 500)],
            ),
            row(
                "move",
                Source::Manual,
                vec![(wallet.clone(), 2_000), (bank.clone(), -2_000)],
            ),
            row(
                "fix",
                Source::BalanceCheck,
                vec![(food.clone(), 99), (bank.clone(), -99)],
            ),
        ];
        rows.push(row(
            "buy",
            Source::Investment {
                trade_id: "t".into(),
            },
            vec![(fund.clone(), 4_000), (bank.clone(), -4_000)],
        ));
        let (from, to) = ("2026-11-01".parse().unwrap(), "2026-11-30".parse().unwrap());
        let flow = cash_flow(&rows, from, to, Currency::CNY).unwrap();
        let uses: Minor = flow.uses.iter().map(|(_, v)| v).sum();
        assert_eq!(
            flow.total(),
            uses + flow.buys + flow.kept,
            "both sides are equal"
        );
        assert_eq!(flow.sources[0], (salary.to_string(), 10_000));
        assert!(
            flow.sources.contains(&(shop.to_string(), 500)),
            "a net refund is a source"
        );
        assert_eq!(flow.uses, vec![(food.to_string(), 3_000)]);
        let buys = 4_000;
        assert_eq!(flow.buys, buys);
        assert_eq!(flow.kept, 10_500 - 3_000 - buys);
        assert_eq!(flow.drawn, 0);
        // Spending beyond income draws on savings instead of a negative "kept".
        rows.push(row(
            "trip",
            Source::Manual,
            vec![(food.clone(), 20_000), (bank.clone(), -20_000)],
        ));
        let flow = cash_flow(&rows, from, to, Currency::CNY).unwrap();
        assert_eq!(flow.kept, 0);
        assert_eq!(flow.drawn, 23_000 + buys - 10_500);
        let uses: Minor = flow.uses.iter().map(|(_, v)| v).sum();
        assert_eq!(flow.total(), uses + flow.buys);
        assert!(cash_flow(&rows, to, to, Currency::CNY).unwrap().is_empty());
    }

    #[test]
    fn cash_flow_rejects_overflow_in_one_category_or_full_side() {
        let day: Date = "2026-11-01".parse().unwrap();
        let cash = Account::parse("资产:Cash").unwrap();
        let received = |id: &str, name: &str, amount| Transaction {
            expense_type: Default::default(),
            category_corrected: false,
            original_at: None,
            time_unknown: false,
            id: id.into(),
            at: day.at(12, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source: Source::Manual,
            postings: vec![
                Posting {
                    account: cash.clone(),
                    amount,
                },
                Posting {
                    account: Account::parse(name).unwrap(),
                    amount: -amount,
                },
            ],
        };
        let huge = received("huge", "收入:Salary", i64::MAX);
        assert_eq!(
            cash_flow(std::slice::from_ref(&huge), day, day, Currency::CNY)
                .unwrap()
                .total(),
            i64::MAX
        );
        for name in ["收入:Salary", "收入:Bonus"] {
            let rows = [huge.clone(), received("extra", name, 1)];
            assert_eq!(
                cash_flow(&rows, day, day, Currency::CNY),
                Err(CashFlowOverflow)
            );
        }
    }
}
