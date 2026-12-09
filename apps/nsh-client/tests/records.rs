//! Default extension records, with exact native record editors and details.
//! Provider pagination, date navigation and draft pinning are covered separately
//! in extension_domain_effects.
use crate::common;
use common::*;
use naviwealth_app::domain::meal::decode_meals;

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    app.press_ready(&selector)
}
fn record(app: &mut Headless, title: &str) -> Result<(), String> {
    app.wait_for(title)?;
    app.press_ready(title)?;
    app.wait_for("task-sheet")
}

#[test]
fn moving_a_saved_meal_changes_its_day_in_records() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut seed = decode_meals(&pasta_today()[0].1);
    seed.push(food_meal(
        "Rice",
        200.0,
        Nutrients::new(130.0, 0.0, 0.0, 0.0),
    ));
    let (mut app, _) = start_in(Some(dir.path()), meal_entries(&seed), None);
    app.wait_for("Rice")?;
    app.press_ready("Rice")?;
    app.press_ready("task-sheet >> text:Edit")?;
    app.wait_for("Edit meal")?;
    // Choosing a date does not change the meal before confirmation.
    app.press_ready("label:/^Day, /")?;
    let yesterday = today().plus_days(-1);
    app.press_ready("text:Yesterday")?;
    assert!(app.screen().matches("text:/^Choose /")?);
    app.press_ready("text:/^Choose /")?;
    app.wait_for("text:Yesterday")?;
    app.press_ready("text:/^Save meal/")?;
    app.wait_for_gone("text:/^Save meal/", GONE)?;
    app.wait_for("task-sheet >> text:Nutrition")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;

    // Today keeps only today's meal.
    app.wait_for("text:共 1 条记录")?;
    let kept = stored_meals(dir.path());
    let rice = kept
        .iter()
        .find(|m| m["foods"][0]["name"] == "Rice")
        .unwrap();
    assert_eq!(rice["day"], yesterday.to_string());

    app.press_ready("label:Records")?;
    app.wait_for("text:饮食 300.0 kcal")?;
    app.wait_for(&format!(
        "id:extension-timeline-day-{yesterday} >> text:/Yesterday$/"
    ))?;
    app.wait_for("text:饮食 260.0 kcal")?;
    app.wait_for("Rice")?;
    Ok(())
}

#[test]
fn body_filter_merges_weight_composition_and_garmin_with_weights_only_chip() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let today = today();
    let d1 = today.plus_days(-1);
    let d2 = today.plus_days(-2);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT INTO weights (day, kg, logged_at_ms) VALUES (?1, 70.0, 0)",
        [d1.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO body_metrics (day, body, fetched_at_ms) VALUES (?1, ?2, 0)",
        rusqlite::params![
            d1.to_string(),
            json!({"body_fat_percent": 18.3, "muscle_percent": 76.9, "water_percent": 56.9, "resistance_ohm": 506.0, "model": "segal_3a_male_lt20"}).to_string()
        ],
    )
    .unwrap();
    for (day, steps, sleep) in [(d1, 9200, 27000), (d2, 6500, 25200)] {
        db.execute(
            "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1, ?2, 0)",
            rusqlite::params![
                day.to_string(),
                json!({"day": day.to_string(), "steps": steps, "sleep_seconds": sleep}).to_string()
            ],
        )
        .unwrap();
    }
    drop(db);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Records")?;
    app.wait_for("text:共 3 条记录")?;
    app.press_ready("label:记录类型: 身体")?;
    app.wait_for("Weight")?;
    record(&mut app, "Weight")?;
    app.wait_for("text:76.9%")?;
    app.press_ready("task-sheet >> label:Back")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:共 3 条记录")?;
    app.press_ready("text:仅有体重的日期")?;
    app.wait_for("text:共 2 条记录")?;
    assert!(!app.shows("text:6500 步"));
    app.press_ready("text:仅有体重的日期")?;
    app.wait_for("text:共 3 条记录")?;
    action(&mut app, "open-calendar")?;
    if d2.0.month() != today.0.month() {
        app.press_ready("label:Previous month")?;
    }
    app.press_ready(&format!("id:date-{d2}"))?;
    app.press_ready("task-actions >> text:/^Choose /")?;
    app.wait_for("text:记录日期")?;
    action(&mut app, "record-0")?;
    app.wait_for("text:6,500")?;
    // A phone without Garmin Health still opens an exact read-only receipt.
    // Adjacent record days are navigated by the owning Records provider.
    app.press_ready("label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    action(&mut app, "focus-next")?;
    app.wait_for(&format!("text:{d1}"))?;
    action(&mut app, "body-garmin")?;
    app.wait_for("text:9200 步")?;
    action(&mut app, "record-0")?;
    app.wait_for("text:9,200")?;
    app.press_ready("label:Close")?;
    Ok(())
}

#[test]
fn dense_day_pages_meal_rows_and_opens_the_exact_last_record() -> Result<(), String> {
    let template = decode_meals(&pasta_today()[0].1).remove(0);
    let meals = (0..48)
        .map(|i| {
            let mut meal = template.clone();
            meal.id = format!("meal-{i}");
            meal.title = Some(format!("Lunch {i}"));
            meal.foods[0].name = format!("Pasta {i}");
            meal.logged_at_ms += i * 1000;
            meal
        })
        .collect::<Vec<_>>();
    let (mut app, _) = start(vec![("meals.v1".into(), encode_meals(&meals))], None);
    app.press_ready("label:Records")?;
    app.wait_for("text:共 48 条记录")?;
    app.press_ready("label:记录类型: 饮食")?;
    app.wait_for("Lunch 47")?;
    // Adjacent entries share the same vertical time rail; they are not
    // independent icon cards. Check the measured rail boxes meet exactly.
    let screen = app.screen();
    let rail = screen
        .layout("id:extension-timeline-rail")?
        .expect("shared timeline rail");
    let first = screen
        .layout("id:extension-action-record-0")?
        .expect("first record");
    let next = screen
        .layout("id:extension-action-record-1")?
        .expect("second record");
    assert!(
        rail.bounds.origin.x.0 < first.bounds.origin.x.0
            && (first.bounds.origin.x.0 - next.bounds.origin.x.0).abs() <= 0.5
            && (first.bounds.origin.y.0 + first.bounds.size.height.0 - next.bounds.origin.y.0)
                .abs()
                <= 0.5
            && rail.bounds.origin.y.0 <= first.bounds.origin.y.0
            && rail.bounds.origin.y.0 + rail.bounds.size.height.0
                >= next.bounds.origin.y.0 + next.bounds.size.height.0,
        "continuous timeline rail: {rail:?}, {first:?}, {next:?}"
    );
    assert!(!app.shows("Lunch 0"));
    for _ in 0..5 {
        action(&mut app, "records-next")?;
    }
    app.wait_for("Lunch 0")?;
    assert!(!app.shows("Lunch 47"));
    record(&mut app, "Lunch 0")?;
    app.wait_for("text:Nutrition")?;
    app.wait_for("text:Pasta 0")?;
    Ok(())
}

#[test]
fn records_empty_state_opens_unified_conversation() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.press_ready("label:Records")?;
    app.wait_for("text:所选区间与筛选条件下没有记录。")?;
    action(&mut app, "new-entry")?;
    app.wait_for("What can I help with?")?;
    Ok(())
}

#[test]
fn meal_and_money_detail_sheets_link_nearby_records_without_editing() -> Result<(), String> {
    use navi_finance::{
        account::{Account, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let seed = pasta_today();
    let meal = decode_meals(&seed[0].1).remove(0);
    let at = jiff::Timestamp::from_millisecond(meal.logged_at_ms)
        .unwrap()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .datetime();
    let (app, _) = start_in(Some(dir.path()), seed, None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::parse("资产:Cash").unwrap();
    let transaction = journal::spend(
        Entry {
            id: "lunch-payment".into(),
            at,
            payee: "Lunch payment".into(),
            note: String::new(),
            source: Source::Manual,
        },
        &cash,
        &defaults::expense("餐饮"),
        4800,
    )
    .unwrap();
    repository::save(&db, &transaction).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Records")?;
    record(&mut app, "Lunch payment")?;
    app.wait_for("task-sheet >> text:Around the same time")?;
    assert!(!app.shows("label:Amount"));
    let detail = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|n| n.test_id.as_deref() == Some("task-sheet"))
        .unwrap();
    assert!(
        detail.bounds.size.height.0 > 500.0,
        "read-only details use the screen without reserving a keyboard: {:?}",
        detail.bounds
    );
    app.press_ready("task-sheet >> text:Tomato pasta")?;
    app.wait_for("task-sheet >> text:Nutrition")?;
    app.press_ready("task-sheet >> text:Lunch payment")?;
    app.wait_for("task-sheet >> text:Details")?;
    assert!(!app.shows("label:Amount"));
    assert_eq!(repository::transactions(&db).unwrap(), [transaction]);
    assert_eq!(stored_meals(dir.path()).len(), 1);
    Ok(())
}

#[test]
fn extension_day_renders_all_exact_currency_totals_at_large_text() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind},
        currency::Currency,
        journal, repository,
    };
    use nsh_core::geometry::{Points, Size};
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), pasta_today(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let day = today();
    for (i, currency) in Currency::ALL.into_iter().enumerate() {
        let account = Account::new_in(AccountKind::Assets, "Wallet", currency).unwrap();
        let category = Account::new_in(AccountKind::Expenses, "Purchases", currency).unwrap();
        let transaction = journal::spend(
            journal::Entry {
                id: format!("large-{i}"),
                at: day.0.at(9, 0, 0, 0),
                payee: format!("Long amount {i}"),
                note: String::new(),
                source: journal::Source::Manual,
            },
            &account,
            &category,
            12_345_678_900,
        )
        .unwrap();
        repository::save(&db, &transaction).unwrap();
    }
    db.execute("INSERT INTO weights VALUES(?1,70.0,1)", [day.to_string()])
        .unwrap();
    db.execute(
        "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,1)",
        rusqlite::params![
            day.to_string(),
            json!({"day":day.to_string(),"sleep_seconds":25200}).to_string()
        ],
    )
    .unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large text", |e| e.font_scale = 2.0)?;
    app.press_ready("label:Records")?;
    let day_band = format!("id:extension-timeline-day-{day}");
    app.wait_for(&day_band)?;
    let band = app
        .screen()
        .layout(&day_band)?
        .expect("full-width day band");
    assert!(
        band.bounds.origin.x.0.abs() <= 0.5 && (band.bounds.size.width.0 - 360.0).abs() <= 0.5,
        "day band: {band:?}"
    );
    for label in [
        "text:净支出 CNY 123,456,789.00",
        "text:净支出 HKD 123,456,789.00",
        "text:净支出 USD 123,456,789.00",
        "text:饮食 300.0 kcal",
        "text:体重 70 kg",
        "text:有 Garmin 记录",
    ] {
        app.wait_for(label)?;
        let layout = app.screen().layout(label)?.expect("exact total layout");
        assert!(
            layout.bounds.origin.x.0 >= 15.0
                && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 345.0,
            "{label}: {layout:?}"
        );
    }
    Ok(())
}
