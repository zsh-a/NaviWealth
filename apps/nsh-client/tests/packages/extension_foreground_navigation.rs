//! Native app lifecycle and semantic navigation feed metadata-only observers.
use crate::common;
use common::*;

#[test]
fn navigation_events_are_occurrences_and_restart_only_delivers_the_new_foreground()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let package = json!({
        "manifest":{"id":"navigation-observer","name":"Navigation observer","version":"1.0.0","api":"4","slots":[],"permissions":["observe-events"],"subscriptions":["app-foreground","page-opened"]},
        "script":"export function onForegroundEvent(event) {const p=event.payload;if(p.type==='app-foreground')return {suggestions:[{key:'foreground',title:'App entered foreground',subtitle:'New occurrence'}]};return {suggestions:[{key:'page',title:'Opened '+p.page,subtitle:'Semantic page only'}]};}"}).to_string().into_bytes();
    pick_extension_source(&mut app, "observer.nshpkg", &package);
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
    app.press_ready("id:today-attention-more")?;
    app.wait_for("task-sheet >> text:Opened records")?;
    assert!(
        !app.shows("text:App entered foreground"),
        "new permission must not replay startup"
    );
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("id:today-attention-more")?;
    app.wait_for("task-sheet >> text:App entered foreground")?;
    app.wait_for("task-sheet >> text:Opened today")?;
    assert!(
        !app.shows("text:Opened records"),
        "historical page occurrence must not replay"
    );
    Ok(())
}
