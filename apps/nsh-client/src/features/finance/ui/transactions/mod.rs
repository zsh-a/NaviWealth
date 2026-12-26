//! Quick expenses, detail and explicit-save editing share a posting form.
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
mod quick;
pub(crate) mod rows;

pub(crate) use crate::features::records::record_labels::{category_label, transaction_title};
pub(crate) use delete::confirm_delete;
pub(crate) use editor::{host, open_record, record_signal};
pub(crate) use panels::purpose_field;
pub(crate) use quick::{QuickEntry, Transfer, quick_entry_sheet};
pub use rows::transaction_row;
pub(crate) use rows::{account_option, account_option_with_purpose, selected_account_label};

pub(crate) use delete::request_delete;
pub(crate) use editor::{can_edit, edit_record};
