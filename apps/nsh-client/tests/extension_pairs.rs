//! Cross-extension reads are explicit grants to one exact provider and scope,
//! not a global read-events/read-facts permission.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use nsh_testing::DialogAnswer;

fn provider() -> Value {
    json!({"format":1,"manifest":{"id":"provider","name":"Provider package","version":"1","api":"2","slots":["today-cards"],"permissions":["write-events","publish-facts"],"record_kinds":[{"id":"water","name":"Pair water","value":{"type":"occurrence"},"pinned":true},{"id":"private","name":"Pair private","value":{"type":"occurrence"},"pinned":true}]},"script":"function handle({api}){return {facts:api.can('publish-facts')?[{id:'total',label:'Total',value:7}]:[]}}","contracts":[]})
}
fn reader(version: &str, days: u16) -> Value {
    json!({"format":1,"manifest":{"id":"reader","name":"Reader package","version":version,"api":"2","slots":["today-cards"],"dependencies":[{"provider":"provider","facts":["total"],"record_kinds":["water"],"events_days":days}]},"script":"function handle({api}){try{const rows=api.query.sharedEvents('provider','water');const fact=api.query.sharedFacts('provider')[0];let hidden=false;try{api.query.sharedEvents('provider','private')}catch{hidden=true}return {views:[{slot:'today-cards',view:{type:'text',text:'Reader count '+rows.length+' total '+fact.value+' hidden '+hidden}}],storage:{seen:rows.length}}}catch{return {}}}","contracts":[]})
}
fn pick(app: &mut Headless, package: Value) {
    let bytes = package.to_string().into_bytes();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "pair.nwx",
            "application/json",
            ImageData::new(bytes.clone()),
        )]
    });
}
fn manager(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")
}
fn home(app: &mut Headless, depth: usize) -> Result<(), String> {
    for _ in 0..depth {
        app.press_ready("label:Back")?;
    }
    Ok(())
}
fn detail(app: &mut Headless, name: &str) -> Result<(), String> {
    manager(app)?;
    app.press_ready(&format!("text:{name}"))
}
fn install(app: &mut Headless, package: Value, name: &str) -> Result<(), String> {
    pick(app, package);
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for(&format!("text:{name}"))
}
fn granted(db: &rusqlite::Connection) -> bool {
    db.query_row(
        "SELECT granted FROM ext_pair_grants WHERE reader='reader' AND provider='provider'",
        [],
        |row| row.get(0),
    )
    .unwrap()
}
fn seen(db: &rusqlite::Connection) -> i64 {
    db.query_row(
        "SELECT json_extract(body,'$.seen') FROM ext_storage WHERE ext='reader'",
        [],
        |row| row.get(0),
    )
    .unwrap()
}

#[test]
fn pair_grants_on_both_details_suspend_without_failures_and_update_never_expands_access()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app)?;
    install(&mut app, provider(), "Provider package")?;
    home(&mut app, 2)?;
    app.wait_for("text:Pair water")?;
    app.press_ready("text:Pair water >> nth=0")?;
    app.wait_for("text:Logged · Pair water")?;
    app.press_ready("text:Pair private")?;
    app.wait_for("text:Logged · Pair private")?;
    manager(&mut app)?;
    pick(&mut app, reader("1", 1));
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.wait_for("text:New shared access")?;
    app.wait_for("text:Read from Provider package")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Reader package")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(!granted(&db));
    app.press_ready("text:Reader package")?;
    app.wait_for("text:Waiting for dependency")?;
    home(&mut app, 3)?;
    assert!(!app.shows("text:/^Reader count /"));
    detail(&mut app, "Provider package")?;
    app.press_ready("text:Allow Reader package to read")?;
    assert!(granted(&db));
    home(&mut app, 3)?;
    app.wait_for("text:Reader count 1 total 7 hidden true")?;
    assert_eq!(seen(&db), 1);
    app.wait_for("text:Pair water")?;
    app.press_ready("text:Pair water >> nth=0")?;
    app.wait_for("text:Reader count 2 total 7 hidden true")?;
    assert_eq!(seen(&db), 2);
    detail(&mut app, "Provider package")?;
    app.press_ready("text:Publish figures for the Review reading")?;
    home(&mut app, 3)?;
    assert!(!app.shows("text:/^Reader count /"));
    assert!(
        granted(&db),
        "provider state is distinct from owner pair decision"
    );
    assert_eq!(seen(&db), 2);
    detail(&mut app, "Provider package")?;
    app.press_ready("text:Publish figures for the Review reading")?;
    home(&mut app, 3)?;
    app.wait_for("text:Reader count 2 total 7 hidden true")?;
    detail(&mut app, "Provider package")?;
    app.press_ready("Disable")?;
    home(&mut app, 3)?;
    assert!(!app.shows("text:/^Reader count /"));
    detail(&mut app, "Provider package")?;
    app.press_ready("Enable")?;
    app.wait_for("text:Running")?;
    home(&mut app, 3)?;
    app.wait_for("text:Reader count 2 total 7 hidden true")?;
    detail(&mut app, "Reader package")?;
    app.press_ready("text:Read from Provider package")?;
    assert!(!granted(&db));
    app.wait_for("text:Waiting for dependency")?;
    pick(&mut app, reader("2", 1));
    app.press_ready("Update from file")?;
    app.wait_for("text:Existing shared access")?;
    app.wait_for("text:Keep revoked")?;
    app.press_ready("Apply update")?;
    app.wait_for("text:v2 · Local package")?;
    assert!(!granted(&db));
    pick(&mut app, reader("3", 2));
    app.press_ready("Update from file")?;
    app.wait_for("text:Removed shared access")?;
    app.wait_for("text:New shared access")?;
    app.press_ready("Apply update")?;
    app.wait_for("text:v3 · Local package")?;
    assert!(!granted(&db));
    app.press_ready("text:Read from Provider package")?;
    assert!(granted(&db));
    home(&mut app, 3)?;
    app.wait_for("text:Reader count 2 total 7 hidden true")?;
    assert_eq!(db.query_row("SELECT count(*) FROM ext_audit WHERE ext='reader' AND event IN ('run-failed','runtime-disabled')",[],|row|row.get::<_,i64>(0)).unwrap(),0);
    detail(&mut app, "Provider package")?;
    app.on_dialog(|_| DialogAnswer::Press("Uninstall and keep data".into()));
    app.press_ready("Uninstall extension")?;
    app.wait_for_gone("text:Provider package", GONE)?;
    assert!(!granted(&db));
    home(&mut app, 2)?;
    assert!(!app.shows("text:/^Reader count /"));
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    detail(&mut app, "Reader package")?;
    app.wait_for("text:Waiting for dependency")?;
    assert!(!granted(&db));
    Ok(())
}
