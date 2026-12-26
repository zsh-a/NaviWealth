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
    CashAccount, CashEvent, CashEventKind, CashFlowResult, CashPoint, CashProvider, CashRiskResult,
    PageRequest,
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

pub(crate) fn event(e: &Event) -> CashEvent {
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
        plan_key: match &e.source {
            Source::Fixed { key, .. } => Some(key.clone()),
            _ => None,
        },
    }
}

/// Resolve the same snapshot as the chart at tool execution time. An old
/// conversation selection cannot keep a revoked provider or stale schedule alive.
pub(crate) fn for_question(days: u8) -> Result<(Arc<Forecast>, CashProvider), String> {
    if crate::extension_host::registry::providers::available_entry(
        navi_extensions::EntryPointKind::CashFlow,
    )
    .is_none()
    {
        return Err("cash_forecast_unavailable".into());
    }
    let input = Snapshot::capture(days);
    let provider = input.fixed.state;
    if provider == CashProvider::Pending {
        return Err("cash_forecast_pending".into());
    }
    let cache = global::<DerivedCache<Snapshot, Forecast>>().get_untracked();
    let forecast = cache.resolve(input.clone(), || input.calculate())?;
    Ok((forecast, provider))
}

async fn project(input: Snapshot) -> Result<Arc<Forecast>, String> {
    let cache = global::<DerivedCache<Snapshot, Forecast>>().get_untracked();
    blocking(move || cache.resolve(input.clone(), || input.calculate()))
        .await
        .map_err(|e| e.to_string())?
}

pub(super) async fn risk(days: u8) -> Result<CashRiskResult, String> {
    let input = Snapshot::capture(days);
    if input.fixed.state == CashProvider::Pending {
        return Ok(CashRiskResult { account: None });
    }
    let forecast = project(input).await?;
    let first = forecast
        .accounts
        .iter()
        .filter_map(|(a, flow)| Some((flow.first_gap?.day, (a, flow))))
        .min_by_key(|(day, _)| *day);
    Ok(CashRiskResult {
        account: first.map(|(_, row)| account(row)),
    })
}

pub(super) async fn query(
    id: &str,
    days: u8,
    event_day: Option<&str>,
    accounts: &PageRequest,
    events: &PageRequest,
    unassigned: &PageRequest,
) -> Result<CashFlowResult, String> {
    let input = Snapshot::capture(days);
    let provider = input.fixed.state;
    let forecast = project(input).await?;
    let day = event_day
        .map(|s| {
            s.parse::<Date>()
                .ok()
                .filter(|day| (forecast.today..=forecast.through).contains(day))
                .ok_or("invalid selected payment date")
        })
        .transpose()?;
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
        .map(|(_, flow)| {
            flow.events
                .iter()
                .filter(|e| day.is_none_or(|d| e.day.max(forecast.today) == d))
                .collect()
        })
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

/// A forecast links only to a key still published by the live schedule owner.
pub(super) fn open_plan(key: &str) -> Result<(), String> {
    let source = publications::cash_source();
    let owner = source
        .owner
        .filter(|_| source.schedule.items.iter().any(|plan| plan.key == key))
        .ok_or_else(changed)?;
    nav::open_extension_page(
        &owner,
        "edit-plan",
        &std::collections::BTreeMap::from([(
            "key".into(),
            navi_extensions::RouteParam::Text(key.to_owned()),
        )]),
    )
}

fn changed() -> String {
    crate::i18n::catalog::copy("The forecast changed.", "预测已更新。").into()
}

/// The page provides no posting or amount. Resolve the first gap from live
/// data and open an editable transfer, never a transaction write.
pub(super) fn fund(
    id: String,
    days: u8,
    active: impl Fn() -> bool + 'static,
) -> Result<(), String> {
    let input = Snapshot::capture(days);
    let target = Account::parse(&id).map_err(|_| changed())?;
    if !target.is_settlement_cash(target.currency()) || target.as_str() != id {
        return Err(changed());
    }
    crate::infrastructure::tasks::spawn_app(async move {
        let forecast = project(input.clone()).await;
        if !active() {
            return;
        }
        if let Ok(forecast) = forecast
            && forecast.accounts.len() > 1
            && let Some(row) = forecast.accounts.get(&target)
            && input == Snapshot::capture(days)
        {
            crate::shell::actions::transfer_into(
                target,
                row.first_gap.and_then(|gap| gap.minor.checked_neg()),
            );
        } else {
            crate::ui::toast::show_toast(changed(), None);
        }
    });
    Ok(())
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
            return Err(changed());
        }
        nav::open_cash_flow(self.account.to_string(), Some(self.gap.day));
        Ok(())
    }

    pub(crate) fn dismiss(&self) -> Result<(), String> {
        if !publications::suggestions().cash.contains(self) {
            return Err(changed());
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
