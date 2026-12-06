//! Garmin through the Personal API: connecting a key and its days.

mod common;

use common::*;

#[test]
fn disconnect_during_a_root_pull_does_not_restore_the_key_or_import_late_rows() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let stub = garmin_cn_with_delay(Duration::from_millis(250));
    let (mut app, storage) = start_in(Some(dir.path()), vec![], Some(stub.clone()));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Garmin, /")?;
    app.type_ready("text:Paste your Garmin key", "GCDC-test-key")?;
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
    assert!(!storage.entries().contains_key("secret.garmin-key.v1"));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let count: i64 = db
        .query_row("SELECT COUNT(*) FROM garmin_days", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
    Ok(())
}

#[test]
fn a_garmin_key_connects_in_its_region_and_brings_todays_numbers() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let stub = garmin_cn();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), Some(stub.clone()));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Garmin, /")?;
    app.type_ready("text:Paste your Garmin key", "GCDC-test-key")?;
    app.press_ready("Connect")?;
    app.wait_for("text:Connected · garmin.cn")?;
    assert_eq!(
        storage
            .entries()
            .get("secret.garmin-key.v1")
            .map(String::as_str),
        Some("GCDC-test-key")
    );
    app.press_ready("label:Back")?;
    app.wait_for("text:Connections")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:7 小时 32 分")?;
    let data: Vec<_> = stub
        .requests()
        .into_iter()
        .filter(|r| r.method == "GET")
        .collect();
    assert_eq!(data.len(), 3, "daily, sleep and HRV");
    assert!(data.iter().all(|r| {
        r.url.starts_with(GARMIN_CN)
            && r.headers
                .iter()
                .any(|(n, v)| n.eq_ignore_ascii_case("authorization") && v == "Bearer aaa.bbb.ccc")
    }));

    app.wait_for("text:89")?;
    app.wait_for("text:44 bpm")?;
    // The rest of the day's Garmin data is one press away.
    app.wait_for("id:extension-action-garmin")?;
    app.scroll(
        "id:extension-action-garmin",
        nsh_core::geometry::Points(350.0),
    )?;
    app.press_ready("id:extension-action-garmin")?;
    app.wait_for("text:44 bpm")?;
    app.wait_for("text:75 ms")?;
    app.wait_for("text:13,794")?;

    app.wait_for("text:Total burn")?;
    app.wait_for("text:546 kcal")?;
    app.wait_for("text:1,768 kcal")?;
    app.press_ready("label:Close")?;
    review_body(&mut app)?;
    app.wait_for("text:日均消耗")?;
    drop(app);

    // Kept: a restart within 30 minutes shows them without asking Garmin.
    let quiet = Arc::new(StubNetwork::new([] as [(String, StubResponse); 0]));
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        Some(quiet.clone()),
    );
    app.wait_for("text:7 小时 32 分")?;
    app.wait_for("text:2314 kcal")?;
    assert!(quiet.requests().is_empty());
    Ok(())
}

#[test]
fn an_existing_garmin_connection_backfills_energy_for_the_last_thirty_days() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let yesterday = today().plus_days(-1);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT INTO garmin_days (day, body, fetched_at_ms) VALUES (?1, ?2, 0)",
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
    app.wait_for("text:2314 kcal")?;
    let start = today().plus_days(-29);
    assert!(stub.requests().iter().any(|request| {
        request.url.contains("/v2/dailysummaries?")
            && request.url.contains(&format!("startDate={start}&"))
    }));
    let link: Value = serde_json::from_str(&storage.entries()["garmin.v1"]).unwrap();
    assert_eq!(link["energy_history_synced"], true);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let older_burn: u32 = db
        .query_row(
            "SELECT json_extract(body, '$.burned_kcal') FROM garmin_days WHERE day=?1",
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
    let (mut app, storage) = start(Vec::new(), Some(stub));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Garmin, /")?;
    app.type_ready("text:Paste your Garmin key", "GCDC-old")?;
    app.press_ready("Connect")?;
    app.wait_for("text:Garmin did not accept the key. It may have expired; create a new one.")?;
    assert!(!storage.entries().contains_key("secret.garmin-key.v1"));
    Ok(())
}

#[test]
fn garmin_backfills_ninety_days_in_chunks_and_keeps_review_history_after_disconnect()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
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
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Garmin, /")?;
    app.type_ready("text:Paste your Garmin key", "GCDC-test-key")?;
    app.press_ready("Connect")?;
    app.wait_for("text:Connected · garmin.cn")?;
    // Wait for the initial 30-day pull to finish.
    app.wait_for("text:Last 90 days")?;
    let initial_gets = stub
        .requests()
        .into_iter()
        .filter(|r| r.method == "GET")
        .count();
    assert_eq!(initial_gets, 3);

    // Trigger explicit 90-day backfill: pulls the two older 30-day chunks plus the hot window.
    app.press_ready("text:Last 90 days")?;
    // Wait until coverage reaches 90 days back (old_day & very_old_day stored in SQLite).
    for _ in 0..80 {
        let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
        let count: i64 = db
            .query_row(
                "SELECT COUNT(*) FROM garmin_days WHERE day IN (?1, ?2)",
                [old_day.to_string(), very_old_day.to_string()],
                |r| r.get(0),
            )
            .unwrap();
        if count == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    app.wait_for("text:Last 90 days")?;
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
    assert!(storage.entries().contains_key("garmin.coverage.v1"));

    // Disconnect Garmin; saved historical days must remain visible in Review!
    app.press_ready("Disconnect")?;
    app.wait_for("text:Connect")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Connections")?;
    app.press_ready("label:Back")?;
    review_body(&mut app)?;
    app.wait_for("text:恢复与消耗")?;
    app.wait_for("text:日均消耗")?;
    Ok(())
}

#[test]
fn garmin_rate_limit_keeps_completed_chunk_and_surfaces_status() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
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
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Garmin, /")?;
    app.type_ready("text:Paste your Garmin key", "GCDC-test-key")?;
    app.press_ready("Connect")?;
    app.wait_for("text:Last 90 days")?;
    // Trigger 90-day backfill -> older chunk hits 429; today's data remains kept.
    app.press_ready("text:Last 90 days")?;
    app.wait_for("text:/Garmin rate limit reached/")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let steps: u32 = db
        .query_row(
            "SELECT json_extract(body, '$.steps') FROM garmin_days WHERE day=?1",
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
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let old_day = today().plus_days(-40);
    db.execute(
        "INSERT INTO garmin_days (day, body, fetched_at_ms) VALUES (?1, ?2, 0)",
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
        vec![
            ("secret.garmin-key.v1".into(), "GCDC-old".into()),
            (
                "garmin.v1".into(),
                json!({"region":"china","last_sync_ms":0}).to_string(),
            ),
        ],
        Some(network),
    );
    app.press_ready("label:Settings")?;
    app.wait_for("label:/^Garmin key may have expired, /")?;
    app.press_ready("label:/^Garmin key may have expired, /")?;
    app.wait_for("text:Latest kept day")?;
    app.type_ready("label:Personal API key", "GCDC-new")?;
    app.press_ready("Reconnect")?;
    app.wait_for("text:Connected · garmin.cn")?;
    app.wait_for("text:Last synced")?;
    assert_eq!(
        storage
            .entries()
            .get("secret.garmin-key.v1")
            .map(String::as_str),
        Some("GCDC-new")
    );
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM garmin_days WHERE day IN (?1,?2)",
            [old_day.to_string(), today().to_string()],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    app.press_ready("label:Back")?;
    app.wait_for_gone("text:Garmin key may have expired", GONE)?;
    Ok(())
}
