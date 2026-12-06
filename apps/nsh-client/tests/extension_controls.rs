//! Native extension settings write only the accepted owner's private key,
//! and shared coffee estimates remain scoped to the current day/pair grant.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};

const CAFFEINE: &[u8] = include_bytes!("../../../crates/navi-extensions/examples/caffeine.nwx");
fn pick(app: &mut Headless, bytes: &[u8]) {
    let bytes = bytes.to_vec();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "extension.nwx",
            "application/json",
            ImageData::new(bytes.clone()),
        )]
    });
}
fn extensions(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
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
fn caffeine_settings_change_exact_estimates_and_pair_revocation_removes_controls()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let earlier = StoredEvent {
        id: "00000000000000000000000000000001".into(),
        extension_id: "events".into(),
        extension_name: "通用事件".into(),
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
    app.wait_for("text:咖啡 +1 杯")?;
    app.press_ready("text:咖啡 +1 杯")?;
    app.wait_for("text:Logged · 咖啡 +1 杯")?;
    app.press_ready("text:咖啡 +1 杯")?;
    assert_eq!(event_count(&db), 3);
    pick(&mut app, CAFFEINE);
    extensions(&mut app)?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.wait_for("text:估算设置")?;
    assert!(
        !app.shows("label:Increase 每日个人上限"),
        "sample controls are read-only"
    );
    assert_eq!(private(&db, "caffeine"), json!({}));
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-caffeine")?;
    app.press_ready("text:咖啡因估算")?;
    app.wait_for("text:Waiting for dependency")?;
    assert!(!app.shows("label:Increase 每日个人上限"));
    assert_eq!(private(&db, "caffeine"), json!({}));
    app.press_ready("text:Read from 通用事件")?;
    app.wait_for("id:extension-control-limitMg >> text:250 mg")?;
    app.wait_for("id:extension-control-mgPerCup >> text:95 mg")?;
    app.press_ready("label:Increase 每日个人上限")?;
    app.wait_for("id:extension-control-limitMg >> text:275 mg")?;
    assert_eq!(private(&db, "caffeine")["limitMg"], 275);
    app.press_ready("label:Increase 每杯咖啡因")?;
    app.wait_for("id:extension-control-mgPerCup >> text:100 mg")?;
    assert_eq!(
        private(&db, "caffeine"),
        json!({"limitMg":275,"mgPerCup":100})
    );
    assert_eq!(private(&db, "events"), json!({"private":"unchanged"}));
    app.press_ready("Open extension page")?;
    app.wait_for("text:200 mg")?;
    app.wait_for("text:200 / 275")?;
    app.press_ready("label:Decrease 每日个人上限")?;
    app.wait_for("text:200 / 250")?;
    app.press_ready("label:Increase 每杯咖啡因")?;
    app.wait_for("text:210 mg")?;
    assert_eq!(
        private(&db, "caffeine"),
        json!({"limitMg":250,"mgPerCup":105})
    );
    assert_eq!(event_count(&db), 3);

    // A same-key change outside this previously accepted result cannot be
    // overwritten by its old control, even though the route is still open.
    db.execute(
        "UPDATE ext_storage SET body=?1 WHERE ext='caffeine'",
        [json!({"limitMg":300,"mgPerCup":105}).to_string()],
    )
    .unwrap();
    app.press_ready("label:Increase 每日个人上限")?;
    app.wait_for("text:/^This extension setting has changed/")?;
    assert_eq!(private(&db, "caffeine")["limitMg"], 300);
    app.press_ready("label:Back")?;
    app.wait_for("id:extension-control-limitMg >> text:300 mg")?;
    app.press_ready("text:Read from 通用事件")?;
    app.wait_for_gone("id:extension-control-limitMg", GONE)?;
    assert!(app.press("label:Increase 每日个人上限").is_err());
    assert_eq!(private(&db, "caffeine")["limitMg"], 300);
    app.wait_for("text:Waiting for dependency")?;
    app.press_ready("text:Read from 通用事件")?;
    app.wait_for("id:extension-control-limitMg >> text:300 mg")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.wait_for("text:210 mg")?;
    app.wait_for("text:210 / 300")?;
    app.press_ready("text:咖啡 +1 杯")?;
    app.wait_for("text:315 mg")?;
    app.wait_for("text:315 / 300")?;
    app.wait_for("text:已超过你设定的个人上限。")?;
    assert_eq!(event_count(&db), 4);
    assert_eq!(private(&db, "events"), json!({"private":"unchanged"}));
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:315 mg")?;
    app.wait_for("text:315 / 300")?;
    Ok(())
}

#[test]
fn every_control_type_has_native_bounded_owner_actions_and_read_only_sample() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let nodes = vec![
        json!({"type":"control","control":{"key":"count","label":"Count","value":2,"spec":{"type":"stepper","min":0,"max":4,"step":1}}}),
        json!({"type":"control","control":{"key":"mode","label":"Mode","value":"small","spec":{"type":"chips","options":[{"value":"small","label":"Small"},{"value":"large","label":"Large"}]}}}),
        json!({"type":"control","control":{"key":"enabled","label":"Enabled option","value":false,"spec":{"type":"toggle"}}}),
        json!({"type":"control","control":{"key":"day","label":"Target date","value":"2026-12-05","spec":{"type":"date","min":"2026-12-01","max":"2026-12-31"}}}),
        json!({"type":"control","control":{"key":"alias","label":"Alias","value":"Seed","spec":{"type":"text","max_chars":8}}}),
    ];
    let node = json!({"type":"card","title":"Control values","children":nodes});
    let script = format!(
        "function handle({{api}}) {{ const view={node}; for(const child of view.children) {{ const saved=api.storage.get(child.control.key); if(saved!==null) child.control.value=saved; }} return {{views:[{{slot:'settings',view}}]}}; }}"
    );
    let package = json!({"format":1,"manifest":{"id":"control-values","name":"Control values","version":"1.0.0","api":"2","slots":["settings"]},"script":script,"contracts":[{"id":"view-1","type":"view","case":{"slot":"settings","inputs":{"today":"2026-12-05","scope":{"type":"settings"},"storage":{}},"expected":{"views":[{"slot":"settings","view":node}]}}}]});
    pick(&mut app, package.to_string().as_bytes());
    extensions(&mut app)?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.wait_for("id:extension-control-count")?;
    assert!(!app.shows("label:Increase Count"));
    assert!(!app.shows("label:Alias"));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(private(&db, "control-values"), json!({}));
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-control-values")?;
    app.press_ready("text:Control values")?;
    app.wait_for("label:Increase Count")?;
    app.press_ready("label:Increase Count")?;
    app.wait_for("id:extension-control-count >> text:3")?;
    app.press_ready("label:Increase Count")?;
    app.wait_for("id:extension-control-count >> text:4")?;
    assert!(!app.screen().enabled("label:Increase Count")?);
    app.press_ready("label:Mode: Large")?;
    app.wait_for("label:Mode: Large")?;
    assert_eq!(private(&db, "control-values")["mode"], "large");
    app.press_ready("text:Enabled option")?;
    app.wait_for("text:Enabled option")?;
    assert_eq!(private(&db, "control-values")["enabled"], true);
    app.press_ready("label:Target date")?;
    app.press_ready("label:2026-12-06")?;
    app.wait_for("id:extension-control-day >> text:2026-12-06")?;
    app.clear_ready("label:Alias")?;
    app.type_ready("label:Alias", "123456789")?;
    assert!(!app.screen().enabled("Save Alias")?);
    assert_eq!(private(&db, "control-values").get("alias"), None);
    app.clear_ready("label:Alias")?;
    app.type_ready("label:Alias", "Owner")?;
    app.press_ready("Save Alias")?;
    app.wait_for("label:Alias")?;
    assert_eq!(
        private(&db, "control-values"),
        json!({"count":4,"mode":"large","enabled":true,"day":"2026-12-06","alias":"Owner"})
    );
    let audit: i64 = db
        .query_row(
            "SELECT count(*) FROM ext_audit WHERE ext='control-values' AND event='control-changed'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(audit, 6);
    // An audit failure rolls the private setting back in the same transaction.
    db.execute_batch("CREATE TRIGGER reject_control_audit BEFORE INSERT ON ext_audit WHEN NEW.ext='control-values' AND NEW.event='control-changed' BEGIN SELECT RAISE(ABORT,'disk failure'); END;").unwrap();
    app.press_ready("label:Decrease Count")?;
    app.wait_for("text:/^Could not keep this extension setting/")?;
    assert_eq!(private(&db, "control-values")["count"], 4);
    db.execute_batch("DROP TRIGGER reject_control_audit")
        .unwrap();
    app.press_ready("label:Decrease Count")?;
    app.wait_for("id:extension-control-count >> text:3")?;
    assert_eq!(private(&db, "control-values")["count"], 3);
    Ok(())
}
