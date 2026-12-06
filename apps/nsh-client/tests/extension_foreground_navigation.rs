//! Native app lifecycle and semantic navigation feed metadata-only observers.
#![cfg(feature = "extensions")]
mod common;
use common::*;

#[test]
fn navigation_events_are_occurrences_and_restart_only_delivers_the_new_foreground()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    app.wait_until("initial extensions activated", GONE, |_| {
        db.query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM ext_state s WHERE s.enabled=1 AND NOT EXISTS(SELECT 1 FROM ext_audit a WHERE a.ext=s.ext AND a.event='contract-passed'))",
            [],
            |r| r.get::<_,bool>(0),
        ).unwrap_or(false)
    })?;
    let day = today().to_string();
    let nonce = "0123456789abcdef0123456789abcdef";
    let package = json!({
        "format":1,
        "manifest":{"id":"navigation-observer","name":"Navigation observer","version":"1","api":"2","slots":[],"permissions":["observe-events"],"subscriptions":["app-foreground","page-opened"]},
        "script":"function handle({type,event}) {if(type!=='foreground-event') return {}; const p=event.payload; if(p.type==='app-foreground') return {suggestions:[{key:'foreground',title:'App entered foreground',subtitle:'New occurrence'}]}; return {suggestions:[{key:'page',title:'Opened '+p.page,subtitle:'Semantic page only'}]};}",
        "contracts":[
            {"id":"event-1","type":"event","case":{"event":{"id":nonce,"day":day,"payload":{"type":"app-foreground"}},"expected":{"suggestions":[{"key":"foreground","title":"App entered foreground","subtitle":"New occurrence"}]}}},
            {"id":"event-2","type":"event","case":{"event":{"id":nonce,"day":day,"payload":{"type":"page-opened","page":"records"}},"expected":{"suggestions":[{"key":"page","title":"Opened records","subtitle":"Semantic page only"}]}}}]}).to_string().into_bytes();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "observer.nwx",
            "application/json",
            ImageData::new(package.clone()),
        )]
    });
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("text:/^Receive foreground activity notifications/")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-navigation-observer")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Records")?;
    app.press_ready("label:Today")?;
    app.wait_for("text:Opened records")?;
    assert!(
        !app.shows("text:App entered foreground"),
        "new permission must not replay startup"
    );
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:App entered foreground")?;
    app.wait_for("text:Opened today")?;
    assert!(
        !app.shows("text:Opened records"),
        "historical page occurrence must not replay"
    );
    Ok(())
}
