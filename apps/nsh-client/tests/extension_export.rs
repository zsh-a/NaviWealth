//! Export is a real handoff of only the selected extension's data.
mod common;
use common::*;
use navi_extensions::Package;
use nsh_testing::DialogAnswer;

const SHARE: &str = "nsh-extra/share";
const ID: &str = "export-test";
// NSH 0.8.0's share fake backend is process-global. Isolate the three
// independent host sessions even when Cargo executes their tests in parallel.
static SHARE_BACKEND: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn package(version: &str) -> Value {
    json!({
        "manifest": {
            "id": ID, "name": "Export test", "version": version, "api": "3",
            "slots": ["today-cards"], "permissions": ["write-events"], "owner_defined_kinds": true,
            "record_kinds": [{"id":"coffee","name":"Coffee marker","value":{"type":"occurrence"},"pinned":true}],
            "private_data": {"version":1,"tables":[{"name":"items","fields":[{"name":"title","type":"text"}],"indexes":[]}]}
        },
        "script": "import { element,append,text } from 'nsh:rt'; export function Contribution(){const label=element('text');append(label,text('Export test contribution'));return label;}"
    })
}

fn manager(app: &mut Headless) -> Result<(), String> {
    app.open_extension_manager()
}

fn pick(app: &mut Headless, bytes: Vec<u8>) {
    pick_extension_source(app, "export.nshpkg", &bytes);
}

fn install(app: &mut Headless) -> Result<(), String> {
    manager(app)?;
    pick(app, package("1.0.0").to_string().into_bytes());
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Export test")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Export test contribution")?;
    manager(app)?;
    app.press_ready("text:Export test")?;
    app.wait_for("text:v1.0.0 · Local package")
}

fn exports(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir.join("extension-exports"))
        .map(|entries| entries.flatten().map(|x| x.path()).collect())
        .unwrap_or_default()
}

fn choose(app: &mut Headless, first: &'static str, second: &'static str) {
    app.on_dialog(move |d| match d.title.as_deref() {
        Some("Export extension") => DialogAnswer::Press(first.into()),
        Some("Export readable data?") => {
            let message = d.message.as_deref().unwrap();
            assert!(message.contains("unencrypted JSON file"));
            assert!(message.contains("Anyone with the file can read it"));
            DialogAnswer::Press(second.into())
        }
        title => panic!("unexpected dialog: {title:?}"),
    });
}

fn shared_paths(app: &mut Headless) -> Result<Vec<PathBuf>, String> {
    Ok(app
        .call_fake(SHARE, "shares", &[])?
        .as_array()
        .unwrap()
        .iter()
        .map(|share| PathBuf::from(share["files"][0].as_str().unwrap()))
        .collect())
}

#[test]
fn package_export_saves_a_reviewable_file_without_private_data_or_grants() -> Result<(), String> {
    let _backend = SHARE_BACKEND.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("saved.nshpkg");
    // A fresh, unanswered fake advertises no share sheet, exactly like the
    // desktop host. It also clears a previous test's process-global backend.
    let (mut app, storage) = start_in(Some(dir.path()), account(false), None);
    install(&mut app)?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT OR REPLACE INTO ext_storage(body,ext) VALUES(?1,?2)",
        rusqlite::params![r#"{"private_only":"RUNTIME-PRIVATE-STATE"}"#, ID],
    )
    .unwrap();
    app.on_pick_save_path(Some(target.clone()))?;
    choose(&mut app, "Package only (.nshpkg)", "Cancel");
    app.open_extension_section("Data & activity")?;
    app.press_ready("Export extension & data")?;
    app.wait_for("text:Extension package exported")?;
    let bytes = std::fs::read(&target).unwrap();
    assert!(bytes.starts_with(b"NSHP"));
    let body: String = db
        .query_row("SELECT body FROM ext_packages WHERE ext=?1", [ID], |r| {
            r.get(0)
        })
        .unwrap();
    let installed = Package::decode(&body).unwrap();
    assert_eq!(bytes, installed.bytes());
    let root_target = dir.path().join("saved.pub");
    app.on_pick_save_path(Some(root_target.clone()))?;
    choose(&mut app, "Public verification key (.pub)", "Cancel");
    app.open_extension_section("Data & activity")?;
    app.press_ready("Export extension & data")?;
    app.wait_for("text:Verification key exported")?;
    let root = std::fs::read_to_string(root_target).unwrap();
    assert_eq!(root, installed.root());
    assert_eq!(Package::parse_with_root(&bytes, &root).unwrap(), installed);
    assert!(!String::from_utf8_lossy(&bytes).contains("private_storage"));
    assert!(!String::from_utf8_lossy(&bytes).contains("RUNTIME-PRIVATE-STATE"));
    assert!(!String::from_utf8_lossy(&bytes).contains("sk-test-key"));
    assert!(
        exports(dir.path()).is_empty(),
        "temporary staging copy is gone"
    );
    assert!(
        !storage
            .entries()
            .get("backup.v1")
            .is_some_and(|v| v.contains("last_export_ms"))
    );

    // A fresh installation reviews the actual saved file, not a constructed replacement.
    drop(app);
    let fresh = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(fresh.path()), Vec::new(), None);
    manager(&mut app)?;
    let mut corrupt = bytes.clone();
    corrupt[0] ^= 1;
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "corrupt.nshpkg",
            "application/octet-stream",
            ImageData::new(corrupt.clone()),
        )]
    });
    app.press_ready("Import from file")?;
    app.wait_for("text:package is not signed by a bundled extension root")?;
    assert!(!app.shows("text:Install and enable"));
    let wrong = Package::from_source_json(package("1.0.0").to_string().as_bytes()).unwrap();
    pick_signed_extension(&mut app, "saved.nshpkg", &bytes, wrong.root());
    app.press_ready("Import from file")?;
    app.wait_for("text:/which is not trusted/")?;
    let mut tampered = bytes.clone();
    *tampered.last_mut().unwrap() ^= 1;
    pick_signed_extension(&mut app, "saved.nshpkg", &tampered, &root);
    app.press_ready("Import from file")?;
    app.wait_for("text:the signature does not verify")?;
    assert!(!app.shows("text:Install and enable"));
    pick_signed_extension(&mut app, "saved.nshpkg", &bytes, &root);
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    let db = rusqlite::Connection::open(database_in(fresh.path())).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_packages WHERE ext=?1",
            [ID],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    app.press_ready("Install and enable")?;
    app.wait_for("text:Export test")?;
    Ok(())
}

#[test]
fn scoped_data_requires_consent_and_export_first_never_uninstalls() -> Result<(), String> {
    let _backend = SHARE_BACKEND.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(
        dir.path(),
        &[OptionalFixture::Events, OptionalFixture::Subscriptions],
    );
    let (mut app, storage) = start_in(Some(dir.path()), account(false), None);
    install(&mut app)?;
    pick(&mut app, package("2.0.0").to_string().into_bytes());
    app.open_extension_section("Package & versions")?;
    app.press_ready("Update from file")?;
    app.wait_for("text:Review update")?;
    app.press_ready("Apply update")?;
    app.wait_for("text:v2.0.0 · Local package")?;
    // Scope fixtures: the real imported package and its real archived revision,
    // plus historical owner rows that need not be recreated through date controls.
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT OR REPLACE INTO ext_storage(ext,body) VALUES(?1,?2)",
        rusqlite::params![ID, r#"{"memo":"OWN-PRIVATE-DATA"}"#],
    )
    .unwrap();
    let kind = json!({"id":"owner-123456789012345678901234","name":"Own custom kind","value":{"type":"occurrence"}});
    let owner = json!({"kind":kind,"archived":true,"custom":true});
    let event = json!({"id":"0123456789abcdef0123456789abcdef","extension_id":ID,"extension_name":"Export test","kind":kind,"day":today().to_string(),"at_ms":1,"value":{"type":"occurrence"}});
    db.execute(
        "INSERT INTO ext_event_kinds(ext,id,body) VALUES(?1,?2,?3)",
        rusqlite::params![ID, kind["id"].as_str().unwrap(), owner.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO ext_events(id,ext,body) VALUES(?1,?2,?3)",
        rusqlite::params![event["id"].as_str().unwrap(), ID, event.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO ext_dismissals(ext,key,at) VALUES(?1,'dismiss-own',1)",
        [ID],
    )
    .unwrap();
    let schema = Package::from_source_json(package("2.0.0").to_string().as_bytes())
        .unwrap()
        .manifest
        .private_data
        .unwrap();
    let database = navi_extensions::PrivateDatabase::new(schema).unwrap().transact(&[
        serde_json::from_value(json!({"type":"insert","table":"items","row":{"id":"one","values":{"title":"OWN-TYPED-DATA"}}})).unwrap()
    ]).unwrap();
    db.execute(
        "UPDATE ext_private_data SET body=?1 WHERE ext=?2",
        rusqlite::params![serde_json::to_string(&database).unwrap(), ID],
    )
    .unwrap();
    db.execute("INSERT OR REPLACE INTO ext_storage(ext,body) VALUES('subs','{\"note\":\"UNRELATED-STORAGE\"}')", []).unwrap();
    db.execute(
        "INSERT OR IGNORE INTO ext_dismissals(ext,key,at) VALUES('events','UNRELATED-DISMISSAL',1)",
        [],
    )
    .unwrap();

    choose(&mut app, "Extension and data", "Cancel");
    app.open_extension_section("Data & activity")?;
    app.press_ready("Export extension & data")?;
    assert_eq!(shared_paths(&mut app)?, Vec::<PathBuf>::new());
    assert!(exports(dir.path()).is_empty());
    app.call_fake(
        SHARE,
        "answer",
        &[json!({"action":"shared","target":"Files"})],
    )?;
    app.press_ready("label:/^Data & activity, /")?;
    app.on_dialog(|d| match d.title.as_deref() {
        Some("Uninstall extension?") => DialogAnswer::Press("Export first".into()),
        Some("Export extension") => DialogAnswer::Press("Extension and data".into()),
        Some("Export readable data?") => DialogAnswer::Press("Export readable data".into()),
        title => panic!("unexpected dialog: {title:?}"),
    });
    app.open_extension_section("Package & versions")?;
    app.press_ready("Uninstall extension")?;
    app.wait_for("text:Extension data exported")?;
    let paths = shared_paths(&mut app)?;
    assert_eq!(paths.len(), 1);
    assert!(paths[0].to_string_lossy().ends_with(".nshpkg-data.json"));
    let bytes = std::fs::read(&paths[0]).unwrap();
    assert!(
        Package::parse(&bytes).is_err(),
        "a data export is not a package"
    );
    let data: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(data["format"], "naviwealth-extension-data");
    assert_eq!(data["version"], 2);
    assert_eq!(data["manifest"]["version"], "2.0.0");
    assert_eq!(
        serde_json::from_value::<Package>(data["package"].clone())
            .unwrap()
            .manifest
            .version,
        "2.0.0"
    );
    assert_eq!(data["private_storage"]["memo"], "OWN-PRIVATE-DATA");
    assert_eq!(
        data["private_tables"]["tables"]["items"][0]["values"]["title"],
        "OWN-TYPED-DATA"
    );
    assert_eq!(data["event_records"][0]["id"], event["id"]);
    assert_eq!(data["event_records"][0]["kind"]["id"], kind["id"]);
    // The typed export preserves the default false pin explicitly.
    assert_eq!(data["owner_kinds"][0]["kind"]["name"], "Own custom kind");
    assert_eq!(data["owner_kinds"][0]["archived"], true);
    assert_eq!(data["archived_versions"][0]["manifest"]["version"], "1.0.0");
    assert_eq!(
        serde_json::from_value::<Package>(data["archived_versions"][0]["package"].clone())
            .unwrap()
            .manifest
            .version,
        "1.0.0"
    );
    assert_eq!(
        data["dismissed_suggestions"],
        json!([{"key":"dismiss-own","at_ms":1}])
    );
    assert!(data.get("grants").is_none());
    assert!(data.get("audit").is_none());
    let readable = String::from_utf8(bytes).unwrap();
    assert!(!readable.contains("UNRELATED"));
    assert!(!readable.contains("sk-test-key"));
    assert!(
        !storage
            .entries()
            .get("backup.v1")
            .is_some_and(|v| v.contains("last_export_ms"))
    );
    let installed = || {
        db.query_row(
            "SELECT body IS NOT NULL FROM ext_packages WHERE ext=?1",
            [ID],
            |r| r.get::<_, bool>(0),
        )
        .unwrap()
    };
    assert!(installed());
    assert!(app.shows("text:v2.0.0 · Local package") || app.shows("Uninstall extension"));

    // A separate destructive confirmation is required; the shared handoff survives it.
    app.on_dialog(|_| DialogAnswer::Press("Uninstall and delete data".into()));
    app.open_extension_section("Package & versions")?;
    app.press_ready("Uninstall extension")?;
    app.wait_for_gone("text:Export test", GONE)?;
    assert!(!installed());
    assert!(paths[0].is_file());
    assert_eq!(
        db.query_row("SELECT count(*) FROM ext_events WHERE ext=?1", [ID], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap(),
        0
    );
    Ok(())
}

#[test]
fn cancelled_and_failed_handoffs_do_not_claim_success_or_leave_temporary_files()
-> Result<(), String> {
    let _backend = SHARE_BACKEND.lock().unwrap_or_else(|e| e.into_inner());
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    install(&mut app)?;
    choose(&mut app, "Package only (.nshpkg)", "Cancel");
    app.call_fake(SHARE, "answer", &[json!({"action":"dismissed"})])?;
    app.open_extension_section("Data & activity")?;
    app.press_ready("Export extension & data")?;
    app.wait(Duration::from_millis(200))?;
    assert_eq!(shared_paths(&mut app)?.len(), 1);
    assert!(!app.shows("text:Extension package exported"));
    assert!(exports(dir.path()).is_empty());

    // Force write failure before a share handoff; neither deletion nor success is possible.
    std::fs::remove_dir(dir.path().join("extension-exports")).unwrap();
    std::fs::write(dir.path().join("extension-exports"), "not a directory").unwrap();
    app.open_extension_section("Data & activity")?;
    app.press_ready("Export extension & data")?;
    app.wait_for("text:Could not write the extension export.")?;
    assert_eq!(shared_paths(&mut app)?.len(), 1);
    assert!(!app.shows("text:Extension package exported"));
    Ok(())
}
