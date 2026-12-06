//! The snapshot an extension runs on, built from the data modules and filtered by its grants.
//! Reads are tracked, so a change to the ledger reruns the extensions that use it.

use navi_extensions::{EventInput, HoldingInput, Inputs, Manifest, Permission, Scope, Txn};
use navi_finance::{account::AccountKind, currency::Currency};

use super::{clock, finance};
use crate::domain::meal::Day;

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
                && !matches!(scope, Scope::Holding { .. }) =>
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
        events: manifest
            .inputs
            .events_days
            .filter(|_| {
                !matches!(
                    scope,
                    Scope::Account { .. } | Scope::Holding { .. } | Scope::Record { .. }
                )
            })
            .map(|days| {
                let (first, last) = bounds(days);
                super::extensions::events()
                    .into_iter()
                    .filter(|event| {
                        event.extension_id == manifest.id && event.day >= first && event.day <= last
                    })
                    .map(|event| EventInput {
                        extension_id: event.extension_id,
                        kind_id: event.kind_id,
                        day: event.day.to_string(),
                        at_ms: event.at_ms,
                        value: event.value,
                    })
                    .collect()
            }),
        storage: Default::default(),
        holding,
        shared: Vec::new(),
        scope,
    }
}
