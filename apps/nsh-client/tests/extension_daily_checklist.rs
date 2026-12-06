//! The generated typed-table package exercises real owner controls, indexed
//! queries and atomic writes through the ordinary extension page lifecycle.
#![cfg(feature = "extensions")]

mod common;
use common::*;
use navi_extensions::{PrivateDatabase, PrivateRow};

fn press_ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_until(selector, GONE, |screen| {
        screen.enabled(selector).unwrap_or(false)
    })?;
    app.press(selector)
}

fn tasks(db: &rusqlite::Connection) -> Vec<PrivateRow> {
    let body: String = db
        .query_row(
            "SELECT body FROM ext_private_data WHERE ext='daily-checklist'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let private: PrivateDatabase = serde_json::from_str(&body).unwrap();
    private.check().unwrap();
    assert_eq!(private.schema.version, 1);
    private.tables["tasks"].clone()
}

fn expected_task(title: &str, done: bool) -> Value {
    let day = today().to_string();
    let key = format!("{day}:{title}");
    json!({"id":key,"values":{"key":key,"day":day,"title":title,"done":done}})
}

#[test]
fn generated_daily_checklist_adds_completes_renames_and_deletes_private_items() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "daily-checklist.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::DAILY_CHECKLIST.to_vec()),
        )]
    });
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")?;
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-daily-checklist")?;
    app.press("text:每日清单")?;
    app.press("Open extension page")?;
    app.wait_for("text:共 0 项")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(tasks(&db).is_empty());

    press_ready(&mut app, "id:extension-action-open-create")?;
    app.wait_for("label:事项名称")?;
    app.type_text("label:事项名称", "Read chapter")?;
    press_ready(&mut app, "Save 事项名称")?;
    app.wait_for("id:extension-action-task-add")?;
    assert!(tasks(&db).is_empty(), "saving input is not inserting a row");
    press_ready(&mut app, "id:extension-action-task-add")?;
    app.wait_for("text:该事项已在当天清单中。")?;
    assert_eq!(
        json!(tasks(&db)),
        json!([expected_task("Read chapter", false)])
    );
    assert!(!app.shows("id:extension-action-task-add"));

    app.press("label:Back")?;
    app.wait_for("text:共 1 项")?;
    app.wait_for("Read chapter")?;
    press_ready(&mut app, "id:extension-action-task-toggle-0")?;
    app.wait_for("重新打开")?;
    assert_eq!(
        json!(tasks(&db)),
        json!([expected_task("Read chapter", true)])
    );

    press_ready(&mut app, "id:extension-action-task-detail-0")?;
    app.wait_for("label:事项名称")?;
    app.clear("label:事项名称")?;
    app.type_text("label:事项名称", "Read later")?;
    press_ready(&mut app, "Save 事项名称")?;
    app.wait_for("id:extension-action-task-save")?;
    assert_eq!(
        json!(tasks(&db)),
        json!([expected_task("Read chapter", true)])
    );
    press_ready(&mut app, "id:extension-action-task-save")?;
    app.wait_for("text:事项已不存在")?;
    assert_eq!(
        json!(tasks(&db)),
        json!([expected_task("Read later", true)])
    );

    app.press("label:Back")?;
    app.wait_for("Read later")?;
    assert!(!app.shows("Read chapter"));
    press_ready(&mut app, "id:extension-action-task-detail-0")?;
    app.wait_for("id:extension-action-task-delete")?;
    press_ready(&mut app, "id:extension-action-task-delete")?;
    app.wait_for("id:extension-action-task-confirm-delete")?;
    assert_eq!(
        json!(tasks(&db)),
        json!([expected_task("Read later", true)])
    );
    press_ready(&mut app, "id:extension-action-task-cancel-delete")?;
    app.wait_for("id:extension-action-task-delete")?;
    assert_eq!(tasks(&db).len(), 1);
    press_ready(&mut app, "id:extension-action-task-delete")?;
    app.wait_for("id:extension-action-task-confirm-delete")?;
    press_ready(&mut app, "id:extension-action-task-confirm-delete")?;
    app.wait_for("text:事项已不存在")?;
    assert!(tasks(&db).is_empty());
    app.press("label:Back")?;
    app.wait_for("text:共 0 项")?;

    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    assert!(navi_health::store::meals(&db).unwrap().is_empty());
    assert!(stored_weights(dir.path()).is_empty());
    Ok(())
}
