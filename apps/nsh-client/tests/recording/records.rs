//! Default extension records, with exact native record editors and details.
//! Date navigation and draft pinning are covered separately
//! in extension_domain_effects.
use crate::common;
use common::*;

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
    app.press_ready("id:record-edit")?;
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
    app.wait_for("label:Day details (1)")?;
    let kept = stored_meals(dir.path());
    let rice = kept
        .iter()
        .find(|m| m["foods"][0]["name"] == "Rice")
        .unwrap();
    assert_eq!(rice["day"], yesterday.to_string());

    app.press_ready("label:Records")?;
    app.wait_for("id:extension-action-record-0 >> text:300 kcal")?;
    app.wait_for(&format!(
        "id:extension-timeline-day-{yesterday} >> text:/Yesterday$/"
    ))?;
    app.wait_for("id:extension-action-record-1 >> text:260 kcal")?;
    app.wait_for("Rice")?;
    // A single meal keeps its own amount, not a second copy in the date band.
    app.wait_for("label:/Rice.*260 kcal/")?;
    assert!(!app.shows("text:Meals 260 kcal"));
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
    app.wait_for("label:Records calendar · Records: 3")?;
    app.press_ready("label:Record type: Body")?;
    app.wait_for("text:70.0 kg")?;
    record(&mut app, "text:70.0 kg")?;
    app.wait_for("text:76.9%")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:Records calendar · Records: 3")?;
    app.press_ready("id:extension-action-toggle-filters")?;
    app.press_ready("text:Days with a weigh-in")?;
    app.wait_for("label:Records calendar · Records: 2")?;
    assert!(!app.shows("text:6,500 steps"));
    app.press_ready("text:Days with a weigh-in")?;
    app.wait_for("label:Records calendar · Records: 3")?;
    action(&mut app, "toggle-filters")?;
    action(&mut app, "open-calendar")?;
    if d2.0.month() != today.0.month() {
        app.press_ready("label:Previous month")?;
    }
    app.press_ready(&format!("id:date-{d2}"))?;
    app.wait_for("id:extension-action-clear-record-filters")?;
    action(&mut app, "record-0")?;
    app.wait_for("text:6,500")?;
    // A phone without Garmin Health still opens an exact read-only receipt.
    // Clearing the anchor returns to the complete timeline.
    app.press_ready("label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    action(&mut app, "clear-record-filters")?;
    action(&mut app, "toggle-filters")?;
    action(&mut app, "body-garmin")?;
    action(&mut app, "toggle-filters")?;
    app.wait_for("text:9,200 steps")?;
    action(&mut app, "record-0")?;
    app.wait_for("text:9,200")?;
    app.press_ready("label:Close")?;
    Ok(())
}

#[test]
fn dense_day_scrolls_continuously_into_older_history_and_opens_exact_record() -> Result<(), String>
{
    use nsh_core::geometry::Points;
    let template = decode_meals(&pasta_today()[0].1).remove(0);
    let mut meals = (0..48)
        .map(|i| {
            let mut meal = template.clone();
            meal.id = format!("meal-{i}");
            meal.title = Some(format!("Lunch {i}"));
            meal.foods[0].name = format!("Pasta {i}");
            meal.logged_at_ms += i * 1000;
            meal
        })
        .collect::<Vec<_>>();
    let mut older = template.clone();
    older.id = "older-meal".into();
    older.title = Some("Older lunch".into());
    older.foods[0].name = "Older pasta".into();
    older.day = older.day.plus_days(-90);
    older.logged_at_ms -= 90 * 86_400_000;
    meals.push(older);
    let (mut app, _) = start(vec![("fixture.meals".into(), encode_meals(&meals))], None);
    app.press_ready("label:Records")?;
    app.wait_for("label:Records calendar · Records: 49")?;
    app.press_ready("label:Record type: Meal")?;
    app.wait_for("Lunch 47")?;
    let day_band = format!("id:extension-timeline-day-{}", template.day);
    app.wait_for(&day_band)?;
    let screen = app.screen();
    let first = screen
        .layout("id:extension-action-record-0")?
        .expect("first record");
    let next = screen
        .layout("id:extension-action-record-1")?
        .expect("second record");
    assert!(
        (first.bounds.origin.x.0 - next.bounds.origin.x.0).abs() <= 0.5
            && (first.bounds.origin.y.0 + first.bounds.size.height.0 - next.bounds.origin.y.0)
                .abs()
                <= 0.5,
        "continuous timeline rail: {first:?}, {next:?}"
    );
    assert!(!app.shows("Lunch 0"));
    assert!(!app.screen().matches("id:extension-action-records-next")?);

    // Scroll the existing pane, not a pagination control. A dense day spans
    // several native pages and the older date lies outside the old 30-day range.
    let mut checked_middle = false;
    for _ in 0..28 {
        let screen = app.screen();
        let dock = screen.layout("id:floating-dock-bar")?;
        if screen
            .layout("id:extension-action-record-48")?
            .is_some_and(|row| {
                !row.clipped
                    && dock.as_ref().is_none_or(|dock| {
                        row.bounds.origin.y.0 + row.bounds.size.height.0 <= dock.bounds.origin.y.0
                    })
            })
        {
            break;
        }
        app.scroll("id:pane-records", Points(340.0))?;
        if app.shows("Lunch 20") {
            assert_eq!(
                app.screen().count(&day_band)?,
                1,
                "one heading across batches"
            );
            checked_middle = true;
        }
    }
    assert!(checked_middle, "scroll traversed the dense day");
    app.wait_for("Older lunch")?;
    assert!(
        app.screen()
            .layout("id:extension-action-record-0")?
            .is_none_or(|row| row.clipped),
        "the first record should be outside the viewport"
    );
    // The title's actions and the filters stay on screen, one above the other.
    let mut below = 0.0;
    for id in ["extension-action-toggle-filters", "records-kind-strip"] {
        let pinned = app.screen().layout(&format!("id:{id}"))?.unwrap();
        assert!(!pinned.clipped, "{id} scrolled away");
        assert!(pinned.bounds.origin.y.0 >= below, "{id} is covered");
        below = pinned.bounds.origin.y.0 + pinned.bounds.size.height.0;
    }
    record(&mut app, "Older lunch")?;
    app.wait_for("text:Nutrition")?;
    app.wait_for("text:Older pasta")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_until("reading position restored", GONE, |screen| {
        screen
            .layout("id:extension-action-record-48")
            .is_ok_and(|row| row.is_some_and(|row| !row.clipped))
    })?;

    // Re-tapping the tab returns to the top without a date/page reset.
    app.press_ready("label:Records")?;
    app.wait_until("return to latest", GONE, |screen| {
        screen
            .layout("id:extension-action-record-0")
            .is_ok_and(|row| row.is_some_and(|row| !row.clipped))
    })?;
    action(&mut app, "toggle-filters")?;
    assert!(!app.shows("id:extension-action-period-30"));
    action(&mut app, "toggle-record-period")?;
    app.wait_for("id:extension-action-period-month")?;
    assert!(!app.shows("id:extension-action-period-30"));
    action(&mut app, "period-custom")?;
    action(&mut app, "period-30")?;
    action(&mut app, "apply-filters")?;
    action(&mut app, "toggle-filters")?;
    app.wait_for("label:Records calendar · Records: 48")?;
    app.type_ready("label:Search records", "Older lunch")?;
    app.wait_for("text:No records match this range and filters.")?;
    action(&mut app, "toggle-record-period")?;
    action(&mut app, "period-all")?;
    action(&mut app, "apply-filters")?;
    app.wait_for("label:Records calendar · Records: 1")?;
    app.wait_for("Older lunch")?;
    assert!(!app.shows("Lunch 47"));
    Ok(())
}

#[test]
fn records_empty_state_opens_unified_conversation() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.press_ready("label:Records")?;
    app.wait_for("text:No records yet")?;
    assert!(!app.shows("text:No records match this range and filters."));
    action(&mut app, "new-entry")?;
    app.wait_for("What can I help with?")?;
    Ok(())
}

#[test]
fn meal_and_money_detail_sheets_require_confirmation_and_report_only_the_linked_share()
-> Result<(), String> {
    use navi_finance::{
        account::{Account, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    use common::provider::{Provider, Reply, send};
    let provider = Provider::new(vec![
        Reply::Tool(
            "cost",
            "summarize_health",
            json!({"period":"week","dining_currency":"CNY"}),
        ),
        Reply::Text("One meal shared between two diners."),
    ]);
    let mut seed = pasta_today();
    let meal = decode_meals(&seed[0].1).remove(0);
    seed.extend(provider.account());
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
    use nsh_core::{Points, Size};
    let viewport = Size::new(Points(390.0), Points(844.0));
    app.set_viewport(viewport)?;
    app.press_ready("label:Records")?;
    record(&mut app, "Lunch payment")?;
    app.wait_for("task-sheet >> text:Spending")?;
    assert!(!app.shows("task-sheet >> text:Tomato pasta"));
    assert!(!app.shows("label:Amount"));
    let detail = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|n| n.test_id.as_deref() == Some("task-sheet"))
        .unwrap();
    assert!(
        (detail.bounds.origin.y.0 + detail.bounds.size.height.0 - viewport.height.0).abs() <= 1.0,
        "read-only details use the screen without reserving a keyboard: {:?}",
        detail.bounds
    );
    app.press_ready("id:record-more")?;
    app.press_sheet_action("text:Choose a meal")?;
    app.press_ready("task-sheet >> text:Tomato pasta")?;
    app.wait_for("task-sheet >> text:Nutrition")?;
    app.press_ready("id:record-more")?;
    app.press_sheet_action("text:Choose a payment")?;
    app.press_ready("task-sheet >> text:Lunch payment")?;
    app.wait_for("task-sheet >> text:Spending")?;
    assert!(!app.shows("label:Amount"));
    let linked = || {
        db.query_row("SELECT count(*) FROM meal_payments", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    assert_eq!(linked(), 0);
    app.press_ready("id:record-more")?;
    app.press_sheet_action("text:Choose a meal")?;
    app.press_sheet_action("label:Previous day")?;
    app.wait_for("task-sheet >> text:No unlinked meals on this date.")?;
    app.press_sheet_action("label:Next day")?;
    app.press_sheet_action("text:Link meal")?;
    app.press_sheet_action("label:One more diner")?;
    assert_eq!(linked(), 0);
    app.press_sheet_action("text:Confirm link")?;
    app.wait_for("task-sheet >> text:Linked meals")?;
    app.wait_for("task-sheet >> text:/2 diners · Meal share ¥24[.]00/")?;
    assert_eq!(linked(), 1);
    assert_eq!(repository::transactions(&db).unwrap(), [transaction]);
    assert_eq!(stored_meals(dir.path()).len(), 1);
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Records")?;
    app.wait_for("id:records-timeline >> text:Lunch payment")?;
    app.wait_for("id:records-timeline >> text:Tomato pasta")?;
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "How much did my linked meals cost this week?")?;
    app.wait_for("One meal shared between two diners.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let requests = provider.requests();
    let message = requests[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["tool_call_id"] == "cost")
        .unwrap();
    let body = message["content"].as_str().unwrap();
    let result: Value = serde_json::from_str(body).unwrap();
    assert_eq!(
        result["dining"]["periods"]["current"]["all"]["minor"],
        "2400"
    );
    assert_eq!(
        result["dining"]["periods"]["days"][0]["day"],
        meal.day.to_string()
    );
    assert!(!body.contains("Lunch payment") && !body.contains("Tomato pasta"));
    Ok(())
}

#[test]
fn day_outside_provider_window_keeps_empty_selection_and_steps_between_recorded_dates()
-> Result<(), String> {
    use common::provider::{Provider, Reply, send};
    use navi_finance::{
        account::{Account, defaults},
        journal, repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let selected = today().plus_days(-4000);
    let cash = Account::parse("资产:Wallet").unwrap();
    for (offset, name) in [(-2, "Earlier lunch"), (3, "Later dinner")] {
        let transaction = journal::spend(
            journal::Entry {
                id: format!("archived-{offset}"),
                at: selected.plus_days(offset).0.at(9, 0, 0, 0),
                payee: name.into(),
                note: String::new(),
                source: journal::Source::Manual,
            },
            &cash,
            &defaults::other_expense(),
            3150,
        )
        .unwrap();
        repository::save(&db, &transaction).unwrap();
    }
    drop(db);
    let provider = Provider::new(vec![
        Reply::Tool(
            "open-day",
            "prepare_actions",
            json!({"actions":[{"name":"records.day","day":selected}]}),
        ),
        Reply::Text("Open the selected day."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Show that day.")?;
    app.wait_for("text:Open the selected day.")?;
    app.press_ready(&format!("text:Records for date · {selected}"))?;
    app.wait_for("id:native-records-day")?;
    assert!(!app.shows("text:Earlier lunch") && !app.shows("text:Later dinner"));
    app.press_ready("label:Previous day")?;
    app.wait_for("text:Earlier lunch")?;
    assert!(!app.screen().enabled("label:Previous day")?);
    app.press_ready("label:Next day")?;
    app.wait_for("text:Later dinner")?;
    assert!(!app.shows("text:Earlier lunch"));
    assert!(!app.screen().enabled("label:Next day")?);
    app.press_ready("label:Back")?;
    app.wait_for("label:Message")?;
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
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,70.0,1)",
        [day.to_string()],
    )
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
    // The day band shows the relevant totals for the selected record type.
    for (filter, labels) in [
        (
            None,
            &[
                "text:Net spent ¥123,456,789.00",
                "text:Net spent HK$123,456,789.00",
                "text:Net spent US$123,456,789.00",
            ][..],
        ),
        (
            Some("label:Record type: Body"),
            &["text:Weight 70 kg", "text:Garmin data"][..],
        ),
    ] {
        if let Some(selector) = filter {
            app.press_ready(selector)?;
        }
        for &label in labels {
            app.wait_for(label)?;
            let layout = app.screen().layout(label)?.expect("exact total layout");
            assert!(
                layout.bounds.origin.x.0 >= 15.0
                    && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 345.0,
                "{label}: {layout:?}"
            );
        }
    }
    Ok(())
}

#[test]
fn deleting_and_restoring_a_meal_preserves_the_other_timeline_cells() -> Result<(), String> {
    let mut meals = Vec::new();
    for index in 0..4 {
        let mut meal = food_meal(
            &format!("Rice{index}"),
            250.,
            Nutrients::new(130., 0., 0., 0.),
        );
        meal.logged_at_ms -= 60_000 * index;
        meals.push(meal);
    }
    let (mut app, _) = start(meal_entries(&meals), None);
    app.press_ready("label:Records")?;
    let last = "id:records-timeline >> text:Rice3";
    app.wait_for(last)?;
    let remaining = |app: &Headless| {
        [0, 1, 2].map(|n| {
            app.screen()
                .id(&format!("id:records-timeline >> text:Rice{n}"))
                .unwrap()
        })
    };
    let before = remaining(&app);
    tab::press(&mut app, "pane-records", last)?;
    app.wait_for("text:Nutrition")?;
    app.press_ready("id:record-more")?;
    app.press_sheet_action("label:Delete meal")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for_gone(last, GONE)?;
    assert_eq!(remaining(&app), before);
    app.press_ready("Undo")?;
    app.wait_for(last)?;
    assert_eq!(remaining(&app), before);
    Ok(())
}
