//! Backup files on the device: export through the share sheet or a save
//! dialog, and restore from a picked file without any WebDAV folder.
mod common;

use common::*;
use naviwealth_app::infrastructure::backup::{bundle::Bundle, format as backup};

const PASSPHRASE: &str = "correct horse battery";
const KEPT: &str = "secret.backup-passphrase.v1";
const SHARE: &str = "nsh-extra/share";

fn start_backup(dir: &Path, entries: Vec<(String, String)>) -> (Headless, Arc<MemoryStorage>) {
    start_in(Some(dir), entries, None)
}

fn open_backup(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Backup & restore, /")?;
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
fn eventually(what: &str, done: impl Fn() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("{what} did not happen");
}

fn last_export(storage: &MemoryStorage) -> Option<i64> {
    let kept: Value = serde_json::from_str(storage.entries().get("backup.v1")?).ok()?;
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
    assert!(app.shows("No backup file exported yet"));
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
    assert!(storage.entries()["backup.v1"].contains("last_export_ms"));
    app.wait_for("text:/^Last exported: /")?;
    // The settings row says when, with automatic backups off.
    app.press_ready("label:Back")?;
    app.wait_for("label:/^Backup & restore, Last exported: /")?;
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
    assert!(!storage.entries().contains_key("backup.v1"));
    Ok(())
}

#[test]
fn desktops_save_a_copy_and_only_the_newest_export_stays() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let saved = dir.path().join("saved.nwbk");
    let mut entries = pasta_today();
    entries.extend(kept(PASSPHRASE));
    let (mut app, storage) = start_backup(dir.path(), entries);
    app.on_pick_save_path(Some(saved.clone()))?;
    open_backup(&mut app)?;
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
    app.on_pick_save_path(None)?;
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
    app.press_ready("Export backup file")?;
    eventually("the share sheet", || !exports(dir.path()).is_empty());
    std::thread::sleep(Duration::from_millis(100));
    app.wait_for("No backup file exported yet")?;
    let shares = app.call_fake(SHARE, "shares", &[])?;
    assert_eq!(shares.as_array().unwrap().len(), 1);
    assert!(!app.shows("text:Backup file exported"));
    assert_eq!(last_export(&storage), None);
    Ok(())
}

#[test]
fn ordinary_backup_rejects_obsolete_package_bodies_until_replaced() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_backup(dir.path(), kept(PASSPHRASE));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let package = json!({"manifest":{"id":"export-gate","name":"Backup gate","version":"1","api":"3","slots":["today-cards"]},"script":"export function Contribution(){return null;}"});
    let package = navi_extensions::Package::from_source_json(package.to_string().as_bytes())
        .unwrap()
        .encode()
        .unwrap();
    let obsolete = json!({"package":"invalid-package"});
    db.execute(
        "INSERT INTO ext_packages VALUES('export-gate',?1)",
        [obsolete.to_string()],
    )
    .unwrap();
    open_backup(&mut app)?;
    app.press_ready("Export backup file")?;
    app.wait_for("text:Replace incompatible extension packages before exporting a backup.")?;
    assert!(exports(dir.path()).is_empty());
    assert!(last_export(&storage).is_none());

    db.execute(
        "UPDATE ext_packages SET body=?1 WHERE ext='export-gate'",
        [package.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO ext_versions VALUES('export-gate','0',?1,1)",
        [obsolete.to_string()],
    )
    .unwrap();
    app.press_ready("Export backup file")?;
    app.wait_for("text:Replace incompatible extension packages before exporting a backup.")?;
    assert!(exports(dir.path()).is_empty());

    db.execute("DELETE FROM ext_versions WHERE ext='export-gate'", [])
        .unwrap();
    app.call_fake(
        SHARE,
        "answer",
        &[json!({"action":"shared","target":"Files"})],
    )?;
    app.press_ready("Export backup file")?;
    app.wait_for("text:Backup file exported")?;
    let files = exports(dir.path());
    assert_eq!(files.len(), 1);
    backup::open(&std::fs::read(&files[0]).unwrap(), PASSPHRASE).unwrap();
    assert!(last_export(&storage).is_some());
    Ok(())
}
