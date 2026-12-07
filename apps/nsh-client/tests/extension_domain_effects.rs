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
    app.press_ready("label:Today")?;
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for(&format!("id:extension-{id}"))?;
    app.press_ready(&format!("text:{name}"))?;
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
    let bytes=json!({"format":1,"manifest":{"id":"batch-proposer","name":"Batch proposer","version":"2.1","api":"2","slots":["extension-page"],"permissions":["propose-records"],"draft_kinds":["money","meal","weight"]},"script":script,"contracts":[]}).to_string();
    install(
        &mut app,
        "batch-proposer",
        "Batch proposer",
        bytes.as_bytes(),
    )?;
    app.press_ready("Open extension page")?;
    app.wait_for("Drafts need permission")?;
    assert!(!app.shows("Prepare lunch batch"));
    app.press_ready("label:Back")?;
    app.press_ready("text:/^Prepare record drafts/")?;
    app.press_ready("Open extension page")?;
    app.wait_for("Prepare lunch batch")?;
    let count = |table: &str| -> i64 {
        db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap()
    };
    app.press_ready("Invalid batch")?;
    app.wait_for("Could not complete the extension action.")?;
    assert_eq!(count("capture_drafts"), 0);
    app.press_ready("Prepare lunch batch")?;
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
    app.press_ready("label:Conversation")?;
    app.wait_for("Confirm and save (3)")?;
    assert_eq!(count("capture_drafts"), 1);
    app.press_ready("label:Account, Choose account")?;
    app.press_ready("label:Cash, Bank account · CNY")?;
    app.press_ready("Confirm and save (3)")?;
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
    app.press_ready("Undo")?;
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
    app.press_ready("Open extension page")?;
    app.wait_for("text:/^允许读取健康汇总后/")?;
    assert!(!app.shows("text:70.5 kg"));
    app.press_ready("label:Back")?;
    app.press_ready("text:/^Read recent health series/")?;
    app.press_ready("text:/^Prepare record drafts/")?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:70.5 kg")?;
    app.wait_for("text:300.0 kcal")?;
    app.wait_for("text:共记录 1 天；缺测日不插值。")?;
    app.press_ready("近 30 天")?;
    app.wait_for("text:共记录 2 天；缺测日不插值。")?;
    app.press_ready("查看最近实测详情")?;
    app.wait_for("text:当日健康记录")?;
    app.wait_for("text:70.5 kg")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:共记录 2 天；缺测日不插值。")?;
    assert!(!app.shows("预览体重草稿"));
    app.type_ready("label:实测体重（kg）", "68.4")?;
    app.press_ready("Save 实测体重（kg）")?;
    app.wait_for("预览体重草稿")?;
    app.press_ready("预览体重草稿")?;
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
    app.press_ready("Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(weight(), 68.4);
    app.press_ready("Undo")?;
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
        if (a.event.id === 'advance') return {state:{...state,count:count+1},effect:{type:'query',id:'next',query:{type:'portfolio',accounts:{offset:0,limit:8},holdings:{offset:0,limit:8},debts:{offset:0,limit:8}}}};
        if (a.event.id === 'fail') return {state:{...state,count:99},effect:{type:'query',id:'bad',query:{type:'portfolio',accounts:{offset:0,limit:8},holdings:{offset:0,limit:8},debts:{offset:0,limit:8}}}};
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
    let bytes = json!({"format":1,"manifest":{"id":"state-probe","name":"State probe","version":"2.1","api":"2","slots":["extension-page"],"permissions":["read-portfolio"]},"script":script,"contracts":[]}).to_string();
    install(&mut app, "state-probe", "State probe", bytes.as_bytes())?;
    app.press_ready("text:Read current portfolio (account balances and holdings)")?;
    app.press_ready("Open extension page")?;
    app.wait_for("Step 0 / none")?;
    app.press_ready("Advance state")?;
    app.wait_for("Step 1 / none")?;
    app.press_ready("Fail state")?;
    app.wait_for("Could not complete the extension action.")?;
    app.wait_for("Step 1 / none")?;
    assert!(!app.shows("Step 99 / none"));
    app.type_ready("label:Local filter", "coffee")?;
    app.press_ready("Save Local filter")?;
    app.wait_for("Step 1 / coffee")?;
    app.press_ready("label:Increase Keep preference")?;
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
    app.press_ready("label:Back")?;
    app.press_ready("Open extension page")?;
    app.wait_for("Step 0 / none")?;
    app.press_ready("Advance state")?;
    app.wait_for("Step 1 / none")?;
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Today")?;
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.press_ready("text:State probe")?;
    app.press_ready("Open extension page")?;
    app.wait_for("Step 0 / none")?;
    Ok(())
}

#[test]
fn records_provider_pages_all_native_kinds_and_opens_confirmed_workflows() -> Result<(), String> {
    use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};
    use navi_finance::{
        account::{Account, defaults},
        currency::Currency,
        journal,
    };
    use naviwealth_app::domain::capture::{Draft, Record, Status};
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let day = today();
    let now = day
        .0
        .at(8, 0, 0, 0)
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .unwrap()
        .timestamp()
        .as_millisecond();
    for index in 1..=9 {
        let currency = if index == 9 {
            Currency::HKD
        } else {
            Currency::CNY
        };
        let own = Account::parse("资产:Record test cash")
            .unwrap()
            .in_currency(currency);
        let entry = journal::Entry {
            id: format!("record-{index:02}"),
            at: day.0.at(10 + index, 0, 0, 0),
            payee: format!("Ledger item {index:02}"),
            note: format!("Search note {index:02}"),
            source: Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(
                entry,
                &own,
                &defaults::other_expense().in_currency(currency),
                1234,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let mut meal = food_meal("Record lunch", 100., Nutrients::new(130., 3., 25., 1.));
    meal.logged_at_ms = now;
    navi_health::store::save_meal(&db, &meal).unwrap();
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,?3)",
        rusqlite::params![day.to_string(), 70.5, now],
    )
    .unwrap();
    let garmin = navi_health::garmin::GarminDay {
        day: day.to_string(),
        steps: Some(4321),
        ..Default::default()
    };
    db.execute(
        "INSERT INTO garmin_days(day,body,fetched_at_ms) VALUES(?1,?2,?3)",
        rusqlite::params![
            day.to_string(),
            serde_json::to_string(&garmin).unwrap(),
            now
        ],
    )
    .unwrap();
    let event = StoredEvent {
        id: "00000000000000000000000000000001".into(),
        extension_id: "events".into(),
        extension_name: "通用事件".into(),
        kind: RecordKind {
            id: "coffee".into(),
            name: "咖啡".into(),
            value: ValueSpec::Quantity {
                unit: "杯".into(),
                step: 1,
            },
            pinned: true,
        },
        day: day.to_string(),
        at_ms: now,
        value: EventValue::Quantity(2),
    };
    db.execute(
        "INSERT INTO ext_events VALUES(?1,'events',?2)",
        rusqlite::params![event.id, serde_json::to_string(&event).unwrap()],
    )
    .unwrap();
    let draft = Draft {
        id: "capture-pending".into(),
        created_at_ms: now,
        input: "SECRET_UNSENT_DRAFT".into(),
        correction: String::new(),
        photo: None,
        attachments: vec![],
        answers: vec![],
        records: vec![Record::Weight {
            day: day.plus_days(-1),
            kg: 69.2,
        }],
        evidence: vec![],
        question: String::new(),
        transcript: vec![],
        status: Status::Ready,
        model: String::new(),
        extension_origin: None,
        legacy_meal: None,
    };
    db.execute(
        "INSERT INTO capture_drafts(id,created_at_ms,body) VALUES(?1,?2,?3)",
        rusqlite::params![draft.id, now, serde_json::to_string(&draft).unwrap()],
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.press_ready("text:记录总览")?;
    app.press_ready("text:/^Read saved records and draft summaries/")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Records")?;
    app.wait_for("text:/^允许读取记录后/")?;
    assert!(!app.shows("Ledger item 09"));
    app.press_ready("label:Today")?;
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.press_ready("text:记录总览")?;
    app.press_ready("text:/^Read saved records and draft summaries/")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Records")?;
    app.wait_for("Ledger item 09")?;
    app.wait_for("text:共 13 条记录")?;
    app.wait_for("text:共 1 条待审核草稿")?;
    app.wait_for("text:13 条记录")?;
    app.wait_for("text:净支出 CNY 98.72")?;
    app.wait_for("text:净支出 HKD 12.34")?;
    app.wait_for("text:饮食 130.0 kcal")?;
    app.wait_for("text:体重 70.5 kg")?;
    app.wait_for("text:有 Garmin 记录")?;
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|text| text.contains("SECRET_UNSENT_DRAFT"))
    );
    app.press_ready("下一页记录")?;
    app.wait_for("text:第 9–13 / 共 13 条记录")?;
    app.wait_for("text:13 条记录")?;
    app.wait_for("text:净支出 CNY 98.72")?;
    app.wait_for("text:净支出 HKD 12.34")?;
    app.wait_for("Record lunch")?;
    app.wait_for("text:/.*(4,321|4321).*/")?;
    app.wait_for("咖啡")?;
    app.press_ready("label:记录类型: 交易")?;
    app.wait_for("Ledger item 09")?;
    app.wait_for("text:共 9 条记录")?;
    app.wait_for("text:共 1 条待审核草稿")?;
    app.press_ready("id:extension-action-toggle-filters")?;
    app.type_ready("label:搜索记录", "Search note 09")?;
    app.press_ready("Save 搜索记录")?;
    app.wait_for("text:共 1 条记录")?;
    app.wait_for("text:当日符合筛选 1 条 · 全日汇总")?;
    app.wait_for("text:共 1 条待审核草稿")?;
    app.press_ready("Ledger item 09")?;
    app.wait_for("text:记录详情")?;
    app.wait_for("打开原生记录")?;
    app.press_ready("打开原生记录")?;
    app.wait_for("text:Details")?;
    app.press_ready("label:Close")?;
    app.wait_for("编辑记录")?;
    app.press_ready("编辑记录")?;
    app.wait_for("label:Amount")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "14.20")?;
    app.press_ready("Save transaction")?;
    app.wait_until("删除记录可用 after edit", GONE, |screen| {
        screen.enabled("删除记录").unwrap_or(false)
    })?;
    assert_eq!(
        repository::transactions(&db)
            .unwrap()
            .iter()
            .find(|t| t.id == "record-09")
            .unwrap()
            .own_postings()
            .next()
            .unwrap()
            .amount,
        -1420
    );
    app.answer_dialogs_myself();
    let dialogs = app.screen().dialogs().len();
    app.press_ready("删除记录")?;
    app.wait_until("native delete confirmation", GONE, |screen| {
        screen.dialogs().len() > dialogs
    })?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 9);
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Cancel".into()))?;
    app.wait_until("删除记录可用 after cancel", GONE, |screen| {
        screen.enabled("删除记录").unwrap_or(false)
    })?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 9);
    let dialogs = app.screen().dialogs().len();
    app.press_ready("删除记录")?;
    app.wait_until("native delete confirmation", GONE, |screen| {
        screen.dialogs().len() > dialogs
    })?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 9);
    app.answer_dialog(nsh_testing::DialogAnswer::Press(
        "Delete transaction".into(),
    ))?;
    app.wait_for("Undo")?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 8);
    app.press_ready("Undo")?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 9);
    app.press_ready("label:Back")?;
    app.wait_for("label:搜索记录")?;
    app.clear_ready("label:搜索记录")?;
    app.press_ready("Save 搜索记录")?;
    app.wait_for("text:共 9 条记录")?;
    app.wait_for("text:共 1 条待审核草稿")?;
    // Pending drafts are pinned regardless of the active transaction filter.
    assert!(!app.screen().matches("label:记录类型: 待审核草稿")?);
    app.wait_until("draft review available", GONE, |screen| {
        screen
            .enabled("id:extension-action-record-review-0")
            .unwrap_or(false)
    })?;
    app.press_ready("id:extension-action-record-review-0")?;
    app.wait_for("Confirm and save")?;
    let drafts: i64 = db
        .query_row("SELECT count(*) FROM capture_drafts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(drafts, 1);
    app.press_ready("Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(
        db.query_row(
            "SELECT kg FROM weights WHERE day=?1",
            [day.plus_days(-1).to_string()],
            |r| r.get::<_, f64>(0)
        )
        .unwrap(),
        69.2
    );
    app.press_ready("Undo")?;
    app.wait_for("Save undone")?;
    Ok(())
}

#[test]
fn records_provider_calendar_focus_body_and_pinned_drafts_use_native_utilities()
-> Result<(), String> {
    use jiff::{civil::date, tz::TimeZone};
    use navi_finance::{
        account::{Account, defaults},
        currency::Currency,
        journal,
    };
    use naviwealth_app::domain::capture::{Draft, Record, Status};
    use nsh_core::geometry::{Points, Size};
    use nsh_core::platform::{Locale, LocaleSettings};
    use nsh_testing::StubRoute;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let date = |d| Day(date(2026, 12, d));
    let fixed = TimeZone::UTC
        .to_timestamp(date(5).0.at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let ms = fixed.as_millisecond();
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-12-01',70.5,?1)",
        [ms],
    )
    .unwrap();
    for (d, steps) in [(1, 4321), (3, 6789)] {
        let value = navi_health::garmin::GarminDay {
            day: date(d).to_string(),
            steps: Some(steps),
            ..Default::default()
        };
        db.execute(
            "INSERT INTO garmin_days(day,body,fetched_at_ms) VALUES(?1,?2,?3)",
            rusqlite::params![value.day, serde_json::to_string(&value).unwrap(), ms],
        )
        .unwrap();
    }
    let own = Account::parse("资产:Calendar cash")
        .unwrap()
        .in_currency(Currency::CNY);
    repository::save(
        &db,
        &journal::spend(
            journal::Entry {
                id: "calendar-txn".into(),
                at: date(5).0.at(10, 0, 0, 0),
                payee: "Calendar expense".into(),
                note: String::new(),
                source: Source::Manual,
            },
            &own,
            &defaults::other_expense(),
            450,
        )
        .unwrap(),
    )
    .unwrap();
    for index in 0..5 {
        let draft = Draft {
            id: format!("calendar-draft-{index}"),
            created_at_ms: ms - index,
            input: format!("PRIVATE_CALENDAR_DRAFT_{index}"),
            correction: String::new(),
            photo: None,
            attachments: vec![],
            answers: vec![],
            records: vec![Record::Weight {
                day: date(4),
                kg: 69.0,
            }],
            evidence: vec![],
            question: String::new(),
            transcript: vec![],
            status: Status::Ready,
            model: String::new(),
            extension_origin: None,
            legacy_meal: None,
        };
        db.execute(
            "INSERT INTO capture_drafts(id,created_at_ms,body) VALUES(?1,?2,?3)",
            rusqlite::params![
                draft.id,
                draft.created_at_ms,
                serde_json::to_string(&draft).unwrap()
            ],
        )
        .unwrap();
    }
    let entries = vec![
        ("secret.garmin-key.v1".into(), "GCDC-fixture-key".into()),
        (
            "garmin.v1".into(),
            json!({"region":"china","last_sync_ms":ms,"energy_history_synced":true}).to_string(),
        ),
    ];
    let daily = json!({"data":[{"calendarDate":"2026-12-03","movement":{"steps":{"value":8888}}}]});
    let (send_held, held) = std::sync::mpsc::channel();
    let calls = AtomicUsize::new(0);
    let network = Arc::new(StubNetwork::new([
        (
            format!("POST {GARMIN_CN}/personalapitoken-service/*"),
            StubRoute::Response(raw(200, "aaa.bbb.ccc")),
        ),
        (
            format!("GET {GARMIN_CN}/usersummary-service/v2/dailysummaries*"),
            StubRoute::Handler(Arc::new(move |_, reply| {
                if calls.fetch_add(1, Ordering::Relaxed) == 0 {
                    send_held.send(reply).unwrap();
                } else {
                    reply.send(raw(200, &daily.to_string()));
                }
            })),
        ),
        (
            format!("GET {GARMIN_CN}/sleep-service/*"),
            StubRoute::Response(raw(200, "[]")),
        ),
        (
            format!("GET {GARMIN_CN}/hrv-service/*"),
            StubRoute::Response(raw(200, r#"{"hrvSummaries":[]}"#)),
        ),
    ]));
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        entries,
        Some(network.clone()),
        nsh_core::time::Clock::manual(now),
    );
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("Monday-first timezone", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
        e.locale_settings.time_zone = nsh_core::platform::TimeZone::parse("UTC").unwrap();
    })?;
    app.press_ready("label:Records")?;
    app.wait_for("text:共 4 条记录")?;
    app.wait_for("text:共 5 条待审核草稿")?;
    assert_eq!(
        app.screen().count("id:extension-action-record-review-0")?,
        1
    );
    app.press_ready("id:extension-action-drafts-next")?;
    app.wait_for_gone("id:extension-action-record-review-1", GONE)?;
    app.wait_for("id:extension-action-drafts-prev")?;
    app.press_ready("id:extension-action-drafts-prev")?;
    app.wait_for("id:extension-action-record-review-3")?;
    app.press_ready("label:记录类型: 身体")?;
    app.wait_for("text:共 3 条记录")?;
    app.wait_for("text:6789 步")?;
    app.press_ready("text:仅有体重的日期")?;
    app.wait_for("text:共 2 条记录")?;
    app.wait_for("text:体重 70.5 kg")?;
    app.wait_for("text:有 Garmin 记录")?;
    assert!(!app.screen().matches("text:6789 步")?);
    app.wait_for("text:共 5 条待审核草稿")?;

    app.press_ready("id:extension-action-open-calendar")?;
    app.wait_for("id:extension-heatmap")?;
    app.wait_for("text:2026-12-01 — 2026-12-05")?;
    app.wait_for("text:所选日期尚未完整同步 Garmin 数据。")?;
    assert!(network.requests().is_empty(), "{:?}", network.requests());
    assert!(!app.screen().matches("id:extension-action-day-2026-12-06")?);
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large calendar text", |e| e.font_scale = 1.3)?;
    let layout = app.screen().layout("id:extension-heatmap")?.unwrap();
    assert!(
        !layout.hidden
            && layout.bounds.origin.x.0 >= 0.0
            && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1,
        "{layout:?}"
    );
    app.set_environment("normal calendar text", |e| e.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    app.press_ready("id:extension-action-calendar-prev")?;
    app.wait_for("text:2026-11-01 — 2026-11-30")?;
    app.press_ready("id:extension-action-calendar-next")?;
    app.wait_for("text:2026-12-01 — 2026-12-05")?;
    app.press_ready("id:extension-action-day-2026-12-02")?;
    app.wait_for("text:记录日期")?;
    app.wait_for("text:此日期没有符合筛选的记录。")?;
    app.wait_for("text:共 5 条待审核草稿")?;
    app.press_ready("id:extension-action-focus-prev")?;
    app.wait_for("text:2 条记录")?;
    app.wait_for("id:extension-timeline-day-2026-12-01 >> text:Dec 1")?;
    app.wait_for("id:extension-timeline-day-2026-12-01 >> text:Tue")?;
    app.wait_for("text:体重 70.5 kg")?;
    app.wait_for("text:有 Garmin 记录")?;
    app.press_ready("id:extension-action-focus-next")?;
    app.wait_for("text:共 1 条记录")?;
    app.wait_for("text:6789 步")?;
    app.wait_for("text:所选日期的 Garmin 数据已覆盖。")?;
    assert!(network.requests().is_empty(), "{:?}", network.requests());
    app.press_ready("id:extension-action-sync-garmin")?;
    app.wait_for("text:/^正在同步 Garmin/")?;
    let reply = held
        .recv_timeout(GONE)
        .map_err(|_| "Garmin request not observed")?;
    assert!(!app.screen().matches("id:extension-action-sync-garmin")?);
    reply.send(raw(429, "Too Many Requests"));
    app.wait_for("text:Garmin 请求过于频繁，请稍后重试。")?;
    app.wait_for("重试同步 Garmin")?;
    app.press_ready("id:extension-action-sync-garmin")?;
    app.wait_for("text:所选日期的 Garmin 数据已覆盖。")?;
    app.wait_for("text:8888 步")?;
    let daily_requests: Vec<_> = network
        .requests()
        .into_iter()
        .filter(|r| r.url.contains("/v2/dailysummaries?"))
        .collect();
    assert_eq!(daily_requests.len(), 2);
    for request in daily_requests {
        assert!(
            request.url.contains("startDate=2026-12-03")
                && request.url.contains("endDate=2026-12-03"),
            "{request:?}"
        );
    }
    app.press_ready("label:Back")?;
    app.wait_for("id:extension-heatmap")?;
    app.press_ready("id:extension-action-day-2026-12-05")?;
    app.wait_for("Calendar expense")?;
    app.wait_for("text:净支出 CNY 4.50")?;
    app.press_ready("id:extension-action-all-days")?;
    app.wait_for("id:extension-action-toggle-filters")?;
    app.press_ready("id:extension-action-toggle-filters")?;
    app.wait_for("id:extension-action-period-30")?;

    app.press_ready("id:extension-action-statement-import")?;
    app.wait_for("text:Import statement")?;
    app.wait_for("Choose statement file")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:extension-action-new-entry")?;
    app.press_ready("id:extension-action-new-entry")?;
    app.wait_for("label:Message")?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM capture_drafts", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        5
    );
    Ok(())
}
