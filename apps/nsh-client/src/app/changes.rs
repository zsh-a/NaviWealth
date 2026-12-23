//! Publish only after the owning transaction returned a committed receipt.
//! A failed projection is never an invitation to repeat the write.
use crate::features::{
    finance::ledger,
    health::{meals, weights},
    import::statement_import,
    review::notes,
};
use navi_finance::journal::Transaction;
use navi_health::meal::{Day, Meal};
use nsh_core::prelude::batch;
use std::collections::BTreeSet;

#[derive(Default)]
pub(crate) struct ChangeSet {
    pub finance: ledger::LedgerChanges,
    pub weight_days: BTreeSet<Day>,
    pub meals: Vec<Meal>,
    pub notes: Vec<(Day, String)>,
}

pub(crate) enum Operation {
    Add,
    Remove,
    Edit,
}

impl ChangeSet {
    pub fn weight(day: Day) {
        let mut changes = Self::default();
        changes.weight_days.insert(day);
        changes.publish(Operation::Edit);
    }

    /// Import and undo also change the pending statement and receipt queue.
    pub fn import(entries: &[Transaction], adding: bool) -> bool {
        batch(|| {
            let ledger = refresh_ledger(|| ledger::reflect_import(entries, adding));
            let drafts = statement_import::refresh_after_commit().inspect_err(|error| {
                log::error!("committed import: draft refresh failed: {error}");
            });
            ledger && drafts.is_ok()
        })
    }

    pub fn publish(self, operation: Operation) {
        batch(|| {
            for meal in self.meals {
                match operation {
                    Operation::Add => meals::reflect(meal),
                    Operation::Remove => meals::forget(&meal.id),
                    Operation::Edit => meals::publish_saved(meal),
                }
            }
            for (day, text) in self.notes {
                match operation {
                    Operation::Add => notes::reflect(day, Some(text)),
                    Operation::Remove => notes::reflect(day, None),
                    Operation::Edit => notes::publish_saved(day, text),
                }
            }
            if !self.weight_days.is_empty() {
                weights::refresh_days(self.weight_days);
            }
            match operation {
                Operation::Edit => {
                    if !self.finance.entries.is_empty() {
                        ledger::publish_edits(self.finance.entries);
                    }
                }
                Operation::Add | Operation::Remove => {
                    refresh_ledger(|| self.finance.reflect(matches!(operation, Operation::Add)));
                }
            }
        });
    }
}

fn refresh_ledger(incremental: impl FnOnce() -> bool) -> bool {
    incremental()
        || ledger::load()
            .inspect_err(|error| {
                log::error!("committed ledger: reload failed: {error}");
            })
            .is_ok()
}
