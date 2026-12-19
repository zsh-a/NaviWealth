//! Read-only comparisons. Evidence is never a decision to import or adjust.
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
    if d.receipt_batch
        || !d.parsed.issues.is_empty()
        || rows.iter().any(|c| {
            c.status == Status::Conflict
                || d.rules
                    .resolve_method(&d.parsed.provider, &c.method)
                    .is_none()
        })
    {
        return None;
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
