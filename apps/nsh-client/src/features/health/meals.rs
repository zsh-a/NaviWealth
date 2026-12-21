//! The confirmed meals, kept in the app's database ([`super::db`]) and
//! mirrored in a signal for the pages. The signal is private: pages read
//! through these functions and change meals only with [`save`], [`remove`]
//! and [`restore`]; each change is written to its row before returning.

use crate::features::records::attachments;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use navi_health::store;
use nsh_core::prelude::*;

use crate::{
    features::dining,
    infrastructure::{clock, database as db},
};
use navi_health::{
    meal::{Day, DaySummary, Meal, meals_of, summarize},
    nutrition::Food,
};

#[derive(Clone, Default, PartialEq)]
struct Meals {
    rows: Arc<Vec<Meal>>,
    summaries: Arc<BTreeMap<Day, DaySummary>>,
    by_id: HashMap<String, usize>,
}

impl Meals {
    fn from_rows(rows: Vec<Meal>) -> Self {
        let mut summaries = BTreeMap::<Day, DaySummary>::new();
        let mut by_id = HashMap::with_capacity(rows.len());
        for (index, meal) in rows.iter().enumerate() {
            by_id.insert(meal.id.clone(), index);
            let day = summaries.entry(meal.day).or_default();
            day.total += meal.total();
            day.meals += 1;
        }
        Self {
            rows: rows.into(),
            summaries: summaries.into(),
            by_id,
        }
    }

    fn row(&self, id: &str) -> Option<&Meal> {
        self.by_id.get(id).map(|&index| &self.rows[index])
    }

    fn refresh_day(&mut self, day: Day) {
        let summary = summarize(self.rows.iter(), day);
        let summaries = Arc::make_mut(&mut self.summaries);
        if summary.meals == 0 {
            summaries.remove(&day);
        } else {
            summaries.insert(day, summary);
        }
    }

    fn reflect(&mut self, meal: Meal) {
        let day = meal.day;
        let rows = Arc::make_mut(&mut self.rows);
        let replacing = self.by_id.contains_key(&meal.id);
        let old_day = if let Some(&index) = self.by_id.get(&meal.id) {
            std::mem::replace(&mut rows[index], meal).day
        } else {
            self.by_id.insert(meal.id.clone(), rows.len());
            rows.push(meal);
            day
        };
        let keep = replacing && old_day == day && self.summaries[&day].complete;
        self.refresh_day(day);
        if keep {
            self.mark(day, true);
        }
        if old_day != day {
            self.refresh_day(old_day);
        }
    }

    fn mark(&mut self, day: Day, complete: bool) {
        if let Some(summary) = Arc::make_mut(&mut self.summaries).get_mut(&day) {
            summary.complete = complete;
        }
    }

    fn forget(&mut self, id: &str) {
        if let Some(index) = self.by_id.remove(id) {
            let rows = Arc::make_mut(&mut self.rows);
            let old = rows.remove(index);
            // Preserve log order for the editor and existing query snapshots.
            for (i, meal) in rows.iter().enumerate().skip(index) {
                *self.by_id.get_mut(&meal.id).expect("indexed meal") = i;
            }
            self.refresh_day(old.day);
        }
    }
}

fn meals() -> Signal<Meals> {
    global::<Meals>()
}

/// Subscribe to committed state changes without copying its rows.
pub(crate) fn observe_changes() {
    meals().with(|_| ());
}

pub fn load() -> Result<(), String> {
    let publish = db::with(read_snapshot).ok_or("database unavailable")??;
    publish();
    Ok(())
}

/// Load confirmed records on the storage reader.
pub(crate) fn read_snapshot(c: &rusqlite::Connection) -> Result<impl FnOnce() + use<>, String> {
    let mut state = Meals::from_rows(store::meals(c).map_err(|e| e.to_string())?);
    let mut stmt = c
        .prepare("SELECT day FROM complete_meal_days")
        .map_err(|e| e.to_string())?;
    for row in stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
    {
        let day = row
            .map_err(|e| e.to_string())?
            .parse()
            .map_err(|_| "invalid meal day")?;
        state.mark(day, true);
    }
    Ok(move || {
        meals().set(state);
    })
}

/// Publish only a committed meal. Cross-domain confirmation uses this after
/// its host-owned transaction succeeds.
pub(crate) fn reflect(meal: Meal) {
    meals().update(|rows| rows.reflect(meal));
}

pub(crate) fn forget(id: &str) {
    meals().update(|rows| rows.forget(id));
}

/// `day`'s meals in the order they were logged (tracked).
pub fn on(day: Day) -> Vec<Meal> {
    meals().with(|meals| meals_of(&meals.rows, day, |ms| clock::zoned(ms).time()))
}

/// What `day`'s meals add up to (tracked).
pub fn summary(day: Day) -> DaySummary {
    meals().with(|meals| meals.summaries.get(&day).copied().unwrap_or_default())
}

pub(crate) fn has_any_data() -> bool {
    meals().with(|meals| !meals.rows.is_empty())
}

/// Civil day marks come from the same committed daily index.
pub(crate) fn record_days(from: Day, to: Day) -> impl Iterator<Item = Day> {
    let rows = summaries_between(from, to);
    rows.into_iter().map(|(day, _)| day)
}

/// The compact daily index is published together with the committed meals.
pub(crate) fn summaries_snapshot() -> Arc<BTreeMap<Day, DaySummary>> {
    meals().with(|meals| meals.summaries.clone())
}

pub(crate) fn summaries_between(from: Day, to: Day) -> Vec<(Day, DaySummary)> {
    if from > to {
        return Vec::new();
    }
    meals().with(|meals| {
        meals
            .summaries
            .range(from..=to)
            .map(|(&day, &summary)| (day, summary))
            .collect()
    })
}

/// The meal `id`, while it exists (tracked).
pub fn get(id: &str) -> Option<Meal> {
    meals().with(|meals| meals.row(id).cloned())
}

/// Adds `meal`, or replaces the one with its id.
pub fn save(meal: Meal) -> Result<(), String> {
    db::with(|connection| -> Result<(), store::Error> {
        let tx = connection.unchecked_transaction()?;
        let files = attachments::read(&tx, "meal", &meal.id)?;
        if files.first() != meal.photo.as_ref() {
            if store::meal(&tx, &meal.id)?.is_some() {
                return Err(store::Error::Invalid("meal cover changed"));
            }
            attachments::replace(&tx, "meal", &meal.id, meal.photo.as_slice())?;
        }
        store::save_meal(&tx, &meal)?;
        tx.commit()?;
        Ok(())
    })
    .ok_or("the database is not open")?
    .map_err(|error| error.to_string())?;
    publish_saved(meal);
    Ok(())
}

pub(crate) fn publish_saved(meal: Meal) {
    let expected = meal.clone();
    reflect(meal);
    crate::extension_host::runtime::emissions::record(
        navi_extensions::ConfirmedRecordKind::Meal,
        move || get(&expected.id).as_ref() == Some(&expected),
    );
}

pub(crate) fn set_complete(day: Day, complete: bool) -> Result<(), String> {
    if summary(day).meals == 0 || day > clock::today() {
        return Err("no meals for this day".into());
    }
    db::with(|c| {
        c.execute(
            if complete {
                "INSERT OR IGNORE INTO complete_meal_days(day) VALUES(?1)"
            } else {
                "DELETE FROM complete_meal_days WHERE day=?1"
            },
            [day.to_string()],
        )
    })
    .ok_or("database unavailable")?
    .map_err(|e| e.to_string())?;
    meals().update(|rows| rows.mark(day, complete));
    Ok(())
}

#[derive(Clone)]
pub(crate) struct RemovedMeal {
    pub meal: Meal,
    files: Vec<String>,
    bill: Option<dining::Bill>,
    complete: bool,
}

pub fn remove(id: &str) -> Result<Option<RemovedMeal>, String> {
    let Some(meal) = get(id) else {
        return Ok(None);
    };
    remove_expected(&meal)
}

pub fn remove_expected(expected: &Meal) -> Result<Option<RemovedMeal>, String> {
    let complete = summary(expected.day).complete;
    let removed = db::with(|c| -> Result<_, store::Error> {
        let bill = dining::for_meal(c, &expected.id)?;
        let files = attachments::read(c, "meal", &expected.id)?;
        Ok(
            store::remove_meal_expected(c, expected)?.map(|meal| RemovedMeal {
                meal,
                files,
                bill,
                complete,
            }),
        )
    })
    .ok_or("the database is not open")?
    .map_err(|e| e.to_string())?;
    if removed.is_some() {
        forget(&expected.id);
    }
    Ok(removed)
}

pub fn restore(removed: &RemovedMeal) -> Result<(), String> {
    let meal = &removed.meal;
    db::with(|c| -> Result<_, store::Error> {
        let tx = c.unchecked_transaction()?;
        store::insert_meal(&tx, meal)?;
        attachments::replace(&tx, "meal", &meal.id, &removed.files)?;
        if let Some(bill) = &removed.bill {
            bill.restore(&tx, Some(&meal.id))?;
        }
        if removed.complete {
            tx.execute(
                "INSERT INTO complete_meal_days(day) VALUES(?1)",
                [meal.day.to_string()],
            )?;
        }
        tx.commit()?;
        Ok(())
    })
    .ok_or("the database is not open")?
    .map_err(|error| error.to_string())?;
    meals().update(|rows| {
        rows.reflect(meal.clone());
        rows.mark(meal.day, removed.complete);
    });
    Ok(())
}

/// The most recently eaten foods, one per name (case-insensitive), newest
/// first: what the food editor offers to add again.
pub fn recent_foods(limit: usize) -> Vec<Food> {
    meals().with_untracked(|meals| latest_foods(&meals.rows, limit, |ms| clock::zoned(ms).time()))
}

fn latest_foods(
    meals: &[Meal],
    limit: usize,
    local_time: impl Fn(i64) -> jiff::civil::Time,
) -> Vec<Food> {
    let mut ordered: Vec<&Meal> = meals.iter().collect();
    ordered.sort_by_key(|meal| {
        std::cmp::Reverse((
            meal.day,
            meal.occurrence.time(|| local_time(meal.logged_at_ms)),
            meal.logged_at_ms,
        ))
    });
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
    meals().with_untracked(|meals| meals.rows.iter().filter_map(|m| m.photo.clone()).collect())
}

/// Share the committed meal rows with background queries without cloning foods.
pub(crate) fn snapshot() -> Arc<Vec<Meal>> {
    meals().with(|meals| meals.rows.clone())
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
    use navi_health::{
        meal::MealSlot,
        nutrition::{FoodSource, Nutrients},
    };

    fn meal(id: &str, at: i64, names: &[&str]) -> Meal {
        Meal {
            id: id.to_owned(),
            day: Day("2026-11-13".parse().unwrap()),
            occurrence: Default::default(),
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
        assert_eq!(state.rows.len(), 20_000);
        assert_eq!(state.summaries.len(), 4_000);
        let last = first.plus_days(3999);
        let week: Vec<_> = state.summaries.range(last.plus_days(-6)..=last).collect();
        assert_eq!(week.len(), 7);
        assert!(
            week.iter()
                .all(|(_, day)| day.meals == 5 && day.total.kcal == 500.0)
        );
        let captured = state.summaries.clone();
        assert!(Arc::ptr_eq(&captured, &state.summaries));
    }

    #[test]
    fn daily_summary_index_tracks_edits_moves_removals_and_retained_snapshots() {
        let mut a = meal("a", 1, &["Rice"]);
        let b = meal("b", 2, &["Egg"]);
        let first = a.day;
        let second = first.plus_days(1);
        let mut state = Meals::from_rows(vec![a.clone(), b.clone()]);
        let old = state.summaries.clone();
        assert_eq!(old[&first], summarize([&a, &b], first));
        a.day = second;
        state.reflect(a.clone());
        assert_eq!(state.summaries[&first], summarize([&b], first));
        assert_eq!(state.summaries[&second], summarize([&a], second));
        assert_eq!(old[&first].meals, 2);
        state.forget("b");
        assert!(!state.summaries.contains_key(&first));
        state.forget("a");
        assert!(state.summaries.is_empty());
    }

    #[test]
    fn id_index_preserves_order_across_removal_restore_and_edit() {
        let a = meal("a", 1, &["Rice"]);
        let mut b = meal("b", 2, &["Egg"]);
        let mut state = Meals::from_rows(vec![a.clone(), b.clone()]);
        let captured = state.rows.clone();
        state.forget("a");
        assert_eq!(state.row("a"), None);
        assert_eq!(state.row("b"), Some(&b));
        state.reflect(a.clone());
        b.photo = Some("lunch.nwimg".into());
        state.reflect(b.clone());
        assert_eq!(state.row("b"), Some(&b));
        assert_eq!(state.row("a"), Some(&a));
        assert_eq!(&*state.rows, &[b, a]);
        assert_eq!(captured[0].id, "a");
        assert!(captured[1].photo.is_none());
    }

    #[test]
    fn recent_foods_are_newest_first_and_one_per_name() {
        let meals = vec![
            meal("old", 1, &["Rice", "Egg"]),
            meal("new", 3, &["rice ", "Tofu"]),
            meal("mid", 2, &["Apple"]),
        ];
        let names: Vec<_> = latest_foods(&meals, 10, |_| jiff::civil::Time::MIN)
            .into_iter()
            .map(|food| food.name)
            .collect();
        assert_eq!(names, ["rice ", "Tofu", "Apple", "Egg"]);
        assert_eq!(latest_foods(&meals, 2, |_| jiff::civil::Time::MIN).len(), 2);
    }
}
