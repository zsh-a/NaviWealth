//! Shared conversation record cards and saved-record receipts.
mod accounts;
mod details;
mod editor;
mod evidence;
pub(crate) mod favorites;
mod inline;
mod pricing;
pub(crate) use inline::{inline_receipt, inline_review};
pub(crate) mod receipt;
mod summary;
pub(crate) use summary::{portion_formula, record_brief};
