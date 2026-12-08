//! Narrow health projections over confirmed local observations. The domain's
//! nutrition sums and measured body/Garmin values remain the source of truth.

use navi_extensions::{
    BodyDay, HealthInput, HealthRecordKind, HealthSeriesKind, HealthSpec, Manifest, MealFoodInput,
    NutritionDay, Permission, RecordInput, Scope, WearableDayInput, WeightDay,
};
use navi_health::{bodycomp::BodyMetrics, meal::MealSlot, weight::records::Weight};
use std::{collections::BTreeMap, sync::Arc};

use crate::{
    data::{body_metrics, meals, measurements, wearable, weights},
    domain::meal::{Day, DaySummary},
};

fn bounds(today: Day, days: u16, scope: &Scope) -> Option<(Day, Day)> {
    if days == 0 {
        return None;
    }
    let mut first = today.plus_days(1 - i32::from(days));
    let mut last = today;
    if let Scope::Review { from, to } = scope {
        first = first.max(from.parse().ok()?);
        last = last.min(to.parse().ok()?);
    }
    (first <= last).then_some((first, last))
}

/// This is the same day-specific evidence rule used by the body detail:
/// never estimate composition from a manually entered weight or today's profile.
fn composition(day: Day, legacy: Option<BodyMetrics>) -> Option<BodyDay> {
    let metrics = measurements::evidence_snapshot().composition(day, legacy)?;
    Some(BodyDay {
        day: day.to_string(),
        body_fat_percent: metrics.body_fat_percent,
        muscle_percent: metrics.muscle_percent,
        water_percent: metrics.water_percent,
    })
}

pub(crate) fn garmin_day(
    day: Day,
    measured: navi_health::wearable::WearableDay,
) -> Option<WearableDayInput> {
    let total = measured.total_burned_kcal();
    let mut row = WearableDayInput {
        day: day.to_string(),
        sleep_seconds: measured.sleep_seconds,
        sleep_score: measured.sleep_score,
        resting_hr: measured.resting_hr,
        hrv_ms: measured.hrv_ms,
        hrv_status: measured.hrv_status,
        body_battery_high: measured.body_battery_high,
        steps: measured.steps,
        stress_avg: measured.stress_avg,
        burned_kcal: total,
        active_burned_kcal: measured.active_burned_kcal,
        resting_burned_kcal: measured.resting_burned_kcal,
    };
    row.sanitize();
    row.measured().then_some(row)
}

pub(super) fn series(
    manifest: &Manifest,
    granted: &[Permission],
    scope: &Scope,
    today: Day,
) -> Option<HealthInput> {
    let spec = manifest.inputs.health.as_ref()?;
    if !granted.contains(&Permission::ReadHealthSeries) || !scope.allows_health_series() {
        return None;
    }
    Some(series_in_range(
        spec,
        bounds(today, spec.days, scope),
        wearable::integration_source(manifest),
    ))
}

/// Project only the already authorized interval; callers of the typed query
/// validate the exact range before it reaches this shared projector.
fn series_in_range(
    spec: &HealthSpec,
    range: Option<(Day, Day)>,
    source: Option<&str>,
) -> HealthInput {
    HealthProjection::capture(spec, source).series(spec, range)
}

/// Only requested data sources are captured on the application thread.
/// Query filtering, formatting and joins are pure and worker-safe.
pub(in crate::data) struct HealthProjection {
    nutrition: Arc<BTreeMap<Day, DaySummary>>,
    weights: Arc<Vec<Weight>>,
    metrics: Arc<Vec<body_metrics::Metric>>,
    evidence: measurements::EvidenceSnapshot,
    wearable: wearable::Days,
}
impl HealthProjection {
    pub(in crate::data) fn capture(spec: &HealthSpec, source: Option<&str>) -> Self {
        let body = spec.series.contains(&HealthSeriesKind::Body);
        Self {
            nutrition: if spec.series.contains(&HealthSeriesKind::Nutrition) {
                meals::summaries_snapshot()
            } else {
                Arc::default()
            },
            weights: if body || spec.series.contains(&HealthSeriesKind::Weight) {
                weights::snapshot()
            } else {
                Arc::default()
            },
            metrics: if body {
                body_metrics::snapshot()
            } else {
                Arc::default()
            },
            evidence: if body {
                measurements::evidence_snapshot()
            } else {
                Default::default()
            },
            wearable: if spec.series.contains(&HealthSeriesKind::Garmin) {
                source.map_or_else(wearable::snapshot, wearable::snapshot_for)
            } else {
                Arc::default()
            },
        }
    }

    pub(in crate::data) fn series(
        &self,
        spec: &HealthSpec,
        range: Option<(Day, Day)>,
    ) -> HealthInput {
        let range = range.filter(|(first, last)| first <= last);
        let nutrition = spec.series.contains(&HealthSeriesKind::Nutrition).then(|| {
            range.map_or_else(Vec::new, |(first, last)| {
                self.nutrition
                    .range(first..=last)
                    .map(|(day, summary)| NutritionDay {
                        day: day.to_string(),
                        meals: summary.meals,
                        kcal: summary.total.kcal,
                        protein_g: summary.total.protein,
                        carbs_g: summary.total.carbs,
                        fat_g: summary.total.fat,
                    })
                    .collect()
            })
        });
        let measured = range.map_or(&self.weights[0..0], |(first, last)| {
            let start = self.weights.partition_point(|w| w.day < first);
            let end = self.weights.partition_point(|w| w.day <= last);
            &self.weights[start..end]
        });
        let weight = spec.series.contains(&HealthSeriesKind::Weight).then(|| {
            measured
                .iter()
                .map(|w| WeightDay {
                    day: w.day.to_string(),
                    kg: w.kg,
                })
                .collect()
        });
        let body = spec.series.contains(&HealthSeriesKind::Body).then(|| {
            let Some((first, last)) = range else {
                return Vec::new();
            };
            let start = self.metrics.partition_point(|m| m.day < first);
            let end = self.metrics.partition_point(|m| m.day <= last);
            let mut metrics = self.metrics[start..end].iter().peekable();
            measured
                .iter()
                .filter_map(|weight| {
                    while metrics.peek().is_some_and(|m| m.day < weight.day) {
                        metrics.next();
                    }
                    let metric = metrics.next_if(|m| m.day == weight.day)?;
                    let composition = self
                        .evidence
                        .composition(weight.day, Some(metric.metrics.clone()))?;
                    Some(BodyDay {
                        day: weight.day.to_string(),
                        body_fat_percent: composition.body_fat_percent,
                        muscle_percent: composition.muscle_percent,
                        water_percent: composition.water_percent,
                    })
                })
                .collect()
        });
        let garmin = spec.series.contains(&HealthSeriesKind::Garmin).then(|| {
            range.map_or_else(Vec::new, |(first, last)| {
                self.wearable
                    .range(first..=last)
                    .filter_map(|(&day, row)| garmin_day(day, row.clone()))
                    .collect()
            })
        });
        HealthInput {
            nutrition,
            weight,
            body,
            garmin,
        }
    }
}

pub(super) fn record(
    manifest: &Manifest,
    granted: &[Permission],
    scope: &Scope,
    today: Day,
) -> Option<RecordInput> {
    let spec = manifest.inputs.health_records.as_ref()?;
    if !granted.contains(&Permission::ReadHealthRecords) {
        return None;
    }
    let (first, last) = bounds(today, spec.days, scope)?;
    let allowed = |day: Day| day >= first && day <= last;
    match scope {
        Scope::Meal { id } if spec.kinds.contains(&HealthRecordKind::Meal) => {
            let meal = meals::get(id).filter(|meal| allowed(meal.day))?;
            Some(RecordInput::Meal {
                id: meal.id,
                day: meal.day.to_string(),
                logged_at_ms: meal.logged_at_ms,
                slot: match meal.slot {
                    MealSlot::Breakfast => "breakfast",
                    MealSlot::Lunch => "lunch",
                    MealSlot::Dinner => "dinner",
                    MealSlot::Snack => "snack",
                }
                .into(),
                title: meal.title,
                foods: meal
                    .foods
                    .into_iter()
                    .map(|food| {
                        let amount = food.amount();
                        MealFoodInput {
                            name: food.name,
                            grams: food.grams,
                            kcal: amount.kcal,
                            protein_g: amount.protein,
                            carbs_g: amount.carbs,
                            fat_g: amount.fat,
                        }
                    })
                    .collect(),
            })
        }
        Scope::Body { day } if spec.kinds.contains(&HealthRecordKind::Body) => {
            let day = day.parse().ok().filter(|d| allowed(*d))?;
            let weight = weights::on(day)?;
            let legacy = body_metrics::on(day).map(|m| m.metrics);
            Some(RecordInput::Body {
                day: day.to_string(),
                kg: weight.kg,
                logged_at_ms: weight.logged_at_ms,
                composition: composition(day, legacy),
            })
        }
        Scope::Garmin { day } if spec.kinds.contains(&HealthRecordKind::Garmin) => {
            let day = day.parse().ok().filter(|d| allowed(*d))?;
            Some(RecordInput::Garmin {
                summary: garmin_day(day, wearable::on(day)?)?,
            })
        }
        _ => None,
    }
}
