//! Device and reactive adapters over domain repositories, with host-owned
//! transactions for capture, measuring evidence and encrypted backup/restore.

pub mod accessibility;
pub mod assistant;
mod assistant_analysis;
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
mod ext_inputs;
pub mod extensions;
pub mod favorites;
pub mod finance;
pub mod keyboard;
pub mod market;
pub(crate) mod meal_labels;
pub mod meals;
pub mod measurements;
pub mod notes;
pub mod payment_notices;
pub mod photos;
pub(crate) mod portfolio;
pub(crate) mod record_labels;
pub(crate) mod record_projection;
pub(crate) mod review_context;
pub(crate) mod review_facts;
pub mod review_reading;
pub mod settings;
pub mod sms_capture;
pub mod statement_import;
pub mod tasks;
mod tls;
pub(crate) mod today_projection;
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
