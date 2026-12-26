use super::*;
use crate::{
    features::health::{meals, measurements, wearable, weights},
    infrastructure::database as db,
};
use navi_extensions::Scope;
use navi_health::{
    bodycomp::{self, Sex},
    meal::{Meal, MealSlot, summarize},
    nutrition::{Food, FoodSource, Nutrients},
};
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use rusqlite::params;

fn meal(id: &str, day: Day, grams: f64) -> Meal {
    Meal {
        id: id.into(),
        day,
        occurrence: Default::default(),
        logged_at_ms: 1000,
        slot: MealSlot::Lunch,
        title: Some("Lunch".into()),
        foods: vec![Food {
            id: 123,
            name: "Rice".into(),
            grams,
            per_100g: Nutrients::new(120.0, 2.0, 28.0, 1.0),
            source: FoodSource::Manual,
            confidence: None,
            estimated_grams: None,
        }],
        model: Some("private-model".into()),
        prompt_version: Some("private-prompt".into()),
        extension_origin: None,
    }
}

#[component]
fn HealthProjectionProbe() -> impl IntoElement {
    db::open().unwrap();
    let today = clock::today();
    let first = today.plus_days(-2);
    let gap = today.plus_days(-1);
    let selected = meal("selected", today, 150.0);
    let other = meal("other", today, 75.0);
    for meal in [
        selected.clone(),
        other.clone(),
        meal("first", first, 100.0),
        meal("outside", today.plus_days(-3), 100.0),
        meal("future", today.plus_days(1), 100.0),
    ] {
        meals::save(meal).unwrap();
    }

    // The exact kept scale measurement (not an invented BMI-derived estimate)
    // is tied to both body and rounded weight rows on the first included day.
    let profile = navi_health::measurement::UserProfile {
        height_cm: 170,
        age_years: 23,
        sex: Sex::Male,
    };
    let metrics = bodycomp::estimate(
        58.05,
        170.0,
        23,
        profile.sex,
        Some(506.0),
        bodycomp::Algorithm::Segal,
    )
    .unwrap();
    let measurement = navi_health::measurement::Measurement {
        weight_grams: 58_050,
        resistance_ohm: Some(506.0),

        metrics: Some(metrics.clone()),
        profile,
        algorithm_version: navi_health::measurement::ALGORITHM_VERSION.into(),
    };
    let preview = measurements::Preview {
        source: measurements::test_source(),
        session_id: "1".repeat(32),
        token: "2".repeat(32),
        day: first,
        measured_at_ms: 1,
        device: measurements::Device {
            id: "device".into(),
            name: "AFU-WL".into(),
        },
        measurement,
        existing_kg: None,
    };
    db::with(|c| {
        for (day, kg) in [(first, 58.1), (today, 60.1), (today.plus_days(-3), 62.0)] {
            c.execute("INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,?3)", params![day.to_string(), kg, 2]).unwrap();
        }
        c.execute(
            "INSERT INTO body_metrics VALUES(?1,?2,1)",
            params![first.to_string(), serde_json::to_string(&metrics).unwrap()],
        ).unwrap();
        c.execute(
            "INSERT INTO scale_measurements VALUES(?1,?2,?3)",
            params![first.to_string(), preview.session_id, serde_json::json!({"preview":preview,"confirmed_at_ms":2}).to_string()],
        ).unwrap();
        for (day, body) in [
            (first, serde_json::json!({"sleep_seconds":25200,"sleep_score":85,"active_burned_kcal":400,"resting_burned_kcal":1400})),
            (today, serde_json::json!({"steps":0,"hrv_ms":55,"hrv_status":"BALANCED","resting_burned_kcal":1400})),
            (today.plus_days(-3), serde_json::json!({"steps":8000})),
            (today.plus_days(1), serde_json::json!({"steps":9000})),
        ] {
            let mut body = body;
            body["day"] = day.to_string().into();
            c.execute("INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,1)", params![day.to_string(),body.to_string()]).unwrap();
        }
    }).unwrap();
    weights::load().unwrap();
    wearable::load().unwrap();
    assert!(db::with(|c| navi_health::store::validate(c).is_ok()).unwrap());

    let card = navi_finance::account::Account::parse("资产:Private account").unwrap();
    for (day, minor) in [
        (today.plus_days(-3), 1200),
        (first, MAX_SAFE_INTEGER),
        (gap, MAX_SAFE_INTEGER + 2),
        (today, 1200),
        (today.plus_days(1), 1200),
    ] {
        finance::save(
            navi_finance::journal::spend(
                navi_finance::journal::Entry {
                    id: format!("private-finance-{day}"),
                    at: day.0.at(9, 0, 0, 0),
                    payee: "Private payee".into(),
                    note: "Private note".into(),
                    source: navi_finance::journal::Source::Manual,
                },
                &card,
                &navi_finance::account::defaults::other_expense(),
                minor,
            )
            .unwrap(),
        )
        .unwrap();
    }

    let manifest = Manifest::parse(
        r#"{
        "id":"health-probe","name":"Projection","version":"1.0.0","api":"4",
        "slots":["today-cards","review-sections","record-details","settings","extension-page"],
        "permissions":["read-health-series","read-health-records","read-finance","write-events"],
        "record_kinds":[{"id":"water","name":"Water","value":{"type":"occurrence"}}],
        "inputs":{"transactions_days":3,"events_days":3,
            "health":{"days":3,"series":["nutrition","weight","body","garmin"]},
            "health_records":{"days":3,"kinds":["meal","body","garmin"]}}
    }"#,
    )
    .unwrap();
    let grants = &manifest.permissions;
    let denied = build(&manifest, &[Permission::ReadHealth], Scope::Today).unwrap();
    assert!(denied.health.is_none() && denied.record.is_none());
    let inputs = build(&manifest, grants, Scope::Today).unwrap();
    let mut days: Vec<_> = inputs
        .transactions
        .unwrap()
        .into_iter()
        .map(|txn| txn.day)
        .collect();
    days.sort();
    assert_eq!(days, [first.to_string(), today.to_string()]);
    let health = inputs.health.unwrap();
    let nutrition = health.nutrition.unwrap();
    assert_eq!(nutrition.len(), 2, "no invented zero on an unlogged day");
    assert_eq!(nutrition[0].day, first.to_string());
    assert_eq!(nutrition[1].day, today.to_string());
    let exact = summarize([&selected, &other], today);
    assert_eq!(nutrition[1].meals, exact.meals);
    assert_eq!(nutrition[1].kcal, exact.total.kcal);
    assert_eq!(nutrition[1].protein_g, exact.total.protein);
    assert_eq!(nutrition[1].carbs_g, exact.total.carbs);
    assert_eq!(nutrition[1].fat_g, exact.total.fat);
    let body = health.body.unwrap();
    assert_eq!(body.len(), 1);
    assert_eq!(body[0].day, first.to_string());
    assert_eq!(body[0].body_fat_percent, metrics.body_fat_percent);
    assert_eq!(body[0].muscle_percent, metrics.muscle_percent);
    assert_eq!(body[0].water_percent, metrics.water_percent);
    let weight = health.weight.unwrap();
    assert_eq!(weight.len(), 2);
    assert_eq!(weight[0].kg, 58.1);
    assert_eq!(weight[1].kg, 60.1);
    let garmin = health.garmin.unwrap();
    assert_eq!(garmin.len(), 2);
    assert_eq!(garmin[0].burned_kcal, Some(1800));
    assert_eq!(garmin[0].active_burned_kcal, Some(400));
    assert_eq!(garmin[0].resting_burned_kcal, Some(1400));
    assert_eq!(garmin[0].sleep_seconds, Some(25200));
    assert_eq!(garmin[1].steps, Some(0), "measured zero is real data");
    assert_eq!(garmin[1].hrv_ms, Some(55));
    assert_eq!(garmin[1].hrv_status.as_deref(), Some("BALANCED"));
    assert_eq!(garmin[1].resting_burned_kcal, Some(1400));
    assert_eq!(
        garmin[1].burned_kcal, None,
        "partial expenditure is unknown"
    );

    // Review intersects both bounds and does not fill the empty day.
    let review = build(
        &manifest,
        grants,
        Scope::Review {
            from: today.plus_days(-5).to_string(),
            to: gap.to_string(),
        },
    )
    .unwrap();
    let transactions = review.transactions.unwrap();
    assert_eq!(transactions.len(), 1);
    assert_eq!(transactions[0].day, first.to_string());
    assert_eq!(transactions[0].minor, -MAX_SAFE_INTEGER);
    let review = review.health.unwrap();
    assert_eq!(review.nutrition.unwrap().len(), 1);
    assert_eq!(review.weight.unwrap().len(), 1);
    assert_eq!(review.body.unwrap().len(), 1);
    assert_eq!(review.garmin.unwrap().len(), 1);
    let empty = build(
        &manifest,
        grants,
        Scope::Review {
            from: gap.to_string(),
            to: gap.to_string(),
        },
    )
    .unwrap()
    .health
    .unwrap();
    assert!(empty.nutrition.unwrap().is_empty());
    assert!(empty.weight.unwrap().is_empty());
    assert!(empty.body.unwrap().is_empty());
    assert!(empty.garmin.unwrap().is_empty());

    // A granted reader in a selected scope has exactly the owner-selected
    // object, and no finance, event history or health series from other days.
    let scope = Scope::Meal {
        id: selected.id.clone(),
    };
    let input = build(&manifest, grants, scope.clone()).unwrap();
    assert!(input.transactions.is_none() && input.events.is_none() && input.health.is_none());
    let record = input.record.unwrap();
    let fields = serde_json::to_value(&record).unwrap();
    assert_eq!(fields["id"], selected.id);
    assert_eq!(fields["slot"], "lunch");
    assert_eq!(fields["foods"][0]["grams"], 150.0);
    assert_eq!(fields["foods"][0]["kcal"], 180.0);
    assert_eq!(fields["foods"][0]["protein_g"], 3.0);
    assert_eq!(fields["foods"][0]["carbs_g"], 42.0);
    assert_eq!(fields["foods"][0]["fat_g"], 1.5);
    let encoded = fields.to_string();
    assert!(
        !encoded.contains("private-")
            && !encoded.contains("per_100g")
            && !encoded.contains("source")
    );
    assert!(
        build(&manifest, &[Permission::ReadHealthSeries], scope.clone())
            .unwrap()
            .record
            .is_none()
    );
    for id in ["outside", "future", "missing"] {
        assert!(
            build(&manifest, grants, Scope::Meal { id: id.into() })
                .unwrap()
                .record
                .is_none()
        );
    }
    let body_scope = Scope::Body {
        day: first.to_string(),
    };
    let input = build(&manifest, grants, body_scope.clone()).unwrap();
    assert!(input.transactions.is_none() && input.events.is_none() && input.health.is_none());
    assert!(matches!(
        input.record,
        Some(RecordInput::Body {
            composition: Some(_),
            kg: 58.1,
            ..
        })
    ));
    let manual = build(
        &manifest,
        grants,
        Scope::Body {
            day: today.to_string(),
        },
    )
    .unwrap();
    assert!(matches!(
        manual.record,
        Some(RecordInput::Body {
            composition: None,
            kg: 60.1,
            ..
        })
    ));
    assert!(
        build(
            &manifest,
            grants,
            Scope::Body {
                day: gap.to_string()
            }
        )
        .unwrap()
        .record
        .is_none()
    );

    // Selected Garmin details are local retained observations even while
    // disconnected. They use the exact same canonical day projection.
    assert!(!wearable::connected());
    let input = build(
        &manifest,
        grants,
        Scope::Garmin {
            day: first.to_string(),
        },
    )
    .unwrap();
    assert!(input.health.is_none() && input.events.is_none() && input.transactions.is_none());
    let Some(RecordInput::Garmin { summary }) = input.record else {
        panic!("missing exact Garmin day")
    };
    assert_eq!(summary.day, first.to_string());
    assert_eq!(summary.burned_kcal, Some(1800));
    assert_eq!(summary.sleep_score, Some(85));
    assert!(
        build(
            &manifest,
            grants,
            Scope::Garmin {
                day: gap.to_string()
            }
        )
        .unwrap()
        .record
        .is_none()
    );
    assert!(
        build(
            &manifest,
            grants,
            Scope::Garmin {
                day: today.plus_days(-3).to_string()
            }
        )
        .unwrap()
        .record
        .is_none()
    );

    // A worker retaining a previous committed projection remains coherent,
    // while a new source revision rejects the now-invalid persisted evidence.
    let spec = manifest.inputs.health.as_ref().unwrap();
    let captured = super::HealthProjection::capture(spec, None);
    let original = captured.series(spec, Some((first, today))).unwrap();
    assert_eq!(original.body.as_ref().unwrap().len(), 1);
    // If scale provenance no longer agrees with kept evidence, the adapter
    // must not fall back to the otherwise-valid mirror for that day.
    db::with(|c| {
        c.execute(
            "UPDATE scale_measurements SET body='{}' WHERE day=?1",
            [first.to_string()],
        )
    })
    .unwrap()
    .unwrap();
    crate::app::changes::ChangeSet::weight(first); // Reload the explicitly tampered persisted evidence.
    let rejected = build(&manifest, grants, body_scope).unwrap();
    assert!(matches!(
        rejected.record,
        Some(RecordInput::Body {
            composition: None,
            kg: 58.1,
            ..
        })
    ));
    let series = build(&manifest, grants, Scope::Today)
        .unwrap()
        .health
        .unwrap();
    assert!(series.body.unwrap().is_empty());
    assert_eq!(series.weight.unwrap().len(), 2);
    assert_eq!(
        captured.series(spec, Some((first, today))).unwrap(),
        original
    );
    text("Health projection checked")
}

#[test]
fn health_projection_is_canonical_sparse_and_grant_scoped() {
    let mut app = Headless::start(EngineConfig::new(Root::of::<HealthProjectionProbe>())).unwrap();
    app.wait_for("Health projection checked").unwrap();
}

#[component]
fn PlanAccountsProbe() -> impl IntoElement {
    use navi_finance::account::Account;
    db::open().unwrap();
    finance::load().unwrap();
    let manifest =
        Manifest::parse(include_str!("../../../../../extensions/subs/manifest.json")).unwrap();
    let before = Account::parse("资产:Salary").unwrap();
    let after = Account::parse("资产:Everyday").unwrap();
    finance::create_account(before.clone()).unwrap();
    assert!(finance::account_references().unwrap().is_empty());
    finance::edit_account(&before, &after, None).unwrap();
    finance::create_account(before.clone()).unwrap();
    finance::set_account_archived(&after, true).unwrap();
    let denied = build(&manifest, &[Permission::ReadFinance], Scope::Today).unwrap();
    assert!(denied.account_keys.is_empty() && denied.archived_accounts.is_empty());
    let own = build(
        &manifest,
        &manifest.permissions,
        Scope::Account {
            id: before.to_string(),
        },
    )
    .unwrap();
    assert_eq!(own.account_keys.len(), 1);
    assert!(own.account_keys[before.as_str()].starts_with('@'));
    assert!(own.archived_accounts.is_empty());
    let all = build(&manifest, &manifest.permissions, Scope::Today).unwrap();
    assert_eq!(all.account_keys[after.as_str()], before.as_str());
    assert_eq!(all.archived_accounts, [after.as_str()]);
    text("Plan accounts checked")
}

#[test]
fn plan_references_follow_live_account_changes_and_respect_detail_scope() {
    let mut app = Headless::start(EngineConfig::new(Root::of::<PlanAccountsProbe>())).unwrap();
    app.wait_for("Plan accounts checked").unwrap();
}
