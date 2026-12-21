//! Shared display names for meal records and their slots.
use crate::i18n::Strings;
use navi_health::meal::{Meal, MealSlot};

/// What a meal is called: the model's title, else its foods.
pub fn meal_title(meal: &Meal) -> String {
    if let Some(title) = meal.title.as_ref().filter(|t| !t.trim().is_empty()) {
        return title.clone();
    }
    let names: Vec<&str> = meal.foods.iter().map(|f| f.name.as_str()).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first, second] => format!("{first}, {second}"),
        [first, second, rest @ ..] => format!("{first}, {second} +{}", rest.len()),
    }
}

/// A slot's name.
pub fn slot_name(strings: &Strings, slot: MealSlot) -> &'static str {
    match slot {
        MealSlot::Breakfast => strings.breakfast,
        MealSlot::Lunch => strings.lunch,
        MealSlot::Dinner => strings.dinner,
        MealSlot::Snack => strings.snack,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_health::nutrition::{Food, FoodSource, Nutrients};

    fn meal(title: Option<&str>, names: &[&str]) -> Meal {
        Meal {
            id: "m".into(),
            day: "2026-11-12".parse().unwrap(),
            occurrence: Default::default(),
            logged_at_ms: 0,
            slot: MealSlot::Lunch,
            title: title.map(str::to_owned),
            foods: names
                .iter()
                .map(|name| Food {
                    id: 1,
                    name: (*name).to_owned(),
                    grams: 10.0,
                    per_100g: Nutrients::ZERO,
                    source: FoodSource::Manual,
                    confidence: None,
                    estimated_grams: None,
                })
                .collect(),
            photo: None,
            model: None,
            prompt_version: None,
            extension_origin: None,
        }
    }

    #[test]
    fn titles_fall_back_to_food_names() {
        assert_eq!(meal_title(&meal(Some("牛肉面"), &["面"])), "牛肉面");
        assert_eq!(meal_title(&meal(None, &["Rice"])), "Rice");
        assert_eq!(meal_title(&meal(Some(" "), &["Rice", "Egg"])), "Rice, Egg");
        assert_eq!(meal_title(&meal(None, &["A", "B", "C", "D"])), "A, B +2");
    }
}
