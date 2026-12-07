//! Native record sheets and destructive confirmation above a pushed extension page.
#![cfg(feature = "extensions")]

mod common;
use common::*;

fn press_ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.press_ready(selector)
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
        r#"import {{element,text,append,insert,component,prop,bindProp}} from "nsh:rt";
import {{signal,effect}} from "nsh";
import {{Button}} from "nsh/base";
import {{NativePages}} from "naviwealth/native";
function label(value){{const node=element("text");append(node,text(value));return node;}}
function button(title,onPress,accessibilityLabel=title){{return component(Button,{{onPress,accessibilityLabel,get children(){{return label(title)}}}});}}
function view(render){{const root=element("view");insert(root,render);return root;}}
function data(props){{const source=signal(null);NativePages.data(props.extension,props.scope).then(value=>source.set(value));return ()=>source()?.().data;}}
export function Page(props){{
    const source=data(props);
    return view(()=>{{
      const d=source();if(!d)return null;if(!d.permissions.includes("read-records"))return label("Grant records");
      const day=d.today;
      const actions=[
        ["weight","open","Open saved weight",day],["weight","edit","Edit saved weight",day],["weight","delete","Delete saved weight",day],
        ["meal","open","Open saved meal",{meal_id}],["meal","edit","Edit saved meal",{meal_id}],["meal","delete","Delete saved meal",{meal_id}],
        ["garmin","open","Open saved Garmin",day]
      ];
      return actions.map(([kind,action,title,id])=>button(title,()=>NativePages.command(props.extension,props.scope,{{type:"record-action",record:{{kind,id,day}},action}})));
    }});
}}"#,
        meal_id = serde_json::to_string(&meal.id).unwrap()
    );
    let bytes = json!({
        "format":2,
        "manifest":{
            "id":"native-record-fixture","name":"Record actions fixture","version":"2.1","api":"3",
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
    app.open_extension_manager()?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-native-record-fixture")?;
    app.press_ready("text:Record actions fixture")?;
    app.press_ready("text:/^Read saved records and draft summaries/")?;
    app.press_ready("Open extension page")?;
    app.wait_for("Open saved weight")?;
    press_ready(&mut app, "Open saved weight")?;
    app.wait_for("Edit weight")?;
    app.press_ready("task-sheet >> label:Back")?;
    app.wait_for("Edit saved weight")?;
    press_ready(&mut app, "Edit saved weight")?;
    app.wait_for("Save weight")?;
    app.clear_ready("label:Weight")?;
    app.type_ready("label:Weight", "71.2")?;
    app.press_ready("Save weight")?;
    app.wait_for("Delete saved weight")?;
    assert_eq!(stored_weights(dir.path()), [(today().to_string(), 71.2)]);
    confirm_after_action(&mut app, "Delete saved weight", "Cancel")?;
    app.wait_for("Delete saved weight")?;
    assert_eq!(stored_weights(dir.path()).len(), 1);
    confirm_after_action(&mut app, "Delete saved weight", "Delete")?;
    app.wait_for("Undo")?;
    assert!(stored_weights(dir.path()).is_empty());
    app.press_ready("Undo")?;
    app.wait_for("Open saved meal")?;
    assert_eq!(stored_weights(dir.path()).len(), 1);

    press_ready(&mut app, "Open saved meal")?;
    app.wait_for("text:Native lunch")?;
    app.press_ready("label:Close")?;
    app.wait_for("Edit saved meal")?;
    press_ready(&mut app, "Edit saved meal")?;
    app.wait_for("Edit meal")?;
    app.press_ready("label:Back")?;
    app.wait_for("Delete saved meal")?;
    confirm_after_action(&mut app, "Delete saved meal", "Delete meal")?;
    app.wait_for("Undo")?;
    assert!(navi_health::store::meals(&db).unwrap().is_empty());
    app.press_ready("Undo")?;
    app.wait_for("Open saved Garmin")?;
    assert_eq!(navi_health::store::meals(&db).unwrap(), vec![meal]);

    press_ready(&mut app, "Open saved Garmin")?;
    app.wait_for("text:/^(4,321|4321)$/")?;
    app.press_ready("label:Close")?;
    app.wait_for("Open saved weight")?;
    Ok(())
}
