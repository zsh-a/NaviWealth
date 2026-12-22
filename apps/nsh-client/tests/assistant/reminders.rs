//! One sentence to one confirmed reminder, with and without a model.
use crate::common;

use common::{provider::*, *};

fn rows(dir: &std::path::Path) -> Vec<(String, String)> {
    let db = rusqlite::Connection::open(database_in(dir)).unwrap();
    let mut query = db
        .prepare("SELECT rule,state FROM reminders ORDER BY id")
        .unwrap();
    query
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn a_sentence_becomes_one_card_that_only_the_owner_turns_on() -> Result<(), String> {
    let dinner = json!({"action":"set","rule":{"title":"Log dinner","when":{"kind":"daily","time":"21:00"},
        "condition":{"kind":"compare","value":{"source":"meals","period":"today","slot":"dinner"},"op":"eq","than":"0"}}});
    let provider = Provider::new(vec![
        Reply::Tool(
            "bad",
            "propose_reminder",
            json!({"action":"set","rule":{"title":"Mood","when":{"kind":"change"},
            "condition":{"kind":"compare","value":{"source":"market_mood"},"op":"lt","than":"1"}}}),
        ),
        Reply::Tool("dinner", "propose_reminder", dinner),
        Reply::Text("Check the card."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Remind me at nine if dinner is not logged.")?;
    app.wait_for("Check the card.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.wait_for("text:Set this reminder?")?;
    app.wait_for("text:Every day 21:00, if no dinners logged today")?;
    assert!(rows(dir.path()).is_empty(), "a card is not a write");
    let requests = provider.requests();
    let refused = requests[1]["messages"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .to_string();
    assert!(refused.contains("is not valid"), "{refused}");

    app.press_ready("text:1 hour earlier")?;
    app.wait_for("text:Every day 20:00, if no dinners logged today")?;
    app.press_ready("id:reminder-confirm")?;
    app.wait_for("text:Reminder is on")?;
    let saved = rows(dir.path());
    assert_eq!(saved.len(), 1);
    assert!(
        saved[0].0.contains("20:00:00") && saved[0].1 == "on",
        "{saved:?}"
    );

    app.press_ready("text:Undo")?;
    app.wait_for("text:Undone")?;
    assert!(rows(dir.path()).is_empty());
    Ok(())
}

#[test]
fn ready_made_offers_and_the_list_work_without_a_model() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    app.press_ready("id:extension-action-alerts")?;
    app.press_ready("id:reminder-new")?;
    app.press_ready("text:Log dinner")?;
    app.press_ready("id:reminder-confirm")?;
    app.wait_for("text:Reminder is on")?;
    app.press_ready("text:All reminders")?;
    app.press_ready("id:reminder-row")?;
    assert!(!app.shows("task-sheet >> label:Threshold"));
    app.press_ready("task-sheet >> text:Pause")?;
    app.wait_for("task-sheet >> text:Paused")?;
    assert_eq!(rows(dir.path())[0].1, "paused");
    app.press_ready("task-sheet >> text:Resume")?;
    app.wait_for("task-sheet >> text:/^Next /")?;
    app.press_ready("task-sheet >> text:Remove")?;
    app.wait_for("text:Reminder removed")?;
    assert!(rows(dir.path()).is_empty());
    app.press_ready("task-sheet >> text:Undo")?;
    app.wait_for("id:reminder-row")?;
    assert_eq!(rows(dir.path()).len(), 1);
    Ok(())
}
