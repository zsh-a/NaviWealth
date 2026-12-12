//! Historical SQLite single-meal draft wire shape, used only at migration.
use serde::{Deserialize, Serialize};

use navi_health::{
    meal::{Day, MealSlot},
    nutrition::Food,
};

/// Where a draft's recognition is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PendingStatus {
    /// The model is reading the photo.
    Analyzing,
    /// Foods to confirm.
    Ready,
    /// The model found no food.
    NoFood,
    /// Recognition failed, or the app closed while it ran.
    Failed,
}

/// A meal waiting for confirmation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingMeal {
    pub id: String,
    pub day: Day,
    pub slot: MealSlot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub foods: Vec<Food>,
    /// The kept photo's name (shared with the meal it becomes).
    pub photo: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_version: Option<String>,
    /// Foods the model returned that could not be read.
    #[serde(default)]
    pub skipped: usize,
    pub status: PendingStatus,
    pub created_at_ms: i64,
}

/// Source facts that must survive migration and confirmation. The old draft did
/// not persist a provider error code; its failed/interrupted status is all that
/// can be recovered after restart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MealOrigin {
    pub status: PendingStatus,
    pub model: Option<String>,
    pub prompt_version: Option<String>,
}

impl PendingMeal {
    pub fn is_valid(&self) -> bool {
        !self.id.is_empty()
            && crate::infrastructure::backup::bundle::is_photo_name(&self.photo)
            && self.created_at_ms >= 0
            && (self.status != PendingStatus::Ready || !self.foods.is_empty())
            && self.foods.iter().all(|food| food.validate().is_ok())
    }
}
