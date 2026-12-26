//! A single extension action prepares the ordinary cross-domain review batch,
//! and the health query uses the same bounded native series as its snapshot.
use crate::common;
use common::*;
use navi_finance::{account::AccountPurpose, journal::Source, repository};

fn install(app: &mut Headless, id: &str, name: &str, bytes: &[u8]) -> Result<(), String> {
    let bytes = bytes.to_vec();
    pick_extension_source(app, "extension.nshpkg", &bytes);
    app.press_ready("label:Today")?;
    app.open_extension_manager()?;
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
    let script = r#"import {element,text,append,insert,component,prop,bindProp} from "nsh:rt";
import {signal,effect} from "nsh";
import {Button} from "nsh/base";
import {NativePages} from "naviwealth/native";
function label(value){const node=element("text");append(node,text(value));return node;}
function button(title,onPress,accessibilityLabel=title){return component(Button,{onPress,accessibilityLabel,get children(){return label(title)}});}
function view(render){const root=element("view");insert(root,render);return root;}
function data(props){const source=signal(null);NativePages.data(props.extension,props.scope).then(value=>source.set(value));return ()=>source()?.().data;}
export function Page(props){
    const source=data(props),error=signal("");
    async function prepare(invalid){
        error.set("");
        const day=source().today;
        const records=[
          {kind:"money",day,money:{kind:"expense",currency:"CNY",amount:invalid?"not a number":"35.05",account:null,category:"支出:餐饮",payee:"Lunch"}},
          {kind:"meal",day,slot:"lunch",meal:{title:"Local lunch",foods:[{name:"Rice",grams:100,per_100g:{kcal:130,protein:2.7,carbs:28,fat:0.3}}]}},
          {kind:"weight",day,weight_kg:68.4}
        ];
        try{await NativePages.command(props.extension,props.scope,{type:"propose-records",records});}
        catch(e){error.set("Could not complete the extension action.");}
    }
    return view(()=>{const d=source();return !d?null:!d.permissions.includes("propose-records")?label("Drafts need permission"):[
      button("Prepare lunch batch",()=>prepare(false)),button("Invalid batch",()=>prepare(true)),label(error())
    ];});
}"#;
    let bytes=json!({"manifest":{"id":"batch-proposer","name":"Batch proposer","version":"2.1.0","api":"4","slots":["extension-page"],"permissions":["propose-records"],"draft_kinds":["money","meal","weight"]},"script":script}).to_string();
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
    app.open_extension_section("Permissions")?;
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
    let draft: naviwealth_app::features::capture::model::Draft =
        serde_json::from_str(&body).unwrap();
    let origin = draft.extension_origin.as_ref().unwrap();
    assert_eq!(
        (&origin.id[..], &origin.version[..]),
        ("batch-proposer", "2.1.0")
    );
    assert!(draft.model.is_empty());
    // Pending drafts are durable, not replayed. Restart before confirmation
    // and continue the same record card and exact origin.
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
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
            version: "2.1.0".into()
        }
    );
    assert_eq!(entries[0].own_postings().next().unwrap().amount, -3505);
    let meal = navi_health::store::meals(&db).unwrap().pop().unwrap();
    assert_eq!(meal.extension_origin.as_ref().unwrap().id, "batch-proposer");
    assert_eq!(meal.extension_origin.as_ref().unwrap().version, "2.1.0");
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
fn transient_state_is_staged_and_scoped_to_the_mounted_page() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    let script = r#"import {element,text,append,insert,component,prop,bindProp} from "nsh:rt";
import {signal,effect} from "nsh";
import {Button} from "nsh/base";
import {NativePages} from "naviwealth/native";
function label(value){const node=element("text");append(node,text(value));return node;}
function button(title,onPress,accessibilityLabel=title){return component(Button,{onPress,accessibilityLabel,get children(){return label(title)}});}
function view(render){const root=element("view");insert(root,render);return root;}
function data(props){const source=signal(null);NativePages.data(props.extension,props.scope).then(value=>source.set(value));return ()=>source()?.().data;}
export function Page(props){
    const source=data(props),count=signal(0),draft=signal(""),filter=signal(""),error=signal("");
    const query={type:"portfolio",accounts:{offset:0,limit:8},holdings:{offset:0,limit:8},debts:{offset:0,limit:8}};
    async function advance(fail){
      error.set("");
      try{await NativePages.query(props.extension,props.scope,query);if(fail)throw new Error("failed continuation");count.update(value=>value+1);}
      catch(e){error.set("Could not complete the extension action.");}
    }
    const root=element("view");
    insert(root,()=>label("Step "+count()+" / "+(filter()||"none")));
    const input=element("input");
    prop(input,"accessibilityLabel","Local filter");prop(input,"maxLength",20);prop(input,"style",{minHeight:44});
    bindProp(input,"value",draft);prop(input,"onChange",({value})=>draft.set(value));
    append(root,input);
    insert(root,button("Save Local filter",()=>filter.set(draft())));
    insert(root,()=>source()?button("Increase Keep preference",async()=>{
      const previous=source().storage.preference??null;
      await NativePages.setPreference(props.extension,props.scope,"preference",(previous??0)+1,previous);
    }):null);
    insert(root,button("Advance state",()=>advance(false)));
    insert(root,button("Fail state",()=>advance(true)));
    insert(root,()=>label(error()));return root;
}"#;
    let bytes = json!({"manifest":{"id":"state-probe","name":"State probe","version":"2.1.0","api":"4","slots":["extension-page"],"permissions":["read-portfolio"]},"script":script}).to_string();
    install(&mut app, "state-probe", "State probe", bytes.as_bytes())?;
    app.open_extension_section("Permissions")?;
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
    app.wait_until("preference saved", GONE, |_| {
        db.query_row(
            "SELECT json_extract(body,'$.preference') FROM ext_storage WHERE ext='state-probe'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .is_ok_and(|value| value == 1)
    })?;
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
    app.open_extension_manager()?;
    app.press_ready("text:State probe")?;
    app.press_ready("Open extension page")?;
    app.wait_for("Step 0 / none")?;
    Ok(())
}

#[test]
fn records_provider_scrolls_all_native_kinds_and_opens_confirmed_workflows() -> Result<(), String> {
    use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};
    use navi_finance::{
        account::{Account, defaults},
        currency::Currency,
        journal,
    };
    use naviwealth_app::features::capture::model::{Draft, Record, Status};
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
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
    let garmin = navi_health::wearable::WearableDay {
        day: day.to_string(),
        steps: Some(4321),
        ..Default::default()
    };
    db.execute(
        "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,?3)",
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
        extension_name: "日常追踪".into(),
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
        attachments: vec![],
        answers: vec![],
        records: vec![Record::Weight {
            images: vec![],
            time: None,
            day: day.plus_days(-1),
            kg: 69.2,
        }],
        evidence: vec![],
        transcript: vec![],
        status: Status::Ready,
        model: String::new(),
        extension_origin: None,
    };
    db.execute(
        "INSERT INTO capture_drafts(id,created_at_ms,body) VALUES(?1,?2,?3)",
        rusqlite::params![draft.id, now, serde_json::to_string(&draft).unwrap()],
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.open_extension_manager()?;
    app.press_ready("text:记录总览")?;
    app.press_ready("Disable")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Records")?;
    app.wait_for("id:provider-unavailable")?;
    assert!(!app.shows("Ledger item 09"));
    app.press_ready("label:Today")?;
    app.open_extension_manager()?;
    app.press_ready("text:记录总览")?;
    app.press_ready("Enable")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Records")?;
    app.wait_for("Ledger item 09")?;
    app.wait_for("label:Records calendar · Records: 13")?;
    app.wait_for("text:Pending · 1")?;
    app.wait_for("label:Records calendar · Records: 13")?;
    app.wait_for("text:Net spent ¥98.72")?;
    app.wait_for("text:Net spent HK$12.34")?;
    // In a mixed day, the all-records header prioritizes spending.
    assert!(!app.shows("text:Meals 130 kcal"));
    assert!(!app.shows("text:Weight 70.5 kg"));
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|text| text.contains("SECRET_UNSENT_DRAFT"))
    );
    assert!(!app.screen().matches("label:下一页记录")?);
    // Scroll through the mixed kinds without replacing the date or summary.
    let mut seen = [false; 4];
    for _ in 0..12 {
        for (found, selector) in
            seen.iter_mut()
                .zip(["Record lunch", "text:4,321 steps", "咖啡", "text:70.5 kg"])
        {
            *found |= app
                .screen()
                .layout(selector)?
                .is_some_and(|row| !row.clipped);
        }
        if seen.iter().all(|found| *found) {
            break;
        }
        if app
            .scroll("id:pane-records", nsh_core::geometry::Points(250.0))
            .is_err()
        {
            break;
        }
    }
    assert_eq!(
        seen,
        [true; 4],
        "visible mixed rows: {:?}",
        app.screen().texts()
    );
    app.wait_for("label:Records calendar · Records: 13")?;
    app.wait_for("text:Net spent ¥98.72")?;
    app.wait_for("text:Net spent HK$12.34")?;
    app.press_ready("label:Records")?;
    app.press_ready("label:Record type: Transaction")?;
    app.wait_for("Ledger item 09")?;
    app.wait_for("label:Records calendar · Records: 9")?;
    app.wait_for("text:Pending · 1")?;
    app.press_ready("id:extension-action-toggle-filters")?;
    app.type_ready("label:Search records", "Search note 09")?;
    app.wait_for("label:Records calendar · Records: 1")?;
    app.wait_for("text:Matches: 1")?;
    assert!(!app.shows("text:Net spent ¥98.72"));
    app.set_environment("background", |e| {
        e.lifecycle = nsh_core::platform::Lifecycle::Background
    })?;
    app.set_environment("resume", |e| {
        e.lifecycle = nsh_core::platform::Lifecycle::Active
    })?;
    app.wait_for("text:Matches: 1")?;
    app.wait_for("label:Records calendar · Records: 1")?;
    app.wait_for("text:Pending · 1")?;
    app.press_ready("Ledger item 09")?;
    app.wait_for("task-sheet >> text:Spending")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("label:Amount")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "14.20")?;
    app.press_ready("Save transaction")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("Ledger item 09")?;
    app.press_ready("id:record-more")?;
    app.wait_for("task-sheet >> text:Delete transaction")?;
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
    app.press_sheet_action("text:Delete transaction")?;
    app.wait_until("native delete confirmation", GONE, |screen| {
        screen.dialogs().len() > dialogs
    })?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 9);
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Cancel".into()))?;
    app.wait_until("删除记录可用 after cancel", GONE, |screen| {
        screen
            .enabled("task-sheet >> text:Delete transaction")
            .unwrap_or(false)
    })?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 9);
    let dialogs = app.screen().dialogs().len();
    app.press_sheet_action("text:Delete transaction")?;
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
    app.wait_for("label:Search records")?;
    app.clear_ready("label:Search records")?;
    app.wait_for("label:Records calendar · Records: 9")?;
    app.wait_for("text:Pending · 1")?;
    // Pending drafts are pinned regardless of the active transaction filter.
    assert!(
        !app.screen()
            .matches("label:Record type: Drafts to review")?
    );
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
    use naviwealth_app::features::capture::model::{Draft, Record, Status};
    use nsh_core::{
        geometry::{Points, Size},
        platform::{Locale, LocaleSettings},
    };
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
        let value = navi_health::wearable::WearableDay {
            day: date(d).to_string(),
            steps: Some(steps),
            ..Default::default()
        };
        db.execute(
            "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,?3)",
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
            attachments: vec![],
            answers: vec![],
            records: vec![Record::Weight {
                images: vec![],
                time: None,
                day: date(4),
                kg: 69.0,
            }],
            evidence: vec![],
            transcript: vec![],
            status: Status::Ready,
            model: String::new(),
            extension_origin: None,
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
    let entries = garmin_preferences(
        "GCDC-fixture-key",
        json!({"region":"china","last_sync_ms":ms,"energy_history_synced":true}),
    );
    let network = garmin_cn();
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
    app.wait_for("label:Records calendar · Records: 4")?;
    app.wait_for("text:Pending · 5")?;
    assert!(!app.shows("id:extension-action-record-review-0"));
    app.press_ready("id:extension-action-pending-summary")?;
    app.wait_for("id:extension-action-record-review-0")?;
    assert_eq!(
        app.screen().count("id:extension-action-record-review-0")?,
        1
    );
    common::tab::scroll_until(
        &mut app,
        "id:pane-records",
        "id:extension-action-record-review-4",
        Points(250.0),
        6,
    )?;
    app.press_ready("label:Records")?;
    app.wait_for("id:extension-action-record-review-1")?;
    app.wait_for_gone("id:extension-action-drafts-more", GONE)?;
    app.press_ready("id:extension-action-pending-summary")?;
    app.wait_for_gone("id:extension-action-record-review-0", GONE)?;
    app.press_ready("label:Record type: Body")?;
    app.wait_for("label:Records calendar · Records: 3")?;
    app.wait_for("text:6,789 steps")?;
    app.press_ready("id:extension-action-toggle-filters")?;
    app.press_ready("text:Days with a weigh-in")?;
    app.press_ready("id:extension-action-toggle-filters")?;
    app.wait_for("label:Records calendar · Records: 2")?;
    app.wait_for("text:Weight 70.5 kg")?;
    app.wait_for("text:Garmin data")?;
    assert!(!app.screen().matches("text:6,789 steps")?);
    app.wait_for("text:Pending · 5")?;
    app.wait_for_gone("id:extension-action-record-review-0", GONE)?;

    app.press_ready("id:extension-action-open-calendar")?;
    app.wait_for("task-sheet")?;
    app.wait_for("id:date-2026-12-01")?;
    app.wait_for("id:date-mark-2026-12-01")?;
    assert!(!app.screen().matches("id:date-mark-2026-12-02")?);
    assert!(!app.screen().enabled("label:2026-12-06")?);
    assert!(network.requests().is_empty(), "{:?}", network.requests());
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large calendar text", |e| e.font_scale = 1.3)?;
    let layout = app.screen().layout("task-sheet")?.unwrap();
    assert!(
        !layout.hidden
            && layout.bounds.origin.x.0 >= 0.0
            && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1,
        "{layout:?}"
    );
    app.set_environment("normal calendar text", |e| e.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    app.press_ready("label:Previous month")?;
    app.wait_for("id:date-2026-11-01")?;
    app.press_ready("label:Next month")?;
    app.wait_for("id:date-2026-12-02")?;
    // Navigation writes nothing: pressing an enabled day goes there at once.
    assert!(!app.screen().matches("task-actions >> text:/^Choose /")?);
    app.press_ready("id:date-2026-12-02")?;
    app.wait_for("id:records-empty-selection >> text:2 Dec")?;
    app.wait_for("id:records-empty-selection >> text:No records on this date match the filters.")?;
    assert!(!app.shows("id:native-records-record-day"));
    app.wait_for("text:Pending · 5")?;
    app.wait_for_gone("id:extension-action-record-review-0", GONE)?;
    // The Body filter survives the jump; the empty selected day leads into the
    // previous recorded day, on the same retained continuous timeline.
    app.wait_for("label:Records calendar · Records: 2")?;
    app.wait_for("id:extension-timeline-day-2026-12-01 >> text:1 Dec")?;
    app.wait_for("id:extension-timeline-day-2026-12-01 >> text:Tue")?;
    app.wait_for("text:Weight 70.5 kg")?;
    app.wait_for("text:Garmin data")?;
    app.press_ready("id:extension-action-clear-record-filters")?;
    app.wait_for("label:Records calendar · Records: 3")?;
    app.wait_for("text:6,789 steps")?;
    assert!(!app.shows("id:extension-action-garmin-settings"));
    assert!(!app.shows("id:extension-action-sync-garmin"));
    assert!(network.requests().is_empty(), "{:?}", network.requests());
    app.press_ready("label:Record type: All")?;
    app.press_ready("id:extension-action-open-calendar")?;
    app.press_ready("id:date-2026-12-05")?;
    app.wait_for("Calendar expense")?;
    app.wait_for("id:extension-action-record-0 >> text:−¥4.50")?;
    app.press_ready("id:extension-action-clear-record-filters")?;
    app.wait_for("id:native-records-overview")?;
    app.press_ready("id:extension-action-toggle-filters")?;
    app.press_ready("id:extension-action-toggle-record-period")?;
    app.press_ready("id:extension-action-period-custom")?;
    app.wait_for("id:extension-action-period-30")?;
    app.press_ready("id:extension-action-close-filter-panel")?;
    app.wait_for_gone("id:filter-panel", GONE)?;

    app.press_records_utility("statement-import")?;
    app.wait_for("text:Import statement")?;
    app.wait_for("Choose statement file")?;
    app.press_ready("label:Back")?;
    app.press_records_utility("new-entry")?;
    app.wait_for("label:Message")?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM capture_drafts", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        5
    );
    Ok(())
}
