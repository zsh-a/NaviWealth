//! Local controls and assistant cards both require explicit confirmation.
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
    let conversation = records(dir.path(), "assistant_sessions");
    app.press_ready("id:extension-action-alerts")?;
    app.press_ready("id:reminder-new")?;
    app.press_ready("text:Log dinner")?;
    app.wait_for("id:reminder-preview")?;
    app.back()?;
    app.wait_for("id:reminder-offer-0")?;
    assert!(rows(dir.path()).is_empty());
    app.press_ready("text:Log dinner")?;
    app.press_ready("task-sheet >> text:21")?;
    for key in ["1", "8", "4", "5"] {
        app.press_key(key)?;
    }
    app.wait_for("task-sheet >> text:Every day")?;
    app.wait_for("task-sheet >> text:18")?;
    app.wait_for("task-sheet >> text:45")?;
    app.wait_for("text:If no dinners logged today")?;
    assert!(!app.shows("text:/^Now: /"));
    app.press_ready("id:reminder-evidence")?;
    app.wait_for("task-sheet >> text:/^Now: /")?;
    assert!(rows(dir.path()).is_empty());
    app.press_ready("id:reminder-confirm")?;
    app.wait_for("text:Reminder is on")?;
    app.wait_for("id:reminder-row")?;
    assert_eq!(records(dir.path(), "assistant_sessions"), conversation);
    let initial = rows(dir.path());
    assert!(initial[0].0.contains("18:45:00"));
    app.press_ready("id:reminder-row")?;
    app.press_ready("task-sheet >> text:Change")?;
    app.wait_for("id:reminder-confirm")?;
    assert!(
        app.screen()
            .accessibility(Some("id:reminder-confirm"))?
            .unwrap()
            .disabled
    );
    app.press_ready("task-sheet >> text:Only once")?;
    assert!(app.screen().enabled("id:reminder-confirm")?);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Keep editing".into()));
    app.back()?;
    app.wait_for("id:reminder-preview")?;
    assert!(app.screen().enabled("id:reminder-confirm")?);
    assert_eq!(rows(dir.path()), initial);
    app.press_ready("id:reminder-confirm")?;
    app.wait_for("text:Reminder updated")?;
    let updated: Value = serde_json::from_str(&rows(dir.path())[0].0).unwrap();
    assert_eq!(updated["once"], true);
    app.press_ready("task-sheet >> text:Undo")?;
    assert_eq!(rows(dir.path()), initial);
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
