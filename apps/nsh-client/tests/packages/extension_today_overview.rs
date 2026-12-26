//! The bundled Today provider retains native data and owner workflows.
use crate::common;
use common::*;
use jiff::{civil::date, tz::TimeZone};
use navi_finance::{
    account::{Account, defaults},
    currency::Currency,
    journal::{self, Entry, Source},
    repository,
};
use nsh_core::platform::{Locale, LocaleSettings};

fn manager(app: &mut Headless) -> Result<(), String> {
    app.open_extension_manager()
}
fn import(app: &mut Headless, id: &str, title: &str, bytes: Vec<u8>) -> Result<(), String> {
    pick_extension_source(app, "today-provider.nshpkg", &bytes);
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for(&format!("id:extension-{id}"))?;
    app.press_ready(&format!("text:{title}"))
}
fn today_detail(app: &mut Headless) -> Result<(), String> {
    app.press_ready("text:今日总览")
}
fn back_to_today(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Today")
}
fn ready(app: &mut Headless, action: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{action}");
    common::tab::press(app, "pane-today", &selector)
}

#[test]
fn generated_today_first_use_has_core_access_and_optional_ai() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app)?;
    today_detail(&mut app)?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM ext_packages", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM ext_grants", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    app.wait_for("text:Allow AI to use this extension")?;
    assert!(!app.shows("label:/^Permissions, /"));
    back_to_today(&mut app)?;
    app.wait_for("text:Start with your first record")?;
    assert!(!app.shows("text:未连接"));
    assert!(!app.screen().matches("text:Spending")?);
    ready(&mut app, "setup-model")?;
    app.wait_for("text:Add model")?;
    app.press_ready("label:Back")?;
    ready(&mut app, "statement-file")?;
    app.wait_for("Choose statement file")?;
    assert!(
        app.picks().is_empty(),
        "opening import must not start a picker"
    );
    app.press_ready("label:Back")?;
    app.press_ready("label:Personal Agent")?;
    app.wait_for("label:Message")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Start with your first record")?;
    ready(&mut app, "log-weight")?;
    app.wait_for("Save weight")?;
    assert!(stored_weights(dir.path()).is_empty());
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for("text:Start with your first record")?;
    ready(&mut app, "calorie-goal")?;
    app.wait_for("label:Daily calorie goal")?;
    app.clear_ready("label:Daily calorie goal")?;
    app.type_ready("label:Daily calorie goal", "1800")?;
    app.press_ready("Save")?;
    app.wait_for("text:Goal 1,800")?;
    assert_eq!(saved_preferences(dir.path())["goal_kcal"], 1800.0);
    assert!(!app.shows("id:extension-action-garmin-settings"));
    assert!(!app.shows("id:extension-action-sync-garmin"));
    app.wait_for("text:Start with your first record")?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM capture_drafts", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    Ok(())
}

#[test]
fn quick_expense_requires_confirmation_and_undo_removes_only_that_entry() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let entries = || repository::transactions(&db).unwrap();
    ready(&mut app, "quick-expense")?;
    app.clear_ready("label:New cash account · CNY")?;
    app.type_ready("label:New cash account · CNY", "Lunch wallet")?;
    app.type_ready("label:Amount", "0")?;
    app.press_ready("text:Save transaction")?;
    app.wait_for("Enter an amount above zero with at most two decimal places.")?;
    assert!(entries().is_empty());
    assert!(
        !repository::accounts(&db)
            .unwrap()
            .iter()
            .any(Account::is_cash)
    );
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "12.34")?;
    app.press_ready("text:Save transaction")?;
    app.wait_for("text:Expense saved")?;
    let first = entries();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].source, Source::Manual);
    assert_eq!(first[0].own_postings().next().unwrap().amount, -1234);
    assert_eq!(
        first[0].own_postings().next().unwrap().account.name(),
        "Lunch wallet"
    );
    ready(&mut app, "quick-expense")?;
    app.type_ready("label:Amount", "12.34")?;
    app.press_ready("text:Save transaction")?;
    app.wait_for("text:Save as another expense")?;
    assert_eq!(entries(), first);
    app.clear_ready("label:Amount")?;
    app.wait_for("text:Save transaction")?;
    app.type_ready("label:Amount", "12.34")?;
    app.press_ready("text:Save transaction")?;
    app.press_ready("text:Save as another expense")?;
    assert_eq!(entries().len(), 2);
    app.press_ready("text:Undo")?;
    assert_eq!(entries(), first);
    Ok(())
}

fn day(d: i8) -> Day {
    Day(date(2026, 12, d))
}
fn seed(dir: &Path) -> rusqlite::Connection {
    install_optional_fixtures(dir, &[OptionalFixture::Events]);
    use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};
    use naviwealth_app::features::capture::model::{Draft, Record, Status};
    let db = prepared_db(dir);
    let ms = TimeZone::UTC
        .to_timestamp(day(5).0.at(8, 0, 0, 0))
        .unwrap()
        .as_millisecond();
    for (id, when, currency, hour, amount) in (1..=7)
        .map(|i| {
            (
                format!("today-{i}"),
                day(5),
                if i == 7 { Currency::HKD } else { Currency::CNY },
                10 + i,
                1234,
            )
        })
        .chain([("yesterday-only".into(), day(4), Currency::CNY, 12, 9900)])
    {
        let own = Account::parse("资产:Today cash")
            .unwrap()
            .in_currency(currency);
        repository::save(
            &db,
            &journal::spend(
                Entry {
                    id: id.clone(),
                    at: when.0.at(hour, 0, 0, 0),
                    payee: if id == "yesterday-only" {
                        "Yesterday only".into()
                    } else {
                        format!("Expense {id}")
                    },
                    note: String::new(),
                    source: Source::Manual,
                },
                &own,
                &defaults::other_expense().in_currency(currency),
                amount,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let mut meal = food_meal(
        "Today's lunch",
        100.0,
        Nutrients::new(500.0, 20.0, 55.0, 14.0),
    );
    meal.day = day(5);
    meal.logged_at_ms = ms;
    navi_health::store::save_meal(&db, &meal).unwrap();
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-12-04',70.5,?1)",
        [ms],
    )
    .unwrap();
    db.execute("INSERT INTO body_metrics(day,body,fetched_at_ms) VALUES('2026-12-04',?1,?2)",rusqlite::params![json!({"body_fat_percent":25.0,"muscle_percent":40.0,"water_percent":50.0,"resistance_ohm":null,"model":"segal_3a_male_lt20"}).to_string(),ms]).unwrap();
    db.execute("INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health','2026-12-05',?1,?2)",rusqlite::params![json!({"day":"2026-12-05","sleep_seconds":25200,"sleep_score":80,"resting_hr":49,"body_battery_high":85,"steps":1234,"burned_kcal":1800}).to_string(),ms]).unwrap();
    let event = StoredEvent {
        id: "00000000000000000000000000000009".into(),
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
        day: day(5).to_string(),
        at_ms: ms,
        value: EventValue::Quantity(2),
    };
    db.execute(
        "INSERT INTO ext_events VALUES(?1,'events',?2)",
        rusqlite::params![event.id, serde_json::to_string(&event).unwrap()],
    )
    .unwrap();
    let draft = Draft {
        id: "today-pending".into(),
        created_at_ms: ms,
        input: "Pending lunch private tail".into(),
        correction: String::new(),
        attachments: vec![],
        answers: vec![],
        records: vec![Record::Weight {
            images: vec![],
            time: None,
            day: day(5),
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
        rusqlite::params![draft.id, ms, serde_json::to_string(&draft).unwrap()],
    )
    .unwrap();
    db
}

#[test]
fn multiple_today_drafts_open_the_queue_without_choosing_for_the_owner() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    db.execute("INSERT INTO capture_drafts(id,created_at_ms,body)
        SELECT 'also-pending',created_at_ms,json_set(body,'$.id','also-pending','$.input','Second draft')
        FROM capture_drafts WHERE id='today-pending'", []).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    ready(&mut app, "records")?;
    app.press_ready("id:extension-action-pending-summary")?;
    app.wait_for("id:extension-action-record-review-0")?;
    app.wait_for("id:extension-action-record-review-1")?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM capture_drafts", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        2
    );
    Ok(())
}

#[test]
fn generated_today_exact_totals_record_preview_contributions_and_native_commands()
-> Result<(), String> {
    use nsh_core::geometry::{Points, Size};
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let fixed = TimeZone::UTC
        .to_timestamp(day(5).0.at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let mut prefs = account(true);
    let mut setting: Value = serde_json::from_str(&prefs[0].1).unwrap();
    setting["goal_kcal"] = json!(1800);
    // Yesterday exhausted the monthly budget. Today's CNY expenses still count.
    navi_finance::repository::set_monthly_budget(&db, Some(9900)).unwrap();
    prefs[0].1 = setting.to_string();
    prefs.extend(garmin_preferences("GCDC-fixture-key", json!({"region":"china","last_sync_ms":fixed.as_millisecond(),"energy_history_synced":true})));
    let network = garmin_cn();
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        prefs,
        Some(network.clone()),
        nsh_core::time::Clock::manual(now),
    );
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("fixed Today locale", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
        e.locale_settings.time_zone = nsh_core::platform::TimeZone::parse("UTC").unwrap();
    })?;
    manager(&mut app)?;
    let foreign = json!({
        "manifest":{"id":"today-fixture-card","name":"Foreign Today","version":"1.0.0","api":"4","slots":["today-cards"],"permissions":["read-finance"],"inputs":{"transactions_days":1}},
        "script":r#"import {element,text,append,insert,component,prop,bindProp} from "nsh:rt";
import {signal,effect} from "nsh";
import {Button} from "nsh/base";
import {NativePages} from "naviwealth/native";
function label(value){const node=element("text");append(node,text(value));return node;}
function button(title,onPress,accessibilityLabel=title){return component(Button,{onPress,accessibilityLabel,get children(){return label(title)}});}
function view(render){const root=element("view");insert(root,render);return root;}
function data(props){const source=signal(null);NativePages.data(props.extension,props.scope).then(value=>source.set(value));return ()=>source()?.().data;}
export function Contribution(props){const value=data(props);return view(()=>{const d=value();return d?label("Foreign Today · "+d.today+" · "+(d.permissions.includes("read-finance")?"allowed":"denied")):null;});}"#});
    import(
        &mut app,
        "today-fixture-card",
        "Foreign Today",
        foreign.to_string().into_bytes(),
    )?;
    let granted = || {
        db.query_row("SELECT granted FROM ext_grants WHERE ext='today-fixture-card' AND permission='read-finance'",[],|r|r.get::<_,bool>(0)).unwrap()
    };
    if granted() {
        app.open_extension_section("Permissions")?;
        app.press_ready("text:/^Read CNY transactions/")?;
    }
    assert!(!granted());
    app.press_ready("label:Back")?;
    today_detail(&mut app)?;
    assert!(!app.shows("label:/^Permissions, /"));
    back_to_today(&mut app)?;
    app.wait_for("label:2026-12-05")?;
    app.wait_for("text:500 kcal")?;
    app.wait_for("text:1,300 kcal left")?;
    app.wait_for("text:¥74.04")?;
    app.wait_for("text:Monthly budget used up · ¥74.04 over")?;
    app.press_ready("id:today-budget-details")?;
    app.wait_for("text:Expenses: 7")?;
    app.wait_for("text:HK$12.34")?;
    app.wait_for("label:/Body metrics.*Latest weight · 2026-12-04/")?;
    app.wait_for("text:70.5 kg")?;
    app.wait_for("text:25.0%")?;
    app.wait_for("text:/7h\\s0m/")?;
    app.wait_for("id:extension-action-wearable")?;
    assert!(!app.shows("text:49 bpm"));
    assert!(!app.shows("text:1,234"));
    assert!(!app.shows("id:extension-action-garmin-settings"));
    assert!(!app.shows("id:extension-action-garmin"));
    assert!(!app.shows("id:extension-action-sync-garmin"));
    assert!(!app.shows("text:Body Battery"));
    app.wait_for("text:Pending lunch")?;
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|text| text.contains("private tail"))
    );
    // One thing at a time: the ready reading waits behind the draft.
    let reading = "Last week's reading is ready to generate";
    assert!(!app.shows(reading));
    app.press_ready("id:today-attention-more")?;
    app.wait_for("id:today-task-list")?;
    app.wait_for(reading)?;
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    assert!(!app.shows(reading));
    app.wait_for("text:Foreign Today · 2026-12-05 · denied")?;
    app.wait_for("label:咖啡 +1 杯")?;
    app.wait_for("id:extension-action-all-today-records")?;
    assert!(network.requests().is_empty(), "{:?}", network.requests());
    // The Records provider independently authorizes Today's spending route
    // and preserves the invoking page on Back.
    ready(&mut app, "spending")?;
    app.wait_for("id:native-records-record-day")?;
    app.wait_for("Expense today-7")?;
    assert!(!app.shows("Yesterday only"));
    assert!(!app.shows("Today's lunch"));
    app.press_ready("label:Back")?;
    app.wait_for("text:¥74.04")?;
    app.wait_for("text:Expenses: 7")?;
    // Today previews recent entries without repeating the current weight.
    app.wait_for("id:extension-action-all-today-records >> text:All")?;
    app.wait_for("id:extension-action-latest-record")?;
    app.wait_for("id:extension-action-previous-record")?;
    app.wait_for("id:extension-action-earlier-record")?;
    assert!(!app.shows("Yesterday only"));
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large Today text", |e| e.font_scale = 1.3)?;
    for selector in [
        "text:500 kcal",
        "text:¥74.04",
        "text:70.5 kg",
        "id:extension-action-body",
        "text:25.0%",
        "text:/7h\\s0m/",
        "id:extension-action-wearable",
        "id:extension-action-all-today-records",
    ] {
        let layout = app.screen().layout(selector)?.unwrap();
        assert!(
            !layout.hidden
                && layout.bounds.origin.x.0 >= 0.0
                && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1,
            "{selector}: {layout:?}"
        );
    }
    app.set_environment("normal Today text", |e| e.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;

    ready(&mut app, "all-today-records")?;
    app.wait_for("id:native-records-record-day")?;
    app.wait_for("Today's lunch")?;
    app.wait_for("咖啡")?;
    assert!(!app.shows("Yesterday only"));
    app.press_ready("label:Back")?;
    app.wait_for("id:native-today-overview")?;
    app.wait_for("id:extension-action-all-today-records >> text:All")?;
    ready(&mut app, "all-today-records")?;
    app.wait_for("id:native-records-record-day")?;
    app.press_ready("Expense today-7")?;
    app.wait_for("task-sheet >> text:Spending")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("label:Amount")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "14.20")?;
    app.press_ready("Save transaction")?;
    app.wait_for("text:−HK$14.20")?;
    assert_eq!(
        repository::transactions(&db)
            .unwrap()
            .iter()
            .find(|t| t.id == "today-7")
            .unwrap()
            .own_postings()
            .next()
            .unwrap()
            .amount,
        -1420
    );
    app.press_ready("label:Back")?;
    app.wait_for("id:native-today-overview")?;
    tab::press(&mut app, "pane-today", "id:extension-action-body")?;
    app.wait_for("task-sheet >> text:Weight")?;
    app.wait_for("label:Edit weight")?;
    app.wait_for("text:25.0%")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;

    assert!(network.requests().is_empty());
    // A linked device does not give the core tab implicit sync or device
    // navigation commands. Its recorded sleep and expenditure remain useful.
    app.wait_for("text:/7h\\s0m/")?;
    tab::press(&mut app, "pane-today", "id:extension-action-wearable")?;
    app.wait_for("task-sheet >> text:/1,800/")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    assert!(!app.shows("id:extension-action-garmin"));
    assert!(!app.shows("id:extension-action-sync-garmin"));
    assert!(network.requests().is_empty());
    ready(&mut app, "review-draft")?;
    app.wait_for("Confirm and save")?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM capture_drafts", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM weights WHERE day='2026-12-05'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    app.press_ready("Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Today")?;
    app.wait_for("label:/Body metrics.*Latest weight · 2026-12-05/")?;
    app.wait_for("text:69.0 kg")?;
    assert!(!app.screen().matches("id:extension-action-review-draft")?);
    Ok(())
}

#[test]
fn a_reminder_that_spoke_today_is_spelled_out_until_it_is_done() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let rule = json!({"title":"Repay the card","when":{"kind":"daily","time":"00:00:00"}});
    db.execute(
        "INSERT INTO reminders(id,rule,state,created_at_ms) VALUES('card',?1,'on',1)",
        [rule.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO reminder_events VALUES('card',?1,'shown','Credit card ¥3,200.00')",
        [format!("{}T00:00:00", today())],
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("id:today-reminder >> text:Repay the card")?;
    app.wait_for("id:today-reminder >> text:Credit card ¥3,200.00")?;
    app.press_ready("id:today-reminder >> label:Mark as done")?;
    app.wait_for_gone("id:today-reminder", GONE)?;
    let state = || {
        db.query_row(
            "SELECT state FROM reminder_events WHERE reminder='card' AND state<>'planned'",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap()
    };
    assert_eq!(state(), "done");
    app.press_ready("text:Undo")?;
    app.wait_for("id:today-reminder >> text:Repay the card")?;
    assert_eq!(state(), "shown");
    // No record destination for this arbitrary time rule: show its own details.
    app.press_ready("id:today-reminder >> text:Repay the card")?;
    app.wait_for("task-sheet >> text:Change")?;
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("id:today-reminder-done")?;
    app.wait_for("text:Reminder marked done")?;
    db.execute(
        "INSERT INTO reminder_events VALUES('card',?1,'shown','Later reminder')",
        [format!("{}T00:01:00", today())],
    )
    .unwrap();
    app.press_ready("text:Undo")?;
    app.wait_for("text:This reminder has changed.")?;
    let completed: i64 = db
        .query_row(
            "SELECT count(*) FROM reminder_events WHERE reminder='card' AND state='done'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(completed, 1, "Undo belongs to the latest occurrence only");
    Ok(())
}

#[test]
fn dinner_reminder_opens_a_dated_meal_without_sending_or_completing_it() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let rule = json!({
        "title": "My evening check",
        "when": {"kind": "daily", "time": "00:00:00"},
        "condition": {
            "kind": "compare",
            "value": {"source": "meals", "period": "today", "slot": "dinner"},
            "op": "eq",
            "than": "0"
        }
    });
    db.execute(
        "INSERT INTO reminders(id,rule,state,created_at_ms) VALUES('dinner',?1,'on',1)",
        [rule.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO reminder_events VALUES('dinner',?1,'shown','Dinners today: 0')",
        [format!("{}T00:00:00", today())],
    )
    .unwrap();
    let network = Arc::new(StubNetwork::new([] as [(String, StubResponse); 0]));
    let (mut app, _) = start_in(Some(dir.path()), account(false), Some(network.clone()));
    app.wait_for("id:today-reminder >> text:My evening check")?;
    assert!(!app.shows("text:Dinners today: 0"));
    app.press_ready("id:today-reminder-open")?;
    app.wait_for("label:Message")?;
    assert_eq!(
        app.screen().input_text("label:Message")?.unwrap(),
        "Dinner: "
    );
    let dated = || {
        db.query_row(
            "SELECT count(*) FROM assistant_composers
             WHERE json_extract(body, '$.day')=?1 AND json_extract(body, '$.text')='Dinner: '",
            [today().to_string()],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert_eq!(dated(), 1);
    assert!(network.requests().is_empty());
    assert!(stored_meals(dir.path()).is_empty());
    app.press_ready("label:Back")?;
    app.wait_for("id:today-reminder")?;
    app.press_ready("id:today-reminder-open")?;
    app.wait_for("label:Message")?;
    assert_eq!(
        dated(),
        1,
        "opening the same prompt twice created another draft"
    );
    assert!(network.requests().is_empty());
    Ok(())
}
