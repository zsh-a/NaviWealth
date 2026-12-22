//! The fixed local Today projection. Native pages share the same reading,
//! pending-draft labels, spending and exact-date body evidence helpers.
use crate::{
    extension_host::inputs as ext_inputs,
    features::{
        finance::ledger as finance,
        health::{meals, wearable},
        review::{review_context, review_reading, today_projection as today},
        settings::preferences as settings,
    },
    infrastructure::clock,
};
use navi_extensions::{TodayMeal, TodayNutrition, TodaySummary, TodayWearable, WearableDayInput};
use navi_health::meal::{Day, MealSlot};

use std::sync::Arc;

pub(super) struct TodaySnapshot {
    day: Day,
    entries: Arc<Vec<navi_finance::journal::Transaction>>,
    summary: TodaySummary,
    /// Read on the reactive thread; `project` may run elsewhere.
    monthly_budget: Option<i64>,
    reserve: (i128, i128),
}

impl TodaySnapshot {
    pub(super) fn current() -> Self {
        let day = clock::today();
        let first_use = today::first_use();
        let (pending_count, pending_names) = today::pending_summary();
        let account_ready = settings::ready_account().is_some();
        let summary = meals::summary(day);
        let nutrition = (summary.meals > 0).then(|| TodayNutrition {
            meals: u32::try_from(summary.meals).unwrap_or(u32::MAX),
            kcal: summary.total.kcal,
            protein_g: summary.total.protein,
            carbs_g: summary.total.carbs,
            fat_g: summary.total.fat,
        });
        let garmin_summary =
            wearable::on(day)
                .filter(|reading| !reading.is_empty())
                .map(|reading| {
                    // A retained row can contain only native metrics not exposed in this
                    // projection. Keep its date and omit unavailable/invalid readings.
                    let mut summary =
                        ext_inputs::garmin_day(day, reading).unwrap_or_else(|| WearableDayInput {
                            day: day.to_string(),
                            ..Default::default()
                        });
                    summary.sanitize();
                    summary
                });
        let entries = finance::transactions_snapshot();
        let summary = TodaySummary {
            day: day.to_string(),
            first_use,
            pending_count: u32::try_from(pending_count).unwrap_or(u32::MAX),
            pending_names,
            receipt_count:
                u32::try_from(crate::features::import::statement_import::receipt_count())
                    .unwrap_or(u32::MAX),
            receipt_action: None,
            statement_pending: crate::features::import::statement_import::statement_pending(),
            has_favorites: crate::features::health::favorites::any(),
            review_ready: false,
            account_ready,
            ledger_present: !entries.is_empty(),
            spending_count: 0,
            spending: Vec::new(),
            nutrition,
            missing_meal: missing_meal(clock::zoned(clock::now_ms()).time(), |ago, slot| {
                meals::on(day.plus_days(-ago))
                    .iter()
                    .any(|meal| meal.slot == slot)
            }),
            goal_kcal: settings::goal(),
            body: today::today_body(day),
            garmin: TodayWearable {
                connected: wearable::connected(),
                state: wearable::projected_sync_state(wearable::sync_state(), wearable::progress()),
                last_sync_day: wearable::last_sync_ms()
                    .map(clock::day_of)
                    .filter(|last| *last <= day)
                    .map(|last| last.to_string()),
                summary: garmin_summary,
            },
            budget: None,
        };
        Self {
            day,
            entries,
            summary,
            monthly_budget: finance::monthly_budget(),
            reserve: crate::extension_host::storage::publications::budget_reserve(),
        }
    }

    pub(super) async fn prepare_native(&mut self) -> Result<(), String> {
        self.summary.receipt_action = crate::features::import::statement_import::receipt_action(
            self.summary.receipt_count,
            self.summary.statement_pending,
        )
        .await?;
        if !self.summary.first_use && self.summary.account_ready {
            let key = review_context::review_key(self.day);
            self.summary.review_ready = matches!(
                review_reading::projected_status(key, self.summary.account_ready).await?,
                review_reading::Status::Idle
            );
        }
        Ok(())
    }

    pub(super) fn project(mut self) -> TodaySummary {
        (self.summary.spending_count, self.summary.spending) =
            today::today_spending(&self.entries, self.day);
        self.summary.budget =
            today::budget_pace(&self.entries, self.day, self.monthly_budget, self.reserve);
        self.summary
    }
}

/// Only a habit makes an absence worth mentioning: three of the last seven days.
fn missing_meal(
    now: jiff::civil::Time,
    logged: impl Fn(i32, MealSlot) -> bool,
) -> Option<TodayMeal> {
    [
        (21, 30, MealSlot::Dinner, TodayMeal::Dinner),
        (14, 30, MealSlot::Lunch, TodayMeal::Lunch),
        (10, 30, MealSlot::Breakfast, TodayMeal::Breakfast),
    ]
    .into_iter()
    .filter(|(hour, minute, ..)| (now.hour(), now.minute()) >= (*hour, *minute))
    .find(|(_, _, slot, _)| !logged(0, *slot) && (1..=7).filter(|n| logged(*n, *slot)).count() >= 3)
    .map(|(.., meal)| meal)
}

#[cfg(test)]
fn snapshot() -> TodaySummary {
    let mut captured = TodaySnapshot::current();
    futures::executor::block_on(captured.prepare_native()).unwrap();
    captured.project()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        features::{
            capture::workflow as capture,
            health::{body_metrics, weights},
            models::profile::{ModelAccount, Provider},
        },
        infrastructure::{database as db, tasks},
    };
    use navi_extensions::RecordDaySpending;
    use navi_finance::{
        account::{Account, AccountKind},
        currency::Currency,
        journal::{self, Entry, Source},
    };
    use navi_health::{
        bodycomp::BodyMetrics,
        meal::Meal,
        nutrition::{Food, FoodSource, Nutrients},
        wearable::WearableDay,
    };
    use nsh_core::prelude::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    fn at(day: Day) -> i64 {
        day.0
            .at(12, 0, 0, 0)
            .to_zoned_datetime(clock::zone())
            .unwrap()
            .timestamp()
            .as_millisecond()
    }

    fn spend(id: &str, day: Day, currency: Currency, amount: i64) {
        let asset = Account::new_in(AccountKind::Assets, "Today cash", currency).unwrap();
        let expense = Account::new_in(AccountKind::Expenses, "Today expense", currency).unwrap();
        let mut entry = journal::spend(
            Entry {
                id: id.into(),
                at: day.0.at(11, 0, 0, 0),
                payee: "Fixture".into(),
                note: String::new(),
                source: Source::Manual,
            },
            &asset,
            &expense,
            amount.abs(),
        )
        .unwrap();
        if amount < 0 {
            for posting in &mut entry.postings {
                posting.amount = -posting.amount;
            }
        }
        finance::save(entry).unwrap();
    }

    fn meal(id: &str, day: Day, nutrients: Nutrients) {
        meals::save(Meal {
            id: id.into(),
            day,
            occurrence: Default::default(),
            logged_at_ms: at(day),
            slot: MealSlot::Lunch,
            title: Some("Fixture".into()),
            foods: vec![Food {
                id: 1,
                name: "Fixture".into(),
                grams: 100.0,
                per_100g: nutrients,
                source: FoodSource::Manual,
                confidence: None,
                estimated_grams: None,
            }],
            model: None,
            prompt_version: None,
            extension_origin: None,
        })
        .unwrap();
    }

    fn metrics(percent: f64) -> BodyMetrics {
        BodyMetrics {
            body_fat_percent: percent,
            muscle_percent: 40.0,
            water_percent: 50.0,
            resistance_ohm: None,
            model: "segal_3a_male_lt20".into(),
        }
    }

    fn garmin(day: Day, reading: WearableDay) {
        let body = serde_json::to_string(&reading).unwrap();
        db::with(|connection| {
            connection.execute(
                "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,?3)",
                rusqlite::params![day.to_string(), body, clock::now_ms()],
            )
        })
        .unwrap()
        .unwrap();
    }

    #[component]
    fn Probe() -> impl IntoElement {
        tasks::mark_root();
        db::open().unwrap();
        finance::load().unwrap();
        let day = clock::today();
        let checked = || {
            let value = snapshot();
            value.check(&day.to_string()).unwrap();
            value
        };
        let empty = checked();
        assert!(empty.first_use);
        // A detached native interaction callback sees the same projection.
        assert_eq!(Owner::detached().run(snapshot), empty);
        assert_eq!(empty.pending_count, 0);
        assert!(!empty.account_ready && !empty.review_ready && !empty.ledger_present);
        assert!(empty.spending.is_empty());
        assert!(
            empty.nutrition.is_none() && empty.body.is_none() && empty.garmin.summary.is_none()
        );

        // Draft teasers match native ordering, independent of saved-record
        // history. Blank input contributes to count, not a fabricated name.
        for (id, offset, input) in [
            ("older", -160, "Earlier draft long title"),
            ("blank", -1, "  "),
            ("recent", 0, "  Tea\nwith lunch today  "),
        ] {
            let mut draft = capture::new();
            draft.id = id.into();
            draft.created_at_ms = at(day.plus_days(offset));
            draft.input = input.into();
            capture::put(draft).unwrap();
        }
        settings::save_model_profile(
            None,
            "fixture-model",
            ModelAccount {
                provider: Provider::OpenAiCompatible,
                base_url: "https://example.test/v1".into(),
                model: "fixture-model".into(),
                context_window: None,
                api_key: String::new(),
            },
        )
        .unwrap();
        settings::edit(|s| s.goal_kcal = Some(1800.0)).unwrap();
        let pending = checked();
        assert!(pending.first_use && pending.account_ready && !pending.review_ready);
        assert_eq!(pending.pending_count, 3);
        assert_eq!(pending.pending_names, ["Tea with lunch", "Earlier draft"]);
        assert_eq!(pending.goal_kcal, Some(1800.0));

        // A kept ledger with no expense today is a dash, not a measured zero.
        spend("historical", day.plus_days(-1), Currency::CNY, 500);
        let ledger = checked();
        assert!(!ledger.first_use && ledger.ledger_present && ledger.review_ready);
        assert!(ledger.spending.is_empty());
        assert_eq!(ledger.spending_count, 0);
        assert!(ledger.nutrition.is_none());
        spend("paid", day, Currency::CNY, 100);
        spend("refunded", day, Currency::CNY, -100);
        spend("large", day, Currency::USD, i64::MAX);
        spend("extra", day, Currency::USD, 1);
        let exact = checked();
        assert_eq!(exact.spending_count, 4);
        assert_eq!(
            exact.spending,
            vec![
                RecordDaySpending {
                    currency: "CNY".into(),
                    minor: "0".into()
                },
                RecordDaySpending {
                    currency: "USD".into(),
                    minor: (i128::from(i64::MAX) + 1).to_string()
                },
            ]
        );
        meal(
            "past meal",
            day.plus_days(-1),
            Nutrients::new(250.0, 10.0, 20.0, 5.0),
        );
        assert!(checked().nutrition.is_none());
        meal("measured zero", day, Nutrients::ZERO);
        let zero = checked().nutrition.unwrap();
        assert_eq!(zero.meals, 1);
        assert_eq!(zero.kcal, 0.0);
        meal("lunch", day, Nutrients::new(400.0, 20.0, 50.0, 10.0));
        let intake = checked().nutrition.unwrap();
        assert_eq!(
            (
                intake.meals,
                intake.kcal,
                intake.protein_g,
                intake.carbs_g,
                intake.fat_g
            ),
            (2, 400.0, 20.0, 50.0, 10.0)
        );

        settings::edit(|s| s.height_cm = Some(170)).unwrap();
        let kept = day.plus_days(-2);
        assert!(weights::set(kept, 72.0));
        assert!(body_metrics::set(kept, metrics(25.0)));
        // A composition-only native observation on another day must never
        // supply the displayed weight's evidence.
        assert!(body_metrics::set(day.plus_days(-1), metrics(30.0)));
        let retained = checked().body.unwrap();
        assert_eq!(retained.day, kept.to_string());
        assert_eq!(retained.kg, 72.0);
        assert_eq!(retained.body_fat_percent, Some(25.0));
        assert_eq!(retained.bmi, navi_health::bodycomp::bmi(72.0, 170));
        assert_eq!(today::latest_body_day(day), Some(kept));
        assert!(weights::set(day, 71.0));
        let manual = checked().body.unwrap();
        assert_eq!(manual.day, day.to_string());
        assert_eq!(manual.body_fat_percent, None);
        assert_eq!(manual.bmi, navi_health::bodycomp::bmi(71.0, 170));
        assert_eq!(today::latest_body_day(day), Some(day));

        garmin(
            day.plus_days(-1),
            WearableDay {
                day: day.plus_days(-1).to_string(),
                steps: Some(1234),
                ..Default::default()
            },
        );
        crate::features::health::wearable::load().unwrap();
        assert!(checked().garmin.summary.is_none());
        garmin(
            day,
            WearableDay {
                day: day.to_string(),
                steps: Some(0),
                body_battery_high: Some(120),
                sleep_seconds: Some(0),
                active_burned_kcal: Some(300),
                resting_burned_kcal: Some(1800),
                ..Default::default()
            },
        );
        crate::features::health::wearable::load().unwrap();
        let garmin_summary = checked().garmin;
        assert!(!garmin_summary.connected);
        assert_eq!(garmin_summary.last_sync_day, None);
        let summary = garmin_summary.summary.unwrap();
        assert_eq!(summary.steps, Some(0));
        assert_eq!(summary.body_battery_high, None);
        assert_eq!(summary.sleep_seconds, None);
        assert_eq!(summary.burned_kcal, Some(2100));

        // A kept native reading for the completed locale week suppresses
        // the invitation without populating the reactive reading cache.
        let key = crate::features::review::review_context::review_key(day);
        db::with(|connection|{
            connection.execute("CREATE TABLE IF NOT EXISTS review_readings (period TEXT PRIMARY KEY,body TEXT NOT NULL,facts TEXT NOT NULL,by TEXT NOT NULL,created_at_ms INTEGER NOT NULL)",[]).unwrap();
            connection.execute("INSERT INTO review_readings(period,body,facts,by,created_at_ms) VALUES(?1,?2,?3,?4,?5)",
                rusqlite::params![key,r#"{"text":[{"Text":"Kept observation"}],"highlights":[],"questions":[]}"#,"[]","fixture",1]).unwrap();
        }).unwrap();
        assert!(!checked().review_ready);
        assert!(review_reading::cache_is_empty());
        let status = signal("Checking root context");
        tasks::spawn_app(async move {
            assert_eq!(snapshot().day, clock::today().to_string());
            status.set("Today fixed summary checked");
        });
        text(move || status.get())
    }

    #[test]
    fn fixed_today_keeps_native_missing_zero_drafts_and_latest_body_evidence() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Today fixed summary checked").unwrap();
    }

    #[test]
    fn only_a_regular_meal_past_its_usual_time_is_missing() {
        let time = |hour| jiff::civil::time(hour, 0, 0, 0);
        let lunch = |days: &'static [i32]| {
            move |ago: i32, slot: MealSlot| slot == MealSlot::Lunch && days.contains(&ago)
        };
        assert_eq!(missing_meal(time(20), lunch(&[1, 2])), None);
        assert_eq!(missing_meal(time(12), lunch(&[1, 2, 5])), None);
        assert_eq!(
            missing_meal(time(20), lunch(&[1, 2, 5])),
            Some(TodayMeal::Lunch)
        );
        assert_eq!(missing_meal(time(23), lunch(&[0, 1, 2, 5])), None);
    }
}
