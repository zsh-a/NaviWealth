//! What a database holds, for a restore's impact: counts the owner recognizes.
use crate::{features::settings::preferences, infrastructure::database::RestoreError};
use rusqlite::Connection;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Contents {
    pub accounts: i64,
    pub transactions: i64,
    pub meals: i64,
    pub weights: i64,
    pub conversations: i64,
    pub events: i64,
    pub memories: i64,
    pub packages: i64,
    pub models: i64,
    pub settings: bool,
}

pub(crate) fn of(c: &Connection) -> Result<Contents, RestoreError> {
    // Income, expense and equity accounts are ledger categories, not money held or owed.
    let accounts = navi_finance::repository::accounts(c)
        .map_err(|_| RestoreError::Storage)?
        .iter()
        .filter(|account| account.kind().is_own())
        .count() as i64;
    let count = |table: &str| -> Result<i64, RestoreError> {
        c.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .map_err(|_| RestoreError::Storage)
    };
    let conversations = c
        .query_row(
            "SELECT COUNT(DISTINCT thread_id) FROM assistant_thread_segments",
            [],
            |r| r.get(0),
        )
        .map_err(|_| RestoreError::Storage)?;
    let settings = preferences::read(c).map_err(|_| RestoreError::Unreadable)?;
    Ok(Contents {
        models: settings.as_ref().map_or(0, |s| s.model_count()),
        settings: settings.is_some(),
        accounts,
        transactions: count("finance_transactions")?,
        meals: count("meals")?,
        weights: count("weights")?,
        conversations,
        events: count("ext_events")?,
        memories: count("assistant_memories")?,
        packages: count("ext_packages")?,
    })
}
