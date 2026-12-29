//! Deterministic owner flows through the real tool loop, editor and repositories.
use crate::common::{provider::*, *};
use navi_finance::repository;

fn versions(c: &rusqlite::Connection) -> Vec<Value> {
    c.prepare("SELECT body FROM personal_goal_versions ORDER BY goal_id,revision")
        .unwrap()
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|body| serde_json::from_str(&body.unwrap()).unwrap())
        .collect()
}

#[test]
fn goals_edit_confirm_pause_and_resume_without_replaying_tools() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![
        Reply::Tool(
            "new",
            "propose_goals",
            json!({"goals":[
                {"reading":{"metric":"nutrition.protein"},"kind":"minimum","cycle":"day","target":"130"},
                {"reading":{"metric":"finance.spending","currency":"CNY"},"kind":"limit","cycle":"month","target":"1500"},
                {"reading":{"metric":"body.weight"},"kind":"reach","cycle":"once","target":"63","initial":"66.3"}
            ]}),
        ),
        Reply::Tool("read", "read_goals", json!({})),
        Reply::Tool(
            "pause",
            "propose_goals",
            json!({"goals":[{"id":"monthly-budget","state":"paused"}]}),
        ),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let budget = || repository::monthly_budget(&c).unwrap();
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Track protein, my budget and my weight")?;
    app.wait_for("id:goal-confirm")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(versions(&c).is_empty());
    assert_eq!(budget(), None);
    app.press_ready("id:goal-proposal-0")?;
    app.wait_for("id:goal-save")?;
    let disabled = |app: &Headless| -> Result<bool, String> {
        Ok(app
            .screen()
            .accessibility(Some("id:goal-save"))?
            .unwrap()
            .disabled)
    };
    assert!(disabled(&app)?);
    app.press_ready("id:goal-dates")?;
    app.press_ready("task-sheet >> label:Start")?;
    app.wait_for("task-header >> label:Back")?;
    assert_eq!(app.screen().count("task-sheet")?, 1);
    app.press_ready("task-body-scroll >> text:Today")?;
    app.press_ready("task-header >> label:Back")?;
    app.wait_for_gone("task-actions >> text:/^Choose /", GONE)?;
    assert!(disabled(&app)?);
    app.clear_ready("id:goal-value")?;
    app.type_ready("id:goal-value", "99999")?;
    app.wait_for("text:Enter 0.1–10000 g")?;
    assert!(disabled(&app)?);
    app.clear_ready("id:goal-value")?;
    app.type_ready("id:goal-value", "130.0")?;
    app.wait_for_gone("text:Enter 0.1–10000 g", GONE)?;
    assert!(disabled(&app)?);
    app.clear_ready("id:goal-value")?;
    app.type_ready("id:goal-value", "135.5")?;
    assert!(!disabled(&app)?);
    app.press_ready("id:goal-save")?;
    app.wait_for("text:/135.5 g/")?;
    app.wait_for("text:Starting point 66.3 kg")?;
    app.press_ready("id:goal-remove-2")?;
    app.wait_for_gone("id:goal-remove-2", GONE)?;
    assert!(versions(&c).is_empty());
    drop(app);

    let (mut app, storage) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    app.press_ready("id:goal-confirm")?;
    app.wait_for("text:Goals saved")?;
    assert_eq!(model.requests().len(), 1);
    assert_eq!(budget(), Some(150_000));
    assert_eq!(versions(&c).len(), 2);
    assert_eq!(versions(&c)[0]["plan"]["value"], 1355);
    send(&mut app, "Pause the monthly budget goal")?;
    app.wait_for("id:goal-confirm")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(versions(&c).len(), 2);
    app.press_ready("id:goal-confirm")?;
    app.wait_for_gone("id:goal-confirm", GONE)?;
    assert_eq!(versions(&c)[2]["plan"]["state"], "paused");
    assert_eq!(budget(), Some(150_000));
    app.wait_for("id:goal-undo")?;
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-goals")?;
    app.wait_for("text:My goals")?;
    app.wait_for("text:Paused")?;
    app.wait_for("text:/135.5 g/")?;
    assert_eq!(model.requests().len(), 3);
    Ok(())
}

#[test]
fn undo_goals_restores_linked_settings_as_one_change() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![Reply::Tool(
        "goal",
        "propose_goals",
        json!({"goals":[
            {"reading":{"metric":"finance.spending","currency":"CNY"},"kind":"limit","cycle":"month","target":"1800.50"},
            {"reading":{"metric":"nutrition.protein"},"kind":"minimum","cycle":"day","target":"130"}
        ]}),
    )]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Add two targets")?;
    app.press_ready("id:goal-confirm")?;
    app.wait_for("id:goal-undo")?;
    assert_eq!(repository::monthly_budget(&c).unwrap(), Some(180_050));
    app.press_ready("id:goal-undo")?;
    app.wait_for("text:Goal changes undone")?;
    assert_eq!(repository::monthly_budget(&c).unwrap(), None);
    assert!(versions(&c).is_empty());
    assert_eq!(model.requests().len(), 1);
    Ok(())
}

#[test]
fn saved_metric_blocks_recompute_locally_and_keep_the_transcript_frozen() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let pay = |value| {
        let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
        let entry = Entry {
            id: "lunch".into(),
            at: today().0.at(12, 30, 0, 0),
            payee: "Canteen".into(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(entry, &cash, &defaults::expense("餐饮"), value).unwrap(),
        )
        .unwrap();
    };
    pay(1845);
    repository::set_monthly_budget(&db, Some(150000)).unwrap();
    let model = Provider::new(vec![
        Reply::Tool(
            "view",
            "compose_view",
            json!({
                "title":"My meals","period":{"kind":"rolling_days","days":7},"blocks":[
                    {"kind":"metrics","readings":[{"metric":"finance.spending","currency":"CNY","expense_category":"支出:餐饮"}],"style":"trend"},
                    {"kind":"metrics","readings":[{"metric":"nutrition.protein"},{"metric":"body.weight"}]},
                    {"kind":"progress","goal_id":"monthly-budget"},
                    {"kind":"metrics","readings":[{"metric":"activity.frequency","event":{"extension":"missing","tracker":"gone"}}]}
                ]
            }),
        ),
        Reply::Text("Meals: {{a.current}}. Limit: {{c.target}}."),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Show my meal costs and targets.")?;
    app.wait_for("id:view-trend")?;
    app.wait_for("id:view-progress")?;
    app.wait_for("text:Source unavailable")?;
    app.wait_for("text:/Meals: .*18.45.*Limit: .*1,500/")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("id:pin-view")?;
    app.wait_for("text:Unpin from Today")?;
    app.press_ready("id:save-view-proposal")?;
    app.wait_for_gone("id:save-view-proposal", GONE)?;
    app.press_ready("id:open-live-view")?;
    app.wait_for_gone("id:save-live-view", GONE)?;
    let stored: String = db
        .query_row(
            "SELECT json_extract(body,'$.saved_views') FROM assistant_workspaces
         WHERE json_array_length(body,'$.saved_views')=1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        stored.contains("finance.spending")
            && !stored.contains("1845")
            && !stored.contains("150000")
    );
    drop(app);
    pay(2399);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.wait_for("id:today-view >> text:/23.99/")?;
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-views")?;
    app.press_ready("id:saved-view")?;
    app.wait_for("id:live-view >> text:/23.99/")?;
    app.press_ready("id:view-period")?;
    app.press_ready("text:This month")?;
    app.wait_for("id:save-live-view")?;
    app.press_ready("id:live-view-menu")?;
    app.press_ready("id:edit-view")?;
    app.press_ready("id:view-category")?;
    app.press_ready("role:option[All]")?;
    app.on_dialog(|dialog| {
        let preview = format!("{dialog:?}");
        assert!(preview.contains("Trend") && preview.contains("CNY"));
        assert!(preview.contains("This month") && preview.contains("Last 7 days"));
        nsh_testing::DialogAnswer::Press("Replace".into())
    });
    app.press_ready("id:save-live-view")?;
    app.wait_for_gone("id:save-live-view", GONE)?;
    let workspace: String = db
        .query_row(
            "SELECT body FROM assistant_workspaces WHERE json_array_length(body,'$.saved_views')=1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let workspace: Value = serde_json::from_str(&workspace).unwrap();
    let saved = &workspace["saved_views"][0];
    assert_eq!(saved["period"]["kind"], "current_month");
    assert_eq!(saved, &workspace["today_view"]);
    assert!(
        saved["blocks"][0]["readings"][0]
            .get("expense_category")
            .is_none()
    );
    // Editing the saved definition is isolated from the visible report.
    app.press_ready("id:live-view-menu")?;
    app.press_ready("id:edit-view")?;
    app.clear_ready("id:view-name")?;
    app.wait_for("text:Enter a name of 1–60 characters.")?;
    app.wait_for("text:My meals")?;
    app.type_ready("id:view-name", "Lunch")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Keep editing".into()));
    app.back()?;
    assert_eq!(app.screen().input_text("id:view-name")?, Some("Lunch"));
    app.on_dialog(|d| panic!("Renaming must not ask to replace an unchanged report: {d:?}"));
    app.press_ready("id:save-live-view")?;
    app.wait_for_gone("id:view-name", GONE)?;
    app.wait_for("text:Lunch")?;
    let names = || {
        db.query_row(
            "SELECT json_array_length(body,'$.saved_views'),
                    json_extract(body,'$.saved_views[0].title'),
                    json_extract(body,'$.today_view.title')
               FROM assistant_workspaces WHERE json_array_length(body,'$.saved_views')>0",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )
        .unwrap()
    };
    assert_eq!(names(), (1, "Lunch".into(), "Lunch".into()));
    app.press_ready("id:live-view-menu")?;
    app.press_ready("id:save-view-as")?;
    app.type_ready("id:view-name", "Lunch")?;
    app.wait_for("text:That name is taken. Choose another.")?;
    app.type_ready("id:view-name", " copy")?;
    app.press_ready("id:save-live-view")?;
    app.wait_for_gone("id:view-name", GONE)?;
    assert_eq!(names(), (2, "Lunch copy".into(), "Lunch".into()));
    app.press_ready("id:view-day")?;
    app.wait_for("text:Canteen")?;
    assert_eq!(model.requests().len(), 2);
    let history = records(dir.path(), "assistant_sessions");
    let board = history[0]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|m| m["exhibit"].get("View"))
        .unwrap();
    assert_eq!(
        board["snapshots"][0]["metrics"][0]["point"]["value"],
        "1845"
    );
    drop(app);

    // Switching services keeps the owner's local pin but does not include
    // a view, its readings or a previous assistant reply in a new request.
    let second = Provider::new(vec![Reply::Text("Hello again.")]);
    let (mut app, _) = start_in(Some(dir.path()), second.account(), None);
    app.wait_for("id:today-view >> text:/23.99/")?;
    assert!(second.requests().is_empty());
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Hello")?;
    app.wait_for("text:Hello again.")?;
    let request = second.requests()[0]["messages"].to_string();
    for private in ["My meals", "Meals:", "18.45", "23.99", "Canteen"] {
        assert!(!request.contains(private));
    }
    assert_eq!(model.requests().len(), 2);
    Ok(())
}

fn visits(n: i32) -> Vec<navi_health::meal::Meal> {
    (1..=n)
        .map(|i| {
            let mut meal = food_meal(
                "Rice",
                if i == 6 { 110. } else { 150. },
                Nutrients::new(130., 2., 28., 0.),
            );
            meal.id = format!("rice-{i}");
            meal.day = today().plus_days(-i);
            meal.slot = MealSlot::Lunch;
            meal.foods[0].estimated_grams = Some(110.);
            meal.foods[0].source = navi_health::nutrition::FoodSource::Estimate;
            meal
        })
        .collect()
}

fn afternoon() -> nsh_core::time::Clock {
    afternoon_on(today())
}

fn afternoon_on(day: Day) -> nsh_core::time::Clock {
    let t: jiff::Timestamp = format!("{day}T15:15:00Z").parse().unwrap();
    nsh_core::time::Clock::manual(
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(t.as_second() as u64),
    )
}

#[test]
fn backfilled_meals_preview_each_day_once_against_its_own_target() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let first: Day = "2026-12-12".parse().unwrap();
    let next = first.plus_days(1);
    let meal = |day: Day, slot: &str, grams: u32| {
        json!({"kind":"meal","day":day,"slot":slot,"meal":{"title":"Rice","foods":[
            {"name":"Rice","grams":grams,"per_100g":{"kcal":130,"protein":2,"carbs":28,"fat":0}}
        ]}})
    };
    let model = Provider::new(vec![
        Reply::Tool(
            "start",
            "propose_goals",
            json!({"goals":[{"reading":{"metric":"nutrition.protein"},"kind":"minimum","cycle":"day","target":"130"}]}),
        ),
        Reply::Tool(
            "batch",
            "propose_record",
            proposal(vec![
                meal(first, "lunch", 100),
                meal(first, "dinner", 150),
                meal(next, "lunch", 200),
            ]),
        ),
    ]);
    let (mut app, storage) =
        start_in_with_clock(Some(dir.path()), model.account(), None, afternoon_on(first));
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Track 130 g of protein daily")?;
    app.press_ready("id:goal-confirm")?;
    app.wait_for("text:Goals saved")?;
    drop(app);
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
        afternoon_on(next),
    );
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-goals")?;
    app.press_ready("text:Protein")?;
    app.press_ready("id:goal-edit")?;
    app.clear_ready("id:goal-value")?;
    app.type_ready("id:goal-value", "120")?;
    app.press_ready("id:goal-save")?;
    app.wait_for("text:/120 g/")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Log rice for yesterday's lunch and dinner and today's lunch",
    )?;
    app.wait_for("text:After saving · Dec 12 · Protein 5 g / 130 g")?;
    app.wait_for("text:After saving · Dec 13 · Protein 4 g / 120 g")?;
    assert!(stored_meals(dir.path()).is_empty());
    Ok(())
}

#[test]
fn lunch_gap_is_local_and_withdrawn_by_the_confirmed_meal() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![
        Reply::Tool("read", "read_insights", json!({"kind":"missing_meal"})),
        Reply::Tool(
            "lunch",
            "propose_record",
            json!({"text":"Lunch","records":[
                {"kind":"meal","day":today(),"slot":"lunch","meal":{"title":"Rice","foods":[
                    {"name":"Rice","grams":145,"per_100g":{"kcal":130,"protein":2,"carbs":28,"fat":0}}
                ]}}
            ]}),
        ),
    ]);
    let mut entries = model.account();
    entries.extend(meal_entries(&visits(4)));
    let (mut app, storage) = start_in_with_clock(Some(dir.path()), entries, None, afternoon());
    app.wait_for("text:Lunch · Add a meal?")?;
    assert!(model.requests().is_empty());
    app.press_ready("id:today-insight")?;
    app.wait_for("label:Message")?;
    assert!(
        app.screen()
            .input_text("label:Message")?
            .unwrap()
            .contains("Lunch")
    );
    app.type_ready("label:Message", "Rice")?;
    app.press_ready("label:Send message")?;
    app.wait_for("text:Review before saving")?;
    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    let read = requests[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["tool_call_id"] == "read")
        .unwrap();
    let result: Value = serde_json::from_str(read["content"].as_str().unwrap()).unwrap();
    assert_eq!(result["insights"].as_array().unwrap().len(), 1);
    assert_eq!(result["insights"][0]["next"]["related"]["kind"], "meal");
    app.press_ready("text:Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    app.press_ready("label:Back")?;
    app.wait_for_gone("text:Lunch · Add a meal?", GONE)?;
    assert_eq!(stored_meals(dir.path()).len(), 5);
    drop(app);
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
        afternoon(),
    );
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-insights")?;
    app.wait_for("id:insight-profile")?;
    assert!(!app.shows("text:Lunch · Add a meal?"));
    assert_eq!(model.requests().len(), 2);
    Ok(())
}

#[test]
fn dismissed_meal_gap_is_not_replayed_after_restart() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![]);
    let mut entries = model.account();
    entries.extend(meal_entries(&visits(4)));
    let (mut app, storage) = start_in_with_clock(Some(dir.path()), entries, None, afternoon());
    app.press_ready("id:today-insight-options")?;
    app.press_ready("text:Feedback")?;
    app.press_ready("id:insight-ignore")?;
    app.wait_for_gone("text:Lunch · Add a meal?", GONE)?;
    drop(app);
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
        afternoon(),
    );
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-insights")?;
    app.wait_for("id:insight-profile")?;
    assert!(!app.shows("text:Lunch · Add a meal?"));
    assert!(model.requests().is_empty());
    Ok(())
}

fn linked_visits(dir: &std::path::Path) {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
    };
    let meals = visits(6);
    let (app, _) = start_in(Some(dir), meal_entries(&meals), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir)).unwrap();
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    for meal in &meals {
        let id = format!("pay-{}", meal.id);
        let entry = Entry {
            id: id.clone(),
            at: meal.day.0.at(12, 30, 0, 0),
            payee: "Canteen".into(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(entry, &cash, &defaults::expense("餐饮"), 1800).unwrap(),
        )
        .unwrap();
        db.execute("INSERT INTO dining_bills VALUES(?1,1,0)", [&id])
            .unwrap();
        db.execute("INSERT INTO meal_payments VALUES(?1,?2)", [&meal.id, &id])
            .unwrap();
    }
}

#[test]
fn repeated_corrections_stay_local_until_the_owner_accepts_edited_memory() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    linked_visits(dir.path());
    let (mut app, storage) = start_in(Some(dir.path()), vec![], None);
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-insights")?;
    app.wait_for("id:review-portion >> text:Canteen · Rice 150 g")?;
    app.press_ready("id:review-portion")?;
    app.wait_for("text:/Rice to 150 g on 5 of your last 6 visits to Canteen/")?;
    app.wait_for("text:/110 g → 150 g/")?;
    assert!(records(dir.path(), "assistant_memories").is_empty());
    app.clear_ready("id:portion-memory-text")?;
    app.type_ready(
        "id:portion-memory-text",
        "At Canteen my rice portion is 150 g, unless weighed.",
    )?;
    app.press_ready("id:save-portion-memory")?;
    app.wait_for_gone("id:portion-suggestion", GONE)?;
    let memories = records(dir.path(), "assistant_memories");
    assert_eq!(memories.len(), 1);
    assert_eq!(
        memories[0]["text"],
        "At Canteen my rice portion is 150 g, unless weighed."
    );
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-insights")?;
    app.wait_for("id:insight-profile")?;
    assert!(!app.shows("id:portion-suggestion"));
    assert_eq!(records(dir.path(), "assistant_memories"), memories);
    Ok(())
}

#[test]
fn stale_native_target_rolls_back_other_goals_and_keeps_card_pending() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![Reply::Tool(
        "targets",
        "propose_goals",
        json!({"goals":[
            {"reading":{"metric":"nutrition.protein"},"kind":"minimum","cycle":"day","target":"130"},
            {"reading":{"metric":"finance.spending","currency":"CNY"},"kind":"limit","cycle":"month","target":"1800"}
        ]}),
    )]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Set my nutrition and spending goals")?;
    app.wait_for("id:goal-confirm")?;
    app.wait_for_gone("text:Stop", GONE)?;
    repository::set_monthly_budget(&c, Some(175_000)).unwrap();
    app.press_ready("id:goal-confirm")?;
    app.wait_for("text:This goal has changed. Reopen it to review.")?;
    assert!(versions(&c).is_empty());
    assert_eq!(repository::monthly_budget(&c).unwrap(), Some(175_000));
    let status = || {
        c.query_row("SELECT status FROM assistant_edit_receipts", [], |r| {
            r.get::<_, String>(0)
        })
        .unwrap()
    };
    assert_eq!(status(), "pending");
    app.press_ready("id:goal-discard")?;
    app.wait_for_gone("id:goal-confirm", GONE)?;
    assert_eq!(status(), "dismissed");
    Ok(())
}

#[test]
fn allocation_changes_share_the_asset_provider_and_rebalance_as_a_unit() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let targets = |us: &str, cn: &str| {
        let target = |name: &str, weight: &str| {
            json!({
                "reading":{"metric":"portfolio.allocation","allocation":{"dimension":"market","key":name}},
                "kind":"range","cycle":"day","target":weight,"upper":weight
            })
        };
        json!({"goals":[target("us_stock",us),target("cn_a",cn)]})
    };
    let model = Provider::new(vec![
        Reply::Tool("allocate", "propose_goals", targets("20", "80")),
        Reply::Tool("rebalance", "propose_goals", targets("40.5", "59.5")),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let weights = || {
        let raw: String = c
            .query_row(
                "SELECT body FROM ext_storage WHERE ext='asset-overview'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        serde_json::from_str::<Value>(&raw).unwrap()["allocation-targets-market"].clone()
    };
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Set the allocation")?;
    app.press_ready("id:goal-confirm")?;
    app.wait_for("id:goal-undo")?;
    assert_eq!(weights(), json!({"us_stock":200,"cn_a":800}));
    send(&mut app, "Rebalance both targets")?;
    app.press_ready("id:goal-confirm")?;
    app.wait_for_gone("id:goal-confirm", GONE)?;
    assert_eq!(weights(), json!({"us_stock":405,"cn_a":595}));
    app.press_ready("id:goal-undo")?;
    app.wait_for("text:Goal changes undone")?;
    assert_eq!(weights(), json!({"us_stock":200,"cn_a":800}));
    Ok(())
}

#[test]
fn meal_reminder_takes_over_only_after_separate_consent() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![]);
    let mut entries = model.account();
    entries.extend(meal_entries(&visits(4)));
    let (mut app, _) = start_in_with_clock(Some(dir.path()), entries, None, afternoon());
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let count = || {
        c.query_row("SELECT count(*) FROM reminders", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    app.press_ready("id:today-insight-options")?;
    let conversation = records(dir.path(), "assistant_sessions");
    app.press_ready("id:remind-missing-meal")?;
    app.wait_for("id:reminder-confirm")?;
    assert_eq!(count(), 0);
    app.press_ready("id:reminder-confirm")?;
    app.wait_for("text:Reminder is on")?;
    app.wait_for_gone("id:reminder-preview", GONE)?;
    app.wait_for_gone("text:Lunch · Add a meal?", GONE)?;
    assert_eq!(records(dir.path(), "assistant_sessions"), conversation);
    assert_eq!(count(), 1);
    let rule: String = c
        .query_row("SELECT rule FROM reminders", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&rule).unwrap()["condition"]["value"]["slot"],
        "lunch"
    );
    assert!(model.requests().is_empty());
    Ok(())
}

#[test]
fn pausing_a_goal_withdraws_its_pending_notification() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    repository::set_monthly_budget(&db, Some(10000)).unwrap();
    repository::save(
        &db,
        &journal::spend(
            Entry {
                id: "t".into(),
                at: today().0.at(10, 10, 0, 0),
                payee: "Store".into(),
                source: Source::Manual,
                note: String::new(),
            },
            &cash,
            &defaults::expense("购物"),
            15000,
        )
        .unwrap(),
    )
    .unwrap();
    let model = Provider::new(vec![Reply::Tool(
        "pause",
        "propose_goals",
        json!({"goals":[{"id":"monthly-budget","state":"paused"}]}),
    )]);
    let (mut app, _) = start_in_with_clock(Some(dir.path()), model.account(), None, afternoon());
    let scheduled = || {
        db.query_row(
            "SELECT count(*) FROM reminder_events WHERE state='planned'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-goals")?;
    app.press_ready("id:goal-row")?;
    app.press_ready("id:goal-reminder")?;
    app.wait_for("id:reminder-confirm")?;
    assert_eq!(scheduled(), 0);
    app.press_ready("id:reminder-confirm")?;
    app.wait_for("text:Reminder is on")?;
    app.wait_until("only a known day can be scheduled", GONE, |_| {
        scheduled() == 1
    })?;
    assert!(model.requests().is_empty());
    app.wait_for_gone("id:reminder-preview", GONE)?;
    app.wait_for("text:Manage reminder")?;
    app.back()?;
    app.wait_for("id:goal-row")?;
    app.back()?;
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Pause my monthly budget goal")?;
    app.press_ready("id:goal-confirm")?;
    app.wait_for("id:goal-undo")?;
    app.wait_until("pause cancels the outstanding plan", GONE, |_| {
        scheduled() == 0
    })?;
    assert_eq!(repository::monthly_budget(&db).unwrap(), Some(10000));
    Ok(())
}

#[test]
fn ignoring_a_portion_suggestion_persists_without_saving_any_memory() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    linked_visits(dir.path());
    let (mut app, storage) = start_in(Some(dir.path()), vec![], None);
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-insights")?;
    app.press_ready("id:ignore-portion")?;
    app.wait_for_gone("id:portion-suggestion", GONE)?;
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-insights")?;
    app.wait_for("id:insight-profile")?;
    assert!(!app.shows("id:portion-suggestion"));
    assert!(records(dir.path(), "assistant_memories").is_empty());
    Ok(())
}

#[test]
fn delivery_reclassification_invalidates_the_open_learning_offer_before_save() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    linked_visits(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-insights")?;
    app.press_ready("id:review-portion")?;
    app.wait_for("id:save-portion-memory")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "UPDATE dining_bills SET delivery=1 WHERE transaction_id='pay-rice-1'",
        [],
    )
    .unwrap();
    app.press_ready("id:save-portion-memory")?;
    app.wait_for("text:These examples changed. Review them again.")?;
    assert!(records(dir.path(), "assistant_memories").is_empty());
    Ok(())
}

#[test]
fn disabling_a_tracker_hides_its_frozen_and_live_readings_but_not_other_blocks()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let model = Provider::new(vec![
        Reply::Tool(
            "view",
            "compose_view",
            json!({"title":"My routine","period":{"kind":"rolling_days","days":7},
                "blocks":[
                  {"kind":"metrics","readings":[{"metric":"activity.frequency","event":{"extension":"events","tracker":"coffee"}}]},
                  {"kind":"metrics","readings":[{"metric":"nutrition.protein"}]}
                ]
            }),
        ),
        Reply::Text("Your two readings."),
    ]);
    let mut items = model.account();
    items.extend(meal_entries(&visits(2)));
    let (mut app, _) = start_in(Some(dir.path()), items, None);
    tab::press(&mut app, "pane-today", "label:咖啡 +1 杯")?;
    app.wait_for("text:Logged · 咖啡 +1 杯")?;
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Show my coffee logs and protein")?;
    app.wait_for("id:view-measure >> text:1 time")?;
    app.wait_for("id:view-measure >> text:3 g")?;
    app.press_ready("id:pin-view")?;
    app.wait_for("text:Unpin from Today")?;
    app.conversation_home()?;
    app.open_extension_manager()?;
    app.press_ready("id:extension-events >> label:Enable 日常追踪")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("id:expand-today-view")?;
    app.wait_for("id:today-view >> text:Source unavailable")?;
    app.wait_for("id:today-view >> text:3 g")?;
    assert!(!app.shows("id:today-view >> text:1 time"));
    app.press_ready("label:Personal Agent")?;
    app.wait_for("text:Source unavailable")?;
    app.wait_for("id:view-measure >> text:3 g")?;
    assert!(!app.shows("id:view-measure >> text:1 time"));
    assert_eq!(model.requests().len(), 2);
    Ok(())
}

#[test]
fn a_daily_refund_and_a_transfer_never_mask_a_missing_dollar_rate() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        currency::Currency,
        journal::{self, Entry, Source},
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    let usd = cash.clone().in_currency(Currency::USD);
    let bank = Account::new(AccountKind::Assets, "Bank").unwrap();
    let entry = |id: &str, days: i32| Entry {
        id: id.to_owned(),
        at: today().plus_days(days).0.at(12, 0, 0, 0),
        payee: "Store".to_owned(),
        note: String::new(),
        source: Source::Manual,
    };
    let category = defaults::expense("餐饮");
    let mut refund = journal::spend(entry("refund", 0), &cash, &category, 1800).unwrap();
    for p in &mut refund.postings {
        p.amount = -p.amount;
    }
    for row in [
        journal::opening(entry("cny", -5), &cash, 120000).unwrap(),
        journal::opening(entry("usd", -5), &usd, 15000).unwrap(),
        journal::spend(entry("dinner", -1), &cash, &category, 4800).unwrap(),
        journal::spend(
            entry("coffee", 0),
            &usd,
            &category.in_currency(Currency::USD),
            500,
        )
        .unwrap(),
        journal::transfer(entry("move", 0), &cash, &bank, 20000).unwrap(),
        refund,
    ] {
        repository::save(&db, &row).unwrap();
    }
    let model = Provider::new(vec![
        Reply::Tool(
            "readings",
            "query_metrics",
            json!({
                "metrics":["finance.spending","finance.savings","portfolio.net_worth","portfolio.allocation"],
                "days":1,"currency":"CNY","allocation":{"dimension":"currency","key":"USD"}
            }),
        ),
        Reply::Text("Checked the refund and currencies."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Check today's CNY spending and my dollar allocation",
    )?;
    app.wait_for("text:Checked the refund and currencies.")?;
    let calls = model.requests();
    let output = calls[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["tool_call_id"] == "readings")
        .unwrap();
    let result: Value = serde_json::from_str(output["content"].as_str().unwrap()).unwrap();
    let rows = &result["readings"];
    assert_eq!(rows[0]["current"]["value"], "-1800");
    assert_eq!(rows[0]["previous"]["value"], "4800");
    assert_eq!(rows[1]["current"]["value"], "1800");
    for i in [2, 3] {
        assert_eq!(rows[i]["current"]["missing_currencies"], json!(["USD"]));
        assert_eq!(rows[i]["current"]["available"], false);
        assert!(rows[i]["current"]["value"].is_null());
        assert_eq!(rows[i]["comparison_available"], false);
    }
    Ok(())
}
