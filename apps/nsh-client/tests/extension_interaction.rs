//! Installed action buttons are live only in a current mount; package
//! previews render the same controls without granting an action ticket.
#![cfg(feature = "extensions")]
mod common;
use common::*;

#[test]
fn buttons_in_sample_previews_are_inert_and_live_actions_update_their_view() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let script = "function handle({api}) { const previous=api.storage.get('count')||0; const count=api.event?.type==='action' && api.event.id==='add' ? previous+api.event.payload.delta : previous; return {views:[{slot:'settings',view:{type:'text',text:'Action count '+count}},{slot:'settings',view:{type:'button',label:'Increment count',action:'add',payload:{delta:2}}}],storage:{count}}; }";
    let package = json!({
        "format":1,
        "manifest":{"id":"fixture-action","name":"Action fixture","version":"1","api":"2","slots":["settings"]},
        "script":script,
        "contracts":[{"id":"view-1","type":"view","case":{"slot":"settings","inputs":{"today":"2026-12-05","scope":{"type":"settings"},"storage":{}},
            "expected":{"views":[{"slot":"settings","view":{"type":"text","text":"Action count 0"}},{"slot":"settings","view":{"type":"button","label":"Increment count","action":"add","payload":{"delta":2}}}],"storage":{"count":0}}}}]}).to_string().into_bytes();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "extension.nwx",
            "application/json",
            ImageData::new(package.clone()),
        )]
    });
    app.press_ready("label:Today")?;
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.wait_for("id:extension-action-add")?;
    assert!(!app.screen().enabled("id:extension-action-add")?);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_storage WHERE ext='fixture-action'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-fixture-action")?;
    app.press_ready("text:Action fixture")?;
    app.wait_for("text:Action count 0")?;
    assert!(app.screen().enabled("id:extension-action-add")?);
    app.press_ready("id:extension-action-add")?;
    app.wait_for("text:Action count 2")?;
    let stored: String = db
        .query_row(
            "SELECT body FROM ext_storage WHERE ext='fixture-action'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&stored).unwrap(),
        json!({"count":2})
    );
    app.press_ready("Disable")?;
    app.wait_for_gone("id:extension-action-add", GONE)?;
    Ok(())
}
