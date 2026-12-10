//! The home (four tabs), the pages pushed over it, and the parts they
//! share.

pub(crate) mod assets;
pub(crate) mod assistant;
mod capture;
pub(crate) use capture::receipt;
pub(crate) mod detail_kit;
mod dock;
#[cfg(feature = "extensions")]
mod extension_export;
#[cfg(feature = "extensions")]
pub(crate) mod extensions_page;
#[cfg(feature = "extensions")]
pub(crate) mod file_task_review;
pub(crate) mod finance;
pub(crate) mod finance_review;
pub(crate) mod holdings;
pub(crate) mod home;
#[cfg(feature = "extensions")]
pub(crate) mod integration_credentials;
pub(crate) mod meal_detail;
#[cfg(feature = "extensions")]
pub(crate) mod model_task_review;
mod net_worth_review;
mod parts;
pub(crate) mod quick_edit;
#[cfg(feature = "extensions")]
pub(crate) mod record_actions;
pub(crate) mod records;
pub(crate) mod records_jump;
pub(crate) mod review;
mod review_calendar;
mod review_cashflow;
mod review_charts;
pub(crate) mod review_facts;
pub(crate) mod review_reading;
pub(crate) mod review_v5;
pub(crate) mod rows;
mod settings;
pub(crate) mod settings_auto_capture;
pub(crate) mod settings_backup;
mod settings_backup_file;
mod settings_body;
pub(crate) mod settings_connections;
pub(crate) mod settings_diagnostics;
mod settings_model;
mod settings_restore;
pub(crate) mod settings_status;
mod settings_updates;
#[cfg(feature = "extensions")]
pub(crate) mod source_task_review;
pub(crate) mod today;
mod week_review;

pub use home::home_page;
pub use review::{edit_meal_page, failure_copy as review_failure_copy};
pub use settings::settings_page;
pub(crate) use settings_body::{body_profile_page, open_body_profile};
pub use settings_model::model_page;

pub(crate) mod review_note;
pub(crate) mod security_picker;
pub(crate) mod statement_import;

pub mod prices_and_rates;
