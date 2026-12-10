//! Today projection helpers and native health detail/edit workflows.

mod body;
mod wearable;
mod weight;

pub use crate::data::meal_labels::{meal_title, slot_name};
pub use body::body_overview;
pub(crate) use body::log_weight;
pub(crate) use body::request_delete as request_weight_delete;
pub use wearable::wearable_sheet;
pub use weight::weight_editor;
