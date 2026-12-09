//! Default Review provider: unknown intake, dated notes and native write recovery.
//! Period selection, comparison navigation and detailed body/finance views are
//! covered by extension_review_overview rather than the retired native strip.
use crate::common;
use common::*;
fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    common::review::press(app, selector)
}
fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    ready(app, &format!("id:extension-action-{id}"))
}
fn current_week(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Review")?;
    ready(app, "label:期间: 本周")?;
    common::review::selected(app, "week-0")?;
    app.wait_for("id:extension-action-period-week-0 >> text:/^进行中 · /")
}
fn open_note(app: &mut Headless) -> Result<(), String> {
    current_week(app)?;
    action(app, "open-notes")?;
    action(app, "edit-note")?;
    app.wait_for("id:review-note-day")
}

#[test]
fn weekly_intake_uses_logged_days_and_past_weeks_stay_empty() -> Result<(), String> {
    let (mut app, _) = start(pasta_today(), None);
    current_week(&mut app)?;
    action(&mut app, "open-body")?;
    app.wait_for("text:300 kcal/日")?;
    app.wait_for("text:/已记录日.*|本期 1 天/")?;
    action(&mut app, "older")?;
    app.wait_for("text:本期没有饮食或体重记录。")?;
    action(&mut app, "newer")?;
    app.wait_for("text:300 kcal/日")?;
    Ok(())
}

#[test]
fn first_use_review_never_displays_zero_intake() -> Result<(), String> {
    let (mut app, _) = start(vec![], None);
    current_week(&mut app)?;
    action(&mut app, "open-body")?;
    app.wait_for("text:本期没有饮食或体重记录。")?;
    assert!(!app.shows("text:0 kcal/日"));
    Ok(())
}

#[test]
fn a_note_survives_restart_and_stays_with_its_day() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    open_note(&mut app)?;
    app.type_ready("label:One sentence", "Dinner was lighter.")?;
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let text: String = db
        .query_row(
            "SELECT text FROM review_notes WHERE day = ?1",
            [today().to_string()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(text, "Dinner was lighter.");
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    current_week(&mut app)?;
    action(&mut app, "open-notes")?;
    app.wait_for("Dinner was lighter.")?;
    ready(&mut app, "label:期间: 上周")?;
    app.wait_for("text:本期还没有笔记。")?;
    ready(&mut app, "label:期间: 本周")?;
    app.wait_for("Dinner was lighter.")?;
    Ok(())
}

#[test]
fn the_note_limit_matches_storage_and_failed_writes_can_be_retried() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch("CREATE TRIGGER reject_note BEFORE INSERT ON review_notes BEGIN SELECT RAISE(ABORT,'fixture refuses writes'); END;").unwrap();
    open_note(&mut app)?;
    let line = "记".repeat(279) + "😀";
    app.type_ready("label:One sentence", &format!("{line}尾"))?;
    app.wait_for("280 / 280")?;
    app.wait_for("Could not save changes. Check device storage and try again.")?;
    assert!(!app.shows(&format!("{line}尾")));
    app.press_ready("label:Back")?;
    action(&mut app, "edit-note")?;
    app.wait_for("280 / 280")?;
    assert_eq!(
        app.screen().input_text("label:One sentence")?,
        Some(line.as_str())
    );
    db.execute("DROP TRIGGER reject_note", []).unwrap();
    app.press_ready("Try again")?;
    let kept: String = db
        .query_row("SELECT text FROM review_notes", [], |r| r.get(0))
        .unwrap();
    assert_eq!(kept, line);
    assert!(!app.shows("Try again"));
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    open_note(&mut app)?;
    assert_eq!(
        app.screen().input_text("label:One sentence")?,
        Some(line.as_str())
    );
    Ok(())
}
