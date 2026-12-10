//! Device and reactive adapters over domain repositories, with host-owned
//! transactions for capture, measuring evidence and encrypted backup/restore.

pub mod accessibility;
pub mod assistant;
mod assistant_analysis;
#[cfg(feature = "extensions")]
mod assistant_extension;
pub mod assistant_store;
mod assistant_tools;
mod assistant_web;
pub mod backup;
pub mod backup_file;
pub mod body_metrics;
pub mod catalog;
pub mod clock;
pub mod db;
pub mod diagnostics;
mod ext_hook_contract;
#[cfg(feature = "extensions")]
mod ext_inputs;
#[cfg(feature = "extensions")]
pub mod extensions;
pub mod favorites;
pub mod finance;
pub mod keyboard;
pub mod market;
pub mod meals;
pub mod measurements;
pub mod notes;
pub mod payment_notices;
pub mod photos;
pub mod review_reading;
pub mod settings;
pub mod sms_capture;
pub mod statement_import;
pub mod tasks;
mod tls;
pub mod updates;
pub mod vision;
pub mod wearable;
pub mod webdav;
pub mod weights;

pub mod capture;
pub(crate) mod capture_context;

pub mod valuation;

pub mod history;
pub mod incoming;
