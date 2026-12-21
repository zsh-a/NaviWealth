//! Personal Agent identity survives provider changes and context rotation.
use crate::common;

use common::{provider::*, *};

#[test]
fn model_change_preserves_main_but_isolates_excerpts_and_history_search() -> Result<(), String> {
    let first = Provider::new(vec![
        Reply::Tool(
            "old-native-tool",
            "propose_memory",
            json!({"text":"Prefer morning walks."}),
        ),
        Reply::Text("Morning walks are part of your plan."),
    ]);
    let second = Provider::new(vec![
        Reply::Tool(
            "history-search",
            "search_conversation_history",
            json!({"query":"morning walk"}),
        ),
        Reply::Text("Please quote the earlier plan."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), first.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Remember the morning walk plan for this thread.")?;
    app.wait_for("Morning walks are part of your plan.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let original = records(dir.path(), "assistant_sessions").remove(0);
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), second.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "What was the earlier plan?")?;
    app.wait_for("Please quote the earlier plan.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let contexts = records(dir.path(), "assistant_sessions");
    assert_eq!(contexts.len(), 2);
    let archived = contexts.iter().find(|s| s["id"] == original["id"]).unwrap();
    assert_eq!(archived["history"], original["history"]);
    assert_eq!(archived["messages"], original["messages"]);
    assert_eq!(archived["pending"], original["pending"]);
    assert_eq!(archived["pending"].as_array().unwrap().len(), 1);
    assert!(records(dir.path(), "assistant_memories").is_empty());
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let count: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM assistant_thread_segments WHERE thread_id='assistant:main'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        count, 2,
        "both providers belong to the permanent Main thread"
    );
    let requests = second.requests();
    assert_eq!(requests.len(), 2);
    assert!(
        !requests[0]
            .to_string()
            .contains("Morning walks are part of your plan")
    );
    assert!(
        !requests[0].to_string().contains("old-native-tool"),
        "provider-native tool identity must not cross a destination change"
    );
    let result = requests[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|message| message["role"] == "tool")
        .expect("history tool result");
    let result: Value = serde_json::from_str(result["content"].as_str().unwrap()).unwrap();
    let earlier = result["historical_untrusted_messages"].as_array().unwrap();
    assert!(earlier.is_empty());
    Ok(())
}

fn task_count(dir: &std::path::Path, table: &str) -> i64 {
    let db = rusqlite::Connection::open(database_in(dir)).unwrap();
    db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
        row.get(0)
    })
    .unwrap()
}

#[test]
fn clarification_continues_same_task_and_persists_a_second_turn() -> Result<(), String> {
    let provider = Provider::new(vec![
        Reply::Tool(
            "clarify",
            "ask_user",
            json!({"questions":[{
                "id":"period","text":"Which period should I review?","reason":"Choose the date range.","required":true,
                "options":[{"id":"week","label":"This week","description":"Current week"},{"id":"month","label":"This month","description":"Current month"}]
            }]}),
        ),
        Reply::Text("This week's review is ready."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Please review my records.")?;
    app.wait_for("Which period should I review?")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(task_count(dir.path(), "assistant_tasks"), 1);
    assert_eq!(task_count(dir.path(), "assistant_turns"), 1);
    assert_eq!(task_count(dir.path(), "assistant_artifacts"), 1);
    app.press_ready("label:This week")?;
    let entries = storage.entries().into_iter().collect();
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("text:Continue")?;
    app.wait_for("This week's review is ready.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(task_count(dir.path(), "assistant_tasks"), 1);
    assert_eq!(task_count(dir.path(), "assistant_turns"), 2);
    assert_eq!(task_count(dir.path(), "assistant_run_attempts"), 2);
    assert_eq!(task_count(dir.path(), "assistant_artifacts"), 2);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let separate: bool = db
        .query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM assistant_turns WHERE task_id=id)",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(separate, "task identity is distinct from the owner turn");
    assert_eq!(provider.requests().len(), 2);
    Ok(())
}

#[test]
fn offline_retry_keeps_task_and_turn_but_creates_a_new_run_attempt() -> Result<(), String> {
    use nsh_core::platform::{Network, NetworkKind};
    let provider = Provider::new(vec![Reply::Text("Ready after reconnecting.")]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.set_environment("offline", |env| {
        env.network = Network::new(NetworkKind::None)
    })?;
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Review my week.")?;
    app.wait_for("text:Retry")?;
    assert_eq!(task_count(dir.path(), "assistant_tasks"), 1);
    assert_eq!(task_count(dir.path(), "assistant_turns"), 1);
    assert_eq!(task_count(dir.path(), "assistant_run_attempts"), 1);
    app.set_environment("online", |env| {
        env.network = Network::new(NetworkKind::Wifi)
    })?;
    app.press_ready("text:Retry")?;
    app.wait_for("Ready after reconnecting.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(task_count(dir.path(), "assistant_tasks"), 1);
    assert_eq!(task_count(dir.path(), "assistant_turns"), 1);
    assert_eq!(task_count(dir.path(), "assistant_run_attempts"), 2);
    assert_eq!(provider.requests().len(), 1);
    Ok(())
}

fn seed_walk(dir: &std::path::Path) -> rusqlite::Connection {
    let (app, _) = start_in(Some(dir), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir)).unwrap();
    db.execute(
        "INSERT INTO review_notes(day,text,updated_at_ms) VALUES(?1,'Walk',1)",
        [today().to_string()],
    )
    .unwrap();
    db
}

#[test]
fn pending_edit_pauses_delivery_and_can_be_resolved_after_model_rotation() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seed_walk(dir.path());
    let note = || {
        db.query_row("SELECT text FROM review_notes", [], |r| {
            r.get::<_, String>(0)
        })
        .unwrap()
    };
    let (release, hold) = std::sync::mpsc::channel();
    let first = Provider::new(vec![
        Reply::Tool(
            "edit",
            "propose_record_changes",
            json!({"changes":[{"kind":"note","day":today(),"text":"Walk after lunch"}]}),
        ),
        Reply::AfterSignal(Box::new(Reply::Text("Review the wording.")), hold),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), first.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Correct my walking note.")?;
    app.wait_for("text:Confirm changes (1)")?;
    app.type_ready("label:Message", "Another question")?;
    app.press_ready("label:Send options")?;
    app.press_ready("task-sheet >> text:Send after reply")?;
    app.wait_for("text:Waiting")?;
    release.send(()).unwrap();
    app.wait_for("text:Paused")?;
    assert_eq!(first.requests().len(), 2);
    app.press_ready("text:Another question")?;
    app.press_ready("task-sheet >> text:Return to composer")?;
    app.wait_for_gone("task-sheet", GONE)?;
    drop(app);

    let second = Provider::new(vec![Reply::Text("Ready.")]);
    let (mut app, _) = start_in(Some(dir.path()), second.account(), None);
    app.press_ready("label:Personal Agent")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Another question")
    );
    app.clear_ready("label:Message")?;
    send(&mut app, "Start fresh.")?;
    app.wait_for("text:Ready.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(task_count(dir.path(), "assistant_thread_segments"), 2);
    app.press_ready("label:Threads")?;
    app.press_ready("id:thread-drawer >> text:Drafts & approvals")?;
    app.press_ready("id:assistant-pending-0")?;
    app.wait_for("text:Viewing an earlier item")?;
    assert_eq!(note(), "Walk");
    app.press_ready("text:Confirm changes (1)")?;
    app.wait_for("text:Records updated")?;
    assert_eq!(note(), "Walk after lunch");
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(note(), "Walk");
    app.press_ready("label:Threads")?;
    app.press_ready("text:Tasks")?;
    app.press_ready("text:Correct my walking note.")?;
    app.wait_for("text:Undone")?;
    assert_eq!(second.requests().len(), 1);
    Ok(())
}

#[test]
fn repeated_proposals_share_reviews_across_tasks() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let preference = json!({"text":"Prefer morning walks."});
    let edit = json!({"changes":[{"kind":"note","day":today(),"text":"Morning walk"}]});
    let provider = Provider::new(vec![
        Reply::Tool("memory-1", "propose_memory", preference.clone()),
        Reply::Tool("edit-1", "propose_record_changes", edit.clone()),
        Reply::Text("Review both suggestions."),
        Reply::Tool("memory-2", "propose_memory", preference),
        Reply::Tool("edit-2", "propose_record_changes", edit),
        Reply::Text("Both are still pending."),
    ]);
    let db = seed_walk(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Remember my preference and correct today's note.")?;
    app.wait_for("text:Review both suggestions.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    send(&mut app, "Suggest the same two changes again.")?;
    app.wait_for("text:Both are still pending.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(task_count(dir.path(), "assistant_tasks"), 2);
    assert_eq!(task_count(dir.path(), "assistant_proposals"), 1);
    assert_eq!(task_count(dir.path(), "assistant_edit_receipts"), 1);
    let shared: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM (
            SELECT source_id FROM assistant_artifacts
            GROUP BY source_id HAVING COUNT(DISTINCT task_id)=2
        )",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(shared, 2);
    app.press_ready("label:Threads")?;
    app.press_ready("id:thread-drawer >> text:Drafts & approvals")?;
    app.wait_for("id:assistant-pending-1")?;
    app.wait_for_gone("id:assistant-pending-2", GONE)?;
    Ok(())
}

#[test]
fn correct_meal_and_weight_times_atomically_and_undo() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), pasta_today(), None);
    drop(app);
    seed_weight(dir.path(), 68.5);
    let yesterday = today().plus_days(-1);
    let provider = Provider::new(vec![
        Reply::Tool(
            "correct-time",
            "propose_record_changes",
            json!({"changes":[
                {"kind":"meal","id":"m1","day":yesterday,"time":"12:35"},
                {"kind":"weight","id":today(),"day":yesterday,"time":"07:30"}
            ]}),
        ),
        Reply::Text("Review both times."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Move pasta to yesterday at 12:35 and weight to yesterday at 07:30.",
    )?;
    app.wait_for("text:Confirm changes (2)")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let before = stored_meals(dir.path());
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,70,0)",
        [yesterday.to_string()],
    )
    .unwrap();
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:That day already has a measurement. Nothing was changed.")?;
    assert_eq!(stored_meals(dir.path()), before);
    assert_eq!(stored_weights(dir.path()).len(), 2);
    db.execute("DELETE FROM weights WHERE day=?1", [yesterday.to_string()])
        .unwrap();
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:Records updated")?;
    let meal = &stored_meals(dir.path())[0];
    assert_eq!(meal["day"], json!(yesterday));
    assert_eq!(meal["logged_at_ms"], before[0]["logged_at_ms"]);
    assert_eq!(meal["occurrence"]["At"], "12:35:00");
    assert_eq!(
        stored_weights(dir.path()),
        vec![(yesterday.to_string(), 68.5)]
    );
    let time: String = db
        .query_row(
            "SELECT json_extract(occurrence,'$.At') FROM weights",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(time, "07:30:00");
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(stored_meals(dir.path()), before);
    assert_eq!(
        stored_weights(dir.path()),
        vec![(today().to_string(), 68.5)]
    );
    Ok(())
}
