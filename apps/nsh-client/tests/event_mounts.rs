//! The General events package contributes to the existing four tabs. No
//! extension-only timeline or alternate source of record truth is involved.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use nsh_core::geometry::Points;

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.press_ready(selector)
}

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    ready(app, &format!("id:extension-action-{id}"))
}

fn event_records(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Records")?;
    ready(app, "label:记录类型: 事件")
}

#[test]
fn immediate_scale_picker_does_not_cover_its_choices_with_the_previous_undo() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡 +1 杯")?;
    app.scroll("text:今日摄入", Points(360.0))?;
    app.press_ready("text:咖啡 +1 杯")?;
    app.wait_for("text:Logged · 咖啡 +1 杯")?;
    app.press_ready("text:头疼")?;
    app.wait_for("task-sheet >> text:3")?;
    app.wait_for("task-sheet >> text:Undo")?;
    app.press_ready("task-sheet >> text:3")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Logged · 头疼 3/5")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_events WHERE ext='events'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    Ok(())
}

#[test]
fn general_events_quick_log_joins_today_records_and_review() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡 +1 杯")?;
    app.scroll("text:今日摄入", Points(360.0))?;
    app.press_ready("text:咖啡 +1 杯")?;
    app.wait_for("text:Logged · 咖啡 +1 杯")?;
    app.wait_for("text:咖啡")?;
    event_records(&mut app)?;
    app.wait_for("text:咖啡")?;
    ready(&mut app, "text:咖啡")?;
    app.wait_for("text:记录详情")?;
    // The extension worker can open native confirmation after the press
    // step returns. Observe the actual dialog before answering it.
    app.answer_dialogs_myself();
    let dialogs = app.screen().dialogs().len();
    action(&mut app, "record-delete")?;
    app.wait_until("native record deletion confirmation", GONE, |screen| {
        screen.dialogs().len() > dialogs
    })?;
    assert_eq!(
        app.pending_dialog()
            .and_then(|dialog| dialog.title.as_deref()),
        Some("Delete record?")
    );
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Delete record".into()))?;
    app.wait_for("text:Deleted")?;
    app.wait_for("Undo")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_events WHERE ext='events'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    app.press_ready("Undo")?;
    app.wait_for("text:咖啡")?;
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_events WHERE ext='events'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    app.press_ready("label:Back")?;
    // The same record contributes to the current review, not the preceding week.
    app.press_ready("label:Review")?;
    ready(&mut app, "label:期间: 本周")?;
    app.scroll("id:extension-action-open-events", Points(500.0))?;
    action(&mut app, "open-events")?;
    app.wait_for("text:咖啡")?;
    app.wait_for("text:1 杯")?;
    app.press_ready("label:Back")?;
    ready(&mut app, "label:期间: 上周")?;
    app.scroll("id:extension-action-open-events", Points(500.0))?;
    action(&mut app, "open-events")?;
    app.wait_for("text:0 杯")?;
    assert!(!app.shows("text:1 杯"));
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡")?;
    event_records(&mut app)?;
    app.wait_for("text:咖啡")?;
    action(&mut app, "open-calendar")?;
    action(&mut app, "calendar-focus")?;
    app.wait_for("id:extension-action-all-days")?;
    app.wait_for("text:咖啡")?;
    drop(app);
    // The enable switch hides the contribution without losing its local record.
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute("UPDATE ext_state SET enabled=0 WHERE ext='events'", [])
        .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    event_records(&mut app)?;
    app.wait_for("text:共 0 条记录")?;
    assert!(!app.shows("text:咖啡"));
    drop(app);
    db.execute("UPDATE ext_state SET enabled=1 WHERE ext='events'", [])
        .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡 +1 杯")?;
    event_records(&mut app)?;
    app.wait_for("text:咖啡")?;
    Ok(())
}

fn manage_kinds(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()?;
    app.press_ready("text:通用事件")?;
    app.press_ready("text:Manage event kinds")?;
    app.wait_for("text:Event kinds")?;
    Ok(())
}

fn close_kinds_to_today(app: &mut Headless, kind: &str) -> Result<(), String> {
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for(&format!("text:{kind}"))?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.wait_for("label:Today")?;
    Ok(())
}

#[test]
fn custom_event_kind_persists_and_archive_preserves_its_history() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡 +1 杯")?;
    manage_kinds(&mut app)?;
    app.press_ready("text:Add event kind")?;
    app.wait_for("label:Event kind name")?;
    app.press_ready("text:Quantity")?;
    app.type_ready("label:Event kind name", "Water")?;
    app.type_ready("label:Quantity unit", "ml")?;
    app.clear_ready("label:Amount per tap")?;
    app.type_ready("label:Amount per tap", "250")?;
    app.press_ready("text:Save event kind")?;
    app.wait_for("text:Quantity · +250 ml · Quick log")?;
    close_kinds_to_today(&mut app, "Water")?;
    ready(&mut app, "text:Water +250 ml")?;
    app.wait_for("text:Logged · Water +250 ml")?;
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:Water +250 ml")?;
    manage_kinds(&mut app)?;
    app.press_ready("text:Water")?;
    app.wait_for("text:Edit event kind")?;
    app.clear_ready("label:Event kind name")?;
    app.type_ready("label:Event kind name", "Water intake")?;
    app.press_ready("text:Archive kind")?;
    app.press_ready("text:Save event kind")?;
    app.wait_for("text:Quantity · +250 ml · Archived")?;
    close_kinds_to_today(&mut app, "Water intake")?;
    assert!(!app.shows("text:Water intake +250 ml"));
    event_records(&mut app)?;
    app.wait_for("text:Water")?;
    app.wait_for("text:250 ml")?;
    app.press_ready("label:Review")?;
    ready(&mut app, "label:期间: 本周")?;
    app.scroll("id:extension-action-open-events", Points(500.0))?;
    action(&mut app, "open-events")?;
    app.wait_for("text:查看 · Water intake · 通用事件")?;
    app.press_ready("text:查看 · Water intake · 通用事件")?;
    app.wait_for("text:Water intake")?;
    app.wait_for("text:250 ml")?;
    drop(app);

    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let body: String = db
        .query_row(
            "SELECT body FROM ext_event_kinds WHERE ext='events'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let definition: navi_extensions::OwnerKind = serde_json::from_str(&body).unwrap();
    assert!(definition.archived && definition.custom);
    let event_body: String = db
        .query_row("SELECT body FROM ext_events WHERE ext='events'", [], |r| {
            r.get(0)
        })
        .unwrap();
    let event: navi_extensions::StoredEvent = serde_json::from_str(&event_body).unwrap();
    assert_eq!(event.kind.id, definition.kind.id);
    assert_eq!(
        event.kind.name, "Water",
        "historical row preserves recorded label"
    );
    assert_eq!(event.value, navi_extensions::EventValue::Quantity(250));
    drop(db);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    manage_kinds(&mut app)?;
    app.press_ready("text:Water intake")?;
    app.press_ready("text:Archive kind")?;
    app.press_ready("text:Pin to Today")?;
    app.press_ready("text:Save event kind")?;
    app.wait_for("text:Quantity · +250 ml · Quick log")?;
    close_kinds_to_today(&mut app, "Water intake")?;
    app.wait_for("text:Water intake +250 ml")?;
    Ok(())
}

#[test]
fn review_sleep_association_requires_review_grant_and_measured_days() -> Result<(), String> {
    use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡 +1 杯")?;
    drop(app);
    let today = today();
    let offset = (today.0.weekday().to_monday_zero_offset() + 1) % 7;
    let first = today.plus_days(-7 - offset as i32);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    for (i, hours) in [6, 7, 8, 9].into_iter().enumerate() {
        let day = first.plus_days(i as i32).to_string();
        db.execute(
            "INSERT INTO garmin_days(day,body,fetched_at_ms) VALUES(?1,?2,0)",
            rusqlite::params![
                day,
                json!({"day":day, "sleep_seconds":hours * 3600}).to_string()
            ],
        )
        .unwrap();
        if i < 2 {
            let id = format!("{i:032x}");
            let event = StoredEvent {
                id: id.clone(),
                extension_id: "events".into(),
                extension_name: "通用事件".into(),
                kind: RecordKind {
                    id: "headache".into(),
                    name: "头疼".into(),
                    value: ValueSpec::Scale,
                    pinned: true,
                },
                day,
                at_ms: 1,
                value: EventValue::Scale(3),
            };
            db.execute(
                "INSERT INTO ext_events(id,ext,body) VALUES(?1,'events',?2)",
                rusqlite::params![id, serde_json::to_string(&event).unwrap()],
            )
            .unwrap();
        }
    }
    let granted: Option<bool> = db
        .query_row(
            "SELECT granted FROM ext_grants WHERE ext='events' AND permission='read-health'",
            [],
            |r| r.get(0),
        )
        .ok();
    assert!(
        !granted.unwrap_or(false),
        "health summary is optional, not silently granted"
    );
    // The canonical Review provider owns this aggregate with its own explicit
    // health + event-association manifest declaration. The event package's
    // separate health grant remains off, including for AI review (event_review.rs).
    let verify = |app: &mut Headless| -> Result<(), String> {
        app.press_ready("label:Review")?;
        app.wait_for("text:/.*头疼 2 days.*/")?;
        app.scroll("id:extension-action-open-events", Points(500.0))?;
        action(app, "open-events")?;
        ready(app, "text:/^(已选|查看) · 头疼 · 通用事件$/")?;
        app.wait_for("text:已选 · 头疼 · 通用事件")?;
        action(app, "open-event-association")?;
        app.wait_for("text:头疼与睡眠")?;
        app.wait_for("text:6 小时 30 分")?;
        app.wait_for("text:8 小时 30 分")?;
        app.wait_for("text:/.*仅为观察关联.*不能说明事件导致睡眠变化.*/")?;
        Ok(())
    };
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    verify(&mut app)?;
    drop(app);
    db.execute(
        "UPDATE ext_grants SET granted=0 WHERE ext='review-overview' AND permission='read-review'",
        [],
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Review")?;
    app.wait_for("text:/^请在扩展权限中允许读取回顾汇总/")?;
    assert!(!app.shows("id:extension-action-open-events"));
    drop(app);
    db.execute(
        "UPDATE ext_grants SET granted=1 WHERE ext='review-overview' AND permission='read-review'",
        [],
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    verify(&mut app)?;
    Ok(())
}
