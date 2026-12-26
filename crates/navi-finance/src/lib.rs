//! NaviWealth's money truth, shared by every client: a double-entry journal
//! in account currency minor units and the balances, spending and net worth derived
//! from it. Statement extensions parse files; this crate validates their rows
//! and turns confirmed imports into balanced transactions.
//! Domain calculations are pure Rust; the repository owns confirmed SQLite writes.

/// The SHA-256 of `bytes` as lowercase hex — the integrity-fingerprint
/// form every persisted digest uses.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub mod account;
pub mod assets;
pub mod attribution;
pub mod catalog;
pub mod currency;
pub mod forecast;
pub mod history;
pub mod holdings;
pub mod import;
pub mod journal;
pub mod market;
pub mod money;
pub mod performance;
pub mod plans;
pub mod recognition;
pub mod repository;
pub mod research;
pub mod review;
pub mod statement;

pub mod valuation;

pub mod history_provider;

/// Complete finance storage contract for tools and domain fixtures.
pub const SCHEMA: &str = concat!(
    include_str!("schema.sql"),
    include_str!("receipt_routes.sql"),
    include_str!("refunds.sql"),
    include_str!("compact_drafts.sql"),
    include_str!("payment_proofs.sql"),
    include_str!("spending_labels.sql"),
    include_str!("reconciliation.sql"),
    include_str!("occurrence.sql"),
    include_str!("account_plans.sql"),
    include_str!("account_references.sql")
);
