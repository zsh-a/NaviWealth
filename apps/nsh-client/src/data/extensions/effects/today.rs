//! The fixed local Today projection. Native pages share the same reading,
//! pending-draft labels, spending and exact-date body evidence helpers.
use crate::{
    data::{clock, ext_inputs, finance, garmin, meals, settings},
    pages::today,
};
use navi_extensions::{
    GarminDayInput, RecordDaySpending, TodayGarmin, TodayNutrition, TodaySummary,
};

pub(in crate::data::extensions) fn snapshot() -> TodaySummary {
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
    let garmin_summary = garmin::on(day)
        .filter(|reading| !reading.is_empty())
        .map(|reading| {
            // A retained row can contain only native metrics not exposed in this
            // projection. Keep its date and omit unavailable/invalid readings.
            let mut summary =
                ext_inputs::garmin_day(day, reading).unwrap_or_else(|| GarminDayInput {
                    day: day.to_string(),
                    ..Default::default()
                });
            summary.sanitize();
            summary
        });
    TodaySummary {
        day: day.to_string(),
        first_use,
        pending_count: u32::try_from(pending_count).unwrap_or(u32::MAX),
        pending_names,
        review_ready: !first_use && today::review_ready(day, account_ready),
        account_ready,
        scale_available: crate::scale::launch_action().is_some(),
        ledger_present: !finance::transactions_snapshot().is_empty(),
        spending: today::today_spending(day)
            .into_iter()
            .map(|(amount, currency)| RecordDaySpending {
                currency: currency.code().into(),
                minor: amount.to_string(),
            })
            .collect(),
        nutrition,
        goal_kcal: settings::goal(),
        body: today::today_body(day),
        garmin: TodayGarmin {
            connected: garmin::connected(),
            state: garmin::projected_sync_state(garmin::sync_state(), garmin::progress()),
            last_sync_day: garmin::last_sync_ms()
                .map(clock::day_of)
                .filter(|last| *last <= day)
                .map(|last| last.to_string()),
            summary: garmin_summary,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        data::{body_metrics, capture, db, review_reading, tasks, weights},
        domain::{
            account::{ModelAccount, Provider},
            meal::{Day, Meal, MealSlot},
            nutrition::{Food, FoodSource, Nutrients},
        },
    };
    use navi_finance::{
        account::{Account, AccountKind},
        currency::Currency,
        journal::{self, Entry, Source},
    };
    use navi_health::{bodycomp::BodyMetrics, garmin::GarminDay};
    use nsh_core::{prelude::*, storage::Storage};
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;
    use serde_json::json;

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
            photo: None,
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

    fn garmin(day: Day, reading: GarminDay) {
        let body = serde_json::to_string(&reading).unwrap();
        db::with(|connection| {
            connection.execute(
                "INSERT INTO garmin_days(day,body,fetched_at_ms) VALUES(?1,?2,?3)",
                rusqlite::params![day.to_string(), body, clock::now_ms()],
            )
        })
        .unwrap()
        .unwrap();
    }

    #[component]
    fn Probe() -> impl IntoElement {
        crate::scale::provide_launcher(true, || {});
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
        assert!(empty.scale_available);
        // A detached native interaction callback must see exactly the same
        // hardware capabilities as the mounted page and app task.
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
        settings::save_account(ModelAccount {
            provider: Provider::OpenAiCompatible,
            base_url: "https://example.test/v1".into(),
            model: "fixture-model".into(),
            api_key: String::new(),
        })
        .unwrap();
        settings::save_goal(Some(1800.0));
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
        assert!(ledger.nutrition.is_none());
        spend("paid", day, Currency::CNY, 100);
        spend("refunded", day, Currency::CNY, -100);
        spend("large", day, Currency::USD, i64::MAX);
        spend("extra", day, Currency::USD, 1);
        let exact = checked();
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

        settings::save_height(Some(170));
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
            GarminDay {
                day: day.plus_days(-1).to_string(),
                steps: Some(1234),
                ..Default::default()
            },
        );
        crate::data::garmin::load();
        assert!(checked().garmin.summary.is_none());
        garmin(
            day,
            GarminDay {
                day: day.to_string(),
                steps: Some(0),
                body_battery_high: Some(120),
                sleep_seconds: Some(0),
                active_burned_kcal: Some(300),
                resting_burned_kcal: Some(1800),
                ..Default::default()
            },
        );
        Storage::set_item("garmin.v1",json!({"region":"china","last_sync_ms":at(day.plus_days(-1)),"energy_history_synced":true}).to_string()).unwrap();
        crate::data::garmin::load();
        let garmin_summary = checked().garmin;
        assert!(!garmin_summary.connected);
        assert_eq!(
            garmin_summary.last_sync_day,
            Some(day.plus_days(-1).to_string())
        );
        let summary = garmin_summary.summary.unwrap();
        assert_eq!(summary.steps, Some(0));
        assert_eq!(summary.body_battery_high, None);
        assert_eq!(summary.sleep_seconds, None);
        assert_eq!(summary.burned_kcal, Some(2100));

        // A kept native reading for the completed locale week suppresses
        // the invitation without populating the reactive reading cache.
        let days = crate::domain::review::period_days_starting(
            crate::domain::review::Period::Week,
            day,
            1,
            crate::i18n::s().week_start(),
        );
        let key = crate::pages::review_reading::key(crate::domain::review::Period::Week, &days);
        db::with(|connection|{
            connection.execute("CREATE TABLE IF NOT EXISTS review_readings (period TEXT PRIMARY KEY,body TEXT NOT NULL,facts TEXT NOT NULL,by TEXT NOT NULL,created_at_ms INTEGER NOT NULL)",[]).unwrap();
            connection.execute("INSERT INTO review_readings(period,body,facts,by,created_at_ms) VALUES(?1,?2,?3,?4,?5)",
                rusqlite::params![key,r#"{"text":[{"Text":"Kept observation"}],"highlights":[],"questions":[]}"#,"[]","fixture",1]).unwrap();
        }).unwrap();
        assert!(!checked().review_ready);
        assert!(review_reading::snapshot().is_empty());
        let status = signal("Checking root context");
        tasks::spawn_app(async move {
            assert!(snapshot().scale_available);
            status.set("Today fixed summary checked");
        });
        text(move || status.get())
    }

    #[test]
    fn fixed_today_keeps_native_missing_zero_drafts_and_latest_body_evidence() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Today fixed summary checked").unwrap();
    }
}
