//! Confirmed ledger entries. New records come through conversation or import;
//! detail and explicit-save editing use the same sheet host.
//!
//! `form` owns the draft and its translation to and from balanced postings,
//! `editor` the sheet, `main_panel` and `panels` its bodies, `delete`
//! deletion with Undo, and `rows` the ledger rows and labels other pages
//! share.

mod delete;
mod detail;
mod editor;
mod form;
mod main_panel;
mod panels;
pub(crate) mod rows;

pub(super) use delete::confirm_delete;
pub(crate) use editor::{host, open_record, record_signal};
pub(super) use panels::purpose_field;
pub use rows::transaction_row;
pub(crate) use rows::transaction_title;
pub(super) use rows::{
    account_option, account_option_with_purpose, category_label, selected_account_label,
};

#[cfg(feature = "extensions")]
pub(crate) use delete::request_delete;
#[cfg(feature = "extensions")]
pub(crate) use editor::{can_edit, edit_record};
