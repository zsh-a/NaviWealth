//! The home (four tabs), the pages pushed over it, and the parts they
//! share.

pub(crate) mod assets;
pub(crate) mod assistant;
mod capture;
pub(crate) use capture::favorites::favorite_sheet;
pub(crate) use capture::receipt;
pub(crate) mod detail_kit;
mod dock;
mod extension_export;
pub(crate) mod extensions_page;
pub(crate) mod file_task_review;
pub(crate) mod finance;
pub(crate) mod holdings;
pub(crate) mod home;
pub(crate) mod integration_credentials;
pub(crate) mod meal_detail;
pub(crate) mod model_picker;
pub(crate) mod model_task_review;
mod parts;
pub(crate) mod quick_edit;
pub(crate) mod record_actions;
pub(crate) mod records;
pub(crate) mod records_jump;
pub(crate) mod review;
pub(crate) mod rows;
pub(crate) mod settings;
pub(crate) mod settings_auto_capture;
pub(crate) mod settings_backup;
mod settings_backup_file;
pub(crate) mod settings_body;
pub(crate) mod settings_connections;
pub(crate) mod settings_diagnostics;
mod settings_kit;
pub(crate) mod settings_model;
mod settings_restore;
pub(crate) mod settings_status;
pub(crate) mod settings_updates;
pub(crate) mod source_task_review;
pub(crate) mod today;

pub use home::home_page;
pub use review::{edit_meal_page, failure_copy as review_failure_copy};
pub use settings::settings_page;
pub(crate) use settings_body::{body_profile_page, open_body_profile};
pub use settings_model::model_page;

pub(crate) mod review_note;
pub(crate) mod security_picker;
pub(crate) mod statement_import;

pub mod prices_and_rates;
