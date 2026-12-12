//! Durable conversation cards and interrupted runs are reachable from the app.
use crate::common;
use common::{provider::*, *};

fn photo_reply() -> Reply {
    let mut meal = meal_record();
    meal["meal"]["source_image"] = json!(1);
    propose(vec![meal])
}

#[test]
fn leaving_while_reading_keeps_a_draft_to_confirm_later() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![Reply::Delayed(
        Box::new(photo_reply()),
        Duration::from_millis(800),
    )]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    attach_photo(&mut app)?;
    app.press_ready("label:Send message")?;
    app.wait_for("text:Stop")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:No meals yet")?;
    assert!(stored_meals(dir.path()).is_empty());
    app.press_ready("label:Records")?;
    app.wait_for("id:extension-action-record-review-0")?;
    assert_eq!(model.requests().len(), 1);
    app.press_ready("id:extension-action-record-review-0")?;
    wait_card(&mut app)?;
    app.wait_for("text:White rice")?;
    app.press_ready("text:Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    let meals = stored_meals(dir.path());
    assert_eq!(meals.len(), 1);
    assert_eq!(meals[0]["title"], "Beef noodle soup");
    assert!(
        meals[0]["photo"]
            .as_str()
            .unwrap()
            .starts_with("conversation-")
    );
    assert!(records(dir.path(), "capture_drafts").is_empty());
    Ok(())
}

#[test]
fn a_discarded_draft_can_be_brought_back() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![photo_reply()]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    attach_photo(&mut app)?;
    app.press_ready("label:Send message")?;
    wait_card(&mut app)?;
    let before = records(dir.path(), "capture_drafts");
    app.press_ready("text:Discard draft")?;
    app.wait_for("text:/^Draft discarded/")?;
    assert!(records(dir.path(), "capture_drafts").is_empty());
    app.press_ready("text:Restore draft")?;
    wait_card(&mut app)?;
    assert_eq!(records(dir.path(), "capture_drafts"), before);
    assert_eq!(model.requests().len(), 1);
    Ok(())
}

#[test]
fn a_recognition_cut_short_by_a_restart_can_be_tried_again() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![Reply::Wait, photo_reply()]);
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    attach_photo(&mut app)?;
    app.press_ready("label:Send message")?;
    model.wait_for_requests(1)?;
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("text:Retry")?;
    assert_eq!(model.requests().len(), 1);
    app.press_ready("text:Retry")?;
    wait_card(&mut app)?;
    assert_eq!(model.requests().len(), 2);
    assert!(stored_meals(dir.path()).is_empty());
    Ok(())
}

#[test]
fn quick_result_stays_in_the_conversation() -> Result<(), String> {
    let model = Provider::new(vec![propose(vec![meal_record()])]);
    let (mut app, _) = start(model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Lunch noodles")?;
    wait_card(&mut app)?;
    app.wait(Duration::from_millis(800))?;
    app.wait_for("label:Message")?;
    assert!(!app.shows("id:extension-action-all-today-records"));
    Ok(())
}

#[test]
fn historical_photo_draft_is_adopted_without_replaying_or_losing_evidence() -> Result<(), String> {
    use naviwealth_app::features::capture::{
        model as capture,
        model::{Draft, Status, Turn},
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let folder = database_in(dir.path())
        .parent()
        .unwrap()
        .join("meal-photos");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("legacy-photo.png"), photo()).unwrap();
    let mut meal = meal_record();
    meal["meal"]["source_image"] = json!(1);
    let (review, _) = capture::parse(&json!({"records":[meal]}).to_string()).unwrap();
    let draft = Draft {
        id: "capture-legacy".into(),
        created_at_ms: 1,
        input: "Old lunch photo".into(),
        correction: String::new(),
        photo: Some("legacy-photo.png".into()),
        attachments: Vec::new(),
        answers: Vec::new(),
        records: review,
        evidence: Vec::new(),
        question: String::new(),
        transcript: vec![
            Turn::Owner {
                text: "Old lunch photo".into(),
                photo: true,
                images: Vec::new(),
            },
            Turn::Assistant {
                reply: "{}".into(),
                records: 1,
                questions: Vec::new(),
                provider_output: Some(json!({"old_native":"kept only locally"})),
            },
        ],
        status: Status::Ready,
        model: "retired-recognizer".into(),
        extension_origin: None,
        legacy_meal: None,
    };
    db.execute(
        "INSERT INTO capture_drafts(id,created_at_ms,body) VALUES(?1,?2,?3)",
        rusqlite::params![
            draft.id,
            draft.created_at_ms,
            serde_json::to_string(&draft).unwrap()
        ],
    )
    .unwrap();
    drop(db);
    let model = Provider::new(Vec::new());
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    wait_card(&mut app)?;
    app.wait_for("Old lunch photo")?;
    assert!(stored_meals(dir.path()).is_empty());
    assert_eq!(model.requests().len(), 0);
    assert_eq!(records(dir.path(), "capture_drafts").len(), 1);
    assert_eq!(
        records(dir.path(), "capture_drafts")[0]["transcript"],
        serde_json::to_value(&draft.transcript).unwrap(),
        "historical native evidence stays intact without replay"
    );
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    wait_card(&mut app)?;
    app.press_ready("text:Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(stored_meals(dir.path())[0]["photo"], "legacy-photo.png");
    assert!(folder.join("legacy-photo.png").exists());
    assert!(records(dir.path(), "capture_drafts").is_empty());
    assert!(model.requests().is_empty());
    Ok(())
}

fn seed_single_meal(dir: &Path, status: &str, ready: bool) -> (Value, PathBuf) {
    let db = prepared_db(dir);
    let folder = database_in(dir).parent().unwrap().join("meal-photos");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("original-draft.png");
    std::fs::write(&path, photo()).unwrap();
    let foods = if ready {
        json!([{"id":42,"name":"Original rice","grams":125.0,
            "per_100g":{"kcal":116.0,"protein":2.6,"carbs":25.9,"fat":0.3},
            "source":{"kind":"estimate"},"confidence":"high","estimated_grams":150.0}])
    } else {
        json!([])
    };
    let draft = json!({"id":"old-photo-draft","day":today().to_string(),"slot":"dinner",
        "title":"Original estimate","foods":foods,"photo":"original-draft.png",
        "model":"old-meal-model","prompt_version":"meal-recognition-v3","skipped":1,
        "status":status,"created_at_ms":42});
    db.execute(
        "INSERT INTO meal_drafts(id,created_at_ms,body) VALUES('old-photo-draft',42,?1)",
        [draft.to_string()],
    )
    .unwrap();
    (draft, path)
}

#[test]
fn old_single_meal_ready_draft_moves_atomically_and_confirms_with_original_provenance()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (source, photo_path) = seed_single_meal(dir.path(), "ready", true);
    let model = Provider::new(Vec::new());
    let (app, storage) = start_in(Some(dir.path()), model.account(), None);
    assert!(records(dir.path(), "meal_drafts").is_empty());
    let drafts = records(dir.path(), "capture_drafts");
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0]["id"], source["id"]);
    assert_eq!(drafts[0]["created_at_ms"], source["created_at_ms"]);
    let sessions = records(dir.path(), "assistant_sessions");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0]["created_at_ms"], source["created_at_ms"]);
    assert!(stored_meals(dir.path()).is_empty());
    assert!(model.requests().is_empty());
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    assert_eq!(records(dir.path(), "capture_drafts"), drafts);
    assert_eq!(records(dir.path(), "assistant_sessions"), sessions);
    app.press_ready("label:Personal Agent")?;
    wait_card(&mut app)?;
    app.wait_for("Original rice")?;
    app.press_ready("text:Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    let meals = stored_meals(dir.path());
    assert_eq!(meals.len(), 1);
    for key in [
        "day",
        "slot",
        "title",
        "foods",
        "photo",
        "model",
        "prompt_version",
    ] {
        assert_eq!(meals[0][key], source[key], "{key}");
    }
    assert_eq!(meals[0]["logged_at_ms"], source["created_at_ms"]);
    assert!(records(dir.path(), "capture_drafts").is_empty());
    assert!(model.requests().is_empty());
    assert_eq!(std::fs::read(photo_path).unwrap(), photo());
    Ok(())
}

#[test]
fn old_single_meal_unfinished_drafts_keep_photo_and_explicit_continuation() -> Result<(), String> {
    for (status, expected) in [
        ("analyzing", "earlier recognition was interrupted"),
        ("failed", "earlier recognition failed"),
        ("no_food", "earlier recognition found no food"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (source, photo_path) = seed_single_meal(dir.path(), status, false);
        // Explicit continuation revises the original meal, not a new meal slot.
        let mut meal = meal_record();
        meal["day"] = source["day"].clone();
        meal["slot"] = source["slot"].clone();
        meal["meal"]["source_image"] = json!(1);
        let model = Provider::new(vec![propose(vec![meal])]);
        let (app, storage) = start_in(Some(dir.path()), model.account(), None);
        assert!(records(dir.path(), "meal_drafts").is_empty());
        let drafts = records(dir.path(), "capture_drafts");
        assert_eq!(drafts[0]["legacy_meal"]["status"], status);
        assert!(stored_meals(dir.path()).is_empty());
        assert!(model.requests().is_empty());
        drop(app);
        let (mut app, _) = start_in(
            Some(dir.path()),
            storage.entries().into_iter().collect(),
            None,
        );
        app.press_ready("label:Personal Agent")?;
        app.wait_for(&format!("text:/{expected}/"))?;
        assert!(!app.screen().enabled("text:Confirm and save")?);
        assert!(
            app.screen()
                .input_text("label:Message")?
                .unwrap_or_default()
                .contains("Dinner")
        );
        assert!(model.requests().is_empty());
        app.press_ready("label:Send message")?;
        wait_card(&mut app)?;
        app.wait_for("White rice")?;
        assert_eq!(model.requests().len(), 1);
        assert_eq!(
            records(dir.path(), "capture_drafts")[0]["id"],
            "old-photo-draft"
        );
        app.press_ready("text:Confirm and save")?;
        app.wait_for("Saved 1 record")?;
        let meals = stored_meals(dir.path());
        assert_eq!(meals.len(), 1);
        assert_eq!(meals[0]["day"], source["day"]);
        assert_eq!(meals[0]["slot"], source["slot"]);
        assert_eq!(meals[0]["photo"], "original-draft.png");
        assert_eq!(std::fs::read(&photo_path).unwrap(), photo());
    }
    Ok(())
}

#[test]
fn invalid_old_single_meal_inventory_never_partially_moves() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed_single_meal(dir.path(), "ready", true);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT INTO meal_drafts(id,created_at_ms,body) VALUES('invalid',99,'not json')",
        [],
    )
    .unwrap();
    drop(db);
    let mut config = mixed_config();
    config.data_dir = Some(dir.path().to_path_buf());
    let mut app = Headless::start(config).unwrap();
    app.wait_for("text:Local data unavailable")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    for (table, count) in [
        ("meal_drafts", 2),
        ("capture_drafts", 0),
        ("assistant_sessions", 0),
    ] {
        let actual: i64 = db
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(actual, count, "{table}");
    }
    Ok(())
}
