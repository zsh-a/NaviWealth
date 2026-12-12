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
        Reply::Text(r#"{"highlight":"coverage"}"#),
        Reply::Tool(
            "b",
            "analyze_records",
            json!({"group":"merchant","also_exclude":"gear"}),
        ),
        Reply::Text(r#"{"highlight":"leader"}"#),
        Reply::Tool(
            "review",
            "propose_review_plan",
            json!({"title":"Coffee check","steps":["category","merchant"],"period":"week","currency":"CNY","links":[{"step":"merchant","from":"category"}],"exclude":"skip"}),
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
    send(&mut app, "By merchant, also leave out gear.")?;
    app.wait_for("text:/Highest spending · Coffee B/")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(totals(), [2500, 1800]);
    send(
        &mut app,
        "Include gear again. Plan a category review then zoom in on the top category.",
    )?;
    app.wait_for("text:Plan ready.")?;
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
            "SELECT json_extract(body,'$.workspace.plan.done')
        FROM assistant_composers WHERE json_type(body,'$.workspace.plan')='object'",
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
    assert_eq!(model.requests().len(), 6);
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
    assert_eq!(updated[0]["id"], old[0]["id"]);
    assert_eq!(updated[0]["text"], "My monthly coffee budget is 300.");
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
    for choice in ["Mark as preference", "Only this thread", "Keep for 7 days"] {
        app.on_dialog(move |_| nsh_testing::DialogAnswer::Press(choice.into()));
        app.press_ready("label:Recall settings")?;
        app.wait(Duration::from_millis(90))?;
    }
    app.press_ready("text:Preferences")?;
    app.wait_for("text:I prefer short answers.")?;
    let old = records(dir.path(), "assistant_memories");
    assert_eq!(old[0]["preference"], true);
    assert!(old[0]["thread"].is_string() && old[0]["through"].is_string());
    app.press_ready("label:Edit memory")?;
    app.clear_ready("label:Memory text")?;
    app.type_ready("label:Memory text", "I prefer detailed answers.")?;
    app.press_ready("text:Save memory")?;
    app.wait_for("text:I prefer detailed answers.")?;
    let saved = records(dir.path(), "assistant_memories");
    for field in ["id", "thread", "through", "preference"] {
        assert_eq!(old[0][field], saved[0][field]);
    }
    app.press_ready("text:Expired")?;
    app.wait_for("text:No expired memories.")?;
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
    app.press_ready("id:assistant-scope")?;
    app.press_ready("id:advance-review")?;
    app.wait_for("id:assistant-report")?;
    app.press_ready("id:assistant-scope")?;
    app.press_ready("id:skip-review")?;
    app.wait_for("text:Daily steps · Skipped")?;
    app.press_ready("text:Save routine")?;
    app.wait_for("label:Remove routine")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:New topic")?;
    app.press_ready("text:Local analysis & plans")?;
    app.scroll("id:settings-scroll", nsh_core::geometry::Points(1100.0))?;
    app.press_ready("text:Use a routine from another thread")?;
    app.press_ready("id:reuse-routine")?;
    app.press_ready("id:assistant-scope")?;
    app.wait_for("id:advance-review")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let counts: (i64, i64, i64) = db.query_row(
        "SELECT count(*), sum(json_extract(body,'$.workspace.plan.done')),
        (SELECT count(*) FROM assistant_messages WHERE json_type(body,'$.exhibit.Report')='object')
        FROM assistant_composers WHERE json_extract(body,'$.workspace.plan.links[0].when')='decreased'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).unwrap();
    assert_eq!(counts, (2, 2, 1));
    assert_eq!(model.requests().len(), 2);
    Ok(())
}

#[test]
fn local_insights_can_be_disabled_and_restored_without_a_model() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let meals = (1..=35)
        .map(|i| {
            let mut meal = food_meal(
                &format!("Lunch {i}"),
                if i <= 7 { 300. } else { 180. },
                Nutrients::new(320., 10., 45., 11.),
            );
            meal.day = today().plus_days(-i);
            meal
        })
        .collect::<Vec<_>>();
    let (mut app, storage) = start_in(Some(dir.path()), meal_entries(&meals), None);
    app.wait_for("id:today-insight")?;
    app.press_ready("id:today-insight")?;
    app.press_ready("text:Explore report")?;
    app.wait_for("id:assistant-report")?;
    let report = &records(dir.path(), "assistant_sessions")[0]["messages"][0]["exhibit"]["Report"];
    assert_eq!(report["now"]["value"], 6720);
    assert_eq!(report["before"]["value"], 16128);
    app.press_ready("id:assistant-scope")?;
    app.press_ready("id:insight-profile")?;
    app.press_ready("text:Disable local insights")?;
    app.wait_for("text:Enable local insights")?;
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    app.press_ready("id:assistant-scope")?;
    app.wait_for("text:Local insights off")?;
    app.press_ready("id:insight-profile")?;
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
    for line in [
        "My monthly coffee budget is 250.",
        "My monthly coffee budget is 300.",
    ] {
        app.press_ready("text:Add memory")?;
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
