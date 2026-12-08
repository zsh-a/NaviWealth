//! Typed, read-only local health data. A day with no recorded measurement
//! is absent; neither the wire nor the host fabricates zero observations.
use crate::{
    EventValue, Manifest, Permission, RecordKind, Scope, SharedInput,
    io::{civil as day, recent_range},
    is_owner_kind_id, valid_extension_id,
};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HealthSeriesKind {
    Nutrition,
    Weight,
    Body,
    Garmin,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HealthRecordKind {
    Meal,
    Body,
    Garmin,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthSpec {
    pub days: u16,
    pub series: Vec<HealthSeriesKind>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthRecordSpec {
    pub days: u16,
    pub kinds: Vec<HealthRecordKind>,
}
impl HealthSpec {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=366).contains(&self.days)
            || self.series.is_empty()
            || self.series.len() > 4
            || self
                .series
                .iter()
                .enumerate()
                .any(|(i, kind)| self.series[..i].contains(kind))
        {
            return Err("health series require 1–366 inclusive days and unique series".into());
        }
        Ok(())
    }
}
impl HealthRecordSpec {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=366).contains(&self.days)
            || self.kinds.is_empty()
            || self.kinds.len() > 3
            || self
                .kinds
                .iter()
                .enumerate()
                .any(|(i, kind)| self.kinds[..i].contains(kind))
        {
            return Err("health records require 1–366 inclusive days and unique kinds".into());
        }
        Ok(())
    }
}
fn finite(v: f64, min: f64, max: f64) -> bool {
    v.is_finite() && (min..=max).contains(&v)
}
pub(crate) fn weight(kg: f64) -> bool {
    finite(kg, 20.0, 400.0)
}
fn id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 180 && !value.chars().any(char::is_control)
}
fn label(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control)
}
fn timestamp(value: i64) -> bool {
    (0..=9_007_199_254_740_991).contains(&value) && jiff::Timestamp::from_millisecond(value).is_ok()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NutritionDay {
    pub day: String,
    pub meals: usize,
    pub kcal: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeightDay {
    pub day: String,
    pub kg: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyDay {
    pub day: String,
    pub body_fat_percent: f64,
    pub muscle_percent: f64,
    pub water_percent: f64,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GarminDayInput {
    pub day: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sleep_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sleep_score: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resting_hr: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hrv_ms: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hrv_status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_battery_high: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stress_avg: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burned_kcal: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_burned_kcal: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resting_burned_kcal: Option<u32>,
}
/// Coverage refers to completed native fetches, not merely presence of a saved day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GarminStatus {
    pub connected: bool,
    #[serde(deserialize_with = "crate::io::required_nullable")]
    pub last_sync_day: Option<String>,
    pub state: crate::ReviewGarminSync,
    pub covered: bool,
}

#[cfg(test)]
impl GarminStatus {
    pub(crate) fn check(&self, today: &str) -> Result<(), String> {
        let today = day(today).ok_or("invalid Garmin status reference day")?;
        if self
            .last_sync_day
            .as_ref()
            .is_some_and(|last| day(last).is_none_or(|last| last > today))
        {
            return Err("invalid Garmin last sync day".into());
        }
        self.state.check()
    }
}

impl GarminDayInput {
    pub fn measured(&self) -> bool {
        self.sleep_seconds.is_some()
            || self.sleep_score.is_some()
            || self.resting_hr.is_some()
            || self.hrv_ms.is_some()
            || self.hrv_status.is_some()
            || self.body_battery_high.is_some()
            || self.steps.is_some()
            || self.stress_avg.is_some()
            || self.burned_kcal.is_some()
            || self.active_burned_kcal.is_some()
            || self.resting_burned_kcal.is_some()
    }
    /// Valid exposed fields may be empty for a known day whose readings were invalid.
    pub(crate) fn valid_fields(&self) -> bool {
        let mut clean = self.clone();
        clean.sanitize();
        day(&self.day).is_some() && *self == clean
    }
    /// Removes out-of-bound metrics while preserving the record day and valid fields.
    pub fn sanitize(&mut self) {
        self.sleep_seconds = self.sleep_seconds.filter(|n| (1..=86_400).contains(n));
        self.sleep_score = self.sleep_score.filter(|n| *n <= 100);
        self.resting_hr = self.resting_hr.filter(|n| (1..=300).contains(n));
        self.hrv_ms = self.hrv_ms.filter(|n| *n <= 2_000);
        self.hrv_status = self.hrv_status.take().filter(|value| label(value, 80));
        self.body_battery_high = self.body_battery_high.filter(|n| *n <= 100);
        self.steps = self.steps.filter(|n| *n <= 1_000_000);
        self.stress_avg = self.stress_avg.filter(|n| *n <= 100);
        self.burned_kcal = self.burned_kcal.filter(|n| *n <= 100_000);
        self.active_burned_kcal = self.active_burned_kcal.filter(|n| *n <= 100_000);
        self.resting_burned_kcal = self.resting_burned_kcal.filter(|n| *n <= 100_000);
    }
}
trait DayRow {
    fn day(&self) -> &str;
    fn valid(&self) -> bool;
}
impl DayRow for NutritionDay {
    fn day(&self) -> &str {
        &self.day
    }
    fn valid(&self) -> bool {
        day(&self.day).is_some()
            && (1..=10_000).contains(&self.meals)
            && [self.kcal, self.protein_g, self.carbs_g, self.fat_g]
                .into_iter()
                .all(|n| finite(n, 0.0, 1_000_000_000.0))
    }
}
impl DayRow for WeightDay {
    fn day(&self) -> &str {
        &self.day
    }
    fn valid(&self) -> bool {
        day(&self.day).is_some() && weight(self.kg)
    }
}
impl DayRow for BodyDay {
    fn day(&self) -> &str {
        &self.day
    }
    fn valid(&self) -> bool {
        day(&self.day).is_some()
            && finite(self.body_fat_percent, 3.0, 60.0)
            && finite(self.muscle_percent, 20.0, 95.0)
            && finite(self.water_percent, 25.0, 80.0)
    }
}
impl DayRow for GarminDayInput {
    fn day(&self) -> &str {
        &self.day
    }
    fn valid(&self) -> bool {
        self.measured() && self.valid_fields()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nutrition: Option<Vec<NutritionDay>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<Vec<WeightDay>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Vec<BodyDay>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garmin: Option<Vec<GarminDayInput>>,
}
fn rows_valid<T: DayRow>(rows: &Option<Vec<T>>) -> bool {
    rows.as_ref().is_none_or(|rows| {
        let mut days = HashSet::new();
        rows.len() <= 366 && rows.iter().all(|r| r.valid() && days.insert(r.day()))
    })
}
fn keep_rows<T: DayRow>(rows: &mut Option<Vec<T>>, allowed: bool, range: Option<(Date, Date)>) {
    if !allowed {
        *rows = None;
        return;
    }
    if let Some(rows) = rows {
        rows.retain(|row| row.valid() && in_range(row.day(), range));
        rows.sort_by(|a, b| a.day().cmp(b.day()));
        // Conflicting duplicate daily entries cannot invent a selected value.
        let mut seen = HashSet::new();
        let duplicates = rows
            .iter()
            .filter(|row| !seen.insert(row.day().to_owned()))
            .map(|row| row.day().to_owned())
            .collect::<HashSet<_>>();
        rows.retain(|row| !duplicates.contains(row.day()));
    }
}
impl HealthInput {
    pub fn includes(&self, kind: HealthSeriesKind) -> bool {
        match kind {
            HealthSeriesKind::Nutrition => self.nutrition.is_some(),
            HealthSeriesKind::Weight => self.weight.is_some(),
            HealthSeriesKind::Body => self.body.is_some(),
            HealthSeriesKind::Garmin => self.garmin.is_some(),
        }
    }
    pub fn check_sample(&self, spec: &HealthSpec) -> Result<(), String> {
        if [
            HealthSeriesKind::Nutrition,
            HealthSeriesKind::Weight,
            HealthSeriesKind::Body,
            HealthSeriesKind::Garmin,
        ]
        .into_iter()
        .any(|kind| self.includes(kind) && !spec.series.contains(&kind))
            || !rows_valid(&self.nutrition)
            || !rows_valid(&self.weight)
            || !rows_valid(&self.body)
            || !rows_valid(&self.garmin)
        {
            return Err("invalid or undeclared health sample series".into());
        }
        Ok(())
    }
    /// Keeps only declared series and valid observations in the inclusive
    /// authorized date range. A missing range retains no observations.
    pub fn filter(mut self, spec: &HealthSpec, range: Option<(Date, Date)>) -> Option<Self> {
        if let Some(rows) = &mut self.garmin {
            for row in rows {
                row.sanitize();
            }
        }
        keep_rows(
            &mut self.nutrition,
            spec.series.contains(&HealthSeriesKind::Nutrition),
            range,
        );
        keep_rows(
            &mut self.weight,
            spec.series.contains(&HealthSeriesKind::Weight),
            range,
        );
        keep_rows(
            &mut self.body,
            spec.series.contains(&HealthSeriesKind::Body),
            range,
        );
        keep_rows(
            &mut self.garmin,
            spec.series.contains(&HealthSeriesKind::Garmin),
            range,
        );
        spec.series
            .iter()
            .any(|kind| self.includes(*kind))
            .then_some(self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MealFoodInput {
    pub name: String,
    pub grams: f64,
    pub kcal: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
}
impl MealFoodInput {
    fn valid(&self) -> bool {
        let grams = self.grams;
        let slack = 1e-6;
        label(&self.name, 80)
            && finite(grams, f64::MIN_POSITIVE, 5000.0)
            && finite(self.kcal, 0.0, grams * 9.0 + slack)
            && [self.protein_g, self.carbs_g, self.fat_g]
                .into_iter()
                .all(|n| finite(n, 0.0, grams + slack))
            && self.protein_g + self.carbs_g + self.fat_g <= grams * 1.05 + slack
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", deny_unknown_fields)]
pub enum RecordInput {
    Meal {
        id: String,
        day: String,
        logged_at_ms: i64,
        slot: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        foods: Vec<MealFoodInput>,
    },
    Body {
        day: String,
        kg: f64,
        logged_at_ms: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        composition: Option<BodyDay>,
    },
    Garmin {
        summary: GarminDayInput,
    },
    Event {
        id: String,
        owner: String,
        day: String,
        at_ms: i64,
        kind: RecordKind,
        value: EventValue,
    },
}
impl RecordInput {
    pub fn day(&self) -> &str {
        match self {
            Self::Meal { day, .. } | Self::Body { day, .. } | Self::Event { day, .. } => day,
            Self::Garmin { summary } => &summary.day,
        }
    }
    pub fn health_kind(&self) -> Option<HealthRecordKind> {
        match self {
            Self::Meal { .. } => Some(HealthRecordKind::Meal),
            Self::Body { .. } => Some(HealthRecordKind::Body),
            Self::Garmin { .. } => Some(HealthRecordKind::Garmin),
            Self::Event { .. } => None,
        }
    }
    pub fn check(&self) -> Result<(), String> {
        let valid = day(self.day()).is_some()
            && match self {
                Self::Meal {
                    id: record_id,
                    logged_at_ms,
                    slot,
                    title,
                    foods,
                    ..
                } => {
                    id(record_id)
                        && timestamp(*logged_at_ms)
                        && matches!(slot.as_str(), "breakfast" | "lunch" | "dinner" | "snack")
                        && title.as_ref().is_none_or(|title| label(title, 160))
                        && !foods.is_empty()
                        && foods.len() <= 30
                        && foods.iter().all(MealFoodInput::valid)
                }
                Self::Body {
                    day,
                    kg,
                    logged_at_ms,
                    composition,
                } => {
                    weight(*kg)
                        && timestamp(*logged_at_ms)
                        && composition
                            .as_ref()
                            .is_none_or(|body| body.day == *day && body.valid())
                }
                Self::Garmin { summary } => summary.valid(),
                Self::Event {
                    id,
                    owner,
                    at_ms,
                    kind,
                    value,
                    ..
                } => {
                    id.len() == 32
                        && id
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                        && valid_extension_id(owner)
                        && timestamp(*at_ms)
                        && kind.check().is_ok()
                        && kind.value.accepts(*value)
                }
            };
        if valid {
            Ok(())
        } else {
            Err("invalid selected health or event record".into())
        }
    }
    pub fn allowed(
        &self,
        manifest: &Manifest,
        scope: &Scope,
        today: &str,
        granted: &[Permission],
        shared_grants: Option<&[String]>,
        shared: &[SharedInput],
    ) -> bool {
        if self.check().is_err() {
            return false;
        }
        match (self, scope) {
            (Self::Meal { id, day, .. }, Scope::Meal { id: selected }) if id == selected => {
                health_record_allowed(manifest, HealthRecordKind::Meal, day, today, granted)
            }
            (Self::Body { day, .. }, Scope::Body { day: selected }) if day == selected => {
                health_record_allowed(manifest, HealthRecordKind::Body, day, today, granted)
            }
            (Self::Garmin { summary }, Scope::Garmin { day: selected })
                if summary.day == *selected =>
            {
                health_record_allowed(
                    manifest,
                    HealthRecordKind::Garmin,
                    &summary.day,
                    today,
                    granted,
                )
            }
            (
                Self::Event {
                    id,
                    owner,
                    day,
                    kind,
                    ..
                },
                Scope::Event {
                    owner: expected,
                    id: selected,
                },
            ) if id == selected && owner == expected => {
                if owner == &manifest.id {
                    manifest.inputs.events_days.is_some_and(|days| {
                        in_range(
                            day,
                            recent_range(today, &Scope::Today, days.saturating_add(1)),
                        )
                    }) && (manifest
                        .record_kinds
                        .iter()
                        .any(|declared| declared.id == kind.id && declared.value == kind.value)
                        || (manifest.owner_defined_kinds && is_owner_kind_id(&kind.id)))
                } else {
                    manifest.dependencies.iter().any(|dep| {
                        dep.provider == *owner
                            && dep.record_kinds.contains(&kind.id)
                            && dep.events_days.is_some_and(|days| {
                                in_range(day, recent_range(today, &Scope::Today, days))
                            })
                    }) && shared_grants.is_none_or(|grants| grants.contains(owner))
                        && shared.iter().any(|provider| {
                            provider.provider == *owner
                                && provider.records.iter().any(|record| {
                                    record.kind.id == kind.id && record.kind.value == kind.value
                                })
                        })
                }
            }
            _ => false,
        }
    }
}
fn health_record_allowed(
    manifest: &Manifest,
    kind: HealthRecordKind,
    day: &str,
    today: &str,
    granted: &[Permission],
) -> bool {
    granted.contains(&Permission::ReadHealthRecords)
        && manifest
            .permissions
            .contains(&Permission::ReadHealthRecords)
        && manifest.inputs.health_records.as_ref().is_some_and(|spec| {
            spec.kinds.contains(&kind)
                && in_range(day, recent_range(today, &Scope::Today, spec.days))
        })
}
fn in_range(value: &str, range: Option<(Date, Date)>) -> bool {
    range.is_some_and(|(from, to)| day(value).is_some_and(|date| date >= from && date <= to))
}
