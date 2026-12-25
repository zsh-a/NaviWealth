//! Editable state for one already saved meal. New meals use the conversation.
use nsh_core::{element::ImageSrc, prelude::*};

use crate::{features::health::meals, infrastructure::photos, shell::nav};
use navi_health::{
    meal::{Day, Meal, MealSlot},
    nutrition::{Food, MAX_FOODS_PER_MEAL},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editing {
    Food(u64),
    New,
}

#[derive(Clone, Copy)]
pub struct Draft {
    pub day: Signal<Day>,
    meal_id: Stored<String>,
    occurrence: navi_health::meal::Occurrence,
    logged_at: Stored<i64>,
    pub foods: Signal<Vec<Food>>,
    pub slot: Signal<MealSlot>,
    title: Stored<Option<String>>,
    pub model: Signal<Option<String>>,
    prompt_version: Stored<Option<String>>,
    extension_origin: Stored<Option<navi_health::meal::MealExtensionOrigin>>,
    pub photo: Signal<Option<ImageSrc>>,
    original: Stored<(Day, MealSlot, Vec<Food>)>,
    pub leaving: Signal<bool>,
    pub editing: Signal<Option<Editing>>,
    pub choosing_day: Signal<bool>,
}

impl Draft {
    pub fn editing_meal(meal: &Meal) -> Self {
        let id = meal.id.clone();
        Self {
            day: signal(meal.day),
            meal_id: stored(meal.id.clone()),
            occurrence: meal.occurrence,
            logged_at: stored(meal.logged_at_ms),
            foods: signal(meal.foods.clone()),
            slot: signal(meal.slot),
            title: stored(meal.title.clone()),
            model: signal(meal.model.clone()),
            prompt_version: stored(meal.prompt_version.clone()),
            extension_origin: stored(meal.extension_origin.clone()),
            photo: photos::resource(
                move || crate::features::records::attachments::cover("meal", &id),
                photos::MediaSize::Detail,
            ),
            original: stored((meal.day, meal.slot, meal.foods.clone())),
            leaving: signal(false),
            editing: signal(None),
            choosing_day: signal(false),
        }
    }

    pub fn add_food(self, food: Food) {
        self.foods.update(|foods| {
            if foods.len() < MAX_FOODS_PER_MEAL {
                foods.push(food);
            }
        });
    }

    pub fn update_food(self, food: Food) {
        self.foods.update(|foods| {
            if let Some(kept) = foods.iter_mut().find(|kept| kept.id == food.id) {
                *kept = food;
            }
        });
    }

    pub fn remove_food(self, id: u64) {
        self.foods
            .update(|foods| foods.retain(|food| food.id != id));
    }

    pub fn can_save(&self) -> bool {
        self.has_unsaved_work()
            && self.meal_id.with(|id| meals::get(id).is_some())
            && self
                .foods
                .with(|foods| !foods.is_empty() && foods.iter().all(|food| food.validate().is_ok()))
    }

    pub fn has_unsaved_work(&self) -> bool {
        !self.leaving.get()
            && self.original.with(|(day, slot, foods)| {
                self.day.get() != *day
                    || self.slot.get() != *slot
                    || self.foods.with(|edited| edited != foods)
            })
    }

    pub fn save(self) -> bool {
        if !untracked(|| self.can_save()) {
            return false;
        }
        let result = meals::save(Meal {
            id: self.meal_id.get(),
            day: self.day.get_untracked(),
            occurrence: self.occurrence,
            logged_at_ms: self.logged_at.get(),
            slot: self.slot.get_untracked(),
            title: self.title.get(),
            foods: self.foods.get_untracked(),
            model: self.model.get_untracked(),
            prompt_version: self.prompt_version.get(),
            extension_origin: self.extension_origin.get(),
        });
        if let Err(error) = result {
            crate::ui::feedback::show_storage_error(error);
            return false;
        }
        self.leaving.set(true);
        nav::pop();
        true
    }
}
