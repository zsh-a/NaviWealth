//! Actual generated provider and consumer installers share only their declared
//! count contract. The two owner grants remain independent.
#![cfg(feature = "extensions")]

mod common;
use common::*;
use rusqlite::{Connection, OptionalExtension};

const PUBLISH: &str = "text:/^Publish declared read-only services/";
const PAIR: &str = "text:/^Read from 每日清单/";
const UNAVAILABLE: &str = "text:Provider service publishing is not authorized";
const OPEN: &str = "Open extension page";
const PRIVATE_TITLE: &str = "Personal reading notes";

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_until(selector, GONE, |screen| {
        screen.enabled(selector).unwrap_or(false)
    })?;
    app.press(selector)
}

fn install(app: &mut Headless, name: &str, bytes: &'static [u8]) -> Result<(), String> {
    let name = name.to_owned();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            name.clone(),
            "application/json",
            ImageData::new(bytes.to_vec()),
        )]
    });
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")
}

fn publishing(db: &Connection) -> bool {
    db.query_row(
        "SELECT granted FROM ext_grants WHERE ext='daily-checklist' AND permission='publish-services'",
        [],
        |row| row.get(0),
    )
    .unwrap()
}

fn paired(db: &Connection) -> bool {
    db.query_row(
        "SELECT granted FROM ext_pair_grants WHERE reader='checklist-review' AND provider='daily-checklist'",
        [],
        |row| row.get(0),
    )
    .unwrap()
}

#[test]
fn generated_checklist_services_require_both_grants_and_return_live_counts() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")?;
    install(
        &mut app,
        "daily-checklist.nwx",
        navi_extensions::examples::DAILY_CHECKLIST,
    )?;
    app.wait_for("id:extension-daily-checklist")?;
    let db = Connection::open(database_in(dir.path())).unwrap();
    assert!(!publishing(&db));
    app.press("text:每日清单")?;
    app.press(OPEN)?;
    app.wait_for("text:共 0 项")?;
    ready(&mut app, "id:extension-action-open-create")?;
    app.wait_for("label:事项名称")?;
    app.type_text("label:事项名称", PRIVATE_TITLE)?;
    ready(&mut app, "Save 事项名称")?;
    ready(&mut app, "id:extension-action-task-add")?;
    app.wait_for("text:该事项已在当天清单中。")?;
    app.press("label:Back")?;
    app.wait_for("text:共 1 项")?;
    app.press("label:Back")?;
    app.press("label:Back")?;

    install(
        &mut app,
        "checklist-review.nwx",
        navi_extensions::examples::CHECKLIST_REVIEW,
    )?;
    app.wait_for("id:extension-checklist-review")?;
    assert!(!paired(&db));
    app.press("text:清单进度")?;
    app.wait_for("text:Waiting for dependency")?;
    assert!(!app.shows(OPEN));
    app.press(PAIR)?;
    assert!(paired(&db));
    app.wait_for(UNAVAILABLE)?;
    assert!(!app.shows(OPEN));
    app.press("label:Back")?;
    app.press("text:每日清单")?;
    app.press(PUBLISH)?;
    assert!(publishing(&db));
    app.press("label:Back")?;
    app.press("text:清单进度")?;
    app.wait_for("text:Running")?;
    app.press(OPEN)?;
    app.wait_for("text:0 / 1")?;
    assert!(!app.shows(PRIVATE_TITLE));
    ready(&mut app, "id:extension-action-day-prev")?;
    app.wait_for("text:0 / 0")?;
    ready(&mut app, "id:extension-action-day-today")?;
    app.wait_for("text:0 / 1")?;
    app.press("label:Back")?;
    app.press("label:Back")?;

    // Completing a provider row changes the consumer's next read, without
    // granting access to the title or a copy of the provider database.
    app.press("text:每日清单")?;
    app.press(OPEN)?;
    app.wait_for(PRIVATE_TITLE)?;
    ready(&mut app, "id:extension-action-task-toggle-0")?;
    app.wait_for("重新打开")?;
    app.press("label:Back")?;
    app.press("label:Back")?;
    app.press("text:清单进度")?;
    app.press(OPEN)?;
    app.wait_for("text:1 / 1")?;
    assert!(!app.shows(PRIVATE_TITLE));
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_private_data WHERE ext='checklist-review'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    let storage: Option<String> = db
        .query_row(
            "SELECT body FROM ext_storage WHERE ext='checklist-review'",
            [],
            |row| row.get(0),
        )
        .optional()
        .unwrap();
    if let Some(storage) = storage {
        assert_eq!(serde_json::from_str::<Value>(&storage).unwrap(), json!({}));
    }
    app.press("label:Back")?;
    app.press("label:Back")?;

    app.press("text:每日清单")?;
    app.press(PUBLISH)?;
    assert!(!publishing(&db));
    assert!(paired(&db));
    app.press("label:Back")?;
    app.press("text:清单进度")?;
    app.wait_for("text:Waiting for dependency")?;
    app.wait_for(UNAVAILABLE)?;
    assert!(!app.shows(OPEN));
    app.press("label:Back")?;
    app.press("text:每日清单")?;
    app.press(PUBLISH)?;
    assert!(publishing(&db));
    app.press("label:Back")?;
    app.press("text:清单进度")?;
    app.press(OPEN)?;
    app.wait_for("text:1 / 1")?;
    app.press("label:Back")?;
    app.press(PAIR)?;
    assert!(!paired(&db));
    app.wait_for("text:Waiting for dependency")?;
    assert!(!app.shows(OPEN));
    assert_eq!(db.query_row("SELECT count(*) FROM ext_audit WHERE ext='checklist-review' AND event IN ('run-failed','runtime-disabled')", [], |row| row.get::<_, i64>(0)).unwrap(), 0);
    Ok(())
}
