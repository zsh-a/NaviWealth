//! Encrypted backup and restore through a real, isolated HTTP WebDAV server.
use crate::common;
#[path = "../common/dav.rs"]
mod dav;

use common::*;
use dav::Dav;
use naviwealth_app::infrastructure::backup::{
    bundle::Bundle, format as backup, format::BackupError,
};

/// A bundle of the database `bytes` alone.
fn only(database: Vec<u8>) -> Bundle {
    Bundle {
        database,
        photos: Vec::new(),
    }
}

/// Settings now carries backup as one row; its form lives on its own page.
fn open_backup(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Storage & backup, /")?;
    app.wait_for("text:WebDAV folder")
}

#[test]
fn incomplete_settings_explain_what_is_missing_without_saving_them() -> Result<(), String> {
    let (mut app, storage) = start(vec![], None);
    open_backup(&mut app)?;
    app.press_ready("label:/^WebDAV folder, /")?;
    app.wait_for("text:Set backup passphrase")?;
    app.wait_for("text:Required for backups")?;
    assert!(!app.screen().enabled("text:Save and back up")?);
    assert!(!storage.entries().contains_key("nw.1.backup"));
    Ok(())
}

#[test]
fn webdav_credentials_save_independently_and_can_be_removed_without_the_file_key()
-> Result<(), String> {
    let dav = Dav::new();
    let dir = tempfile::tempdir().unwrap();
    let key = "correct horse battery";
    let (mut app, storage) = start_in(
        Some(dir.path()),
        vec![("nw.1.secret.backup-passphrase".into(), key.into())],
        None,
    );
    open_backup(&mut app)?;
    app.press_ready("label:/^WebDAV folder, /")?;
    app.type_ready("label:WebDAV folder", &dav.url)?;
    app.type_ready("label:Account", "tester")?;
    app.type_ready("label:App password", "secret-pass")?;
    assert!(
        !storage
            .entries()
            .contains_key("nw.1.secret.webdav-password.a")
    );
    assert!(!storage.entries().contains_key("nw.1.backup"));
    assert!(dav.requests().is_empty());
    app.press_ready("text:Save and back up")?;
    app.wait_for("label:/^WebDAV folder, Configured/")?;
    app.wait_until("manual backup", Duration::from_secs(30), |_| {
        !dav.files().is_empty()
    })?;
    app.wait_for_within("text:/^Last backup:/", Duration::from_secs(30))?;
    assert_eq!(
        storage.entries()["nw.1.secret.webdav-password.a"],
        "secret-pass"
    );
    assert!(!storage.entries()["nw.1.backup"].contains("secret-pass"));
    app.press_ready("label:/^WebDAV folder, /")?;
    app.type_ready("label:Account", "-new")?;
    app.wait_for("text:Enter the app password for this account.")?;
    assert!(!app.screen().enabled("text:Save and back up")?);
    app.type_ready("label:App password", "replacement")?;
    app.type_ready("label:WebDAV folder", "/other")?;
    assert!(!app.screen().enabled("text:Save and back up")?);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Remove".into()));
    app.press_ready("text:Remove WebDAV configuration")?;
    app.wait_for_gone("text:Remove WebDAV configuration", GONE)?;
    assert!(
        !storage
            .entries()
            .contains_key("nw.1.secret.webdav-password.a")
    );
    assert_eq!(storage.entries()["nw.1.secret.backup-passphrase"], key);
    assert!(!dav.files().is_empty(), "removal keeps existing backups");
    Ok(())
}

fn backups(dav: &Dav, passphrase: &str, last_day: Option<String>) -> Vec<(String, String)> {
    let mut entries = credentials(dav, passphrase, last_day);
    entries.push((
        "fixture.settings".into(),
        json!({"backup":plan(dav)}).to_string(),
    ));
    entries
}

fn plan(dav: &Dav) -> Value {
    json!({"url":dav.url, "username":"tester"})
}

fn credentials(dav: &Dav, passphrase: &str, last_day: Option<String>) -> Vec<(String, String)> {
    vec![
        (
            "nw.1.backup".into(),
            json!({"credential":"A","folder":{"url":dav.url,"username":"tester"},
            "last_backup_ms":null,"last_backup_day":last_day})
            .to_string(),
        ),
        ("nw.1.secret.webdav-password.a".into(), "secret-pass".into()),
        ("nw.1.secret.backup-passphrase".into(), passphrase.into()),
    ]
}

fn wait_backup(storage: &MemoryStorage) {
    for _ in 0..200 {
        if storage.entries()["nw.1.backup"].contains(&today().to_string()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("backup did not finish");
}

fn backed_up(dav: &Dav) -> Result<Vec<u8>, String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), pasta_today(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES (?1, 72.4, 42)",
        [today().to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1, ?2, 42)",
        [
            today().to_string(),
            json!({"day":today().to_string(),"steps":12345}).to_string(),
        ],
    )
    .unwrap();
    db.execute(
        "INSERT INTO body_metrics VALUES (?1, ?2, 42)",
        [
            today().to_string(),
            json!({"body_fat_percent":18.3,"muscle_percent":76.9,"water_percent":56.9,
                   "resistance_ohm":506.0,"model":"segal_3a_male_lt20"})
            .to_string(),
        ],
    )
    .unwrap();
    db.execute(
        "INSERT INTO review_notes VALUES (?1, 'Lighter dinners.', 42)",
        [today().to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO review_readings VALUES ('week-2026-12-07-CNY',?1,?2,'model',42)",
        [
            r#"{"text":[{"Fact":"spend"}],"highlights":[],"questions":[]}"#,
            r#"[{"id":"spend","label":"Spent","value":"¥72","lines":["Meals"]}]"#,
        ],
    )
    .unwrap();
    // Market-cache rows: present on the device, absent from the backup.
    // Leave a full UTC day before now so the following day's 01:00 fetch
    // cannot lie in the future during early-morning test runs.
    let mut day = jiff::Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .date()
        .checked_sub(jiff::Span::new().days(2))
        .unwrap();
    while matches!(
        day.weekday(),
        jiff::civil::Weekday::Saturday | jiff::civil::Weekday::Sunday
    ) {
        day = day.checked_sub(jiff::Span::new().days(1)).unwrap();
    }
    let quote_day = day.to_string();
    let fetched_day = day
        .checked_add(jiff::Span::new().days(1))
        .unwrap()
        .to_string();
    db.execute(
        "INSERT INTO finance_accounts (name) VALUES ('资产:现金'),('资产:持仓·sec1')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO finance_securities (id,name,name_key,account) VALUES ('sec1','ETF','etf','资产:持仓·sec1')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO finance_quotes (security,day,price) VALUES ('sec1', ?1, 4500000)",
        [&quote_day],
    )
    .unwrap();
    db.execute(
        "INSERT INTO finance_security_bindings (security,market,symbol,currency) VALUES ('sec1','cn_a','510300','CNY')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO finance_market_quotes (security,symbol,currency,provider,price,observed_at,fetched_at,previous_close_only,day)
         VALUES ('sec1','510300.SH','CNY','tencent',5000000,?2,?2,0,?1)",
        rusqlite::params![quote_day, format!("{quote_day}T07:00:00Z")],
    )
    .unwrap();
    db.execute(
        "INSERT INTO finance_daily_bars (market,symbol,currency,provider,day,open,high,low,close,volume,fetched_at,received_at)
         VALUES ('cn_a','510300.SH','CNY','tencent_raw',?1,4900000,5200000,4800000,5100000,12345,?2,?2)",
        rusqlite::params![quote_day, format!("{fetched_day}T01:00:00Z")],
    )
    .unwrap();
    drop(db);
    let mut entries = account(false);
    let mut settings: Value = serde_json::from_str(&entries[0].1).unwrap();
    settings["backup"] = plan(dav);
    entries[0].1 = settings.to_string();
    entries.extend(credentials(dav, "correct horse battery", None));
    let (mut app, storage) = start_in(Some(dir.path()), entries, None);
    app.wait_for("Tomato pasta")?;
    wait_backup(&storage);
    let files = dav.files();
    let (name, body) = files.last_key_value().unwrap();
    assert!(name.starts_with(&format!("backups/naviwealth-{}-", today())));
    assert!(body.starts_with(b"NWBK"));
    assert!(
        !body
            .windows(b"Tomato pasta".len())
            .any(|w| w == b"Tomato pasta")
    );
    let (_, bundle) = backup::open(body, "correct horse battery").unwrap();
    assert!(bundle.photos.is_empty(), "this ledger has no attachments");
    assert!(!backup::has_photos(name));
    // Market caches ride along in no backup: they are re-fetched on demand.
    let cache_db = dir.path().join("bundle-db.sqlite");
    std::fs::write(&cache_db, &bundle.database).unwrap();
    let copy = rusqlite::Connection::open(&cache_db).unwrap();
    for table in ["finance_market_quotes", "finance_daily_bars"] {
        let n: i64 = copy
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0, "{table} is a cache, not a record");
    }
    let manual: i64 = copy
        .query_row("SELECT COUNT(*) FROM finance_quotes", [], |r| r.get(0))
        .unwrap();
    assert_eq!(manual, 1, "manual prices are records");
    assert!(
        !bundle
            .database
            .windows(b"sk-test-key".len())
            .any(|w| w == b"sk-test-key")
    );
    let requests = dav.requests();
    assert_eq!(
        requests
            .iter()
            .map(|r| r.method.as_str())
            .collect::<Vec<_>>(),
        ["PROPFIND", "MKCOL", "MKCOL", "PUT"]
    );
    assert_eq!(requests.last().unwrap().body, *body);
    // Restart on the same day: no redundant backup.
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.wait_for("Tomato pasta")?;
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(dav.requests().len(), requests.len());
    Ok(body.clone())
}

fn fresh_with(
    dav: &Dav,
    passphrase: &str,
    existing: bool,
) -> (Headless, Arc<MemoryStorage>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut entries = backups(dav, passphrase, Some(today().to_string()));
    if existing {
        entries.extend(pasta_today());
    }
    let (app, storage) = start_in(Some(dir.path()), entries, None);
    (app, storage, dir)
}

/// Picks the latest backup; a backup that fails its dry run stops there with nothing changed.
fn check_latest(app: &mut Headless, dav: &Dav) -> Result<(), String> {
    open_backup(app)?;
    app.press_ready("Backup history")?;
    let name = dav
        .files()
        .into_keys()
        .rev()
        .find(|k| k.ends_with(".nwbk"))
        .unwrap();
    app.wait_for(&format!("id:{name} >> text:/./"))?;
    app.press_ready(&format!("id:{name} >> text:/./"))?;
    app.press_ready("text:Verify backup")?;
    Ok(())
}

fn restore_latest(app: &mut Headless, dav: &Dav) -> Result<(), String> {
    open_backup(app)?;
    app.press_ready("Backup history")?;
    let name = dav
        .files()
        .into_keys()
        .rev()
        .find(|k| k.ends_with(".nwbk"))
        .unwrap();
    app.wait_for(&format!("id:{name} >> text:/./"))?;
    app.press_ready(&format!("id:{name} >> text:/./"))?;
    confirm_staged(app)
}

/// The staged restore: the checked backup's impact, the acknowledgement, then Restore.
fn confirm_staged(app: &mut Headless) -> Result<(), String> {
    app.press_ready("text:Verify backup")?;
    app.wait_for_within("id:restore-review", Duration::from_secs(30))?;
    assert!(
        !app.screen().enabled("text:Replace and restore")?,
        "nothing is replaced before the acknowledgement"
    );
    app.press_ready("text:I understand the data on this phone will be replaced")?;
    app.press_ready("text:Replace and restore")?;
    Ok(())
}

fn wait_for_restore(app: &mut Headless, outcome: &str) -> Result<(), String> {
    // The result includes a WebDAV fetch, real Argon2 decryption and SQLite validation.
    // Parallel restores on a CI runner can outlast the default five-second UI wait.
    app.wait_for_within(outcome, Duration::from_secs(30))
}

#[test]
fn encrypted_backup_creates_the_folder_and_restores_on_a_fresh_install() -> Result<(), String> {
    let dav = Dav::new();
    backed_up(&dav)?;
    let (mut app, _, dir) = fresh_with(&dav, "correct horse battery", false);
    app.wait_for("text:Start with your first record")?;
    restore_latest(&mut app, &dav)?;
    wait_for_restore(&mut app, "text:/^Backup restored/")?;
    let settings = saved_preferences(dir.path());
    assert_eq!(settings["active_model"], FIRST_PROFILE);
    assert_eq!(settings["models"][0]["needs_key"], true);
    assert!(settings["models"][0].get("credential_revision").is_none());
    // The data it replaced was kept first, in the app's private storage.
    let safety: Vec<_> = std::fs::read_dir(dir.path().join("safety-v1"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(safety.len(), 1, "one safety copy before the restore");
    // Restore happened on the backup page, over Settings; both go.
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("Tomato pasta")?;
    assert_eq!(stored_meals(dir.path()).len(), 1);
    assert_eq!(
        stored_weights(dir.path()),
        vec![(today().to_string(), 72.4)]
    );
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let note: String = db
        .query_row("SELECT text FROM review_notes", [], |r| r.get(0))
        .unwrap();
    assert_eq!(note, "Lighter dinners.");
    let reading: (String, String) = db
        .query_row(
            "SELECT body, facts FROM review_readings WHERE period='week-2026-12-07-CNY'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&reading.0).unwrap()["text"][0]["Fact"],
        "spend"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&reading.1).unwrap()[0]["value"],
        "¥72"
    );
    let body: String = db
        .query_row("SELECT body FROM wearable_days", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&body).unwrap()["steps"],
        12345
    );
    let fat: String = db
        .query_row("SELECT body FROM body_metrics", [], |r| r.get(0))
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&fat).unwrap()["body_fat_percent"],
        18.3
    );
    assert!(
        dav.requests()
            .iter()
            .any(|r| r.method == "PROPFIND" && r.headers.to_ascii_lowercase().contains("depth: 1"))
    );
    Ok(())
}

#[test]
fn a_wrong_passphrase_keeps_existing_records() -> Result<(), String> {
    let dav = Dav::new();
    backed_up(&dav)?;
    let (mut app, _, dir) = fresh_with(&dav, "another passphrase", true);
    let before = stored_meals(dir.path());
    check_latest(&mut app, &dav)?;
    wait_for_restore(
        &mut app,
        "text:Wrong passphrase, or the backup was changed.",
    )?;
    assert_eq!(stored_meals(dir.path()), before);
    Ok(())
}

#[test]
fn older_webdav_backup_uses_its_own_key_without_replacing_the_saved_key() -> Result<(), String> {
    let dav = Dav::new();
    backed_up(&dav)?;
    let (mut app, storage, dir) = fresh_with(&dav, "new backup passphrase", false);
    let before = stored_meals(dir.path());
    open_backup(&mut app)?;
    app.press_ready("Backup history")?;
    let name = dav
        .files()
        .into_keys()
        .rev()
        .find(|k| k.ends_with(".nwbk"))
        .unwrap();
    app.wait_for(&format!("id:{name} >> text:/./"))?;
    app.press_ready(&format!("id:{name} >> text:/./"))?;
    app.type_ready("label:Restore passphrase", "correct horse battery")?;
    app.press_ready("text:Verify backup")?;
    app.wait_for_within("id:restore-review", Duration::from_secs(30))?;
    assert_eq!(stored_meals(dir.path()), before);
    assert_eq!(
        storage.entries()["nw.1.secret.backup-passphrase"],
        "new backup passphrase"
    );
    assert!(
        !dir.path().join("safety-v1").exists(),
        "verification must not create a safety copy"
    );
    app.press_ready("text:I understand the data on this phone will be replaced")?;
    app.press_ready("text:Replace and restore")?;
    wait_for_restore(&mut app, "text:/^Backup restored/")?;
    assert_eq!(stored_meals(dir.path()).len(), 1);
    assert_eq!(
        storage.entries()["nw.1.secret.backup-passphrase"],
        "new backup passphrase"
    );
    let safety = std::fs::read_dir(dir.path().join("safety-v1"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let bytes = std::fs::read(safety).unwrap();
    assert!(backup::open(&bytes, "new backup passphrase").is_ok());
    assert_eq!(
        backup::open(&bytes, "correct horse battery"),
        Err(BackupError::WrongPassphrase)
    );
    Ok(())
}

#[test]
fn a_same_count_edit_after_verification_requires_review_again() -> Result<(), String> {
    let dav = Dav::new();
    backed_up(&dav)?;
    let (mut app, _, dir) = fresh_with(&dav, "correct horse battery", true);
    check_latest(&mut app, &dav)?;
    app.wait_for_within("id:restore-review", Duration::from_secs(30))?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "UPDATE meals SET body=json_set(body,'$.title','Changed after verification')",
        [],
    )
    .unwrap();
    let before = stored_meals(dir.path());
    app.press_ready("text:I understand the data on this phone will be replaced")?;
    app.press_ready("text:Replace and restore")?;
    app.wait_for_within(
        "text:Data changed since verification. Verify the backup again before replacing.",
        Duration::from_secs(30),
    )?;
    assert_eq!(stored_meals(dir.path()), before);
    assert!(!dir.path().join("safety-v1").exists());
    Ok(())
}

#[test]
fn resuming_on_a_new_day_backs_up_once_even_when_settings_closes() -> Result<(), String> {
    use nsh_core::{platform::Lifecycle, time::Clock};
    let dav = Dav::new();
    let dir = tempfile::tempdir().unwrap();
    let storage = MemoryStorage::new(backups(
        &dav,
        "correct horse battery",
        Some(today().to_string()),
    ));
    let mut config = mixed_config();
    let now = std::time::SystemTime::now();
    config.clock = Clock::manual(now);
    config.storage = Some(storage.clone());
    config.data_dir = Some(dir.path().to_path_buf());
    let mut app = Headless::start(config).unwrap();
    app.wait_for("label:Personal Agent")?;
    app.press_ready("label:Settings")?;
    app.set_environment("background", |e| e.lifecycle = Lifecycle::Background)?;
    app.set_system_time(now + Duration::from_secs(24 * 3600))?;
    app.set_environment("resume", |e| e.lifecycle = Lifecycle::Active)?;
    app.press_ready("label:Back")?;
    let tomorrow = today().plus_days(1).to_string();
    for _ in 0..200 {
        if storage.entries()["nw.1.backup"].contains(&tomorrow) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(storage.entries()["nw.1.backup"].contains(&tomorrow));
    assert_eq!(dav.files().len(), 1);
    assert!(
        dav.files()
            .keys()
            .all(|name| name.starts_with(&format!("backups/naviwealth-{tomorrow}-")))
    );
    app.set_environment("background", |e| e.lifecycle = Lifecycle::Background)?;
    app.set_environment("resume", |e| e.lifecycle = Lifecycle::Active)?;
    assert_eq!(dav.files().len(), 1);
    Ok(())
}

#[test]
fn daily_backup_follows_the_local_day_without_waking_in_the_background() -> Result<(), String> {
    use nsh_core::{platform::Lifecycle, time::Clock};
    let dav = Dav::new();
    let dir = tempfile::tempdir().unwrap();
    let at: jiff::Timestamp = "2026-12-10T15:58:00Z".parse().unwrap();
    let clock = Clock::manual(std::time::UNIX_EPOCH + Duration::from_secs(at.as_second() as u64));
    let (mut app, storage) = start_in_with_clock(
        Some(dir.path()),
        backups(&dav, "correct horse battery", Some("2026-12-10".into())),
        None,
        clock,
    );
    app.set_environment("Shanghai", |e| {
        e.locale_settings.time_zone = nsh_core::platform::TimeZone::parse("Asia/Shanghai").unwrap();
    })?;
    open_backup(&mut app)?;
    assert!(dav.requests().is_empty());
    let saved = |day: &str| {
        serde_json::from_str::<Value>(&storage.entries()["nw.1.backup"]).unwrap()["last_backup_day"]
            == day
    };
    app.fast_forward(Duration::from_secs(120))?;
    app.wait_until("local midnight backup", Duration::from_secs(30), |_| {
        saved("2026-12-11")
    })?;
    assert_eq!(
        dav.files().keys().filter(|k| k.ends_with(".nwbk")).count(),
        1
    );
    app.set_environment("background", |e| e.lifecycle = Lifecycle::Background)?;
    app.fast_forward(Duration::from_secs(24 * 3600))?;
    assert!(saved("2026-12-11"));
    app.set_environment("resume", |e| e.lifecycle = Lifecycle::Active)?;
    app.wait_until("catch up on resume", Duration::from_secs(30), |_| {
        saved("2026-12-12")
    })?;
    app.set_environment("background", |e| e.lifecycle = Lifecycle::Background)?;
    app.set_environment("same-day resume", |e| e.lifecycle = Lifecycle::Active)?;
    app.fast_forward(Duration::from_secs(60))?;
    assert_eq!(
        dav.files().keys().filter(|k| k.ends_with(".nwbk")).count(),
        2
    );
    Ok(())
}

#[test]
fn failed_automatic_backup_backs_off_across_resumes_but_manual_retry_stays_available()
-> Result<(), String> {
    use nsh_core::{platform::Lifecycle, time::Clock};
    let dav = Dav::new();
    dav.status(401);
    let dir = tempfile::tempdir().unwrap();
    let now = std::time::SystemTime::now();
    let mut config = mixed_config();
    config.clock = Clock::manual(now);
    config.storage = Some(MemoryStorage::new(backups(
        &dav,
        "correct horse battery",
        None,
    )));
    config.data_dir = Some(dir.path().to_path_buf());
    let mut app = Headless::start(config).unwrap();
    open_backup(&mut app)?;
    let failed = "text:/The WebDAV account or password is wrong/";
    app.wait_for_within(failed, Duration::from_secs(30))?;
    let first = dav.requests().len();
    assert!(first > 0);

    app.set_environment("background", |e| e.lifecycle = Lifecycle::Background)?;
    app.set_system_time(now + Duration::from_secs(60))?;
    app.set_environment("resume", |e| e.lifecycle = Lifecycle::Active)?;
    app.wait_for(failed)?;
    assert_eq!(dav.requests().len(), first);

    app.press_ready("Back up now")?;
    app.wait_for_within(failed, Duration::from_secs(30))?;
    assert!(
        dav.requests().len() > first,
        "manual retry bypasses backoff"
    );
    Ok(())
}

#[test]
fn a_password_without_a_matching_plan_does_not_authorize_automatic_backup() -> Result<(), String> {
    let dav = Dav::new();
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        credentials(&dav, "correct horse battery", None),
        None,
    );
    open_backup(&mut app)?;
    app.wait_for("text:Manual backups include photos.")?;
    assert!(dav.requests().is_empty());
    app.press_ready("text:Automatic backup")?;
    assert_eq!(saved_preferences(dir.path())["backup"]["url"], dav.url);
    Ok(())
}

#[test]
fn pausing_automatic_backup_keeps_manual_backup_available_after_restart() -> Result<(), String> {
    let dav = Dav::new();
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(
        Some(dir.path()),
        backups(&dav, "correct horse battery", Some(today().to_string())),
        None,
    );
    open_backup(&mut app)?;
    app.press_ready("text:Automatic backup")?;
    app.wait_for("text:Manual backups include photos.")?;
    let entries = storage.entries();
    assert_eq!(saved_preferences(dir.path())["backup"]["paused"], true);
    drop(app);
    let clock = nsh_core::time::Clock::manual(
        std::time::SystemTime::now() + Duration::from_secs(24 * 3600),
    );
    let (mut app, _) =
        start_in_with_clock(Some(dir.path()), entries.into_iter().collect(), None, clock);
    open_backup(&mut app)?;
    app.wait_for("text:Manual backups include photos.")?;
    assert!(dav.files().is_empty());
    app.press_ready("text:Back up now")?;
    app.wait_until("manual backup", Duration::from_secs(30), |_| {
        !dav.files().is_empty()
    })?;
    assert_eq!(dav.files().len(), 1);
    Ok(())
}

#[test]
fn failed_upload_keeps_last_success_and_can_retry_in_place() -> Result<(), String> {
    let dav = Dav::new();
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        backups(&dav, "correct horse battery", Some(today().to_string())),
        None,
    );
    open_backup(&mut app)?;
    app.press_ready("Back up now")?;
    let last = "text:/^Last backup:/";
    let timeout = Duration::from_secs(30);
    app.wait_for_within(last, timeout)?;
    dav.status(503);
    app.press_ready("Back up now")?;
    app.wait_for_within("text:Retry backup", timeout)?;
    app.wait_for(last)?;
    app.wait_for("text:/server answered 503/")?;
    dav.recover();
    app.press_ready("Retry backup")?;
    app.wait_for_gone("text:/server answered 503/", GONE)?;
    app.wait_for_within("text:/^Last backup: [^\\n]+$/", timeout)?;
    app.wait_for("text:Back up now")?;
    Ok(())
}

#[test]
fn corrupted_and_newer_databases_leave_existing_records_untouched() -> Result<(), String> {
    for version in [0, 1, 999] {
        let newer = version == 999;
        let dav = Dav::new();
        let path = tempfile::NamedTempFile::new().unwrap();
        let db = rusqlite::Connection::open(path.path()).unwrap();
        db.execute_batch(if newer { "PRAGMA user_version=999;" } else if version == 0 { "CREATE TABLE unrelated(id TEXT);" } else {
            // Copying meals would succeed before the missing weights table fails.
            "PRAGMA user_version=1; CREATE TABLE meals(id TEXT, day TEXT, logged_at_ms INTEGER, body TEXT);"
        }).unwrap();
        drop(db);
        let bytes = std::fs::read(path.path()).unwrap();
        dav.put(
            "naviwealth-2026-11-13.nwbk",
            backup::seal(&only(bytes), "correct horse battery", version, 42).unwrap(),
        );
        let (mut app, _, dir) = fresh_with(&dav, "correct horse battery", true);
        let before = stored_meals(dir.path());
        check_latest(&mut app, &dav)?;
        wait_for_restore(
            &mut app,
            if newer {
                "text:This backup is from a newer version of the app."
            } else {
                "text:Not a readable NaviWealth backup."
            },
        )?;
        assert_eq!(stored_meals(dir.path()), before);
    }
    assert_eq!(
        backup::open(b"not a backup", "password"),
        Err(BackupError::NotABackup)
    );
    Ok(())
}

#[test]
fn destination_constraint_failure_is_rejected_in_dry_run() -> Result<(), String> {
    let dav = Dav::new();
    let source = tempfile::tempdir().unwrap();
    let db = prepared_db(source.path());
    let path = database_in(source.path());
    // Start with a complete database, then remove only the meal uniqueness constraint.
    db.execute_batch(
        "DROP TABLE meals; CREATE TABLE meals(id TEXT, day TEXT, logged_at_ms INTEGER, body TEXT);",
    )
    .unwrap();
    let value: Value = serde_json::from_str(&pasta_today()[0].1).unwrap();
    let meal = &value["meals"][0];
    for _ in 0..2 {
        db.execute(
            "INSERT INTO meals VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![
                meal["id"].as_str().unwrap(),
                meal["day"].as_str().unwrap(),
                meal["logged_at_ms"].as_i64().unwrap(),
                meal.to_string(),
            ],
        )
        .unwrap();
    }
    drop(db);
    dav.put(
        "naviwealth-2026-11-13.nwbk",
        backup::seal(
            &only(std::fs::read(path).unwrap()),
            "correct horse battery",
            1,
            42,
        )
        .unwrap(),
    );
    let (mut app, _, dir) = fresh_with(&dav, "correct horse battery", true);
    let before = stored_meals(dir.path());
    check_latest(&mut app, &dav)?;
    wait_for_restore(&mut app, "text:Not a readable NaviWealth backup.")?;
    assert_eq!(stored_meals(dir.path()), before);
    assert!(!app.shows("text:Replace and restore"));
    assert!(!dir.path().join("safety-v1").exists());
    Ok(())
}

#[test]
fn dav_authentication_errors_and_redirects_are_visible_without_sending_credentials_onward()
-> Result<(), String> {
    for status in [401, 503, 302] {
        let dav = Dav::new();
        let destination = Dav::new();
        if status == 302 {
            dav.redirect(destination.url.clone());
        } else {
            dav.status(status);
        }
        let dir = tempfile::tempdir().unwrap();
        let (mut app, _) = start_in(
            Some(dir.path()),
            backups(&dav, "correct horse battery", None),
            None,
        );
        app.press_ready("label:Settings")?;
        app.wait_for_within(
            "label:Storage & backup, Backup failed",
            Duration::from_secs(30),
        )?;
        app.press_ready("label:Storage & backup, Backup failed")?;
        app.wait_for_within(
            if status == 401 {
                "text:The WebDAV account or password is wrong."
            } else if status == 503 {
                "text:The WebDAV server answered 503."
            } else {
                "text:The WebDAV server answered 302."
            },
            Duration::from_secs(30),
        )?;
        assert!(destination.requests().is_empty());
    }
    Ok(())
}

/// The app's photo folder beside its database under `dir`.
fn photo_dir(dir: &Path) -> PathBuf {
    database_in(dir).parent().unwrap().join("photos-v1")
}

#[test]
fn a_backup_made_by_hand_carries_the_photos_back_to_a_fresh_install() -> Result<(), String> {
    let dav = Dav::new();
    // A meal with a kept photo, backed up by hand.
    let dir = tempfile::tempdir().unwrap();
    let mut entries = backups(&dav, "correct horse battery", Some(today().to_string()));
    let mut meals: Value = serde_json::from_str(&pasta_today()[0].1).unwrap();
    meals["files"]["m1"] = json!(["m1.jpg"]);
    entries.push(("fixture.meals".into(), meals.to_string()));
    // The app's data directory is where it put its database.
    let (app, storage) = start_in(Some(dir.path()), entries, None);
    drop(app);
    let photos = photo_dir(dir.path());
    std::fs::create_dir_all(&photos).unwrap();
    std::fs::write(photos.join("m1.jpg"), photo()).unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    open_backup(&mut app)?;
    app.press_ready("Back up now")?;
    let made = app.wait_until("a backup with photos", Duration::from_secs(30), |_| {
        dav.files().keys().any(|name| backup::has_photos(name))
    });
    assert!(
        made.is_ok(),
        "files: {:?}",
        dav.files().keys().collect::<Vec<_>>()
    );
    let objects = dav.files();
    let name = objects.keys().find(|n| backup::has_photos(n)).unwrap();
    let (header, bundle) = backup::open(&objects[name], "correct horse battery").unwrap();
    assert!(header.vault.is_some());
    let id = std::str::from_utf8(&bundle.photos[0].1).unwrap();
    assert_eq!(bundle.photos[0].0, "m1.jpg");
    let path = objects
        .keys()
        .find(|k| k.ends_with(&format!("/{id}.nwimg")))
        .unwrap();
    assert!(path.starts_with("images/"));
    let object = &objects[path];
    assert!(!object.windows(photo().len()).any(|w| w == photo()));
    // A previously published flat object must also be reused.
    dav.remove(path);
    dav.put(&format!("{id}.nwimg"), object.clone());
    let checkpoint = dav.requests().len();
    app.press_ready("Back up now")?;
    app.wait_until("second snapshot", Duration::from_secs(30), |_| {
        dav.files().len() == 3
    })?;
    assert!(
        !dav.requests()[checkpoint..]
            .iter()
            .any(|r| r.method == "PUT" && r.path.ends_with(".nwimg"))
    );
    app.press_ready("text:Cloud storage")?;
    app.wait_for("text:Shared photos · 1")?;
    app.answer_dialogs_myself();
    app.press_ready("Review move")?;
    app.wait_until("move preview", Duration::from_secs(30), |s| {
        !s.dialogs().is_empty()
    })?;
    assert!(!dav.files().contains_key(path));
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Move".into()))?;
    app.wait_for("text:Photos organized.")?;
    assert_eq!(dav.files()[path], *object);
    assert!(!dav.files().contains_key(&format!("{id}.nwimg")));
    drop(app);

    // Both snapshots depend on this one image. A truncated download must
    // stop verification before the owner can replace the live journal.
    dav.put(path, object[..object.len() - 1].to_vec());
    let (mut app, _, live) = fresh_with(&dav, "correct horse battery", true);
    let before = stored_meals(live.path());
    std::fs::create_dir_all(photo_dir(live.path())).unwrap();
    let local = photo_dir(live.path()).join("m1.jpg");
    std::fs::write(&local, b"local photo").unwrap();
    check_latest(&mut app, &dav)?;
    wait_for_restore(&mut app, "text:Not a readable NaviWealth backup.")?;
    assert!(!app.shows("id:restore-review"));
    assert_eq!(stored_meals(live.path()), before);
    assert_eq!(std::fs::read(local).unwrap(), b"local photo");
    drop(app);
    dav.put(path, object.clone());

    let (mut app, _, fresh) = fresh_with(&dav, "correct horse battery", false);
    open_backup(&mut app)?;
    app.press_ready("Backup history")?;
    app.wait_for(&format!("id:{name} >> text:/./"))?;
    app.wait_for("text:/^With photos · /")?;
    app.press_ready(&format!("id:{name} >> text:/./"))?;
    confirm_staged(&mut app)?;
    wait_for_restore(&mut app, "text:/^Backup restored/")?;
    assert_eq!(
        std::fs::read(photo_dir(fresh.path()).join("m1.jpg")).unwrap(),
        photo()
    );
    Ok(())
}

#[test]
fn encrypted_backups_exclude_recognition_threads_and_local_write_guards() -> Result<(), String> {
    let dav = Dav::new();
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        backups(&dav, "correct horse battery", Some(today().to_string())),
        None,
    );
    let database = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let private = "private-unconfirmed-transcript-evidence";
    database
        .execute(
            "INSERT INTO capture_drafts(id,created_at_ms,body) VALUES('draft',1,?1)",
            [private],
        )
        .unwrap();
    database
        .execute("INSERT INTO scale_drafts VALUES('session',?1)", [private])
        .unwrap();
    database
        .execute("INSERT INTO weight_revisions VALUES('2026-11-19',42)", [])
        .unwrap();
    open_backup(&mut app)?;
    app.press_ready("Back up now")?;
    app.wait_until("an encrypted backup", Duration::from_secs(30), |_| {
        !dav.files().is_empty()
    })?;
    let (_, encrypted) = dav.files().into_iter().next_back().unwrap();
    let (_, bundle) = backup::open(&encrypted, "correct horse battery").unwrap();
    assert!(
        !bundle
            .database
            .windows(private.len())
            .any(|bytes| bytes == private.as_bytes())
    );
    let copy_path = dir.path().join("exported.sqlite");
    std::fs::write(&copy_path, &bundle.database).unwrap();
    let copy = rusqlite::Connection::open(copy_path).unwrap();
    for table in ["capture_drafts", "scale_drafts", "weight_revisions"] {
        let exported: i64 = copy
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap();
        let original: i64 = database
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(exported, 0, "{table} must stay out of exported backups");
        assert_eq!(original, 1, "backup must preserve the live {table}");
    }
    Ok(())
}

/// A valid database with a photo-backed meal and explicit image bytes.
fn backup_with_photo(dav: &Dav, photos: Vec<(String, Vec<u8>)>) {
    let source = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(source.path()), pasta_today(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(source.path())).unwrap();
    let meal: Meal = serde_json::from_value(stored_meals(source.path())[0].clone()).unwrap();
    let favorite = navi_health::favorite::Favorite::from_meal(&meal, "favorite".into(), 42);
    navi_health::store::save_favorite(&db, &favorite).unwrap();
    db.execute(
        "INSERT INTO attachments(storage_key,media_type) VALUES('m1.jpg','image')",
        [],
    )
    .unwrap();
    for (kind, id) in [("meal", &meal.id), ("favorite", &favorite.id)] {
        db.execute("INSERT INTO record_attachments SELECT ?1,?2,0,id FROM attachments WHERE storage_key='m1.jpg'",[kind,id]).unwrap();
    }
    let schema: u32 = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    drop(db);
    let bundle = Bundle {
        database: std::fs::read(database_in(source.path())).unwrap(),
        photos,
    };
    dav.put(
        "naviwealth-2026-11-19-photos.nwbk",
        backup::seal(&bundle, "correct horse battery", schema, 42).unwrap(),
    );
}

#[test]
fn failed_photo_preparation_preserves_database_and_existing_photos() -> Result<(), String> {
    let dav = Dav::new();
    backup_with_photo(
        &dav,
        vec![("new.jpg".into(), photo()), ("blocked.jpg".into(), photo())],
    );
    let (mut app, _, dir) = fresh_with(&dav, "correct horse battery", true);
    let before = stored_meals(dir.path());
    let previous =
        dir.path()
            .join("safety-v1")
            .join(backup::file_name("2026-11-10", 1_793_000_000_000, true));
    std::fs::create_dir_all(previous.parent().unwrap()).unwrap();
    std::fs::write(&previous, b"previous recovery point").unwrap();
    std::fs::create_dir_all(photo_dir(dir.path()).join("blocked.jpg")).unwrap();
    std::fs::write(photo_dir(dir.path()).join("kept.jpg"), b"kept").unwrap();
    restore_latest(&mut app, &dav)?;
    wait_for_restore(&mut app, "text:The device could not write.")?;
    assert_eq!(stored_meals(dir.path()), before);
    assert_eq!(
        std::fs::read(photo_dir(dir.path()).join("kept.jpg")).unwrap(),
        b"kept"
    );
    assert!(!photo_dir(dir.path()).join("new.jpg").exists());
    assert_eq!(
        std::fs::read(&previous).unwrap(),
        b"previous recovery point"
    );
    assert_eq!(
        std::fs::read_dir(previous.parent().unwrap())
            .unwrap()
            .count(),
        1
    );
    Ok(())
}

#[test]
fn restore_uses_new_references_for_conflicting_photos_and_preserves_local_files()
-> Result<(), String> {
    let dav = Dav::new();
    backup_with_photo(&dav, vec![("m1.jpg".into(), photo())]);
    let dir = tempfile::tempdir().unwrap();
    let mut entries = backups(&dav, "correct horse battery", Some(today().to_string()));
    let mut meals: Value = serde_json::from_str(&pasta_today()[0].1).unwrap();
    meals["files"]["m1"] = json!(["m1.jpg"]);
    entries.push(("fixture.meals".into(), meals.to_string()));
    // The colliding photo belongs to an existing record before startup.
    // An unreferenced file added after startup races the orphan sweep.
    let photos = dir.path().join("photos-v1");
    std::fs::create_dir_all(&photos).unwrap();
    std::fs::write(photos.join("m1.jpg"), b"local photo").unwrap();
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    restore_latest(&mut app, &dav)?;
    wait_for_restore(&mut app, "text:/^Backup restored/")?;
    let restored = stored_meals(dir.path());
    let name = stored_cover(dir.path(), "meal", restored[0]["id"].as_str().unwrap()).unwrap();
    let name = name.as_str();
    assert_ne!(name, "m1.jpg");
    assert_eq!(
        std::fs::read(photo_dir(dir.path()).join(name)).unwrap(),
        photo()
    );
    assert_eq!(
        std::fs::read(photo_dir(dir.path()).join("m1.jpg")).unwrap(),
        b"local photo"
    );
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let favorite = navi_health::store::favorites(&db).unwrap();
    assert_eq!(
        stored_cover(dir.path(), "favorite", &favorite[0].id).as_deref(),
        Some(name)
    );
    drop(db);
    drop(app);
    // Simulate startup reclamation of a photo no longer referenced by the restored DB.
    std::fs::remove_file(photos.join("m1.jpg")).unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        vec![(
            "nw.1.secret.backup-passphrase".into(),
            "correct horse battery".into(),
        )],
        None,
    );
    open_backup(&mut app)?;
    app.press_ready("text:Restore previous state")?;
    confirm_staged(&mut app)?;
    wait_for_restore(&mut app, "text:/^Backup restored/")?;
    assert_eq!(
        stored_cover(
            dir.path(),
            "meal",
            stored_meals(dir.path())[0]["id"].as_str().unwrap()
        )
        .as_deref(),
        Some("m1.jpg")
    );
    assert_eq!(
        std::fs::read(photos.join("m1.jpg")).unwrap(),
        b"local photo"
    );
    assert_eq!(
        std::fs::read_dir(dir.path().join("safety-v1"))
            .unwrap()
            .count(),
        1
    );
    Ok(())
}

#[test]
fn missing_meal_originals_never_resolve_to_local_files() -> Result<(), String> {
    let dav = Dav::new();
    backup_with_photo(&dav, vec![]);
    let (mut app, _, dir) = fresh_with(&dav, "correct horse battery", true);
    check_latest(&mut app, &dav)?;
    wait_for_restore(&mut app, "id:restore-review")?;
    for label in [
        "Photos included: 0",
        "Photos unavailable: 1",
        "Tracking entries",
        "Saved memories",
        "Installed packages",
    ] {
        app.wait_for(&format!("text:{label}"))?;
    }
    let photos = photo_dir(dir.path());
    std::fs::create_dir_all(&photos).unwrap();
    std::fs::write(photos.join("m1.jpg"), b"unrelated").unwrap();
    app.press_ready("text:I understand the data on this phone will be replaced")?;
    app.press_ready("text:Replace and restore")?;
    wait_for_restore(&mut app, "text:/^Backup restored/")?;
    let meals = stored_meals(dir.path());
    let name = stored_cover(dir.path(), "meal", meals[0]["id"].as_str().unwrap()).unwrap();
    let name = name.as_str();
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        stored_cover(
            dir.path(),
            "favorite",
            &navi_health::store::favorites(&db).unwrap()[0].id
        )
        .as_deref(),
        Some(name)
    );
    assert!(!photos.join(name).exists());
    assert_eq!(std::fs::read(photos.join("m1.jpg")).unwrap(), b"unrelated");
    app.press_ready("Back up now")?;
    wait_for_restore(&mut app, "text:/Photos unavailable: 1/")?;
    Ok(())
}

#[test]
fn unreadable_photo_aborts_manual_backup_before_upload() -> Result<(), String> {
    let dav = Dav::new();
    let dir = tempfile::tempdir().unwrap();
    let mut entries = backups(&dav, "correct horse battery", Some(today().to_string()));
    let mut meals: Value = serde_json::from_str(&pasta_today()[0].1).unwrap();
    meals["files"]["m1"] = json!(["blocked.jpg"]);
    entries.push(("fixture.meals".into(), meals.to_string()));
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    open_backup(&mut app)?;
    std::fs::create_dir_all(photo_dir(dir.path()).join("blocked.jpg")).unwrap();
    app.press_ready("Back up now")?;
    wait_for_restore(
        &mut app,
        "text:/Could not read a photo. No backup was created/",
    )?;
    assert!(dav.files().is_empty());
    Ok(())
}

#[test]
fn rejected_database_dry_run_never_prepares_or_overwrites_photos() -> Result<(), String> {
    let dav = Dav::new();
    backup_with_photo(&dav, vec![("m1.jpg".into(), photo())]);
    let (mut app, _, dir) = fresh_with(&dav, "correct horse battery", true);
    let before = stored_meals(dir.path());
    std::fs::create_dir_all(photo_dir(dir.path())).unwrap();
    std::fs::write(photo_dir(dir.path()).join("m1.jpg"), b"kept").unwrap();
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch("CREATE TRIGGER reject_restore BEFORE INSERT ON meals BEGIN SELECT RAISE(ABORT,'device cannot write'); END;").unwrap();
    check_latest(&mut app, &dav)?;
    wait_for_restore(&mut app, "text:Not a readable NaviWealth backup.")?;
    assert_eq!(stored_meals(dir.path()), before);
    assert_eq!(
        std::fs::read(photo_dir(dir.path()).join("m1.jpg")).unwrap(),
        b"kept"
    );
    assert_eq!(std::fs::read_dir(photo_dir(dir.path())).unwrap().count(), 1);
    Ok(())
}

#[cfg(unix)]
#[test]
fn archive_requires_confirmation_and_a_verified_original_before_releasing_space()
-> Result<(), String> {
    let dav = Dav::new();
    let dir = tempfile::tempdir().unwrap();
    let mut entries = backups(&dav, "correct horse battery", Some(today().to_string()));
    let mut meals: Value = serde_json::from_str(&pasta_today()[0].1).unwrap();
    meals["files"]["m1"] = json!(["meal.png"]);
    entries.push(("fixture.meals".into(), meals.to_string()));
    let (app, storage) = start_in(Some(dir.path()), entries, None);
    drop(app);
    let folder = photo_dir(dir.path());
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("meal.png");
    let pixels = image::RgbImage::from_fn(960, 720, |x, y| {
        image::Rgb([(x * y) as u8, (x + y) as u8, (x ^ y) as u8])
    });
    let mut png = std::io::Cursor::new(Vec::new());
    pixels.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let bytes = png.into_inner();
    std::fs::write(&path, &bytes).unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    open_backup(&mut app)?;
    app.press_ready("text:Manage storage")?;
    app.wait_for_within("label:/^All photos, /", Duration::from_secs(15))?;
    app.wait_for_gone("text:/^Analyzing photos/", Duration::from_secs(15))?;
    assert!(!app.shows("text:Archive photos unused for"));
    app.press_ready("label:/^All photos, /")?;
    app.press_ready("id:storage-thumbnail")?;
    app.wait_for("text:Tomato pasta")?;
    app.answer_dialogs_myself();
    app.press_ready("text:Archive to WebDAV")?;
    app.wait_until("review estimated savings", Duration::from_secs(15), |s| {
        !s.dialogs().is_empty()
    })?;
    assert!(dav.files().is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Archive".into()))?;
    app.wait_for_within("text:/^Archived 1 photo/", Duration::from_secs(30))?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Download all originals")?;
    assert!(std::fs::metadata(&path).unwrap().len() < bytes.len() as u64);
    let objects = dav.files();
    let image_path = objects.keys().find(|n| n.ends_with(".nwimg")).unwrap();
    let name = image_path.rsplit('/').next().unwrap();
    dav.put(name, objects[image_path].clone());
    dav.remove(image_path);
    let preview = std::fs::read(&path).unwrap();

    // A portable export must contain the original, not the preview or an ID.
    app.press_ready("label:Back")?;
    app.call_fake(
        "nsh-extra/share",
        "answer",
        &[json!({"action": "shared", "target": "Files"})],
    )?;
    app.on_dialog(|_| {
        nsh_testing::DialogAnswer::Press("Include record and conversation photos".into())
    });
    app.press_ready("Export backup file")?;
    app.wait_for_within("text:Backup file exported", Duration::from_secs(30))?;
    let shares = app.call_fake("nsh-extra/share", "shares", &[])?;
    let file = std::fs::read(shares[0]["files"][0].as_str().unwrap()).unwrap();
    let (header, bundle) = backup::open(&file, "correct horse battery").unwrap();
    assert!(header.vault.is_none());
    assert_eq!(bundle.photos[0].1, bytes);

    // Even if the snapshot goes missing, this phone's archive still owns
    // the remote original. The remaining backup carries no image links.
    dav.remove(objects.keys().find(|n| n.ends_with(".nwbk")).unwrap());
    let stamp = 1_797_000_000_000;
    dav.put(
        &backup::file_name("2026-12-11", stamp, false),
        backup::seal(
            &only(bundle.database),
            "correct horse battery",
            header.schema,
            stamp,
        )
        .unwrap(),
    );
    app.press_ready("text:Cloud storage")?;
    app.press_ready("Preview cleanup")?;
    app.wait_for_within("text:Nothing to clean up.", Duration::from_secs(30))?;
    assert!(dav.files().contains_key(name));
    app.press_ready("label:Back")?;
    app.press_ready("text:Manage storage")?;
    app.wait_for("text:Download all originals")?;
    dav.put(name, b"damaged".to_vec());
    app.press_ready("text:Download all originals")?;
    app.wait_for_within(
        "text:Not a readable NaviWealth backup.",
        Duration::from_secs(30),
    )?;
    assert_eq!(std::fs::read(&path).unwrap(), preview);
    dav.put(name, objects[image_path].clone());
    app.press_ready("text:Retry")?;
    app.wait_until("rehydrated photo", Duration::from_secs(30), |_| {
        std::fs::metadata(&path).is_ok_and(|m| m.len() == bytes.len() as u64)
    })?;
    assert_eq!(std::fs::read(&path).unwrap(), bytes);

    // Once rehydrated, only the authenticated orphan can be reclaimed.
    let foreign = format!("{}.nwimg", "A".repeat(43));
    dav.put(&foreign, vec![7; 120]);
    app.press_ready("label:Back")?;
    app.press_ready("text:Cloud storage")?;
    app.answer_dialogs_myself();
    let prior = app.screen().dialogs().len();
    app.press_ready("Preview cleanup")?;
    app.wait_until("orphan review", Duration::from_secs(30), |s| {
        s.dialogs().len() > prior
    })?;
    assert!(dav.files().contains_key(name));
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Delete".into()))?;
    app.wait_for("text:Cleanup complete.")?;
    assert!(!dav.files().contains_key(name));
    assert!(dav.files().contains_key(&foreign));
    assert_eq!(std::fs::read(path).unwrap(), bytes);
    Ok(())
}

#[cfg(unix)]
#[test]
fn archive_respects_latest_reference_and_retries_only_corrupt_downloads() -> Result<(), String> {
    let dav = Dav::new();
    let dir = tempfile::tempdir().unwrap();
    let mut entries = backups(&dav, "correct horse battery", Some(today().to_string()));
    let mut fixture: Value = serde_json::from_str(&pasta_today()[0].1).unwrap();
    let base = fixture["meals"][0].clone();
    let meals = (0..4)
        .map(|i| {
            let mut m = base.clone();
            m["id"] = json!(format!("m{i}"));
            m["day"] = json!(today().plus_days(if i == 3 { -3 } else { -100 }));
            fixture["files"][format!("m{i}")] = json!([format!("{}.png", i.min(2))]);
            m
        })
        .collect::<Vec<_>>();
    fixture["meals"] = json!(meals);
    entries.push(("fixture.meals".into(), fixture.to_string()));
    let (app, storage) = start_in(Some(dir.path()), entries, None);
    drop(app);
    let folder = photo_dir(dir.path());
    std::fs::create_dir_all(&folder).unwrap();
    let mut originals = vec![];
    for i in 0..3 {
        let pixels = image::RgbImage::from_fn(600, 500, |x, y| {
            image::Rgb([(x * y + i) as u8, (x + y) as u8, (x ^ y) as u8])
        });
        let mut png = std::io::Cursor::new(Vec::new());
        pixels.write_to(&mut png, image::ImageFormat::Png).unwrap();
        originals.push(png.into_inner());
        std::fs::write(folder.join(format!("{i}.png")), originals.last().unwrap()).unwrap();
    }
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    open_backup(&mut app)?;
    app.press_ready("text:Manage storage")?;
    app.wait_for_within("text:/^2 photos · Save about/", Duration::from_secs(25))?;
    app.answer_dialogs_myself();
    app.press_ready("text:Archive older photos")?;
    app.wait_until("confirm archive", Duration::from_secs(5), |s| {
        !s.dialogs().is_empty()
    })?;
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Archive".into()))?;
    app.wait_for_within("text:/^Archived 2 photos/", Duration::from_secs(45))?;
    assert_eq!(std::fs::read(folder.join("2.png")).unwrap(), originals[2]);
    let preview = folder.join("0.png");
    let object = std::fs::read_link(&preview).unwrap();
    let name = format!("{}.nwimg", object.file_stem().unwrap().to_str().unwrap());
    let name = dav
        .files()
        .into_keys()
        .find(|p| p.ends_with(&name))
        .unwrap();
    let original = dav.files()[&name].clone();
    dav.put(&name, b"invalid".to_vec());
    app.press_ready("text:Download all originals")?;
    app.wait_until("confirm download", Duration::from_secs(5), |s| {
        !s.dialogs().is_empty()
    })?;
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Download".into()))?;
    app.wait_for_within("text:Retry", Duration::from_secs(30))?;
    assert_eq!(std::fs::read(folder.join("1.png")).unwrap(), originals[1]);
    assert_eq!(std::fs::read_link(&preview).unwrap(), object);
    dav.put(&name, original);
    let before = dav.requests().len();
    app.press_ready("text:Retry")?;
    app.wait_for_within("text:Downloaded 1 photo", Duration::from_secs(30))?;
    assert_eq!(std::fs::read(preview).unwrap(), originals[0]);
    assert_eq!(dav.requests().len(), before + 1);
    Ok(())
}

#[test]
fn photo_library_opens_the_linked_weight_and_its_photos() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,66,1)",
        [today().to_string()],
    )
    .unwrap();
    db.execute_batch(
        "
        INSERT INTO attachments(storage_key,media_type) VALUES('scale.jpg','image');
        INSERT INTO record_attachments SELECT 'weight',w.day,0,a.id FROM weights w
            CROSS JOIN attachments a WHERE a.storage_key='scale.jpg';
    ",
    )
    .unwrap();
    let folder = photo_dir(dir.path());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("scale.jpg"), photo()).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.type_ready("id:settings-search", "photos")?;
    app.press_ready("text:Photo library")?;
    app.press_ready("id:storage-thumbnail")?;
    app.press_ready(&format!("text:Weight · {}", today()))?;
    app.wait_for("task-sheet >> label:Photo 1/1")?;
    app.wait_for("task-sheet >> label:Edit photos")?;
    Ok(())
}

#[test]
fn photo_search_loads_the_library_and_keeps_selection_across_estimate_batches() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let mut fixture: Value = serde_json::from_str(&pasta_today()[0].1).unwrap();
    let base = fixture["meals"][0].clone();
    let meals = (0..40)
        .map(|i| {
            let mut m = base.clone();
            m["id"] = json!(format!("m{i}"));
            fixture["files"][format!("m{i}")] = json!([format!("p{i}.png")]);
            m
        })
        .collect::<Vec<_>>();
    fixture["meals"] = json!(meals);
    let (app, storage) = start_in(
        Some(dir.path()),
        vec![("fixture.meals".into(), fixture.to_string())],
        None,
    );
    drop(app);
    let folder = photo_dir(dir.path());
    std::fs::create_dir_all(&folder).unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(800, 600)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    for i in 0..40 {
        std::fs::write(folder.join(format!("p{i}.png")), png.get_ref()).unwrap();
    }
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Settings")?;
    app.type_ready("id:settings-search", "photos")?;
    app.press_ready("text:Photo library")?;
    app.wait_for("text:/^40 photos/")?;
    let first = "id:storage-thumbnail >> nth=0";
    app.wait_for(first)?;
    app.long_press(first)?;
    app.wait_for("text:Selected 1")?;
    app.press_ready(first)?;
    app.wait_for("text:Selected 0")?;
    app.press_ready("text:Select all")?;
    app.wait_for("text:Selected 40")?;
    app.wait_for_gone("text:/^Analyzing photos/", Duration::from_secs(30))?;
    app.wait_for("text:Selected 40")?;
    let cache = folder.parent().unwrap().join("photo-estimates-v1.json");
    let estimates: Value = serde_json::from_slice(&std::fs::read(cache).unwrap()).unwrap();
    let entries = estimates.as_object().unwrap();
    assert_eq!(entries.len(), 40);
    assert!(entries.values().all(|v| v[2] == json!([0, null])));
    Ok(())
}

#[test]
fn settings_search_reaches_older_snapshots_without_downloading_them() -> Result<(), String> {
    let dav = Dav::new();
    for day in 1..=23 {
        dav.put(&format!("naviwealth-2026-11-{day:02}.nwbk"), vec![1; 1000]);
    }
    let (mut app, _) = start(
        backups(&dav, "correct horse battery", Some(today().to_string())),
        None,
    );
    app.press_ready("label:Settings")?;
    app.type_ready("id:settings-search", "webdav history")?;
    app.press_ready("text:Backup history")?;
    app.press_ready("text:Show more")?;
    app.wait_for("id:naviwealth-2026-11-01.nwbk")?;
    assert!(!dav.requests().iter().any(|r| r.method == "GET"));
    Ok(())
}

#[test]
fn cloud_cleanup_keeps_the_latest_photo_backup_and_rechecks_the_reviewed_folder()
-> Result<(), String> {
    let dav = Dav::new();
    let key = "correct horse battery";
    let files: Vec<_> = (0..9)
        .map(|i| {
            let stamp = 1_797_000_000_000 + i;
            let mut data = only(vec![7; 100]);
            if i == 1 {
                data.photos.push(("m.jpg".into(), photo().to_vec()));
            }
            let name = backup::file_name("2026-12-11", stamp, i == 1);
            let path = if i < 2 {
                name
            } else {
                format!("backups/{name}")
            };
            dav.put(&path, backup::seal(&data, key, 1, stamp).unwrap());
            path
        })
        .collect();
    dav.put("notes.txt", vec![99]);
    let (mut app, _, _dir) = fresh_with(&dav, key, false);
    open_backup(&mut app)?;
    app.press_ready("text:Cloud storage")?;
    app.wait_for("text:Backups · 9")?;
    assert!(!dav.requests().iter().any(|r| r.method == "GET"));
    app.answer_dialogs_myself();
    app.press_ready("text:Last 7")?;
    let preview = |app: &mut Headless| -> Result<(), String> {
        let prior = app.screen().dialogs().len();
        app.press_ready("Preview cleanup")?;
        app.wait_until("cleanup preview", Duration::from_secs(60), |s| {
            s.dialogs().len() > prior
        })?;
        assert!(!dav.requests().iter().any(|r| r.method == "DELETE"));
        Ok(())
    };
    preview(&mut app)?;
    let stale = "naviwealth-other.nwbk";
    dav.put(stale, vec![0]);
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Delete".into()))?;
    app.wait_for("text:/^Could not verify the folder/")?;
    assert_eq!(dav.files().len(), 11);
    dav.remove(stale);
    preview(&mut app)?;
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Delete".into()))?;
    app.wait_for("text:Cleanup complete.")?;
    app.wait_for("text:Backups · 8")?;
    let remaining = dav.files();
    assert!(!remaining.contains_key(&files[0]));
    assert!(files[1..].iter().all(|f| remaining.contains_key(f)));
    assert_eq!(remaining["notes.txt"], [99]);
    Ok(())
}
