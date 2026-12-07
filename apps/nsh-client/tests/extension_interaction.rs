//! Native controls execute only after installation in the owner settings.
//! Package review does not mount extension code.
#![cfg(feature = "extensions")]
mod common;
use common::*;

#[test]
fn native_controls_are_not_mounted_in_review_and_settings_remain_live() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let package = json!({
        "format":2,
        "manifest":{"id":"fixture-action","name":"Action fixture","version":"1","api":"3","slots":["settings","today-cards"]},
        "script":r#"import { element, text, append, insert, component } from "nsh:rt";
            import { signal } from "nsh";
            import { Button } from "nsh/base";
            import { NativePages } from "naviwealth/native";
            function label(value) { const node=element("text"); append(node,text(value)); return node; }
            export function Contribution({extension,scope}) {
                const source=signal(null), error=signal("");
                NativePages.data(extension,scope).then(memo=>source.set(memo));
                const count=()=>source()?.().data?.storage.count ?? null;
                const root=element("view");
                insert(root,()=>label("Action count "+(count()??0)));
                insert(root,component(Button,{onPress:async()=>{
                    try { const previous=count(); await NativePages.setPreference(extension,scope,"count",(previous??0)+2,previous); }
                    catch (problem) { error.set(String(problem)); }
                },get children(){return label("Increment count");}}));
                insert(root,()=>label(error()));
                return root;
            }"#,
        "contracts":[]}).to_string().into_bytes();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "extension.nwx",
            "application/json",
            ImageData::new(package.clone()),
        )]
    });
    app.press_ready("label:Today")?;
    app.open_extension_manager()?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    assert!(!app.shows("text:Increment count"));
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
    app.press_ready("Increment count")?;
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
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Today")?;
    app.wait_for("text:Action count 2")?;
    app.press_ready("Increment count")?;
    app.wait_for("text:Action count 4")?;
    app.open_extension_manager()?;
    app.press_ready("text:Action fixture")?;
    app.wait_for("text:Action count 4")?;
    app.press_ready("Disable")?;
    app.wait_for_gone("text:Increment count", GONE)?;
    Ok(())
}
