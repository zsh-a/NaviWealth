//! Deterministic multi-turn scenarios. The provider scripts intentions only;
//! the app itself computes every amount, version, and write.
use crate::common::{provider::*, *};

#[test]
fn follow_up_and_dependent_review_keep_scope_and_recheck_sources() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    for (id, payee, category, amount) in [
        ("c1", "Coffee A", "餐饮", 4000),
        ("c2", "Coffee B", "餐饮", 1800),
        ("c3", "Coffee gear", "购物", 700),
        ("s", "Other", "购物", 500),
        ("c4", "Coffee skip", "购物", 900),
    ] {
        let entry = Entry {
            id: id.into(),
            at: today().0.at(11, 10, 0, 0),
            payee: payee.into(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(entry, &cash, &defaults::expense(category), amount).unwrap(),
        )
        .unwrap();
    }
    let model = Provider::new(vec![
        Reply::Tool(
            "a",
            "analyze_records",
            json!({"group":"category","period":"week","filter":"Coffee","exclude":"skip","omit_largest":true}),
        ),
        Reply::Text("{{coverage}}"),
        Reply::Tool(
            "b",
            "analyze_records",
            json!({"group":"merchant","also_exclude":"gear","blocks":["groups","comparison"]}),
        ),
        Reply::Text("Start here: {{leader}}. Total: {{current}}."),
        Reply::Tool(
            "review",
            "propose_review_plan",
            json!({"title":"Coffee check","steps":["category","merchant"],"period":"week","currency":"CNY","links":[{"step":"merchant","from":"category"}],"exclude":"skip"}),
        ),
        Reply::Tool(
            "second-plan",
            "propose_review_plan",
            json!({"title":"Separate routine","steps":["day"],"period":"month","currency":"CNY"}),
        ),
        Reply::Text("Plan ready."),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    let totals = || {
        records(dir.path(), "assistant_sessions")[0]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|m| m["exhibit"]["Report"]["now"]["value"].as_i64())
            .collect::<Vec<_>>()
    };
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Coffee this week, exclude skip and the largest expense.",
    )?;
    app.wait_for("id:assistant-report")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(totals(), [2500]);
    // Display is English, but drill-down must retain the full account identity.
    let messages = &records(dir.path(), "assistant_sessions")[0]["messages"];
    let report = messages
        .as_array()
        .unwrap()
        .iter()
        .find_map(|m| m["exhibit"].get("Report"))
        .unwrap();
    assert_eq!(
        report["groups"][0]["name"],
        defaults::expense("餐饮").as_str()
    );
    send(&mut app, "By merchant, also leave out gear.")?;
    app.wait_for("text:/Start here: Highest spending · Coffee B.*Total: ¥18/")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(totals(), [2500, 1800]);
    assert!(
        records(dir.path(), "assistant_sessions")[0]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["exhibit"]["Report"]["blocks"] == json!(["groups", "comparison"]))
    );
    send(
        &mut app,
        "Include gear again. Plan a category review then zoom in on the top category.",
    )?;
    app.wait_for("text:Plan ready.")?;
    assert!(
        model
            .requests()
            .last()
            .unwrap()
            .to_string()
            .contains("Active plan unchanged")
    );
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("id:assistant-scope")?;
    // Force a write failure after the user requests a step. Neither a report
    // nor a cursor change may leak into the current UI or a later restart.
    db.execute_batch(
        "CREATE TRIGGER fail_report BEFORE INSERT ON assistant_messages
        WHEN json_type(NEW.body, '$.exhibit.Report')='object'
        BEGIN SELECT RAISE(ABORT, 'report not saved'); END;",
    )
    .unwrap();
    app.press_ready("id:advance-review")?;
    assert_eq!(totals(), [2500, 1800]);
    let done: i64 = db
        .query_row(
            "SELECT json_extract(body,'$.plan.done')
        FROM assistant_workspaces WHERE json_type(body,'$.plan')='object'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(done, 0);
    db.execute_batch("DROP TRIGGER fail_report").unwrap();
    app.press_ready("id:advance-review")?;
    assert_eq!(totals(), [2500, 1800, 2500]);
    drop(app);
    let mut changed = repository::transactions(&db)
        .unwrap()
        .into_iter()
        .find(|t| t.id == "c2")
        .unwrap();
    changed.note = "corrected".into();
    repository::save(&db, &changed).unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    app.press_ready("id:assistant-scope")?;
    app.press_ready("id:advance-review")?;
    assert_eq!(
        totals(),
        [2500, 1800, 2500],
        "same sum but changed source must invalidate the step"
    );
    app.press_ready("text:Previous step")?;
    app.press_ready("id:advance-review")?;
    app.press_ready("id:assistant-scope")?;
    app.press_ready("id:advance-review")?;
    assert_eq!(totals(), [2500, 1800, 2500, 2500, 1800]);
    app.press_ready("id:assistant-scope")?;
    app.press_ready("text:Previous step")?;
    app.press_ready("id:advance-review")?;
    assert_eq!(
        totals(),
        [2500, 1800, 2500, 2500, 1800, 1800],
        "going back once reruns only the dependent step"
    );
    assert_eq!(model.requests().len(), 7);
    Ok(())
}

#[test]
fn duplicate_and_conflicting_preferences_require_distinct_decisions() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![
        Reply::Tool(
            "old",
            "propose_memory",
            json!({"text":"My monthly coffee budget is 250."}),
        ),
        Reply::Text("First suggestion."),
        Reply::Tool(
            "duplicate",
            "propose_memory",
            json!({"text":"My monthly  coffee budget is 250."}),
        ),
        Reply::Text("Duplicate checked."),
        Reply::Tool(
            "new",
            "propose_memory",
            json!({"text":"My monthly coffee budget is 300."}),
        ),
        Reply::Text("Correction ready."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Remember my coffee budget: 250.")?;
    app.wait_for("text:First suggestion.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Save memory")?;
    app.wait_for("text:Memory saved")?;
    let old = records(dir.path(), "assistant_memories");
    send(&mut app, "Remember 250 again.")?;
    app.wait_for("text:Duplicate checked.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(
        records(dir.path(), "assistant_sessions")[0]["pending"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(
        model
            .requests()
            .last()
            .unwrap()
            .to_string()
            .contains("already_saved")
    );
    send(&mut app, "Actually change it to 300.")?;
    app.wait_for("text:Correction ready.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Cancel".into()));
    app.press_ready("text:Save memory")?;
    assert_eq!(old, records(dir.path(), "assistant_memories"));
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Update existing".into()));
    app.press_ready("text:Save memory")?;
    app.wait_for("text:Memory updated")?;
    let updated = records(dir.path(), "assistant_memories");
    assert_eq!(updated.len(), 1);
    assert!(updated[0]["revision"].is_string());
    assert_ne!(old[0]["revision"], updated[0]["revision"]);
    assert_eq!(updated[0]["id"], old[0]["id"]);
    assert_eq!(updated[0]["text"], "My monthly coffee budget is 300.");
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved memories")?;
    app.press_ready("text:My monthly coffee budget is 300.")?;
    app.press_ready("task-sheet >> text:Source")?;
    app.wait_for("text:Correction ready.")?;
    app.wait_for("label:Message")?;
    Ok(())
}

#[test]
fn preference_scope_and_expiry_survive_a_manual_correction() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved memories")?;
    app.press_ready("text:Add memory")?;
    app.type_ready("label:Memory text", "I prefer short answers.")?;
    app.press_ready("text:Save memory")?;
    app.press_ready("text:I prefer short answers.")?;
    for (setting, choice) in [
        ("Scope", "Only this thread"),
        ("Expires", "Keep for 7 days"),
    ] {
        app.on_dialog(move |_| nsh_testing::DialogAnswer::Press(choice.into()));
        app.press_ready(&format!("task-sheet >> text:{setting}"))?;
        app.wait(Duration::from_millis(90))?;
    }
    app.press_ready("task-sheet >> text:Preference")?;
    app.wait_for("task-sheet >> text:4 versions")?;
    app.wait_for("task-sheet >> text:Personal Agent")?;
    let old = records(dir.path(), "assistant_memories");
    assert_eq!(old[0]["preference"], true);
    assert!(old[0]["thread"].is_string() && old[0]["through"].is_string());
    app.press_ready("text:Edit memory")?;
    app.clear_ready("label:Memory text")?;
    app.type_ready("label:Memory text", "I prefer detailed answers.")?;
    app.press_ready("text:Save memory")?;
    app.wait_for("text:I prefer detailed answers.")?;
    let saved = records(dir.path(), "assistant_memories");
    for field in ["id", "thread", "through", "preference"] {
        assert_eq!(old[0][field], saved[0][field]);
    }
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:/^Preference · Personal Agent · Through /")?;
    assert!(!app.shows("text:Inactive memories"));
    Ok(())
}

#[test]
fn linked_reports_chain_and_branch_without_leaking_scope() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    // Matching by substring, omitting twice, or forgetting the category
    // all yield different values from the exact winning merchant.
    for (id, payee, category, value) in [
        ("a", "Ignore", "购物", 9000),
        ("b", "Cafe", "餐饮", 2100),
        ("c", "Cafe store", "餐饮", 800),
        ("d", "Cafe", "购物", 1000),
        ("e", "Cafe", "餐饮", 900),
    ] {
        let entry = Entry {
            id: id.into(),
            at: today().0.at(11, 10, 0, 0),
            payee: payee.into(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(entry, &cash, &defaults::expense(category), value).unwrap(),
        )
        .unwrap();
    }
    let model = Provider::new(vec![
        Reply::Tool(
            "review",
            "propose_review_plan",
            json!({
                "title":"Check my top merchant","period":"week","currency":"CNY",
                "steps":["category","sleep","merchant","day","account"],
                "omit_largest":true,
                "links":[{"step":"merchant","from":"category"},{"step":"day","from":"merchant"},{"step":"account","from":"category"}]
            }),
        ),
        Reply::Text("Plan ready."),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Review my top category and merchant.")?;
    app.wait_for("text:Plan ready.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    for _ in 0..3 {
        app.press_ready("id:assistant-scope")?;
        app.press_ready("id:advance-review")?;
    }
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    for _ in 0..2 {
        app.press_ready("id:assistant-scope")?;
        app.press_ready("id:advance-review")?;
    }
    let chat = &records(dir.path(), "assistant_sessions")[0];
    let reports = chat["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m["exhibit"].get("Report"))
        .collect::<Vec<_>>();
    assert_eq!(
        reports
            .iter()
            .map(|r| r["now"]["value"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        [4800, 0, 3800, 3000, 3800]
    );
    assert_eq!(reports[3]["request"]["merchant"], "Cafe");
    assert!(reports[4]["request"]["merchant"].is_null());
    assert_eq!(model.requests().len(), 2);
    Ok(())
}

#[test]
fn skipped_condition_and_reused_routine_never_replay_a_report() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![
        Reply::Tool(
            "gate",
            "propose_review_plan",
            json!({"title":"If sleep drops","steps":["sleep","steps"],"links":[{"step":"steps","from":"sleep","when":"decreased"}],"period":"week","currency":"CNY"}),
        ),
        Reply::Text("Conditional review ready."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Plan a sleep review and check activity only if sleep fell.",
    )?;
    app.wait_for("text:Conditional review ready.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("id:continue-in-thread")?;
    app.wait_for("id:assistant-report")?;
    app.press_ready("id:assistant-scope")?;
    app.press_ready("id:skip-review")?;
    app.wait_for("text:Daily steps · Skipped")?;
    app.press_ready("text:Save routine")?;
    app.wait_for("label:Remove routine")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:New topic")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved commands")?;
    app.press_ready("text:Routines")?;
    app.press_ready("text:Use a routine from another thread")?;
    app.press_ready("id:reuse-routine")?;
    app.press_ready("id:assistant-scope")?;
    app.wait_for("id:advance-review")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let counts: (i64, i64, i64) = db
        .query_row(
            "SELECT count(*), sum(json_extract(body,'$.plan.done')),
        (SELECT count(*) FROM assistant_messages WHERE json_type(body,'$.exhibit.Report')='object')
        FROM assistant_workspaces WHERE json_extract(body,'$.plan.links[0].when')='decreased'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(counts, (2, 2, 1));
    assert_eq!(model.requests().len(), 2);
    Ok(())
}

fn insight_meals() -> Vec<navi_health::meal::Meal> {
    use navi_health::meal::MealSlot;
    (1..=35)
        .flat_map(|i| {
            [MealSlot::Breakfast, MealSlot::Lunch, MealSlot::Dinner].map(|slot| {
                let mut meal = food_meal(
                    &format!("{slot:?} {i}"),
                    if i <= 7 { 100. } else { 60. },
                    Nutrients::new(320., 10., 45., 11.),
                );
                meal.slot = slot;
                meal.day = today().plus_days(-i);
                meal
            })
        })
        .collect()
}

#[test]
fn local_insights_can_be_disabled_and_restored_without_a_model() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let meals = insight_meals();
    let (mut app, storage) = start_in(Some(dir.path()), meal_entries(&meals), None);
    app.wait_for("id:today-insight")?;
    app.press_ready("id:today-insight")?;
    app.press_ready("text:Feedback")?;
    app.wait_for("id:insight-later")?;
    assert!(!app.shows("text:Helpful"));
    app.press_ready("id:insight-more")?;
    app.wait_for("text:Helpful")?;
    app.wait_for("text:This type of insight")?;
    app.back()?;
    app.wait_for_gone("text:Helpful", GONE)?;
    app.wait_for("id:today-task-list")?;
    app.press_ready("text:Feedback")?;
    assert!(!app.shows("text:Helpful"));
    app.press_ready("text:Explore report")?;
    app.wait_for("id:assistant-report")?;
    let report = &records(dir.path(), "assistant_sessions")[0]["messages"][0]["exhibit"]["Report"];
    assert_eq!(report["now"]["value"], 6720);
    assert_eq!(report["before"]["value"], 16128);
    app.press_ready("label:Back")?;
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-insights")?;
    app.press_ready("id:insight-menu")?;
    app.press_ready("text:Disable local insights")?;
    app.wait_for("text:Enable local insights")?;
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-insights")?;
    app.wait_for("text:Local insights off")?;
    app.press_ready("text:Enable local insights")?;
    app.wait_for("text:Show on Today again")?;
    app.press_ready("text:Show on Today again")?;
    app.wait_for_gone("text:Show on Today again", GONE)?;
    app.wait_for("text:/Energy intake · 576 kcal/")?;
    Ok(())
}

#[test]
fn memory_cleanup_waits_for_the_owners_choice() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved memories")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Save separately in all threads".into()));
    for (add, line) in [
        ("text:Add memory", "My monthly coffee budget is 250."),
        ("label:Add memory", "My monthly coffee budget is 300."),
    ] {
        app.press_ready(add)?;
        app.type_ready("label:Memory text", line)?;
        app.press_ready("text:Save memory")?;
        app.wait_for(&format!("text:{line}"))?;
    }
    let old = records(dir.path(), "assistant_memories");
    assert_eq!(old.len(), 2);
    app.answer_dialogs_myself();
    let dialogs = app.screen().dialogs().len();
    app.press_ready("id:review-memories")?;
    app.wait_until("overlap dialog", GONE, |s| s.dialogs().len() > dialogs)?;
    assert_eq!(records(dir.path(), "assistant_memories"), old);
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Delete older".into()))?;
    app.wait_for_gone("text:My monthly coffee budget is 250.", GONE)?;
    let saved = records(dir.path(), "assistant_memories");
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0]["text"], "My monthly coffee budget is 300.");
    Ok(())
}

#[test]
fn turn_context_respects_deselection_and_requires_opt_in_for_private_baselines()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let provider = Provider::new(vec![
        Reply::Tool(
            "check-exclusion",
            "memory_search",
            json!({"query":"coffee budget"}),
        ),
        Reply::Tool(
            "task-exclusion",
            "find_actions",
            json!({"scope":"tools","query":"propose_record","task":"coffee budget"}),
        ),
        Reply::Text("First answer."),
        Reply::Text("Second answer."),
    ]);
    let meals = insight_meals();
    let mut entries = provider.account();
    entries.extend(meal_entries(&meals));
    let (mut app, storage) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved memories")?;
    app.press_ready("text:Add memory")?;
    app.type_ready("label:Memory text", "My monthly coffee budget is 250.")?;
    app.press_ready("text:Save memory")?;
    app.wait_for("text:My monthly coffee budget is 250.")?;
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "coffee budget")?;
    app.wait_for("text:Included with this message · 1")?;
    app.press_ready("id:turn-context")?;
    app.wait_for("text:My monthly coffee budget is 250.")?;
    app.press_ready("id:turn-source-0")?;
    app.press_ready("id:turn-context-done")?;
    app.press_ready("label:Send message")?;
    app.wait_for("text:First answer.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let first = &provider.requests()[0];
    assert!(!first.to_string().contains("coffee budget is 250"));
    assert!(first["tools"].to_string().contains("memory_search"));
    assert!(
        !provider.requests()[2]
            .to_string()
            .contains("coffee budget is 250")
    );
    app.type_ready("label:Message", "coffee budget and calorie intake")?;
    app.wait_for("text:Included with this message · 1")?;
    app.press_ready("id:turn-context")?;
    app.wait_for("text:/Energy intake · 576 kcal/")?;
    app.press_ready("id:turn-source-1")?;
    app.press_ready("id:turn-context-done")?;
    app.wait_for("text:Included with this message · 2")?;
    assert_eq!(provider.requests().len(), 3);
    app.press_ready("label:Send message")?;
    app.wait_for("text:Second answer.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let second = provider.requests()[3]["messages"].to_string();
    assert!(second.contains("coffee budget is 250"));
    assert!(second.contains("576 kcal"));
    assert!(!second.contains("18.0 g"));
    app.wait_for("text:Memories retrieved · 1")?;
    app.wait_for("text:Shared observations")?;
    Ok(())
}

#[test]
fn spending_drivers_reconcile_and_scenarios_never_change_the_ledger() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    let end = today();
    let initial = (9..17).map(|offset| (offset, 1000));
    let current = [
        (8, 1200),
        (7, 1200),
        (6, 1200),
        (5, 1600),
        (4, 1600),
        (2, 1800),
        (1, 1800),
        (1, 1800),
        (0, 8000),
        (0, -500),
    ];
    for (i, (age, amount)) in initial.chain(current).enumerate() {
        let entry = Entry {
            id: format!("purchase-{i}"),
            at: end.plus_days(-age).0.at(10, 0, 0, 0),
            payee: "City Cafe".into(),
            note: String::new(),
            source: Source::Manual,
        };
        let mut t =
            journal::spend(entry, &cash, &defaults::expense("餐饮"), i64::abs(amount)).unwrap();
        if amount < 0 {
            for p in &mut t.postings {
                p.amount = -p.amount;
            }
        }
        repository::save(&db, &t).unwrap();
    }
    let original = repository::transactions(&db).unwrap();
    let provider = Provider::new(vec![
        Reply::Tool(
            "costs",
            "analyze_records",
            json!({
                "group":"merchant","from":end.plus_days(-8),"to":end,"reduce_percent":25
            }),
        ),
        Reply::Text("{{scenario}}"),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Why did spending change? What if I cut purchases by 25%?",
    )?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.wait_for("text:/If purchases fell 25%/")?;
    let requests = provider.requests();
    let output: Value = serde_json::from_str(
        requests[1]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["role"] == "tool")
            .unwrap()["content"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let facts = &output["analysis"];
    assert_eq!(facts["drivers"][0], "Payments 8 → 9 · +¥10.00");
    assert_eq!(
        facts["drivers"][1],
        "Mean payment ¥10.00 → ¥22.44 · +¥112.00"
    );
    assert_eq!(facts["drivers"][2], "Refund effect · −¥5.00");
    assert_eq!(
        facts["scenario"],
        "If purchases fell 25% · Saved ¥50.50 · Net spending ¥146.50"
    );
    assert_eq!(facts["group_contributions"][0], "City Cafe · +¥117.00");
    assert_eq!(facts["possible_repeats"][0][0], json!(end.plus_days(-1)));
    assert!(
        facts["trend"]
            .as_str()
            .unwrap()
            .contains("¥36.00 → ¥32.00 → ¥129.00")
    );
    assert!(
        facts["large_payments"]
            .as_str()
            .unwrap()
            .ends_with("¥117.00")
    );
    app.press_ready("id:explain-report")?;
    app.wait_for("text:Payments 8 → 9 · +¥10.00")?;
    app.scroll("id:task-body-scroll", nsh_core::geometry::Points(700.))?;
    app.press_ready("text:10%")?;
    app.wait_for("text:/If purchases fell 10% · Saved ¥20.20 · Net spending ¥176.80/")?;
    assert_eq!(repository::transactions(&db).unwrap(), original);
    assert_eq!(provider.requests().len(), 2);
    Ok(())
}

#[test]
fn spending_default_is_confirmed_previewed_and_overridable() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    for (id, amount) in [("Rent", 90000), ("Cafe", 3500)] {
        let entry = Entry {
            id: id.into(),
            at: today().0.at(11, 10, 0, 0),
            payee: id.into(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(entry, &cash, &defaults::expense("其他"), amount).unwrap(),
        )
        .unwrap();
    }
    let provider = Provider::new(vec![
        Reply::Tool(
            "save",
            "propose_memory",
            json!({"text":"Exclude rent from spending by default.","rule":{"kind":"exclude_spending","term":"Rent"}}),
        ),
        Reply::Text("Review your default."),
        Reply::Tool(
            "all",
            "analyze_records",
            json!({"group":"merchant","period":"month"}),
        ),
        Reply::Text("{{coverage}}"),
        Reply::Tool(
            "normal",
            "analyze_records",
            json!({"group":"merchant","period":"month"}),
        ),
        Reply::Text("{{coverage}}"),
        Reply::Tool(
            "override",
            "analyze_records",
            json!({"group":"merchant","period":"month","exclude":""}),
        ),
        Reply::Text("{{coverage}}"),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Always exclude Rent from my spending.")?;
    app.wait_for("text:Review your default.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(records(dir.path(), "assistant_memories").is_empty());
    app.press_ready("text:Save default")?;
    app.wait_for("text:Memory saved")?;
    assert_eq!(
        records(dir.path(), "assistant_memories")[0]["rule"]["term"],
        "Rent"
    );
    drop(app);
    for (index, (query, expected)) in [
        ("What was my spending?", "¥935.00"),
        ("这个月钱都去哪了？", "¥35.00"),
        ("All spending including Rent", "¥935.00"),
    ]
    .into_iter()
    .enumerate()
    {
        let (mut app, _) = start_in(
            Some(dir.path()),
            storage.entries().into_iter().collect(),
            None,
        );
        app.press_ready("label:Personal Agent")?;
        app.press_ready("label:Threads")?;
        app.press_ready("text:New topic")?;
        app.type_ready("label:Message", query)?;
        app.wait_for("text:Included with this message · 1")?;
        if index == 0 {
            app.press_ready("id:turn-context")?;
            app.wait_for("text:Exclude from spending by default: Rent")?;
            app.press_ready("id:turn-source-0")?;
            app.press_ready("id:turn-context-done")?;
        }
        app.press_ready("label:Send message")?;
        app.wait_for_gone("text:Stop", GONE)?;
        let requests = provider.requests();
        let first = &requests[requests.len() - 2];
        assert!(
            !first["messages"]
                .to_string()
                .contains("Exclude rent from spending by default.")
        );
        let result = requests.last().unwrap()["messages"]
            .as_array()
            .unwrap()
            .iter()
            .rev()
            .find(|v| v["role"] == "tool")
            .unwrap();
        let output: Value = serde_json::from_str(result["content"].as_str().unwrap()).unwrap();
        assert_eq!(output["current"]["value"], expected, "{output}");
    }
    Ok(())
}

#[test]
fn dependent_calls_only_advance_on_success_and_a_replan_keeps_completed_work() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let provider = Provider::new(vec![
        Reply::Tool(
            "plan",
            "plan_work",
            json!({"steps":[
                {"tool":"summarize_finances","purpose":"Compare spending"},
                {"tool":"read_records","purpose":"Check accounts"}
            ]}),
        ),
        Reply::Tool("accounts", "read_records", json!({"kind":"accounts"})),
        Reply::Tool(
            "bad_range",
            "summarize_finances",
            json!({"from":"2026-02-30","to":"2026-02-28"}),
        ),
        Reply::Tool(
            "revise",
            "plan_work",
            json!({"steps":[{"tool":"summarize_finances","purpose":"Use a calendar month"}]}),
        ),
        Reply::Tool("month", "summarize_finances", json!({"period":"month"})),
        Reply::Text("Review finished."),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Check accounts and then compare my spending.")?;
    app.wait_for("text:Review finished.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Steps that failed · 1")?;
    app.wait_for("text:2/2 · Finished planned steps")?;
    let requests = provider.requests();
    let result = requests[4]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|v| v["role"] == "tool")
        .unwrap();
    let result: Value = serde_json::from_str(result["content"].as_str().unwrap()).unwrap();
    assert_eq!(result["completed"], 1);
    assert_eq!(result["remaining"], 1);
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    app.press_ready("text:Steps that failed · 1")?;
    app.wait_for("text:2/2 · Finished planned steps")?;
    assert_eq!(provider.requests().len(), 6);
    Ok(())
}

#[test]
fn meal_photo_checks_the_day_and_only_cites_shared_pricing() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    drop(start_in(Some(dir.path()), vec![], None));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let memory = "食堂餐食称重每100克4元，按支出计算份量";
    let body = json!({"id":"meal-price","revision":"price-v1","valid_from":"1970-01-01",
        "updated_at_ms":1,"text":memory});
    db.execute(
        "INSERT INTO assistant_memory_versions(memory_id,version,operation,schema_version,body)
        VALUES('meal-price',1,'create',1,?1)",
        [body.to_string()],
    )
    .unwrap();
    let proposal = json!({"text":"Lunch","records":[{
        "kind":"meal","day":today(),"slot":"lunch","images":[1],
        "weighed_portion":{"currency":"CNY","amount":"18","price":"4","basis_grams":100,"memory_revision":"price-v1"},
        "meal":{"title":"Lunch","foods":[
            {"name":"Rice","grams":150,"per_100g":{"kcal":130,"protein":2,"carbs":28,"fat":0}}
        ]}
    }]});
    let mut invalid = proposal.clone();
    invalid["records"][0]["weighed_portion"]["memory_revision"] = json!("not-shared");
    let provider = Provider::new(vec![
        Reply::Tool(
            "lookup",
            "find_actions",
            json!({"scope":"tools","query":"propose_record","related":{"kind":"meal","time":"12:00"}}),
        ),
        Reply::Tool("invalid", "propose_record", invalid),
        Reply::Tool("valid", "propose_record", proposal),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    picks_a_photo(&mut app);
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_for("label:Remove photo")?;
    app.press_ready("label:Send message")?;
    app.wait_for("Review before saving")?;
    let requests = provider.requests();
    assert!(requests[1]["messages"].to_string().contains(memory));
    assert!(
        requests[2]["messages"]
            .to_string()
            .contains("unknown_pricing_memory")
    );
    app.press_ready("text:Portion calculation")?;
    app.press_ready("text:Review pricing memory")?;
    app.wait_for("text:Memory details")?;
    app.wait_for(memory)?;
    app.press_ready("label:Close")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Portion calculation")?;
    app.wait_for("text:585 kcal")?;
    assert!(stored_meals(dir.path()).is_empty());
    Ok(())
}

#[test]
fn photo_task_loads_skill_and_pricing_before_scaling_the_meal() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    for (id, payee, amount) in [("cafeteria", "公司食堂", 1800), ("other", "便利店", 1800)] {
        let entry = Entry {
            id: id.into(),
            at: today().0.at(12, 1, 0, 0),
            payee: payee.into(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(entry, &cash, &defaults::expense("餐饮"), amount).unwrap(),
        )
        .unwrap();
    }
    let memory = "公司食堂称重餐食，每100克4元，按支出金额计算重量。";
    let skill = "按食堂单价分配菜品重量。";
    let proposal = json!({"text":"18 / 4 × 100 g","records":[{
        "kind":"meal","day":today(),"slot":"lunch","images":[1],
        "existing_payment":{"id":"cafeteria","diners":1,"delivery":false},
        "weighed_portion":{"currency":"CNY","price":"4","basis_grams":100},
        "meal":{"title":"Lunch","foods":[
            {"name":"Rice","grams":120,"per_100g":{"kcal":130,"protein":2,"carbs":28,"fat":0}},
            {"name":"Greens","grams":80,"per_100g":{"kcal":30,"protein":2,"carbs":4,"fat":1}}
        ]}
    }]});
    let mut duplicate = proposal.clone();
    duplicate["records"].as_array_mut().unwrap().push(json!({
        "kind":"money","day":today(),"money":{"kind":"expense","amount":"18.00","currency":"CNY",
        "account":null,"other_account":null,"category":"支出:餐饮","time":null,"payee":"公司食堂","note":""}
    }));
    let provider = Provider::new(vec![
        Reply::Tool("save", "propose_memory", json!({"text":memory})),
        Reply::Text("Review memory."),
        Reply::Tool(
            "skill",
            "propose_skill",
            json!({"title":"食堂称重餐食","prompt":skill}),
        ),
        Reply::Text("Review skill."),
        Reply::Tool(
            "targets",
            "propose_goals",
            json!({"goals":[
                {"reading":{"metric":"nutrition.protein"},"kind":"minimum","cycle":"day","target":"130"},
                {"reading":{"metric":"portfolio.net_worth"},"kind":"reach","cycle":"once","target":"1000000"}
            ]}),
        ),
        Reply::Tool("premature", "propose_record", proposal.clone()),
        Reply::Tool(
            "discover",
            "find_actions",
            json!({"scope":"tools","query":"propose_record","related":{"kind":"meal","merchant":"公司食堂"}}),
        ),
        Reply::Tool(
            "repeat",
            "find_actions",
            json!({"scope":"tools","query":"propose_record","task":"公司食堂 午餐 餐食 称重 单价"}),
        ),
        Reply::Tool("duplicate", "propose_record", duplicate),
        Reply::Tool("meal", "propose_record", proposal),
        Reply::Tool(
            "receipts",
            "find_actions",
            json!({"scope":"tools","query":"read_records","related":{"kind":"receipt","currency":"CNY","amount":"18"}}),
        ),
        Reply::Tool(
            "remaining",
            "find_actions",
            json!({"scope":"tools","query":"read_records","related":{"kind":"meal"}}),
        ),
        Reply::Tool(
            "activity",
            "find_actions",
            json!({"scope":"tools","query":"read_records","related":{"kind":"activity"}}),
        ),
        Reply::Tool(
            "metrics",
            "query_metrics",
            json!({
                "days":1,"currency":"CNY","expense_category":"支出:餐饮","metrics":["finance.spending","dining.personal_cost",
                    "dining.cost_per_meal","nutrition.energy","nutrition.protein","body.weight_trend",
                    "activity.steps","activity.sleep","portfolio.net_worth","finance.income"]
            }),
        ),
        Reply::Tool("progress", "read_goals", json!({})),
        Reply::Tool(
            "onsite",
            "query_metrics",
            json!({"days":2,"currency":"CNY","onsite_merchant":"公司食堂","group_by":"day","metrics":["dining.personal_cost","nutrition.protein"]}),
        ),
        Reply::Text("Checked records."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Save the cafeteria price.")?;
    app.wait_for("Review memory.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Save memory")?;
    app.wait_for("Memory saved")?;
    send(&mut app, "Save a skill for lunch.")?;
    app.wait_for("Review skill.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Save command")?;
    app.wait_for("text:Command saved")?;
    send(&mut app, "Track my protein and net worth.")?;
    app.press_ready("id:goal-confirm")?;
    app.wait_for("text:Goals saved")?;
    picks_a_photo(&mut app);
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_for("label:Remove photo")?;
    app.press_ready("label:Send message")?;
    app.wait_for("Review before saving")?;
    let requests = provider.requests();
    assert_eq!(requests.len(), 10);
    assert!(
        requests[6]["messages"]
            .to_string()
            .contains("call_find_actions_with_related_meal_and_day")
    );
    assert!(
        requests[9]["messages"]
            .to_string()
            .contains("payment_already_in_batch")
    );
    let discovery = requests[7]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "tool" && m["tool_call_id"] == "discover")
        .unwrap();
    let result: Value = serde_json::from_str(discovery["content"].as_str().unwrap()).unwrap();
    assert_eq!(result["related_goals"].as_array().unwrap().len(), 1);
    assert_eq!(
        result["related_goals"][0]["reading"]["metric"],
        "nutrition.protein"
    );
    assert!(result["related_goals"][0]["progress"]["observation"]["value"].is_null());
    app.wait_for("text:After saving · Protein 9 g / 130 g")?;
    assert_eq!(result["related_records"]["total"], 1);
    let meal = &result["related_records"]["purchases"][0];
    assert_eq!(meal["id"], "cafeteria");
    assert_eq!(meal["amount"], "18.00");
    assert_eq!(meal["can_link"], true);
    assert_eq!(result["related_skill"]["prompt"], skill);
    assert_eq!(result["related_memories"][0]["text"], memory);
    let repeated = requests[8]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "tool" && m["tool_call_id"] == "repeat")
        .unwrap();
    let page: Value = serde_json::from_str(repeated["content"].as_str().unwrap()).unwrap();
    assert_eq!(page["tools"][0]["name"], "propose_record");
    assert!(page.get("related_skill").is_none());
    assert_eq!(page["related_memories"], json!([]));
    app.wait_for("text:/^450 g · /")?;
    app.press_ready("text:Portion calculation")?;
    app.wait_for("text:/18.00 ÷ .*4.00 × 100 g/")?;
    app.press_ready("text:Portion calculation")?;
    app.wait_for("text:Remove payment link")?;
    let links = || {
        db.query_row(
            "SELECT count(*) FROM meal_payments WHERE transaction_id='cafeteria'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert_eq!(links(), 0);
    assert!(stored_meals(dir.path()).is_empty());
    app.press_ready("text:Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(links(), 1);
    assert_eq!(repository::transactions(&db).unwrap().len(), 2);
    let meals = stored_meals(dir.path());
    assert_eq!(meals.len(), 1);
    assert_eq!(meals[0]["foods"][0]["grams"], 270.0);
    assert_eq!(meals[0]["foods"][1]["grams"], 180.0);
    send(&mut app, "Check today's receipts and intake.")?;
    app.wait_for("Checked records.")?;
    let requests = provider.requests();
    let last = requests.last().unwrap()["messages"].as_array().unwrap();
    let output = |id: &str| {
        let msg = last
            .iter()
            .find(|m| m["role"] == "tool" && m["tool_call_id"] == id)
            .unwrap();
        let content = msg["content"].as_str().unwrap();
        serde_json::from_str::<Value>(content).unwrap_or_else(|_| panic!("{id}: {content}"))
    };
    let related = |id| output(id)["related_records"].clone();
    let metrics = output("metrics");
    let progress = output("progress");
    let protein = progress["goals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["reading"]["metric"] == "nutrition.protein")
        .unwrap();
    assert_eq!(protein["progress"]["observation"]["value"], 9.);
    assert!(
        protein["progress"]["meets_threshold"].is_null(),
        "partial intake is not a failed day"
    );
    let onsite = output("onsite");
    let daily = &onsite["readings"][0]["daily"];
    assert!(daily[0]["value"].is_null());
    assert_eq!(daily[1]["value"], "1800");
    assert_eq!(onsite["readings"][1]["daily"][1]["value"], 9.);
    let rows = metrics["readings"].as_array().unwrap();
    assert_eq!(rows.len(), 10);
    assert_eq!(rows[0]["current"]["value"], "3600");
    assert_eq!(rows[0]["currency"], "CNY");
    assert_eq!(rows[1]["current"]["value"], "1800");
    assert_eq!(rows[2]["current"]["value"], "1800");
    assert_eq!(rows[3]["current"]["value"], 405.0);
    assert_eq!(rows[4]["current"]["three_meal_days"], 0);
    for i in [5, 6, 7, 9] {
        assert!(rows[i]["current"]["value"].is_null());
    }
    assert_eq!(rows[8]["current"]["value"], "-3600");
    assert!(rows.iter().all(|row| row["previous"]["value"].is_null()));
    let receipts = related("receipts");
    assert_eq!(receipts["total"], 2);
    assert!(
        receipts["purchases"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == "cafeteria" && r["can_link"] == false)
    );
    let remaining = related("remaining");
    assert_eq!(remaining["total"], 1);
    assert_eq!(remaining["meal_count"], 1);
    assert_eq!(remaining["recorded_meals"][0]["payment_id"], "cafeteria");
    assert_eq!(remaining["purchases"][0]["id"], "other");
    let activity = related("activity");
    assert_eq!(activity["recorded_meals"], 1);
    assert_eq!(activity["recorded_kcal"], 405.0);
    assert_eq!(activity["weight_kg"], Value::Null);
    assert_eq!(activity["total_burned_kcal"], Value::Null);
    let sent = provider.requests().len();
    app.conversation_home()?;
    app.press_ready("label:Records")?;
    app.press_ready("text:Lunch")?;
    app.press_ready("id:record-more")?;
    app.wait_for("text:/18.00 ÷ .*4.00 × 100 g = 450 g/")?;
    app.wait_for("id:record-menu >> text:/Protein/")?;
    app.back()?;
    app.press_ready("id:ask-meal")?;
    app.wait_for("label:Message")?;
    assert_eq!(provider.requests().len(), sent);
    Ok(())
}

#[test]
fn a_saved_skill_uses_the_same_tools_as_chat_after_restart() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let provider = Provider::new(vec![
        Reply::Tool(
            "create",
            "propose_skill",
            json!({"title":"My monthly sleep","prompt":"Compare sleep last month."}),
        ),
        Reply::Text("Review the suggested skill."),
        Reply::Tool(
            "lookup-health",
            "find_actions",
            json!({"scope":"tools","query":"summarize_health"}),
        ),
        Reply::Tool(
            "sleep",
            "summarize_health",
            json!({"period":"month","back":1}),
        ),
        Reply::Text("Sleep review finished."),
        Reply::Text("Normal turn."),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Make a reusable skill for last month's sleep.")?;
    app.wait_for("text:Review the suggested skill.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.wait_for("id:save-skill-preview")?;
    app.type_ready("id:skill-prompt", " Include naps.")?;
    assert!(!app.shows("text:Command saved"));
    app.press_ready("text:Save command")?;
    app.wait_for("text:Command saved")?;
    app.press_ready("text:Open in composer")?;
    app.wait_for("id:active-skill")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Compare sleep last month. Include naps.")
    );
    assert_eq!(provider.requests().len(), 2);
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    app.wait_for("id:active-skill")?;
    app.press_ready("label:Send message")?;
    app.wait_for("text:Sleep review finished.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let requests = provider.requests();
    for request in &requests[2..] {
        assert_eq!(request["tools"], requests[0]["tools"]);
        assert_eq!(request["tools"].as_array().unwrap().len(), 4);
        assert!(!request["tools"].to_string().contains("dining_currency"));
    }
    let definition = requests[3]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["role"] == "tool" && v["tool_call_id"] == "lookup-health")
        .unwrap();
    let page: Value = serde_json::from_str(definition["content"].as_str().unwrap()).unwrap();
    assert_eq!(page["invoke"], "call_tool");
    assert_eq!(page["tools"][0]["name"], "summarize_health");
    assert_eq!(
        page["tools"][0]["parameters"]["properties"]["dining_currency"]["enum"],
        json!(["CNY", "USD", "HKD"])
    );
    assert!(
        requests[4]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["tool_calls"][0]["function"]["name"] == "call_tool"
                && m["tool_calls"][0]["id"] == "sleep")
    );
    assert!(!app.shows("id:active-skill"));
    send(&mut app, "Thanks")?;
    app.wait_for("text:Normal turn.")?;
    assert!(
        provider.requests().last().unwrap()["tools"]
            .to_string()
            .contains("propose_record")
    );
    Ok(())
}

#[test]
fn skill_links_a_meal_to_a_real_payment_only_after_review() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let entry = Entry {
        id: "lunch-payment".into(),
        at: today().0.at(12, 0, 0, 0),
        payee: "City Cafe".into(),
        note: String::new(),
        source: Source::Manual,
    };
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    let payment = journal::spend(entry, &cash, &defaults::expense("餐饮"), 3600).unwrap();
    repository::save(&db, &payment).unwrap();
    let links = || {
        db.query_row("SELECT count(*) FROM meal_payments", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    let proposal = json!({"text":"Lunch at City Cafe","records":[{
        "kind":"meal","day":today(),"slot":"lunch",
        "existing_payment":{"id":"lunch-payment","diners":2,"delivery":true},
        "meal":{"title":"Rice","foods":[
            {"name":"White rice","grams":150,"per_100g":{"kcal":130,"protein":2.7,"carbs":28,"fat":0.3}}]}
    }]});
    let provider = Provider::new(vec![
        Reply::Tool(
            "skill",
            "propose_skill",
            json!({
            "title":"Lunch review","prompt":"Record my rice lunch. Link the City Cafe delivery for two."}),
        ),
        Reply::Text("Check this skill."),
        Reply::Tool("timeline", "read_records", json!({"kind":"timeline"})),
        Reply::Tool("meal", "propose_record", proposal.clone()),
        Reply::Tool("after", "read_records", json!({"kind":"timeline"})),
        Reply::Tool("repeated", "propose_record", proposal),
        Reply::Tool(
            "split",
            "propose_record_changes",
            json!({"changes":[{
                "kind":"transaction","id":"lunch-payment","parts":[
                {"category":defaults::expense("餐饮").as_str(),"amount":"30"},
                {"category":defaults::expense("购物").as_str(),"amount":"6"}
            ]}]}),
        ),
        Reply::Text("Already linked."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Prepare a reusable lunch review.")?;
    app.wait_for("text:Check this skill.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Save command")?;
    app.press_ready("text:Open in composer")?;
    app.wait_for("id:active-skill")?;
    assert_eq!(provider.requests().len(), 2);
    app.press_ready("label:Send message")?;
    app.wait_for("text:Remove payment link")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(links(), 0);
    assert!(stored_meals(dir.path()).is_empty());
    let req = provider.requests();
    let tools = req[2]["tools"].to_string();
    assert!(!tools.contains("existing_payment") && tools.contains("memory_search"));
    assert!(tools.contains("propose_record_changes"));
    assert!(tools.contains("web_search") && tools.contains("summarize_health"));
    let last = |request: &Value| -> Value {
        let msg = request["messages"]
            .as_array()
            .unwrap()
            .iter()
            .rev()
            .find(|v| v["role"] == "tool")
            .unwrap();
        serde_json::from_str(msg["content"].as_str().unwrap()).unwrap()
    };
    assert_eq!(last(&req[3])["records"][0]["can_link"], true);
    let mut changed = payment.clone();
    changed.payee = "Another cafe".into();
    repository::save(&db, &changed).unwrap();
    app.press_ready("text:Confirm and save")?;
    app.wait_for("text:/Payment changed/")?;
    assert_eq!(links(), 0);
    assert!(stored_meals(dir.path()).is_empty());
    assert_eq!(records(dir.path(), "capture_drafts").len(), 1);
    repository::save(&db, &payment).unwrap();
    app.press_ready("text:Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(links(), 1);
    assert_eq!(repository::transactions(&db).unwrap(), [payment]);
    send(&mut app, "Check the link again.")?;
    app.wait_for("text:Already linked.")?;
    let req = provider.requests();
    let rows = last(&req[5]);
    assert_eq!(rows["records"][0]["can_link"], false);
    assert_eq!(rows["records"][1]["linked_payment_id"], "lunch-payment");
    assert_eq!(rows["records"][1]["diners"], 2);
    assert!(
        req[7]["messages"]
            .to_string()
            .contains("linked_payment_split")
    );
    assert_eq!(links(), 1);
    assert_eq!(
        repository::transactions(&db).unwrap()[0]
            .purchase()
            .unwrap()
            .1,
        3600
    );
    assert_eq!(rows["records"][1]["delivery"], true);
    assert!(
        req[6]["messages"]
            .to_string()
            .contains("payment_unavailable")
    );
    assert!(records(dir.path(), "capture_drafts").is_empty());
    Ok(())
}

#[test]
fn search_and_edit_saved_records_is_atomic_and_reversible() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    use navi_health::{meal::MealSlot, nutrition::Nutrients, store};
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let dining = defaults::expense("餐饮");
    let shopping = defaults::expense("购物");
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    let entry = Entry {
        id: "cafe".into(),
        at: today().0.at(12, 0, 0, 0),
        payee: "Magnolia".into(),
        note: String::new(),
        source: Source::Manual,
    };
    let payment = journal::spend(entry, &cash, &dining, 3600).unwrap();
    repository::save(&db, &payment).unwrap();
    let mut meal = food_meal("Magnolia", 150.0, Nutrients::new(130.0, 2.7, 28., 0.3));
    meal.id = "cafe".into(); // IDs only identify a record within a domain.
    store::save_meal(&db, &meal).unwrap();
    db.execute(
        "INSERT INTO review_notes(day,text,updated_at_ms) VALUES(?1,'Magnolia',1)",
        [today().to_string()],
    )
    .unwrap();
    let note = || {
        db.query_row(
            "SELECT text FROM review_notes WHERE day=?1",
            [today().to_string()],
            |r| r.get::<_, String>(0),
        )
        .unwrap()
    };
    let changes = json!({"changes":[
        {"kind":"transaction","id":"cafe","payee":"Magnolia Cafe","note":"Lunch and mug","parts":[
            {"category":dining.as_str(),"amount":"22.05"},{"category":shopping.as_str(),"amount":"13.95"}
        ]},
        {"kind":"meal","id":"cafe","title":"Rice bowl","slot":"lunch"},
        {"kind":"note","day":today(),"text":"Lunch at Magnolia"}
    ]});
    let provider = Provider::new(vec![
        Reply::Tool(
            "find",
            "read_records",
            json!({"kind":"all","query":"MaGnOlia","limit":2}),
        ),
        Reply::Tool(
            "more",
            "read_records",
            json!({"kind":"all","query":"MaGnOlia","offset":2}),
        ),
        Reply::Tool("correct", "propose_record_changes", changes),
        Reply::Text("Check all three records."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Find Magnolia and correct the lunch records.")?;
    app.wait_for("text:Confirm changes (3)")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let requests = provider.requests();
    let page = |i: usize| -> Value {
        let msg = requests[i]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .rev()
            .find(|v| v["role"] == "tool")
            .unwrap();
        serde_json::from_str(msg["content"].as_str().unwrap()).unwrap()
    };
    let first = page(1);
    assert_eq!(first["next_offset"], 2);
    let second = page(2);
    let mut kinds = first["records"]
        .as_array()
        .unwrap()
        .iter()
        .chain(second["records"].as_array().unwrap())
        .filter(|r| r["match"] == "literal")
        .map(|v| v["kind"].as_str().unwrap())
        .collect::<Vec<_>>();
    kinds.sort();
    assert_eq!(kinds, ["meals", "notes", "transactions"]);
    assert_eq!(note(), "Magnolia");
    assert_eq!(
        repository::transactions(&db).unwrap().as_slice(),
        std::slice::from_ref(&payment)
    );
    assert_eq!(
        store::meals(&db).unwrap().as_slice(),
        std::slice::from_ref(&meal)
    );
    app.clear_ready("id:change-0-amount-0")?;
    app.type_ready("id:change-0-amount-0", "22.06")?;
    app.press_ready("text:Confirm changes (3)")?;
    app.wait_for("text:/Use different categories/")?;
    assert_eq!(note(), "Magnolia");
    app.clear_ready("id:change-0-amount-0")?;
    app.type_ready("id:change-0-amount-0", "22.05")?;
    // A conflict in the final row rolls back both earlier writes and the receipt.
    db.execute("UPDATE review_notes SET text='Changed elsewhere'", [])
        .unwrap();
    app.press_ready("text:Confirm changes (3)")?;
    app.wait_for("text:A record changed. Nothing was updated.")?;
    assert_eq!(note(), "Changed elsewhere");
    assert_eq!(
        repository::transactions(&db).unwrap().as_slice(),
        std::slice::from_ref(&payment)
    );
    assert_eq!(
        store::meals(&db).unwrap().as_slice(),
        std::slice::from_ref(&meal)
    );
    db.execute("UPDATE review_notes SET text='Magnolia'", [])
        .unwrap();
    app.clear_ready("id:change-1-title")?;
    app.type_ready("id:change-1-title", "Chicken rice")?;
    app.press_ready("text:Confirm changes (3)")?;
    app.wait_for("text:Records updated")?;
    let entries = repository::transactions(&db).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, payment.id);
    assert_eq!(entries[0].payee, "Magnolia Cafe");
    assert_eq!(entries[0].amount_in(&cash), -3600);
    assert_eq!(entries[0].amount_in(&dining), 2205);
    assert_eq!(entries[0].amount_in(&shopping), 1395);
    let changed = store::meal(&db, "cafe").unwrap().unwrap();
    assert_eq!(changed.title.as_deref(), Some("Chicken rice"));
    assert_eq!(changed.slot, MealSlot::Lunch);
    assert_eq!(changed.foods, meal.foods);
    assert_eq!(note(), "Lunch at Magnolia");
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    let mut newer = changed.clone();
    newer.title = Some("Later edit".into());
    store::save_meal(&db, &newer).unwrap();
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:A record changed. Nothing was updated.")?;
    assert_eq!(repository::transactions(&db).unwrap(), entries);
    assert_eq!(store::meals(&db).unwrap(), [newer]);
    store::save_meal(&db, &changed).unwrap();
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(repository::transactions(&db).unwrap(), [payment]);
    assert_eq!(store::meals(&db).unwrap(), [meal]);
    assert_eq!(note(), "Magnolia");
    assert_eq!(provider.requests().len(), 4);
    Ok(())
}

#[test]
fn generated_view_pins_queries_not_numbers_and_never_sends_its_own_follow_up() -> Result<(), String>
{
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let pay = |amount| {
        let entry = Entry {
            id: "cafe".into(),
            at: today().0.at(12, 0, 0, 0),
            payee: "Corner".into(),
            note: String::new(),
            source: Source::Manual,
        };
        let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
        repository::save(
            &db,
            &journal::spend(entry, &cash, &defaults::expense("餐饮"), amount).unwrap(),
        )
        .unwrap();
    };
    pay(1245);
    let layout = json!({"title":"My week","blocks":[
        {"kind":"reading","days":7,"group":"day","style":"trend","filter":"Corner"},
        {"kind":"reading","days":7,"group":"weight","style":"comparison"},
        {"kind":"ask","label":"Check the receipt","prompt":"Check the original Corner payment."}
    ]});
    let provider = Provider::new(vec![
        Reply::Tool("first", "compose_view", layout.clone()),
        Reply::Tool(
            "other",
            "analyze_records",
            json!({"group":"day","filter":"Elsewhere"}),
        ),
        Reply::Tool("view", "compose_view", layout),
        Reply::Text(
            "Spending: {{a.current}}\nWeight: {{b.current}}\n1. Recheck in 3 days.\n第 2 步，未来 3 天再看。\nInvented 888.\nGuess ¥123.45.\nUnknown {{missing}}",
        ),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Settings")?;
    app.type_ready("id:settings-search", "Today view")?;
    app.wait_for("text:No matching settings")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "/today")?;
    app.press_ready("text:Today view")?;
    app.wait_for("label:Message")?;
    assert!(
        app.screen()
            .input_text("label:Message")?
            .unwrap()
            .contains("pin to Today")
    );
    assert!(provider.requests().is_empty());
    app.press_ready("label:Send message")?;
    app.wait_for("id:agent-view")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.wait_for("text:/Spending: .*12.45/")?;
    app.wait_for("text:/Recheck in 3 days/")?;
    app.wait_for("text:/第 2 步/")?;
    assert!(!app.shows("text:/Invented|Guess|Unknown \\{\\{/"));
    app.press_ready("id:pin-view")?;
    app.wait_for("text:Unpin from Today")?;
    let spec:String=db.query_row("SELECT json_extract(body,'$.today_view') FROM assistant_workspaces WHERE json_type(body,'$.today_view')='object'",[],|r|r.get(0)).unwrap();
    assert!(spec.contains("Corner") && !spec.contains("1245"));
    drop(app);
    pay(1525);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.wait_for("id:today-view")?;
    app.wait_for("id:today-view >> text:/15.25/")?;
    app.press_ready("id:expand-today-view")?;
    app.wait_for("id:today-view >> text:Average weight")?;
    app.press_ready("text:Check the receipt")?;
    app.wait_for("label:Message")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Check the original Corner payment.")
    );
    app.wait_for("id:agent-view >> text:/12.45/")?;
    app.press_ready("id:agent-view >> id:pin-view")?;
    app.wait_for("text:Pin view to Today")?;
    app.press_ready("label:Back")?;
    app.wait_for_gone("id:today-view", GONE)?;
    assert_eq!(provider.requests().len(), 4);
    Ok(())
}

#[test]
fn skill_revision_uses_feedback_preserves_pin_and_restores_as_a_new_version() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let replacement = json!({"title":"Lunch habits","prompt":"Compare my lunch with last week.",
        "replace":{"version":1,"reason":"Show comparison before details."}});
    let provider = Provider::new(vec![
        Reply::Tool("library", "inspect_workspace", json!({})),
        Reply::ReviseSkill("change", replacement.clone()),
        Reply::Text("Check the proposed wording."),
        Reply::ReviseSkill("stale", replacement),
        Reply::Text("That version changed."),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let saved = || -> Value {
        let json: String = db
            .query_row(
                "SELECT body FROM assistant_workspaces WHERE json_array_length(body,'$.skills')>0",
                [],
                |r| r.get(0),
            )
            .unwrap();
        serde_json::from_str(&json).unwrap()
    };
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved commands")?;
    app.press_ready("text:New command")?;
    app.type_ready("id:skill-name", "Lunch")?;
    app.type_ready("id:skill-prompt", "Review my lunch.")?;
    app.press_ready("id:skill-save")?;
    app.press_ready("text:Pin to Today")?;
    app.press_ready("id:command-more")?;
    app.press_ready("text:Improve with AI")?;
    app.wait_for("label:Message")?;
    assert!(
        app.screen()
            .input_text("label:Message")?
            .unwrap()
            .contains("Lunch")
    );
    assert!(provider.requests().is_empty());
    send(&mut app, " Show the comparison first.")?;
    app.wait_for("text:Show comparison before details.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(saved()["skills"][0]["version"], 1);
    let req = provider.requests();
    assert!(req[1]["messages"].to_string().contains("Review my lunch."));
    app.clear_ready("id:skill-prompt")?;
    app.type_ready("id:skill-prompt", "Compare first. Then show evidence.")?;
    app.press_ready("id:accept-skill-update")?;
    app.wait_for("text:/Command updated/")?;
    let w = saved();
    assert_eq!(w["skills"][0]["version"], 2);
    let accepted: String = db.query_row(
        "SELECT json_extract(body,'$.exhibit.SkillChange.accepted.prompt') FROM assistant_messages WHERE json_type(body,'$.exhibit.SkillChange')='object'",
        [], |r| r.get(0)).unwrap();
    assert_eq!(accepted, "Compare first. Then show evidence.");
    assert_eq!(
        w["skills"][0]["prompt"],
        "Compare first. Then show evidence."
    );
    assert_eq!(w["today_skill"], w["skills"][0]["id"]);
    send(&mut app, "Check that suggestion again.")?;
    app.wait_for("text:That version changed.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(
        provider.requests()[4]["messages"]
            .to_string()
            .contains("skill_changed")
    );
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.wait_for("id:today-skill >> text:Lunch habits")?;
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Saved commands")?;
    app.press_ready("text:Lunch habits")?;
    app.press_ready("id:command-more")?;
    app.press_ready("text:Version history")?;
    app.press_ready("text:Restore this version")?;
    assert_eq!(
        app.screen().input_text("id:skill-prompt")?,
        Some("Review my lunch.")
    );
    assert_eq!(saved()["skills"][0]["version"], 2);
    app.press_ready("id:skill-save")?;
    let w = saved();
    assert_eq!(w["skills"][0]["version"], 3);
    assert_eq!(w["skills"][0]["prompt"], "Review my lunch.");
    assert_eq!(
        w["skills"][0]["history"][0]["skill"]["prompt"],
        "Compare first. Then show evidence."
    );
    assert_eq!(w["today_skill"], w["skills"][0]["id"]);
    assert_eq!(provider.requests().len(), 5);
    Ok(())
}

#[test]
fn save_user_message_as_command_without_replaying_or_replacing_a_draft() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let provider = Provider::new(vec![Reply::Text("Checked.")]);
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Compare lunch costs.")?;
    app.wait_for("text:Checked.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.type_ready("label:Message", "Keep this draft")?;
    app.long_press("text:Compare lunch costs.")?;
    app.press_ready("text:Save as command")?;
    app.wait_for("id:skill-prompt")?;
    assert_eq!(
        app.screen().input_text("id:skill-prompt")?,
        Some("Compare lunch costs.")
    );
    app.type_ready("id:skill-name", "Lunch costs")?;
    app.type_ready("id:skill-prompt", " Exclude weekends.")?;
    app.press_ready("text:Pin to Today")?;
    app.press_ready("id:save-message-command")?;
    app.wait_for_gone("id:save-message-command", GONE)?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Keep this draft")
    );
    app.clear_ready("label:Message")?;
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("id:today-skill")?;
    app.wait_for("id:active-skill")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Compare lunch costs. Exclude weekends.")
    );
    assert_eq!(provider.requests().len(), 1);
    Ok(())
}

#[test]
fn edited_skill_run_can_be_refined_from_its_reply_without_auto_sending() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let provider = Provider::new(vec![Reply::Text("The lunch records are ready.")]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved commands")?;
    app.press_ready("text:New command")?;
    app.type_ready("id:skill-name", "Lunch")?;
    app.type_ready("id:skill-prompt", "Review lunch.")?;
    app.press_ready("id:skill-save")?;
    app.press_ready("id:open-skill")?;
    app.wait_for("id:active-skill")?;
    send(&mut app, " List costs first.")?;
    app.wait_for("text:The lunch records are ready.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("label:Message options")?;
    app.press_ready("text:Improve this command")?;
    app.wait_until("improve request", GONE, |screen| {
        screen
            .input_text("label:Message")
            .ok()
            .flatten()
            .is_some_and(|s| s.contains("Lunch") && s.contains("List costs first."))
    })?;
    app.clear_ready("label:Message")?;
    drop(app);
    let next = Provider::new(vec![Reply::Text("Fresh context.")]);
    let (mut app, _) = start_in(Some(dir.path()), next.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "New question.")?;
    app.wait_for("text:Fresh context.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(!next.requests()[0].to_string().contains("List costs first."));
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Saved commands")?;
    app.press_ready("text:Lunch")?;
    app.press_ready("id:command-more")?;
    app.press_ready("text:Edit command")?;
    app.clear_ready("id:skill-name")?;
    app.type_ready("id:skill-name", "Midday")?;
    app.press_ready("id:skill-save")?;
    app.press_ready("id:command-more")?;
    app.press_ready("text:Review my last wording")?;
    app.wait_for("id:skill-prompt")?;
    assert_eq!(
        app.screen().input_text("id:skill-prompt")?,
        Some("Review lunch. List costs first.")
    );
    assert_eq!(provider.requests().len(), 1);
    Ok(())
}

#[test]
fn local_spending_defaults_do_not_crowd_out_or_leak_into_sleep_context() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    for (id, text, rule) in [
        ("style", "Short replies", json!({"kind":"brief"})),
        (
            "rent",
            "Leave my apartment out",
            json!({"kind":"exclude_spending","term":"Rent"}),
        ),
        (
            "travel",
            "Skip flights",
            json!({"kind":"exclude_spending","term":"Airline"}),
        ),
        ("sleep", "Sleep target is eight hours", Value::Null),
    ] {
        let body = json!({"id":id,"revision":id,"valid_from":"1970-01-01","updated_at_ms":1,
            "text":text,"preference":!rule.is_null(),"rule":rule});
        db.execute(
            "INSERT INTO assistant_memory_versions(memory_id,version,operation,schema_version,body)
            VALUES(?1,1,'create',1,?2)",
            rusqlite::params![id, body.to_string()],
        )
        .unwrap();
    }
    let provider = Provider::new(vec![Reply::Text("I have the target.")]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "Sleep target")?;
    app.wait_for("text:Included with this message · 4")?;
    app.press_ready("label:Send message")?;
    app.wait_for("text:I have the target.")?;
    let request = provider.requests()[0].to_string();
    assert!(request.contains("Sleep target is eight hours"));
    assert!(request.contains("Short replies"));
    assert!(!request.contains("Leave my apartment out"));
    assert!(!request.contains("Skip flights"));
    app.wait_for_gone("text:Stop", GONE)?;
    app.long_press("text:I have the target.")?;
    app.press_ready("text:Shared context")?;
    app.press_ready("text:Sleep target is eight hours")?;
    app.wait_for("text:Memory details")?;
    app.press_ready("text:Edit memory")?;
    app.wait_for("text:Save memory")?;
    assert_eq!(provider.requests().len(), 1);
    Ok(())
}

#[test]
fn recurring_correction_requires_two_owner_turns_and_confirmation() -> Result<(), String> {
    let correction = "Use cooked rice weight";
    let suggestion = json!({"text":correction,"corrections":[correction,correction]});
    let provider = Provider::new(vec![
        Reply::Tool("single", "propose_memory", suggestion.clone()),
        Reply::Text("Adjusted lunch."),
        Reply::Tool("again", "propose_memory", suggestion),
        Reply::Text("Adjusted dinner."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Use cooked rice weight for lunch.")?;
    app.wait_for("Adjusted lunch.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(
        provider.requests()[1]["messages"]
            .to_string()
            .contains("invalid_tool_arguments")
    );
    send(&mut app, "Use cooked rice weight for dinner too.")?;
    app.wait_for("Adjusted dinner.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Save memory")?;
    app.wait_for("Memory saved")?;
    Ok(())
}
