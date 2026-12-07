//! Typed private records use the same foreground lease and owner action path
//! as native queries. A successful command refreshes all views of its data.
#![cfg(feature = "extensions")]

mod common;
use common::*;

fn press_ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.press_ready(selector)
}

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()?;
    app.wait_for("id:extension-private-fixture")?;
    app.press_ready("text:Private fixture")?;
    app.wait_for("Open extension page")
}

#[test]
fn private_crud_is_atomic_indexed_and_refreshes_each_mounted_view() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    let script = r#"import {element,text,append,insert,component,prop,bindProp} from "nsh:rt";
import {signal,effect} from "nsh";
import {Button} from "nsh/base";
import {NativePages} from "naviwealth/native";
function label(value){const node=element("text");append(node,text(value));return node;}
function button(title,onPress,accessibilityLabel=title){return component(Button,{onPress,accessibilityLabel,get children(){return label(title)}});}
function view(render){const root=element("view");insert(root,render);return root;}
function data(props){const source=signal(null);NativePages.data(props.extension,props.scope).then(value=>source.set(value));return ()=>source()?.().data;}
function Rows(props,pageMode){
  const source=data(props),rows=signal(null),marker=signal(false),error=signal("");
  const query=()=>({type:"private-rows",table:"entries",index:"by-day",equals:{day:source().today},page:{offset:0,limit:1},descending:false});
  const read=()=>NativePages.query(props.extension,props.scope,query()).then(value=>value.page);
  const refresh=()=>read().then(value=>rows.set(value));
  effect(()=>{if(source())refresh();});
  const row=(id,label,amount)=>({id,values:{day:source().today,label,amount,units:1,done:false}});
  const put=row=>({type:"insert",table:"entries",row});
  async function command(operations){
    error.set("");
    try{
      // The native component owns stale row selection; it compares the exact
      // displayed page before committing an owner-selected operation.
      const current=await read();
      if(JSON.stringify(current)!==JSON.stringify(rows())){error.set("This extension view has changed");return;}
      await NativePages.command(props.extension,props.scope,{type:"private-transaction",operations});
      await refresh();
    }catch(e){error.set("Could not complete the extension action.");}
  }
  async function remember(){
    const previous=source().storage.legacy??null;
    if(previous===null)await NativePages.setPreference(props.extension,props.scope,"legacy","kept",null);
    marker.set(true);
  }
  return view(()=>{
    const p=rows();if(!p)return null;
    const content=[label("Private entries: "+p.total+" / "+p.items.map(r=>r.values.label+" "+r.values.amount).join(", "))];
    if(!pageMode)return content;
    content.push(label("Local marker "+(marker()?"on":"off")));
    if(p.total===0)content.push(button("Add private rows",()=>command([put(row("first","First","12.34")),put(row("second","Second","23.45"))])));
    if(p.total===1)content.push(button("Remove remaining row",()=>command([{type:"delete",table:"entries",id:"second"}])));
    if(p.total===2){
      content.push(button("Update first row",()=>command([{type:"update",table:"entries",row:row("first","Updated","45.67")}])));
      content.push(button("Fail whole transaction",()=>command([put(row("third","Should not exist","99.99")),put(row("first","First","12.34"))])));
      content.push(button("Remove first row",()=>command([{type:"delete",table:"entries",id:"first"}])));
    }
    content.push(button("Remember local marker",remember),label(error()));
    return content;
  });
}
export function Page(props){return Rows(props,true);}
export function Contribution(props){return Rows(props,false);}
"#;
    let package = json!({
        "format":2,
        "manifest":{
            "id":"private-fixture","name":"Private fixture","version":"1","api":"3",
            "slots":["today-cards","extension-page"],
            "private_data":{"version":1,"tables":[{
                "name":"entries",
                "fields":[{"name":"day","type":"day"},{"name":"label","type":"text"},{"name":"amount","type":"decimal"},
                    {"name":"units","type":"integer"},{"name":"done","type":"boolean"}],
                "indexes":[{"name":"by-day","fields":["day"]}]
            }]}
        },
        "script":script,
        "contracts":[]
    }).to_string().into_bytes();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "private.nwx",
            "application/json",
            ImageData::new(package.clone()),
        )]
    });
    app.press_ready("label:Today")?;
    app.open_extension_manager()?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-private-fixture")?;
    app.press_ready("text:Private fixture")?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Private entries: 0 / ")?;
    app.wait_for("Local marker off")?;
    press_ready(&mut app, "Remember local marker")?;
    app.wait_for("Local marker on")?;
    press_ready(&mut app, "Add private rows")?;
    app.wait_for("text:Private entries: 2 / First 12.34")?;
    app.wait_for("Local marker on")?;
    press_ready(&mut app, "Update first row")?;
    app.wait_for("text:Private entries: 2 / Updated 45.67")?;
    app.wait_for("Local marker on")?;
    press_ready(&mut app, "Fail whole transaction")?;
    app.wait_for("Could not complete the extension action.")?;
    app.wait_for("text:Private entries: 2 / Updated 45.67")?;
    assert!(!app.shows("Should not exist"));
    press_ready(&mut app, "Remove first row")?;
    app.wait_for("text:Private entries: 1 / Second 23.45")?;
    app.wait_for("Local marker on")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let successful_actions: i64 = db
        .query_row(
            "SELECT count(*) FROM ext_audit WHERE ext='private-fixture' AND event='action-ran'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    // Three durable transactions; the local marker is component state and its
    // private preference has a separate control-changed receipt.
    assert_eq!(successful_actions, 3);
    let prior: String = db
        .query_row(
            "SELECT body FROM ext_storage WHERE ext='private-fixture'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&prior).unwrap(),
        json!({"legacy":"kept"})
    );
    for _ in 0..4 {
        app.press_ready("label:Back")?;
    }
    app.wait_for("text:Private entries: 1 / Second 23.45")?;
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.wait_for("text:Private entries: 1 / Second 23.45")?;
    manager(&mut app)?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Private entries: 1 / Second 23.45")?;
    app.wait_for("Local marker off")?;

    // A previously accepted action cannot erase data changed before its tap.
    // Deliberately write a valid replacement outside the app publication seam
    // to exercise the action freshness check rather than the normal refresh.
    let body = || -> String {
        db.query_row(
            "SELECT body FROM ext_private_data WHERE ext='private-fixture'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    let mut changed: navi_extensions::PrivateDatabase = serde_json::from_str(&body()).unwrap();
    changed.tables.get_mut("entries").unwrap()[0]
        .values
        .insert("label".into(), json!("Replaced"));
    changed.check().unwrap();
    let encoded = serde_json::to_string(&changed).unwrap();
    db.execute(
        "UPDATE ext_private_data SET body=?1 WHERE ext='private-fixture'",
        [&encoded],
    )
    .unwrap();
    app.press_ready("Remove remaining row")?;
    app.wait_for("text:/^This extension view has changed/")?;
    assert_eq!(body(), encoded);
    app.press_ready("label:Back")?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Private entries: 1 / Replaced 23.45")?;
    app.press_ready("label:Back")?;
    app.press_ready("Disable")?;
    app.wait_for("text:Disabled")?;
    assert_eq!(body(), encoded);
    app.press_ready("Enable")?;
    app.wait_for("Open extension page")?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Private entries: 1 / Replaced 23.45")?;
    Ok(())
}
