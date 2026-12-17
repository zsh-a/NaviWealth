//! Local version review is metadata-only; the owner commits a specific
//! candidate with explicit new permissions. Exercise the native entry points.
use crate::common;
use common::*;

fn v1() -> Value {
    json!({"manifest":{"id":"versioned","name":"Versioned","version":"1.0.0","api":"4",
        "slots":["today-cards"],"permissions":["read-finance","publish-facts"]},
        "script":"import { element,append,text } from 'nsh:rt'; export function Contribution(){const label=element('text');append(label,text('Version one'));return label;}"})
}
fn v2() -> Value {
    json!({"manifest":{"id":"versioned","name":"Versioned","version":"2.0.0","api":"4",
        "slots":["today-cards"],"permissions":["read-finance","write-events"],
        "record_kinds":[{"id":"marker","name":"Version marker","value":{"type":"occurrence"},"pinned":true}]},
        "script":"import { element,insert } from 'nsh:rt'; import { signal } from 'nsh'; import { NativePages } from 'naviwealth/native'; export function Contribution({extension,scope}){const source=signal(null);NativePages.data(extension,scope).then(memo=>source.set(memo));const label=element('text');insert(label,()=>source() ? 'Version two '+(source()().data?.storage.kept??0) : 'Loading');return label;}"})
}
fn pick(app: &mut Headless, package: Value) {
    let body = package.to_string().into_bytes();
    pick_extension_source(app, "version.nshpkg", &body);
}
fn manager(app: &mut Headless) -> Result<(), String> {
    app.open_extension_manager()
}
fn detail(app: &mut Headless) -> Result<(), String> {
    manager(app)?;
    app.press_ready("text:Versioned")
}
fn home(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    Ok(())
}
fn install_v1(app: &mut Headless) -> Result<(), String> {
    manager(app)?;
    pick(app, v1());
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Versioned")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Version one")
}
fn version(db: &rusqlite::Connection, id: &str) -> String {
    let body: String = db
        .query_row("SELECT body FROM ext_packages WHERE ext=?1", [id], |r| {
            r.get(0)
        })
        .unwrap();
    navi_extensions::Package::decode(&body)
        .unwrap()
        .manifest
        .version
}
fn granted(db: &rusqlite::Connection, id: &str, permission: &str) -> Option<bool> {
    use rusqlite::OptionalExtension;
    db.query_row(
        "SELECT granted FROM ext_grants WHERE ext=?1 AND permission=?2",
        rusqlite::params![id, permission],
        |r| r.get(0),
    )
    .optional()
    .unwrap()
}
fn storage(db: &rusqlite::Connection) -> String {
    db.query_row(
        "SELECT body FROM ext_storage WHERE ext='versioned'",
        [],
        |r| r.get(0),
    )
    .unwrap()
}
fn update_review(app: &mut Headless, package: Value) -> Result<(), String> {
    pick(app, package);
    app.open_extension_section("Package")?;
    app.press_ready("Update from file")?;
    app.wait_for("text:Review update")
}

#[test]
fn replacement_of_a_default_tab_is_an_installed_add_on() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app)?;
    app.press_ready("text:Built-in features · 6")?;
    app.press_ready("id:extension-today-overview")?;
    let source = json!({"manifest":{"id":"today-overview","name":"Local Today","version":"99.0.0","api":"4","slots":["extension-page"],"page_tab":"today","permissions":["read-today"]},
        "script":"import { element,append,text } from 'nsh:rt'; export function Page(){const label=element('text');append(label,text('Custom home'));return label;}"});
    update_review(&mut app, source)?;
    app.press_ready("text:/^Read Today overview/")?;
    app.press_ready("Apply update")?;
    app.wait_for("text:v99.0.0 · Local package")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Built-in features · 5")?;
    app.wait_for("text:Installed add-ons · 1")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Custom home")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(granted(&db, "today-overview", "read-today"), Some(true));
    manager(&mut app)?;
    app.press_ready("text:Local Today")?;
    app.open_extension_section("Package")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Uninstall and keep data".into()));
    app.press_ready("Uninstall extension")?;
    app.wait_for("text:Needs attention · 1")?;
    app.press_ready("id:extension-today-overview")?;
    app.press_ready("text:Enable")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Built-in features · 6")?;
    Ok(())
}

#[test]
fn update_replaces_the_package_and_preserves_data_and_common_grants() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    install_v1(&mut app)?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT OR REPLACE INTO ext_storage VALUES('versioned','{\"kept\":7}')",
        [],
    )
    .unwrap();
    assert_eq!(storage(&db), r#"{"kept":7}"#);
    detail(&mut app)?;
    // Advanced controls are one disclosure away, not visible on the overview.
    app.wait_for("text:Permissions")?;
    assert!(!app.shows("text:Read CNY transactions (recent days only)"));
    assert!(!app.shows("text:Update from file"));
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read CNY transactions (recent days only)")?;
    assert_eq!(granted(&db, "versioned", "read-finance"), Some(false));

    update_review(&mut app, v2())?;
    app.wait_for("text:Keep revoked")?;
    app.wait_for("text:Removed permissions")?;
    assert!(!app.shows("text:New permissions"));
    assert!(!app.shows("text:Version two 7")); // candidate code remains inert until update
    assert_eq!(version(&db, "versioned"), "1.0.0");
    assert_eq!(storage(&db), r#"{"kept":7}"#);
    app.press_ready("Apply update")?;
    app.wait_for("text:v2.0.0 · Local package")?;
    assert_eq!(version(&db, "versioned"), "2.0.0");
    assert_eq!(granted(&db, "versioned", "read-finance"), Some(false));
    assert_eq!(granted(&db, "versioned", "write-events"), Some(true));
    assert_eq!(granted(&db, "versioned", "publish-facts"), None);
    home(&mut app)?;
    app.wait_for("text:Version two 7")?;
    assert!(!app.shows("text:Version one"));
    Ok(())
}

#[test]
fn stale_or_failed_transaction_leaves_running_version_and_disabled_update_stays_disabled()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    install_v1(&mut app)?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT OR REPLACE INTO ext_storage VALUES('versioned','{\"kept\":7}')",
        [],
    )
    .unwrap();
    detail(&mut app)?;
    update_review(&mut app, v2())?;
    // A stale durable baseline must not overwrite a newer grant decision.
    db.execute(
        "UPDATE ext_grants SET granted=0 WHERE ext='versioned' AND permission='read-finance'",
        [],
    )
    .unwrap();
    app.press_ready("Apply update")?;
    app.wait_for("text:Extension changed; review again")?;
    assert_eq!(version(&db, "versioned"), "1.0.0");
    assert_eq!(granted(&db, "versioned", "read-finance"), Some(false));
    app.press_ready("label:Back")?;
    // Restore the fixture's injected decision before exercising the DB error.
    db.execute(
        "UPDATE ext_grants SET granted=1 WHERE ext='versioned' AND permission='read-finance'",
        [],
    )
    .unwrap();
    update_review(&mut app, v2())?;
    db.execute_batch("CREATE TRIGGER reject_replacement BEFORE UPDATE OF body ON ext_packages WHEN NEW.ext='versioned' BEGIN SELECT RAISE(ABORT,'version replacement denied'); END;").unwrap();
    app.press_ready("Apply update")?;
    app.wait_for("text:/version replacement denied/")?;
    assert_eq!(version(&db, "versioned"), "1.0.0");
    app.press_ready("label:Back")?;
    db.execute_batch("DROP TRIGGER reject_replacement").unwrap();
    home(&mut app)?;
    app.wait_for("text:Version one")?;
    assert!(!app.shows("text:Version two 7"));

    detail(&mut app)?;
    app.press_ready("Disable")?;
    app.wait_for("text:Disabled")?;
    update_review(&mut app, v2())?;
    app.press_ready("Apply update")?;
    app.wait_for("text:v2.0.0 · Local package")?;
    assert!(
        !db.query_row(
            "SELECT enabled FROM ext_state WHERE ext='versioned'",
            [],
            |r| r.get::<_, bool>(0)
        )
        .unwrap()
    );
    app.press_ready("Enable")?;
    app.wait_for("text:Extension enabled")?;
    home(&mut app)?;
    app.wait_for("text:Version two 7")?;
    Ok(())
}

#[test]
fn newer_optional_events_requires_review_and_does_not_grant_health_implicitly() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(granted(&db, "events", "read-health"), Some(false));
    assert_eq!(granted(&db, "events", "model-calls"), Some(false));
    let mut source =
        navi_extensions::Package::parse(navi_extensions::examples::GENERAL_EVENTS).unwrap();
    let new_version = source.manifest.version.clone();
    let old = &mut source.manifest;
    old.version = "0.9.0".into();
    old.owner_defined_kinds = false;
    old.event_review = None;
    old.permissions.retain(|p| {
        !matches!(
            p,
            navi_extensions::Permission::ReadHealth | navi_extensions::Permission::ModelCalls
        )
    });
    let body = navi_extensions::Package::from_source(source.manifest, source.script)
        .unwrap()
        .encode()
        .unwrap();
    db.execute("UPDATE ext_packages SET body=?1 WHERE ext='events'", [body])
        .unwrap();
    db.execute_batch(
        "DELETE FROM ext_grants WHERE ext='events' AND permission IN ('read-health','model-calls');
        UPDATE ext_grants SET granted=0 WHERE ext='events' AND permission='write-events';",
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app)?;
    app.press_ready("text:日常追踪")?;
    app.open_extension_section("Package")?;
    pick_bundled_extension(
        &mut app,
        "events.nshpkg",
        navi_extensions::examples::GENERAL_EVENTS,
    );
    app.open_extension_section("Package")?;
    app.press_ready("Update from file")?;
    app.wait_for("text:Review update")?;
    app.wait_for("text:Read health summary")?;
    assert!(!app.shows("text:/^Add own event records/"));
    assert_eq!(version(&db, "events"), "0.9.0");
    app.press_ready("Apply update")?;
    app.wait_for(&format!("text:v{new_version} · Local package"))?;
    assert_eq!(granted(&db, "events", "write-events"), Some(true));
    assert_eq!(granted(&db, "events", "read-health"), Some(false));
    assert_eq!(granted(&db, "events", "model-calls"), Some(false));
    Ok(())
}

#[test]
fn typed_schema_migration_is_atomic_with_package_update_and_kept_on_uninstall() -> Result<(), String>
{
    use navi_extensions::{PrivateDatabase, PrivateOperation};
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let mut first = v1();
    first["manifest"]["private_data"] = json!({"version":1,"tables":[{
        "name":"items","fields":[{"name":"title","type":"text"}],"indexes":[]
    }]});
    manager(&mut app)?;
    pick(&mut app, first.clone());
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.wait_for("text:Private tables")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Versioned")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let read = || -> PrivateDatabase {
        let body: String = db
            .query_row(
                "SELECT body FROM ext_private_data WHERE ext='versioned'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        serde_json::from_str(&body).unwrap()
    };
    let initial = read()
        .transact(&[serde_json::from_value::<PrivateOperation>(json!({
            "type":"insert","table":"items","row":{"id":"one","values":{"title":"Keep this"}}
        }))
        .unwrap()])
        .unwrap();
    db.execute(
        "UPDATE ext_private_data SET body=?1 WHERE ext='versioned'",
        [serde_json::to_string(&initial).unwrap()],
    )
    .unwrap();
    app.press_ready("text:Versioned")?;
    let mut second = first.clone();
    second["manifest"]["version"] = json!("2.0.0");
    second["manifest"]["private_data"] = json!({"version":2,"tables":[{
        "name":"items","fields":[{"name":"label","type":"text"},{"name":"done","type":"boolean"}],"indexes":[{"name":"by-done","fields":["done"]}]
    }],"migrations":[{"from":1,"steps":[{"type":"rename-field","table":"items","from":"title","to":"label"},{"type":"add-field","table":"items","field":"done","value":false}]}]});
    let target: navi_extensions::PrivateSchema =
        serde_json::from_value(second["manifest"]["private_data"].clone()).unwrap();
    let migrated = initial.migrate(&target).unwrap();
    let signed = navi_extensions::Package::from_source_json(second.to_string().as_bytes()).unwrap();
    pick_signed_extension(&mut app, "version.nshpkg", signed.bytes(), signed.root());
    app.open_extension_section("Package")?;
    app.press_ready("Update from file")?;
    app.wait_for("text:Review update")?;
    assert_eq!(read(), initial);
    db.execute_batch("CREATE TRIGGER reject_typed_replacement BEFORE UPDATE OF body ON ext_packages WHEN NEW.ext='versioned' BEGIN SELECT RAISE(ABORT,'typed replacement denied'); END;").unwrap();
    app.press_ready("Apply update")?;
    app.wait_for("text:/typed replacement denied/")?;
    assert_eq!(read(), initial);
    assert_eq!(version(&db, "versioned"), "1.0.0");
    app.press_ready("label:Back")?;
    db.execute_batch("DROP TRIGGER reject_typed_replacement")
        .unwrap();
    pick_signed_extension(&mut app, "version.nshpkg", signed.bytes(), signed.root());
    app.open_extension_section("Package")?;
    app.press_ready("Update from file")?;
    app.wait_for("text:Review update")?;
    app.press_ready("Apply update")?;
    app.wait_for("text:v2.0.0 · Local package")?;
    assert_eq!(read(), migrated);
    assert_eq!(version(&db, "versioned"), "2.0.0");
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Uninstall and keep data".into()));
    app.open_extension_section("Package")?;
    app.press_ready("Uninstall extension")?;
    app.wait_for("Import from file")?;
    assert_eq!(read(), migrated);
    pick_signed_extension(&mut app, "version.nshpkg", signed.bytes(), signed.root());
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Versioned")?;
    assert_eq!(read(), migrated);
    app.press_ready("text:Versioned")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Uninstall and delete data".into()));
    app.open_extension_section("Package")?;
    app.press_ready("Uninstall extension")?;
    app.wait_for("Import from file")?;
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_private_data WHERE ext='versioned'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    Ok(())
}

#[test]
fn exact_service_pair_remains_dormant_across_incompatible_provider_revision() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let contract = |version: &str| json!({"id":"count","version":version,"label":"Count","input":[],"output":[{"name":"count","type":"integer"}]});
    let package = |version: &str, count: i64| {
        json!({
            "manifest":{"id":"service-versioned","name":"Versioned service","version":version,"api":"4","slots":[],"permissions":["publish-services"],"services":[contract(version)]},
            "script":format!("export function callService() {{ return {{count:{count}}}; }}")})
    };
    let reader = json!({"manifest":{"id":"service-reader","name":"Service reader","version":"1.0.0","api":"4","slots":["extension-page"],"dependencies":[{"provider":"service-versioned","services":[contract("1.0.0")]}]},"script":"import { element,insert } from 'nsh:rt'; import { signal } from 'nsh'; import { NativePages } from 'naviwealth/native'; export function Page({extension,scope}) {const label=element('text');const count=signal(null);NativePages.query(extension,scope,{type:'service-call',provider:'service-versioned',service:'count',version:'1.0.0',input:{}}).then(result=>count.set(result.value.count));insert(label,()=>count()===null?'Loading':'Service count '+count());return label;}"});
    const PUBLISH: &str = "text:/^Publish declared read-only services/";
    manager(&mut app)?;
    pick(&mut app, package("1.0.0", 1));
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready(PUBLISH)?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-service-versioned")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        granted(&db, "service-versioned", "publish-services"),
        Some(true)
    );
    pick(&mut app, reader);
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("text:Read from Versioned service")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-service-reader")?;
    let pair = || -> bool {
        db.query_row("SELECT granted FROM ext_pair_grants WHERE reader='service-reader' AND provider='service-versioned'",[],|r|r.get(0)).unwrap()
    };
    assert!(pair());
    app.press_ready("text:Service reader")?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Service count 1")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("text:Versioned service")?;
    update_review(&mut app, package("2.0.0", 2))?;
    app.wait_for("text:New permissions")?;
    app.press_ready("Apply update")?;
    app.wait_for("text:v2.0.0 · Local package")?;
    assert_eq!(
        granted(&db, "service-versioned", "publish-services"),
        Some(false)
    );
    assert!(pair());
    app.open_extension_section("Permissions")?;
    app.press_ready(PUBLISH)?;
    assert_eq!(
        granted(&db, "service-versioned", "publish-services"),
        Some(true)
    );
    app.press_ready("label:Back")?;
    app.press_ready("text:Service reader")?;
    app.open_extension_section("Permissions")?;
    app.wait_for("text:Service contract or version unavailable")?;
    assert!(!app.shows("Open extension page"));
    assert!(pair());
    Ok(())
}
