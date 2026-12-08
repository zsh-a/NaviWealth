//! The confirmed meals, kept in the app's database ([`super::db`]) and
//! mirrored in a signal for the pages. The signal is private: pages read
//! through these functions and change meals only with [`save`], [`remove`]
//! and [`restore`]; each change is written to its row before returning.

use std::{
    collections::{BTreeMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use navi_health::store;
use nsh_core::{prelude::*, storage::Storage};
use rusqlite::Connection;

use super::{clock, db};
use crate::domain::{
    meal::{Day, DaySummary, Meal, meals_of, summarize},
    nutrition::Food,
};

/// Where meals were kept before the database: moved once, then removed.
const LEGACY_KEY: &str = "meals.v1";

#[derive(Clone, Default, PartialEq)]
struct Meals(Arc<Vec<Meal>>, Arc<BTreeMap<Day, DaySummary>>);

impl Meals {
    fn from_rows(rows: Vec<Meal>) -> Self {
        let mut summaries = BTreeMap::<Day, DaySummary>::new();
        for meal in &rows {
            let day = summaries.entry(meal.day).or_default();
            day.total += meal.total();
            day.meals += 1;
        }
        Self(rows.into(), summaries.into())
    }

    fn refresh_day(&mut self, day: Day) {
        let summary = summarize(self.0.iter(), day);
        let summaries = Arc::make_mut(&mut self.1);
        if summary.meals == 0 {
            summaries.remove(&day);
        } else {
            summaries.insert(day, summary);
        }
    }

    fn reflect(&mut self, meal: Meal) {
        let day = meal.day;
        let rows = Arc::make_mut(&mut self.0);
        let old_day = match rows.iter_mut().find(|kept| kept.id == meal.id) {
            Some(kept) => {
                let old = kept.day;
                *kept = meal;
                old
            }
            None => {
                rows.push(meal);
                day
            }
        };
        self.refresh_day(day);
        if old_day != day {
            self.refresh_day(old_day);
        }
    }

    fn forget(&mut self, id: &str) {
        if let Some(index) = self.0.iter().position(|meal| meal.id == id) {
            let old = Arc::make_mut(&mut self.0).remove(index);
            self.refresh_day(old.day);
        }
    }
}

fn meals() -> Signal<Meals> {
    global::<Meals>()
}

/// Subscribe to committed state changes without copying its rows.
pub(super) fn observe_changes() {
    meals().with(|_| ());
}

/// Reads the kept meals; the root calls it once, after [`db::open`].
pub fn load() -> Result<(), String> {
    let list = db::with(|connection| {
        move_legacy(connection)?;
        store::meals(connection).map_err(|error| error.to_string())
    })
    .ok_or("the database is not open")??;
    meals().set(Meals::from_rows(list));
    Ok(())
}

/// A startup migration may read NSH KV on the owner. Ordinary persisted
/// records are decoded on the storage reader.
pub(crate) async fn load_async() -> Result<(), String> {
    db::with(move_legacy).ok_or("the database is not open")??;
    let state = db::read(|c| {
        store::meals(c)
            .map(Meals::from_rows)
            .map_err(|e| e.to_string())
    })
    .await?;
    meals().set(state);
    Ok(())
}

/// The legacy entry is removed only after every record validates and the
/// complete inventory commits. A malformed entry remains recoverable.
fn move_legacy(connection: &Connection) -> Result<(), String> {
    let Some(raw) = Storage::get_item(LEGACY_KEY) else {
        return Ok(());
    };
    #[derive(serde::Deserialize)]
    struct Legacy {
        version: u32,
        meals: Vec<Meal>,
    }
    let legacy: Legacy = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    if legacy.version != 1 || legacy.meals.iter().any(|meal| !meal.is_valid()) {
        return Err("invalid legacy meals".into());
    }
    store::import_legacy_meals(connection, &legacy.meals).map_err(|e| e.to_string())?;
    Storage::remove_item(LEGACY_KEY);
    log::debug!("meals: migrated {} records", legacy.meals.len());
    Ok(())
}

/// Publish only a committed meal. Cross-domain confirmation uses this after
/// its host-owned transaction succeeds.
pub(super) fn reflect(meal: Meal) {
    meals().update(|rows| rows.reflect(meal));
}

pub(super) fn forget(id: &str) {
    meals().update(|rows| rows.forget(id));
}

/// `day`'s meals in the order they were logged (tracked).
pub fn on(day: Day) -> Vec<Meal> {
    meals().with(|meals| meals_of(&meals.0, day))
}

/// What `day`'s meals add up to (tracked).
pub fn summary(day: Day) -> DaySummary {
    meals().with(|meals| meals.1.get(&day).copied().unwrap_or_default())
}

pub(crate) fn has_any_data() -> bool {
    meals().with(|meals| !meals.0.is_empty())
}

/// Civil day marks come from the same committed daily index.
pub(crate) fn record_days(from: Day, to: Day) -> impl Iterator<Item = Day> {
    let rows = summaries_between(from, to);
    rows.into_iter().map(|(day, _)| day)
}

/// The compact daily index is published together with the committed meals.
pub(super) fn summaries_snapshot() -> Arc<BTreeMap<Day, DaySummary>> {
    meals().with(|meals| meals.1.clone())
}

pub(super) fn summaries_between(from: Day, to: Day) -> Vec<(Day, DaySummary)> {
    if from > to {
        return Vec::new();
    }
    meals().with(|meals| {
        meals
            .1
            .range(from..=to)
            .map(|(&day, &summary)| (day, summary))
            .collect()
    })
}

/// The meal `id`, while it exists (tracked).
pub fn get(id: &str) -> Option<Meal> {
    meals().with(|meals| meals.0.iter().find(|meal| meal.id == id).cloned())
}

/// Adds `meal`, or replaces the one with its id.
pub fn save(meal: Meal) -> Result<(), String> {
    db::with(|connection| store::save_meal(connection, &meal))
        .ok_or("the database is not open")?
        .map_err(|error| error.to_string())?;
    #[cfg(feature = "extensions")]
    let expected = meal.clone();
    reflect(meal);
    #[cfg(feature = "extensions")]
    super::extensions::emissions::record(navi_extensions::ConfirmedRecordKind::Meal, move || {
        get(&expected.id).as_ref() == Some(&expected)
    });
    Ok(())
}

/// Removes a committed meal and returns it for Undo only after success.
pub fn remove(id: &str) -> Result<Option<Meal>, String> {
    let removed = db::with(|c| store::remove_meal(c, id))
        .ok_or("the database is not open")?
        .map_err(|e| e.to_string())?;
    if removed.is_some() {
        forget(id);
    }
    Ok(removed)
}

#[cfg(feature = "extensions")]
pub fn remove_expected(expected: &Meal) -> Result<Option<Meal>, String> {
    let removed = db::with(|c| store::remove_meal_expected(c, expected))
        .ok_or("the database is not open")?
        .map_err(|e| e.to_string())?;
    if removed.is_some() {
        forget(&expected.id);
    }
    Ok(removed)
}

pub fn restore(meal: Meal) -> Result<(), String> {
    db::with(|connection| store::insert_meal(connection, &meal))
        .ok_or("the database is not open")?
        .map_err(|error| error.to_string())?;
    reflect(meal);
    Ok(())
}

/// The most recently eaten foods, one per name (case-insensitive), newest
/// first: what the food editor offers to add again.
pub fn recent_foods(limit: usize) -> Vec<Food> {
    meals().with_untracked(|meals| latest_foods(&meals.0, limit))
}

fn latest_foods(meals: &[Meal], limit: usize) -> Vec<Food> {
    let mut ordered: Vec<&Meal> = meals.iter().collect();
    ordered.sort_by_key(|meal| std::cmp::Reverse(meal.logged_at_ms));
    let mut seen = HashSet::new();
    ordered
        .into_iter()
        .flat_map(|meal| meal.foods.iter())
        .filter(|food| seen.insert(food.name.trim().to_lowercase()))
        .take(limit)
        .cloned()
        .collect()
}

/// The photos the kept meals refer to.
pub fn photo_names() -> HashSet<String> {
    meals().with_untracked(|meals| meals.0.iter().filter_map(|m| m.photo.clone()).collect())
}

/// Share the committed meal rows with background queries without cloning foods.
pub(super) fn snapshot() -> Arc<Vec<Meal>> {
    meals().with(|meals| meals.0.clone())
}

/// Every kept meal (tracked), for previews and tests.
pub fn all() -> Vec<Meal> {
    (*snapshot()).clone()
}

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A new meal id, unique on this device.
pub fn new_meal_id() -> String {
    format!(
        "m{}-{}",
        clock::now_ms(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// A new food id, unique on this device.
pub fn new_food_id() -> u64 {
    let base = (clock::now_ms().max(0) as u64) << 12;
    base | (NEXT.fetch_add(1, Ordering::Relaxed) & 0xfff)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        meal::MealSlot,
        nutrition::{FoodSource, Nutrients},
    };

    fn meal(id: &str, at: i64, names: &[&str]) -> Meal {
        Meal {
            id: id.to_owned(),
            day: Day("2026-11-13".parse().unwrap()),
            logged_at_ms: at,
            slot: MealSlot::Lunch,
            title: None,
            foods: names
                .iter()
                .enumerate()
                .map(|(index, name)| Food {
                    id: at as u64 * 10 + index as u64,
                    name: (*name).to_owned(),
                    grams: 100.0,
                    per_100g: Nutrients::new(100.0, 1.0, 1.0, 1.0),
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
    fn daily_index_queries_a_bounded_window_of_a_large_history() {
        let mut rows = Vec::with_capacity(20_000);
        let first: Day = "2000-01-01".parse().unwrap();
        for i in 0..20_000 {
            let mut row = meal(&format!("fixture-{i}"), i + 1, &["Rice"]);
            row.day = first.plus_days((i / 5) as i32);
            rows.push(row);
        }
        let state = Meals::from_rows(rows);
        assert_eq!(state.0.len(), 20_000);
        assert_eq!(state.1.len(), 4_000);
        let last = first.plus_days(3999);
        let week: Vec<_> = state.1.range(last.plus_days(-6)..=last).collect();
        assert_eq!(week.len(), 7);
        assert!(
            week.iter()
                .all(|(_, day)| day.meals == 5 && day.total.kcal == 500.0)
        );
        let captured = state.1.clone();
        assert!(Arc::ptr_eq(&captured, &state.1));
    }

    #[test]
    fn daily_summary_index_tracks_edits_moves_removals_and_retained_snapshots() {
        let mut a = meal("a", 1, &["Rice"]);
        let b = meal("b", 2, &["Egg"]);
        let first = a.day;
        let second = first.plus_days(1);
        let mut state = Meals::from_rows(vec![a.clone(), b.clone()]);
        let old = state.1.clone();
        assert_eq!(old[&first], summarize([&a, &b], first));
        a.day = second;
        state.reflect(a.clone());
        assert_eq!(state.1[&first], summarize([&b], first));
        assert_eq!(state.1[&second], summarize([&a], second));
        assert_eq!(old[&first].meals, 2);
        state.forget("b");
        assert!(!state.1.contains_key(&first));
        state.forget("a");
        assert!(state.1.is_empty());
    }

    #[test]
    fn recent_foods_are_newest_first_and_one_per_name() {
        let meals = vec![
            meal("old", 1, &["Rice", "Egg"]),
            meal("new", 3, &["rice ", "Tofu"]),
            meal("mid", 2, &["Apple"]),
        ];
        let names: Vec<_> = latest_foods(&meals, 10)
            .into_iter()
            .map(|food| food.name)
            .collect();
        assert_eq!(names, ["rice ", "Tofu", "Apple", "Egg"]);
        assert_eq!(latest_foods(&meals, 2).len(), 2);
    }
}
