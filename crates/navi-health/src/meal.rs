//! Meals: confirmed foods on a local calendar day, how they are kept on
//! the device, and what a day adds up to.

use std::{fmt, str::FromStr};

use jiff::civil::Date;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::nutrition::{Food, MAX_FOODS_PER_MEAL, Nutrients, total};

/// A local calendar day. Meals keep the day they were eaten on, so another
/// time zone never moves one to a different day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day(pub Date);

impl Day {
    /// The day `days` after this one (before, when negative).
    pub fn plus_days(self, days: i32) -> Day {
        self.0
            .checked_add(jiff::Span::new().days(days))
            .map(Day)
            .unwrap_or(self)
    }

    /// Days from `other` to this day.
    pub fn days_since(self, other: Day) -> i32 {
        let span = self.0.since(other.0).unwrap_or_default();
        span.get_days()
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for Day {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.trim()
            .parse::<Date>()
            .map(Day)
            .map_err(|error| error.to_string())
    }
}

impl Serialize for Day {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Day {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// Which meal of the day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MealSlot {
    Breakfast,
    Lunch,
    Dinner,
    Snack,
}

impl MealSlot {
    /// Every slot, in the order of a day.
    pub const ALL: [MealSlot; 4] = [
        MealSlot::Breakfast,
        MealSlot::Lunch,
        MealSlot::Dinner,
        MealSlot::Snack,
    ];

    /// The usual slot for a meal at `hour`:`minute` local time.
    pub fn at(hour: u8, minute: u8) -> MealSlot {
        match u32::from(hour) * 60 + u32::from(minute) {
            240..630 => MealSlot::Breakfast,
            630..870 => MealSlot::Lunch,
            1020..1290 => MealSlot::Dinner,
            _ => MealSlot::Snack,
        }
    }
}

/// Origin of a confirmed estimate prepared by a reviewed extension package.
/// It is deliberately separate from model/prompt provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MealExtensionOrigin {
    pub id: String,
    pub version: String,
}
impl MealExtensionOrigin {
    pub fn is_valid(&self) -> bool {
        !self.id.is_empty()
            && self.id.len() <= 40
            && self
                .id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !self.version.is_empty()
            && self.version.len() <= 40
            && self
                .version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
    }
}

/// A confirmed meal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meal {
    pub id: String,
    /// The local day it counts toward.
    pub day: Day,
    /// When it was logged (Unix milliseconds); orders a day's meals.
    pub logged_at_ms: i64,
    #[serde(default, skip_serializing_if = "Occurrence::is_logged")]
    pub occurrence: Occurrence,
    pub slot: MealSlot,
    /// A short name the model suggested ("Beef noodle soup").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub foods: Vec<Food>,
    /// The model that estimated it, as provenance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The shared recognition prompt that produced the editable estimate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension_origin: Option<MealExtensionOrigin>,
}

/// Local wall time is independent of the immutable capture timestamp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Occurrence {
    #[default]
    Logged,
    Unknown,
    At(jiff::civil::Time),
}

impl Occurrence {
    fn is_logged(&self) -> bool {
        *self == Self::Logged
    }
    pub fn time(self, logged: impl FnOnce() -> jiff::civil::Time) -> Option<jiff::civil::Time> {
        match self {
            Self::Logged => Some(logged()),
            Self::Unknown => None,
            Self::At(time) => Some(time),
        }
    }
}

impl Meal {
    /// What the meal adds up to.
    pub fn total(&self) -> Nutrients {
        total(&self.foods)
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

/// What one day adds up to.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DaySummary {
    pub total: Nutrients,
    pub meals: usize,
    pub coverage: MealCoverage,
}

/// Coverage describes the log, never the owner's actual intake. Capture time
/// is not an eating time for backfilled meals.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MealCoverage {
    slots: [bool; 3],
    earliest: Option<jiff::civil::Time>,
    latest: Option<jiff::civil::Time>,
    untimed: bool,
    estimated: bool,
}

impl MealCoverage {
    fn index(slot: MealSlot) -> Option<usize> {
        match slot {
            MealSlot::Breakfast => Some(0),
            MealSlot::Lunch => Some(1),
            MealSlot::Dinner => Some(2),
            MealSlot::Snack => None,
        }
    }

    /// Whether this particular main meal was logged. A snack does not
    /// establish coverage for breakfast, lunch or dinner.
    pub fn recorded(self, slot: MealSlot) -> bool {
        Self::index(slot).is_some_and(|i| self.slots[i])
    }

    pub fn record(&mut self, slot: MealSlot, occurrence: Occurrence) {
        let Some(index) = Self::index(slot) else {
            return;
        };
        self.slots[index] = true;
        if let Occurrence::At(time) = occurrence {
            self.earliest = Some(self.earliest.map_or(time, |t| t.min(time)));
            self.latest = Some(self.latest.map_or(time, |t| t.max(time)));
        } else {
            self.untimed = true;
        }
    }

    /// Includes a model-estimated nutrient profile or an unadjusted estimate.
    pub fn includes_estimates(self) -> bool {
        self.estimated
    }

    pub fn three_meals(self) -> bool {
        // When every main meal has an explicit time, reject a single
        // sitting split into records with different labels.
        self.slots.iter().all(|seen| *seen)
            && (self.untimed
                || self
                    .earliest
                    .zip(self.latest)
                    .is_some_and(|(first, last)| last.duration_since(first).as_secs() >= 4 * 3600))
    }
}

impl DaySummary {
    pub fn record(&mut self, meal: &Meal) {
        self.total += meal.total();
        self.meals += 1;
        self.coverage.record(meal.slot, meal.occurrence);
        self.coverage.estimated |= meal.foods.iter().any(|food| {
            use crate::nutrition::FoodSource;
            matches!(
                food.source,
                FoodSource::Estimate | FoodSource::ExtensionEstimate
            ) || food.estimated_grams == Some(food.grams)
        });
    }
}

/// The meals of `day`, ordered by local occurrence, then capture.
pub fn meals_of(
    meals: &[Meal],
    day: Day,
    local_time: impl Fn(i64) -> jiff::civil::Time,
) -> Vec<Meal> {
    let mut of_day: Vec<Meal> = meals.iter().filter(|m| m.day == day).cloned().collect();
    of_day.sort_by_key(|meal| {
        (
            meal.occurrence.time(|| local_time(meal.logged_at_ms)),
            meal.logged_at_ms,
        )
    });
    of_day
}

/// What `day`'s meals add up to.
pub fn summarize<'a>(meals: impl IntoIterator<Item = &'a Meal>, day: Day) -> DaySummary {
    let mut summary = DaySummary::default();
    for meal in meals.into_iter().filter(|meal| meal.day == day) {
        summary.record(meal);
    }
    summary
}

/// One meal's stored form: a database row's body.
pub fn encode_meal(meal: &Meal) -> String {
    serde_json::to_string(meal).unwrap_or_default()
}

/// The meal in a row's `raw` body, if it can be read and is valid (logged
/// otherwise).
pub fn decode_meal(raw: &str) -> Option<Meal> {
    checked(serde_json::from_str::<Meal>(raw))
}

fn checked(read: serde_json::Result<Meal>) -> Option<Meal> {
    match read {
        Ok(meal) if meal.is_valid() => Some(meal),
        Ok(meal) => {
            log::warn!("meals: dropped invalid meal {}", meal.id);
            None
        }
        Err(error) => {
            log::warn!("meals: dropped unreadable meal: {error}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nutrition::FoodSource;

    #[test]
    fn coverage_distinguishes_meal_slots_and_explicit_times_from_backfill() {
        use MealSlot::*;
        let mut meals = [Breakfast, Lunch, Lunch, Snack].map(|slot| {
            let mut m = meal("a", "2026-12-01", 0, 100.);
            m.slot = slot;
            m
        });
        let summary = |rows: &[Meal]| summarize(rows, day("2026-12-01"));
        assert!(!summary(&meals).coverage.three_meals());
        meals[2].slot = Dinner;
        assert!(summary(&meals).coverage.three_meals());
        assert_eq!(summary(&meals).total.kcal, 400.);
        for (m, hour) in meals.iter_mut().zip([10, 11, 12, 20]) {
            m.occurrence = Occurrence::At(jiff::civil::time(hour, 0, 0, 0));
        }
        assert!(!summary(&meals).coverage.three_meals());
        meals[2].occurrence = Occurrence::At(jiff::civil::time(14, 0, 0, 0));
        assert!(summary(&meals).coverage.three_meals());
        meals[0].day = meals[0].day.plus_days(-1);
        assert!(!summary(&meals).coverage.three_meals());
    }

    fn day(text: &str) -> Day {
        text.parse().unwrap()
    }

    fn meal(id: &str, on: &str, at: i64, kcal: f64) -> Meal {
        Meal {
            id: id.into(),
            day: day(on),
            occurrence: Default::default(),
            logged_at_ms: at,
            slot: MealSlot::Lunch,
            title: None,
            foods: vec![Food {
                id: 1,
                name: "Soup".into(),
                grams: 100.0,
                per_100g: Nutrients::new(kcal, 1.0, 1.0, 1.0),
                source: FoodSource::Estimate,
                confidence: None,
                estimated_grams: None,
            }],
            model: None,
            prompt_version: None,
            extension_origin: None,
        }
    }

    #[test]
    fn slots_follow_the_clock() {
        assert_eq!(MealSlot::at(7, 30), MealSlot::Breakfast);
        assert_eq!(MealSlot::at(10, 29), MealSlot::Breakfast);
        assert_eq!(MealSlot::at(12, 0), MealSlot::Lunch);
        assert_eq!(MealSlot::at(15, 30), MealSlot::Snack);
        assert_eq!(MealSlot::at(19, 0), MealSlot::Dinner);
        assert_eq!(MealSlot::at(23, 0), MealSlot::Snack);
        assert_eq!(MealSlot::at(2, 0), MealSlot::Snack);
    }

    #[test]
    fn days_step_and_compare() {
        let d = day("2026-11-12");
        assert_eq!(d.plus_days(-1), day("2026-11-11"));
        assert_eq!(d.plus_days(20), day("2026-12-02"));
        assert_eq!(d.days_since(day("2026-11-10")), 2);
        assert_eq!(d.to_string(), "2026-11-12");
    }

    #[test]
    fn a_day_sums_only_its_meals_in_order() {
        let meals = vec![
            meal("b", "2026-11-12", 20, 300.0),
            meal("a", "2026-11-12", 10, 200.0),
            meal("c", "2026-11-11", 5, 900.0),
        ];
        let summary = summarize(&meals, day("2026-11-12"));
        assert_eq!(summary.meals, 2);
        assert_eq!(summary.total.kcal, 500.0);
        let ids: Vec<_> = meals_of(&meals, day("2026-11-12"), |_| jiff::civil::Time::MIN)
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, ["a", "b"]);
        assert_eq!(summarize(&meals, day("2026-11-13")), DaySummary::default());
    }

    #[test]
    fn a_row_body_round_trips_and_refuses_bad_meals() {
        let kept = meal("a", "2026-11-12", 10, 200.0);
        assert_eq!(decode_meal(&encode_meal(&kept)), Some(kept));
        let mut broken = serde_json::to_value(meal("b", "2026-11-12", 11, 200.0)).unwrap();
        broken["foods"][0]["grams"] = serde_json::json!(-5);
        assert_eq!(decode_meal(&broken.to_string()), None);
        assert_eq!(decode_meal("not json"), None);
    }
}
