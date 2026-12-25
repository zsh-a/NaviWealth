//! Backup files on the device: export through the share sheet or a save
//! dialog, and restore from a picked file without any WebDAV folder.
mod common;

use common::*;
use naviwealth_app::infrastructure::backup::{bundle::Bundle, format as backup};

const PASSPHRASE: &str = "correct horse battery";
const KEPT: &str = "nw.1.secret.backup-passphrase";
const SHARE: &str = "nsh-extra/share";

// The desktop picker below bypasses the Android host channel entirely.
#[test]
fn android_backup_file_handlers_are_granted_in_the_compiled_bundle() {
    use nsh_core::access::{Access, Capabilities};

    let fixture: Value = serde_json::from_str(include_str!("fixtures/mixed-app.json")).unwrap();
    let access = Access {
        declared: Capabilities::from_json(&fixture["capabilities"]).unwrap(),
        granted: None,
    };
    for method in ["storage.pickBackup", "storage.exportCache"] {
        assert!(access.allows_host(method), "missing host grant: {method}");
    }
}

fn start_backup(dir: &Path, entries: Vec<(String, String)>) -> (Headless, Arc<MemoryStorage>) {
    start_in(Some(dir), entries, None)
}

fn open_backup(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Storage & backup, /")?;
    app.wait_for("Export backup file")
}

fn kept(passphrase: &str) -> Vec<(String, String)> {
    vec![(KEPT.into(), passphrase.into())]
}

fn pick_backup(app: &mut Headless, bytes: Vec<u8>) {
    app.on_pick(move |request| {
        assert!(matches!(request, nsh_core::picker::Pick::Files(_)));
        vec![PickedFile::new(
            "naviwealth.nwbk",
            "application/octet-stream",
            ImageData::new(bytes.clone()),
        )]
    });
}

/// Waits for work that ends without anything new on screen.
fn eventually(what: &str, mut done: impl FnMut() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("{what} did not happen");
}

fn last_export(storage: &MemoryStorage) -> Option<i64> {
    let kept: Value = serde_json::from_str(storage.entries().get("nw.1.backup")?).ok()?;
    kept["last_export_ms"].as_i64()
}

fn exports(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = std::fs::read_dir(dir.join("exports"))
        .map(|entries| entries.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    files
}

#[test]
fn a_shared_backup_file_restores_on_a_fresh_install_without_webdav() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut entries = pasta_today();
    entries.extend(kept(PASSPHRASE));
    let (mut app, storage) = start_backup(dir.path(), entries);
    app.call_fake(
        SHARE,
        "answer",
        &[json!({"action": "shared", "target": "Files"})],
    )?;
    open_backup(&mut app)?;
    app.wait_for("label:Export backup file, Never")?;
    app.on_dialog(|_| {
        nsh_testing::DialogAnswer::Press("Include record and conversation photos".into())
    });
    app.press_ready("Export backup file")?;
    app.wait_for("text:Backup file exported")?;

    let shares = app.call_fake(SHARE, "shares", &[])?;
    let shares = shares.as_array().unwrap();
    assert_eq!(shares.len(), 1);
    let path = PathBuf::from(shares[0]["files"][0].as_str().unwrap());
    assert_eq!(exports(dir.path()), vec![path.clone()]);
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(shares[0]["title"].as_str(), Some(name.as_str()));
    assert!(name.starts_with(&format!("naviwealth-{}-", today())));
    let file = std::fs::read(&path).unwrap();
    assert!(file.starts_with(b"NWBK"));
    assert!(
        !file
            .windows(b"Tomato pasta".len())
            .any(|w| w == b"Tomato pasta")
    );
    backup::open(&file, PASSPHRASE).expect("the kept passphrase opens it");
    assert!(storage.entries()["nw.1.backup"].contains("last_export_ms"));
    app.wait_for("text:/^Last exported: /")?;
    // The settings row says when, with automatic backups off.
    app.press_ready("label:Back")?;
    app.wait_for("label:/^Storage & backup, Last exported: /")?;
    drop(app);

    // A fresh install: no WebDAV, no kept passphrase.
    let fresh = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(fresh.path()), Vec::new(), None);
    app.wait_for("text:Start with your first record")?;
    open_backup(&mut app)?;
    pick_backup(&mut app, file);
    app.press_ready("Restore from file…")?;
    app.type_ready("label:Restore passphrase", PASSPHRASE)?;
    app.press_ready("text:Verify backup")?;
    app.wait_for_within("id:restore-review", Duration::from_secs(30))?;
    assert!(stored_meals(fresh.path()).is_empty());
    assert!(
        !storage.entries().contains_key(KEPT),
        "verification never changes preferences"
    );
    assert!(!app.screen().enabled("text:Replace and restore")?);
    app.press_ready("text:I understand the data on this phone will be replaced")?;
    app.press_ready("text:Replace and restore")?;
    app.wait_for_within("text:/^Backup restored/", Duration::from_secs(30))?;
    assert_eq!(stored_meals(fresh.path()).len(), 1);
    assert!(
        !storage.entries().contains_key(KEPT),
        "restore itself is not a preference change"
    );
    app.press_ready("label:/^Backup passphrase, /")?;
    app.type_ready("label:Backup passphrase", PASSPHRASE)?;
    app.type_ready("label:Confirm backup passphrase", PASSPHRASE)?;
    app.press_ready("text:Save passphrase")?;
    app.wait_for("text:Backup passphrase saved")?;
    assert_eq!(storage.entries()[KEPT], PASSPHRASE);
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("Tomato pasta")?;
    Ok(())
}

#[test]
fn without_a_saved_passphrase_export_is_blocked_and_restore_requires_a_key() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_backup(dir.path(), pasta_today());
    app.call_fake(SHARE, "answer", &[json!({"action":"shared"})])?;
    open_backup(&mut app)?;
    app.press_ready("Export backup file")?;
    app.wait_for("label:Backup passphrase")?;
    assert!(!app.screen().enabled("text:Save passphrase")?);
    app.press_ready("label:Back")?;
    pick_backup(&mut app, b"plain bytes".to_vec());
    app.press_ready("Restore from file…")?;
    app.type_ready("label:Restore passphrase", "short")?;
    app.press_ready("text:Verify backup")?;
    app.wait_for("text:Enter a backup passphrase of at least 8 characters.")?;
    assert_eq!(app.call_fake(SHARE, "shares", &[])?, json!([]));
    assert!(exports(dir.path()).is_empty());
    assert!(!storage.entries().contains_key(KEPT));
    Ok(())
}

#[test]
fn a_wrong_passphrase_or_malformed_file_keeps_current_records() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut entries = pasta_today();
    entries.extend(kept("another passphrase"));
    let (mut app, storage) = start_in(Some(dir.path()), entries, None);
    let before = stored_meals(dir.path());
    assert_eq!(before.len(), 1);
    open_backup(&mut app)?;

    let bundle = Bundle {
        database: b"not a database".to_vec(),
        photos: Vec::new(),
    };
    let other = backup::seal(&bundle, PASSPHRASE, 1, 42).unwrap();
    pick_backup(&mut app, other);
    app.press_ready("Restore from file…")?;
    app.press_ready("text:Verify backup")?;
    app.wait_for("text:Wrong passphrase, or the backup was changed.")?;
    assert_eq!(stored_meals(dir.path()), before);
    app.press_ready("task-sheet >> label:Close")?;

    pick_backup(&mut app, b"plain bytes".to_vec());
    app.press_ready("Restore from file…")?;
    app.press_ready("text:Verify backup")?;
    app.wait_for("text:Not a readable NaviWealth backup.")?;
    assert_eq!(stored_meals(dir.path()), before);
    app.press_ready("task-sheet >> label:Close")?;

    pick_backup(&mut app, b"NWBK\x02\x00\x00\x00\x00".to_vec());
    app.press_ready("Restore from file…")?;
    app.press_ready("text:Verify backup")?;
    app.wait_for("text:/^Keep this file. Use the offline backup converter/")?;
    assert_eq!(stored_meals(dir.path()), before);
    app.press_ready("task-sheet >> label:Close")?;

    // The right passphrase typed for one file never replaces the kept one,
    // and an unreadable database inside still changes nothing.
    let sealed = backup::seal(&bundle, PASSPHRASE, 1, 42).unwrap();
    pick_backup(&mut app, sealed);
    app.press_ready("Restore from file…")?;
    app.type_ready("label:Restore passphrase", PASSPHRASE)?;
    app.press_ready("text:Verify backup")?;
    app.wait_for("text:Not a readable NaviWealth backup.")?;
    assert_eq!(stored_meals(dir.path()), before);
    assert_eq!(storage.entries()[KEPT], "another passphrase");
    Ok(())
}

#[test]
fn a_new_passphrase_needs_matching_confirmation_and_explicit_save() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut entries = pasta_today();
    entries.extend(kept(PASSPHRASE));
    let (mut app, storage) = start_backup(dir.path(), entries);
    open_backup(&mut app)?;
    let new_key = "new backup passphrase";
    app.press_ready("label:/^Backup passphrase, /")?;
    app.type_ready("label:Backup passphrase", new_key)?;
    app.type_ready("label:Confirm backup passphrase", "different passphrase")?;
    app.wait_for("text:The passphrases do not match.")?;
    assert!(!app.screen().enabled("text:Save passphrase")?);
    assert_eq!(storage.entries()[KEPT], PASSPHRASE);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Discard".into()));
    app.press_ready("label:Back")?;
    app.call_fake(SHARE, "answer", &[json!({"action":"shared"})])?;
    app.on_dialog(|_| {
        nsh_testing::DialogAnswer::Press("Include record and conversation photos".into())
    });
    app.press_ready("Export backup file")?;
    app.wait_for("text:Backup file exported")?;
    let bytes = std::fs::read(&exports(dir.path())[0]).unwrap();
    assert!(backup::open(&bytes, PASSPHRASE).is_ok());
    assert_eq!(
        backup::open(&bytes, new_key),
        Err(naviwealth_app::infrastructure::backup::format::BackupError::WrongPassphrase)
    );
    app.press_ready("label:/^Backup passphrase, /")?;
    app.type_ready("label:Backup passphrase", new_key)?;
    app.type_ready("label:Confirm backup passphrase", new_key)?;
    app.press_ready("text:Save passphrase")?;
    app.wait_for("text:Backup passphrase saved")?;
    assert_eq!(storage.entries()[KEPT], new_key);
    Ok(())
}

#[test]
fn backing_out_of_unsaved_backup_credentials_keeps_the_saved_passphrase() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_backup(dir.path(), kept(PASSPHRASE));
    open_backup(&mut app)?;
    app.press_ready("label:/^Backup passphrase, /")?;
    app.type_ready("label:Backup passphrase", "unsaved changed passphrase")?;
    app.on_dialog(|dialog| {
        assert_eq!(dialog.title.as_deref(), Some("Discard unsaved changes?"));
        nsh_testing::DialogAnswer::Press("Keep editing".into())
    });
    app.back()?;
    app.wait_for("text:Save passphrase")?;
    assert_eq!(storage.entries()[KEPT], PASSPHRASE);
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Discard".into()));
    app.press_ready("label:Back")?;
    app.wait_for("label:/^Backup passphrase, /")?;
    assert_eq!(storage.entries()[KEPT], PASSPHRASE);
    app.press_ready("label:/^WebDAV folder, /")?;
    app.type_ready("label:WebDAV folder", "https://example.test/dav/")?;
    app.back()?;
    app.wait_for("label:/^WebDAV folder, /")?;
    assert!(!storage.entries().contains_key("nw.1.backup"));
    Ok(())
}

#[test]
fn desktops_save_a_copy_and_only_the_newest_export_stays() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let saved = dir.path().join("saved.nwbk");
    let mut entries = pasta_today();
    entries.extend(kept(PASSPHRASE));
    let (mut app, storage) = start_backup(dir.path(), entries);
    app.on_save_dialog(Some(saved.clone()))?;
    open_backup(&mut app)?;
    app.on_dialog(|_| {
        nsh_testing::DialogAnswer::Press("Include record and conversation photos".into())
    });
    app.press_ready("Export backup file")?;
    app.wait_for("text:Backup file exported")?;
    let first = exports(dir.path());
    assert_eq!(first.len(), 1);
    assert_eq!(
        std::fs::read(&saved).unwrap(),
        std::fs::read(&first[0]).unwrap()
    );
    // The same day, a moment later: a new name replaces the old file.
    std::thread::sleep(Duration::from_millis(5));
    let exported_at = last_export(&storage).expect("the saved copy counts");
    app.on_save_dialog(None)?;
    app.on_dialog(|_| {
        nsh_testing::DialogAnswer::Press("Include record and conversation photos".into())
    });
    app.press_ready("Export backup file")?;
    eventually("the second export replaces the first", || {
        let current = exports(dir.path());
        current.len() == 1 && current != first
    });
    let second = exports(dir.path());
    assert_eq!(second.len(), 1);
    // Cancelling the dialog is no export and no failure.
    std::thread::sleep(Duration::from_millis(100));
    assert!(!app.shows("text:The device could not write."));
    assert_eq!(last_export(&storage), Some(exported_at));
    Ok(())
}

#[test]
fn a_dismissed_share_sheet_is_not_an_export() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut entries = pasta_today();
    entries.extend(kept(PASSPHRASE));
    let (mut app, storage) = start_backup(dir.path(), entries);
    app.call_fake(SHARE, "answer", &[json!({"action": "dismissed"})])?;
    open_backup(&mut app)?;
    app.on_dialog(|_| {
        nsh_testing::DialogAnswer::Press("Include record and conversation photos".into())
    });
    app.press_ready("Export backup file")?;
    eventually("the share sheet", || {
        app.call_fake(SHARE, "shares", &[])
            .unwrap()
            .as_array()
            .unwrap()
            .len()
            == 1
    });
    app.wait_for("label:Export backup file, Never")?;
    let shares = app.call_fake(SHARE, "shares", &[])?;
    assert_eq!(shares.as_array().unwrap().len(), 1);
    assert!(!app.shows("text:Backup file exported"));
    assert_eq!(last_export(&storage), None);
    Ok(())
}

#[test]
fn damaged_code_does_not_block_export_restore_or_reviewed_reinstallation() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_backup(dir.path(), kept(PASSPHRASE));
    open_backup(&mut app)?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch(
        r#"
        INSERT INTO ext_packages VALUES('export-gate','invalid-package');
        INSERT INTO ext_state VALUES('export-gate',1);
        INSERT INTO ext_grants VALUES('export-gate','read-finance',1);
        INSERT INTO ext_storage VALUES('export-gate','{"kept":42}');
    "#,
    )
    .unwrap();
    app.call_fake(
        SHARE,
        "answer",
        &[json!({"action":"shared","target":"Files"})],
    )?;
    app.on_dialog(|_| {
        nsh_testing::DialogAnswer::Press("Include record and conversation photos".into())
    });
    app.press_ready("Export backup file")?;
    app.wait_for("text:Backup file exported")?;
    let file = std::fs::read(&exports(dir.path())[0]).unwrap();
    let count =
        |c: &rusqlite::Connection, sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    let packages = "SELECT count(*) FROM ext_packages WHERE ext='export-gate'";
    let grants = "SELECT count(*) FROM ext_grants WHERE ext='export-gate' AND granted=1";
    let retained = "SELECT json_extract(body,'$.kept') FROM ext_storage WHERE ext='export-gate'";
    assert_eq!(count(&db, packages), 1, "export only repairs its copy");
    drop(app);
    let (mut app, _) = start_backup(dir.path(), Vec::new());
    app.wait_for("label:Settings")?;
    assert_eq!(count(&db, packages), 0);
    assert_eq!(count(&db, grants), 0);
    assert_eq!(count(&db, retained), 42);
    drop(app);

    let fresh = tempfile::tempdir().unwrap();
    let (mut app, _) = start_backup(fresh.path(), Vec::new());
    open_backup(&mut app)?;
    pick_backup(&mut app, file);
    app.press_ready("Restore from file…")?;
    app.type_ready("label:Restore passphrase", PASSPHRASE)?;
    app.press_ready("text:Verify backup")?;
    app.wait_for_within("id:restore-review", Duration::from_secs(30))?;
    app.press_ready("text:I understand the data on this phone will be replaced")?;
    app.press_ready("text:Replace and restore")?;
    app.wait_for_within("text:/^Backup restored/", Duration::from_secs(30))?;
    let restored = rusqlite::Connection::open(database_in(fresh.path())).unwrap();
    assert_eq!(count(&restored, packages), 0);
    assert_eq!(count(&restored, grants), 0);
    assert_eq!(count(&restored, retained), 42);
    drop(app);
    let (mut app, _) = start_backup(fresh.path(), Vec::new());
    app.open_extension_manager()?;
    let source = json!({"manifest":{"id":"export-gate","name":"Backup gate","version":"1.0.0","api":"4","slots":["today-cards"]},"script":"export function Contribution(){return null;}"});
    pick_extension_source(&mut app, "gate.nshpkg", source.to_string().as_bytes());
    app.press_ready("Import from file")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Backup gate")?;
    assert_eq!(count(&restored, packages), 1);
    assert_eq!(count(&restored, grants), 0);
    assert_eq!(count(&restored, retained), 42);
    Ok(())
}

#[test]
fn settings_follow_the_chosen_restore_and_the_safety_copy_without_secrets() -> Result<(), String> {
    let source = tempfile::tempdir().unwrap();
    let mut settings = model_settings(json!({
        "provider":"open_ai_compatible", "base_url":"https://model.example.test/v1",
        "model":"example", "context_window":262144
    }));
    settings["theme"] = json!("jade");
    settings["height_cm"] = json!(170);
    settings["scale_algorithm"] = json!("wu2015");
    settings["goal_kcal"] = json!(1850.0);
    settings["photo_detail"] = json!(true);
    settings["price_mode"] = json!("week");
    settings["backup"] = json!({"paused":true,"images":true,"url":"https://files.example.test/backup", "username":"owner"});
    let mut entries = kept(PASSPHRASE);
    entries.push(("fixture.settings".into(), settings.to_string()));
    entries.push((FIRST_SLOT.into(), "synthetic-private-key".into()));
    let (mut app, _) = start_backup(source.path(), entries);
    app.call_fake(SHARE, "answer", &[json!({"action":"shared"})])?;
    open_backup(&mut app)?;
    app.on_dialog(|_| {
        nsh_testing::DialogAnswer::Press("Include record and conversation photos".into())
    });
    app.press_ready("Export backup file")?;
    app.wait_for("text:Backup file exported")?;
    let file = std::fs::read(&exports(source.path())[0]).unwrap();
    drop(app);
    let (_, bundle) = backup::open(&file, PASSPHRASE).unwrap();
    for secret in ["synthetic-private-key", "credential_revision", PASSPHRASE] {
        assert!(
            !bundle
                .database
                .windows(secret.len())
                .any(|w| w == secret.as_bytes())
        );
    }

    let target = tempfile::tempdir().unwrap();
    let mut local = kept(PASSPHRASE);
    local.push((
        "fixture.settings".into(),
        json!({"height_cm":183}).to_string(),
    ));
    let (mut app, storage) = start_backup(target.path(), local);
    open_backup(&mut app)?;
    for restore in [false, true] {
        pick_backup(&mut app, file.clone());
        app.press_ready("Restore from file…")?;
        app.press_ready("text:Verify backup")?;
        app.wait_for_within("id:restore-review", Duration::from_secs(30))?;
        app.wait_for("text:Model profiles")?;
        if !restore {
            app.press_ready("text:Restore personal settings")?;
            app.wait_for("text:/^Keep this phone/")?;
        }
        assert_eq!(saved_preferences(target.path())["height_cm"], 183);
        app.press_ready("text:I understand the data on this phone will be replaced")?;
        app.press_ready("text:Replace and restore")?;
        app.wait_for_within("text:/^Backup restored/", Duration::from_secs(30))?;
        if !restore {
            assert_eq!(saved_preferences(target.path())["height_cm"], 183);
            app.wait_for_gone("id:restore-review", GONE)?;
        }
    }
    let restored = saved_preferences(target.path());
    for field in [
        "height_cm",
        "theme",
        "photo_detail",
        "scale_algorithm",
        "price_mode",
        "backup",
        "goal_kcal",
        "active_model",
    ] {
        assert_eq!(restored[field], settings[field], "{field}");
    }
    let profile = &restored["models"][0];
    assert_eq!(profile["account"], settings["models"][0]["account"]);
    assert_eq!(profile["needs_key"], true);
    assert!(profile.get("credential_revision").is_none());
    assert!(!storage.entries().contains_key(FIRST_SLOT));
    app.wait_for("text:Complete model credentials")?;
    app.wait_for("text:Reconnect WebDAV")?;
    app.press_ready("text:Restore previous state")?;
    app.press_ready("text:Verify backup")?;
    app.wait_for_within("id:restore-review", Duration::from_secs(30))?;
    app.press_ready("text:I understand the data on this phone will be replaced")?;
    app.press_ready("text:Replace and restore")?;
    app.wait_for_within("text:/^Backup restored/", Duration::from_secs(30))?;
    assert_eq!(saved_preferences(target.path())["height_cm"], 183);
    Ok(())
}

#[test]
fn settings_search_exports_data_only_and_reports_scope() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut entries = pasta_today();
    let full = 1_700_000_000_000_i64;
    entries.push((
        "nw.1.backup".into(),
        json!({
            "folder":{"url":"","username":""},
            "last_export_ms":full,"export_coverage":"Complete"
        })
        .to_string(),
    ));
    entries.extend(kept(PASSPHRASE));
    let (mut app, storage) = start_backup(dir.path(), entries);
    app.call_fake(SHARE, "answer", &[json!({"action":"shared"})])?;
    app.press_ready("label:Settings")?;
    app.type_ready("id:settings-search", "export file")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Data only".into()));
    app.press_ready("text:Export backup file")?;
    app.wait_for("text:Backup file exported")?;
    app.wait_for("label:/^Export backup file, .*Data only/")?;
    let bytes = std::fs::read(&exports(dir.path())[0]).unwrap();
    assert!(
        backup::open(&bytes, PASSPHRASE)
            .unwrap()
            .1
            .photos
            .is_empty()
    );
    app.wait_for("text:/^Last full file export/")?;
    let kept: Value = serde_json::from_str(&storage.entries()["nw.1.backup"]).unwrap();
    assert_eq!(kept["export_coverage"], "DataOnly");
    assert_eq!(kept["full_export_ms"], full);
    Ok(())
}

#[test]
fn restore_reopens_personal_views_without_replaying_pending_goals() -> Result<(), String> {
    use common::provider::{Provider, Reply, send};

    let source = tempfile::tempdir().unwrap();
    let model = Provider::new(vec![
        Reply::Tool(
            "goals",
            "propose_goals",
            json!({"goals":[
                {"reading":{"metric":"finance.spending","currency":"CNY"},"kind":"limit","cycle":"month","target":"1500"}
            ]}),
        ),
        Reply::Tool(
            "view",
            "compose_view",
            json!({"title":"At lunch","period":{"kind":"rolling_days","days":7},
                "blocks":[
                    {"kind":"metrics","readings":[{"metric":"nutrition.protein"}],"style":"trend"},
                    {"kind":"progress","goal_id":"monthly-budget"}
                ]
            }),
        ),
        Reply::Text("Your weekly view."),
        Reply::Tool(
            "pause",
            "propose_goals",
            json!({"goals":[{"id":"monthly-budget","state":"paused"}]}),
        ),
    ]);
    let mut entries = model.account();
    entries.extend(pasta_today());
    entries.extend(kept(PASSPHRASE));
    let (mut app, _) = start_backup(source.path(), entries);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Set a monthly spending cap")?;
    app.press_ready("id:goal-confirm")?;
    app.wait_for("text:Goals saved")?;
    send(&mut app, "Add a weekly view of my budget and protein")?;
    app.press_ready("id:pin-view")?;
    app.wait_for("text:Unpin from Today")?;
    app.press_ready("id:open-live-view")?;
    app.press_ready("id:save-live-view")?;
    app.wait_for_gone("id:save-live-view", GONE)?;
    app.press_ready("label:Back")?;
    send(&mut app, "Pause my budget")?;
    app.wait_for("id:goal-confirm")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.conversation_home()?;
    app.call_fake(SHARE, "answer", &[json!({"action":"shared"})])?;
    open_backup(&mut app)?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Data only".into()));
    app.press_ready("Export backup file")?;
    app.wait_for("text:Backup file exported")?;
    let file = std::fs::read(&exports(source.path())[0]).unwrap();
    drop(app);

    let target = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_backup(target.path(), kept(PASSPHRASE));
    open_backup(&mut app)?;
    pick_backup(&mut app, file);
    app.press_ready("Restore from file…")?;
    app.press_ready("text:Verify backup")?;
    app.wait_for_within("id:restore-review", Duration::from_secs(30))?;
    app.press_ready("text:I understand the data on this phone will be replaced")?;
    app.press_ready("text:Replace and restore")?;
    app.wait_for_within("text:/^Backup restored/", Duration::from_secs(30))?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:today-view >> text:At lunch")?;
    app.press_ready("id:expand-today-view")?;
    app.wait_for("id:today-view >> text:12 g")?;
    app.wait_for("id:view-progress >> text:/1,500/")?;
    drop(app);

    let (mut app, _) = start_backup(target.path(), storage.entries().into_iter().collect());
    app.press_ready("label:Review")?;
    app.press_ready("id:review-tools")?;
    app.press_ready("id:review-views")?;
    app.press_ready("id:saved-view")?;
    app.wait_for("id:view-trend")?;
    app.wait_for("id:view-progress >> text:/1,500/")?;
    let db = rusqlite::Connection::open(database_in(target.path())).unwrap();
    let states: String = db
        .query_row(
            "SELECT group_concat(json_extract(body,'$.plan.state')) FROM personal_goal_versions",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(states, "active");
    let pending: i64 = db
        .query_row(
            "SELECT count(*) FROM assistant_edit_receipts WHERE status='pending'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(pending, 1);
    assert_eq!(model.requests().len(), 4);
    Ok(())
}
