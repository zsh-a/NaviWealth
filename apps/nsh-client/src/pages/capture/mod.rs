//! Shared conversation record cards and saved-record receipts.
mod accounts;
mod details;
mod editor;
mod evidence;
pub(in crate::pages) mod favorites;
mod inline;
pub(crate) use inline::inline_review;
pub(crate) mod receipt;
mod summary;
pub(in crate::pages) use summary::record_brief;
