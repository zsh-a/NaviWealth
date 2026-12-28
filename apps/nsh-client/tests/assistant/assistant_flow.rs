//! Real provider SSE over loopback through the NSH UI and SQLite host tools.
//! No external model, search service, or model-side fake host is involved.
use crate::common;

use common::provider::*;

#[test]
fn known_offline_retains_one_message_until_explicit_retry_online() -> Result<(), String> {
    use nsh_core::platform::{Network, NetworkKind};
    let model = Provider::new(vec![propose(vec![meal_record()])]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.set_environment("offline", |e| e.network = Network::new(NetworkKind::None))?;
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Lunch noodles")?;
    app.wait_for("text:/NET-OFFLINE/")?;
    app.wait_for("text:Retry")?;
    assert!(model.requests().is_empty());
    assert!(stored_meals(dir.path()).is_empty());
    assert!(records(dir.path(), "capture_drafts").is_empty());
    let session = records(dir.path(), "assistant_sessions")[0].clone();
    assert_eq!(session["status"], "failed");
    assert_eq!(session["messages"].as_array().unwrap().len(), 1);
    app.press_ready("text:Retry")?;
    assert!(model.requests().is_empty());
    app.set_environment("online", |e| e.network = Network::new(NetworkKind::Wifi))?;
    app.wait(Duration::from_millis(100))?;
    assert!(model.requests().is_empty(), "reconnect never auto-replays");
    app.press_ready("text:Retry")?;
    wait_card(&mut app)?;
    assert_eq!(model.requests().len(), 1);
    assert!(stored_meals(dir.path()).is_empty());
    assert_eq!(
        records(dir.path(), "assistant_sessions")[0]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["role"] == "user")
            .count(),
        1
    );
    Ok(())
}
use common::*;

#[test]
fn waiting_text_is_a_paused_draft_after_restart() -> Result<(), String> {
    let provider = Provider::new(vec![Reply::StreamAndWait]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Review last week")?;
    app.wait_for("text:Model is thinking…")?;
    app.type_ready("label:Message", "Next week too")?;
    app.press_ready("label:Send options")?;
    app.press_ready("task-sheet >> text:Send after reply")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Waiting")?;
    assert_eq!(app.screen().input_text("label:Message")?, Some(""));
    let entries = storage.entries().into_iter().collect();
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("text:Paused")?;
    app.wait_for("text:Next week too")?;

    // With unsent text, withdrawal must preserve both drafts separately.
    app.type_ready("label:Message", "Unsent note")?;
    app.press_ready("text:Next week too")?;
    app.press_ready("task-sheet >> text:Swap with draft (pause draft)")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Unsent note")?;
    app.wait_for("text:Paused")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Next week too")
    );
    assert_eq!(provider.requests().len(), 1);
    Ok(())
}

#[test]
fn native_partial_message_displays_thinking_before_completion() -> Result<(), String> {
    let provider = Provider::new(vec![Reply::StreamAndWait]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Check this image description")?;
    app.wait_for("text:Working")?;
    app.wait_for("text:Model is thinking…")?;
    app.press_ready("text:Model is thinking…")?;
    app.wait_for("Round 1")?;
    app.wait_for("Model thinking")?;
    app.wait_for("Checking the image.")?;
    app.press_ready("text:Stop")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(provider.requests().len(), 1);
    Ok(())
}

#[test]
fn photo_run_details_show_reasoning_and_each_tool_outcome_after_restart() -> Result<(), String> {
    let mut meal = meal_record();
    meal.as_object_mut().unwrap().remove("evidence");
    meal["images"] = json!([1]);
    let provider = Provider::new(vec![
        Reply::ThinkingThenTool(
            "Checking the photo.",
            "bad",
            "propose_record",
            json!({"private_marker":42}),
        ),
        Reply::Tool(
            "good",
            "propose_record",
            json!({"text":"Lunch draft","records":[meal]}),
        ),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    picks_a_photo(&mut app);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_for("label:Remove photo")?;
    app.press_ready("label:Send message")?;
    app.wait_for("Review before saving")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let session = records(dir.path(), "assistant_sessions").remove(0);
    assert!(
        session["messages"][0].get("run_steps").is_none(),
        "the native turn is already durable"
    );
    let tool_ids: Vec<_> = session["history"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["kind"] == "tool_result")
        .map(|entry| entry["toolCallId"].as_str().unwrap())
        .collect();
    assert_eq!(tool_ids, ["bad", "good"]);
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("text:Steps that failed · 1")?;
    app.wait_for("Round 1")?;
    app.wait_for("Checking the photo.")?;
    app.wait_for("Invalid tool arguments")?;
    app.wait_for("Call ID bad")?;
    app.wait_for("Round 2")?;
    app.wait_for("Completed")?;
    app.wait_for("Call ID good")?;
    assert_eq!(provider.requests().len(), 2);
    assert!(stored_meals(dir.path()).is_empty());
    Ok(())
}

#[test]
fn minimal_multi_food_meal_photo_succeeds_without_errors_and_surfaces_specific_failures()
-> Result<(), String> {
    let invalid_catalog_meal = json!({
        "text": "Lunch",
        "records": [{
            "kind": "meal",
            "day": today().to_string(),
            "slot": "lunch",
            "images": [1],
            "meal": {
                "title": "Lunch set",
                "foods": [{
                    "name": "White rice",
                    "grams": 150,
                    "catalog_id": "unknown-fdc",
                    "per_100g": {"kcal": 130, "protein": 2.7, "carbs": 28, "fat": 0.3}
                }]
            }
        }]
    });
    let valid_multi_food = json!({
        "text": "Lunch: noodles, greens and soy milk",
        "records": [{
            "kind": "meal",
            "day": today().to_string(),
            "slot": "lunch",
            "images": [1],
            "meal": {
                "title": "Noodle lunch set",
                "foods": [
                    {"name": "Beef noodles", "grams": 380, "per_100g": {"kcal": 125, "protein": 7.5, "carbs": 16, "fat": 3.2}},
                    {"name": "Bok choy", "grams": 120, "per_100g": {"kcal": 55, "protein": 2.1, "carbs": 4.2, "fat": 3.1}},
                    {"name": "Soy milk", "grams": 250, "per_100g": {"kcal": 33, "protein": 3.0, "carbs": 1.8, "fat": 1.6}}
                ]
            }
        }]
    });
    let provider = Provider::new(vec![
        Reply::Tool("call-bad-catalog", "propose_record", invalid_catalog_meal),
        Reply::Tool("call-multi-food", "propose_record", valid_multi_food),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    picks_a_photo(&mut app);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_for("label:Remove photo")?;
    app.press_ready("label:Send message")?;
    app.wait_for("Review before saving")?;
    app.wait_for("Beef noodles")?;
    app.wait_for("Bok choy")?;
    app.wait_for("Soy milk")?;
    app.wait_for_gone("text:Stop", GONE)?;
    // Verify the model received the specific catalog error code on retry.
    let retry_request = &provider.requests()[1];
    assert!(
        retry_request["messages"]
            .to_string()
            .contains("capture_invalid_meal_catalog"),
        "retry prompt should carry the exact validation diagnostic"
    );
    app.press_ready("text:Steps that failed · 1")?;
    app.wait_for("Unknown food catalog ID")?;
    app.wait_for("Call ID call-bad-catalog")?;
    app.wait_for("Call ID call-multi-food")?;
    Ok(())
}

#[test]
fn confirmed_memory_is_recalled_by_a_new_conversation_after_restart() -> Result<(), String> {
    let provider = Provider::new(vec![
        Reply::Tool(
            "call-save",
            "propose_memory",
            json!({"text":"Prefer vegetarian lunches."}),
        ),
        Reply::Text("Please review the memory suggestion."),
        Reply::Tool(
            "call-recall",
            "memory_search",
            json!({"query":"vegetarian"}),
        ),
        Reply::Text("Your saved preference is vegetarian lunches."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Remember that I prefer vegetarian lunches.")?;
    app.wait_for("Please review the memory suggestion.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(records(dir.path(), "assistant_memories").is_empty());
    let sessions = records(dir.path(), "assistant_sessions");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0]["pending"].as_array().unwrap().len(), 1);
    assert_eq!(
        provider.requests().len(),
        2,
        "tool loop continued through real HTTP"
    );
    app.press_ready("text:Save memory")?;
    app.wait_for("Memory saved")?;
    let memories = records(dir.path(), "assistant_memories");
    assert_eq!(memories.len(), 1);
    assert_eq!(memories[0]["text"], "Prefer vegetarian lunches.");
    assert_eq!(memories[0]["source_session"], sessions[0]["id"]);
    let kept = records(dir.path(), "assistant_sessions");
    assert!(kept[0]["pending"].as_array().unwrap().is_empty());
    assert_eq!(kept[0]["action_outcomes"][0]["status"], "confirmed");
    assert!(!kept[0].to_string().contains("synthetic-owner-key"));
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("Please review the memory suggestion.")?;
    settle();
    assert_eq!(
        provider.requests().len(),
        2,
        "restart does not replay completed work"
    );
    app.press_ready("label:Threads")?;
    app.press_ready("text:New topic")?;
    send(&mut app, "What lunch preference did I save?")?;
    app.wait_for("Your saved preference is vegetarian lunches.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let requests = provider.requests();
    assert_eq!(requests.len(), 4);
    let tool_result = requests[3]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|message| message["role"] == "tool")
        .expect("memory tool result");
    let content: Value = serde_json::from_str(tool_result["content"].as_str().unwrap()).unwrap();
    assert_eq!(content["memories"][0]["text"], "Prefer vegetarian lunches.");
    let sessions = records(dir.path(), "assistant_sessions");
    assert_eq!(sessions.len(), 2);
    assert!(
        sessions
            .iter()
            .any(|s| s["messages"][0]["recalled"] == json!([memories[0]["revision"]]))
    );
    Ok(())
}

#[test]
fn cancelling_after_a_proposal_preserves_one_unapproved_action_across_restart() -> Result<(), String>
{
    let provider = Provider::new(vec![
        Reply::Tool(
            "call-before-stop",
            "propose_memory",
            json!({"text":"Walk for short trips."}),
        ),
        Reply::Wait,
        Reply::Text("Continued without another proposal."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Remember to walk for short trips.")?;
    provider.wait_for_requests(2)?;
    app.press_ready("label:Back")?;
    app.wait(Duration::from_millis(800))?;
    app.press_ready("id:home-activity")?;
    app.press_ready("text:Stop")?;
    app.wait_for_gone("id:home-activity", GONE)?;
    app.wait_for_gone("text:Stop", GONE)?;
    let before = records(dir.path(), "assistant_sessions");
    assert_eq!(before[0]["status"], "interrupted");
    assert_eq!(before[0]["pending"].as_array().unwrap().len(), 1);
    assert!(records(dir.path(), "assistant_memories").is_empty());
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("Walk for short trips.")?;
    app.press_ready("text:Continue")?;
    app.wait_for_gone("text:Continue", GONE)?;
    settle();
    assert!(
        records(dir.path(), "assistant_sessions")[0]["composer"]
            .as_str()
            .is_some_and(|text| text.starts_with("Continue from the last completed step."))
    );
    assert_eq!(provider.requests().len(), 2);
    assert_eq!(
        records(dir.path(), "assistant_sessions")[0]["pending"],
        before[0]["pending"]
    );
    assert!(records(dir.path(), "assistant_memories").is_empty());
    app.press_ready("text:Save memory")?;
    app.wait_for("Memory saved")?;
    assert_eq!(records(dir.path(), "assistant_memories").len(), 1);
    assert_eq!(
        provider.requests().len(),
        2,
        "confirmation itself makes no model call"
    );
    app.press_ready("label:Send message")?;
    app.wait_for("text:Continued without another proposal.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(provider.requests().len(), 3);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*), count(DISTINCT task_id) FROM assistant_turns",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        )
        .unwrap(),
        (2, 1)
    );
    Ok(())
}

#[test]
fn structured_records_survive_restart_then_edit_save_and_undo_without_recognition()
-> Result<(), String> {
    let mut money = money_record("35.00");
    money.as_object_mut().unwrap().remove("evidence");
    money["money"]["account"] = Value::Null;
    let mut meal = meal_record();
    meal.as_object_mut().unwrap().remove("evidence");
    let provider = Provider::new(vec![
        Reply::Tool(
            "call-structured",
            "propose_record",
            json!({
                "text":"Lunch cost 35 CNY and I ate beef noodles with rice.","records":[money,meal]
            }),
        ),
        Reply::Text("This draft is still pending; we can keep talking."),
        Reply::Text("The meal and payment were saved."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    seed_accounts(
        dir.path(),
        &[(
            "资产:Cash",
            Some(navi_finance::account::AccountPurpose::Bank),
        )],
    );
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Record lunch 35 CNY and the noodles and rice I ate.",
    )?;
    app.wait_for("Review before saving")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(
        provider.requests().len(),
        1,
        "record card ends this model turn"
    );
    let draft = records(dir.path(), "capture_drafts")[0].clone();
    assert!(stored_meals(dir.path()).is_empty());
    send(&mut app, "Can we keep talking while I check this?")?;
    app.wait_for("This draft is still pending; we can keep talking.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(records(dir.path(), "capture_drafts")[0], draft);
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("Which account was used?")?;
    assert_eq!(provider.requests().len(), 2, "restart does not replay work");
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    app.press_ready("label:Account, Choose account")?;
    app.press_ready("label:Cash, Bank account · CNY")?;
    app.wait_for("label:Account, Cash")?;
    app.press_ready("Edit amount")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "35.05")?;
    app.press_ready("text:Done editing")?;
    // The business write and conversation receipt must roll back together.
    db.execute_batch("CREATE TRIGGER reject_confirmation BEFORE UPDATE ON assistant_sessions BEGIN SELECT RAISE(ABORT,'disk failure'); END;").unwrap();
    app.press_ready("text:/^Confirm and save/")?;
    settle();
    assert!(stored_meals(dir.path()).is_empty());
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    assert_eq!(records(dir.path(), "capture_drafts").len(), 1);
    db.execute_batch("DROP TRIGGER reject_confirmation")
        .unwrap();
    app.press_ready("text:/^Confirm and save/")?;
    app.wait_for("Saved 2 records")?;
    let saved = navi_finance::repository::transactions(&db).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(
        saved[0].amount_in(&navi_finance::account::Account::parse("资产:Cash").unwrap()),
        -3505
    );
    assert_eq!(stored_meals(dir.path()).len(), 1);
    assert!(records(dir.path(), "capture_drafts").is_empty());
    assert_eq!(
        records(dir.path(), "assistant_sessions")[0]["record_actions"][0]["status"],
        "saved"
    );
    send(&mut app, "Did I save these records?")?;
    app.wait_for("The meal and payment were saved.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(
        provider.requests()[2]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains("record_actions")
    );
    app.press_ready("text:Undo")?;
    app.wait_for("Save undone")?;
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    assert!(stored_meals(dir.path()).is_empty());
    assert_eq!(
        records(dir.path(), "assistant_sessions")[0]["record_actions"][0]["status"],
        "undone"
    );
    assert_eq!(
        provider.requests().len(),
        3,
        "review, edit, save and Undo make no model request"
    );
    Ok(())
}

#[test]
fn browse_all_records_without_a_keyword_and_continue_older_windows() -> Result<(), String> {
    let provider = Provider::new(vec![
        Reply::Tool(
            "wide",
            "read_records",
            json!({"kind":"all","from":"2000-01-01","to":"2025-10-01"}),
        ),
        Reply::Text("Window inspected."),
    ]);
    let (mut app, _) = start(provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Browse everything since 2000.")?;
    app.wait_for("Window inspected.")?;
    let requests = provider.requests();
    let result = requests[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "tool")
        .unwrap();
    let page: Value = serde_json::from_str(result["content"].as_str().unwrap()).unwrap();
    assert_eq!(page["kind"], "all");
    assert_eq!(page["next_window"]["from"], "2000-01-01");
    assert_eq!(page["next_window"]["kind"], "timeline");
    let next: navi_health::meal::Day = page["next_window"]["to"].as_str().unwrap().parse().unwrap();
    assert_eq!(next.plus_days(1).to_string(), page["from"]);
    Ok(())
}

#[test]
fn receipt_discovery_keeps_actions_and_evidence_in_both_app_scopes() -> Result<(), String> {
    let mut lookup = json!({"task":"Check a race entry", "related":{
        "kind":"receipt","merchant":"Demo","amount":"12.00","currency":"CNY"
    }});
    let first = lookup.clone();
    lookup["scope"] = json!("app");
    lookup["query"] = json!("budget");
    let provider = Provider::new(vec![
        Reply::Batch(vec![
            ("first", "find_actions", first),
            ("second", "find_actions", lookup),
        ]),
        Reply::Text("Checked both lookups."),
    ]);
    let (mut app, _) = start(provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Check this receipt.")?;
    app.wait_for("Checked both lookups.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let requests = provider.requests();
    let replies = requests[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .collect::<Vec<_>>();
    assert_eq!(replies.len(), 2);
    for (reply, id) in replies.iter().zip(["first", "second"]) {
        assert_eq!(reply["tool_call_id"], id);
        let page: Value = serde_json::from_str(reply["content"].as_str().unwrap()).unwrap();
        assert!(!page["actions"].as_array().unwrap().is_empty());
        assert_eq!(page["related_records"]["purchases"], json!([]));
    }
    Ok(())
}

#[test]
fn aggregate_tools_continue_the_real_provider_loop_and_preserve_missing_data() -> Result<(), String>
{
    let provider = Provider::new(vec![
        Reply::Tool(
            "call-finance",
            "summarize_finances",
            json!({"period":"month"}),
        ),
        Reply::Tool("call-health", "summarize_health", json!({"period":"week"})),
        Reply::Text("There are no logged observations for these periods."),
    ]);
    let (mut app, _) = start(provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Review my finances and health.")?;
    app.wait_for("There are no logged observations for these periods.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let requests = provider.requests();
    assert_eq!(requests.len(), 3);
    let tool_result = |id| -> Value {
        let message = requests[2]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["role"] == "tool" && m["tool_call_id"] == id)
            .unwrap();
        serde_json::from_str(message["content"].as_str().unwrap()).unwrap()
    };
    let finance = tool_result("call-finance");
    assert_eq!(finance["net_worth"]["status"], "no_records");
    assert_eq!(
        finance["currencies"][0]["spending"]["current_minor_units"],
        "0"
    );
    assert_eq!(
        finance["currencies"][0]["spending"]["comparison_available"],
        false
    );
    let health = tool_result("call-health");
    assert_eq!(health["current"]["nutrition"]["logged_days"], 0);
    assert!(health["current"]["nutrition"]["average_per_logged_day"].is_null());
    assert!(health["current"]["weight"]["trend_change_kg"].is_null());
    Ok(())
}

/// Grow a real provider-native transcript while the app is stopped. Display
/// messages stay short so this fixture measures context handling, not scrolling.
fn seed_long_history(dir: &Path) -> Vec<Value> {
    let mut session = records(dir, "assistant_sessions").remove(0);
    let pair = session["history"].as_array().unwrap().clone();
    assert_eq!(pair.len(), 2);
    let mut history = Vec::new();
    // Exceed the 256K profile's text ceiling. Five 11.7 KB turns fit in
    // each 64 KB summary batch; the second batch makes room for the reply.
    let repetitions = 900;
    for index in 0..83 {
        let mut user = pair[0].clone();
        user["content"] = json!(format!(
            "Earlier turn {index}: travel choice is a red bicycle. {}",
            "past details ".repeat(repetitions)
        ));
        history.push(user);
        history.push(pair[1].clone());
    }
    session["history"] = json!(history);
    session["context_summary"] = Value::Null;
    let db = rusqlite::Connection::open(database_in(dir)).unwrap();
    common::provider::write_assistant_record(&db, &session);
    history
}

#[test]
fn short_turn_rollover_summarizes_the_gap_once_and_keeps_the_original() -> Result<(), String> {
    let provider = Provider::new(vec![
        Reply::Text("Recent visible answer."),
        Reply::Text(
            r#"{"goal":"archived cycling trip","constraints":"","decisions":"red bicycle","evidence":"","pending":""}"#,
        ),
        Reply::Text("First answer after rollover."),
        Reply::Text("Second answer after restart."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Last visible question")?;
    app.wait_for("Recent visible answer.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let entries: Vec<_> = storage.entries().into_iter().collect();
    drop(app);
    let mut original = records(dir.path(), "assistant_sessions").remove(0);
    let pair = original["history"].as_array().unwrap().clone();
    let mut history = pair.iter().cycle().take(1000).cloned().collect::<Vec<_>>();
    history[0]["content"] = json!("Early choice: red bicycle");
    history[500]["content"] = json!("Uncovered middle choice");
    original["history"] = json!(history);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    common::provider::write_assistant_record(&db, &original);
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), entries.clone(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Continue after rollover")?;
    app.wait_for("First answer after rollover.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let sessions = records(dir.path(), "assistant_sessions");
    assert_eq!(sessions.len(), 2);
    let archive = sessions.iter().find(|v| v["id"] == original["id"]).unwrap();
    assert_eq!(archive["history"], original["history"]);
    assert_eq!(archive["context_summary"]["covered_messages"], 1000);
    let requests = provider.requests();
    assert_eq!(requests.len(), 3);
    let source = requests[1]["messages"].to_string();
    assert!(source.contains("Early choice") && source.contains("Uncovered middle choice"));
    assert!(!source.contains("Continue after rollover"));
    let input = requests[2]["messages"].as_array().unwrap();
    assert!(
        input
            .iter()
            .any(|m| m["role"] == "user" && m.to_string().contains("archived cycling trip"))
    );
    assert!(
        input
            .iter()
            .any(|m| m["role"] == "user" && m.to_string().contains("Recent visible answer."))
    );
    assert!(
        !input
            .iter()
            .any(|m| m["role"] == "system" && m.to_string().contains("Recent visible answer."))
    );
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "What did we choose?")?;
    app.wait_for("Second answer after restart.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(provider.requests().len(), 4);
    assert!(
        provider.requests()[3]
            .to_string()
            .contains("archived cycling trip")
    );
    Ok(())
}

#[test]
fn long_conversation_summary_survives_restart_without_replaying_or_resummarizing()
-> Result<(), String> {
    let provider = Provider::new(vec![
        Reply::Text("Initial conversation saved."),
        Reply::Text(
            r#"{"goal":"Travel plan: red bicycle.","constraints":"","decisions":"","evidence":"","pending":""}"#,
        ),
        Reply::Text(
            r#"{"goal":"The owner chose a red bicycle for travel. No record or memory was saved.","constraints":"","decisions":"","evidence":"","pending":""}"#,
        ),
        Reply::Text("We can continue using your earlier travel choice."),
        Reply::Text("Your earlier choice was a red bicycle."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Start a conversation about travel.")?;
    app.wait_for("Initial conversation saved.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let entries: Vec<_> = storage.entries().into_iter().collect();
    drop(app);
    let original = seed_long_history(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), entries.clone(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Continue our travel plan.")?;
    app.wait_for("We can continue using your earlier travel choice.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let session = records(dir.path(), "assistant_sessions").remove(0);
    let summary = session["context_summary"].clone();
    assert!(summary["covered_messages"].as_u64().unwrap() > 0);
    assert!(summary["text"].as_str().unwrap().contains("red bicycle"));
    assert_eq!(
        &session["history"].as_array().unwrap()[..original.len()],
        original.as_slice()
    );
    assert!(session["pending"].as_array().unwrap().is_empty());
    assert!(records(dir.path(), "assistant_memories").is_empty());
    assert!(records(dir.path(), "capture_drafts").is_empty());
    let requests = provider.requests();
    assert_eq!(
        requests.len(),
        4,
        "two bounded summary requests followed by the actual answer"
    );
    assert!(
        requests[1]
            .get("tools")
            .is_none_or(|tools| tools.as_array().is_some_and(Vec::is_empty)),
        "summary calls cannot execute host tools"
    );
    assert!(requests[1]["messages"].to_string().contains("red bicycle"));
    assert!(
        requests[2]["messages"]
            .to_string()
            .contains("Travel plan: red bicycle.")
    );
    assert!(
        requests[2]
            .get("tools")
            .is_none_or(|v| v.as_array().unwrap().is_empty())
    );
    assert_eq!(
        session["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["text"]
                .as_str()
                .is_some_and(|s| s.starts_with("Earlier conversation summarized")))
            .count(),
        1
    );
    assert!(requests[3]["messages"].as_array().unwrap().iter().any(|m| {
        m["role"] == "user"
            && m["content"]
                .to_string()
                .contains("No record or memory was saved")
    }));
    assert!(
        !requests[3]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["role"] == "system"
                && m["content"]
                    .to_string()
                    .contains("No record or memory was saved")),
        "summary text is not promoted to system instructions"
    );
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    settle();
    assert_eq!(
        provider.requests().len(),
        4,
        "startup neither summarizes nor replays tools"
    );
    send(&mut app, "What transport did I choose earlier?")?;
    app.wait_for("Your earlier choice was a red bicycle.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(
        provider.requests().len(),
        5,
        "saved summary is reused while recent context still fits"
    );
    assert_eq!(
        records(dir.path(), "assistant_sessions")[0]["context_summary"],
        summary
    );
    assert!(records(dir.path(), "assistant_memories").is_empty());
    Ok(())
}

#[test]
fn stopping_during_summary_does_not_publish_it_or_resume_it_after_restart() -> Result<(), String> {
    let provider = Provider::new(vec![
        Reply::Text("Initial conversation saved."),
        Reply::Wait,
        Reply::Text(
            r#"{"goal":"Travel plan: red bicycle.","constraints":"","decisions":"","evidence":"","pending":""}"#,
        ),
        Reply::Text(
            r#"{"goal":"Earlier travel plans kept intact.","constraints":"","decisions":"","evidence":"","pending":""}"#,
        ),
        Reply::Text("Continued after your explicit retry."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Start a conversation about travel.")?;
    app.wait_for("Initial conversation saved.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let entries: Vec<_> = storage.entries().into_iter().collect();
    drop(app);
    let original = seed_long_history(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), entries.clone(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Continue our travel plan.")?;
    app.wait_for("Summarizing earlier conversation…")?;
    provider.wait_for_requests(2)?;
    app.press_ready("text:Stop")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let stopped = records(dir.path(), "assistant_sessions").remove(0);
    assert_eq!(stopped["status"], "interrupted");
    assert!(stopped["context_summary"].is_null());
    assert_eq!(
        &stopped["history"].as_array().unwrap()[..original.len()],
        original.as_slice()
    );
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    settle();
    assert_eq!(provider.requests().len(), 2);
    assert_eq!(
        records(dir.path(), "assistant_sessions")[0]["status"],
        "interrupted"
    );
    assert!(records(dir.path(), "assistant_memories").is_empty());
    app.press_ready("text:Retry")?;
    app.wait_for("Continued after your explicit retry.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let retried = records(dir.path(), "assistant_sessions").remove(0);
    assert_eq!(
        &retried["history"].as_array().unwrap()[..original.len()],
        original.as_slice(),
        "summary cancellation did not append a user turn, so retry must not truncate the last completed turn"
    );
    assert_eq!(provider.requests().len(), 5);
    Ok(())
}

#[test]
fn a_tool_call_in_a_summary_is_discarded_and_never_reaches_host_confirmation() -> Result<(), String>
{
    let provider = Provider::new(vec![
        Reply::Text("Initial conversation saved."),
        Reply::Tool(
            "forbidden-summary-tool",
            "propose_memory",
            json!({"text":"This must never become a proposal."}),
        ),
        Reply::Text("Continuing with the recent conversation."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Start a conversation about travel.")?;
    app.wait_for("Initial conversation saved.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let original = seed_long_history(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Continue our travel plan.")?;
    app.wait_for("Continuing with the recent conversation.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let kept = records(dir.path(), "assistant_sessions").remove(0);
    assert_eq!(kept["status"], "idle");
    assert!(kept["context_summary"].is_null());
    assert!(kept["pending"].as_array().unwrap().is_empty());
    assert!(!kept.to_string().contains("forbidden-summary-tool"));
    assert!(kept["messages"].as_array().unwrap().iter().any(|m| {
        m["text"]
            .as_str()
            .is_some_and(|text| text.contains("outside this request's context"))
    }));
    assert_eq!(
        &kept["history"].as_array().unwrap()[..original.len()],
        original.as_slice()
    );
    assert!(records(dir.path(), "assistant_memories").is_empty());
    assert!(records(dir.path(), "capture_drafts").is_empty());
    assert_eq!(provider.requests().len(), 3);
    Ok(())
}

#[test]
fn image_questions_restart_revision_and_receipt_share_one_conversation() -> Result<(), String> {
    let mut meal = meal_record();
    meal.as_object_mut().unwrap().remove("evidence");
    meal["images"] = json!([1]);
    let mut revised = meal.clone();
    revised["meal"]["foods"][0]["name"] = json!("Half portion noodles");
    let provider = Provider::new(vec![
        Reply::Tool(
            "call-question",
            "ask_user",
            json!({"questions":[{
                "id":"portion","text":"Did you eat the whole portion?","reason":"This changes the estimated amount.","required":true,
                "options":[{"id":"half","label":"Half the portion","description":"About half was eaten"},{"id":"all","label":"All of it","description":"The whole meal"}]
            }]}),
        ),
        Reply::Tool(
            "call-photo",
            "propose_record",
            json!({"text":"Meal estimated from your photo.","records":[meal]}),
        ),
        Reply::Revise(json!({"text":"Updated the portion in your draft.","records":[revised]})),
        Reply::Text("You can continue this conversation after saving."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    picks_a_photo(&mut app);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_for("label:Remove photo")?;
    app.press_ready("label:Send message")?;
    app.wait_for("Did you eat the whole portion?")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(provider.requests().len(), 1);
    app.press_ready("label:Half the portion")?;
    let before = records(dir.path(), "assistant_sessions")[0].clone();
    assert_eq!(
        before["pending"][0]["kind"]["answers"][0]["option_id"],
        "half"
    );
    assert!(
        !before["history"].to_string().contains("base64"),
        "provider history must not persist encoded images"
    );
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("Did you eat the whole portion?")?;
    app.press_ready("text:Continue")?;
    app.wait_for("Review before saving")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(provider.requests().len(), 2);
    let second = provider.requests()[1].clone();
    assert!(
        second["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|message| message["role"] == "user"
                && message["content"].to_string().contains("image_url"))
    );
    assert!(second["messages"].to_string().contains("Half the portion"));
    let first_draft = records(dir.path(), "capture_drafts")[0].clone();
    assert!(
        !first_draft["transcript"][0]["Owner"]["images"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    send(
        &mut app,
        "Actually the noodles were half a portion; correct that card.",
    )?;
    app.wait_for("Half portion noodles")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let updated = records(dir.path(), "capture_drafts");
    assert_eq!(updated.len(), 1);
    assert_eq!(updated[0]["id"], first_draft["id"]);
    app.press_ready("text:/^Confirm and save/")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(stored_meals(dir.path()).len(), 1);
    send(&mut app, "Thanks, can we continue?")?;
    app.wait_for("You can continue this conversation after saving.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(records(dir.path(), "assistant_sessions").len(), 1);
    assert_eq!(provider.requests().len(), 4);
    assert!(
        !provider.requests()[3]["messages"]
            .to_string()
            .contains("image_url"),
        "automatically carried images do not turn every future message into another image upload"
    );
    Ok(())
}

#[test]
fn image_only_interruption_retries_one_user_turn_and_creates_one_card() -> Result<(), String> {
    let mut meal = meal_record();
    meal.as_object_mut().unwrap().remove("evidence");
    meal["images"] = json!([1]);
    let provider = Provider::new(vec![
        Reply::Wait,
        Reply::Tool(
            "call-retry",
            "propose_record",
            json!({"text":"Your meal draft is ready.","records":[meal]}),
        ),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    picks_a_photo(&mut app);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_for("label:Remove photo")?;
    app.press_ready("label:Send message")?;
    provider.wait_for_requests(1)?;
    app.press_ready("text:Stop")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Retry")?;
    app.wait_for("Review before saving")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    let users = |request: &Value| {
        request["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["role"] == "user")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        users(&requests[0]),
        users(&requests[1]),
        "retry preserves the exact photo turn without duplicating it"
    );
    assert_eq!(records(dir.path(), "capture_drafts").len(), 1);
    assert!(stored_meals(dir.path()).is_empty());
    let session = records(dir.path(), "assistant_sessions").remove(0);
    assert_eq!(
        session["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["role"] == "user")
            .count(),
        1
    );
    app.press_ready("text:/^Confirm and save/")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(stored_meals(dir.path()).len(), 1);
    Ok(())
}

#[test]
fn backfill_requires_date_resolution_and_a_separate_save() -> Result<(), String> {
    let yesterday = today().plus_days(-1);
    for (choice, expected) in [("Selected", yesterday), ("Draft", today())] {
        let provider = Provider::new(vec![propose(vec![json!({
            "kind":"weight","day":today().to_string(),"weight_kg":68.2
        })])]);
        let dir = tempfile::tempdir().unwrap();
        let mut entries = pasta_today();
        entries.extend(provider.account());
        let (mut app, _) = start_in(Some(dir.path()), entries, None);
        open_backfill(&mut app)?;
        assert!(provider.requests().is_empty());
        send(&mut app, "Weight today: 68.2 kg")?;
        wait_card(&mut app)?;
        let request = &provider.requests()[0];
        assert!(
            request["messages"]
                .to_string()
                .contains(&format!("default record date: {yesterday}"))
        );
        assert!(!request["tools"].to_string().contains("revise_record"));
        app.wait_for("text:Which date should this use?")?;
        assert!(!app.screen().enabled("text:Confirm and save")?);
        assert!(!app.shows("id:composer-date"));
        app.press_ready(&format!("text:/^{choice} · /"))?;
        app.wait_for_gone("text:Which date should this use?", GONE)?;
        assert!(stored_weights(dir.path()).is_empty());
        assert_eq!(
            records(dir.path(), "capture_drafts")[0]["records"][0]["Weight"]["day"],
            expected.to_string()
        );
        app.press_ready("text:Confirm and save")?;
        app.wait_for("Saved 1 record")?;
        assert_eq!(stored_weights(dir.path()), [(expected.to_string(), 68.2)]);
    }
    Ok(())
}

#[test]
fn first_weight_from_today_requires_a_reviewed_conversation_card() -> Result<(), String> {
    let provider = Provider::new(vec![Reply::Tool(
        "call-weight",
        "propose_record",
        json!({
            "text":"Weight draft prepared.",
            "records":[{"kind":"weight","day":today().to_string(),"weight_kg":68.2,"money":null,"meal":null,"slot":null,"trade":null,"balance":null,"price":null,"note":null}]
        }),
    )]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.wait_for("id:extension-action-log-weight")?;
    app.press_ready("label:Personal Agent")?;
    app.wait_for("label:Message")?;
    assert!(provider.requests().is_empty());
    send(&mut app, "My weight today: 68.2 kg")?;
    app.wait_for("Review before saving")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(stored_weights(dir.path()).is_empty());
    app.press_ready("text:Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(stored_weights(dir.path()), [(today().to_string(), 68.2)]);
    app.press_ready("label:Back")?;
    app.wait_for("text:68.2 kg")?;
    Ok(())
}

#[test]
fn retry_after_applied_revision_does_not_apply_a_relative_correction_twice() -> Result<(), String> {
    let proposal = |kg: f64| json!({"text":"Weight draft updated.","records":[{"kind":"weight","day":today().to_string(),"weight_kg":kg,"money":null,"meal":null,"slot":null,"trade":null,"balance":null,"price":null,"note":null}]});
    let provider = Provider::new(vec![
        Reply::Tool("call-create", "propose_record", proposal(80.0)),
        Reply::ReviseAndRead(proposal(40.0)),
        Reply::Wait,
        Reply::Revise(proposal(20.0)),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Record weight 80 kg")?;
    app.wait_for("Review before saving")?;
    app.wait_for_gone("text:Stop", GONE)?;
    send(&mut app, "Actually halve that number")?;
    provider.wait_for_requests(3)?;
    app.press_ready("text:Stop")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let applied = records(dir.path(), "capture_drafts")[0].clone();
    assert_eq!(applied["records"][0]["Weight"]["kg"], 40.0);
    let previous = records(dir.path(), "assistant_sessions").remove(0);
    let owner = previous["messages"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|m| m["role"] == "user")
        .unwrap();
    let start = owner["history_start"].as_u64().unwrap() as usize;
    let original = &previous["history"].as_array().unwrap()[start..];
    app.press_ready("text:Retry")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(
        records(dir.path(), "capture_drafts"),
        vec![applied],
        "same owner message must never halve the draft a second time"
    );
    let session = records(dir.path(), "assistant_sessions").remove(0);
    assert_eq!(
        session["prior_attempts"][owner["id"].as_str().unwrap()]
            .as_array()
            .unwrap(),
        original
    );
    assert!(!session["history"].to_string().contains("call-read"));
    assert!(
        !provider.requests()[3]["messages"]
            .to_string()
            .contains("call-read")
    );
    assert_eq!(provider.requests().len(), 4);
    Ok(())
}

#[test]
fn first_grant_covers_follow_up_messages() -> Result<(), String> {
    let provider = Provider::new(vec![
        Reply::Text("First answer."),
        Reply::Text("Second answer."),
    ]);
    let mut entries = provider.account();
    entries.retain(|(key, _)| key != "nw.1.assistant.access");
    let (mut app, _) = start(entries, None);
    app.press_ready("label:Personal Agent")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Agree and send".into()));
    send(&mut app, "How was my week?")?;
    app.wait_for("First answer.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.on_dialog(|d| panic!("asked again: {:?}", d.title));
    send(&mut app, "And this month?")?;
    app.wait_for("Second answer.")?;
    assert_eq!(provider.requests().len(), 2);
    Ok(())
}

#[test]
fn records_discard_is_confirmed_for_exact_conversation_draft_and_can_be_undone()
-> Result<(), String> {
    let provider = Provider::new(vec![propose(vec![meal_record()])]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Lunch noodles")?;
    wait_card(&mut app)?;
    let draft = records(dir.path(), "capture_drafts").remove(0);
    let owner = records(dir.path(), "assistant_sessions").remove(0)["id"].clone();
    // Records is independent of the previously selected conversation.
    app.press_ready("label:Threads")?;
    app.press_ready("text:New topic")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:extension-action-review-draft")?;
    assert!(!app.shows("text:Start with your first record"));
    app.press_ready("label:Records")?;
    app.wait_for("text:Pending · 1")?;
    assert!(!app.shows("text:No records yet"));
    assert!(!app.shows("id:extension-action-new-entry"));
    app.answer_dialogs_myself();
    for answer in ["Cancel", "Discard"] {
        let dialogs = app.screen().dialogs().len();
        app.press_ready("id:extension-action-record-discard-0")?;
        app.wait_until("discard confirmation", GONE, |screen| {
            screen.dialogs().len() > dialogs
        })?;
        assert_eq!(
            records(dir.path(), "capture_drafts"),
            std::slice::from_ref(&draft)
        );
        app.answer_dialog(nsh_testing::DialogAnswer::Press(answer.into()))?;
        if answer == "Cancel" {
            app.wait_for("id:extension-action-record-review-0")?;
        }
    }
    app.wait_for("text:Draft discarded")?;
    assert!(records(dir.path(), "capture_drafts").is_empty());
    assert!(stored_meals(dir.path()).is_empty());
    let sessions = records(dir.path(), "assistant_sessions");
    let session = sessions.iter().find(|s| s["id"] == owner).unwrap();
    assert_eq!(session["record_actions"][0]["status"], "discarded");
    app.press_ready("Undo")?;
    app.wait_for("id:extension-action-record-review-0")?;
    assert_eq!(records(dir.path(), "capture_drafts"), [draft]);
    let sessions = records(dir.path(), "assistant_sessions");
    let session = sessions.iter().find(|s| s["id"] == owner).unwrap();
    assert!(
        session["record_actions"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    assert_eq!(provider.requests().len(), 1);
    app.press_ready("id:extension-action-record-review-0")?;
    app.wait_for("Confirm and save")?;
    Ok(())
}

#[test]
fn comparison_and_confirmed_batch_edit_survive_restart() -> Result<(), String> {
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
    for (id, amount) in [("coffee-1", 2500), ("coffee-2", 1300)] {
        let entry = Entry {
            id: id.into(),
            at: today().0.at(11, 10, 0, 0),
            payee: "Coffee".into(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(entry, &cash, &defaults::expense("餐饮"), amount).unwrap(),
        )
        .unwrap();
    }
    let provider = Provider::new(vec![
        Reply::Tool(
            "group",
            "analyze_records",
            json!({"group":"merchant","period":"month","currency":"CNY"}),
        ),
        Reply::Text("Coffee was the top merchant.\nWrong amount 1234."),
        Reply::Tool(
            "categorize",
            "propose_record_changes",
            json!({"changes":(["coffee-1","coffee-2"]).map(|id| json!({"id":id,"kind":"transaction","day":today().plus_days(-1),"time":"08:45","category":defaults::expense("购物").as_str()}))}),
        ),
        Reply::Text("Check the proposed changes."),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Show spending by merchant.")?;
    app.wait_for("id:assistant-report")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.wait_for("text:Coffee was the top merchant.")?;
    assert!(!app.shows("text:/Wrong amount/"));
    let chat = &records(dir.path(), "assistant_sessions")[0];
    // Opening the Agent from the dock does not attach the current page.
    assert!(chat["messages"][0].get("lens").is_none());
    assert_eq!(chat["messages"][0]["text"], "Show spending by merchant.");
    let report = chat["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|m| m["exhibit"].get("Report"))
        .unwrap();
    assert_eq!(report["now"]["value"], 3800);
    assert_eq!(report["groups"][0]["now"]["count"], 2);
    send(
        &mut app,
        "Categorize both as shopping and move to yesterday at 08:45.",
    )?;
    app.wait_for("text:Confirm changes (2)")?;
    app.wait_for_gone("text:Stop", GONE)?;
    // Changing the draft date is independent of committing the proposed edits.
    let date = "id:change-0-day >> label:Date";
    app.press_ready(date)?;
    app.press_ready("task-body-scroll >> text:Today")?;
    app.press_ready("task-actions >> text:/^Choose /")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready(date)?;
    app.wait_for(&format!("id:date-{}", today()))?;
    assert!(
        app.screen()
            .accessibility(Some(&format!("id:date-{}", today())))?
            .is_some_and(|node| node.selected)
    );
    app.press_ready("task-header >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    let totals = || {
        repository::transactions(&db)
            .unwrap()
            .iter()
            .map(|t| t.amount_in(&defaults::expense("购物")))
            .sum::<i64>()
    };
    assert_eq!(totals(), 0);
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:Records updated")?;
    assert_eq!(totals(), 3800);
    for t in repository::transactions(&db).unwrap() {
        assert_eq!(t.at, today().plus_days(-1).0.at(8, 45, 0, 0));
        assert_eq!(t.original_at, Some(today().0.at(11, 10, 0, 0)));
    }
    // A second writer can change a row while the UI still holds a snapshot.
    let original = repository::transactions(&db).unwrap().remove(0);
    let mut newer = original.clone();
    newer.note = "Changed after confirmation".into();
    repository::save(&db, &newer).unwrap();
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:A record changed. Nothing was updated.")?;
    assert_eq!(totals(), 3800);
    assert!(repository::transactions(&db).unwrap().contains(&newer));
    repository::save(&db, &original).unwrap();
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Cancel".into()));
    app.press_ready("text:Undo changes")?;
    assert_eq!(totals(), 3800);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(totals(), 0);
    app.wait_for_gone("text:Undo changes", GONE)?;
    let chat = &records(dir.path(), "assistant_sessions")[0];
    assert!(
        chat["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["exhibit"]["Edit"]["receipt"]["state"] == "undone")
    );
    assert_eq!(provider.requests().len(), 4);
    Ok(())
}

#[test]
fn review_steps_only_advance_on_request_across_restart() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let provider = Provider::new(vec![
        Reply::Tool(
            "review",
            "propose_review_plan",
            json!({"title":"Coffee review","steps":["merchant","day"],"period":"week","currency":"CNY","exclude":""}),
        ),
        Reply::Text("The plan is ready."),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Plan a two-step spending review.")?;
    app.wait_for("text:The plan is ready.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let progress = || -> (i64, i64) {
        db.query_row("SELECT json_extract(body,'$.plan.done'),
           (SELECT count(*) FROM assistant_messages WHERE json_type(body,'$.exhibit.Report')='object')
           FROM assistant_workspaces WHERE json_type(body,'$.plan')='object'",
           [], |row|Ok((row.get(0)?,row.get(1)?))).unwrap()
    };
    assert_eq!(progress(), (0, 0));
    app.press_ready("id:assistant-scope")?;
    app.press_ready("id:advance-review")?;
    app.wait_for("id:assistant-report")?;
    assert_eq!(progress(), (1, 1));
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    app.press_ready("id:assistant-scope")?;
    app.wait_for("id:advance-review")?;
    assert_eq!(progress(), (1, 1));
    app.press_ready("id:advance-review")?;
    app.wait_for("text:Daily spending")?;
    assert_eq!(progress(), (2, 2));
    app.press_ready("id:assistant-scope")?;
    app.press_ready("text:Save routine")?;
    app.wait_for("label:Remove routine")?;
    app.answer_dialogs_myself();
    for answer in ["Cancel", "Delete"] {
        let dialogs = app.screen().dialogs().len();
        app.press_ready("label:Remove routine")?;
        app.wait_until("routine confirmation", GONE, |s| {
            s.dialogs().len() > dialogs
        })?;
        app.answer_dialog(nsh_testing::DialogAnswer::Press(answer.into()))?;
    }
    app.wait_for_gone("label:Remove routine", GONE)?;
    assert_eq!(progress(), (2, 2));
    assert_eq!(provider.requests().len(), 2);
    Ok(())
}

#[test]
fn app_actions_review_exact_payments_and_open_prefilled_account() -> Result<(), String> {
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
    let bank = Account::new(AccountKind::Assets, "Bank").unwrap();
    repository::create_account(&db, &bank).unwrap();
    let entry = journal::spend(
        Entry {
            id: "lunch".into(),
            at: today().0.at(12, 0, 0, 0),
            payee: "Cafe".into(),
            note: String::new(),
            source: Source::Manual,
        },
        &cash,
        &defaults::expense("餐饮"),
        2500,
    )
    .unwrap();
    repository::save(&db, &entry).unwrap();
    let provider = Provider::new(vec![
        Reply::Tool("find", "find_actions", json!({"query":"改名"})),
        Reply::Tool(
            "open",
            "prepare_actions",
            json!({"actions":[
                {"name":"account.rename","id":bank.as_str(),"new_name":"Payroll"},
                {"name":"record.open","kind":"transaction","id":"lunch","day":today()}
            ]}),
        ),
        Reply::Text("Review the account name."),
        Reply::Tool(
            "correct",
            "propose_record_changes",
            json!({"changes":[
                {"kind":"transaction","id":"lunch","account":bank.as_str(),"amount":"35.25"}
            ]}),
        ),
        Reply::Text("Review the lunch correction."),
        Reply::Tool(
            "batch",
            "propose_expense_batch",
            json!({
                "from":today(),"to":today(),"payees":["Cafe"],"from_account":cash.as_str(),"category":defaults::expense("购物").as_str()
            }),
        ),
        Reply::Text("Review the category."),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Rename Bank to Payroll and show lunch.")?;
    app.wait_for("text:Review the account name.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let button = format!("text:Rename account · {bank} → Payroll");
    app.wait_for(&button)?;
    assert!(!app.shows("label:Account name"));
    send(&mut app, "Lunch was 35.25 on Bank.")?;
    app.wait_for("id:change-0-amount")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(
        repository::transactions(&db).unwrap(),
        std::slice::from_ref(&entry)
    );
    app.press_ready("text:Confirm changes (1)")?;
    app.wait_for("text:Records updated")?;
    let updated = repository::transactions(&db).unwrap().remove(0);
    assert_eq!(updated.amount_in(&bank), -3525);
    assert_eq!(updated.amount_in(&cash), 0);
    assert_eq!(updated.amount_in(&defaults::expense("餐饮")), 3525);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(repository::transactions(&db).unwrap(), [entry]);
    send(&mut app, "Move Cafe purchases to shopping.")?;
    app.wait_for("text:Confirm changes (1)")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Confirm changes (1)")?;
    app.wait_for("text:Records updated")?;
    assert_eq!(
        repository::transactions(&db).unwrap()[0].amount_in(&defaults::expense("购物")),
        2500
    );
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    app.press_ready(&button)?;
    app.wait_for("label:Account name")?;
    assert_eq!(
        app.screen().input_text("label:Account name")?,
        Some("Payroll")
    );
    assert!(repository::accounts(&db).unwrap().contains(&bank));
    app.press_ready("Save changes")?;
    app.wait_for_gone("label:Account name", GONE)?;
    assert!(!repository::accounts(&db).unwrap().contains(&bank));
    assert_eq!(provider.requests().len(), 7);
    Ok(())
}

#[test]
fn app_actions_edit_meal_portion_and_manual_weight_together() -> Result<(), String> {
    use navi_health::{nutrition::Nutrients, store};
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    seed_weight(dir.path(), 72.5);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let meal = food_meal("Rice", 150., Nutrients::new(130., 2.7, 28., 0.3));
    store::save_meal(&db, &meal).unwrap();
    let provider = Provider::new(vec![
        Reply::Tool(
            "health",
            "propose_record_changes",
            json!({"changes":[
                {"kind":"meal","id":meal.id,"portions":[{"index":1,"name":"Rice","grams":"100"}]},
                {"kind":"weight","id":today(),"kg":"72.3"}
            ]}),
        ),
        Reply::Text("Review the portions and weight."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Correct rice to 100 g and weight to 72.3 kg.")?;
    app.wait_for("id:change-0-grams-0")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.clear_ready("id:change-1-kg")?;
    app.type_ready("id:change-1-kg", "72.2")?;
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:Records updated")?;
    assert_eq!(
        store::meal(&db, &meal.id).unwrap().unwrap().foods[0].grams,
        100.
    );
    assert_eq!(stored_weights(dir.path())[0].1, 72.2);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(store::meal(&db, &meal.id).unwrap().unwrap(), meal);
    assert_eq!(stored_weights(dir.path())[0].1, 72.5);
    Ok(())
}

#[test]
fn app_actions_confirm_cross_domain_plan_and_undo() -> Result<(), String> {
    use navi_finance::repository;
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    seed_weight(dir.path(), 72.5);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let provider = Provider::new(vec![
        Reply::Tool("find", "find_actions", json!({"query":"budget"})),
        Reply::Tool(
            "plan",
            "prepare_actions",
            json!({"actions":[
                {"name":"settings.set","args":{"key":"budget","value":"3000"}},
                {"name":"settings.set","args":{"key":"appearance","value":"dark"}},
                {"name":"reminder.change","args":{"action":"set","rule":{"title":"Pay rent","when":{"kind":"monthly","day":8,"time":"09:00"}}}},
                {"name":"record.update","args":{"kind":"weight","id":today(),"kg":"72.3"}},
                {"name":"budget"}
            ]}),
        ),
        Reply::Text("Review the plan."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Set my budget, dark appearance, rent reminder and correct my weight.",
    )?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.wait_for("text:Confirm changes (4)")?;
    assert!(!app.shows("id:assistant-action-0"));
    let reminders = || {
        db.query_row("SELECT count(*) FROM reminders", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap()
    };
    assert_eq!(reminders(), 0);
    assert_eq!(repository::monthly_budget(&db).unwrap(), None);
    app.clear_ready("id:change-0-value")?;
    app.type_ready("id:change-0-value", "3100")?;
    app.press_ready("text:Confirm changes (4)")?;
    app.wait_for("id:assistant-action-0")?;
    assert_eq!(repository::monthly_budget(&db).unwrap(), Some(310000));
    assert_eq!(saved_preferences(dir.path())["appearance"], "Dark");
    assert_eq!(stored_weights(dir.path())[0].1, 72.3);
    assert_eq!(reminders(), 1);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(repository::monthly_budget(&db).unwrap(), None);
    assert_eq!(stored_weights(dir.path())[0].1, 72.5);
    assert_eq!(reminders(), 0);
    assert!(!app.shows("id:assistant-action-0"));
    Ok(())
}

#[test]
fn app_actions_dependencies_and_stale_setting_roll_back_whole_plan() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let bank = Account::new(AccountKind::Assets, "Payroll").unwrap();
    repository::create_account(&db, &Account::new(AccountKind::Assets, "Cash").unwrap()).unwrap();
    let provider = Provider::new(vec![
        Reply::Tool("read", "read_app_settings", json!({"keys":["budget"]})),
        Reply::Tool(
            "setup",
            "prepare_actions",
            json!({"actions":[
                {"name":"account.add","args":{"account":bank.as_str(),"purpose":"bank"}},
                {"name":"money.transfer","args":{"from":"资产:Cash","to":bank.as_str(),"day":today(),"amount":"25.25"}},
                {"name":"settings.set","args":{"key":"budget","value":"3000"}}
            ]}),
        ),
        Reply::Text("Review setup."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Create Payroll, record the transfer and set my budget.",
    )?;
    app.wait_for("text:Confirm changes (3)")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let creator = format!("text:Create account · {bank}");
    app.press_ready(&creator)?;
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:Select the new account this change uses.")?;
    app.press_ready(&creator)?;
    repository::set_monthly_budget(&db, Some(100000)).unwrap();
    app.press_ready("text:Confirm changes (3)")?;
    app.wait_for("text:This setting changed. Review it again.")?;
    assert!(!repository::accounts(&db).unwrap().contains(&bank));
    assert!(repository::transactions(&db).unwrap().is_empty());
    assert_eq!(repository::monthly_budget(&db).unwrap(), Some(100000));
    repository::set_monthly_budget(&db, None).unwrap();
    app.press_ready("text:Confirm changes (3)")?;
    app.wait_for("text:Changes saved")?;
    assert!(!app.shows("text:Undo changes"));
    assert_eq!(
        repository::transactions(&db).unwrap()[0].amount_in(&bank),
        2525
    );
    assert_eq!(repository::monthly_budget(&db).unwrap(), Some(300000));
    Ok(())
}

#[test]
fn app_actions_delete_manual_transaction_only_after_explicit_confirmation() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let entry = journal::spend(
        Entry {
            id: "coffee".into(),
            at: today().0.at(9, 0, 0, 0),
            payee: "Cafe".into(),
            note: String::new(),
            source: Source::Manual,
        },
        &Account::new(AccountKind::Assets, "Cash").unwrap(),
        &defaults::expense("餐饮"),
        1250,
    )
    .unwrap();
    repository::save(&db, &entry).unwrap();
    let provider = Provider::new(vec![
        Reply::Tool(
            "delete",
            "prepare_actions",
            json!({"actions":[{"name":"transaction.delete","args":{"id":"coffee"}}]}),
        ),
        Reply::Text("Review deletion."),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Delete the coffee.")?;
    app.wait_for("text:Confirm changes (1)")?;
    app.wait_for_gone("text:Stop", GONE)?;
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    app.wait_for("text:Confirm changes (1)")?;
    assert_eq!(
        repository::transactions(&db).unwrap(),
        std::slice::from_ref(&entry)
    );
    app.press_ready("text:Confirm changes (1)")?;
    app.wait_for("text:Changes saved")?;
    assert!(repository::transactions(&db).unwrap().is_empty());
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(repository::transactions(&db).unwrap(), [entry]);
    Ok(())
}

#[test]
fn app_actions_archive_checks_mappings_and_commits_with_favorite() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind},
        import::Rules,
        repository, statement,
    };
    use navi_health::{nutrition::Nutrients, store};
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let account = Account::new(AccountKind::Assets, "Travel").unwrap();
    let mut rules = Rules::default();
    rules.remember_method(statement::Provider::Alipay, "Travel card", account.clone());
    repository::save_rules(&db, &rules).unwrap();
    let meal = food_meal("Rice", 150., Nutrients::new(130., 2.7, 28., 0.3));
    store::save_meal(&db, &meal).unwrap();
    let provider = Provider::new(vec![
        Reply::Tool(
            "archive",
            "prepare_actions",
            json!({"actions":[
                {"name":"favorite.save","args":{"meal_id":meal.id,"title":"Rice bowl"}},
                {"name":"account.archive","args":{"account":account.as_str(),"archived":true}}
            ]}),
        ),
        Reply::Text("Review the changes."),
        Reply::Tool(
            "restore",
            "prepare_actions",
            json!({"actions":[
                {"name":"account.archive","args":{"account":account.as_str(),"archived":false}},
                {"name":"account.purpose","args":{"account":account.as_str(),"purpose":"bank"}}
            ]}),
        ),
        Reply::Text("Review account changes."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Save this meal and archive Travel.")?;
    app.wait_for("text:Confirm changes (2)")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.wait_for("text:/Travel card/")?;
    app.clear_ready("id:change-0-title")?;
    app.type_ready("id:change-0-title", "Lunch bowl")?;
    repository::save_rules(&db, &Rules::default()).unwrap();
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:The account or import choices changed. Review again.")?;
    assert!(store::favorites(&db).unwrap().is_empty());
    assert!(repository::archived_accounts(&db).unwrap().is_empty());
    repository::save_rules(&db, &rules).unwrap();
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:Changes saved")?;
    assert!(!app.shows("text:Undo changes"));
    assert_eq!(store::favorites(&db).unwrap()[0].name(), "Lunch bowl");
    assert!(
        repository::rules(&db)
            .unwrap()
            .methods_for_account(&account)
            .is_empty()
    );
    assert_eq!(
        repository::archived_accounts(&db).unwrap(),
        std::slice::from_ref(&account)
    );
    send(&mut app, "Restore Travel as a bank account.")?;
    app.wait_for("text:Confirm changes (2)")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:Undo changes")?;
    assert!(repository::archived_accounts(&db).unwrap().is_empty());
    assert_eq!(
        repository::account_purposes(&db).unwrap()[&account],
        navi_finance::account::AccountPurpose::Bank
    );
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(repository::archived_accounts(&db).unwrap(), [account]);
    assert!(repository::account_purposes(&db).unwrap().is_empty());
    Ok(())
}

#[test]
fn app_actions_rename_remove_and_restore_favorite_without_changing_meal() -> Result<(), String> {
    use navi_health::{favorite::Favorite, nutrition::Nutrients, store};
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let meal = food_meal("Rice", 150., Nutrients::new(130., 2.7, 28., 0.3));
    store::save_meal(&db, &meal).unwrap();
    let mut favorite = Favorite::from_meal(&meal, "saved".into(), 1000);
    store::save_favorite(&db, &favorite).unwrap();
    let provider = Provider::new(vec![
        Reply::Tool(
            "rename",
            "prepare_actions",
            json!({"actions":[{"name":"favorite.rename","args":{"id":"saved","title":"Rice bowl"}}]}),
        ),
        Reply::Text("Review the name."),
        Reply::Tool(
            "remove",
            "prepare_actions",
            json!({"actions":[{"name":"favorite.remove","args":{"id":"saved"}}]}),
        ),
        Reply::Text("Review removal."),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Rename my favorite.")?;
    app.wait_for("text:Confirm changes (1)")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Confirm changes (1)")?;
    app.wait_for("text:Changes saved")?;
    favorite.title = Some("Rice bowl".into());
    assert_eq!(
        store::favorites(&db).unwrap(),
        std::slice::from_ref(&favorite)
    );
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Remove this favorite.")?;
    app.wait_for("text:Confirm changes (1)")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Confirm changes (1)")?;
    app.wait_for("text:/Removed favorite/")?;
    assert!(store::favorites(&db).unwrap().is_empty());
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(store::favorites(&db).unwrap(), [favorite]);
    assert_eq!(store::meal(&db, &meal.id).unwrap(), Some(meal));
    Ok(())
}

#[test]
fn app_actions_log_favorite_and_restore_last_use_on_undo() -> Result<(), String> {
    use navi_health::{
        favorite::Favorite,
        meal::{MealSlot, Occurrence},
        nutrition::Nutrients,
        store,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let meal = food_meal("Rice", 150., Nutrients::new(130., 2.7, 28., 0.3));
    let favorite = Favorite::from_meal(&meal, "bowl".into(), 1000);
    store::save_favorite(&db, &favorite).unwrap();
    let request = json!({"actions":[{"name":"favorite.log","args":{"id":"bowl","day":today(),"slot":"lunch"}}]});
    let provider = Provider::new(vec![
        Reply::Tool("meal", "prepare_actions", request.clone()),
        Reply::Tool("retry", "prepare_actions", request),
        Reply::Text("Review the meal."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Log Rice for lunch.")?;
    app.wait_for("text:Review the meal.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(store::meals(&db).unwrap().is_empty());
    app.press_ready("text:Confirm changes (1)")?;
    app.wait_for("text:Changes saved")?;
    let logged = store::meals(&db).unwrap();
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].day, today());
    assert_eq!(logged[0].slot, MealSlot::Lunch);
    assert_eq!(logged[0].occurrence, Occurrence::Unknown);
    assert_eq!(logged[0].foods[0].grams, 150.);
    assert_ne!(logged[0].id, meal.id);
    assert_eq!(
        store::favorites(&db).unwrap()[0].used_at_ms,
        logged[0].logged_at_ms
    );
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert!(store::meals(&db).unwrap().is_empty());
    assert_eq!(store::favorites(&db).unwrap(), [favorite]);
    Ok(())
}

#[test]
fn app_actions_investment_plan_binds_local_references_and_replays_cost() -> Result<(), String> {
    use navi_finance::{currency, holdings::store, repository};
    let dir = tempfile::tempdir().unwrap();
    let provider = Provider::new(vec![
        Reply::Tool(
            "builtin",
            "find_actions",
            json!({"scope":"builtins","query":"propose_record"}),
        ),
        Reply::Tool("routes", "find_actions", json!({"scope":"routes"})),
        Reply::Tool("tools", "find_actions", json!({"scope":"tools"})),
        Reply::Tool("discover", "find_actions", json!({"query":"trade"})),
        Reply::Tool(
            "plan",
            "prepare_actions",
            json!({"actions":[
                {"name":"account.add","args":{"account":"资产:Broker","purpose":"brokerage"}},
                {"name":"account.set_opening","args":{"account":"资产:Broker","actual":"1000","day":today().plus_days(-1)}},
                {"name":"holding.add","args":{"alias":"demo","currency":"CNY","name":"Demo Fund"}},
                {"name":"trade.add","args":{"security":"$demo","order":{"side":"buy","cash":"资产:Broker","day":today(),"time":"09:30","quantity":"10","price":"12.345","fee":"0.50"}}},
                {"name":"quote.set","args":{"security":"$demo","day":today(),"price":"14.123456"}},
                {"name":"watch.set","args":{"security":"$demo","follow":true}},
                {"name":"fx.set","args":{"currency":"USD","day":today(),"rate":"7.012345"}}
            ]}),
        ),
        Reply::Text("Review investments."),
        Reply::Tool("read", "read_records", json!({"kind":"trades"})),
        Reply::Text("Read the trades."),
        Reply::Tool(
            "match",
            "find_actions",
            json!({"scope":"tools","query":"propose_record",
            "related":{"kind":"trade","security":"Updated Fund","currency":"CNY"}}),
        ),
        Reply::Tool(
            "trade",
            "propose_record",
            json!({"text":"Another fill","records":[
                {"kind":"trade","day":today(),"trade":{"security":"Updated Fund","currency":"CNY","kind":"buy",
                 "quantity":"10","unit_price":"12.345","fee":"0.65","amount":null,"cash":"资产:Broker"}}
            ]}),
        ),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Add the broker account and record the investment.",
    )?;
    app.wait_for("text:Review investments.")?;
    let requests = provider.requests();
    let results = requests[5]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ");
    for expected in ["propose_record", "routes", "invoke", "trade.add"] {
        assert!(
            results.contains(expected),
            "{expected} missing from discovery"
        );
    }
    app.wait_for_gone("text:Stop", GONE)?;
    app.wait_for("text:Confirm changes (7)")?;
    assert!(store::load(&db).unwrap().trades.is_empty());
    app.press_ready("text:Create holding · CNY")?;
    app.press_ready("text:Confirm changes (6)")?;
    app.wait_for("text:Select the new holding first.")?;
    assert!(store::load(&db).unwrap().securities.is_empty());
    app.press_ready("text:Create holding · CNY")?;
    app.clear_ready("id:change-2-name")?;
    app.type_ready("id:change-2-name", "Updated Fund")?;
    app.clear_ready("id:change-3-fee")?;
    app.type_ready("id:change-3-fee", "0.65")?;
    app.press_ready("text:Confirm changes (7)")?;
    app.wait_for("text:Changes saved")?;
    let book = store::load(&db).unwrap();
    assert_eq!(book.securities[0].name, "Updated Fund");
    assert_eq!(book.trades.len(), 1);
    assert_eq!(book.trades[0].fee, 65);
    assert_eq!(
        book.position(&book.securities[0], today().0).unwrap().cost,
        12410
    );
    assert_eq!(book.quotes[0].price, 14123456);
    assert_eq!(
        navi_finance::research::watched(&db).unwrap(),
        [book.securities[0].id.clone()]
    );
    assert_eq!(currency::rates(&db).unwrap()[0].rate, 7012345);
    assert_eq!(repository::balance_checks(&db).unwrap()[0].actual, 100000);
    repository::validated_ledger(&db).unwrap();
    send(&mut app, "Read trades.")?;
    app.wait_for("text:Read the trades.")?;
    assert!(
        provider
            .requests()
            .last()
            .unwrap()
            .to_string()
            .contains("12.345")
    );
    app.wait_for_gone("text:Stop", GONE)?;
    send(&mut app, "Prepare another identical fill for review.")?;
    app.wait_for("text:/A matching trade exists/")?;
    let requests = provider.requests();
    let msg = requests.last().unwrap()["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "tool" && m["tool_call_id"] == "match")
        .unwrap();
    let result: Value = serde_json::from_str(msg["content"].as_str().unwrap()).unwrap();
    assert_eq!(result["related_records"]["total"], 1);
    assert_eq!(
        result["related_records"]["trades"][0]["id"],
        book.trades[0].id
    );
    assert_eq!(store::load(&db).unwrap().trades.len(), 1);
    Ok(())
}

#[test]
fn app_actions_import_edits_stay_in_review_until_posted() -> Result<(), String> {
    use navi_finance::{
        account::Account,
        import::{Rules, store},
        repository,
        statement::{ExtensionProvider, Kind, Provider as Source, Report, Row},
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let provider = Source::Extension(
        ExtensionProvider::new("payroll", "Payroll reader".into(), "1.0.0".into()).unwrap(),
    );
    let report = Report {
        provider: provider.clone(),
        candidates: 1,
        issues: Vec::new(),
        rows: vec![Row {
            line: Some(2),
            at: "2026-12-01T09:00:00".parse().unwrap(),
            has_time: true,
            description: "工资".into(),
            payee: Some("工资".into()),
            item: None,
            provider_type: None,
            payment_method: Some("Payroll account".into()),
            amount: 1200000,
            currency: "CNY".into(),
            kind: Kind::Income,
            category_hint: Some("salary".into()),
            reference: Some("b1".into()),
        }],
    };

    repository::create_account(&db, &Account::parse("资产:Payroll").unwrap()).unwrap();
    let mut prepared = store::read_parsed("payroll.csv", report, Rules::default(), vec![]).unwrap();
    store::keep_prepared(&db, &mut prepared).unwrap();
    let scope = prepared.draft.source_key().to_string();
    let method = prepared.draft.review()[0].method.clone();
    let model = Provider::new(vec![
        Reply::Tool("read", "read_import", json!({"kind":"rows"})),
        Reply::Tool(
            "edit",
            "prepare_actions",
            json!({"actions":[
               {"name":"mapping.set","args":{"scope":scope,"provider":provider.key(),"name":method,"account":"资产:Payroll"}},
               {"name":"import.row","args":{"scope":scope,"row":1,"selected":true,"category":"收入:其他"}}
            ]}),
        ),
        Reply::Text("Review mappings."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Assign payroll to Payroll.")?;
    app.wait_for("text:Review mappings.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(model.requests()[1].to_string().contains(&scope));
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:Changes saved")?;
    let draft = store::active(&db).unwrap().unwrap();
    assert_eq!(
        draft.review()[0].category,
        Account::parse("收入:其他").unwrap()
    );
    assert!(repository::rules(&db).unwrap().methods.is_empty());
    assert!(store::confirm(&db, &draft).unwrap().is_some());
    assert_eq!(
        repository::rules(&db).unwrap().methods[provider.key()][&method],
        Account::parse("资产:Payroll").unwrap()
    );
    Ok(())
}

#[test]
fn app_actions_remove_manual_records_and_restore_together() -> Result<(), String> {
    use navi_health::{nutrition::Nutrients, store};
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    seed_weight(dir.path(), 72.5);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let meal = food_meal("Rice", 150., Nutrients::new(130., 2.7, 28., 0.3));
    store::save_meal(&db, &meal).unwrap();
    db.execute(
        "INSERT INTO review_notes(day,text,updated_at_ms) VALUES(?1,'Good',1)",
        [today().to_string()],
    )
    .unwrap();
    let model = Provider::new(vec![
        Reply::Tool(
            "remove",
            "prepare_actions",
            json!({"actions":[
                {"name":"record.remove","args":{"target":{"record":"meal","id":meal.id}}},
                {"name":"record.remove","args":{"target":{"record":"weight","day":today()}}},
                {"name":"record.remove","args":{"target":{"record":"note","day":today()}}},
                {"name":"settings.set","args":{"key":"birth_date","value":"1992-05-08"}}
            ]}),
        ),
        Reply::Text("Review deletions."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Remove today's records and set my birthday.")?;
    app.wait_for("text:Review deletions.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Confirm changes (4)")?;
    app.wait_for("text:Changes saved")?;
    assert!(store::meals(&db).unwrap().is_empty());
    assert!(store::body::weights(&db).unwrap().is_empty());
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(store::meals(&db).unwrap(), [meal]);
    assert_eq!(store::body::weights(&db).unwrap()[0].kg, 72.5);
    assert_eq!(
        db.query_row(
            "SELECT updated_at_ms FROM review_notes WHERE text='Good'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    Ok(())
}

#[test]
fn app_actions_replay_sales_dividends_and_reverse_the_group() -> Result<(), String> {
    use navi_finance::{
        holdings::{Kind, Security, Trade, store},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let sec = Security::new("abc", "Book").unwrap();
    let opening = Trade {
        id: "opened".into(),
        security: sec.id.clone(),
        kind: Kind::Opening,
        at: today().plus_days(-1).0.at(9, 0, 0, 0),
        cash: None,
        quantity: 10000000,
        price: 2000000,
        fee: 0,
        amount: 0,
    };
    store::add_trade(&db, Some(&sec), &opening, today().0).unwrap();
    let model = Provider::new(vec![
        Reply::Tool(
            "plan",
            "prepare_actions",
            json!({"actions":[
                {"name":"holding.rename","args":{"security":"abc","name":"Renamed"}},
                {"name":"trade.update","args":{"id":"opened","order":{"side":"opening","day":today().plus_days(-1),"time":"09:00","quantity":"12","price":"2"}}},
                {"name":"trade.add","args":{"security":"abc","order":{"side":"sell","day":today(),"time":"10:00","quantity":"3","price":"3","cash":"资产:Cash"}}},
                {"name":"trade.add","args":{"security":"abc","order":{"side":"dividend","day":today(),"time":"11:00","amount":"1.25","cash":"资产:Cash"}}},
                {"name":"quote.set","args":{"security":"abc","day":today(),"price":"3.1"}},
                {"name":"journal.add","args":{"security":"abc","day":today(),"text":"Distribution received"}}
            ]}),
        ),
        Reply::Text("Review sale."),
        Reply::Tool(
            "remove",
            "prepare_actions",
            json!({"actions":[{"name":"trade.delete","args":{"id":"opened"}}]}),
        ),
        Reply::Text("Review removal."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Correct opening and record sale and dividend.")?;
    app.wait_for("text:Review sale.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Confirm changes (6)")?;
    app.wait_for("text:Choose a settlement account in this currency.")?;
    assert_eq!(
        store::load(&db).unwrap().trades,
        std::slice::from_ref(&opening)
    );
    repository::create_account(
        &db,
        &navi_finance::account::Account::parse("资产:Cash").unwrap(),
    )
    .unwrap();
    app.press_ready("text:Confirm changes (6)")?;
    app.wait_for("text:Changes saved")?;
    assert_eq!(
        navi_finance::research::notes(&db, "abc").unwrap()[0].body,
        "Distribution received"
    );
    let book = store::load(&db).unwrap();
    assert_eq!(book.securities[0].name, "Renamed");
    assert_eq!(book.trades.len(), 3);
    assert_eq!(book.position(&sec, today().0).unwrap().cost, 1800);
    assert!(
        book.trades
            .iter()
            .any(|t| t.kind == Kind::Dividend && t.amount == 125)
    );
    repository::validated_ledger(&db).unwrap();
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(
        store::load(&db).unwrap().trades,
        std::slice::from_ref(&opening)
    );
    assert!(
        navi_finance::research::notes(&db, "abc")
            .unwrap()
            .is_empty()
    );
    assert!(store::load(&db).unwrap().quotes.is_empty());
    assert_eq!(store::load(&db).unwrap().securities, [sec]);
    send(&mut app, "Remove the opening position.")?;
    app.wait_for("text:Review removal.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Confirm changes (1)")?;
    app.wait_for("text:Changes saved")?;
    assert!(store::load(&db).unwrap().trades.is_empty());
    app.press_ready("text:Undo changes")?;
    app.wait_for_gone("text:Undo changes", GONE)?;
    assert_eq!(store::load(&db).unwrap().trades, [opening]);
    repository::validated_ledger(&db).unwrap();
    Ok(())
}

#[test]
fn app_actions_stale_rule_rolls_back_manual_fx_and_keeps_review_editable() -> Result<(), String> {
    use navi_finance::{account::defaults, currency, import::Rules, repository};
    let dir = tempfile::tempdir().unwrap();
    let provider = Provider::new(vec![
        Reply::Tool("mapping", "read_import", json!({"kind":"rules"})),
        Reply::Tool(
            "plan",
            "prepare_actions",
            json!({"actions":[
                {"name":"fx.set","args":{"currency":"HKD","rate":"0.91","day":today()}},
                {"name":"mapping.set","args":{"scope":"saved","name":"Cafe","account":"支出:餐饮"}}
            ]}),
        ),
        Reply::Text("Review rules."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Record the rate and map Cafe.")?;
    app.wait_for("text:Review rules.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let mut rules = Rules::default();
    rules.remember_payee("Cafe", defaults::other_expense());
    repository::save_rules(&db, &rules).unwrap();
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:Statement or rules changed. Review again.")?;
    assert!(currency::rates(&db).unwrap().is_empty());
    assert_eq!(
        repository::rules(&db).unwrap().payees["Cafe"],
        defaults::other_expense()
    );
    app.press_ready("text:Ask for a revised plan")?;
    app.wait_for("text:/Check the latest records/")?;
    assert_eq!(provider.requests().len(), 3);
    assert!(currency::rates(&db).unwrap().is_empty());
    Ok(())
}

#[test]
fn app_actions_log_declared_tracker_with_setting_and_undo() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![
        Reply::Tool(
            "available",
            "find_actions",
            json!({"scope":"trackers","query":"water"}),
        ),
        Reply::Tool(
            "prepare",
            "prepare_actions",
            json!({"actions":[
                {"name":"tracker.log","args":{"extension":"water","tracker":"glass","amount":"2"}},
                {"name":"settings.set","args":{"key":"budget","value":"4200"}}
            ]}),
        ),
        Reply::Text("Review water."),
        Reply::Tool("events", "read_records", json!({"kind":"events"})),
        Reply::Text("Checked water."),
        Reply::Tool(
            "again",
            "prepare_actions",
            json!({"actions":[
                {"name":"settings.set","args":{"key":"budget","value":"6300"}},
                {"name":"tracker.log","args":{"extension":"water","tracker":"glass","amount":"1"}}
            ]}),
        ),
        Reply::Text("Review next glass."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    let package = json!({
        "manifest":{"id":"water","name":"Water logging","version":"1.0.0","api":"4","slots":[],"permissions":["write-events"],
            "record_kinds":[{"id":"glass","name":"Water glass","value":{"type":"quantity","unit":"glasses","step":2},"pinned":true}]},
        "script":""
    });
    let signed =
        navi_extensions::Package::from_source_json(package.to_string().as_bytes()).unwrap();
    pick_signed_extension(&mut app, "water.nshpkg", signed.bytes(), signed.root());
    app.open_extension_manager()?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Water logging")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("Water glass +2 glasses")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let count = || {
        db.query_row(
            "SELECT count(*) FROM ext_events WHERE ext='water'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Log two glasses and set the budget.")?;
    app.wait_for("text:Review water.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(
        model.requests()[1]["messages"]
            .to_string()
            .contains("glasses")
    );
    assert_eq!(count(), 0);
    app.clear_ready("id:change-0-amount")?;
    app.type_ready("id:change-0-amount", "3")?;
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:Changes saved")?;
    assert_eq!(count(), 1);
    assert_eq!(
        navi_finance::repository::monthly_budget(&db).unwrap(),
        Some(420000)
    );
    let body: String = db
        .query_row("SELECT body FROM ext_events WHERE ext='water'", [], |r| {
            r.get(0)
        })
        .unwrap();
    let event: navi_extensions::StoredEvent = serde_json::from_str(&body).unwrap();
    assert_eq!(event.value, navi_extensions::EventValue::Quantity(3));
    send(&mut app, "Check my tracker entries.")?;
    app.wait_for("text:Checked water.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(
        model.requests().last().unwrap()["messages"]
            .to_string()
            .contains(&event.id)
    );
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Undo changes")?;
    app.wait_for("text:Changes undone")?;
    assert_eq!(count(), 0);
    assert_eq!(navi_finance::repository::monthly_budget(&db).unwrap(), None);
    send(&mut app, "Log another glass with a new budget.")?;
    app.wait_for("text:Review next glass.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("label:Back")?;
    app.open_extension_manager()?;
    app.press_ready("text:Water logging")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Uninstall and keep data".into()));
    app.open_extension_section("Package")?;
    app.press_ready("Uninstall extension")?;
    app.wait_for_gone("text:Water logging", GONE)?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Personal Agent")?;
    app.press_ready("text:Confirm changes (2)")?;
    app.wait_for("text:Tracker or record changed. Review again.")?;
    assert_eq!(count(), 0);
    assert_eq!(navi_finance::repository::monthly_budget(&db).unwrap(), None);
    Ok(())
}

#[test]
fn app_actions_draft_links_use_the_offered_creation_day_and_require_confirmation()
-> Result<(), String> {
    let provider = Provider::new(vec![
        propose(vec![meal_record()]),
        Reply::DraftLinks,
        Reply::Text("Choose a draft action."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Lunch noodles")?;
    wait_card(&mut app)?;
    send(&mut app, "Show review and discard options.")?;
    app.wait_for("text:Choose a draft action.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.wait_for("id:assistant-action-0")?;
    app.answer_dialogs_myself();
    let dialogs = app.screen().dialogs().len();
    app.press_ready("id:assistant-action-1")?;
    app.wait_until("discard confirmation", GONE, |screen| {
        screen.dialogs().len() > dialogs
    })?;
    assert_eq!(records(dir.path(), "capture_drafts").len(), 1);
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Discard".into()))?;
    app.wait_for_gone("Review before saving", GONE)?;
    assert!(records(dir.path(), "capture_drafts").is_empty());
    Ok(())
}
