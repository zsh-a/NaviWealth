//! Statement comparisons. Evidence is never a decision to import or adjust.
pub mod history;
use super::{
    Account, Candidate, Date, ExactMatch, Kind, Report, Rules, Source, Status, Transaction,
    store::Draft,
};
use std::collections::{BTreeSet, HashSet};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Audit {
    /// Signed net statement movement, not consumption; never combine currencies.
    pub movement: std::collections::BTreeMap<String, (i128, i128)>,
    pub compared: usize,
    pub matched: usize,
    pub expenses: Vec<usize>,
    pub refunds: Vec<usize>,
    pub account_changes: Vec<usize>,
    pub date_changes: Vec<usize>,
    pub possible: Vec<usize>,
}

pub fn audit(draft: &Draft, rows: &[Candidate]) -> Audit {
    let mut out = Audit::default();
    let mut seen = HashSet::new();
    for (i, c) in rows.iter().enumerate() {
        if !seen.insert(&c.id) || c.status == Status::Conflict {
            continue;
        }
        out.compared += 1;
        let movement = out.movement.entry(c.row.currency.clone()).or_default();
        movement.0 += i128::from(c.row.amount);
        if let Some(ExactMatch::Journal(j)) = c.exact {
            if let Some(account) = draft
                .rules
                .resolve_method(&draft.parsed.provider, &c.method)
                && !draft.journal[j]
                    .own_postings()
                    .any(|p| p.account == account && p.amount == c.row.amount)
            {
                out.account_changes.push(i);
            } else if draft.journal[j].at.date() != c.row.at.date() {
                out.date_changes.push(i);
            } else {
                out.matched += 1;
                movement.1 += i128::from(c.row.amount);
            }
        } else if c.status == Status::PossibleDuplicate {
            out.possible.push(i);
        } else if c.row.kind == Kind::Refund && !draft.refunds.contains_key(&i) {
            out.refunds.push(i);
        } else if c.row.kind == Kind::Expense {
            out.expenses.push(i);
        }
    }
    out
}

// Only compare a complete export from the same source. A manual payment or
// a different wallet on the same card is not evidence of an extra posting.
pub fn reverse_range(d: &Draft, rows: &[Candidate]) -> Option<(Date, Date)> {
    if d.receipt_batch || !d.parsed.issues.is_empty() {
        return None;
    }
    let mut identities = std::collections::HashMap::new();
    for row in rows {
        let account = d.rules.resolve_method(&d.parsed.provider, &row.method)?;
        if row.status == Status::Conflict
            || row.row.kind == Kind::NeedsDirection
            || account.currency().code() != row.row.currency
        {
            return None;
        }
        // A reference repeated against two accounts cannot be allocated to
        // either account's coverage denominator.
        let identity = (account, row.row.at.date(), row.row.kind);
        if let Some(prior) = identities.get(&row.id) {
            if prior != &identity {
                return None;
            }
        } else {
            identities.insert(&row.id, identity);
        }
    }
    let days = rows.iter().map(|c| c.row.at.date());
    Some((days.clone().min()?, days.max()?))
}
pub fn ledger_only(d: &Draft, rows: &[Candidate]) -> Vec<usize> {
    let Some((first, last)) = reverse_range(d, rows) else {
        return vec![];
    };
    let accounts: BTreeSet<_> = rows
        .iter()
        .filter_map(|c| d.rules.resolve_method(&d.parsed.provider, &c.method))
        .collect();
    let known: HashSet<_> = rows
        .iter()
        .filter_map(|c| match c.exact {
            Some(ExactMatch::Journal(j)) => Some(j),
            _ => None,
        })
        .collect();
    d.journal.iter().enumerate().filter_map(|(j,t)| {
        (!known.contains(&j) && (first..=last).contains(&t.at.date())
            && matches!(&t.source,Source::Statement{provider,..} if provider==d.parsed.provider.key())
            && t.own_postings().any(|p|accounts.contains(&p.account))).then_some(j)
    }).collect()
}

pub fn missing_rules(reports: &[Report], rules: &Rules) -> (usize, usize) {
    let mut methods = BTreeSet::new();
    let mut merchants = BTreeSet::new();
    for r in reports {
        let Some(row) = r.rows.first() else {
            continue;
        };
        let provider = r.provider.key();
        if let Some(m) = &row.payment_method
            && !rules
                .methods
                .get(provider)
                .is_some_and(|map| map.contains_key(m))
        {
            methods.insert((provider, m));
        }
        if let Some(name) = &row.payee
            && super::remembered_category(rules, row).is_none()
        {
            merchants.insert(name);
        }
    }
    (methods.len(), merchants.len())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clue {
    Unposted(Date, String, i64),
    Pair((Date, String, i64), (Date, String, i64)),
    Repeated(Date, String, i64),
}

pub fn explain(
    account: &Account,
    period: (Option<Date>, Date),
    difference: i64,
    journal: &[Transaction],
    reports: &[Report],
    draft: Option<&Draft>,
    rules: &Rules,
) -> Vec<Clue> {
    let (after, day) = period;
    let within = |date| after.is_none_or(|start| date > start) && date <= day;
    let mut booked = HashSet::new();
    let mut repeated = HashSet::new();
    let mut result = Vec::new();
    for t in journal {
        if let Source::Statement { provider, id } = &t.source {
            booked.insert((provider.as_str(), id.as_str()));
        }
        if within(t.at.date())
            && !t.payee.trim().is_empty()
            && t.own_postings()
                .any(|p| &p.account == account && p.amount.checked_neg() == Some(difference))
            && !repeated.insert((t.at.date(), t.payee.as_str()))
        {
            result.push(Clue::Repeated(
                t.at.date(),
                t.payee.clone(),
                difference.saturating_neg(),
            ));
        }
    }
    let mut seen = HashSet::new();
    let mut pending = Vec::new();
    let mut collect = |r: &Report, row: &super::Row, bindings: &Rules| {
        if !within(row.at.date())
            || row.currency != account.currency().code()
            || bindings
                .resolve_method(&r.provider, &super::method_of(&r.provider, row))
                .as_ref()
                != Some(account)
        {
            return;
        }
        if let Some(id) = row.reference.as_deref()
            && (booked.contains(&(r.provider.key(), id))
                || !seen.insert((r.provider.key().to_owned(), id.to_owned())))
        {
            return;
        }
        pending.push((
            row.at.date(),
            row.payee.clone().unwrap_or_else(|| row.description.clone()),
            row.amount,
        ));
    };
    for report in reports {
        for row in &report.rows {
            collect(report, row, rules);
        }
    }
    if let Some(d) = draft.filter(|d| !d.receipt_batch) {
        for c in d.review().iter().filter(|c| c.status == Status::New) {
            collect(&d.parsed, &c.row, &d.rules);
        }
    }
    let mut amounts = std::collections::HashMap::new();
    for (date, name, amount) in pending {
        if amount == difference {
            result.push(Clue::Unposted(date, name, amount));
        } else if let Some((other_date, other_name, other)) = difference
            .checked_sub(amount)
            .and_then(|a| amounts.remove(&a))
        {
            result.push(Clue::Pair(
                (other_date, other_name, other),
                (date, name, amount),
            ));
        } else {
            amounts.insert(amount, (date, name, amount));
        }
    }
    result
}

/// One exact merchant spelling. Alias matches are never offered as batch rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recommendation {
    pub payee: String,
    pub previous: Option<Account>,
    pub category: Account,
    pub payment: Option<Account>,
    /// Nonzero only when a mixed history has a consistent set of explicit corrections.
    pub other_purchases: usize,
    pub purchases: usize,
    pub amount: i128,
}

pub fn recommendations(
    journal: &[Transaction],
    rules: &Rules,
    archived: &[Account],
    period: std::ops::RangeInclusive<Date>,
) -> Vec<Recommendation> {
    use super::{AccountKind, defaults, merchant_key};
    use std::collections::BTreeMap;
    let mut groups = BTreeMap::<&str, Vec<&Transaction>>::new();
    let mut variants = BTreeMap::<String, BTreeSet<&str>>::new();
    for entry in journal {
        if period.contains(&entry.at.date())
            && !entry.payee.trim().is_empty()
            && entry
                .postings
                .iter()
                .any(|p| p.account.kind() == AccountKind::Expenses && p.amount > 0)
        {
            groups.entry(&entry.payee).or_default().push(entry);
        }
    }
    for name in groups
        .keys()
        .copied()
        .chain(rules.payees.keys().map(String::as_str))
    {
        variants
            .entry(merchant_key(name).collect())
            .or_default()
            .insert(name);
    }
    let mut out = Vec::new();
    for (name, purchases) in groups {
        if purchases.len() < 2 || variants[&merchant_key(name).collect::<String>()].len() != 1 {
            continue;
        }
        let previous = rules.payees.get(name);
        let (evidence, other_purchases) = if let Some(all) = consistent_purchases(&purchases) {
            (all, 0)
        } else {
            let corrected: Vec<_> = purchases
                .iter()
                .copied()
                .filter(|t| t.category_corrected)
                .collect();
            if corrected.len() < 2 {
                continue;
            }
            let Some(agreed) = consistent_purchases(&corrected) else {
                continue;
            };
            (agreed, purchases.len() - corrected.len())
        };
        let (category, payment, amount) = evidence;
        if previous == Some(category)
            || previous.is_some_and(|a| a.kind() != AccountKind::Expenses)
            || archived.contains(category)
            || category == &defaults::other_expense().in_currency(category.currency())
        {
            continue;
        }
        out.push(Recommendation {
            payee: name.into(),
            previous: previous.cloned(),
            category: category.clone(),
            payment: payment.cloned(),
            other_purchases,
            purchases: purchases.len() - other_purchases,
            amount,
        });
    }
    out.sort_by_key(|r| std::cmp::Reverse((r.previous.is_some(), r.purchases)));
    out
}

fn consistent_purchases<'a>(
    entries: &[&'a Transaction],
) -> Option<(&'a Account, Option<&'a Account>, i128)> {
    let mut category = None;
    let mut payment = None;
    let mut amount = 0i128;
    for (i, t) in entries.iter().enumerate() {
        let [a, b] = t.postings.as_slice() else {
            return None;
        };
        let (expense, own) = if a.account.is_cash() { (b, a) } else { (a, b) };
        if !own.account.is_cash() || category.is_some_and(|c| c != &expense.account) {
            return None;
        }
        category = Some(&expense.account);
        if i == 0 {
            payment = Some(&own.account)
        } else if payment != Some(&own.account) {
            payment = None
        }
        amount += i128::from(expense.amount);
    }
    Some((category?, payment, amount))
}

/// Preview uses posted values, never a guessed instrument or converted amount.
#[derive(Default)]
pub struct Preview {
    pub matches: usize,
    pub different: usize,
    pub refunds: std::collections::BTreeMap<super::Currency, i128>,
    pub totals: std::collections::BTreeMap<super::Currency, i128>,
}

pub fn preview<'a>(entries: impl Iterator<Item = &'a Transaction>, target: &Account) -> Preview {
    let mut out = Preview::default();
    for t in entries {
        let mut postings = t.postings.iter().filter(|p| {
            p.account.kind() == target.kind() || (target.is_cash() && p.account.is_cash())
        });
        let Some(p) = postings.next() else { continue };
        if postings.next().is_some() {
            continue;
        }
        out.matches += 1;
        out.different += usize::from(p.account != target.in_currency(p.account.currency()));
        let amount = if p.account.kind() == super::AccountKind::Income || target.is_cash() {
            -i128::from(p.amount)
        } else {
            i128::from(p.amount)
        };
        *out.totals.entry(p.account.currency()).or_default() += amount;
        if amount < 0 && p.account.kind() == super::AccountKind::Expenses {
            *out.refunds.entry(p.account.currency()).or_default() -= amount;
        }
    }
    out
}

#[derive(Debug, PartialEq, Eq)]
pub enum MappingChange {
    Saved,
    Reviewing,
    Stale,
}

pub fn change_mapping(
    c: &navi_storage::sqlite::Connection,
    provider: Option<&str>,
    name: &str,
    expected: &Account,
    replacement: Option<Account>,
) -> Result<MappingChange, crate::repository::Error> {
    use crate::repository;
    let tx = c.unchecked_transaction()?;
    if super::store::has_draft(&tx)? {
        return Ok(MappingChange::Reviewing);
    }
    let mut rules = repository::rules(&tx)?;
    if rules.exact_mapping(provider, name) != Some(expected) {
        return Ok(MappingChange::Stale);
    }
    rules.set_mapping(provider, name, replacement);
    repository::save_rules_in_transaction(&tx, &rules)?;
    tx.commit()?;
    Ok(MappingChange::Saved)
}

pub fn apply_recommendations(
    c: &navi_storage::sqlite::Connection,
    selected: &[Recommendation],
    period: std::ops::RangeInclusive<Date>,
) -> Result<MappingChange, crate::repository::Error> {
    use crate::repository;
    let tx = c.unchecked_transaction()?;
    if super::store::has_draft(&tx)? {
        return Ok(MappingChange::Reviewing);
    }
    let mut rules = repository::rules(&tx)?;
    let current = recommendations(
        &repository::transactions(&tx)?,
        &rules,
        &repository::archived_accounts(&tx)?,
        period,
    );
    if selected.is_empty() || selected.iter().any(|r| !current.contains(r)) {
        return Ok(MappingChange::Stale);
    }
    for r in selected {
        rules.remember_payee(&r.payee, r.category.clone())
    }
    repository::save_rules_in_transaction(&tx, &rules)?;
    tx.commit()?;
    Ok(MappingChange::Saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        account::defaults,
        journal::{self, Entry},
        repository,
    };

    #[test]
    fn mapping_edits_match_only_the_reviewed_provider_and_stop_for_open_drafts() {
        let db = navi_storage::memory(&[crate::SCHEMA]).unwrap();
        let cash = Account::parse("资产:Wallet").unwrap();
        let bank = Account::parse("资产:Bank").unwrap();
        let food = defaults::expense("餐饮");
        let mut rules = Rules::default();
        rules.remember_payee("Coffee", food.clone());
        rules.set_mapping(Some("wechat"), "Coffee", Some(cash.clone()));
        repository::save_rules(&db, &rules).unwrap();
        let edit = |provider, expected: &Account, replacement| {
            change_mapping(&db, provider, "Coffee", expected, replacement).unwrap()
        };
        assert_eq!(edit(Some("alipay"), &cash, None), MappingChange::Stale);
        assert_eq!(
            edit(Some("wechat"), &cash, Some(bank.clone())),
            MappingChange::Saved
        );
        assert_eq!(edit(Some("wechat"), &cash, None), MappingChange::Stale);
        assert_eq!(edit(None, &food, None), MappingChange::Saved);
        db.execute(
            "INSERT INTO finance_import_drafts(singleton,body) VALUES(1,'{}')",
            [],
        )
        .unwrap();
        assert_eq!(edit(Some("wechat"), &bank, None), MappingChange::Reviewing);
        let stored = repository::rules(&db).unwrap();
        assert!(stored.payees.is_empty());
        assert_eq!(stored.exact_mapping(Some("wechat"), "Coffee"), Some(&bank));
    }

    #[test]
    fn repeated_corrections_can_resolve_mixed_history_but_refunds_are_not_votes() {
        let day = "2026-11-04".parse::<Date>().unwrap();
        let food = defaults::expense("餐饮");
        let shop = defaults::expense("购物");
        let own = Account::parse("资产:Wallet").unwrap();
        let make = |id: &str, category: &Account, corrected| {
            let mut t = journal::spend(
                Entry {
                    id: id.into(),
                    at: day.at(10, 0, 0, 0),
                    payee: "Shop".into(),
                    note: String::new(),
                    source: Source::Manual,
                },
                &own,
                category,
                1800,
            )
            .unwrap();
            t.category_corrected = corrected;
            t
        };
        let mut refund = make("r", &food, false);
        for p in &mut refund.postings {
            p.amount = -p.amount;
        }
        let mut entries = vec![make("old", &food, false), make("a", &shop, true), refund];
        let suggest =
            |rows: &[Transaction]| recommendations(rows, &Rules::default(), &[], day..=day);
        assert!(suggest(&entries).is_empty());
        entries.push(make("b", &shop, true));
        let items = suggest(&entries);
        assert_eq!(items.len(), 1);
        assert_eq!(
            (
                items[0].purchases,
                items[0].other_purchases,
                items[0].amount
            ),
            (2, 1, 3600)
        );
        let p = preview(entries.iter(), &shop);
        assert_eq!(
            (
                p.matches,
                p.different,
                p.totals[&own.currency()],
                p.refunds[&own.currency()]
            ),
            (4, 2, 3600, 1800)
        );
        entries.push(make("c", &food, true));
        assert!(suggest(&entries).is_empty());
    }

    #[test]
    fn review_only_exact_consistent_recent_spending_and_recheck_on_save() {
        let db = navi_storage::memory(&[crate::SCHEMA]).unwrap();
        let day = "2026-11-04".parse::<Date>().unwrap();
        let window = day..=day;
        let food = defaults::expense("餐饮");
        let shop = defaults::expense("购物");
        let own = Account::parse("资产:Wallet").unwrap();
        let buy = |id: &str, name: &str, category: &Account| {
            let entry = Entry {
                id: id.into(),
                at: day.at(8, 0, 0, 0),
                payee: name.into(),
                note: String::new(),
                source: Source::Manual,
            };
            repository::save(&db, &journal::spend(entry, &own, category, 1800).unwrap()).unwrap();
        };
        for name in ["Coffee", "Tea", "Market"] {
            buy(&format!("a-{name}"), name, &food);
            buy(&format!("b-{name}"), name, &food);
        }
        buy("c", "Market", &shop);
        let mut rules = Rules::default();
        rules.remember_payee("Tea", shop.clone());
        repository::save_rules(&db, &rules).unwrap();
        let journal = repository::transactions(&db).unwrap();
        let preview = preview(journal.iter().filter(|t| t.payee == "Market"), &food);
        assert_eq!((preview.matches, preview.different), (3, 1));
        let items = recommendations(&journal, &rules, &[], window.clone());
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].previous, Some(shop.clone()));
        assert_eq!(items[1].amount, 3600);
        assert_eq!(items[1].payment, Some(own.clone()));
        buy("d", "Coffee", &shop);
        assert_eq!(
            apply_recommendations(&db, &items, window.clone()).unwrap(),
            MappingChange::Stale
        );
        assert_eq!(repository::rules(&db).unwrap().payees, rules.payees);
        assert_eq!(
            apply_recommendations(&db, &items[..1], window).unwrap(),
            MappingChange::Saved
        );
        assert_eq!(repository::rules(&db).unwrap().payees["Tea"], food);
        assert_eq!(repository::transactions(&db).unwrap().len(), 8);
    }
}
