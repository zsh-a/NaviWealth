//! Native app lifecycle and semantic navigation feed metadata-only observers.
#![cfg(feature = "extensions")]
mod common;
use common::*;

#[test]
fn navigation_events_are_occurrences_and_restart_only_delivers_the_new_foreground()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let package = json!({
        "format":2,
        "manifest":{"id":"navigation-observer","name":"Navigation observer","version":"1","api":"3","slots":[],"permissions":["observe-events"],"subscriptions":["app-foreground","page-opened"]},
        "script":"export function onForegroundEvent(event) {const p=event.payload;if(p.type==='app-foreground')return {suggestions:[{key:'foreground',title:'App entered foreground',subtitle:'New occurrence'}]};return {suggestions:[{key:'page',title:'Opened '+p.page,subtitle:'Semantic page only'}]};}",
        "contracts":[]}).to_string().into_bytes();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "observer.nwx",
            "application/json",
            ImageData::new(package.clone()),
        )]
    });
    app.open_extension_manager()?;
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
