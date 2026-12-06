//! Advanced body Review projection and live target admission. The query
//! only reads an immutable snapshot, never starts a Garmin request.
use super::{HealthSnapshot, Periods, ReviewSnapshot, count, span};
use crate::{
    data::{body_metrics, clock, garmin, settings, weights},
    domain::{meal::Day, recognition::Lang},
    i18n::s,
};
use navi_extensions::{
    Manifest, ReviewBodyDetail, ReviewBodyTarget, ReviewFatReading, ReviewGarminDetail,
    ReviewGarminFailure, ReviewGarminSync, ReviewRecoveryCounts, ReviewSelection,
    ReviewSyncProgress, ReviewWeightPoint, ReviewWeightReading, ReviewWeightTrend,
};
use navi_health::{
    bodycomp::Algorithm,
    garmin::GarminDay,
    weight::records::{self, Weight},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, PartialEq)]
struct FatObservation {
    day: Day,
    model: String,
    percent: f64,
}

#[derive(Clone, PartialEq)]
pub(super) struct BodySnapshot {
    goal_kg: Option<f64>,
    fat: Vec<FatObservation>,
    sync: garmin::SyncState,
    progress: Option<garmin::Progress>,
}
impl BodySnapshot {
    /// Earliest possible period, plus enough trailing days for either trend.
    /// Only the fields exposed in the advanced projection participate.
    pub(super) fn current(earliest: Day, today: Day) -> Self {
        let fat = body_metrics::window(today, today.days_since(earliest) + 90)
            .into_iter()
            .map(|metric| FatObservation {
                day: metric.day,
                model: metric.metrics.model,
                percent: metric.metrics.body_fat_percent,
            })
            .collect();
        Self {
            goal_kg: settings::goal_kg(),
            fat,
            sync: garmin::sync_state(),
            progress: garmin::progress(),
        }
    }

    fn trend(&self, weights: &[Weight], last: Day, days: u8, lang: Lang) -> ReviewWeightTrend {
        let first = last.plus_days(1 - i32::from(days));
        let history = records::window(weights, last, i32::from(days) + 6);
        let raw_at = |day: Day| {
            history
                .binary_search_by_key(&day, |weight| weight.day)
                .ok()
                .map(|index| history[index].kg)
        };
        let points: Vec<_> = (0..i32::from(days))
            .map(|offset| {
                let day = first.plus_days(offset);
                ReviewWeightPoint {
                    day: day.to_string(),
                    kg: raw_at(day),
                    trend_kg: records::trend_weight(&history, day),
                }
            })
            .collect();
        let latest_trend = points.iter().rev().find_map(|point| point.trend_kg);
        let latest = records::latest_until(weights, last)
            .filter(|weight| weight.day >= last.plus_days(-89))
            .map(|weight| ReviewWeightReading {
                day: weight.day.to_string(),
                kg: weight.kg,
            });
        ReviewWeightTrend {
            from: first.to_string(),
            to: last.to_string(),
            latest,
            goal_kg: self.goal_kg,
            change_kg: records::trend_change(&history, first, last),
            goal_delta_kg: latest_trend
                .zip(self.goal_kg)
                .map(|(trend, goal)| trend - goal),
            points,
            fat: self.fat_readings(first, last, lang),
        }
    }

    fn fat_readings(&self, first: Day, last: Day, lang: Lang) -> Vec<ReviewFatReading> {
        // The family tag is distinct from an unknown exact model string.
        // Assign IDs on the full 90-day range so 30/90 toggles cannot merge
        // independent algorithms or change the identity of a shared point.
        let key = |observation: &FatObservation| match Algorithm::from_model_id(&observation.model)
        {
            Some(algorithm) => (0, algorithm.id().to_owned()),
            None => (1, observation.model.clone()),
        };
        let history: Vec<_> = self
            .fat
            .iter()
            .filter(|observation| (last.plus_days(-89)..=last).contains(&observation.day))
            .collect();
        let keys: BTreeSet<_> = history.iter().map(|observation| key(observation)).collect();
        let ids: BTreeMap<_, _> = keys
            .into_iter()
            .enumerate()
            .map(|(id, key)| (key, id as u8))
            .collect();
        history
            .into_iter()
            .filter(|observation| observation.day >= first)
            .map(|observation| {
                let label = Algorithm::from_model_id(&observation.model)
                    .map(crate::scale::algorithm_name)
                    .map(str::to_owned)
                    .unwrap_or_else(|| unknown_model_label(&observation.model, lang));
                ReviewFatReading {
                    day: observation.day.to_string(),
                    algorithm: ids[&key(observation)],
                    label,
                    percent: observation.percent,
                }
            })
            .collect()
    }

    fn garmin_state(&self) -> ReviewGarminSync {
        use garmin::{Failure, SyncState};
        match self.sync {
            SyncState::Idle => ReviewGarminSync::Idle,
            SyncState::Syncing => ReviewGarminSync::Syncing {
                progress: self.progress.map(|progress| ReviewSyncProgress {
                    completed: count(progress.completed),
                    total: count(progress.total),
                }),
            },
            SyncState::Failed(failure) => ReviewGarminSync::Failed {
                reason: match failure {
                    Failure::KeyRejected => ReviewGarminFailure::KeyRejected,
                    Failure::RateLimited => ReviewGarminFailure::RateLimited,
                    Failure::Network => ReviewGarminFailure::Network,
                    Failure::Unreadable => ReviewGarminFailure::Unreadable,
                },
            },
        }
    }
}

fn unknown_model_label(model: &str, lang: Lang) -> String {
    let prefix = crate::i18n::strings(lang).scale_estimate;
    let model: String = model.chars().filter(|c| !c.is_control()).take(40).collect();
    let trimmed = model.trim();
    if trimmed.is_empty() {
        prefix.to_owned()
    } else {
        format!("{prefix} · {trimmed}")
    }
}

fn recovery_counts(data: &[(Day, GarminDay)], (from, to): (Day, Day)) -> ReviewRecoveryCounts {
    let records: Vec<_> = data
        .iter()
        .filter(|(day, _)| (from..=to).contains(day))
        .map(|(_, reading)| reading)
        .collect();
    ReviewRecoveryCounts {
        sleep_seconds: count(
            records
                .iter()
                .filter(|reading| reading.sleep_seconds.is_some())
                .count(),
        ),
        sleep_score: count(
            records
                .iter()
                .filter(|reading| reading.sleep_score.is_some())
                .count(),
        ),
        resting_hr: count(
            records
                .iter()
                .filter(|reading| reading.resting_hr.is_some())
                .count(),
        ),
        hrv_ms: count(
            records
                .iter()
                .filter(|reading| reading.hrv_ms.is_some())
                .count(),
        ),
        body_battery_high: count(
            records
                .iter()
                .filter(|reading| reading.body_battery_high.is_some())
                .count(),
        ),
        steps: count(
            records
                .iter()
                .filter(|reading| reading.steps.is_some())
                .count(),
        ),
        stress_avg: count(
            records
                .iter()
                .filter(|reading| reading.stress_avg.is_some())
                .count(),
        ),
        burned_kcal: count(
            records
                .iter()
                .filter(|reading| reading.total_burned_kcal().is_some())
                .count(),
        ),
    }
}

impl HealthSnapshot {
    fn advanced_garmin(
        &self,
        body: &BodySnapshot,
        periods: &Periods,
        today: Day,
    ) -> ReviewGarminDetail {
        ReviewGarminDetail {
            previous_covered: self.coverage.covers(
                periods.previous_full.0,
                periods.previous_full.1,
                today,
            ),
            sync_supported: garmin::review_sync_supported(
                periods.previous_full.0,
                periods.current.1,
                today,
            ),
            state: body.garmin_state(),
            current_counts: recovery_counts(&self.garmin, periods.current),
            previous_counts: recovery_counts(&self.garmin, periods.previous_full),
        }
    }
}

impl ReviewSnapshot {
    pub(in crate::data::extensions::effects) fn body_detail(
        &self,
        selection: ReviewSelection,
        days: u8,
    ) -> Result<ReviewBodyDetail, String> {
        if !matches!(days, 30 | 90) {
            return Err("review weight range must be 30 or 90 days".into());
        }
        let health = self.health.as_ref().ok_or("review health not available")?;
        let body = health
            .body
            .as_ref()
            .ok_or("review health details are not declared")?;
        let periods = Periods::new(selection, self.today, self.week_start);
        Ok(ReviewBodyDetail {
            selection,
            days,
            current: span(periods.current.0, periods.current.1),
            previous: span(periods.previous.0, periods.previous.1),
            previous_full: span(periods.previous_full.0, periods.previous_full.1),
            health: health.summary(&periods.days, &periods.previous_days, self.today),
            trend: body.trend(&health.weights, periods.current.1, days, self.lang),
            garmin: health.advanced_garmin(body, &periods, self.today),
        })
    }
}

/// The manual native request must cover the current period and the full
/// preceding period, never just the finance-comparable elapsed days.
pub(in crate::data::extensions::effects) fn selected_sync_span(
    selection: ReviewSelection,
) -> (Day, Day) {
    let periods = Periods::new(selection, clock::today(), s().week_start());
    (periods.previous_full.0, periods.current.1)
}

pub(in crate::data::extensions::effects) fn body_target(
    manifest: &Manifest,
    selection: ReviewSelection,
    target: &ReviewBodyTarget,
) -> Result<(), String> {
    let spec = manifest
        .inputs
        .review
        .as_ref()
        .ok_or("review health details are not declared")?;
    spec.check_selection(&selection)?;
    spec.check_health_details()?;
    match target {
        ReviewBodyTarget::SyncGarmin => {
            let (from, to) = selected_sync_span(selection);
            if !garmin::connected()
                || garmin::sync_state() == garmin::SyncState::Syncing
                || !garmin::review_sync_supported(from, to, clock::today())
            {
                return Err("review Garmin sync is no longer available".into());
            }
        }
        ReviewBodyTarget::WeightDay { day } => {
            let parsed = day.parse::<Day>().map_err(|_| "invalid weight day")?;
            let (_, last) = selected_sync_span(selection);
            if parsed.to_string() != *day
                || !(last.plus_days(-89)..=last).contains(&parsed)
                || weights::on(parsed).is_none()
            {
                return Err("review weight record is no longer available".into());
            }
        }
        ReviewBodyTarget::GarminSettings
        | ReviewBodyTarget::CalorieGoal
        | ReviewBodyTarget::BodyProfile => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_extensions::{ReviewCurrency, ReviewPeriod};
    use navi_health::{garmin::DateSpan, review::WeekStart};

    fn day(text: &str) -> Day {
        text.parse().unwrap()
    }
    fn manifest(advanced: bool) -> Manifest {
        let manifest = format!(
            r#"{{"id":"body-review","name":"Body review","version":"1","api":"2","slots":["extension-page"],"permissions":["read-review"],"inputs":{{"review":{{"max_back":120,"sections":["health"],"health_details":{advanced}}}}}}}"#,
        );
        Manifest::parse(&manifest).unwrap()
    }
    fn selection() -> ReviewSelection {
        ReviewSelection {
            period: ReviewPeriod::Month,
            back: 0,
            currency: ReviewCurrency::Cny,
        }
    }
    fn weight(day: Day, kg: f64) -> Weight {
        Weight {
            day,
            kg,
            logged_at_ms: 1,
        }
    }

    #[test]
    fn body_detail_uses_native_trend_history_and_keeps_algorithm_groups_stable() {
        let today = day("2026-12-03");
        let first = today.plus_days(-29);
        let weights = (-4..=29)
            .filter(|n| n % 2 == 0 || *n == 29)
            .map(|n| weight(first.plus_days(n), 80.0 - f64::from(n) * 0.1))
            .collect();
        let fat = [
            (-80, "old-model", 21.0),
            (-70, "segal_3a_male_lt20", 25.0),
            (-20, "segal_3b_male_ge20", 24.5),
            (-10, "wu2015_foot_to_foot_ffm", 25.2),
            (-9, "segal", 26.0), // unknown exact model is not a canonical Segal reading
            (-5, "segal_3d_female_ge30", 24.0),
            (-2, "legacy\nmodel", 24.8),
            (-1, "legacy model", 24.7),
        ]
        .into_iter()
        .map(|(offset, model, percent)| FatObservation {
            day: today.plus_days(offset),
            model: model.into(),
            percent,
        })
        .collect::<Vec<_>>();
        let mut snapshot = ReviewSnapshot {
            today,
            week_start: WeekStart::Monday,
            lang: Lang::En,
            finance: None,
            reading: None,
            finance_details: false,
            events: None,
            notes: None,
            health: Some(HealthSnapshot {
                meals: Vec::new(),
                weights,
                garmin: vec![
                    (
                        day("2026-11-20"),
                        GarminDay {
                            sleep_seconds: Some(27_000),
                            steps: Some(5000),
                            resting_hr: Some(59),
                            ..Default::default()
                        },
                    ),
                    (
                        day("2026-12-01"),
                        GarminDay {
                            sleep_seconds: Some(28_800),
                            sleep_score: Some(80),
                            hrv_ms: Some(40),
                            active_burned_kcal: Some(200),
                            ..Default::default()
                        },
                    ),
                    (
                        day("2026-12-02"),
                        GarminDay {
                            sleep_seconds: Some(25_200),
                            resting_hr: Some(60),
                            steps: Some(6000),
                            body_battery_high: Some(75),
                            stress_avg: Some(20),
                            active_burned_kcal: Some(200),
                            resting_burned_kcal: Some(1800),
                            ..Default::default()
                        },
                    ),
                    (
                        day("2026-12-03"),
                        GarminDay {
                            burned_kcal: Some(2100),
                            ..Default::default()
                        },
                    ),
                ],
                connected: true,
                coverage: garmin::ReviewCoverage::new(
                    vec![DateSpan::new(day("2026-11-01"), day("2026-11-30")).unwrap()],
                    true,
                ),
                goal: Some(1800.0),
                body: Some(BodySnapshot {
                    goal_kg: Some(75.0),
                    fat,
                    sync: garmin::SyncState::Syncing,
                    progress: Some(garmin::Progress {
                        completed: 1,
                        total: 2,
                    }),
                }),
            }),
        };
        let spec = manifest(true);
        let d30 = snapshot.body_detail(selection(), 30).unwrap();
        let d90 = snapshot.body_detail(selection(), 90).unwrap();
        for detail in [&d30, &d90] {
            detail.check(&spec, "2026-12-03").unwrap();
        }
        assert_eq!(d30.health, snapshot.summary(selection()).health.unwrap());
        assert_eq!(d30.health, d90.health);
        assert_eq!(d30.trend.points.len(), 30);
        assert_eq!(d90.trend.points.len(), 90);
        assert!(
            d30.trend.points[0].trend_kg.is_some(),
            "the first trend uses earlier six-day history"
        );
        let history = &snapshot.health.as_ref().unwrap().weights;
        assert_eq!(
            d30.trend.change_kg,
            records::trend_change(history, first, today)
        );
        assert_eq!(
            d30.trend.goal_delta_kg,
            records::trend_weight(history, today).map(|trend| trend - 75.0)
        );
        assert_eq!(d30.trend.latest, d90.trend.latest);
        assert_eq!(d30.trend.latest.as_ref().unwrap().day, today.to_string());
        let shared: Vec<_> = d90
            .trend
            .fat
            .iter()
            .filter(|reading| reading.day >= first.to_string())
            .cloned()
            .collect();
        assert_eq!(d30.trend.fat, shared);
        assert_eq!(d30.trend.fat[0].algorithm, d30.trend.fat[3].algorithm);
        assert_ne!(d30.trend.fat[0].algorithm, d30.trend.fat[1].algorithm);
        assert_ne!(d30.trend.fat[0].algorithm, d30.trend.fat[2].algorithm);
        assert_ne!(d30.trend.fat[4].algorithm, d30.trend.fat[5].algorithm);
        assert!(
            d30.trend
                .fat
                .iter()
                .all(|reading| !reading.label.contains('\n'))
        );
        assert!(
            d30.health.garmin_connected
                && d30.health.garmin_covered
                && d30.garmin.previous_covered
                && d30.garmin.sync_supported
        );
        assert_eq!(
            d30.garmin.state,
            ReviewGarminSync::Syncing {
                progress: Some(ReviewSyncProgress {
                    completed: 1,
                    total: 2
                })
            }
        );
        assert_eq!(d30.garmin.current_counts.burned_kcal, 2);
        assert_eq!(d30.garmin.current_counts.sleep_seconds, 2);
        assert_eq!(d30.garmin.current_counts.hrv_ms, 1);
        assert_eq!(d30.garmin.current_counts.steps, 1);
        assert_eq!(d30.garmin.previous_counts.steps, 1);
        assert_eq!(d30.health.current.recovery.burned_kcal, Some(2050.0));
        assert_eq!(d30.health.previous.recovery.steps, Some(5000.0));
        assert_eq!(d30.previous.to, "2026-11-03");
        assert_eq!(d30.previous_full.to, "2026-11-30");

        // The readout uses the trailing 90 days even if the 30-day curve is
        // empty, and the goal does not invent a trend.
        let health = snapshot.health.as_mut().unwrap();
        health.weights = vec![weight(today.plus_days(-60), 83.0)];
        health.body.as_mut().unwrap().sync =
            garmin::SyncState::Failed(garmin::Failure::RateLimited);
        let sparse = snapshot.body_detail(selection(), 30).unwrap();
        sparse.check(&spec, "2026-12-03").unwrap();
        assert_eq!(sparse.trend.latest.unwrap().kg, 83.0);
        assert!(
            sparse
                .trend
                .points
                .iter()
                .all(|point| point.kg.is_none() && point.trend_kg.is_none())
        );
        assert_eq!(sparse.trend.goal_delta_kg, None);
        assert_eq!(
            sparse.garmin.state,
            ReviewGarminSync::Failed {
                reason: ReviewGarminFailure::RateLimited
            }
        );
    }

    #[test]
    fn exact_sync_window_uses_locale_and_native_horizon_without_clamping() {
        let today = day("2026-12-06");
        let selection = ReviewSelection {
            period: ReviewPeriod::Week,
            ..selection()
        };
        let sunday = Periods::new(selection, today, WeekStart::Sunday);
        assert_eq!(sunday.current, (today, today));
        assert_eq!(sunday.previous_full, (day("2026-11-29"), day("2026-12-05")));
        let monday = Periods::new(selection, today, WeekStart::Monday);
        assert_eq!(monday.current, (day("2026-11-30"), today));
        assert_eq!(monday.previous_full, (day("2026-11-23"), day("2026-11-29")));
        let from = today.plus_days(-3649);
        assert!(garmin::review_sync_supported(from, today, today));
        assert!(!garmin::review_sync_supported(
            from.plus_days(-1),
            today,
            today
        ));
        assert!(!garmin::review_sync_supported(
            from,
            today.plus_days(1),
            today
        ));
        assert!(!garmin::review_sync_supported(today, from, today));
    }

    #[test]
    fn body_snapshot_and_targets_track_only_declared_advanced_native_data() {
        use nsh_core::prelude::*;
        use nsh_engine::{EngineConfig, Root};
        use nsh_testing::Headless;
        #[component]
        fn Probe() -> impl IntoElement {
            crate::data::db::open().unwrap();
            let ordinary = manifest(false);
            let advanced = manifest(true);
            let today = clock::today();
            let before = super::super::snapshot(&ordinary).unwrap();
            let before_advanced = super::super::snapshot(&advanced).unwrap();
            assert!(before.health.as_ref().unwrap().body.is_none());
            assert!(before.body_detail(selection(), 30).is_err());
            settings::save_goal_kg(Some(70.0));
            assert!(before == super::super::snapshot(&ordinary).unwrap());
            assert!(before_advanced != super::super::snapshot(&advanced).unwrap());
            let advanced_goal = super::super::snapshot(&advanced).unwrap();
            assert!(body_metrics::set(
                today,
                navi_health::bodycomp::BodyMetrics {
                    body_fat_percent: 25.0,
                    muscle_percent: 40.0,
                    water_percent: 50.0,
                    resistance_ohm: None,
                    model: "segal_3a_male_lt20".into(),
                }
            ));
            assert!(before == super::super::snapshot(&ordinary).unwrap());
            assert!(advanced_goal != super::super::snapshot(&advanced).unwrap());
            let weight_target = ReviewBodyTarget::WeightDay {
                day: today.to_string(),
            };
            assert!(body_target(&advanced, selection(), &weight_target).is_err());
            assert!(weights::set(today, 72.0));
            assert!(body_target(&advanced, selection(), &weight_target).is_ok());
            assert!(body_target(&ordinary, selection(), &weight_target).is_err());
            let older = today.plus_days(-91);
            assert!(weights::set(older, 73.0));
            assert!(
                body_target(
                    &advanced,
                    selection(),
                    &ReviewBodyTarget::WeightDay {
                        day: older.to_string()
                    }
                )
                .is_err()
            );
            assert!(body_target(&advanced, selection(), &ReviewBodyTarget::SyncGarmin).is_err());
            text("Body advanced freshness and target checked")
        }
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Body advanced freshness and target checked")
            .unwrap();
    }
}
