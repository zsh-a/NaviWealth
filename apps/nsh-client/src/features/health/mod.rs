pub(crate) mod body_metrics;
pub(crate) mod favorites;
pub(crate) mod meal_labels;
pub(crate) mod meals;
pub(crate) mod measurements;
pub(crate) mod ui;
pub(crate) mod wearable;
pub(crate) mod weights;

use crate::infrastructure::database::Store;

/// Meals, favorites, weights, compositions, scale measurements and wearable days.
pub(crate) const STORE: Store = Store {
    device_only: navi_health::store::DEVICE_ONLY,
    validate: |c| navi_health::store::validate(c).map_err(|e| e.to_string()),
    ..Store::new(navi_health::store::TABLES)
};
