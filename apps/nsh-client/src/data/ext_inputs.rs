//! The snapshot an extension runs on, built from the data modules and filtered by its grants.
//! Reads are tracked, so a change to the ledger reruns the extensions that use it.

use navi_extensions::{Inputs, Manifest, Permission, Txn};
use navi_finance::account::AccountKind;

use super::{clock, finance};
use crate::domain::meal::Day;

/// Builds `manifest`'s inputs: only what it asked for and was granted.
pub fn build(manifest: &Manifest, granted: &[Permission]) -> Inputs {
    let today = clock::today();
    let transactions = match manifest.inputs.transactions_days {
        Some(days) if granted.contains(&Permission::ReadFinance) => {
            let first = today.plus_days(-i32::from(days));
            Some(
                finance::transactions_snapshot()
                    .iter()
                    .filter(|t| {
                        let day = Day(t.at.date());
                        day >= first && day <= today
                    })
                    .filter_map(|t| {
                        // Spending is what went to expense accounts; income what came from income.
                        let spent: i64 = t
                            .postings
                            .iter()
                            .filter(|p| p.account.kind() == AccountKind::Expenses)
                            .map(|p| p.amount)
                            .sum();
                        let earned: i64 = t
                            .postings
                            .iter()
                            .filter(|p| p.account.kind() == AccountKind::Income)
                            .map(|p| -p.amount)
                            .sum();
                        let minor = earned - spent;
                        (minor != 0).then(|| Txn {
                            day: Day(t.at.date()).to_string(),
                            payee: t.payee.clone(),
                            minor,
                        })
                    })
                    .collect(),
            )
        }
        _ => None,
    };
    Inputs {
        today: today.to_string(),
        transactions,
        storage: Default::default(),
    }
}
