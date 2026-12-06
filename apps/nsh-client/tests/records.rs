//! The Records tab and logging late: every day newest first with its total,
//! weight in day summaries, the filters, and a meal moved to yesterday from its
//! date chip.

mod common;

use common::*;
use naviwealth_app::domain::meal::decode_meals;

#[test]
fn today_summarizes_spending_with_its_records_at_large_text() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    use nsh_core::{
        geometry::{Points, Size},
        platform::{Locale, LocaleSettings},
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), pasta_today(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    let entry = |id: &str, hour| Entry {
        id: id.into(),
        at: today().0.at(hour, 0, 0, 0),
        payee: id.into(),
        note: String::new(),
        source: Source::Manual,
    };
    repository::save(
        &db,
        &journal::opening(entry("Initial funds", 8), &cash, 10_000_000).unwrap(),
    )
    .unwrap();
    repository::save(
        &db,
        &journal::spend(
            entry("Groceries", 9),
            &cash,
            &defaults::expense("餐饮"),
            123_456,
        )
        .unwrap(),
    )
    .unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large text", |e| e.font_scale = 2.0)?;
    app.wait_for("Intake")?;
    // Spending is summarized in the day's card; the opening balance is
    // listed but is not spending.
    app.wait_for("text:3 records")?;
    app.wait_for("label:Spent today, ¥1,234.56")?;
    app.wait_for("text:300")?;
    app.wait_for("label:/^Initial funds, ¥100,000.00/")?;
    app.wait_for("label:/^Groceries, −¥1,234.56/")?;
    let locale = Locale::parse("zh-CN").unwrap();
    app.set_environment("Chinese", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
    })?;
    app.wait_for("text:3 条")?;
    app.wait_for("label:今日支出, ¥1,234.56")?;
    app.press("label:记录")?;
    app.wait_for("label:/^Initial funds, ¥100,000.00/")?;
    // Content scrolls beneath the glass dock; at large text the day's card
    // reaches under it. Bring the row clear of the dock before pressing, as
    // a finger would after a small scroll.
    app.scroll("label:/^Groceries, −¥1,234.56/", Points(120.0))?;
    app.press("label:/^Groceries, −¥1,234.56/")?;
    app.press("text:编辑")?;
    app.wait_for("label:金额")?;
    app.wait_for("1234.56")?;
    Ok(())
}

/// The day strip names a day by its full date ("Thursday, November 12").
fn long_date(day: Day) -> String {
    day.0.strftime("%A, %B %-d").to_string()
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
    open_meal_editor(&mut app, "label:Rice, 260 kcal")?;
    // Choosing a date does not change the meal before confirmation.
    app.press("label:/^Day, /")?;
    let yesterday = today().plus_days(-1);
    app.press("text:Yesterday")?;
    assert!(app.screen().matches("text:/^Choose /")?);
    app.press("text:/^Choose /")?;
    app.wait_for("text:Yesterday")?;
    app.press("text:/^Save meal/")?;
    app.wait_for_gone("text:/^Save meal/", GONE)?;
    app.conversation_home()?;

    // Today keeps only today's meal.
    app.wait_for("text:1 meal")?;
    let kept = stored_meals(dir.path());
    let rice = kept
        .iter()
        .find(|m| m["foods"][0]["name"] == "Rice")
        .unwrap();
    assert_eq!(rice["day"], yesterday.to_string());

    app.press("label:Records")?;
    app.wait_for("text:300 kcal")?;
    app.wait_for("text:Yesterday")?;
    app.wait_for("text:260 kcal")?;
    app.wait_for("label:Rice, 260 kcal")?;
    Ok(())
}

#[test]
fn records_fold_weight_into_summary_and_weight_filter_opens_detail() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), pasta_today(), None);
    drop(app);
    seed_weight(dir.path(), 70.0);
    let (mut app, _) = start_in(Some(dir.path()), pasta_today(), None);

    app.press("label:Records")?;
    app.wait_for("text:300 kcal")?;
    app.wait_for("text:70.0 kg")?;
    assert!(!app.shows("label:Weight, 70.0 kg"));
    app.wait_for("label:/^Body metrics, /")?;
    app.wait_for("label:Tomato pasta, 300 kcal")?;

    app.press("Body")?;
    app.wait_for_gone("label:Tomato pasta, 300 kcal", GONE)?;
    app.wait_for("label:Weight, 70.0 kg")?;
    app.press("label:Weight, 70.0 kg")?;
    app.wait_for("text:Details")?;
    app.press("Edit weight")?;
    app.wait_for("Save weight")?;
    app.press("Save weight")?;
    app.press("label:Back")?;

    app.press("Meals")?;
    app.wait_for("label:Tomato pasta, 300 kcal")?;
    app.wait_for_gone("label:Weight, 70.0 kg", GONE)?;

    // A row opens its record.
    app.press("label:Tomato pasta, 300 kcal")?;
    app.wait_for("text:Nutrition")?;
    Ok(())
}

#[test]
fn records_without_any_entry_say_so() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.press("label:Records")?;
    app.wait_for("Nothing recorded yet")?;
    Ok(())
}

#[test]
fn weight_only_day_has_a_summary_that_opens_its_editor() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    seed_weight(dir.path(), 72.9);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Records")?;
    app.wait_for("text:72.9 kg")?;
    assert!(!app.shows("label:Weight, 72.9 kg"));
    app.press("label:/^Body metrics, /")?;
    app.wait_for("text:Details")?;
    app.press("Delete")?;
    app.wait_for("Nothing recorded yet")?;
    Ok(())
}

/// One 300 kcal pasta lunch on each of the last `days` days.
fn pasta_every_day(days: i32) -> Vec<(String, String)> {
    let template = decode_meals(&pasta_today()[0].1);
    let meals: Vec<Meal> = (0..days)
        .map(|back| Meal {
            id: format!("m{back}"),
            day: today().plus_days(-back),
            ..template[0].clone()
        })
        .collect();
    vec![("meals.v1".to_owned(), encode_meals(&meals))]
}

#[test]
fn the_calendar_goes_to_a_day_beyond_the_first_page() -> Result<(), String> {
    let (mut app, _) = start(pasta_every_day(40), None);
    app.press("label:Records")?;
    let target = today().plus_days(-35);
    assert!(!app.shows(&format!("text:{}", long_date(target))));

    app.press("label:Go to a day")?;
    app.wait_for("text:Go to a day")?;
    let months_back = (today().0.year() as i32 * 12 + today().0.month() as i32)
        - (target.0.year() as i32 * 12 + target.0.month() as i32);
    for _ in 0..months_back {
        app.press("label:Previous month")?;
    }
    app.press(&format!("id:date-{target}"))?;
    assert!(app.screen().matches("text:Go to a day")?);
    app.press("text:/^Choose /")?;
    app.wait_for_gone("text:Go to a day", GONE)?;
    // The day alone, not the list from today.
    app.wait_for(&format!("text:{}", long_date(target)))?;
    assert!(!app.shows("text:Today"));
    assert!(!app.shows("text:Yesterday"));
    app.wait_for(&format!("text:{}", target.0.strftime("%a, %b %-d")))?;
    app.press("label:Next day")?;
    app.wait_for(&format!("text:{}", long_date(target.plus_days(1))))?;
    app.wait_for_gone(&format!("text:{}", long_date(target)), GONE)?;
    app.press("All days")?;
    app.wait_for("text:Today")?;
    Ok(())
}

#[test]
fn jump_picker_can_confirm_an_empty_day_but_cancel_does_not_navigate() -> Result<(), String> {
    let (mut app, _) = start(pasta_every_day(1), None);
    app.press("label:Records")?;
    app.press("label:Go to a day")?;
    let empty = today().plus_days(-1);
    app.press("text:Yesterday")?;
    app.wait_for(&format!("id:date-{empty}"))?;
    assert_eq!(
        app.screen().count(&format!("label:{empty}, Has records"))?,
        0
    );
    app.press("text:Cancel")?;
    app.wait_for_gone("text:Go to a day", GONE)?;
    assert!(!app.screen().matches("text:All days")?);

    app.press("label:Go to a day")?;
    app.press("text:Yesterday")?;
    app.press("text:/^Choose /")?;
    app.wait_for("text:Nothing recorded on this day")?;
    app.wait_for("text:All days")?;
    app.press("label:Next day")?;
    app.wait_for("label:Tomato pasta, 300 kcal")?;
    Ok(())
}

#[test]
fn a_day_in_reviews_month_opens_in_records() -> Result<(), String> {
    let (mut app, _) = start(pasta_every_day(3), None);
    review_body(&mut app)?;
    app.press("Month")?;
    let day = today();
    app.press(&format!("label:{day}"))?;
    app.wait_for("All days")?;
    // Today alone (it stays in this month on the 1st too).
    app.wait_for(&format!("text:{}", day.0.strftime("%a, %b %-d")))?;
    assert!(!app.shows("text:Yesterday"));
    Ok(())
}

#[test]
fn weight_only_runs_expand_to_visible_daily_editors() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), pasta_today(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    for (back, kg) in [(1, 72.7), (2, 73.1), (4, 74.0)] {
        db.execute(
            "INSERT INTO weights (day, kg, logged_at_ms) VALUES (?1, ?2, 0)",
            rusqlite::params![today().plus_days(-back).to_string(), kg],
        )
        .unwrap();
    }
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Records")?;
    app.wait_for("text:/3 weight-only days · 74.0 → 72.7 kg/")?;
    assert!(!app.shows("label:/^Body metrics, /"));
    app.press("label:/Show daily records$/")?;
    app.wait_for("label:/Collapse daily records$/")?;
    app.press("label:/^Body metrics, .*72.7 kg$/")?;
    app.wait_for("text:Details")?;
    app.press("label:Back")?;
    app.press("label:/Collapse daily records$/")?;
    assert!(!app.shows("label:/^Body metrics, /"));
    app.press("text:Body")?;
    assert!(!app.shows("label:/Show daily records$/"));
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
            "INSERT INTO garmin_days (day, body, fetched_at_ms) VALUES (?1, ?2, 0)",
            rusqlite::params![
                day.to_string(),
                json!({"day": day.to_string(), "steps": steps, "sleep_seconds": sleep}).to_string()
            ],
        )
        .unwrap();
    }
    drop(db);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Records")?;
    // Consecutive body-only days collapse in All view.
    app.wait_for("text:/2 body-only days/")?;

    // Body filter expands both days, showing weight + composition and Garmin rows.
    app.press("Body")?;
    app.wait_for("label:Weight, 70.0 kg")?;
    app.wait_for(&format!("label:/^Garmin, {d1}, /"))?;
    app.wait_for(&format!("label:/^Garmin, {d2}, /"))?;

    // Tapping a weight row with composition opens body overview (showing muscle/water).
    app.press("label:Weight, 70.0 kg")?;
    app.wait_for("text:76.9%")?;
    app.press("label:Back")?;

    // Tapping a historical Garmin row opens the day-parameterized Garmin sheet.
    app.press(&format!("label:/^Garmin, {d2}, /"))?;
    app.wait_for("text:6,500")?;
    app.press("label:Next day")?;
    app.wait_for("text:9,200")?;
    app.press("label:Close")?;

    // With weight chip narrows to days with a weigh-in while preserving that day's Garmin.
    app.press("With weight")?;
    app.wait_for_gone(&format!("label:/^Garmin, {d2}, /"), GONE)?;
    app.wait_for("label:Weight, 70.0 kg")?;
    app.wait_for(&format!("label:/^Garmin, {d1}, /"))?;

    // Jump calendar allows picking a Garmin-only day.
    app.press("label:Go to a day")?;
    app.wait_for("text:Go to a day")?;
    let months_back = (today.0.year() as i32 * 12 + today.0.month() as i32)
        - (d2.0.year() as i32 * 12 + d2.0.month() as i32);
    for _ in 0..months_back {
        app.press("label:Previous month")?;
    }
    app.press(&format!("id:date-{d2}"))?;
    app.press("text:/^Choose /")?;
    app.wait_for_gone("text:Go to a day", GONE)?;
    app.wait_for(&format!("label:/^Garmin, {d2}, /"))?;
    Ok(())
}

#[test]
fn dense_day_recycles_meal_rows_and_opens_the_scrolled_record() -> Result<(), String> {
    use nsh_core::geometry::Points;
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
    app.press("label:Records")?;
    app.press("text:Meals")?;
    app.wait_for("label:Lunch 47, 300 kcal")?;
    assert!(!app.shows("label:Lunch 0, 300 kcal"));
    app.scroll("text:Meals", Points(5000.0))?;
    app.wait_for("label:Lunch 0, 300 kcal")?;
    assert!(!app.shows("label:Lunch 47, 300 kcal"));
    app.press("label:Lunch 0, 300 kcal")?;
    app.wait_for("text:Nutrition")?;
    app.wait_for("text:Pasta 0")?;
    Ok(())
}

#[test]
fn showing_earlier_adds_days_to_the_filtered_timeline() -> Result<(), String> {
    use nsh_core::geometry::Points;
    let (mut app, _) = start(pasta_every_day(23), None);
    app.press("label:Records")?;
    app.press("text:Meals")?;
    app.scroll("text:Meals", Points(5000.0))?;
    let last = format!("text:{}", long_date(today().plus_days(-22)));
    assert!(!app.shows(&last));
    let timeline_id = |app: &Headless| {
        app.screen()
            .layout_nodes()
            .into_iter()
            .find(|n| n.test_id.as_deref() == Some("records-timeline") && !n.hidden)
            .unwrap()
            .id
    };
    let before = timeline_id(&app);
    app.press("text:Show earlier")?;
    assert_eq!(
        timeline_id(&app),
        before,
        "new sticky boundaries reconcile the same list"
    );
    app.scroll("text:Meals", Points(800.0))?;
    app.wait_for(&last)?;
    assert!(!app.shows("text:Show earlier"));
    Ok(())
}

#[test]
fn records_empty_state_opens_unified_conversation() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.press("label:Records")?;
    app.wait_for("Nothing recorded yet")?;
    app.press("text:New entry")?;
    app.wait_for("Start with a sentence")?;
    Ok(())
}

#[test]
fn tapping_spent_today_opens_todays_transactions_in_records() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), pasta_today(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    repository::save(
        &db,
        &journal::spend(
            Entry {
                id: "coffee".into(),
                at: today().0.at(9, 30, 0, 0),
                payee: "Coffee".into(),
                note: String::new(),
                source: Source::Manual,
            },
            &cash,
            &defaults::expense("餐饮"),
            3_500,
        )
        .unwrap(),
    )
    .unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("label:Spent today, ¥35.00")?;
    app.press("label:Spent today, ¥35.00")?;
    app.wait_for("text:All days")?;
    app.wait_for("text:Coffee")?;
    assert!(!app.shows("text:Tomato pasta"));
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
    app.press("label:Records")?;
    app.press("label:/^Lunch payment, −¥48.00/")?;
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
    app.press("task-sheet >> text:Tomato pasta")?;
    app.wait_for("task-sheet >> text:Nutrition")?;
    app.press("task-sheet >> text:Lunch payment")?;
    app.wait_for("task-sheet >> text:Details")?;
    assert!(!app.shows("label:Amount"));
    assert_eq!(repository::transactions(&db).unwrap(), [transaction]);
    assert_eq!(stored_meals(dir.path()).len(), 1);
    Ok(())
}

/// The actual header cell (not a duplicate overlay) stays mounted while
/// dense entries recycle, and the next section replaces it.
#[test]
fn continuous_records_retains_one_sticky_header_and_anchor_through_filter_changes()
-> Result<(), String> {
    use nsh_core::geometry::{Points, Size};
    let template = decode_meals(&pasta_today()[0].1).remove(0);
    let day = today();
    let meals: Vec<_> = [day, day.plus_days(-1), day.plus_days(-2)]
        .into_iter()
        .enumerate()
        .flat_map(|(d, day)| {
            let template = template.clone();
            (0..48).map(move |i| Meal {
                id: format!("sticky-{d}-{i}"),
                title: Some(format!("Day {d} lunch {i}")),
                day,
                logged_at_ms: template.logged_at_ms + i * 1000,
                ..template.clone()
            })
        })
        .collect();
    let (mut app, _) = start(meal_entries(&meals), None);
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.press("label:Records")?;
    app.press("text:Meals")?;
    let list_id = |app: &Headless| {
        app.screen()
            .layout_nodes()
            .into_iter()
            .find(|node| node.test_id.as_deref() == Some("records-timeline") && !node.hidden)
            .map(|node| node.id)
    };
    let headers = |app: &Headless, day: Day| {
        let id = format!("records-day-{day}");
        app.screen()
            .layout_nodes()
            .into_iter()
            .filter(|node| node.test_id.as_deref() == Some(id.as_str()) && !node.hidden)
            .collect::<Vec<_>>()
    };
    assert_eq!(headers(&app, day).len(), 1);
    let header_id = headers(&app, day)[0].id;
    let id = list_id(&app).unwrap();
    app.scroll("id:records-scroll", Points(1450.0))?;
    assert!(!app.shows("label:Day 0 lunch 47, 300 kcal"));
    let retained = headers(&app, day);
    assert_eq!(
        retained.len(),
        1,
        "only one header cell for the active section"
    );
    assert_eq!(retained[0].id, header_id);
    assert!(
        retained[0].bounds.origin.y.0 < 0.0,
        "natural position is past the viewport"
    );
    assert_eq!(list_id(&app), Some(id));

    app.scroll("id:records-scroll", Points(4000.0))?;
    assert_eq!(
        headers(&app, day.plus_days(-1)).len(),
        1,
        "the next section is mounted"
    );
    // NSH also keeps the immediately preceding sticky cell ready for a
    // reverse scroll; it is pushed out of the visible viewport, not a copy.
    assert_eq!(headers(&app, day).len(), 1);
    app.scroll("id:records-scroll", Points(10000.0))?;
    assert_eq!(headers(&app, day.plus_days(-2)).len(), 1);
    assert!(
        headers(&app, day).is_empty(),
        "older non-neighbor cells recycle"
    );
    assert_eq!(list_id(&app), Some(id));
    // The first Back resets the active filter; its structural update keeps
    // the same keyed native timeline node and does not navigate Today.
    app.back()?;
    assert_eq!(list_id(&app), Some(id));
    app.wait_for("label:Records")?;
    app.back()?;
    app.wait_for("text:Intake")?;
    Ok(())
}

#[test]
fn records_back_closes_search_then_focus_then_filter_before_today() -> Result<(), String> {
    let (mut app, _) = start(pasta_every_day(3), None);
    app.press("label:Records")?;
    app.press("text:Meals")?;
    app.press("label:Search records")?;
    app.type_text("id:records-search-input", "pasta")?;
    app.back()?;
    // NSH may first close a visible soft keyboard. A second Back closes
    // search if the actual field is still shown.
    if app.screen().matches("id:records-search-input")? {
        app.back()?;
    }
    app.wait_for_gone("id:records-search-input", GONE)?;
    app.wait_for("text:Meals")?;
    app.press("label:Go to a day")?;
    app.wait_for("text:Go to a day")?;
    app.press(&format!("id:date-{}", today().plus_days(-1)))?;
    app.press("text:/^Choose /")?;
    app.wait_for("text:All days")?;
    app.back()?;
    app.wait_for_gone("text:All days", GONE)?;
    app.wait_for("text:Meals")?;
    // Calendar focus reset to All by its existing contract, so the next
    // Back on the normal timeline returns to Today.
    app.press("text:Meals")?;
    app.back()?;
    app.wait_for("text:All")?;
    app.back()?;
    app.wait_for("text:Intake")?;
    Ok(())
}

#[test]
fn sticky_day_band_wraps_all_exact_totals_and_body_actions_at_large_text() -> Result<(), String> {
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
        "INSERT INTO garmin_days VALUES(?1,?2,1)",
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
    app.press("label:Records")?;
    app.wait_for("text:Spending ¥123,456,789.00")?;
    app.wait_for("text:Spending HKD 123,456,789.00")?;
    app.wait_for("text:Spending USD 123,456,789.00")?;
    app.wait_for("label:/^Body metrics, .*70.0 kg$/")?;
    app.wait_for("label:/^Garmin, /")?;
    let nodes = app.screen().layout_nodes();
    let id = format!("records-day-{day}");
    let band = nodes
        .iter()
        .find(|n| n.test_id.as_deref() == Some(id.as_str()))
        .expect("day band");
    assert!(band.bounds.size.width.0 <= 360.5);
    let mut descendants = std::collections::HashSet::from([band.id]);
    for node in &nodes {
        if descendants.contains(&node.parent) {
            descendants.insert(node.id);
            assert!(
                node.bounds.origin.x.0 >= band.bounds.origin.x.0 - 0.5
                    && node.bounds.origin.x.0 + node.bounds.size.width.0
                        <= band.bounds.origin.x.0 + band.bounds.size.width.0 + 0.5,
                "day-band child overlaps screen: {:?}",
                node
            );
        }
    }
    Ok(())
}
