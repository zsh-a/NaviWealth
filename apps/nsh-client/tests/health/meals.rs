//! Meal logging: from a photo with consent, editing saved records, recent
//! foods, and the meals' storage. Favorites are in `favorites.rs`.

use crate::common;

use common::{provider::*, *};

#[test]
fn an_empty_day_explains_what_to_do() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.wait_for("text:Start with your first record")?;
    assert!(app.screen().enabled("text:Set up model")?);
    assert!(app.screen().enabled("text:Import statement")?);
    assert!(!app.shows("text:Start recording"));
    assert!(app.screen().enabled("text:Quick expense")?);
    Ok(())
}

#[test]
fn logging_without_an_account_explains_the_setup() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("Set up model")?;
    assert!(app.picks().is_empty());
    Ok(())
}

#[test]
fn saved_meal_counts_toward_today_and_slot_can_be_edited() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let seed = meal_entries(&[food_meal(
        "Rice",
        250.0,
        Nutrients::new(130.0, 0.0, 0.0, 0.0),
    )]);
    let (mut app, _) = start_in(Some(dir.path()), seed, None);
    meals_today(&mut app, 1)?;
    app.wait_for("text:325 kcal")?;
    app.wait_for("Rice")?;
    app.set_viewport(nsh_core::Size::new(
        nsh_core::Points(360.0),
        nsh_core::Points(640.0),
    ))?;
    app.set_environment("large text", |e| e.font_scale = 1.3)?;
    tab::press(&mut app, "pane-today", "text:Rice")?;
    app.wait_for("task-sheet >> text:/^Breakfast · /")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("Edit meal")?;
    assert!(!app.screen().enabled("text:/^Save meal/")?);
    app.press_ready("text:Dinner")?;
    assert!(app.screen().enabled("text:/^Save meal/")?);
    app.press_ready("text:Breakfast")?;
    assert!(!app.screen().enabled("text:/^Save meal/")?);
    app.press_ready("text:Dinner")?;
    app.press_ready("text:/^Save meal/")?;
    app.wait_for_gone("text:/^Save meal/", GONE)?;
    app.wait_for("id:extension-action-nutrition-details")?;
    app.wait_for_gone("Edit meal", GONE)?;
    // Saving returns to the original reading receipt, not the tab.
    app.wait_for("task-sheet >> text:/^Dinner · /")?;
    assert_eq!(stored_meals(dir.path())[0]["slot"], "dinner");
    Ok(())
}

#[test]
fn a_photo_is_sent_only_after_consent_and_becomes_editable_foods() -> Result<(), String> {
    use nsh_testing::DialogAnswer;
    let mut meal = meal_record();
    meal["images"] = json!([1]);
    let model = Provider::new(vec![propose(vec![meal])]);
    let dir = tempfile::tempdir().unwrap();
    let mut settings = model.account();
    settings.retain(|(key, _)| key != "nw.1.assistant.access");
    let (mut app, _) = start_in(Some(dir.path()), settings, None);
    app.press_ready("label:Personal Agent")?;
    attach_photo(&mut app)?;
    app.on_dialog(|dialog| {
        assert!(dialog.title.as_deref().is_some_and(|s| s.contains("Send")));
        DialogAnswer::Press("Cancel".into())
    });
    app.press_ready("label:Send message")?;
    assert!(
        model.requests().is_empty(),
        "nothing is sent before consent"
    );
    app.on_dialog(|_| DialogAnswer::Press("Agree and send".into()));
    app.press_ready("label:Send message")?;
    wait_card(&mut app)?;
    app.wait_for("text:White rice")?;
    let requests = model.requests();
    assert_eq!(requests.len(), 1);
    let images: Vec<_> = requests[0]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["content"].as_array())
        .flatten()
        .filter(|part| part["type"] == "image_url")
        .collect();
    assert_eq!(images.len(), 1);
    assert!(
        images[0]["image_url"]["url"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;")
    );
    app.wait_for("text:637 kcal")?;
    assert!(stored_meals(dir.path()).is_empty());
    app.press_ready("text:Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    app.press_ready("label:Back")?;
    meals_today(&mut app, 1)?;
    app.wait_for("text:Beef noodle soup")?;
    let saved = stored_meals(dir.path());
    assert!(stored_cover(dir.path(), "meal", saved[0]["id"].as_str().unwrap()).is_some());
    assert_eq!(
        saved[0]["prompt_version"],
        naviwealth_app::features::capture::model::PROMPT_VERSION
    );
    // Records renders the saved local image without exposing its file to TSX.
    app.press_ready("label:Records")?;
    app.wait_for("id:record-photo-frame")?;
    let frame = app
        .screen()
        .layout("id:record-photo-frame")?
        .unwrap()
        .bounds;
    app.wait_for("id:extension-record-photo")?;
    // Hiding the timeline releases its image lease. A warm return must
    // reacquire the pixels without moving the row.
    app.press_ready("label:Assets")?;
    app.wait_for("id:native-assets-overview")?;
    app.press_ready("label:Records")?;
    app.wait_for("id:extension-record-photo")?;
    assert_eq!(
        app.screen()
            .layout("id:extension-record-photo")?
            .unwrap()
            .bounds,
        frame
    );
    app.press_ready("id:extension-action-record-0")?;
    app.wait_for("task-sheet >> label:Photo 1/1")?;
    picks_a_photo(&mut app);
    app.press_ready("task-sheet >> label:Edit photos")?;
    app.press_ready("task-sheet >> text:Add photos")?;
    app.wait_for("task-sheet >> label:Photo 2/2")?;
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for("id:record-more")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for("label:Photo 2/2")?;
    assert_eq!(model.requests().len(), 1, "local additions stay local");
    Ok(())
}

#[test]
fn declining_consent_sends_nothing() -> Result<(), String> {
    let model = Provider::new(Vec::new());
    let mut settings = model.account();
    settings.retain(|(key, _)| key != "nw.1.assistant.access");
    let (mut app, _) = start(settings, None);
    app.press_ready("label:Personal Agent")?;
    attach_photo(&mut app)?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Cancel".into()));
    app.press_ready("label:Send message")?;
    assert!(model.requests().is_empty());
    app.wait_for("label:Remove photo")?;
    assert!(app.screen().enabled("label:Send message")?);
    Ok(())
}

#[test]
fn a_rejected_key_shows_a_safe_retry_diagnostic() -> Result<(), String> {
    let model = Provider::new(vec![Reply::HttpError(401)]);
    let (mut app, _) = start(model.account(), None);
    app.press_ready("label:Personal Agent")?;
    attach_photo(&mut app)?;
    app.press_ready("label:Send message")?;
    app.wait_for("text:Retry")?;
    app.wait_for("text:/assistant_authentication/")?;
    assert!(!app.shows("private fixture diagnostics"));
    assert!(!app.shows("Enter manually"));
    Ok(())
}

#[test]
fn a_failed_whole_body_fetch_is_not_automatically_replayed() -> Result<(), String> {
    let model = Provider::new(vec![Reply::Disconnect]);
    let (mut app, _) = start(model.account(), None);
    app.press_ready("label:Personal Agent")?;
    attach_photo(&mut app)?;
    app.press_ready("label:Send message")?;
    app.wait_for("text:Retry")?;
    assert_eq!(model.requests().len(), 1);
    settle();
    assert_eq!(model.requests().len(), 1);
    Ok(())
}

#[test]
fn today_row_delete_requires_confirmation_and_can_be_undone() -> Result<(), String> {
    use nsh_testing::DialogAnswer;
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), pasta_today(), None);
    let row = "id:extension-action-latest-record";
    let delete = "id:extension-action-record-delete";
    app.wait_for(row)?;
    app.on_dialog(|dialog| {
        assert_eq!(dialog.title.as_deref(), Some("Delete meal"));
        DialogAnswer::Press("Cancel".into())
    });
    app.long_press(row)?;
    app.press_ready(delete)?;
    app.wait_for_gone(delete, GONE)?;
    assert_eq!(stored_meals(dir.path()).len(), 1);
    app.on_dialog(|_| DialogAnswer::Press("Delete meal".into()));
    app.long_press(row)?;
    app.press_ready(delete)?;
    app.wait_for("Meal deleted")?;
    assert!(stored_meals(dir.path()).is_empty());
    app.press_ready("Undo")?;
    app.wait_for(row)?;
    assert_eq!(stored_meals(dir.path()).len(), 1);
    Ok(())
}

#[test]
fn deleting_a_meal_can_be_undone() -> Result<(), String> {
    let meal = Meal {
        id: "m1".into(),
        day: today(),
        occurrence: Default::default(),
        logged_at_ms: jiff::Timestamp::now().as_millisecond(),
        slot: MealSlot::Lunch,
        title: Some("Tomato pasta".into()),
        foods: vec![Food {
            id: 7,
            name: "Pasta".into(),
            grams: 200.0,
            per_100g: Nutrients::new(150.0, 5.0, 30.0, 1.0),
            source: FoodSource::Manual,
            confidence: None,
            estimated_grams: None,
        }],
        model: None,
        prompt_version: None,
        extension_origin: None,
    };
    let (mut app, _) = start(
        vec![("fixture.meals".to_owned(), encode_meals(&[meal]))],
        None,
    );
    app.wait_for("text:300 kcal")?;
    app.press_ready("Tomato pasta")?;
    app.wait_for("text:Nutrition")?;
    app.press_ready("id:record-more")?;
    app.press_sheet_action("label:Delete meal")?;
    app.wait_for("Meal deleted")?;
    app.wait_for("text:Start with your first record")?;
    app.press_ready("Undo")?;
    app.wait_for("Tomato pasta")?;
    app.wait_for_gone("Meal deleted", GONE)?;
    Ok(())
}

#[test]
fn a_recent_food_fills_an_added_food_in_a_saved_meal() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut seed = decode_meals(&pasta_today()[0].1);
    seed.push(food_meal(
        "Rice",
        250.0,
        Nutrients::new(130.0, 0.0, 0.0, 0.0),
    ));
    let (mut app, _) = start_in(Some(dir.path()), meal_entries(&seed), None);
    open_meal_editor(&mut app, "Rice")?;
    app.press_ready("Add food")?;
    app.wait_for("Recent")?;
    app.press_ready("text:Pasta")?;
    app.press_ready("Done")?;
    app.press_ready("text:/^Save meal/")?;
    app.wait_for_gone("text:/^Save meal/", GONE)?;
    app.wait_for("id:extension-action-nutrition-details")?;
    app.wait_for("text:925 kcal")?;
    let kept = stored_meals(dir.path());
    let rice = kept.iter().find(|m| m["id"] == "fixture-Rice").unwrap();
    let pasta = kept.iter().find(|m| m["id"] == "m1").unwrap();
    assert_eq!(rice["foods"][1]["grams"], 300.0);
    assert_eq!(
        rice["foods"][1]["source"], pasta["foods"][0]["source"],
        "an unchanged recent food keeps its catalog source"
    );
    Ok(())
}

#[test]
fn the_api_key_is_kept_apart_from_the_settings() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^AI models, /")?;
    app.type_ready("text:Paste your key", "sk-ant-secret")?;
    // A credential becomes active only through Save.
    app.press_ready("Save")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:/^AI models, Anthropic · /")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:Personal Agent")?;
    let entries = storage.entries();
    let settings = saved_preferences(dir.path()).to_string();
    let value: Value = serde_json::from_str(&settings).unwrap();
    let profile = value["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|profile| profile["id"] == value["active_model"])
        .unwrap();
    let slot = format!(
        "nw.1.secret.model-key.{}.{}",
        profile["id"].as_str().unwrap(),
        profile["credential_revision"].as_str().unwrap()
    );
    assert_eq!(
        entries.get(&slot).map(String::as_str),
        Some("sk-ant-secret")
    );
    assert!(settings.contains("claude-opus-5-5"));
    assert!(
        !settings.contains("sk-ant-secret"),
        "the key never sits with the settings"
    );
    Ok(())
}

#[test]
fn a_food_without_nutrition_is_not_saved_as_zero() -> Result<(), String> {
    let (mut app, _) = start(pasta_today(), None);
    open_meal_editor(&mut app, "Tomato pasta")?;
    app.press_ready("Add food")?;
    app.wait_for("text:e.g. Beef noodle soup")?;
    app.type_ready("text:e.g. Beef noodle soup", "Tea")?;
    app.type_ready("label:Amount eaten", "300")?;
    app.press_ready("Done")?;
    app.wait_for("Check the values per 100 g.")?;
    assert!(app.shows("Add food"), "the editor stays open");
    app.type_ready("label:Energy", "1")?;
    app.press_ready("Done")?;
    app.wait_for("text:Tea")?;
    assert!(app.screen().enabled("text:/^Save meal/")?);
    Ok(())
}

#[test]
fn more_nutrition_edits_save_and_persist() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let seed = meal_entries(&[food_meal(
        "Oats",
        100.0,
        Nutrients::new(379.0, 13.2, 67.7, 6.5),
    )]);
    let (mut app, _) = start_in(Some(dir.path()), seed, None);
    open_meal_editor(&mut app, "Oats")?;
    app.press_ready("text:Oats")?;
    app.press_ready("text:More nutrition")?;
    app.type_ready("label:Fiber", "10.1")?;
    app.on_dialog(|dialog| {
        assert_eq!(dialog.title.as_deref(), Some("Discard unsaved changes?"));
        nsh_testing::DialogAnswer::Press("Keep editing".into())
    });
    app.press_ready("task-header >> label:Close")?;
    app.wait_for("label:Fiber")?;
    app.type_ready("label:Sugars", "1")?;
    app.type_ready("label:Sodium", "6")?;
    app.type_ready("label:Sat. fat", "1.1")?;
    app.press_ready("Done")?;
    app.wait_for("text:Fiber 10 g · Sugars 1 g · Sodium 6 mg · Sat. fat 1.1 g")?;
    app.press_ready("text:/^Save meal/")?;
    app.wait_for_gone("text:/^Save meal/", GONE)?;
    app.wait_for("id:extension-action-nutrition-details")?;
    let kept = stored_meals(dir.path());
    let extra = &kept[0]["foods"][0]["per_100g"]["extra"];
    assert_eq!(extra["fiber"], 10.1);
    assert_eq!(extra["sugars"], 1.0);
    assert_eq!(extra["sodium"], 0.006, "the sodium was typed in mg");
    assert_eq!(extra["sat_fat"], 1.1);
    Ok(())
}

#[test]
fn portions_keep_one_selected_factor_when_grams_round_to_the_same_value() -> Result<(), String> {
    let mut seed = pasta_today();
    let mut meals = decode_meals(&seed[0].1);
    meals[0].foods[0].grams = 2.0;
    meals[0].foods[0].estimated_grams = Some(2.0);
    seed[0].1 = encode_meals(&meals);
    let (mut app, _) = start(seed, None);
    app.set_viewport(nsh_core::Size::new(
        nsh_core::Points(320.0),
        nsh_core::Points(640.0),
    ))?;
    tab::press(&mut app, "pane-today", "Tomato pasta")?;
    app.press_ready("id:record-edit")?;
    app.press_ready("text:Pasta")?;
    app.wait_for("text:1×")?;
    assert!(
        app.screen().accessibility_state("role:button[1×]")?.pressed
            == Some(nsh_core::Checked::True)
    );
    app.press_ready("text:¾×")?;
    assert!(
        app.screen().accessibility_state("role:button[¾×]")?.pressed
            == Some(nsh_core::Checked::True)
    );
    assert!(
        app.screen().accessibility_state("role:button[1×]")?.pressed
            == Some(nsh_core::Checked::False)
    );
    app.press_ready("text:2×")?;
    assert_eq!(app.screen().input_text("label:Amount eaten")?, Some("4"));
    app.clear_ready("label:Amount eaten")?;
    app.type_ready("label:Amount eaten", "7")?;
    assert!(
        app.screen().accessibility_state("role:button[2×]")?.pressed
            == Some(nsh_core::Checked::False)
    );
    Ok(())
}

#[test]
fn a_meal_with_more_nutrition_shows_its_sums_and_editor() -> Result<(), String> {
    // 200 g of pasta whose per-100 g extras are fibre 3, sugars 1,
    // sodium 0.005 g and saturated fat 0.2 g.
    let meal = Meal {
        id: "m1".into(),
        day: today(),
        occurrence: Default::default(),
        logged_at_ms: jiff::Timestamp::now().as_millisecond(),
        slot: MealSlot::Lunch,
        title: Some("Tomato pasta".into()),
        foods: vec![Food {
            id: 7,
            name: "Pasta".into(),
            grams: 200.0,
            per_100g: Nutrients::new(150.0, 5.0, 30.0, 1.0).with_extra(ExtraNutrients {
                fiber: 3.0,
                sugars: 1.0,
                sodium: 0.005,
                sat_fat: 0.2,
            }),
            source: FoodSource::Manual,
            confidence: None,
            estimated_grams: None,
        }],
        model: None,
        prompt_version: None,
        extension_origin: None,
    };
    let (mut app, _) = start(
        vec![("fixture.meals".to_owned(), encode_meals(&[meal]))],
        None,
    );
    app.wait_for("text:300 kcal")?;
    app.press_ready("Tomato pasta")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("Edit meal")?;
    app.wait_for("text:Fiber 6 g · Sugars 2 g · Sodium 10 mg · Sat. fat 0.4 g")?;
    app.press_ready("text:Pasta")?;
    app.wait_for("More nutrition")?;
    // The editor's own preview counts the eaten 200 g, same numbers.
    app.wait_for("text:200 g · 300 kcal")?;
    Ok(())
}

#[test]
fn settings_goals_share_the_explicit_save_sheets() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Body profile & goals, /")?;
    app.press_ready("label:/^Daily calorie goal, /")?;
    app.type_ready("label:Daily calorie goal", "1800")?;
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("label:/^Goal weight, /")?;
    app.type_ready("label:Goal weight", "66")?;
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("label:Back")?;
    app.wait_for("label:/^Body profile & goals, .*1800 kcal.*66 kg/")?;
    app.press_ready("label:Monthly budget")?;
    app.type_ready("label:Monthly budget", "4500")?;
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:/^Monthly budget, .*4,500.00/")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:Personal Agent")?;
    let settings = saved_preferences(dir.path()).to_string();
    assert!(settings.contains("1800"), "the goal is kept: {settings}");
    assert!(!app.shows("text:Save"));
    Ok(())
}

#[test]
fn body_profile_saves_in_its_own_page_and_shows_only_completion_in_settings() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Body profile & goals, Incomplete/")?;
    app.wait_for("label:Height")?;
    app.type_ready("label:Height", "170")?;
    app.type_ready("label:Birth date", "1991-11-19")?;
    app.press_ready("Male")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:/^Body profile & goals, Complete/")?;
    assert!(!app.shows("text:170 cm"));
    app.press_ready("label:/^Body profile & goals, Complete/")?;
    app.wait_for("label:Height")?;
    assert_eq!(app.screen().input_text("label:Height")?, Some("170"));
    assert_eq!(
        app.screen().input_text("label:Birth date")?,
        Some("1991-11-19")
    );
    assert!(!app.shows("label:Age"));
    let saved: Value = saved_preferences(dir.path());
    assert_eq!(saved["birth_date"], "1991-11-19");
    assert!(saved.get("age_years").is_none());
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Body profile & goals, Complete/")?;
    assert_eq!(
        app.screen().input_text("label:Birth date")?,
        Some("1991-11-19")
    );
    Ok(())
}

#[test]
fn body_profile_validates_and_clears_birth_date() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        vec![(
            "fixture.settings".into(),
            json!({"height_cm":170,"sex":"male"}).to_string(),
        )],
        None,
    );
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Body profile & goals, Incomplete/")?;
    assert_eq!(app.screen().input_text("label:Birth date")?, Some(""));
    let original = saved_preferences(dir.path());
    for invalid in [
        "1991-02-29",
        "2030-01-01",
        "2025-01-01",
        "1800-01-01",
        "not a date",
    ] {
        app.clear_ready("label:Birth date")?;
        app.type_ready("label:Birth date", invalid)?;
        app.wait_for("text:/^Enter a real birth date/")?;
        assert_eq!(
            saved_preferences(dir.path()),
            original,
            "invalid: {invalid}"
        );
    }
    app.clear_ready("label:Birth date")?;
    app.type_ready("label:Birth date", "2000-02-29")?;
    let saved: Value = saved_preferences(dir.path());
    assert_eq!(saved["birth_date"], "2000-02-29");
    assert!(saved.get("age_years").is_none());
    let saved_raw = saved_preferences(dir.path());
    app.type_ready("label:Birth date", "-bad")?;
    app.wait_for("text:/^Enter a real birth date/")?;
    assert_eq!(saved_preferences(dir.path()), saved_raw);
    app.clear_ready("label:Birth date")?;
    let saved: Value = saved_preferences(dir.path());
    assert!(saved.get("birth_date").is_none());
    assert!(
        saved.get("age_years").is_none(),
        "clearing DOB cannot revive stale age"
    );
    Ok(())
}

#[test]
fn body_profile_malformed_birth_date_does_not_discard_other_settings() -> Result<(), String> {
    let (mut app, _) = start(
        vec![(
            "fixture.settings".into(),
            json!({"height_cm":170,"sex":"male","birth_date":"1991-02-29"}).to_string(),
        )],
        None,
    );
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Body profile & goals, Incomplete/")?;
    assert_eq!(app.screen().input_text("label:Height")?, Some("170"));
    assert_eq!(app.screen().input_text("label:Birth date")?, Some(""));
    Ok(())
}

#[test]
fn body_profile_age_advances_at_the_local_birthday_after_resume() -> Result<(), String> {
    use nsh_core::{platform::Lifecycle, time::Clock};
    naviwealth_app::disable_live_market_data();
    let original = json!({"height_cm":170,"sex":"male","birth_date":"1991-11-19"}).to_string();
    let storage = MemoryStorage::new(vec![("fixture.settings".into(), original.clone())]);
    let at: jiff::Timestamp = "2026-11-18T15:59:00Z".parse().unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(at.as_second() as u64);
    let mut config = mixed_config();
    let dir = tempfile::tempdir().unwrap();
    config.data_dir = Some(dir.path().to_owned());
    config.storage = Some(storage);
    config.clock = Clock::manual(now);
    let mut app = Headless::start(config).unwrap();
    app.set_environment("Shanghai", |e| {
        e.locale_settings.time_zone = nsh_core::platform::TimeZone::parse("Asia/Shanghai").unwrap()
    })?;
    app.set_environment("background", |e| e.lifecycle = Lifecycle::Background)?;
    app.set_environment("resume", |e| e.lifecycle = Lifecycle::Active)?;
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Body profile & goals, Complete/")?;
    app.wait_for("text:Age 34")?;
    let original = saved_preferences(dir.path());
    app.set_environment("background", |e| e.lifecycle = Lifecycle::Background)?;
    app.set_system_time(now + Duration::from_secs(60))?;
    app.set_environment("resume", |e| e.lifecycle = Lifecycle::Active)?;
    app.wait_for("text:Age 35")?;
    assert_eq!(
        saved_preferences(dir.path()),
        original,
        "age is derived, not rewritten"
    );
    Ok(())
}

#[test]
fn body_profile_birth_date_copy_and_calendar_are_available_in_chinese() -> Result<(), String> {
    use nsh_core::platform::{Locale, LocaleSettings};
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let locale = Locale::parse("zh-CN").unwrap();
    app.set_environment("Chinese", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
    })?;
    app.press_ready("label:设置")?;
    app.press_ready("label:/^身体资料与健康目标, 资料待补全/")?;
    app.wait_for("label:出生日期")?;
    app.press_ready("label:选择出生日期")?;
    app.press_ready("task-sheet >> label:关闭")?;
    app.wait_for_gone("task-sheet", GONE)?;
    assert!(
        saved_preferences(dir.path()).is_null(),
        "opening the calendar must not save a date"
    );
    app.type_ready("label:出生日期", "2000-02-29")?;
    app.wait_for("text:/^\\d+ 岁$/")?;
    app.press_ready("label:选择出生日期")?;
    app.press_ready("id:date-2000-02-28")?;
    let saved: Value = saved_preferences(dir.path());
    assert_eq!(saved["birth_date"], "2000-02-29");
    app.press_ready("text:选择 2000年2月28日")?;
    app.wait_for_gone("text:选择 2000年2月28日", GONE)?;
    let saved: Value = saved_preferences(dir.path());
    assert_eq!(saved["birth_date"], "2000-02-28");
    Ok(())
}

#[test]
fn failed_meal_edit_preserves_the_editor_and_can_be_retried() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let seed = meal_entries(&[food_meal(
        "Rice",
        250.0,
        Nutrients::new(130.0, 0.0, 0.0, 0.0),
    )]);
    let (mut app, _) = start_in(Some(dir.path()), seed, None);
    let before = stored_meals(dir.path());
    let dialogs = storage_dialogs(&mut app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch("CREATE TRIGGER reject_meal BEFORE INSERT ON meals BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
    open_meal_editor(&mut app, "Rice")?;
    app.press_ready("text:Rice")?;
    app.clear_ready("label:Amount eaten")?;
    app.type_ready("label:Amount eaten", "300")?;
    app.press_ready("Done")?;
    app.press_ready("text:/^Save meal/")?;
    assert_eq!(dialogs.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert_eq!(stored_meals(dir.path()), before);
    app.wait_for("text:Rice")?;
    assert!(app.screen().enabled("text:/^Save meal/")?);
    db.execute_batch("DROP TRIGGER reject_meal").unwrap();
    app.press_ready("text:/^Save meal/")?;
    app.wait_for_gone("text:/^Save meal/", GONE)?;
    app.wait_for("id:extension-action-nutrition-details")?;
    assert_eq!(stored_meals(dir.path())[0]["foods"][0]["grams"], 300.0);
    Ok(())
}

#[test]
fn failed_delete_keeps_the_meal_and_failed_undo_offers_retry() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), pasta_today(), None);
    let dialogs = storage_dialogs(&mut app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch("CREATE TRIGGER reject_delete BEFORE DELETE ON meals BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
    app.press_ready("Tomato pasta")?;
    app.press_ready("id:record-more")?;
    app.press_sheet_action("label:Delete meal")?;
    assert_eq!(dialogs.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert_eq!(stored_meals(dir.path()).len(), 1);
    app.press_ready("id:task-header >> label:Back")?;
    app.wait_for("text:Nutrition")?;
    db.execute_batch("DROP TRIGGER reject_delete; CREATE TRIGGER reject_undo BEFORE INSERT ON meals BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
    app.press_ready("id:record-more")?;
    app.press_sheet_action("label:Delete meal")?;
    app.wait_for("Meal deleted")?;
    assert!(stored_meals(dir.path()).is_empty());
    app.set_viewport(nsh_core::Size::new(
        nsh_core::Points(360.0),
        nsh_core::Points(640.0),
    ))?;
    app.set_environment("large text", |e| e.font_scale = 1.3)?;
    app.press_ready("Undo")?;
    app.wait_for("Could not save changes. Check device storage and try again.")?;
    for label in [
        "Could not save changes. Check device storage and try again.",
        "Try again",
    ] {
        let nodes = app.screen().layout_nodes();
        let node = nodes
            .iter()
            .find(|node| {
                !node.hidden
                    && node
                        .text
                        .as_ref()
                        .is_some_and(|text| text.text.text.as_str() == label)
            })
            .expect("toast copy and recovery action are mounted");
        assert!(
            node.bounds.origin.x.0 >= 16.0
                && node.bounds.origin.x.0 + node.bounds.size.width.0 <= 344.0,
            "toast text must fit the narrow viewport: {node:?}"
        );
    }
    assert!(stored_meals(dir.path()).is_empty());
    db.execute_batch("DROP TRIGGER reject_undo").unwrap();
    app.press_ready("Try again")?;
    app.wait_for("Tomato pasta")?;
    assert_eq!(stored_meals(dir.path()).len(), 1);
    Ok(())
}

#[test]
fn unreadable_health_records_block_startup_without_sweeping_photos() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), pasta_today(), None);
    drop(app);
    let folder = database_in(dir.path()).parent().unwrap().join("photos-v1");
    std::fs::create_dir_all(&folder).unwrap();
    let photo = folder.join("kept.jpg");
    std::fs::write(&photo, b"recoverable photo").unwrap();
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute("UPDATE meals SET body='{}'", []).unwrap();
    drop(db);
    let mut config = mixed_config();
    config.storage = Some(MemoryStorage::new(Vec::new()));
    config.data_dir = Some(dir.path().to_owned());
    let mut app = Headless::start(config).unwrap();
    app.wait_for("Local data unavailable")?;
    app.wait(Duration::from_millis(100))?;
    assert!(
        photo.exists(),
        "a failed load must not classify photos as orphans"
    );
    Ok(())
}
