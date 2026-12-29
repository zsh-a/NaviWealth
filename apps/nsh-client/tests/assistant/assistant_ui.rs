//! The assistant's local navigation, memory lifecycle and explicit model consent.
use crate::common;

use common::*;
use nsh_testing::DialogAnswer;

#[test]
fn assistant_opens_without_a_model_and_keeps_the_four_home_tabs() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("What can I help with?")?;
    app.wait_for("Set up model")?;
    app.press_ready("label:Threads")?;
    app.wait_for("text:New topic")?;
    assert!(!app.shows("text:Archived"));
    assert!(!app.shows("text:Drafts & approvals"));
    app.wait_for("text:Personal Agent")?;
    assert!(!app.shows("label:Topic options"));
    app.press_ready("label:Close")?;
    app.wait_for("label:Message")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:Personal Agent")?;
    for tab in ["Today", "Records", "Assets", "Review"] {
        assert!(app.shows(tab), "{tab} remains a home tab");
    }
    Ok(())
}

#[test]
fn unconfigured_composer_opens_settings_without_sending_or_losing_the_draft() -> Result<(), String>
{
    let (mut app, _) = start(Vec::new(), None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("label:Message")?;
    assert!(!app.shows("id:composer-setup"));
    app.type_ready("label:Message", "Lunch 32")?;
    app.wait_for("id:composer-setup >> text:Not sent")?;
    assert!(!app.screen().enabled("label:Send message")?);
    app.press_ready("id:composer-setup")?;
    app.wait_for("text:Add model")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:composer-setup")?;
    assert_eq!(app.screen().input_text("label:Message")?, Some("Lunch 32"));
    app.clear_ready("label:Message")?;
    app.wait_for_gone("id:composer-setup", GONE)?;
    app.wait_for("text:Import from a statement")?;
    assert!(!app.shows("text:Use a favorite meal"));
    Ok(())
}

#[test]
fn empty_conversation_suggestions_follow_the_tab_and_preserve_unsent_text() -> Result<(), String> {
    let (mut app, _) = start(account(true), None);
    app.press_ready("label:Assets")?;
    app.press_ready("label:Personal Agent")?;
    app.wait_for("What would you like to add?")?;
    app.press_ready("text:Log a buy")?;
    assert_eq!(app.screen().input_text("label:Message")?, Some("I bought "));
    app.press_ready("label:Back")?;
    app.press_ready("label:Review")?;
    app.press_ready("label:Personal Agent")?;
    app.wait_for("Ask about your records")?;
    assert_eq!(app.screen().input_text("label:Message")?, Some("I bought "));
    app.clear_ready("label:Message")?;
    app.press_ready("text:Where did my money go?")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Where did my money go?")
    );
    Ok(())
}

#[test]
fn saved_memories_survive_restart_and_deletion_requires_confirmation() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved memories")?;
    app.wait_for("text:No saved memories.")?;
    assert!(!app.shows("label:Memory text"));
    app.press_ready("text:Add memory")?;
    app.type_ready("label:Memory text", "Prefer walking to short taxi rides.")?;
    app.press_ready("text:Save memory")?;
    app.wait_for("Prefer walking to short taxi rides.")?;
    assert_eq!(memory_count(dir.path()), 1);
    app.press_ready("text:Prefer walking to short taxi rides.")?;
    app.press_ready("text:Edit memory")?;
    app.clear_ready("label:Memory text")?;
    app.type_ready("label:Memory text", "Prefer walking for trips under 2 km.")?;
    app.press_ready("text:Save memory")?;
    app.wait_for("Prefer walking for trips under 2 km.")?;
    assert_eq!(
        memory_count(dir.path()),
        1,
        "editing preserves memory identity"
    );
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved memories")?;
    app.wait_for("Prefer walking for trips under 2 km.")?;
    app.press_ready("text:Prefer walking for trips under 2 km.")?;
    app.on_dialog(|_| DialogAnswer::Press("Cancel".into()));
    app.press_ready("text:Delete memory")?;
    app.wait_for("Prefer walking for trips under 2 km.")?;
    assert_eq!(memory_count(dir.path()), 1);
    app.on_dialog(|_| DialogAnswer::Press("Delete".into()));
    app.press_ready("text:Delete memory")?;
    app.wait_for("No saved memories.")?;
    assert_eq!(memory_count(dir.path()), 0);
    Ok(())
}

#[test]
fn review_access_does_not_authorize_assistant_and_cancel_keeps_input() -> Result<(), String> {
    let network = Arc::new(StubNetwork::new(Vec::<(String, StubResponse)>::new()));
    let (mut app, storage) = start(account(true), Some(network.clone()));
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "Review my recent spending")?;
    app.on_dialog(|dialog| {
        assert!(format!("{dialog:?}").contains("Send to your configured model?"));
        DialogAnswer::Press("Cancel".into())
    });
    app.press_ready("label:Send message")?;
    app.wait_for("label:Message")?;
    assert!(network.requests().is_empty());
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Review my recent spending")
    );
    let grants: Value = serde_json::from_str(&storage.entries()["nw.1.assistant.access"]).unwrap();
    assert_eq!(
        grants.as_object().unwrap().values().next(),
        Some(&json!("reviews"))
    );
    Ok(())
}

#[test]
fn memory_versions_require_explicit_restore_and_forget() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved memories")?;
    app.press_ready("text:Add memory")?;
    app.type_ready("label:Memory text", "Tea with sugar")?;
    app.press_ready("text:Save memory")?;
    app.press_ready("text:Tea with sugar")?;
    app.press_ready("text:Edit memory")?;
    app.on_dialog(|_| DialogAnswer::Press("Correct original".into()));
    app.press_ready("text:Effective date")?;
    app.wait_for("text:Correct original")?;
    app.clear_ready("label:Memory text")?;
    app.type_ready("label:Memory text", "Tea without sugar")?;
    app.press_ready("text:Save memory")?;
    app.press_ready("text:Tea without sugar")?;
    app.press_ready("text:History")?;
    app.wait_for("text:Current · Corrected")?;
    app.wait_for("text:Tea with sugar")?;
    app.on_dialog(|_| DialogAnswer::Press("Cancel".into()));
    app.press_ready("text:Restore version")?;
    app.wait_for("text:Memory history")?;
    assert_eq!(
        provider::records(dir.path(), "assistant_memories")[0]["text"],
        "Tea without sugar"
    );
    app.on_dialog(|_| DialogAnswer::Press("Restore".into()));
    app.press_ready("text:Restore version")?;
    app.wait_for("text:Saved memories")?;
    app.press_ready("text:Tea with sugar")?;
    app.on_dialog(|_| DialogAnswer::Press("Pause".into()));
    app.press_ready("text:Pause memory")?;
    app.wait_for("text:Inactive memories")?;
    app.wait_for_gone("text:Tea with sugar", GONE)?;
    assert_eq!(memory_count(dir.path()), 0);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let operations = || {
        db.query_row(
            "SELECT group_concat(operation,',' ORDER BY version) FROM assistant_memory_versions",
            [],
            |r| r.get::<_, Option<String>>(0),
        )
        .unwrap()
    };
    assert_eq!(
        operations().as_deref(),
        Some("create,correct,restore,revoke")
    );
    app.press_ready("text:Inactive memories")?;
    app.wait_for("text:Paused")?;
    app.press_ready("text:Tea with sugar")?;
    app.press_ready("text:View history")?;
    app.wait_for("text:Current · Paused")?;
    app.press_ready("label:Back")?;
    app.press_ready("text:Tea with sugar")?;
    app.on_dialog(|_| DialogAnswer::Press("Delete".into()));
    app.press_ready("text:Delete memory")?;
    app.wait_for("text:No saved memories.")?;
    assert_eq!(operations(), None);
    Ok(())
}

fn memory_count(dir: &Path) -> i64 {
    rusqlite::Connection::open(database_in(dir))
        .unwrap()
        .query_row("SELECT count(*) FROM assistant_memories", [], |row| {
            row.get(0)
        })
        .unwrap()
}

#[test]
fn search_key_is_saved_separately_from_chat_data() -> Result<(), String> {
    let (mut app, storage) = start(Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:Web search")?;
    app.type_ready("label:API key", "test-brave-secret")?;
    assert!(
        !storage
            .entries()
            .iter()
            .any(|(_, value)| value.contains("test-brave-secret"))
    );
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("label:Saved memories")?;
    app.press_ready("text:Add memory")?;
    app.type_ready("label:Memory text", "A local note")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for("text:Resume draft")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved memories")?;
    app.press_ready("text:Resume draft")?;
    app.wait_for("label:Memory text")?;
    assert_eq!(
        app.screen().input_text("label:Memory text")?,
        Some("A local note")
    );
    app.wait(Duration::from_millis(50))?;
    assert!(
        storage
            .entries()
            .iter()
            .any(|(key, value)| key.starts_with("nw.1.secret.")
                && value.contains("test-brave-secret"))
    );
    assert!(
        storage
            .entries()
            .iter()
            .filter(|(key, _)| !key.starts_with("nw.1.secret."))
            .all(|(_, value)| !value.contains("test-brave-secret"))
    );
    Ok(())
}

#[test]
fn backfill_preserves_other_drafts_and_restores_only_its_own_date() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), pasta_today(), None);
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "Keep this unrelated draft")?;
    app.press_ready("label:Back")?;
    open_backfill(&mut app)?;
    assert_eq!(app.screen().input_text("label:Message")?, Some(""));
    app.type_ready("label:Message", "Earlier lunch")?;
    let date = format!(
        "label:Record date · {}",
        comparison_date(today().plus_days(-1).0, today().0)
    );
    app.wait_for(&date)?;
    app.press_ready("label:Back")?;
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for(&date)?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Earlier lunch")
    );
    app.press_ready("id:change-record-date")?;
    app.press_ready("task-sheet >> text:Today")?;
    app.press_ready("task-actions >> text:/^Choose /")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for(&format!(
        "label:Record date · {}",
        today().0.strftime("%b %-d")
    ))?;
    app.press_ready("label:Remove record date")?;
    app.wait_for_gone("id:composer-date", GONE)?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Earlier lunch")
    );
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let kept: i64 = db.query_row("SELECT count(*) FROM assistant_composers WHERE body LIKE '%Keep this unrelated draft%'", [], |r| r.get(0)).unwrap();
    assert_eq!(kept, 1);
    Ok(())
}

#[test]
fn opening_an_earlier_receipt_keeps_the_current_dated_draft() -> Result<(), String> {
    use common::provider::{Provider, propose, send, wait_card};
    let provider = Provider::new(vec![propose(vec![meal_record()])]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Record lunch")?;
    wait_card(&mut app)?;
    app.press_ready("Confirm and save")?;
    app.wait_for("Saved 1 record")?;

    // Backfill starts a new segment when the current composer is occupied.
    app.type_ready("label:Message", "Keep this for later")?;
    app.press_ready("label:Back")?;
    open_backfill(&mut app)?;
    app.type_ready("label:Message", "Yesterday's dinner")?;
    app.press_ready("text:Open receipt")?;
    app.wait_for("id:record-receipt >> text:Saved 1 record")?;
    app.wait_for("id:composer-date")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Yesterday's dinner")
    );
    app.press_ready("id:record-receipt >> text:View")?;
    app.wait_for("task-sheet >> text:Nutrition")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.press_ready("id:record-receipt >> text:Undo")?;
    app.wait_for("Save undone")?;
    assert!(stored_meals(dir.path()).is_empty());
    assert_eq!(provider.requests().len(), 1);
    Ok(())
}

#[test]
fn backfill_abandoned_without_input_does_not_date_the_next_message() -> Result<(), String> {
    let (mut app, _) = start(pasta_today(), None);
    open_backfill(&mut app)?;
    app.press_ready("label:Back")?;
    app.wait_for("id:record-day-navigation")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Personal Agent")?;
    app.wait_for("label:Message")?;
    assert!(!app.shows("id:composer-date"));
    Ok(())
}

#[test]
fn composer_survives_back_restart_and_new_conversation_keeps_old_draft() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "Lunch to record later")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Personal Agent")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Lunch to record later")
    );
    app.press_ready("label:Threads")?;
    app.press_ready("text:New topic")?;
    assert_eq!(app.screen().input_text("label:Message")?, Some(""));
    // A blank sheet is not a persisted topic until it owns a draft.
    assert_eq!(
        common::provider::records(dir.path(), "assistant_sessions").len(),
        1
    );
    app.type_ready("label:Message", "Check budget")?;
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Check budget")
    );
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let drafts: Vec<String> = db
        .prepare("SELECT body FROM assistant_composers")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(
        drafts
            .iter()
            .any(|body| body.contains("Lunch to record later"))
    );
    assert_eq!(drafts.len(), 2);
    app.press_ready("label:Threads")?;
    app.press_ready("text:Personal Agent")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Lunch to record later")
    );
    Ok(())
}

#[test]
fn holding_the_dock_assistant_stages_a_photo_and_returns_to_the_same_tab() -> Result<(), String> {
    let network = Arc::new(StubNetwork::new(Vec::<(String, StubResponse)>::new()));
    let (mut app, _) = start(Vec::new(), Some(network.clone()));
    picks_a_photo(&mut app);
    app.press_ready("label:Records")?;
    app.wait_for("id:native-records-overview")?;
    app.long_press("id:floating-dock-agent")?;
    app.wait_for("label:Remove photo")?;
    assert!(network.requests().is_empty());
    app.press_ready("label:Back")?;
    app.wait_for("id:native-records-overview")?;
    app.press_ready("id:floating-dock-agent")?;
    app.wait_for("label:Remove photo")?;
    app.press_ready("label:Remove photo")?;
    assert!(network.requests().is_empty());
    Ok(())
}

#[test]
fn photos_are_staged_locally_without_a_model_and_can_be_removed() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let network = Arc::new(StubNetwork::new(Vec::<(String, StubResponse)>::new()));
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(network.clone()));
    picks_a_photo(&mut app);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_for("label:Remove photo")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Personal Agent")?;
    app.wait_for("label:Remove photo")?;
    app.press_ready("label:Remove photo")?;
    app.wait_for_gone("label:Remove photo", GONE)?;
    assert!(network.requests().is_empty());
    app.press_ready("label:Add to conversation")?;
    app.wait_for("text:Saved commands")?;
    app.wait_for("text:Reference")?;
    assert!(!app.shows("text:Import statement"));
    assert!(!app.shows("text:Favorite meals"));
    app.wait_for("text:Add photos")?;
    Ok(())
}

#[test]
fn model_access_can_be_granted_and_revoked_without_sending() -> Result<(), String> {
    let (mut app, storage) = start(account(false), None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^AI models, /")?;
    app.press_ready("label:/^Edit model /")?;
    for (option, expected) in [
        ("Chat and reviews", Some("chat")),
        ("Ask on first use", None),
    ] {
        app.press_ready("label:Model access")?;
        app.press_ready(&format!("role:option[{option}]"))?;
        let grants: Value =
            serde_json::from_str(&storage.entries()["nw.1.assistant.access"]).unwrap();
        assert_eq!(
            grants
                .as_object()
                .unwrap()
                .values()
                .next()
                .and_then(Value::as_str),
            expected
        );
    }
    Ok(())
}

#[test]
fn composer_stays_in_a_small_keyboard_sized_viewport_with_large_text() -> Result<(), String> {
    use nsh_core::{Points, Size};
    let (mut app, _) = start(Vec::new(), None);
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large text", |environment| environment.font_scale = 1.3)?;
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "A note to finish later")?;
    app.set_viewport(Size::new(Points(360.0), Points(360.0)))?;
    let composer = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|node| node.test_id.as_deref() == Some("conversation-composer") && !node.hidden)
        .expect("visible composer");
    assert!(composer.bounds.origin.y.0 >= 60.0);
    assert!(
        composer.bounds.origin.y.0 + composer.bounds.size.height.0 <= 361.0,
        "composer stays above keyboard: {:?}",
        composer.bounds
    );
    assert!(app.screen().enabled("label:Add to conversation")?);
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("A note to finish later")
    );
    Ok(())
}

#[test]
fn reported_keyboard_lifts_composer_when_android_keeps_full_root_height() -> Result<(), String> {
    use nsh_core::{Points, Size};
    let (mut app, _) = start(Vec::new(), None);
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    app.set_environment("navigation inset", |environment| {
        environment.safe_area.bottom = Points(24.0)
    })?;
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "A photo correction to send")?;
    let bottom = |app: &Headless| {
        let composer = app
            .screen()
            .layout_nodes()
            .into_iter()
            .find(|node| node.test_id.as_deref() == Some("conversation-composer") && !node.hidden)
            .expect("visible composer");
        composer.bounds.origin.y.0 + composer.bounds.size.height.0
    };
    assert!((bottom(&app) - 844.0).abs() < 1.0);
    // Reproduce Android adjustNothing: IME changes, window/root do not shrink.
    app.set_environment("keyboard visible", |environment| {
        environment.keyboard_height = Points(300.0)
    })?;
    assert!(
        (bottom(&app) - 544.0).abs() < 1.0,
        "composer must meet IME, got {}",
        bottom(&app)
    );
    assert!(app.screen().enabled("label:Add to conversation")?);
    app.set_environment("keyboard hidden", |environment| {
        environment.keyboard_height = Points(0.0)
    })?;
    assert!((bottom(&app) - 844.0).abs() < 1.0);
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("A photo correction to send")
    );
    Ok(())
}

#[test]
fn a_reply_does_not_pull_a_reader_away_from_history() -> Result<(), String> {
    use common::provider::{Provider, Reply, send};
    let (release, gate) = std::sync::mpsc::channel();
    let provider = Provider::new(vec![
        Reply::Text(
            "Daily totals\n\n1\n\n2\n\n3\n\n4\n\n5\n\n6\n\n7\n\n8\n\n9\n\n10\n\n11\n\n12\n\n13\n\n14\n\n15\n\n16\n\n17\n\n18\n\n19\n\n20\n\n21\n\n22\n\n23\n\n24\n\n25\n\n26\n\n27\n\n28\n\n29\n\n30\n\n31",
        ),
        Reply::AfterSignal(Box::new(Reply::Text("The last day was highest.")), gate),
    ]);
    let (mut app, _) = start(provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Show the month.")?;
    app.wait_for("text:/^Daily totals/")?;
    app.wait_for_gone("text:Stop", GONE)?;
    send(&mut app, "Which was highest?")?;
    app.wait_for("text:Stop")?;
    app.wheel(
        "id:assistant-thread-scroll",
        nsh_core::geometry::Point {
            x: nsh_core::geometry::Points(0.0),
            y: nsh_core::geometry::Points(-10_000.0),
        },
    )?;
    app.wait_for("text:Back to latest")?;
    release.send(()).unwrap();
    app.wait_for("text:New messages")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(
        !app.screen()
            .layout("text:Show the month.")?
            .unwrap()
            .clipped
    );
    app.press_ready("text:New messages")?;
    app.wait_for_gone("text:New messages", GONE)?;
    app.wait_for("text:The last day was highest.")?;
    Ok(())
}

#[test]
fn thread_search_opens_exact_archived_message_and_returns_to_latest_without_a_model_call()
-> Result<(), String> {
    use common::provider::{Provider, Reply, records, send, write_assistant_record};
    let provider = Provider::new(vec![
        Reply::Text("The old answer is saved."),
        Reply::Text("The latest answer is saved."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Remember this earlier discussion.")?;
    app.wait_for("The old answer is saved.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:New topic")?;
    send(&mut app, "Continue the same discussion later.")?;
    app.wait_for("The latest answer is saved.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let entries = storage.entries().into_iter().collect();
    drop(app);

    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let main: String = db
        .query_row(
            "SELECT session_id FROM assistant_thread_segments WHERE thread_id='assistant:main'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    // A durable rollover fixture: the previous segment has many display rows;
    // the newest context retains its own provider history.
    let mut older = records(dir.path(), "assistant_sessions")
        .into_iter()
        .find(|session| session["id"] == main)
        .unwrap();
    let template = older["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    let mut messages = older["messages"].as_array().unwrap().clone();
    for i in 0..60 {
        let mut message = template.clone();
        message["id"] = json!(format!("ui-history-{i}"));
        message["text"] = json!(if i == 0 {
            "Archived needle message".to_owned()
        } else {
            format!("Earlier display message {i}")
        });
        messages.push(message);
    }
    older["messages"] = json!(messages);
    write_assistant_record(&db, &older);
    db.execute(
        "UPDATE assistant_thread_segments SET thread_id='assistant:main',ordinal=1
        WHERE thread_id<>'assistant:main'",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE assistant_tasks SET thread_id='assistant:main' WHERE thread_id<>'assistant:main'",
        [],
    )
    .unwrap();
    db.execute(
        "DELETE FROM assistant_threads WHERE id<>'assistant:main'",
        [],
    )
    .unwrap();
    drop(db);

    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("The latest answer is saved.")?;
    app.wait_for("text:Earlier messages")?;
    // The newest prior SQL page is in the same scrollable conversation;
    // the oldest rows are not yet mounted and the composer remains active.
    app.wait_for("id:conversation-message-ui-history-59")?;
    assert!(
        !app.screen()
            .matches("id:conversation-message-ui-history-0")?
    );
    app.wait_for("label:Message")?;
    app.wait_until(
        "latest answer remains in view after initial history load",
        GONE,
        |screen| {
            screen
                .layout("text:The latest answer is saved.")
                .is_ok_and(|layout| {
                    layout.is_some_and(|row| {
                        !row.clipped
                            && row.bounds.origin.y.0 >= 0.0
                            && row.bounds.origin.y.0 < 844.0
                    })
                })
        },
    )?;
    // A single scroll input stops at the top before the older page arrives.
    // The headless drag helper instead keeps moving to its original absolute
    // offset even when the app has correctly restored its prepend anchor.
    app.wheel(
        "id:assistant-thread-scroll",
        nsh_core::geometry::Point {
            x: nsh_core::geometry::Points(0.0),
            y: nsh_core::geometry::Points(-10_000.0),
        },
    )?;
    // The start control disappears once the previous SQL page is exhausted.
    // Rows before the anchor need not be mounted until we scroll to them.
    app.wait_for_gone("text:Earlier messages", GONE)?;
    app.wait_until(
        "prior top row remains visible after prepend",
        GONE,
        |screen| {
            screen
                .layout("id:conversation-message-ui-history-20")
                .is_ok_and(|layout| {
                    layout.is_some_and(|row| {
                        !row.clipped
                            && row.bounds.origin.y.0 >= 0.0
                            && row.bounds.origin.y.0 < 844.0
                    })
                })
        },
    )?;
    app.wheel(
        "id:assistant-thread-scroll",
        nsh_core::geometry::Point {
            x: nsh_core::Points(0.0),
            y: nsh_core::Points(-10_000.0),
        },
    )?;
    app.wait_for("id:conversation-message-ui-history-0")?;
    assert!(!app.shows("text:Viewing an earlier item"));
    app.wait_for("label:Message")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:New topic")?;
    app.wait_for("label:Message")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Personal Agent")?;
    app.wait_until("restore reading position across topics", GONE, |screen| {
        screen
            .layout("id:conversation-message-ui-history-0")
            .is_ok_and(|layout| {
                layout.is_some_and(|row| {
                    !row.clipped && (0.0..844.0).contains(&row.bounds.origin.y.0)
                })
            })
    })?;
    app.press_ready("label:Threads")?;
    app.type_ready("label:Search messages", "Archived needle")?;
    app.press_ready("label:Search")?;
    app.wait_for("text:Search results")?;
    app.press_ready("text:Archived needle message")?;
    app.wait_for("text:Viewing an earlier item")?;
    app.wait_for_gone("label:Message", GONE)?;
    app.wait_until("exact archived message is visible", GONE, |screen| {
        screen
            .layout("id:conversation-message-ui-history-0")
            .is_ok_and(|layout| {
                layout.is_some_and(|row| {
                    !row.clipped && row.bounds.origin.y.0 >= 0.0 && row.bounds.origin.y.0 < 844.0
                })
            })
    })?;
    app.press_ready("text:Return to latest")?;
    app.wait_for("The latest answer is saved.")?;
    app.wait_for("label:Message")?;
    assert_eq!(provider.requests().len(), 2);
    Ok(())
}

#[test]
fn pending_directory_reopens_an_old_topic_without_starting_a_new_request() -> Result<(), String> {
    use common::provider::{Provider, propose, send, wait_card};
    let provider = Provider::new(vec![propose(vec![meal_record()])]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:New topic")?;
    send(&mut app, "Record a noodle lunch")?;
    wait_card(&mut app)?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Personal Agent")?;
    app.wait_for("text:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.press_ready("id:thread-drawer >> text:Drafts & approvals")?;
    app.wait_for("text:Drafts & approvals")?;
    // The pending list advertises the actual proposal, regardless of selected
    // thread. The row is the only action and opens that exact receipt.
    app.press_ready("id:assistant-pending-0")?;
    app.wait_for("Confirm and save")?;
    assert_eq!(provider.requests().len(), 1);
    assert!(stored_meals(dir.path()).is_empty());
    Ok(())
}

#[test]
fn tasks_show_pending_artifact_and_follow_exact_source_without_replay() -> Result<(), String> {
    use common::provider::{Provider, propose, records, send, wait_card};
    let provider = Provider::new(vec![propose(vec![meal_record()])]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Record a noodle lunch")?;
    wait_card(&mut app)?;
    let capture = records(dir.path(), "capture_drafts").remove(0)["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(stored_meals(dir.path()).is_empty());

    app.press_ready("label:Threads")?;
    app.press_ready("text:Tasks")?;
    app.wait_for("text:Needs review")?;
    app.set_viewport(nsh_core::geometry::Size::new(
        nsh_core::geometry::Points(360.0),
        nsh_core::geometry::Points(640.0),
    ))?;
    app.set_environment("large task text", |e| e.font_scale = 1.3)?;
    let status = app
        .screen()
        .layout("text:Needs review")?
        .expect("task status");
    let title = app
        .screen()
        .layout("id:assistant-task-0 >> text:Record a noodle lunch")?
        .expect("task title");
    assert!(
        !status.clipped
            && status.bounds.origin.y.0 >= title.bounds.origin.y.0 + title.bounds.size.height.0
    );
    app.press_ready("id:assistant-task-0")?;
    app.wait_for("text:Outputs and actions")?;
    app.press_ready(&format!("id:assistant-task-artifact-Capture-{capture}"))?;
    app.wait_for("Confirm and save")?;
    assert_eq!(provider.requests().len(), 1);
    app.press_ready("Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(stored_meals(dir.path()).len(), 1);
    app.press_ready("label:Threads")?;
    app.press_ready("text:Tasks")?;
    app.wait_for("text:Completed")?;
    assert_eq!(provider.requests().len(), 1);
    Ok(())
}

#[test]
fn review_analysis_opens_a_local_report_and_memory_pause_stays_in_the_thread() -> Result<(), String>
{
    let (mut app, _) = start(Vec::new(), None);
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-analysis")?;
    app.wait_for("text:Local analysis")?;
    app.press_ready("text:Daily spending")?;
    app.wait_for("id:assistant-report")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved memories")?;
    app.press_ready("id:assistant-memory-toggle")?;
    app.wait_for("text:Memory search in this thread: paused")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:/Memory paused/")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:New topic")?;
    app.press_ready("label:Threads")?;
    app.press_ready("text:Saved memories")?;
    app.wait_for("text:Memory search in this thread: on")?;
    Ok(())
}
