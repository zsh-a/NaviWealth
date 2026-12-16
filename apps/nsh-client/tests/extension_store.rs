//! Store discovery and explicit, dependency-first installation in the actual app.
mod common;
use common::*;

const BASE: &str = "https://github.com/zsh-a/NaviWealth/releases/download/extension-store/";
const TEST_PUBLIC_KEY: &str = "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=";

#[test]
fn browse_store_from_a_fresh_install() -> Result<(), String> {
    let network = Arc::new(StubNetwork::new([(
        format!("GET {BASE}catalog.json"),
        raw(503, "Store unavailable"),
    )]));
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let day = today().to_string();
    db.execute(
        "INSERT INTO wearable_days VALUES('garmin-health',?1,?2,0)",
        rusqlite::params![day, json!({"day":day,"steps":4321}).to_string()],
    )
    .unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(network.clone()));
    app.open_extension_manager()?;
    app.wait_for("text:Built-in features · 6")?;
    assert!(!app.shows("id:extension-events"));
    assert!(!app.shows("id:extension-garmin-health"));
    app.press_ready("text:Store")?;
    app.wait_for("id:store-garmin-health")?;
    assert!(network.requests().is_empty());
    let configured =
        option_env!("NW_EXTENSION_STORE_PUBLIC_KEY").is_some_and(|key| !key.is_empty());
    for id in ["afu-wl-scale", "events", "garmin-health", "subs"] {
        app.type_ready("id:extension-store-search", id)?;
        app.wait_for(&format!("id:store-{id}"))?;
        if id != "garmin-health" {
            app.wait_for_gone("id:store-garmin-health", GONE)?;
        }
        app.clear_ready("id:extension-store-search")?;
    }
    for retired in [
        "asset-history",
        "budget-spending",
        "ccb",
        "caffeine",
        "recorded-net-worth",
        "supplement-tracker",
    ] {
        app.type_ready("id:extension-store-search", retired)?;
        app.wait_for("text:No matching extensions")?;
        app.clear_ready("id:extension-store-search")?;
    }
    app.type_ready("id:extension-store-search", "no matching extension!")?;
    app.wait_for("text:No matching extensions")?;
    app.clear_ready("id:extension-store-search")?;
    app.wait_for("id:store-garmin-health")?;
    if configured {
        app.press_ready("text:Refresh")?;
        app.wait_for("text:/.*503.*/")?;
        assert_eq!(network.requests().len(), 1);
        app.press_ready("id:store-garmin-health >> text:Install")?;
        app.wait_for("text:/.*503.*/")?;
    } else {
        app.wait_for("text:Offline catalog · downloads unavailable")?;
        assert!(!app.shows("text:Refresh"));
        assert!(!app.shows("id:store-garmin-health >> text:Install"));
        assert!(app.screen().enabled("label:Import from file")?);
        assert!(network.requests().is_empty());
    }
    assert!(!app.shows("text:Installation plan"));
    app.press_ready("text:Installed")?;
    app.wait_for("text:Built-in features · 6")?;
    assert!(!app.shows("id:extension-caffeine"));
    Ok(())
}

fn signed_network() -> Arc<StubNetwork> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ed25519_dalek::{Signer, SigningKey};
    assert_eq!(
        option_env!("NW_EXTENSION_STORE_PUBLIC_KEY"),
        Some(TEST_PUBLIC_KEY)
    );
    let mut catalog: Value =
        serde_json::from_str(include_str!("../../../extensions/store-offline.json")).unwrap();
    // The signed dependency fixture targets the host compiled from this checkout,
    // which has the tracking bridge before its release version is assigned.
    // The Store planner tests the shipping version requirement separately.
    let tracking = catalog["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["id"] == "events")
        .unwrap();
    tracking["min_app_version"] = json!(env!("CARGO_PKG_VERSION"));
    catalog["issued_at"] = json!(1);
    // A test-only reader exercises dependency review without distributing it.
    let probe = navi_extensions::Package::from_source_json(include_bytes!(
        "fixtures/extensions/shared-event-probe.json"
    ))
    .unwrap();
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(probe.bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let asset = format!(
        "{}-{}-{digest}.nshpkg",
        probe.manifest.id, probe.manifest.version
    );
    catalog["entries"].as_array_mut().unwrap().push(json!({
        "id": probe.manifest.id,
        "name": probe.manifest.name,
        "category": "life",
        "description_en": "Test-only dependency reader",
        "description_zh": "测试依赖读取",
        "version": probe.manifest.version,
        "api": probe.manifest.api,
        "min_app_version": "0.31.24",
        "dependencies": ["events"],
        "package": asset,
        "bytes": probe.bytes().len(),
        "sha256": digest,
        "root": probe.root(),
    }));
    let payload = serde_json::to_vec(&catalog).unwrap();
    let signature = SigningKey::from_bytes(&[7; 32]).sign(&payload).to_bytes();
    let signed = response(
        200,
        json!({
            "payload": STANDARD.encode(payload),
            "signature": STANDARD.encode(signature),
        }),
    );
    let mut probe_response = StubResponse::default();
    probe_response.status = 200;
    probe_response.body = probe.bytes().to_vec();
    let mut responses = vec![
        (format!("GET {BASE}catalog.json"), signed),
        (format!("GET {BASE}{asset}"), probe_response),
    ];
    for (id, bytes) in [
        (
            "events",
            include_bytes!("../../../crates/navi-extensions/examples/events.nshpkg").as_slice(),
        ),
        (
            "garmin-health",
            include_bytes!("../../../crates/navi-extensions/examples/garmin-health.nshpkg")
                .as_slice(),
        ),
    ] {
        let entry = catalog["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["id"] == id)
            .unwrap();
        let asset = entry["package"].as_str().unwrap();
        let mut package = StubResponse::default();
        package.status = 200;
        package.body = bytes.to_vec();
        responses.push((format!("GET {BASE}{asset}"), package));
    }
    Arc::new(StubNetwork::new(responses))
}

#[test]
#[ignore = "requires the dedicated signed Store test build pin"]
fn signed_install_dependency_review_and_open_feature() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let day = today().to_string();
    db.execute(
        "INSERT INTO wearable_days VALUES('garmin-health',?1,?2,0)",
        rusqlite::params![day, json!({"day":day,"steps":4321}).to_string()],
    )
    .unwrap();
    drop(db);
    let network = signed_network();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(network.clone()));
    app.open_extension_manager()?;
    app.press_ready("text:Store")?;
    app.press_ready("text:Refresh")?;
    app.wait_for("text:Catalog verified")?;
    app.type_ready("id:extension-store-search", "shared-event-probe")?;
    app.wait_for("id:store-shared-event-probe")?;
    app.wait_for_gone("id:store-garmin-health", GONE)?;
    app.press_ready("id:store-shared-event-probe >> text:Install")?;
    app.wait_for("text:Installation plan")
        .map_err(|error| format!("{error}; network requests: {:?}", network.requests()))?;
    app.wait_for("text:日常追踪")?;
    app.wait_for("text:Shared event probe")?;
    app.press_ready("text:Review 日常追踪")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("text:Install and enable")?;
    app.wait_for("text:Review Shared event probe")?;
    app.press_ready("text:Review Shared event probe")?;
    app.wait_for("text:Review extension")?;
    app.back()?;
    app.wait_for("text:Review Shared event probe")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:store-shared-event-probe")?;
    app.press_ready("text:Installed")?;
    app.wait_for("id:extension-events")?;
    assert!(!app.shows("id:extension-shared-event-probe"));
    // Resuming keeps the completed dependency. The pair decision is still
    // separate from package installation and begins revoked.
    app.press_ready("text:Store")?;
    app.wait_for("id:store-shared-event-probe")?;
    app.press_ready("id:store-shared-event-probe >> text:Install")?;
    app.press_ready("text:Review Shared event probe")?;
    app.wait_for("text:New shared access")?;
    app.wait_for("text:Read from 日常追踪")?;
    app.press_ready("text:Install and enable")?;
    app.wait_for("id:store-shared-event-probe")?;
    app.press_ready("text:Installed")?;
    app.wait_for("id:extension-shared-event-probe")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(
        !db.query_row(
            "SELECT granted FROM ext_pair_grants WHERE reader='shared-event-probe' AND provider='events'",
            [],
            |row| row.get::<_, bool>(0)
        )
        .unwrap()
    );
    app.press_ready("text:Shared event probe")?;
    app.wait_for("text:Waiting for dependency")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read from 日常追踪")?;
    assert!(
        db.query_row(
            "SELECT granted FROM ext_pair_grants WHERE reader='shared-event-probe' AND provider='events'",
            [],
            |row| row.get::<_, bool>(0)
        )
        .unwrap()
    );
    app.press_ready("label:Back")?;
    app.press_ready("text:Store")?;
    // Store retains the prior dependency search across tabs. Replace it before
    // searching for a different package.
    app.clear_ready("id:extension-store-search")?;
    app.type_ready("id:extension-store-search", "garmin-health")?;
    app.wait_for("id:store-garmin-health")?;
    app.press_ready("id:store-garmin-health >> text:Install")?;
    app.press_ready("text:Review Garmin 健康")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("text:/^Read recent health series/")?;
    app.press_ready("text:Install and enable")?;
    app.wait_for("id:store-garmin-health")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Records")?;
    app.press_ready("text:4,321 steps")?;
    app.wait_for("id:native-garmin-day")?;
    Ok(())
}

#[test]
#[ignore = "requires the dedicated signed Store test build pin"]
fn signed_store_replaces_incompatible_optional_at_same_version() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let original: String = db
        .query_row(
            "SELECT body FROM ext_packages WHERE ext='garmin-health'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mut obsolete: Value = serde_json::from_str(&original).unwrap();
    obsolete["package"] = json!("invalid-package");
    let obsolete = obsolete.to_string();
    db.execute(
        "UPDATE ext_packages SET body=?1 WHERE ext='garmin-health'",
        [&obsolete],
    )
    .unwrap();
    db.execute(
        r#"INSERT OR REPLACE INTO ext_storage VALUES('garmin-health','{"keep":7}')"#,
        [],
    )
    .unwrap();
    let granted = || {
        db.query_row(
        "SELECT granted FROM ext_grants WHERE ext='garmin-health' AND permission='read-health-series'",
        [], |r| r.get::<_, bool>(0)).unwrap()
    };
    assert!(granted());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(signed_network()));
    app.open_extension_manager()?;
    app.press_ready("text:Review Store replacement")?;
    app.press_ready("text:Review Garmin 健康")?;
    app.wait_for("text:Review extension")?;
    app.wait_for("text:/This replaces unreadable package code.*/")?;
    app.press_ready("text:Install and enable")?;
    app.wait_for("id:extension-garmin-health")?;
    assert!(
        !granted(),
        "a replacement never reuses stale permission grants"
    );
    let body: String = db
        .query_row(
            "SELECT body FROM ext_packages WHERE ext='garmin-health'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        navi_extensions::Package::decode(&body)?,
        navi_extensions::Package::decode(&original)?
    );
    assert_eq!(
        db.query_row(
            "SELECT body FROM ext_storage WHERE ext='garmin-health'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        r#"{"keep":7}"#
    );
    Ok(())
}
