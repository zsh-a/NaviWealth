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
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.wait_for("id:extension-private-fixture")?;
    app.press_ready("text:Private fixture")?;
    app.wait_for("Open extension page")
}

#[test]
fn private_crud_is_atomic_indexed_and_refreshes_each_mounted_view() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    let script = r#"function handle({slot,api}) {
        const query = {type:'query', id:'today-entries',query:{
            type:'private-rows',table:'entries',index:'by-day',equals:{day:api.today},
            page:{offset:0,limit:1},descending:false}};
        const row = (id,label,amount) => ({id,values:{day:api.today,label,amount,units:1,done:false}});
        const first = row('first','First','12.34');
        const second = row('second','Second','23.45');
        const put = row => ({type:'insert',table:'entries',row});
        const command = operations => ({effect:{type:'command',command:{type:'private-transaction',operations}}});
        if (api.event?.type === 'action') {
            switch (api.event.id) {
                case 'add': return command([put(first),put(second)]);
                case 'update': return command([{type:'update',table:'entries',row:row('first','Updated','45.67')}]);
                case 'remove': return command([{type:'delete',table:'entries',id:'first'}]);
                case 'remove-second': return command([{type:'delete',table:'entries',id:'second'}]);
                case 'bad': return command([put(row('third','Should not exist','99.99')),put(first)]);
                case 'remember': return {state:{marker:true},effect:query};
            }
        }
        if (api.event?.type !== 'query-result') return {effect:query};
        const page=api.event.value.page;
        const summary='Private entries: '+page.total+' / '+page.items.map(r=>r.values.label+' '+r.values.amount).join(', ');
        const views=[{slot,view:{type:'text',text:summary}}];
        if (slot==='extension-page') {
            views.push({slot,view:{type:'text',text:'Local marker '+(api.state.marker?'on':'off')}});
            if (page.total===0) views.push({slot,view:{type:'button',label:'Add private rows',action:'add'}});
            if (page.total===1) views.push({slot,view:{type:'button',label:'Remove remaining row',action:'remove-second'}});
            if (page.total===2) {
                views.push({slot,view:{type:'button',label:'Update first row',action:'update'}});
                views.push({slot,view:{type:'button',label:'Fail whole transaction',action:'bad'}});
                views.push({slot,view:{type:'button',label:'Remove first row',action:'remove'}});
            }
            views.push({slot,view:{type:'button',label:'Remember local marker',action:'remember'}});
        }
        return {views,...(!api.storage.get('legacy')?{storage:{legacy:'kept'}}:{})};
    }"#;
    let package = json!({
        "format":1,
        "manifest":{
            "id":"private-fixture","name":"Private fixture","version":"1","api":"2",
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
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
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
    // Three durable transactions and the transient marker action; retries,
    // query-only redraws and the failed atomic batch are never extra successes.
    assert_eq!(successful_actions, 4);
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
