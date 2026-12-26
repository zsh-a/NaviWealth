//! Shared native cash projection. A lender's due date, a published schedule
//! and an actual posting affect the same funding account, never another one.
use super::portfolio::page;
use crate::{
    extension_host::{
        queries::query_runtime::DerivedCache,
        storage::publications::{self, CashSource},
    },
    features::finance::ledger,
    infrastructure::clock,
    shell::nav::{self, Route},
};
use jiff::civil::Date;
use navi_extensions::{
    CashAccount, CashEvent, CashEventKind, CashFlowResult, CashPoint, CashProvider, PageRequest,
};
use navi_finance::{
    account::Account,
    forecast::{self, AccountFlow, Balance, Event, Forecast, Kind, Source},
    journal::Transaction,
    plans::Plans,
    repository::BalanceCheck,
};
use nsh_core::prelude::*;
use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};

#[derive(Clone)]
struct Snapshot {
    today: Date,
    days: u8,
    accounts: Arc<Vec<Account>>,
    archived: Arc<Vec<Account>>,
    entries: Arc<Vec<Transaction>>,
    checks: Arc<Vec<BalanceCheck>>,
    plans: Arc<Plans>,
    fixed: CashSource,
}

impl PartialEq for Snapshot {
    fn eq(&self, rhs: &Self) -> bool {
        self.today == rhs.today
            && self.days == rhs.days
            && Arc::ptr_eq(&self.accounts, &rhs.accounts)
            && Arc::ptr_eq(&self.archived, &rhs.archived)
            && Arc::ptr_eq(&self.entries, &rhs.entries)
            && Arc::ptr_eq(&self.checks, &rhs.checks)
            && Arc::ptr_eq(&self.plans, &rhs.plans)
            && self.fixed == rhs.fixed
    }
}

impl Snapshot {
    fn capture(days: u8) -> Self {
        Self {
            today: clock::today().0,
            days,
            accounts: ledger::accounts_snapshot(),
            archived: ledger::archived_accounts(),
            entries: ledger::transactions_snapshot(),
            checks: ledger::checks_snapshot(),
            plans: ledger::plans_snapshot(),
            fixed: publications::cash_source(),
        }
    }

    fn calculate(&self) -> Result<Forecast, String> {
        forecast::Ledger {
            accounts: &self.accounts,
            archived: &self.archived,
            entries: &self.entries,
            checks: &self.checks,
            plans: &self.plans,
        }
        .forecast(self.today, self.days, &self.fixed.schedule.items)
        .map_err(String::from)
    }
}

fn point(balance: Balance) -> CashPoint {
    CashPoint {
        day: balance.day.to_string(),
        minor: balance.minor.to_string(),
    }
}

fn account((a, flow): (&Account, &AccountFlow)) -> CashAccount {
    CashAccount {
        id: a.to_string(),
        name: a.name().to_owned(),
        currency: a.currency().to_string(),
        checked_day: flow.basis.map(|d| d.to_string()),
        opening_minor: flow.opening.map(|v| v.to_string()),
        reserved_minor: flow.reserved.to_string(),
        closing_minor: flow.closing.map(|v| v.to_string()),
        low: flow.low.map(point),
        gap: flow.first_gap.map(point),
        count: flow.events.len(),
    }
}

fn event(e: &Event) -> CashEvent {
    let (name, kind, debt) = match &e.source {
        Source::Fixed { name, kind, .. } => (
            name.clone(),
            match kind {
                Kind::Income => CashEventKind::Income,
                Kind::Expense => CashEventKind::Expense,
                Kind::Repayment => CashEventKind::Repayment,
            },
            None,
        ),
        Source::CardPurchase { name, account } => (
            name.clone(),
            CashEventKind::CardPurchase,
            Some(account.to_string()),
        ),
        Source::Debt {
            account,
            estimated_bill,
        } => (
            account.name().to_owned(),
            if *estimated_bill {
                CashEventKind::Unbilled
            } else {
                CashEventKind::Debt
            },
            Some(account.to_string()),
        ),
    };
    CashEvent {
        day: e.day.to_string(),
        name,
        kind,
        currency: e.currency().to_string(),
        minor: e.amount.map(|v| v.to_string()),
        debt,
    }
}

pub(super) async fn query(
    id: &str,
    days: u8,
    accounts: &PageRequest,
    events: &PageRequest,
    unassigned: &PageRequest,
) -> Result<CashFlowResult, String> {
    let cache = global::<DerivedCache<Snapshot, Forecast>>().get_untracked();
    let input = Snapshot::capture(days);
    let provider = input.fixed.state;
    let forecast = blocking(move || cache.resolve(input.clone(), || input.calculate()))
        .await
        .map_err(|e| e.to_string())??;
    // A zero or unknown opening is still a valid account to inspect. Prioritize
    // the first shortfall, then funded schedules, before idle accounts.
    let mut rows = forecast.accounts.iter().collect::<Vec<_>>();
    rows.sort_by_key(|(_, flow)| {
        (
            flow.first_gap.map_or(Date::MAX, |p| p.day),
            flow.events.is_empty(),
            flow.opening.is_none(),
        )
    });
    let selected = if id.is_empty() {
        rows.first().copied()
    } else {
        rows.iter().copied().find(|(a, _)| a.as_str() == id)
    };
    let items = selected
        .map(|(_, flow)| flow.events.iter().collect())
        .unwrap_or_default();
    Ok(CashFlowResult {
        today: forecast.today.to_string(),
        through: forecast.through.to_string(),
        provider,
        points: selected
            .map(|(a, _)| forecast.series(a).into_iter().map(point).collect())
            .unwrap_or_default(),
        selected: selected.map(account),
        accounts: page(accounts, rows, account)?,
        events: page(events, items, event)?,
        unassigned: page(unassigned, forecast.unassigned.iter().collect(), event)?,
    })
}

pub(super) fn open_fixed() -> Result<(), String> {
    let source = publications::cash_source();
    match (source.owner, source.state) {
        (Some(owner), CashProvider::Ready) => nav::open_extension_root(&owner)?,
        (_, CashProvider::Missing | CashProvider::Update) => {
            nav::push(Route::ExtensionStore("subs".into()))
        }
        (Some(owner), _) => nav::push(Route::ExtensionDetail(owner)),
        _ => nav::push(Route::Extensions),
    }
    Ok(())
}

#[derive(Clone, PartialEq)]
pub(crate) struct Notice {
    pub key: String,
    pub account: Account,
    pub gap: Balance,
    pub labels: Vec<String>,
    covered: Vec<String>,
}

#[derive(Clone, PartialEq)]
struct Inbox {
    source: Snapshot,
    notices: Vec<Notice>,
    covered: BTreeSet<String>,
}

fn inbox(input: Snapshot) -> Result<Inbox, String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let forecast = input.calculate()?;
    let mut notices = vec![];
    let mut covered: BTreeSet<String> = forecast.covered.into_iter().collect();
    for (account, flow) in forecast.accounts {
        let Some(gap) = flow.first_gap else {
            continue;
        };
        let mut labels = vec![];
        let mut keys = vec![];
        let mut lead = input.fixed.schedule.lead_days;
        let mut identity = DefaultHasher::new();
        account.hash(&mut identity);
        for event in flow
            .events
            .iter()
            .filter(|e| e.day.max(input.today) == gap.day && e.amount.is_some_and(|n| n < 0))
        {
            match &event.source {
                Source::CardPurchase { .. } => continue,
                Source::Debt { account, .. } => {
                    lead = 7;
                    account.hash(&mut identity);
                    event.day.hash(&mut identity);
                    labels.push(account.name().to_owned());
                }
                Source::Fixed { key, name, .. } => {
                    labels.push(name.clone());
                    keys.push(key.clone());
                }
            }
        }
        if gap
            .day
            .since(input.today)
            .is_ok_and(|d| d.get_days() > i32::from(lead))
        {
            continue;
        }
        // Keep the original due identities when arrears move to today's close.
        // A balance change or a different ordering of plans is not a new bill.
        keys.sort_unstable();
        keys.hash(&mut identity);
        covered.extend(keys.iter().cloned());
        notices.push(Notice {
            key: format!("cash-{:016x}", identity.finish()),
            account,
            gap,
            labels,
            covered: keys,
        });
    }
    notices.sort_by_key(|item| item.gap.day);
    Ok(Inbox {
        source: input,
        notices,
        covered,
    })
}

// Keep a single cancellable projection for Today. Reading the resource
// directly avoids copying results through another effect and rendering twice.
struct Feed {
    input: Memo<Option<Snapshot>>,
    result: nsh_core::element::Resource<Inbox, String>,
}

impl Default for Feed {
    fn default() -> Self {
        let input = computed(|| {
            let data = Snapshot::capture(7);
            let has_debit = !data.fixed.schedule.items.is_empty()
                || data
                    .plans
                    .values()
                    .any(|p| !matches!(p.terms, navi_finance::plans::Terms::Reserve { .. }));
            (data.fixed.state != CashProvider::Pending && has_debit).then_some(data)
        });
        let result = nsh_core::element::resource(
            move || input.get(),
            |data, _| async move {
                blocking(move || inbox(data))
                    .await
                    .map_err(|e| e.to_string())?
            },
        );
        Self { input, result }
    }
}

const OWNER: &str = "asset-overview";

/// Combine current coverage with stored dismissals in one pass. Never hide an
/// ordinary reminder on the strength of an obsolete balance or permission.
pub(crate) fn visible_notices(hidden: &mut HashSet<(String, String)>) -> Vec<Notice> {
    let (input, result) = global::<Feed>().with_untracked(|feed| (feed.input, feed.result));
    if result.state() != nsh_core::element::ResourceState::Ready {
        return vec![];
    }
    result.with(|current| {
        let Some(current) = current else {
            return vec![];
        };
        if !input.with(|data| data.as_ref() == Some(&current.source)) {
            return vec![];
        }
        if let Some(id) = &current.source.fixed.owner {
            hidden.extend(current.covered.iter().map(|key| (id.clone(), key.clone())));
        }
        current
            .notices
            .iter()
            .filter(|n| !hidden.contains(&(OWNER.into(), n.key.clone())))
            .cloned()
            .collect()
    })
}

impl Notice {
    pub(crate) fn open(&self) -> Result<(), String> {
        if !publications::suggestions().cash.contains(self) {
            return Err(crate::i18n::catalog::copy("The forecast changed.", "预测已更新。").into());
        }
        nav::open_cash_flow(self.account.to_string());
        Ok(())
    }

    pub(crate) fn dismiss(&self) -> Result<(), String> {
        if !publications::suggestions().cash.contains(self) {
            return Err(crate::i18n::catalog::copy("The forecast changed.", "预测已更新。").into());
        }
        let source = publications::cash_source();
        let mut groups = vec![(OWNER, std::slice::from_ref(&self.key))];
        if let Some(id) = source.owner.as_deref()
            && !self.covered.is_empty()
        {
            groups.push((id, &self.covered));
        }
        publications::dismiss(&groups)
    }
}
