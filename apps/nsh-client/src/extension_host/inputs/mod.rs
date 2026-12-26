//! The snapshot an extension runs on, built from the data modules and filtered by its grants.
//! Reads are tracked, so a change to the ledger reruns the extensions that use it.

use navi_extensions::{
    EventInput, HoldingInput, Inputs, MAX_SAFE_INTEGER, Manifest, Permission, RecordInput, Scope,
    SharedInput, Txn,
};
use navi_finance::{account::AccountKind, currency::Currency};

use crate::{
    extension_host as extensions, features::finance::ledger as finance, infrastructure::clock,
};

mod health;
pub(crate) use health::{HealthProjection, garmin_day};
use navi_health::meal::Day;

/// Exact bounded owner-event projection, shared by native subscriptions and
/// handler snapshots. No other package's event namespace enters the result.
pub(crate) fn own_events(
    manifest: &Manifest,
    scope: &Scope,
    today: Day,
) -> Option<Vec<EventInput>> {
    Some(
        own_event_rows(manifest, scope, today)?
            .into_iter()
            .map(|event| EventInput {
                extension_id: event.extension_id,
                kind_id: event.kind_id,
                day: event.day.to_string(),
                at_ms: event.at_ms,
                value: event.value,
            })
            .collect(),
    )
}

pub(super) fn own_event_rows(
    manifest: &Manifest,
    scope: &Scope,
    today: Day,
) -> Option<Vec<extensions::EventRecord>> {
    let days = manifest.inputs.events_days?;
    if !scope.is_general() {
        return None;
    }
    let Some(range) = scope.read_window(today.0, days) else {
        return Some(Vec::new());
    };
    Some(
        extensions::storage::events::visible_snapshot()
            .iter()
            .filter(|event| event.extension_id == manifest.id && range.contains(&event.day.0))
            .cloned()
            .collect(),
    )
}

/// Only accounts the caller can already see may contribute plan references.
/// A finance-only reader cannot use this to enumerate the portfolio.
pub(super) fn account_keys<'a>(
    manifest: &Manifest,
    portfolio: bool,
    visible: impl Iterator<Item = &'a str>,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    if !manifest.permissions.contains(&Permission::PublishCashPlans) {
        return Ok(Default::default());
    }
    let keys = finance::account_references()?;
    if keys.is_empty() {
        return Ok(Default::default());
    }
    let visible = (!portfolio).then(|| visible.collect::<std::collections::HashSet<_>>());
    Ok(keys
        .into_iter()
        .filter(|(a, _)| {
            a.currency() == Currency::CNY
                && a.is_cash()
                && visible.as_ref().is_none_or(|set| set.contains(a.as_str()))
        })
        .map(|(a, k)| (a.to_string(), k))
        .collect())
}

/// Resolve the complete dependency graph before projecting any private rows.
pub(super) fn build(
    manifest: &Manifest,
    granted: &[Permission],
    scope: Scope,
) -> Result<Inputs, String> {
    let shared = extensions::registry::pairs::snapshot(manifest, &scope)
        .ok_or("extension dependencies unavailable")?;
    with_shared(manifest, granted, scope, shared)
}

/// Publication checks already have a resolved dependency snapshot. Resolving
/// the graph again here would recurse through those same publications.
pub(super) fn with_shared(
    manifest: &Manifest,
    granted: &[Permission],
    scope: Scope,
    shared: Vec<SharedInput>,
) -> Result<Inputs, String> {
    let today = clock::today();
    let transactions: Option<Vec<Txn>> = match manifest.inputs.transactions_days {
        Some(days)
            if granted.contains(&Permission::ReadFinance)
                && !matches!(scope, Scope::Holding { .. })
                && !scope.is_nonfinance_record() =>
        {
            let entries = finance::transactions_snapshot();
            let range = scope
                .read_window(today.0, days)
                .map(|days| finance::transaction_range(&entries, *days.start(), *days.end()))
                .unwrap_or_default();
            Some(
                entries[range]
                    .iter()
                    .filter_map(|t| {
                        // Spending is what went to expense accounts; income what came from income.
                        let spent = navi_finance::money::sum(
                            t.postings
                                .iter()
                                .filter(|p| {
                                    p.account.kind() == AccountKind::Expenses
                                        && p.account.currency() == Currency::CNY
                                })
                                .map(|p| p.amount),
                        );
                        let earned = navi_finance::money::sum(
                            t.postings
                                .iter()
                                .filter(|p| {
                                    p.account.kind() == AccountKind::Income
                                        && p.account.currency() == Currency::CNY
                                })
                                .map(|p| p.amount.saturating_neg()),
                        );
                        let minor = earned.saturating_sub(spent);
                        if minor == 0 || !(-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&minor) {
                            return None;
                        }
                        let mut own = t
                            .own_postings()
                            .filter(|p| p.account.currency() == Currency::CNY);
                        let account = own
                            .next()
                            .filter(|p| p.amount == minor && own.next().is_none())
                            .map(|p| p.account.to_string());
                        if !match &scope {
                            Scope::Account { id } => account.as_ref() == Some(id),
                            Scope::Record { id } => id == &t.id,
                            _ => true,
                        } {
                            return None;
                        }
                        Some(Txn {
                            day: Day(t.at.date()).to_string(),
                            payee: t.payee.clone(),
                            minor,
                            income: (earned > 0 && spent == 0).then_some(true),
                            account,
                            id: Some(t.id.clone()),
                        })
                    })
                    .collect(),
            )
        }
        _ => None,
    };
    let holding = match &scope {
        Scope::Holding { id } if granted.contains(&Permission::ReadHoldings) => {
            let book = finance::holdings_snapshot();
            book.securities
                .iter()
                .find(|security| &security.id == id)
                .and_then(|security| {
                    let position = book.position(security, today.0).ok()?;
                    Some(HoldingInput {
                        id: id.clone(),
                        name: security.name.clone(),
                        currency: security.currency().to_string(),
                        quantity_scaled: position.quantity.to_string(),
                        cost_minor: position.cost.to_string(),
                        value_minor: position.value.map(|v| v.to_string()),
                        quote_day: position.quote.as_ref().map(|q| q.day.to_string()),
                        price_scaled: position.quote.map(|q| q.price.to_string()),
                    })
                })
        }
        _ => None,
    };
    let record = health::record(manifest, granted, &scope, today)
        .or_else(|| selected_event(manifest, &scope, today, &shared))
        .filter(|record| record.check().is_ok());
    let read_accounts = granted.contains(&Permission::ReadPortfolio)
        && manifest.permissions.contains(&Permission::PublishCashPlans);
    let portfolio = read_accounts && scope.is_general() && !matches!(scope, Scope::Review { .. });
    let selected = match &scope {
        Scope::Account { id } if read_accounts => Some(id.as_str()),
        _ => None,
    };
    let visible = transactions
        .iter()
        .flatten()
        .filter_map(|r| r.account.as_deref())
        .chain(selected);
    let account_keys = account_keys(manifest, portfolio, visible)?;
    let archived_accounts = if portfolio || selected.is_some() {
        finance::archived_accounts()
            .iter()
            .filter(|a| {
                a.is_cash()
                    && a.currency() == Currency::CNY
                    && (portfolio || selected == Some(a.as_str()))
            })
            .map(ToString::to_string)
            .collect()
    } else {
        vec![]
    };
    Ok(Inputs {
        today: today.to_string(),
        account_keys,
        archived_accounts,
        transactions,
        events: own_events(manifest, &scope, today),
        storage: extensions::storage(&manifest.id)?,
        holding,
        shared,
        health: health::series(manifest, granted, &scope, today),
        record,
        scope,
    })
}

/// Selected event details are not permission to read the owner's unrelated
/// records. Own kinds use the manifest's event window; foreign kinds require
/// the exact current pair grant and matching stored kind semantics.
fn selected_event(
    manifest: &Manifest,
    scope: &Scope,
    today: Day,
    shared: &[SharedInput],
) -> Option<RecordInput> {
    let Scope::Event { owner, id } = scope else {
        return None;
    };
    let event = extensions::selected_event(owner, id)?;
    let in_window = |days| {
        scope
            .read_window(today.0, days)
            .is_some_and(|range| range.contains(&event.day.0))
    };
    let kind = event.recorded_kind();
    let permitted = if owner == &manifest.id {
        manifest.inputs.events_days.is_some_and(|days| {
            in_window(days)
                && (manifest
                    .record_kinds
                    .iter()
                    .any(|declared| declared.id == kind.id && declared.value == kind.value)
                    || (manifest.owner_defined_kinds
                        && navi_extensions::is_owner_kind_id(&kind.id)))
        })
    } else {
        manifest.dependencies.iter().any(|dep| {
            &dep.provider == owner
                && dep.record_kinds.contains(&kind.id)
                && dep.events_days.is_some_and(in_window)
        }) && shared.iter().any(|provider| {
            &provider.provider == owner
                && provider
                    .records
                    .iter()
                    .any(|record| record.kind.id == kind.id && record.kind.value == kind.value)
        })
    };
    permitted.then(|| RecordInput::Event {
        id: event.id.clone(),
        owner: event.extension_id.clone(),
        day: event.day.to_string(),
        at_ms: event.at_ms,
        kind: kind.clone(),
        value: event.value,
    })
}

#[cfg(test)]
mod tests;
