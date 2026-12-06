//! A single extension action prepares the ordinary cross-domain review batch,
//! and the health query uses the same bounded native series as its snapshot.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use navi_finance::{account::AccountPurpose, journal::Source, repository};

fn install(app: &mut Headless, id: &str, name: &str, bytes: &[u8]) -> Result<(), String> {
    let bytes = bytes.to_vec();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "extension.nwx",
            "application/json",
            ImageData::new(bytes.clone()),
        )]
    });
    app.press("label:Today")?;
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")?;
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for(&format!("id:extension-{id}"))?;
    app.press(&format!("text:{name}"))?;
    app.wait_for("text:Open extension page")
}

#[test]
fn one_record_command_prepares_and_confirms_a_cross_domain_batch_with_provenance()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed_accounts(dir.path(), &[("资产:Cash", Some(AccountPurpose::Bank))]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    let script = r#"function handle(request) {
      const api = request.api;
      if (!api.can('propose-records')) return {views:[{slot:request.slot,view:{type:'text',text:'Drafts need permission'}}]};
      if (api.event?.type === 'action') {
        const records = [
          {kind:'money',day:api.today,money:{kind:'expense',currency:'CNY',amount:'35.05',account:null,category:'支出:餐饮',payee:'Lunch'}},
          {kind:'meal', day:api.today, slot:'lunch', meal:{title:'Local lunch',foods:[{name:'Rice',grams:100,per_100g:{kcal:130,protein:2.7,carbs:28,fat:0.3}}]}},
          {kind:'weight',day:api.today,weight_kg:68.4}
        ];
        if (api.event.id === 'invalid') records[0].money.amount = 'not a number';
        return {effect:{type:'command',command:{type:'propose-records',records}}};
      }
      return {views:[{slot:request.slot,view:{type:'button',label:'Prepare lunch batch',action:'prepare'}},{slot:request.slot,view:{type:'button',label:'Invalid batch',action:'invalid'}}]};
    }"#;
    let bytes=json!({"manifest":{"id":"batch-proposer","name":"Batch proposer","version":"2.1","api":"2","slots":["extension-page"],"permissions":["propose-records"],"draft_kinds":["money","meal","weight"]},"script":script}).to_string();
    install(
        &mut app,
        "batch-proposer",
        "Batch proposer",
        bytes.as_bytes(),
    )?;
    app.press("Open extension page")?;
    app.wait_for("Drafts need permission")?;
    assert!(!app.shows("Prepare lunch batch"));
    app.press("label:Back")?;
    app.press("text:/^Prepare record drafts/")?;
    app.press("Open extension page")?;
    app.wait_for("Prepare lunch batch")?;
    let count = |table: &str| -> i64 {
        db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    };
    app.press("Invalid batch")?;
    app.wait_for("Could not complete the extension action.")?;
    assert_eq!(count("capture_drafts"), 0);
    app.press("Prepare lunch batch")?;
    app.wait_for("Confirm and save (3)")?;
    app.wait_for("label:Account, Choose account")?;
    assert!(!app.screen().enabled("Confirm and save (3)")?);
    assert!(repository::transactions(&db).unwrap().is_empty());
    assert_eq!(count("meals"), 0);
    assert_eq!(count("weights"), 0);
    let body: String = db
        .query_row("SELECT body FROM capture_drafts", [], |r| r.get(0))
        .unwrap();
    let draft: naviwealth_app::domain::capture::Draft = serde_json::from_str(&body).unwrap();
    let origin = draft.extension_origin.as_ref().unwrap();
    assert_eq!(
        (&origin.id[..], &origin.version[..]),
        ("batch-proposer", "2.1")
    );
    assert!(draft.model.is_empty());
    // Pending drafts are durable, not replayed. Restart before confirmation
    // and continue the same record card and exact origin.
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press("label:Conversation")?;
    app.wait_for("Confirm and save (3)")?;
    assert_eq!(count("capture_drafts"), 1);
    app.press("label:Account, Choose account")?;
    app.press("label:Cash, Bank account · CNY")?;
    app.press("Confirm and save (3)")?;
    app.wait_for("Saved 3 records")?;
    let entries = repository::transactions(&db).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].source,
        Source::Extension {
            id: "batch-proposer".into(),
            version: "2.1".into()
        }
    );
    assert_eq!(entries[0].own_postings().next().unwrap().amount, -3505);
    let meal = navi_health::store::meals(&db).unwrap().pop().unwrap();
    assert_eq!(meal.extension_origin.as_ref().unwrap().id, "batch-proposer");
    assert_eq!(meal.extension_origin.as_ref().unwrap().version, "2.1");
    assert!(meal.model.is_none() && meal.prompt_version.is_none());
    assert_eq!(meal.foods[0].source, FoodSource::ExtensionEstimate);
    assert_eq!(count("weights"), 1);
    app.press("Undo")?;
    app.wait_for("Save undone")?;
    assert!(repository::transactions(&db).unwrap().is_empty());
    assert_eq!(count("meals"), 0);
    assert_eq!(count("weights"), 0);
    Ok(())
}

#[test]
fn health_package_queries_exact_days_and_weight_uses_native_review() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let now = jiff::Timestamp::now().as_millisecond();
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,?3)",
        rusqlite::params![today().to_string(), 70.5, now],
    )
    .unwrap();
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,?3)",
        rusqlite::params![today().plus_days(-8).to_string(), 72.0, now - 8 * 86400000],
    )
    .unwrap();
    navi_health::store::save_meal(
        &db,
        &food_meal("Rice", 100.0, Nutrients::new(300.0, 5.0, 10.0, 2.0)),
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    install(
        &mut app,
        "health-overview",
        "健康记录",
        navi_extensions::examples::HEALTH_OVERVIEW,
    )?;
    app.press("Open extension page")?;
    app.wait_for("text:/^允许读取健康汇总后/")?;
    assert!(!app.shows("text:70.5 kg"));
    app.press("label:Back")?;
    app.press("text:/^Read recent health series/")?;
    app.press("text:/^Prepare record drafts/")?;
    app.press("Open extension page")?;
    app.wait_for("text:70.5 kg")?;
    app.wait_for("text:300.0 kcal")?;
    app.wait_for("text:共记录 1 天；缺测日不插值。")?;
    app.press("近 30 天")?;
    app.wait_for("text:共记录 2 天；缺测日不插值。")?;
    app.press("查看最近实测详情")?;
    app.wait_for("text:当日健康记录")?;
    app.wait_for("text:70.5 kg")?;
    app.press("label:Back")?;
    app.wait_for("text:共记录 2 天；缺测日不插值。")?;
    assert!(!app.shows("预览体重草稿"));
    app.type_text("label:实测体重（kg）", "68.4")?;
    app.press("Save 实测体重（kg）")?;
    app.wait_for("预览体重草稿")?;
    app.press("预览体重草稿")?;
    app.wait_for("Confirm and save")?;
    let weight = || -> f64 {
        db.query_row(
            "SELECT kg FROM weights WHERE day=?1",
            [today().to_string()],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(weight(), 70.5);
    app.press("Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(weight(), 68.4);
    app.press("Undo")?;
    app.wait_for("Save undone")?;
    assert_eq!(weight(), 70.5);
    Ok(())
}

#[test]
fn transient_state_is_staged_and_scoped_to_the_mounted_page() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    let script = r#"function handle(request) {
      const a = request.api;
      const state = a.state;
      const count = state.count ?? 0;
      if (a.event?.type === 'action') {
        if (a.event.id === 'advance') return {state:{...state,count:count+1},effect:{type:'query',id:'next',query:{type:'portfolio',accounts:{offset:0,limit:8},holdings:{offset:0,limit:8}}}};
        if (a.event.id === 'fail') return {state:{...state,count:99},effect:{type:'query',id:'bad',query:{type:'portfolio',accounts:{offset:0,limit:8},holdings:{offset:0,limit:8}}}};
      }
      if (a.event?.type === 'query-result' && a.event.id === 'bad') throw new Error('failed continuation');
      return {views:[
        {slot:request.slot,view:{type:'text',text:'Step '+count+' / '+(state.filter??'none')}},
        {slot:request.slot,view:{type:'control',control:{binding:'state',key:'filter',label:'Local filter',value:state.filter??'',spec:{type:'text',max_chars:20,allow_empty:true}}}},
        {slot:request.slot,view:{type:'control',control:{key:'preference',label:'Keep preference',value:a.storage.get('preference')??0,spec:{type:'stepper',min:0,max:3,step:1}}}},
        {slot:request.slot,view:{type:'button',label:'Advance state',action:'advance'}},
        {slot:request.slot,view:{type:'button',label:'Fail state',action:'fail'}}
      ]};
    }"#;
    let bytes = json!({"manifest":{"id":"state-probe","name":"State probe","version":"2.1","api":"2","slots":["extension-page"],"permissions":["read-portfolio"]},"script":script}).to_string();
    install(&mut app, "state-probe", "State probe", bytes.as_bytes())?;
    app.press("text:Read current portfolio (account balances and holdings)")?;
    app.press("Open extension page")?;
    app.wait_for("Step 0 / none")?;
    app.press("Advance state")?;
    app.wait_for("Step 1 / none")?;
    app.press("Fail state")?;
    app.wait_for("Could not complete the extension action.")?;
    app.wait_for("Step 1 / none")?;
    assert!(!app.shows("Step 99 / none"));
    app.type_text("label:Local filter", "coffee")?;
    app.press("Save Local filter")?;
    app.wait_for("Step 1 / coffee")?;
    app.press("label:Increase Keep preference")?;
    app.wait_for("Step 1 / coffee")?;
    let stored: String = db
        .query_row(
            "SELECT body FROM ext_storage WHERE ext='state-probe'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&stored).unwrap(),
        json!({"preference":1})
    );
    app.press("label:Back")?;
    app.press("Open extension page")?;
    app.wait_for("Step 0 / none")?;
    app.press("Advance state")?;
    app.wait_for("Step 1 / none")?;
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press("label:Today")?;
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")?;
    app.press("text:State probe")?;
    app.press("Open extension page")?;
    app.wait_for("Step 0 / none")?;
    Ok(())
}
