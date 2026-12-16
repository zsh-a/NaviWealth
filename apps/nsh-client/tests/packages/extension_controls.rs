//! Native extension settings write only the accepted owner's private key,
//! and shared event summaries remain scoped to the current day/pair grant.
use crate::common;
use common::*;
use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};

const PROBE: &[u8] = include_bytes!("../fixtures/extensions/shared-event-probe.json");
fn pick(app: &mut Headless, bytes: &[u8]) {
    pick_extension_source(app, "extension.nshpkg", bytes);
}
fn extensions(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()?;
    Ok(())
}
fn private(db: &rusqlite::Connection, id: &str) -> Value {
    use rusqlite::OptionalExtension;
    db.query_row("SELECT body FROM ext_storage WHERE ext=?1", [id], |r| {
        r.get::<_, String>(0)
    })
    .optional()
    .unwrap()
    .map_or_else(|| json!({}), |body| serde_json::from_str(&body).unwrap())
}
fn event_count(db: &rusqlite::Connection) -> i64 {
    db.query_row("SELECT count(*) FROM ext_events", [], |r| r.get(0))
        .unwrap()
}

#[test]
fn shared_settings_change_exact_values_and_pair_revocation_removes_controls() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let db = prepared_db(dir.path());
    let earlier = StoredEvent {
        id: "00000000000000000000000000000001".into(),
        extension_id: "events".into(),
        extension_name: "日常追踪".into(),
        kind: RecordKind {
            id: "coffee".into(),
            name: "咖啡".into(),
            value: ValueSpec::Quantity {
                unit: "杯".into(),
                step: 1,
            },
            pinned: true,
        },
        day: today().plus_days(-1).to_string(),
        at_ms: jiff::Timestamp::now().as_millisecond() - 86_400_000,
        value: EventValue::Quantity(8),
    };
    db.execute(
        "INSERT INTO ext_events VALUES(?1,'events',?2)",
        rusqlite::params![earlier.id, serde_json::to_string(&earlier).unwrap()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO ext_storage VALUES('events',?1)",
        [json!({"private":"unchanged"}).to_string()],
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("label:咖啡 +1 杯")?;
    app.press_ready("label:咖啡 +1 杯")?;
    app.wait_for("text:Logged · 咖啡 +1 杯")?;
    app.press_ready("label:咖啡 +1 杯")?;
    assert_eq!(event_count(&db), 3);
    pick(&mut app, PROBE);
    extensions(&mut app)?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    assert!(
        !app.shows("text:Fixture settings"),
        "review does not execute native code"
    );
    assert!(
        !app.shows("label:Increase Fixture limit"),
        "package review does not mount controls"
    );
    assert_eq!(private(&db, "shared-event-probe"), json!({}));
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-shared-event-probe")?;
    app.press_ready("text:Shared event probe")?;
    app.wait_for("text:Waiting for dependency")?;
    assert!(!app.shows("label:Increase Fixture limit"));
    assert_eq!(private(&db, "shared-event-probe"), json!({}));
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read from 日常追踪")?;
    app.wait_for("id:extension-control-limit >> text:250 points")?;
    app.wait_for("id:extension-control-weight >> text:95 points")?;
    app.press_ready("label:Increase Fixture limit")?;
    app.wait_for("id:extension-control-limit >> text:275 points")?;
    assert_eq!(private(&db, "shared-event-probe")["limit"], 275);
    app.press_ready("label:Increase Fixture weight")?;
    app.wait_for("id:extension-control-weight >> text:100 points")?;
    assert_eq!(
        private(&db, "shared-event-probe"),
        json!({"limit":275,"weight":100})
    );
    assert_eq!(private(&db, "events"), json!({"private":"unchanged"}));
    app.open_extension_section("Package & versions")?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:200 points")?;
    app.wait_for("text:200 / 275")?;
    app.press_ready("label:Decrease Fixture limit")?;
    app.wait_for("text:200 / 250")?;
    app.press_ready("label:Increase Fixture weight")?;
    app.wait_for("text:210 points")?;
    assert_eq!(
        private(&db, "shared-event-probe"),
        json!({"limit":250,"weight":105})
    );
    assert_eq!(event_count(&db), 3);

    // A same-key change outside this previously accepted result cannot be
    // overwritten by its old control, even though the route is still open.
    db.execute(
        "UPDATE ext_storage SET body=?1 WHERE ext='shared-event-probe'",
        [json!({"limit":300,"weight":105}).to_string()],
    )
    .unwrap();
    app.press_ready("label:Increase Fixture limit")?;
    app.wait_for("text:/This extension setting has changed/")?;
    assert_eq!(private(&db, "shared-event-probe")["limit"], 300);
    app.press_ready("label:Back")?;
    app.wait_for("id:extension-control-limit >> text:300 points")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read from 日常追踪")?;
    app.wait_for_gone("id:extension-control-limit", GONE)?;
    assert!(app.press("label:Increase Fixture limit").is_err());
    assert_eq!(private(&db, "shared-event-probe")["limit"], 300);
    app.wait_for("text:Waiting for dependency")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read from 日常追踪")?;
    app.wait_for("id:extension-control-limit >> text:300 points")?;
    let audit: i64 = db
        .query_row(
            "SELECT count(*) FROM ext_audit WHERE ext='shared-event-probe' AND event='control-changed'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(audit, 4);
    // A failed audit must roll back the exact preference in the same transaction.
    db.execute_batch("CREATE TRIGGER reject_control_audit BEFORE INSERT ON ext_audit WHEN NEW.ext='shared-event-probe' AND NEW.event='control-changed' BEGIN SELECT RAISE(ABORT,'disk failure'); END;").unwrap();
    app.press_ready("label:Decrease Fixture limit")?;
    app.wait_for("text:/disk failure/")?;
    assert_eq!(private(&db, "shared-event-probe")["limit"], 300);
    db.execute_batch("DROP TRIGGER reject_control_audit")
        .unwrap();
    app.press_ready("label:Decrease Fixture limit")?;
    app.wait_for("id:extension-control-limit >> text:275 points")?;
    assert_eq!(private(&db, "shared-event-probe")["limit"], 275);
    app.press_ready("label:Increase Fixture limit")?;
    app.wait_for("id:extension-control-limit >> text:300 points")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.wait_for("text:210 points")?;
    app.wait_for("text:210 / 300")?;
    app.press_ready("label:咖啡 +1 杯")?;
    app.wait_for("text:315 points")?;
    app.wait_for("text:315 / 300")?;
    app.wait_for("text:Fixture limit exceeded")?;
    assert_eq!(event_count(&db), 4);
    assert_eq!(private(&db, "events"), json!({"private":"unchanged"}));
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:315 points")?;
    app.wait_for("text:315 / 300")?;
    Ok(())
}
