//! Favorites: meals the owner eats often, kept apart from the meal they
//! came from so they can be logged again on any day. A favorite is a copy:
//! changing or deleting the original meal leaves it as it was.

use serde::{Deserialize, Serialize};

use super::{
    meal::{Day, Meal, MealExtensionOrigin, MealSlot},
    nutrition::{Food, MAX_FOODS_PER_MEAL, Nutrients, total},
};

/// A meal kept to log again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Favorite {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub foods: Vec<Food>,
    /// The meal it was saved from, while that is the one the owner sees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_meal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension_origin: Option<MealExtensionOrigin>,
    pub saved_at_ms: i64,
    /// When it was last logged (or saved); orders the list.
    pub used_at_ms: i64,
}

impl Favorite {
    /// A favorite `id` with `meal`'s title, foods and provenance.
    pub fn from_meal(meal: &Meal, id: String, now_ms: i64) -> Self {
        Self {
            id,
            title: meal.title.clone(),
            foods: meal.foods.clone(),
            source_meal: Some(meal.id.clone()),
            model: meal.model.clone(),
            prompt_version: meal.prompt_version.clone(),
            extension_origin: meal.extension_origin.clone(),
            saved_at_ms: now_ms,
            used_at_ms: now_ms,
        }
    }

    /// A new meal `id` on `day` with this favorite's foods (fresh ids from
    /// `food_id`), title and provenance.
    pub fn to_meal(
        &self,
        id: String,
        day: Day,
        slot: MealSlot,
        now_ms: i64,
        mut food_id: impl FnMut() -> u64,
    ) -> Meal {
        Meal {
            id,
            day,
            occurrence: Default::default(),
            logged_at_ms: now_ms,
            slot,
            title: self.title.clone(),
            foods: self
                .foods
                .iter()
                .map(|food| Food {
                    id: food_id(),
                    // This is the new serving's starting point. Reusing one
                    // correction is not a series of independent corrections.
                    estimated_grams: food.estimated_grams.map(|_| food.grams),
                    ..food.clone()
                })
                .collect(),
            model: self.model.clone(),
            prompt_version: self.prompt_version.clone(),
            extension_origin: self.extension_origin.clone(),
        }
    }

    /// What it adds up to.
    pub fn total(&self) -> Nutrients {
        total(&self.foods)
    }

    /// Its title, or its foods' names when the model gave none.
    pub fn name(&self) -> String {
        match self.title.as_deref().map(str::trim) {
            Some(title) if !title.is_empty() => title.to_owned(),
            _ => self
                .foods
                .iter()
                .map(|food| food.name.trim())
                .collect::<Vec<_>>()
                .join(", "),
        }
    }

    /// Whether it can be kept: an id and 1 to 30 valid foods.
    pub fn is_valid(&self) -> bool {
        !self.id.is_empty()
            && (1..=MAX_FOODS_PER_MEAL).contains(&self.foods.len())
            && self.foods.iter().all(|food| food.validate().is_ok())
            && (self.extension_origin.is_some()
                || !self
                    .foods
                    .iter()
                    .any(|food| food.source == crate::nutrition::FoodSource::ExtensionEstimate))
            && self.extension_origin.as_ref().is_none_or(|origin| {
                origin.is_valid() && self.model.is_none() && self.prompt_version.is_none()
            })
    }
}

/// `favorites` most recently used first.
pub fn by_use(favorites: &[Favorite]) -> Vec<Favorite> {
    let mut list = favorites.to_vec();
    list.sort_by(|a, b| {
        b.used_at_ms
            .cmp(&a.used_at_ms)
            .then_with(|| b.id.cmp(&a.id))
    });
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nutrition::FoodSource;

    fn meal() -> Meal {
        Meal {
            id: "m1".into(),
            day: "2026-11-10".parse().unwrap(),
            occurrence: Default::default(),
            logged_at_ms: 10,
            slot: MealSlot::Breakfast,
            title: Some("Oatmeal".into()),
            foods: vec![Food {
                id: 1,
                name: "Oats".into(),
                grams: 50.0,
                per_100g: Nutrients::new(380.0, 13.0, 67.0, 7.0),
                source: FoodSource::Manual,
                confidence: None,
                estimated_grams: None,
            }],
            model: Some("vision-1".into()),
            prompt_version: Some("p3".into()),
            extension_origin: None,
        }
    }

    #[test]
    fn extension_estimate_provenance_survives_favorite_and_relog() {
        let mut source = meal();
        source.model = None;
        source.prompt_version = None;
        source.foods[0].source = FoodSource::ExtensionEstimate;
        assert!(
            !source.is_valid(),
            "an extension estimate needs a package origin"
        );
        source.extension_origin = Some(MealExtensionOrigin {
            id: "recipe".into(),
            version: "2.1".into(),
        });
        assert!(source.is_valid());
        let favorite = Favorite::from_meal(&source, "f1".into(), 20);
        assert!(favorite.is_valid());
        let logged = favorite.to_meal("m2".into(), source.day, MealSlot::Lunch, 30, || 99);
        assert_eq!(logged.extension_origin, source.extension_origin);
        assert_eq!(logged.foods[0].source, FoodSource::ExtensionEstimate);
        assert!(logged.is_valid() && logged.model.is_none() && logged.prompt_version.is_none());
    }

    #[test]
    fn a_favorite_copies_the_meal_and_logs_a_new_one() {
        let favorite = Favorite::from_meal(&meal(), "f1".into(), 20);
        assert!(favorite.is_valid());
        assert_eq!(favorite.source_meal.as_deref(), Some("m1"));
        assert_eq!(favorite.total().kcal, 190.0);

        let day: Day = "2026-11-13".parse().unwrap();
        let logged = favorite.to_meal("m2".into(), day, MealSlot::Lunch, 30, || 99);
        assert_eq!(logged.id, "m2");
        assert_eq!(logged.day, day);
        assert_eq!(logged.slot, MealSlot::Lunch);
        assert_eq!(logged.foods[0].id, 99, "foods get fresh ids");
        assert_eq!(logged.foods[0].grams, 50.0);
        assert_eq!(logged.model.as_deref(), Some("vision-1"));
        assert!(logged.is_valid());
    }

    #[test]
    fn logging_an_adjusted_favorite_starts_from_the_accepted_serving() {
        let mut source = meal();
        source.foods[0].estimated_grams = Some(100.);
        let favorite = Favorite::from_meal(&source, "f1".into(), 20);
        let logged = favorite.to_meal("m2".into(), source.day, MealSlot::Lunch, 30, || 99);
        assert_eq!(logged.foods[0].estimated_grams, Some(50.));
        assert_eq!(favorite.foods[0].estimated_grams, Some(100.));
        assert!(logged.is_valid());
    }

    #[test]
    fn the_name_falls_back_to_the_foods() {
        let mut favorite = Favorite::from_meal(&meal(), "f1".into(), 0);
        assert_eq!(favorite.name(), "Oatmeal");
        favorite.title = Some("  ".into());
        assert_eq!(favorite.name(), "Oats");
    }

    #[test]
    fn the_most_recently_used_come_first() {
        let base = Favorite::from_meal(&meal(), "a".into(), 1);
        let newer = Favorite {
            id: "b".into(),
            used_at_ms: 5,
            ..base.clone()
        };
        let ids: Vec<_> = by_use(&[base, newer]).into_iter().map(|f| f.id).collect();
        assert_eq!(ids, ["b", "a"]);
    }
}
