//! The snapshot an extension runs on, built from the data modules and filtered by its grants.
//! Reads are tracked, so a change to the ledger reruns the extensions that use it.

use navi_extensions::{
    EventInput, HoldingInput, Inputs, Manifest, Permission, RecordInput, Scope, Txn,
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
    if matches!(
        scope,
        Scope::Account { .. } | Scope::Holding { .. } | Scope::Record { .. }
    ) || scope.is_nonfinance_record()
    {
        return None;
    }
    let floor = today.plus_days(-i32::from(days));
    let (first, last) = match scope {
        Scope::Review { from, to } => (
            from.parse::<Day>().unwrap_or(today).max(floor),
            to.parse::<Day>().unwrap_or(today).min(today),
        ),
        _ => (floor, today),
    };
    Some(
        extensions::storage::events::visible_snapshot()
            .iter()
            .filter(|event| {
                event.extension_id == manifest.id && (first..=last).contains(&event.day)
            })
            .cloned()
            .collect(),
    )
}

/// Builds `manifest`'s inputs: only what it asked for and was granted.
pub fn build(manifest: &Manifest, granted: &[Permission], scope: Scope) -> Inputs {
    let today = clock::today();
    let bounds = |days: u16| {
        let (first, last) = match &scope {
            Scope::Review { from, to } => (
                from.parse::<Day>().unwrap_or(today),
                to.parse::<Day>().unwrap_or(today).min(today),
            ),
            _ => (today.plus_days(-i32::from(days)), today),
        };
        (first.max(today.plus_days(-i32::from(days))), last)
    };
    let transactions = match manifest.inputs.transactions_days {
        Some(days)
            if granted.contains(&Permission::ReadFinance)
                && !matches!(scope, Scope::Holding { .. })
                && !scope.is_nonfinance_record() =>
        {
            let (first, last) = bounds(days);
            Some(
                finance::transactions_snapshot()
                    .iter()
                    .filter(|t| {
                        let day = Day(t.at.date());
                        day >= first && day <= last
                    })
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
                            Scope::Holding { .. } => false,
                            _ => true,
                        } {
                            return None;
                        }
                        (minor != 0).then(|| Txn {
                            day: Day(t.at.date()).to_string(),
                            payee: t.payee.clone(),
                            minor,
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
            let book = finance::holdings();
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
    Inputs {
        today: today.to_string(),
        transactions,
        events: own_events(manifest, &scope, today),
        storage: Default::default(),
        holding,
        shared: Vec::new(),
        health: health::series(manifest, granted, &scope, today),
        record: health::record(manifest, granted, &scope, today)
            .or_else(|| selected_event(manifest, &scope, today)),
        scope,
    }
}

/// Selected event details are not permission to read the owner's unrelated
/// records. Own kinds use the manifest's event window; foreign kinds require
/// the exact current pair grant and matching stored kind semantics.
fn selected_event(manifest: &Manifest, scope: &Scope, today: Day) -> Option<RecordInput> {
    let Scope::Event { owner, id } = scope else {
        return None;
    };
    let event = extensions::selected_event(owner, id)?;
    if event.day > today {
        return None;
    }
    let kind = event.recorded_kind();
    let permitted = if owner == &manifest.id {
        manifest.inputs.events_days.is_some_and(|days| {
            event.day >= today.plus_days(-i32::from(days))
                && (manifest
                    .record_kinds
                    .iter()
                    .any(|declared| declared.id == kind.id && declared.value == kind.value)
                    || (manifest.owner_defined_kinds
                        && navi_extensions::is_owner_kind_id(&kind.id)))
        })
    } else {
        extensions::outgoing_pairs(&manifest.id).iter().any(|pair| {
            pair.granted
                && &pair.dependency.provider == owner
                && manifest.dependencies.contains(&pair.dependency)
                && pair.dependency.record_kinds.contains(&kind.id)
                && pair
                    .dependency
                    .events_days
                    .is_some_and(|days| event.day >= today.plus_days(1 - i32::from(days)))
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
