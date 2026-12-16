//! Garmin through the Personal API: connecting a key and its days.

use crate::common;

use common::*;

const CREDENTIAL: &str = "integration.credential.garmin-health.v1";
const STATE: &str = "integration.state.garmin-health.v1";

fn prefs(secret: &str, state: Value) -> Vec<(String, String)> {
    let metadata = json!({
        "state": state,
        "coverage": state.get("covered").cloned().unwrap_or_else(||json!([])),
        "last_success_ms": state.get("last_sync_ms"),
    });
    vec![
        (
            CREDENTIAL.into(),
            json!({"secret":secret,"origins":[GARMIN_COM,GARMIN_CN]}).to_string(),
        ),
        (STATE.into(), metadata.to_string()),
    ]
}

fn stored_secret(storage: &MemoryStorage) -> Option<String> {
    serde_json::from_str::<Value>(storage.entries().get(CREDENTIAL)?)
        .ok()?
        .get("secret")?
        .as_str()
        .map(str::to_owned)
}

#[test]
fn absent_or_disabled_garmin_provider_keeps_history_and_never_syncs() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let day = today().to_string();
    db.execute(
        "INSERT INTO wearable_days VALUES('garmin-health',?1,?2,0)",
        rusqlite::params![day, json!({"day":day,"steps":4321}).to_string()],
    )
    .unwrap();
    drop(db);
    let prefs = prefs(
        "GCDC-fixture-key",
        json!({"region":"china","last_sync_ms":0}),
    );
    for installed in [false, true] {
        if installed {
            install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
            let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
            db.execute(
                "UPDATE ext_state SET enabled=0 WHERE ext='garmin-health'",
                [],
            )
            .unwrap();
        }
        let network = Arc::new(StubNetwork::new([] as [(String, StubResponse); 0]));
        let (mut app, storage) = start_in(Some(dir.path()), prefs.clone(), Some(network.clone()));
        app.press_ready("label:Settings")?;
        app.wait_for("text:Personal Agent")?;
        assert!(!app.shows("label:Garmin 健康"));
        assert!(!app.shows("label:/^Garmin, /"));
        assert!(!app.shows("text:Data flow"));
        app.press_ready("label:Back")?;
        app.press_ready("label:Records")?;
        app.wait_for("text:4,321 steps")?;
        assert!(network.requests().is_empty());
        assert_eq!(stored_secret(&storage).as_deref(), Some("GCDC-fixture-key"));
    }
    Ok(())
}

#[test]
fn write_grant_revocation_pauses_transport_but_allows_disconnect() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "UPDATE ext_grants SET granted=0 WHERE ext='garmin-health' AND permission='write-health-observations'",
        [],
    ).unwrap();
    let network = Arc::new(StubNetwork::new([] as [(String, StubResponse); 0]));
    let (mut app, storage) = start_in(
        Some(dir.path()),
        prefs(
            "GCDC-fixture-key",
            json!({"region":"china","last_sync_ms":0}),
        ),
        Some(network.clone()),
    );
    app.press_ready("label:Settings")?;
    app.press_ready("label:Garmin 健康")?;
    app.wait_for("id:extension-action-garmin-settings")?;
    app.wait_for("text:Connection saved · sync not allowed")?;
    assert!(!app.shows("id:extension-action-garmin-sync"));
    assert!(!app.shows("id:extension-action-garmin-backfill"));
    app.press_ready("id:extension-action-garmin-settings")?;
    app.press_ready("Disconnect")?;
    app.wait_for("text:Connect")?;
    assert!(!storage.entries().contains_key(CREDENTIAL));
    assert!(
        network.requests().is_empty(),
        "withdrawing observation writes must pause polling"
    );
    app.press_ready("label:Back")?;
    app.press_ready("text:Allow health sync")?;
    let grants: i64 = db
        .query_row(
            "SELECT count(*) FROM ext_grants WHERE ext='garmin-health' AND granted=1
            AND permission IN ('run-integration','write-health-observations')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(grants, 2);
    assert!(network.requests().is_empty());
    Ok(())
}

#[test]
fn revoking_management_discards_inflight_sync_and_disabling_hides_settings() -> Result<(), String> {
    use nsh_testing::StubRoute;
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let day = today().to_string();
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT INTO wearable_days VALUES('garmin-health',?1,?2,0)",
        rusqlite::params![day, json!({"day":day,"steps":4321}).to_string()],
    )
    .unwrap();
    let (send, held) = std::sync::mpsc::channel();
    let network = Arc::new(StubNetwork::new([
        (
            format!("POST {GARMIN_CN}/personalapitoken-service/*"),
            StubRoute::Response(raw(200, "aaa.bbb.ccc")),
        ),
        (
            format!("GET {GARMIN_CN}/usersummary-service/v2/dailysummaries*"),
            StubRoute::Handler(Arc::new(move |_, reply| {
                send.send(reply).unwrap();
            })),
        ),
    ]));
    let prefs = prefs(
        "GCDC-fixture-key",
        json!({"region":"china","last_sync_ms":0}),
    );
    let (mut app, _) = start_in(Some(dir.path()), prefs, Some(network.clone()));
    let reply = held
        .recv_timeout(Duration::from_secs(3))
        .map_err(|_| "Garmin request not observed")?;
    app.press_ready("label:Settings")?;
    app.press_ready("label:Garmin 健康")?;
    app.wait_for("id:extension-action-garmin-settings")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Health sync")?;
    app.wait_for_gone("id:extension-action-garmin-settings", GONE)?;
    app.wait_for("text:Allow health sync")?;
    reply.send(raw(
        200,
        &json!({"data":[{"calendarDate":day,"movement":{"steps":{"value":8888}}}]}).to_string(),
    ));
    app.press_ready("text:Disable")?;
    app.wait_for("text:Enable")?;
    app.press_ready("label:Back")?;
    app.wait_for_gone("label:Garmin 健康", GONE)?;
    app.press_ready("text:Extensions")?;
    app.press_ready("text:Garmin 健康")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Uninstall and keep data".into()));
    app.open_extension_section("Package & versions")?;
    app.press_ready("Uninstall extension")?;
    app.wait_for_gone("text:Garmin 健康", GONE)?;
    app.press_ready("label:Back")?;
    app.wait_for_gone("label:Garmin 健康", GONE)?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Records")?;
    app.wait_for("text:4,321 steps")?;
    assert_eq!(
        network
            .requests()
            .iter()
            .filter(|r| r.method == "GET")
            .count(),
        1,
        "revocation must stop subsequent feeds"
    );
    assert_eq!(
        db.query_row(
            "SELECT json_extract(body,'$.steps') FROM wearable_days WHERE source='garmin-health' AND day=?1",
            [day],
            |r| r.get::<_, u32>(0)
        )
        .unwrap(),
        4321
    );
    Ok(())
}

#[test]
fn disconnect_during_a_root_pull_does_not_restore_the_key_or_import_late_rows() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let stub = garmin_cn_with_delay(Duration::from_millis(250));
    let (mut app, storage) = start_in(Some(dir.path()), vec![], Some(stub.clone()));
    open_garmin_credentials(&mut app)?;
    app.type_ready("text:粘贴 Garmin 密钥", "GCDC-test-key")?;
    app.press_ready("Connect")?;
    app.wait_for("text:Disconnect")?;
    // Let the root pull start, then revoke the connection before it returns.
    for _ in 0..50 {
        if stub.requests().iter().any(|r| r.method == "GET") {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(stub.requests().iter().any(|r| r.method == "GET"));
    app.press_ready("Disconnect")?;
    app.wait_for("text:Connect")?;
    std::thread::sleep(Duration::from_secs(1));
    assert!(!storage.entries().contains_key(CREDENTIAL));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let count: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM wearable_days WHERE source='garmin-health'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
    Ok(())
}

#[test]
fn garmin_sync_settings_do_not_require_reading_saved_history() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:Garmin 健康")?;
    app.wait_for("id:extension-action-garmin-settings-day")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read recent health series")?;
    app.wait_for("text:Allow health history")?;
    app.wait_for_gone("id:extension-action-garmin-settings-day", GONE)?;
    app.press_ready("id:extension-action-garmin-settings")?;
    app.wait_for("text:粘贴 Garmin 密钥")?;
    Ok(())
}

#[test]
fn a_garmin_key_connects_in_its_region_and_brings_todays_numbers() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let stub = garmin_cn();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), Some(stub.clone()));
    open_garmin_credentials(&mut app)?;
    app.type_ready("text:粘贴 Garmin 密钥", "GCDC-test-key")?;
    app.press_ready("Connect")?;
    app.wait_for("text:Connected")?;
    assert_eq!(stored_secret(&storage).as_deref(), Some("GCDC-test-key"));
    close_garmin_credentials(&mut app)?;
    app.wait_for("text:7h 32m")?;
    let requests = stub.requests();
    assert!(requests.iter().any(|r| r.method == "POST"));
    assert!(
        requests.iter().all(|r| {
            let expected = if r.method == "POST" {
                "*/*"
            } else {
                "application/json"
            };
            r.headers
                .iter()
                .any(|(name, value)| name.eq_ignore_ascii_case("accept") && value == expected)
        }),
        "token exchange must accept plain text, while data feeds request JSON"
    );
    let data: Vec<_> = requests.into_iter().filter(|r| r.method == "GET").collect();
    assert_eq!(data.len(), 3, "daily, sleep and HRV");
    assert!(data.iter().all(|r| {
        r.url.starts_with(GARMIN_CN)
            && r.headers
                .iter()
                .any(|(n, v)| n.eq_ignore_ascii_case("authorization") && v == "Bearer aaa.bbb.ccc")
    }));

    app.wait_for("id:garmin-metric-body_battery_high >> text:97 pts")?;
    assert!(!app.shows("text:44 bpm"));
    // The rest of the day's Garmin data is one press away.
    app.wait_for("id:extension-action-garmin")?;
    tab::press(&mut app, "pane-today", "id:extension-action-garmin")?;
    app.wait_for("id:native-garmin-day")?;
    app.wait_for("text:44 bpm")?;
    app.wait_for("text:75 ms")?;
    app.wait_for("id:garmin-metric-sleep_score >> text:89 pts")?;
    app.wait_for("id:garmin-metric-steps >> text:13,794 steps")?;

    app.wait_for("id:garmin-metric-burned_kcal >> text:2,314 kcal")?;
    app.wait_for("text:546 kcal")?;
    app.wait_for("text:1,768 kcal")?;
    app.press_ready("label:Back")?;
    review_body(&mut app)?;
    app.wait_for("text:Daily burn")?;
    drop(app);

    // Kept: a restart within 30 minutes shows them without asking Garmin.
    let quiet = Arc::new(StubNetwork::new([] as [(String, StubResponse); 0]));
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        Some(quiet.clone()),
    );
    app.wait_for("text:7h 32m")?;
    app.wait_for("text:2,314 kcal")?;
    assert!(quiet.requests().is_empty());
    Ok(())
}

#[test]
fn an_existing_garmin_connection_backfills_energy_for_the_last_thirty_days() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let yesterday = today().plus_days(-1);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT INTO wearable_days (source,day,body,fetched_at_ms) VALUES ('garmin-health',?1,?2,0)",
        rusqlite::params![
            yesterday.to_string(),
            json!({"day": yesterday.to_string(), "steps": 7600}).to_string()
        ],
    )
    .unwrap();
    drop(db);

    let stub = garmin_cn();
    let (mut app, storage) = start_in(
        Some(dir.path()),
        vec![
            ("secret.garmin-key.v1".into(), "GCDC-test-key".into()),
            (
                "garmin.v1".into(),
                json!({"region": "china", "last_sync_ms": 0}).to_string(),
            ),
        ],
        Some(stub.clone()),
    );
    app.wait_for("text:2,314 kcal")?;
    let start = today().plus_days(-29);
    assert!(stub.requests().iter().any(|request| {
        request.url.contains("/v2/dailysummaries?")
            && request.url.contains(&format!("startDate={start}&"))
    }));
    let metadata: Value = serde_json::from_str(&storage.entries()[STATE]).unwrap();
    assert_eq!(metadata["state"]["energy_history_synced"], true);
    assert_eq!(stored_secret(&storage).as_deref(), Some("GCDC-test-key"));
    assert!(!storage.entries().contains_key("secret.garmin-key.v1"));
    assert!(!storage.entries().contains_key("garmin.v1"));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let older_burn: u32 = db
        .query_row(
            "SELECT json_extract(body, '$.burned_kcal') FROM wearable_days WHERE source='garmin-health' AND day=?1",
            [today().plus_days(-10).to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(older_burn, 2197);
    Ok(())
}

#[test]
fn a_garmin_key_neither_region_knows_is_refused_and_not_kept() -> Result<(), String> {
    let gone = r#"{"message":"does not exist","error":"NotFoundException"}"#;
    let stub = Arc::new(StubNetwork::new([
        (
            format!("POST {GARMIN_COM}/personalapitoken-service/*"),
            raw(404, gone),
        ),
        (
            format!("POST {GARMIN_CN}/personalapitoken-service/*"),
            raw(404, gone),
        ),
    ]));
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), Some(stub));
    open_garmin_credentials(&mut app)?;
    app.type_ready("text:粘贴 Garmin 密钥", "GCDC-old")?;
    app.press_ready("Connect")?;
    app.wait_for("text:The service rejected this key. Verify it or create a new one.")?;
    assert!(!storage.entries().contains_key(CREDENTIAL));
    Ok(())
}

#[test]
fn token_http_failure_exposes_status_without_saving_candidate_key() -> Result<(), String> {
    let stub = Arc::new(StubNetwork::new([(
        format!("POST {GARMIN_COM}/personalapitoken-service/*"),
        raw(406, "private response body"),
    )]));
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), Some(stub.clone()));
    open_garmin_credentials(&mut app)?;
    app.type_ready("text:粘贴 Garmin 密钥", "GCDC-candidate")?;
    app.press_ready("Connect")?;
    app.wait_for("text:The service request failed. (HTTP 406)")?;
    assert!(!app.shows("text:private response body"));
    assert!(!storage.entries().contains_key(CREDENTIAL));
    assert_eq!(stub.requests().len(), 1);
    Ok(())
}

#[test]
fn garmin_backfills_ninety_days_in_chunks_and_keeps_review_history_after_disconnect()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let today = today();
    let old_day = today.plus_days(-55);
    let very_old_day = today.plus_days(-80);
    let not_here = r#"{"message":"does not exist","error":"NotFoundException"}"#;
    let daily = json!({"data": [
        {"calendarDate": today.to_string(), "heartRate": {"restingValue": 45},
         "bodyBattery": {"maxValue": 90}, "movement": {"steps": {"value": 10000}},
         "calories": {"burnedTotal": 2200}},
        {"calendarDate": old_day.to_string(), "heartRate": {"restingValue": 48},
         "movement": {"steps": {"value": 8123}}, "calories": {"burnedTotal": 2050}},
        {"calendarDate": very_old_day.to_string(), "heartRate": {"restingValue": 47},
         "movement": {"steps": {"value": 7456}}, "calories": {"burnedTotal": 1980}}
    ]});
    let sleep = json!([
        {"calendarDate": today.to_string(), "sleepTimeSeconds": 27000,
         "sleepScores": {"overall": {"value": 85}}},
        {"calendarDate": old_day.to_string(), "sleepTimeSeconds": 25200,
         "sleepScores": {"overall": {"value": 80}}}
    ]);
    let hrv = json!({"hrvSummaries": [
        {"calendarDate": today.to_string(), "lastNightAvg": 72, "status": "BALANCED"},
        {"calendarDate": old_day.to_string(), "lastNightAvg": 66, "status": "BALANCED"}
    ]});
    let stub = Arc::new(StubNetwork::new([
        (
            format!("POST {GARMIN_COM}/personalapitoken-service/*"),
            raw(404, not_here),
        ),
        (
            format!("POST {GARMIN_CN}/personalapitoken-service/*"),
            raw(200, "aaa.bbb.ccc"),
        ),
        (
            format!("GET {GARMIN_CN}/usersummary-service/v2/dailysummaries*"),
            raw(200, &daily.to_string()),
        ),
        (
            format!("GET {GARMIN_CN}/sleep-service/*"),
            raw(200, &sleep.to_string()),
        ),
        (
            format!("GET {GARMIN_CN}/hrv-service/*"),
            raw(200, &hrv.to_string()),
        ),
    ]));

    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), Some(stub.clone()));
    open_garmin_credentials(&mut app)?;
    app.type_ready("text:粘贴 Garmin 密钥", "GCDC-test-key")?;
    app.press_ready("Connect")?;
    app.wait_for("text:Connected")?;
    // Wait for the initial 30-day adapter pull, then manage history from the feature.
    app.wait_for("text:Last synced")?;
    assert!(!app.shows("text:Last 90 days"));
    close_garmin_credentials(&mut app)?;
    tab::press(&mut app, "pane-today", "id:extension-action-garmin")?;
    app.wait_for("id:native-garmin-day")?;
    app.press_ready("id:extension-action-garmin-tab-dashboard")?;
    app.wait_for("id:native-garmin-dashboard")?;
    app.wait_for("id:extension-action-garmin-backfill")?;
    let initial_gets = stub
        .requests()
        .into_iter()
        .filter(|r| r.method == "GET")
        .count();
    assert_eq!(initial_gets, 3);

    // Trigger explicit 90-day backfill: pulls the two older 30-day chunks plus the hot window.
    let backfill = "id:extension-action-garmin-backfill";
    if app
        .screen()
        .layout(backfill)?
        .is_some_and(|node| node.clipped)
    {
        app.scroll(
            "id:native-garmin-dashboard",
            nsh_core::geometry::Points(1000.0),
        )?;
    }
    app.press_ready(backfill)?;
    app.press_ready("id:extension-action-garmin-backfill-90")?;
    // Wait until coverage reaches 90 days back (old_day & very_old_day stored in SQLite).
    for _ in 0..80 {
        let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
        let count: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM wearable_days WHERE source='garmin-health' AND day IN (?1, ?2)",
                [old_day.to_string(), very_old_day.to_string()],
                |r| r.get(0),
            )
            .unwrap();
        if count == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    app.wait_for("id:extension-action-garmin-backfill")?;
    let daily_urls: Vec<String> = stub
        .requests()
        .into_iter()
        .filter(|r| r.method == "GET" && r.url.contains("/v2/dailysummaries?"))
        .map(|r| r.url)
        .collect();
    assert!(
        daily_urls.len() >= 3,
        "expected chunked 90-day daily requests, got {daily_urls:?}"
    );
    let metadata: Value = serde_json::from_str(&storage.entries()[STATE]).unwrap();
    assert!(
        metadata["coverage"]
            .as_array()
            .is_some_and(|spans| !spans.is_empty())
    );
    assert!(
        metadata["state"]["covered"]
            .as_array()
            .is_some_and(|spans| !spans.is_empty())
    );

    // Disconnect Garmin; saved historical days must remain visible in Review!
    app.press_ready("id:extension-action-garmin-settings")?;
    app.wait_for("text:Disconnect")?;
    app.press_ready("Disconnect")?;
    app.wait_for("text:Connect")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:native-garmin-dashboard")?;
    app.press_ready("label:Back")?;
    review_body(&mut app)?;
    app.wait_for("text:Recovery and burn")?;
    app.wait_for("text:Daily burn")?;
    Ok(())
}

#[test]
fn garmin_rate_limit_keeps_completed_chunk_and_surfaces_status() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let today = today();
    let older_chunk_end = today.plus_days(-30);
    let not_here = r#"{"message":"does not exist","error":"NotFoundException"}"#;
    let daily = json!({"data": [
        {"calendarDate": today.to_string(), "movement": {"steps": {"value": 11111}},
         "calories": {"burnedTotal": 2300}}
    ]});
    let sleep = json!([]);
    let hrv = json!({"hrvSummaries": []});
    // Return 429 when any request covers the older chunk ending at today - 30.
    let stub = Arc::new(StubNetwork::new([
        (
            format!("POST {GARMIN_COM}/personalapitoken-service/*"),
            raw(404, not_here),
        ),
        (
            format!("POST {GARMIN_CN}/personalapitoken-service/*"),
            raw(200, "aaa.bbb.ccc"),
        ),
        (
            format!(
                "GET {GARMIN_CN}/usersummary-service/v2/dailysummaries*endDate={older_chunk_end}*"
            ),
            raw(429, "Too Many Requests"),
        ),
        (
            format!("GET {GARMIN_CN}/usersummary-service/v2/dailysummaries*"),
            raw(200, &daily.to_string()),
        ),
        (
            format!("GET {GARMIN_CN}/sleep-service/*"),
            raw(200, &sleep.to_string()),
        ),
        (
            format!("GET {GARMIN_CN}/hrv-service/*"),
            raw(200, &hrv.to_string()),
        ),
    ]));

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(stub));
    open_garmin_credentials(&mut app)?;
    app.type_ready("text:粘贴 Garmin 密钥", "GCDC-test-key")?;
    app.press_ready("Connect")?;
    app.wait_for("text:Last synced")?;
    app.press_ready("label:Back")?;
    // Trigger 90-day backfill in the extension's Settings slot.
    app.press_ready("id:extension-action-garmin-backfill")?;
    app.press_ready("id:extension-action-garmin-backfill-90")?;
    app.wait_for("text:Garmin is rate-limiting requests; try again later.")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let steps: u32 = db
        .query_row(
            "SELECT json_extract(body, '$.steps') FROM wearable_days WHERE source='garmin-health' AND day=?1",
            [today.to_string()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(steps, 11111);
    Ok(())
}

#[test]
fn an_expired_link_opens_reconnect_from_status_and_keeps_its_history() -> Result<(), String> {
    use nsh_testing::StubRoute;
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let old_day = today().plus_days(-40);
    db.execute(
        "INSERT INTO wearable_days (source,day,body,fetched_at_ms) VALUES ('garmin-health',?1,?2,0)",
        rusqlite::params![
            old_day.to_string(),
            json!({"day":old_day.to_string(), "steps":7600}).to_string()
        ],
    )
    .unwrap();
    let daily = json!({"data":[{"calendarDate":today().to_string(), "movement":{"steps":{"value":13794}}}]});
    let network = Arc::new(StubNetwork::new([
        (
            format!("POST {GARMIN_COM}/personalapitoken-service/*"),
            StubRoute::Response(raw(404, "{}")),
        ),
        (
            format!("POST {GARMIN_CN}/personalapitoken-service/*"),
            StubRoute::Handler(Arc::new(move |request, reply| {
                let accepted = request.headers.iter().any(|(name, value)| {
                    name.eq_ignore_ascii_case("authorization") && value == "ApiKey GCDC-new"
                });
                reply.send(if accepted {
                    raw(200, "aaa.bbb.ccc")
                } else {
                    raw(404, "{}")
                });
            })),
        ),
        (
            format!("GET {GARMIN_CN}/usersummary-service/v2/dailysummaries*"),
            StubRoute::Response(raw(200, &daily.to_string())),
        ),
        (
            format!("GET {GARMIN_CN}/sleep-service/*"),
            StubRoute::Response(raw(200, "[]")),
        ),
        (
            format!("GET {GARMIN_CN}/hrv-service/*"),
            StubRoute::Response(raw(200, r#"{"hrvSummaries":[]}"#)),
        ),
    ]));
    let (mut app, storage) = start_in(
        Some(dir.path()),
        prefs("GCDC-old", json!({"region":"china","last_sync_ms":0})),
        Some(network),
    );
    open_garmin_credentials(&mut app)?;
    app.wait_for("text:The service rejected this key. Verify it or create a new one.")?;
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM wearable_days WHERE source='garmin-health' AND day=?1",
            [old_day.to_string()],
            |r| r.get::<_, i64>(0),
        )
        .unwrap(),
        1
    );
    app.type_ready("label:个人 API 密钥", "GCDC-new")?;
    app.press_ready("Reconnect")?;
    app.wait_for("text:Connected")?;
    app.wait_for("text:Last synced")?;
    assert_eq!(stored_secret(&storage).as_deref(), Some("GCDC-new"));
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM wearable_days WHERE source='garmin-health' AND day IN (?1,?2)",
            [old_day.to_string(), today().to_string()],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    app.press_ready("label:Back")?;
    app.wait_for("text:/^Last synced · /")?;
    Ok(())
}

#[test]
fn optional_garmin_owns_date_sync_retry_and_preserves_stored_records() -> Result<(), String> {
    use nsh_testing::StubRoute;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let db = prepared_db(dir.path());
    let now = std::time::SystemTime::now();
    let today = today();
    let yesterday = today.plus_days(-1);
    for (day, steps) in [(today, 1234), (yesterday, 4321)] {
        db.execute(
            "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,0)",
            rusqlite::params![
                day.to_string(),
                json!({"day":day.to_string(),"sleep_seconds":25000,"steps":steps}).to_string()
            ],
        )
        .unwrap();
    }
    let ms = now
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let prefs = prefs(
        "GCDC-fixture-key",
        json!({"region":"china","last_sync_ms":ms,"last_sync_day":today.to_string(),"latest_day":today.to_string(),"energy_history_synced":true}),
    );
    let calls = AtomicUsize::new(0);
    let (send_held, held) = std::sync::mpsc::channel();
    let daily = json!({"data":[{"calendarDate":yesterday.to_string(),"movement":{"steps":{"value":8888}}}]});
    let network = Arc::new(StubNetwork::new([
        (
            format!("POST {GARMIN_CN}/personalapitoken-service/*"),
            StubRoute::Response(raw(200, "aaa.bbb.ccc")),
        ),
        (
            format!("GET {GARMIN_CN}/usersummary-service/v2/dailysummaries*"),
            StubRoute::Handler(Arc::new(move |_, reply| {
                if calls.fetch_add(1, Ordering::Relaxed) == 0 {
                    send_held.send(reply).unwrap();
                } else {
                    reply.send(raw(200, &daily.to_string()));
                }
            })),
        ),
        (
            format!("GET {GARMIN_CN}/sleep-service/*"),
            StubRoute::Response(raw(200, "[]")),
        ),
        (
            format!("GET {GARMIN_CN}/hrv-service/*"),
            StubRoute::Response(raw(200, r#"{"hrvSummaries":[]}"#)),
        ),
    ]));
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        prefs,
        Some(network.clone()),
        nsh_core::time::Clock::manual(now),
    );
    app.wait_for("id:garmin-today-contribution")?;
    tab::press(&mut app, "pane-today", "id:extension-action-garmin")?;
    app.wait_for("id:native-garmin-day")?;
    app.wait_for("id:garmin-metric-steps >> text:1,234 steps")?;
    app.press_ready("id:extension-action-garmin-day-prev")?;
    app.wait_for("id:garmin-metric-steps >> text:4,321 steps")?;
    assert!(
        network.requests().is_empty(),
        "reading any date must not start transport"
    );
    let sync = "id:extension-action-garmin-sync";
    app.wait_for(sync)?;
    if app.screen().layout(sync)?.is_some_and(|node| node.clipped) {
        app.scroll("id:native-garmin-day", nsh_core::geometry::Points(420.0))?;
    }
    app.press_ready(sync)?;
    let reply = held
        .recv_timeout(Duration::from_secs(3))
        .map_err(|_| "Garmin request not observed")?;
    app.wait_for("text:/^Syncing/")?;
    app.wait_for("id:garmin-metric-steps >> text:4,321 steps")?;
    reply.send(raw(429, "Too Many Requests"));
    app.wait_for("text:Garmin is rate-limiting requests; try again later.")?;
    app.wait_for("id:garmin-metric-steps >> text:4,321 steps")?;
    app.press_ready("id:extension-action-garmin-sync")?;
    let rendered = app.wait_for("id:garmin-metric-steps >> text:8,888 steps");
    let stored_steps: u32 = db
        .query_row(
            "SELECT json_extract(body,'$.steps') FROM wearable_days WHERE source='garmin-health' AND day=?1",
            [yesterday.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stored_steps, 8888, "requests: {:?}", network.requests());
    rendered?;
    let daily_requests = network
        .requests()
        .into_iter()
        .filter(|request| request.url.contains("/v2/dailysummaries?"))
        .collect::<Vec<_>>();
    assert_eq!(daily_requests.len(), 2);
    assert!(daily_requests.iter().all(|request| {
        request.url.contains(&format!("startDate={yesterday}&"))
            && request.url.contains(&format!("endDate={yesterday}"))
    }));
    app.press_ready("label:Back")?;
    app.press_ready("label:Records")?;
    app.wait_for("id:extension-action-record-0")?;
    tab::press(&mut app, "pane-records", "id:extension-action-record-0")?;
    app.wait_for("id:native-garmin-day")?;
    app.wait_for(&format!("label:{today}"))?;
    Ok(())
}
