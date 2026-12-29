//! Durable conversation cards and interrupted runs are reachable from the app.
use crate::common;
use common::{provider::*, *};

fn photo_reply() -> Reply {
    let mut meal = meal_record();
    meal["images"] = json!([1]);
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
    app.wait_for("id:extension-action-review-draft")?;
    assert!(!app.shows("id:today-intake"));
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
        stored_cover(dir.path(), "meal", meals[0]["id"].as_str().unwrap())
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
    app.press_ready("id:draft-options")?;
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
