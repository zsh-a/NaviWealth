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
fn caffeine_settings_change_exact_estimates_and_pair_revocation_removes_controls()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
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
    assert!(
        !app.shows("text:估算设置"),
        "review does not execute native code"
    );
    assert!(
        !app.shows("label:Increase 每日个人上限"),
        "package review does not mount controls"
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
    app.wait_for("text:/This extension setting has changed/")?;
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
    let audit: i64 = db
        .query_row(
            "SELECT count(*) FROM ext_audit WHERE ext='caffeine' AND event='control-changed'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(audit, 4);
    // A failed audit must roll back the exact preference in the same transaction.
    db.execute_batch("CREATE TRIGGER reject_control_audit BEFORE INSERT ON ext_audit WHEN NEW.ext='caffeine' AND NEW.event='control-changed' BEGIN SELECT RAISE(ABORT,'disk failure'); END;").unwrap();
    app.press_ready("label:Decrease 每日个人上限")?;
    app.wait_for("text:/disk failure/")?;
    assert_eq!(private(&db, "caffeine")["limitMg"], 300);
    db.execute_batch("DROP TRIGGER reject_control_audit")
        .unwrap();
    app.press_ready("label:Decrease 每日个人上限")?;
    app.wait_for("id:extension-control-limitMg >> text:275 mg")?;
    assert_eq!(private(&db, "caffeine")["limitMg"], 275);
    app.press_ready("label:Increase 每日个人上限")?;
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
