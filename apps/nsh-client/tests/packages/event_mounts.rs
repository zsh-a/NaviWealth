//! The Daily tracking package contributes to the existing four tabs. No
//! extension-only timeline or alternate source of record truth is involved.
use crate::common;
use common::*;

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.press_ready(selector)
}

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    ready(app, &format!("id:extension-action-{id}"))
}

fn event_records(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Records")?;
    ready(app, "label:Record type: Event")
}

#[test]
fn immediate_scale_picker_does_not_cover_its_choices_with_the_previous_undo() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("label:咖啡 +1 杯")?;
    tab::press(&mut app, "pane-today", "label:咖啡 +1 杯")?;
    app.wait_for("text:Logged · 咖啡 +1 杯")?;
    tab::press(&mut app, "pane-today", "label:头疼")?;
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
    app.wait_for("label:咖啡 +1 杯")?;
    tab::press(&mut app, "pane-today", "label:咖啡 +1 杯")?;
    app.wait_for("text:Logged · 咖啡 +1 杯")?;
    app.wait_for("text:咖啡")?;
    event_records(&mut app)?;
    app.wait_for("text:咖啡")?;
    ready(&mut app, "text:咖啡")?;
    app.wait_for("task-header >> text:/日常追踪/")?;
    // The extension worker can open native confirmation after the press
    // step returns. Observe the actual dialog before answering it.
    app.answer_dialogs_myself();
    let dialogs = app.screen().dialogs().len();
    app.press_ready("id:record-more")?;
    app.press_sheet_action("text:Delete record")?;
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
    // The same record contributes to the current review, not the preceding week.
    app.press_ready("label:Review")?;
    common::review::choose(&mut app, "This week")?;
    review::press(&mut app, "id:extension-action-open-events")?;
    app.wait_for("text:咖啡")?;
    app.wait_for("text:1 杯")?;
    app.press_ready("label:Back")?;
    common::review::choose(&mut app, "Last week")?;
    review::press(&mut app, "id:extension-action-open-events")?;
    app.wait_for("text:0 杯")?;
    assert!(!app.shows("text:1 杯"));
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:咖啡")?;
    event_records(&mut app)?;
    app.wait_for("text:咖啡")?;
    action(&mut app, "open-calendar")?;
    app.press_ready("task-body-scroll >> text:/^(Today|Today)$/")?;
    app.wait_for("id:extension-action-clear-record-filters")?;
    app.wait_for("text:咖啡")?;
    drop(app);
    // The enable switch hides the contribution without losing its local record.
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute("UPDATE ext_state SET enabled=0 WHERE ext='events'", [])
        .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    event_records(&mut app)?;
    app.wait_for("label:Records calendar · Records: 0")?;
    assert!(!app.shows("text:咖啡"));
    drop(app);
    db.execute("UPDATE ext_state SET enabled=1 WHERE ext='events'", [])
        .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("label:咖啡 +1 杯")?;
    event_records(&mut app)?;
    app.wait_for("text:咖啡")?;
    Ok(())
}

fn manage_kinds(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    tab::press(app, "pane-today", "id:extension-action-tracker-options")?;
    app.press_ready("id:extension-action-manage-trackers")?;
    app.wait_for("id:extension-action-add-tracker")?;
    Ok(())
}

#[test]
fn bookmarks_update_in_place_on_a_scrolled_expanded_today() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    for n in 0..9 {
        let id = format!("owner-{n:024x}");
        let body = json!({"custom":true,"archived":false,"kind":{
            "id":id,"name":format!("Habit {n}"),"value":{"type":"occurrence"},"pinned":false
        }});
        db.execute(
            "INSERT INTO ext_event_kinds VALUES('events',?1,?2)",
            rusqlite::params![id, body.to_string()],
        )
        .unwrap();
    }
    let seed = meal_entries(&[food_meal("Rice", 250., Nutrients::new(130., 0., 0., 0.))]);
    let (mut app, _) = start_in(Some(dir.path()), seed, None);
    app.wait_for("id:today-trackers")?;
    app.wait_for("text:Rice")?;
    tab::press(
        &mut app,
        "pane-today",
        "id:extension-action-nutrition-details",
    )?;
    app.wait_for("id:today-macros")?;
    tab::press(
        &mut app,
        "pane-today",
        "id:extension-action-tracker-options",
    )?;
    app.press_ready("id:extension-action-sort-trackers")?;
    let pin = "label:Pin · 理发";
    let unpin = "label:Unpin · 理发";
    app.wait_for(pin)?;
    app.scroll("id:tracker-drag-haircut", nsh_core::geometry::Points(355.))?;
    app.wait(Duration::from_millis(450))?;
    // Identical text after a refresh is not sufficient: keep the actual
    // views, including the focused button and the scroll offset.
    let snapshot = |app: &Headless, button: &str| {
        let screen = app.screen();
        [
            "id:today-intake",
            "id:today-macros",
            "id:extension-action-latest-record",
            "id:today-trackers",
            "id:extension-action-sort-trackers",
            "id:tracker-drag-coffee",
            "id:tracker-drag-haircut",
            "label:Unpin · 咖啡",
            button,
        ]
        .map(|selector| {
            (
                screen.id(selector).unwrap(),
                screen.layout(selector).unwrap().unwrap().bounds,
            )
        })
    };
    let before = snapshot(&app, pin);
    for (from, to) in [(pin, unpin), (unpin, pin)] {
        app.press(from)?;
        app.wait_for(to)?;
        assert_eq!(snapshot(&app, to), before);
        app.wait(Duration::from_millis(450))?;
        assert_eq!(snapshot(&app, to), before);
    }
    tab::press(&mut app, "pane-today", "id:extension-action-sort-trackers")?;
    tab::press(&mut app, "pane-today", "label:咖啡 +1 杯")?;
    app.wait_for("id:extension-action-previous-record")?;
    assert_eq!(app.screen().id("id:today-intake")?, before[0].0);
    assert_eq!(app.screen().id("id:today-macros")?, before[1].0);
    assert_eq!(
        app.screen().id("id:extension-action-previous-record")?,
        before[2].0
    );
    assert_eq!(app.screen().id("id:today-trackers")?, before[3].0);
    Ok(())
}

#[test]
fn today_drag_and_pin_persist_without_logging_and_hidden_trackers_log_in_place()
-> Result<(), String> {
    use nsh_core::geometry::{Points, point};
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    for (suffix, name) in [('a', "Water"), ('b', "Reading")] {
        let id = format!("owner-{}", suffix.to_string().repeat(24));
        let body = json!({"custom":true,"archived":false,"kind":{
            "id":id,"name":name,"value":{"type":"occurrence"},"pinned":false
        }});
        db.execute(
            "INSERT INTO ext_event_kinds VALUES('events',?1,?2)",
            rusqlite::params![id, body.to_string()],
        )
        .unwrap();
    }
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let more = "id:extension-action-expand-trackers";
    let sort = "id:extension-action-sort-trackers";
    // The trackers mount independently. Wait for the summary above them
    // before measuring where a real tap will land relative to the dock.
    app.wait_for("text:Start with your first record")?;
    app.wait_for(more)?;
    app.wait_for("id:tracker-open-haircut")?;
    app.wait_for("label:Water")?;
    assert!(!app.shows("label:Reading"));

    // Before manual sorting, a new entry must not displace a visible shortcut.
    tab::press(&mut app, "pane-today", more)?;
    tab::press(&mut app, "pane-today", "label:Reading")?;
    app.wait_for("text:Logged · Reading")?;
    tab::press(&mut app, "pane-today", more)?;
    app.wait_for_gone("label:Reading", GONE)?;
    app.wait_for("label:Water")?;
    app.press_ready("Undo")?;
    app.wait_for("text:Undone")?;

    tab::press(
        &mut app,
        "pane-today",
        "id:extension-action-tracker-options",
    )?;
    app.press_ready(sort)?;
    let handle = "id:tracker-drag-coffee";
    app.wait_for(handle)?;
    let coffee = app.screen().id(handle)?;
    app.drag(handle, point(Points(0.), Points(53.)), Default::default())?;
    app.wait_until("saved order", GONE, |_| {
        db.query_row(
            "SELECT body FROM ext_storage WHERE ext='events'",
            [],
            |row| row.get::<_, String>(0),
        )
        .is_ok_and(|body| {
            serde_json::from_str::<Value>(&body).unwrap()["trackerOrder"][0] == "headache"
        })
    })?;
    app.wait_until("coffee moved down", GONE, |screen| {
        let y = |id| screen.layout(id).unwrap().unwrap().bounds.origin.y.0;
        y(handle) > y("id:tracker-drag-headache")
    })?;
    assert_eq!(app.screen().id(handle)?, coffee);
    for name in ["理发", "Water"] {
        tab::press(&mut app, "pane-today", &format!("label:Pin · {name}"))?;
        app.wait_for(&format!("label:Unpin · {name}"))?;
    }
    tab::press(&mut app, "pane-today", sort)?;
    app.wait_for("label:Water")?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM ext_events", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:Start with your first record")?;
    app.wait_for("label:Water")?;
    let y = |id: &str| app.screen().layout(id).unwrap().unwrap().bounds.origin.y.0;
    assert!(y("id:tracker-open-headache") < y("id:tracker-open-coffee"));
    app.wait_for("text:Show 1 more")?;
    tab::press(&mut app, "pane-today", more)?;
    tab::press(&mut app, "pane-today", "label:Reading")?;
    app.wait_for("text:Logged · Reading")?;
    app.wait_for("text:Show less")?;
    app.wait_for("label:Reading")?;
    app.press_ready("Undo")?;
    app.wait_for("text:Undone")?;
    tab::press(&mut app, "pane-today", more)?;
    app.wait_for_gone("label:Reading", GONE)?;
    tab::press(&mut app, "pane-today", "id:tracker-open-coffee")?;
    app.wait_for("id:extension-action-log")?;
    Ok(())
}

#[test]
fn tracker_library_opens_from_extension_settings() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.open_extension_manager()?;
    app.press_ready("text:日常追踪")?;
    app.press_ready("text:Open extension page")?;
    app.wait_for("id:extension-action-add-tracker")?;
    Ok(())
}

#[test]
fn custom_event_kind_persists_and_archive_preserves_its_history() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("label:咖啡 +1 杯")?;
    manage_kinds(&mut app)?;
    action(&mut app, "add-tracker")?;
    action(&mut app, "custom")?;
    app.wait_for("label:Tracker name")?;
    app.press_ready("text:Quantity")?;
    app.type_ready("label:Tracker name", "Water")?;
    app.type_ready("label:Quantity unit", "ml")?;
    app.clear_ready("label:Amount per tap")?;
    app.type_ready("label:Amount per tap", "250")?;
    app.press_ready("text:Save tracker")?;
    app.wait_for("text:+250 ml")?;
    app.press_ready("label:Back")?;
    ready(&mut app, "label:Water +250 ml")?;
    app.wait_for("text:Logged · Water +250 ml")?;
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("label:Water +250 ml")?;
    manage_kinds(&mut app)?;
    app.press_ready("text:Water")?;
    action(&mut app, "configure")?;
    app.wait_for("text:Edit tracker")?;
    app.clear_ready("label:Tracker name")?;
    app.type_ready("label:Tracker name", "Water intake")?;
    app.press_ready("text:Archive tracker")?;
    app.press_ready("text:Save tracker")?;
    app.wait_for("text:Archived. Restore to resume logging.")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    assert!(!app.shows("label:Water intake +250 ml"));
    event_records(&mut app)?;
    app.wait_for("text:Water")?;
    app.wait_for("text:250 ml")?;
    app.press_ready("label:Review")?;
    common::review::choose(&mut app, "This week")?;
    review::press(&mut app, "id:extension-action-open-events")?;
    app.wait_for("label:Water intake · 日常追踪")?;
    app.press_ready("label:Water intake · 日常追踪")?;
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
    action(&mut app, "show-archive")?;
    app.press_ready("text:Water intake")?;
    action(&mut app, "configure")?;
    app.press_ready("text:Archive tracker")?;
    app.press_ready("text:Pin to Today")?;
    app.press_ready("text:Save tracker")?;
    app.wait_for("id:extension-action-log")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:Water intake +250 ml")?;
    Ok(())
}

#[test]
fn built_in_review_uses_measured_days_without_the_event_packages_health_grant() -> Result<(), String>
{
    use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("label:咖啡 +1 杯")?;
    drop(app);
    let today = today();
    let offset = (today.0.weekday().to_monday_zero_offset() + 1) % 7;
    let first = today.plus_days(-7 - offset as i32);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    for (i, hours) in [6, 7, 8, 9].into_iter().enumerate() {
        let day = first.plus_days(i as i32).to_string();
        db.execute(
            "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,0)",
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
                extension_name: "日常追踪".into(),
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
        app.wait_for("text:/.*头疼 2 times.*/")?;
        review::press(app, "id:extension-action-open-events")?;
        ready(app, "label:/^(Selected · )?头疼 · 日常追踪$/")?;
        app.wait_for("label:Selected · 头疼 · 日常追踪")?;
        action(app, "open-event-association")?;
        app.wait_for("id:event-association")?;
        app.wait_for("text:6h 30m")?;
        app.wait_for("text:8h 30m")?;
        app.wait_for("text:/.*observed association, not evidence that the event changes sleep.*/")?;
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
    // A stale flag cannot disable the built-in Review page.
    verify(&mut app)?;
    Ok(())
}

#[test]
fn tracker_template_manual_amount_and_journal_correction() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    tab::press(
        &mut app,
        "pane-today",
        "id:extension-action-tracker-options",
    )?;
    app.press_ready("id:extension-action-new-tracker")?;
    action(&mut app, "template-reading")?;
    app.wait_for("label:Tracker name")?;
    assert!(!app.shows("task-actions >> text:Cancel"));
    app.type_ready("label:Tracker name", " test")?;
    app.on_dialog(|dialog| {
        assert_eq!(dialog.title.as_deref(), Some("Discard unsaved changes?"));
        nsh_testing::DialogAnswer::Press("Keep editing".into())
    });
    app.press_ready("task-header >> label:Close")?;
    app.wait_for("text:Reading test")?;
    app.clear_ready("label:Tracker name")?;
    app.type_ready("label:Tracker name", "Reading")?;
    app.press_ready("text:Save tracker")?;
    app.wait_for("text:Reading")?;
    app.press_ready("text:Reading")?;
    action(&mut app, "log")?;
    app.clear_ready("label:Value")?;
    app.type_ready("label:Value", "23")?;
    app.press_ready("task-sheet >> label:Date")?;
    app.wait_for("task-header >> label:Back")?;
    assert_eq!(app.screen().count("task-sheet")?, 1);
    app.press_ready("task-body-scroll >> text:Yesterday")?;
    app.press_ready("task-header >> label:Back")?;
    app.wait_for_gone("task-actions >> text:/^Choose /", GONE)?;
    assert_eq!(app.screen().input_text("label:Value")?, Some("23"));
    app.press_ready("task-sheet >> label:Date")?;
    assert!(
        app.screen()
            .accessibility(Some(&format!("id:date-{}", today())))?
            .is_some_and(|node| node.selected)
    );
    app.press_ready("task-body-scroll >> text:Yesterday")?;
    app.press_ready("task-actions >> text:/^Choose /")?;
    app.press_ready("text:Save record")?;
    app.wait_for("text:23 min")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:today-trackers")?;
    event_records(&mut app)?;
    app.wait_for("text:Reading")?;
    app.press_ready("text:Reading")?;
    app.press_ready("id:record-edit")?;
    app.clear_ready("label:Value")?;
    app.type_ready("label:Value", "27")?;
    app.press_ready("text:Save changes")?;
    app.wait_for("text:27 min")?;
    app.press_records_utility("manage-tracking")?;
    app.wait_for("text:Yesterday")?;
    app.press_ready("text:Reading")?;
    app.wait_for("text:27 min")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let (n, body): (i64, String) = db
        .query_row(
            "SELECT count(*), body FROM ext_events WHERE ext='events'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(n, 1);
    let row: navi_extensions::StoredEvent = serde_json::from_str(&body).unwrap();
    assert_eq!(row.value, navi_extensions::EventValue::Duration(27));
    assert_eq!(row.day, today().plus_days(-1).to_string());
    Ok(())
}

#[test]
fn pinning_a_tracker_keeps_expanded_review_metrics_mounted() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), pasta_today(), None);
    app.press_ready("label:Review")?;
    review::choose(&mut app, "This week")?;
    review::press(&mut app, "id:extension-action-toggle-unrecorded")?;
    app.wait_for("id:review-metric-weight")?;
    let mounted = |app: &Headless| {
        [
            "id:review-metric-weight",
            "id:review-metric-spending",
            "id:extension-action-toggle-unrecorded",
            "id:extension-action-open-notes",
        ]
        .map(|id| app.screen().id(id).unwrap())
    };
    let before = mounted(&app);
    app.press_ready("label:Today")?;
    tab::press(
        &mut app,
        "pane-today",
        "id:extension-action-tracker-options",
    )?;
    app.press_ready("id:extension-action-sort-trackers")?;
    tab::press(&mut app, "pane-today", "label:Pin · 理发")?;
    app.wait_for("label:Unpin · 理发")?;
    app.press_ready("label:Review")?;
    app.wait_for("id:extension-action-open-events")?;
    app.wait(Duration::from_millis(500))?;
    assert_eq!(mounted(&app), before);
    Ok(())
}
