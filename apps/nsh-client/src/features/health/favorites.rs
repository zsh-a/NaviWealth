//! Favorites ([`navi_health::favorite`]), kept in the database's
//! `saved_meals` table and mirrored in a private signal like the meals.
//! A favorite shares its photo files with the meals it came from or made.

use crate::features::records::attachments;

use navi_health::store;
use nsh_core::prelude::*;

use crate::{
    features::health::meals,
    infrastructure::{clock, database as db},
};
use navi_health::{
    favorite::{Favorite, by_use},
    meal::{Day, Meal, MealSlot},
};

#[derive(Clone, Default, PartialEq)]
struct Favorites(Vec<Favorite>);

fn favorites() -> Signal<Favorites> {
    global::<Favorites>()
}

pub(crate) fn read_snapshot(c: &rusqlite::Connection) -> Result<impl FnOnce() + use<>, String> {
    let rows = store::favorites(c).map_err(|e| e.to_string())?;
    Ok(move || {
        favorites().set(Favorites(rows));
    })
}

fn reflect(favorite: Favorite) {
    favorites().update(
        |list| match list.0.iter_mut().find(|kept| kept.id == favorite.id) {
            Some(kept) => *kept = favorite,
            None => list.0.push(favorite),
        },
    );
}

fn write<T>(
    operation: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<T, store::Error>,
) -> Result<T, String> {
    db::with(|c| -> Result<T, store::Error> {
        let tx = c.unchecked_transaction()?;
        let result = operation(&tx)?;
        tx.commit()?;
        Ok(result)
    })
    .ok_or("the database is not open")?
    .map_err(|e| e.to_string())
}

/// Every favorite, most recently used first (tracked).
pub fn all() -> Vec<Favorite> {
    favorites().with(|list| by_use(&list.0))
}

/// Whether there is any favorite (tracked).
pub fn any() -> bool {
    favorites().with(|list| !list.0.is_empty())
}

/// The favorite saved from the meal `meal_id`, if any (tracked).
pub fn of_meal(meal_id: &str) -> Option<Favorite> {
    favorites().with(|list| {
        list.0
            .iter()
            .find(|favorite| favorite.source_meal.as_deref() == Some(meal_id))
            .cloned()
    })
}

/// The favorite `id` (untracked).
pub fn get(id: &str) -> Option<Favorite> {
    favorites().with_untracked(|list| list.0.iter().find(|f| f.id == id).cloned())
}

/// Share the files, not the order: later changes to either record are independent.
pub fn save_from(meal: &Meal) -> Result<Favorite, String> {
    let favorite = Favorite::from_meal(meal, format!("f{}", meals::new_meal_id()), clock::now_ms());
    write(|tx| save_from_in(tx, &meal.id, &favorite))?;
    reflect(favorite.clone());
    Ok(favorite)
}

pub(crate) fn save_from_in(
    tx: &rusqlite::Transaction<'_>,
    meal_id: &str,
    favorite: &Favorite,
) -> Result<(), store::Error> {
    store::save_favorite(tx, favorite)?;
    attachments::copy_links(tx, ("meal", meal_id), ("favorite", &favorite.id))?;
    Ok(())
}

#[derive(Clone)]
pub struct Removed(Favorite, Vec<String>);

pub fn remove(id: &str) -> Result<Option<Removed>, String> {
    let removed = write(|tx| {
        let files = attachments::read(tx, "favorite", id)?;
        Ok(store::remove_favorite_in(tx, id)?.map(|f| Removed(f, files)))
    })?;
    favorites().update(|list| list.0.retain(|f| f.id != id));
    Ok(removed)
}

pub fn restore(Removed(favorite, files): Removed) -> Result<(), String> {
    write(|tx| {
        store::save_favorite(tx, &favorite)?;
        attachments::replace(tx, "favorite", &favorite.id, &files)?;
        Ok(())
    })?;
    reflect(favorite);
    Ok(())
}

/// The meal and favorite's last-use time commit together before UI publication.
pub fn log(id: &str, day: Day) -> Result<Option<Meal>, String> {
    let Some(mut favorite) = get(id) else {
        return Ok(None);
    };
    let now = clock::now_ms();
    let (hour, minute) = clock::hour_minute(now);
    let meal = favorite.to_meal(
        meals::new_meal_id(),
        day,
        MealSlot::at(hour, minute),
        now,
        meals::new_food_id,
    );
    favorite.used_at_ms = now;
    write(|tx| log_in(tx, &favorite, &meal))?;
    batch(|| {
        meals::reflect(meal.clone());
        reflect(favorite);
    });
    Ok(Some(meal))
}

pub(crate) fn log_in(
    tx: &rusqlite::Transaction<'_>,
    favorite: &Favorite,
    meal: &Meal,
) -> Result<(), store::Error> {
    store::log_favorite_in(tx, favorite, meal)?;
    attachments::copy_links(tx, ("favorite", &favorite.id), ("meal", &meal.id))?;
    Ok(())
}
