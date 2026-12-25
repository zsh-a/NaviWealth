use super::*;
use crate::{
    features::{assistant::reports, finance::ledger, health::meals},
    infrastructure::clock,
};
use navi_finance::{
    account::{Account, defaults},
    journal::{self, Entry, Source},
};
use navi_health::{
    meal::{Day, Meal, MealSlot},
    nutrition::{Food, FoodSource, Nutrients},
};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use serde_json::json;

pub(crate) fn meal(id: &str, day: Day) -> Meal {
    Meal {
        id: id.to_owned(),
        day,
        occurrence: Default::default(),
        logged_at_ms: 1700000000000,
        slot: MealSlot::Breakfast,
        title: None,
        foods: vec![Food {
            id: 1,
            name: "Rice".into(),
            grams: 100.,
            per_100g: Nutrients::new(300., 6., 55., 4.),
            source: FoodSource::Manual,
            confidence: None,
            estimated_grams: None,
        }],
        model: None,
        prompt_version: None,
        extension_origin: None,
    }
}

pub(crate) fn payment(day: Day) -> Transaction {
    journal::spend(
        Entry {
            id: "p".into(),
            at: day.0.at(11, 0, 0, 0),
            payee: "Cafe".into(),
            note: String::new(),
            source: Source::Manual,
        },
        &Account::parse("资产:Card").unwrap(),
        &defaults::expense("餐饮"),
        1001,
    )
    .unwrap()
}

#[component]
fn DiningProbe() -> impl IntoElement {
    let done = signal(false);
    view()
        .child(text(move || if done.get() { "saved" } else { "ready" }))
        .child(text("exercise").on_press(move || {
            db::open().unwrap();
            ledger::load().unwrap();
            let today = clock::today();
            let yesterday = today.plus_days(-1);
            let entry = payment(yesterday);
            let a = meal("a", today);
            let b = meal("b", yesterday);
            meals::save(a.clone()).unwrap();
            ledger::save(entry.clone()).unwrap();
            meals::save(b.clone()).unwrap();
            let bill = Bill {
                payment: "p".into(),
                diners: 2,
                delivery: true,
                meals: vec![a.id.clone(), b.id.clone()],
            };
            save(&entry, None, &bill).unwrap();
            assert!(save(&entry, None, &Bill::new(entry.id.clone())).is_err());
            assert_eq!(ledger::transactions_snapshot().len(), 1);
            let read = |unit: &str| {
                reports::Summary::Health
                    .execute(
                        None,
                        &json!({"from":today,"to":today,"dining_currency":unit}),
                    )
                    .unwrap()
            };
            let days = report::Snapshot::capture(today.plus_days(-1), today)
                .unwrap()
                .delivery_days(navi_finance::currency::Currency::CNY);
            assert_eq!(days[&today], (true, 251));
            assert_eq!(days[&today.plus_days(-1)], (true, 250));
            let result = read("CNY");
            let now = &result["dining"]["periods"]["current"];
            assert_eq!(now["all"]["minor"], "251");
            assert_eq!(now["delivery"]["minor"], "251");
            assert_eq!(now["slots"][0]["mean_kcal"], 300.);
            assert_eq!(
                result["dining"]["periods"]["previous"]["all"]["minor"],
                "250"
            );
            assert_eq!(result["current"]["nutrition"]["three_meal_days"], 0);
            assert_eq!(result["previous"]["nutrition"]["partial_days"], 1);
            assert!(result["previous"]["nutrition"]["average_per_three_meal_day"].is_null());
            assert!(read("USD")["dining"]["periods"].is_null());
            assert!(
                reports::Summary::Health
                    .execute(None, &json!({}))
                    .unwrap()
                    .get("dining")
                    .is_none()
            );
            let removed = meals::remove_expected(&a).unwrap().unwrap();
            assert!(!meals::summary(today).coverage.three_meals());
            assert_eq!(
                read("CNY")["dining"]["periods"]["previous"]["all"]["minor"],
                "501"
            );
            meals::restore(&removed).unwrap();
            assert_eq!(meals::summary(today).meals, 1);
            let deleted = ledger::remove(&entry).unwrap();
            assert!(read("CNY")["dining"]["periods"].is_null());
            ledger::restore_removed(&deleted).unwrap();
            assert_eq!(read("CNY"), result);
            let mut moved = b;
            moved.day = today;
            meals::save(moved).unwrap();
            assert!(!meals::summary(today).coverage.three_meals());
            assert_eq!(
                read("CNY")["dining"]["periods"]["current"]["all"]["minor"],
                "501"
            );
            save(&entry, Some(&bill), &Bill::new(entry.id.clone())).unwrap();
            assert!(read("CNY")["dining"]["periods"].is_null());
            assert_eq!(meals::on(today).len(), 2);
            done.set(true);
        }))
}

#[test]
fn shared_payment_straddles_periods_and_survives_undo() {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DiningProbe>())).unwrap();
    app.wait_for("ready").unwrap();
    app.press("exercise").unwrap();
    app.wait_for("saved").unwrap();
}

#[test]
fn rank_before_limiting_and_never_use_placeholder_times() {
    let day: Day = "2026-12-24".parse().unwrap();
    let mut entries = vec![payment(day); 9];
    for (i, entry) in entries.iter_mut().enumerate() {
        entry.id = i.to_string();
        entry.at = day.0.at(10 + i as i8, 0, 0, 0);
    }
    entries[1].time_unknown = true;
    let ranked = payment_candidates(&entries, day, Some(day.0.at(11, 2, 0, 0).time()));
    assert_eq!(ranked[0].id, "2");
    assert_eq!(ranked.last().unwrap().id, "1");
    assert_eq!(payment_candidates(&entries, day, None)[0].id, "8");
    assert!(payment_candidates(&entries, day.plus_days(1), None).is_empty());
}
