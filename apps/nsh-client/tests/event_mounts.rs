//! The General events package contributes to the existing four tabs. No
//! extension-only timeline or alternate source of record truth is involved.
#![cfg(feature = "extensions")]
mod common;
use common::*;

#[test]
fn immediate_scale_picker_does_not_cover_its_choices_with_the_previous_undo() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡 +1 杯")?;
    app.press("text:咖啡 +1 杯")?;
    app.wait_for("text:Logged · 咖啡 +1 杯")?;
    app.press("text:头疼")?;
    app.wait_for("task-sheet >> text:3")?;
    app.wait_for("task-sheet >> text:Undo")?;
    app.press("task-sheet >> text:3")?;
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
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡 +1 杯")?;
    app.press("text:咖啡 +1 杯")?;
    app.wait_for("text:Logged · 咖啡 +1 杯")?;
    app.wait_for("text:咖啡")?;
    app.press("label:Records")?;
    app.press("text:Events")?;
    app.wait_for("text:咖啡")?;
    app.press("text:咖啡")?;
    app.wait_for("text:Event")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Delete record".into()));
    app.press("text:Delete record")?;
    app.wait_for_gone("text:咖啡", GONE)?;
    app.press("Undo")?;
    app.wait_for("text:咖啡")?;
    // The same record contributes to the current review, not the preceding week.
    app.press("label:Review")?;
    app.press("text:This week")?;
    app.wait_for("text:Events")?;
    app.wait_for("text:咖啡")?;
    app.wait_for("text:1 杯")?;
    app.press("text:Last week")?;
    assert!(!app.shows("text:1 杯"));
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡")?;
    app.press("label:Records")?;
    app.press("text:Events")?;
    app.wait_for("text:咖啡")?;
    app.press("label:Go to a day")?;
    app.press(&format!("id:date-{}", today()))?;
    app.press("text:/^Choose /")?;
    app.wait_for("All days")?;
    app.wait_for("text:咖啡")?;
    drop(app);
    // The enable switch hides the contribution without losing its local record.
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute("UPDATE ext_state SET enabled=0 WHERE ext='events'", [])
        .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Records")?;
    assert!(!app.shows("text:Events"));
    assert!(!app.shows("text:咖啡"));
    drop(app);
    db.execute("UPDATE ext_state SET enabled=1 WHERE ext='events'", [])
        .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡 +1 杯")?;
    app.press("label:Records")?;
    app.press("text:Events")?;
    app.wait_for("text:咖啡")?;
    Ok(())
}

fn manage_kinds(app: &mut Headless) -> Result<(), String> {
    app.press("label:Today")?;
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")?;
    app.press("text:通用事件")?;
    app.press("text:Manage event kinds")?;
    app.wait_for("text:Event kinds")?;
    Ok(())
}

fn close_kinds_to_today(app: &mut Headless, kind: &str) -> Result<(), String> {
    app.press("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for(&format!("text:{kind}"))?;
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.wait_for("label:Today")?;
    Ok(())
}

#[test]
fn custom_event_kind_persists_and_archive_preserves_its_history() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡 +1 杯")?;
    manage_kinds(&mut app)?;
    app.press("text:Add event kind")?;
    app.wait_for("label:Event kind name")?;
    app.press("text:Quantity")?;
    app.type_text("label:Event kind name", "Water")?;
    app.type_text("label:Quantity unit", "ml")?;
    app.clear("label:Amount per tap")?;
    app.type_text("label:Amount per tap", "250")?;
    app.press("text:Save event kind")?;
    app.wait_for("text:Quantity · +250 ml · Quick log")?;
    close_kinds_to_today(&mut app, "Water")?;
    app.press("text:Water +250 ml")?;
    app.wait_for("text:Logged · Water +250 ml")?;
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:Water +250 ml")?;
    manage_kinds(&mut app)?;
    app.press("text:Water")?;
    app.wait_for("text:Edit event kind")?;
    app.clear("label:Event kind name")?;
    app.type_text("label:Event kind name", "Water intake")?;
    app.press("text:Archive kind")?;
    app.press("text:Save event kind")?;
    app.wait_for("text:Quantity · +250 ml · Archived")?;
    close_kinds_to_today(&mut app, "Water intake")?;
    assert!(!app.shows("text:Water intake +250 ml"));
    app.press("label:Records")?;
    app.press("text:Events")?;
    app.wait_for("text:Water")?;
    app.wait_for("text:250 ml")?;
    app.press("label:Review")?;
    app.press("text:This week")?;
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
    app.press("text:Water intake")?;
    app.press("text:Archive kind")?;
    app.press("text:Pin to Today")?;
    app.press("text:Save event kind")?;
    app.wait_for("text:Quantity · +250 ml · Quick log")?;
    close_kinds_to_today(&mut app, "Water intake")?;
    app.wait_for("text:Water intake +250 ml")?;
    Ok(())
}

#[test]
fn headache_sleep_observation_needs_the_health_grant_and_measured_days() -> Result<(), String> {
    use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};
    let dir = tempfile::tempdir().unwrap();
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
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Review")?;
    app.press("text:Last week")?;
    app.wait_for("text:2 days")?;
    assert!(!app.shows("text:Sleep and headache logs"));
    drop(app);
    db.execute("INSERT INTO ext_grants VALUES('events','read-health',1) ON CONFLICT(ext,permission) DO UPDATE SET granted=1", []).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Review")?;
    app.press("text:Last week")?;
    app.wait_for("text:Sleep and headache logs")?;
    app.wait_for("text:/On 2 days with headache logs, sleep the night before averaged 6h 30m;/")?;
    app.wait_for(
        "text:Small sample · Garmin sleep data · observation only, not a causal finding.",
    )?;
    drop(app);
    db.execute(
        "UPDATE ext_grants SET granted=0 WHERE ext='events' AND permission='read-health'",
        [],
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Review")?;
    app.press("text:Last week")?;
    app.wait_for("text:2 days")?;
    assert!(!app.shows("text:Sleep and headache logs"));
    Ok(())
}
