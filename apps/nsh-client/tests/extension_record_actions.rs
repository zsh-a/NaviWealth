//! Native record sheets and destructive confirmation above a pushed extension page.
#![cfg(feature = "extensions")]

mod common;
use common::*;

fn press_ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_until(selector, GONE, |screen| {
        screen.enabled(selector).unwrap_or(false)
    })?;
    app.press(selector)
}

fn confirm_after_action(app: &mut Headless, selector: &str, answer: &str) -> Result<(), String> {
    app.answer_dialogs_myself();
    let dialogs = app.screen().dialogs().len();
    press_ready(app, selector)?;
    app.wait_until("native record confirmation", GONE, |screen| {
        screen.dialogs().len() > dialogs
    })?;
    app.answer_dialog(nsh_testing::DialogAnswer::Press(answer.into()))
}

#[test]
fn pushed_extension_page_uses_native_health_and_meal_actions() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let meal = food_meal("Native lunch", 100.0, Nutrients::new(130., 3., 25., 1.));
    navi_health::store::save_meal(&db, &meal).unwrap();
    seed_weight(dir.path(), 70.5);
    let garmin = navi_health::garmin::GarminDay {
        day: today().to_string(),
        steps: Some(4321),
        ..Default::default()
    };
    db.execute(
        "INSERT INTO garmin_days(day,body,fetched_at_ms) VALUES(?1,?2,0)",
        rusqlite::params![today().to_string(), serde_json::to_string(&garmin).unwrap()],
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let script = format!(
        r#"function handle(request) {{
            const api = request.api;
            if (!api.can('read-records')) {{
                return {{views:[{{slot:request.slot,view:{{type:'text',text:'Grant records'}}}}]}};
            }}
            const actions = [
                ['weight','open','Open saved weight',api.today],
                ['weight','edit','Edit saved weight',api.today],
                ['weight','delete','Delete saved weight',api.today],
                ['meal','open','Open saved meal',{meal_id}],
                ['meal','edit','Edit saved meal',{meal_id}],
                ['meal','delete','Delete saved meal',{meal_id}],
                ['garmin','open','Open saved Garmin',api.today],
            ];
            if (api.event?.type === 'action') {{
                const [kind,action,,id] = actions[Number(api.event.id.slice(1))];
                return {{effect:{{type:'command', command:{{type:'record-action',record:{{kind,id,day:api.today}},action}}}}}};
            }}
            return {{views:actions.map((a,i)=>({{slot:request.slot,view:{{type:'button',label:a[2],action:'a'+i}}}}))}};
        }}"#,
        meal_id = serde_json::to_string(&meal.id).unwrap()
    );
    let bytes = json!({
        "format":1,
        "manifest":{
            "id":"native-record-fixture","name":"Record actions fixture","version":"2.1","api":"2",
            "slots":["extension-page"],"permissions":["read-records"],
            "inputs":{"records":{"days":7,"kinds":["meal","weight","garmin"]}}
        },
        "script":script,
        "contracts":[]
    })
    .to_string()
    .into_bytes();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "extension.nwx",
            "application/json",
            ImageData::new(bytes.clone()),
        )]
    });
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")?;
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-native-record-fixture")?;
    app.press("text:Record actions fixture")?;
    app.press("text:/^Read saved records and draft summaries/")?;
    app.press("Open extension page")?;
    app.wait_for("Open saved weight")?;
    press_ready(&mut app, "Open saved weight")?;
    app.wait_for("Edit weight")?;
    app.press("task-sheet >> label:Back")?;
    app.wait_for("Edit saved weight")?;
    press_ready(&mut app, "Edit saved weight")?;
    app.wait_for("Save weight")?;
    app.clear("label:Weight")?;
    app.type_text("label:Weight", "71.2")?;
    app.press("Save weight")?;
    app.wait_for("Delete saved weight")?;
    assert_eq!(stored_weights(dir.path()), [(today().to_string(), 71.2)]);
    confirm_after_action(&mut app, "Delete saved weight", "Cancel")?;
    app.wait_for("Delete saved weight")?;
    assert_eq!(stored_weights(dir.path()).len(), 1);
    confirm_after_action(&mut app, "Delete saved weight", "Delete")?;
    app.wait_for("Undo")?;
    assert!(stored_weights(dir.path()).is_empty());
    app.press("Undo")?;
    app.wait_for("Open saved meal")?;
    assert_eq!(stored_weights(dir.path()).len(), 1);

    press_ready(&mut app, "Open saved meal")?;
    app.wait_for("text:Native lunch")?;
    app.press("label:Close")?;
    app.wait_for("Edit saved meal")?;
    press_ready(&mut app, "Edit saved meal")?;
    app.wait_for("Edit meal")?;
    app.press("label:Back")?;
    app.wait_for("Delete saved meal")?;
    confirm_after_action(&mut app, "Delete saved meal", "Delete meal")?;
    app.wait_for("Undo")?;
    assert!(navi_health::store::meals(&db).unwrap().is_empty());
    app.press("Undo")?;
    app.wait_for("Open saved Garmin")?;
    assert_eq!(navi_health::store::meals(&db).unwrap(), vec![meal]);

    press_ready(&mut app, "Open saved Garmin")?;
    app.wait_for("text:/^(4,321|4321)$/")?;
    app.press("label:Close")?;
    app.wait_for("Open saved weight")?;
    Ok(())
}
