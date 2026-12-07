//! The bundled Today provider retains native data and owner workflows.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use jiff::{civil::date, tz::TimeZone};
use navi_finance::{
    account::{Account, defaults},
    currency::Currency,
    journal::{self, Entry, Source},
    repository,
};
use nsh_core::platform::{Locale, LocaleSettings};

const TODAY_GRANT: &str = "text:/^Read Today overview/";
const RECORDS_GRANT: &str = "text:/^Read saved records and draft summaries/";

fn manager(app: &mut Headless) -> Result<(), String> {
    app.open_extension_manager()
}
fn import(app: &mut Headless, id: &str, title: &str, bytes: Vec<u8>) -> Result<(), String> {
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "today-provider.nwx",
            "application/json",
            ImageData::new(bytes.clone()),
        )]
    });
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for(&format!("id:extension-{id}"))?;
    app.press_ready(&format!("text:{title}"))
}
fn today_detail(app: &mut Headless) -> Result<(), String> {
    app.wait_for("id:extension-today-overview")?;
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
    app.press_ready(&selector)
}

#[test]
fn generated_today_first_use_and_independent_read_grants() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app)?;
    today_detail(&mut app)?;
    for permission in ["read-today", "read-records"] {
        assert!(
            db.query_row(
                "SELECT granted FROM ext_grants WHERE ext='today-overview' AND permission=?1",
                [permission],
                |r| r.get::<_, bool>(0)
            )
            .unwrap()
        );
    }
    app.press_ready(TODAY_GRANT)?;
    app.press_ready(RECORDS_GRANT)?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:请授权读取今日汇总。可在扩展权限中更改授权。")?;
    app.press_ready("label:Back")?;
    app.press_ready(TODAY_GRANT)?;
    back_to_today(&mut app)?;
    app.wait_for("text:从第一条记录开始")?;
    app.wait_for("text:尚未记录饮食")?;
    app.wait_for("text:尚未记录体重。")?;
    app.wait_for("text:未连接")?;
    assert!(!app.screen().matches("text:今日支出")?);
    ready(&mut app, "new-entry")?;
    app.wait_for("label:Message")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:从第一条记录开始")?;
    ready(&mut app, "log-weight")?;
    app.wait_for("label:Message")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("My weight today: ")
    );
    assert!(stored_weights(dir.path()).is_empty());
    app.press_ready("label:Back")?;
    app.wait_for("text:从第一条记录开始")?;
    ready(&mut app, "calorie-goal")?;
    app.wait_for("label:Daily calorie goal")?;
    app.clear_ready("label:Daily calorie goal")?;
    app.type_ready("label:Daily calorie goal", "1800")?;
    app.press_ready("Save")?;
    app.wait_for("text:每日目标 1800 kcal")?;
    assert_eq!(
        serde_json::from_str::<Value>(&storage.entries()["settings.v1"]).unwrap()["goal_kcal"],
        1800.0
    );
    ready(&mut app, "garmin-settings")?;
    app.wait_for("text:Paste your Garmin key")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:从第一条记录开始")?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM capture_drafts", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    Ok(())
}

fn day(d: i8) -> Day {
    Day(date(2026, 12, d))
}
fn seed(dir: &Path) -> rusqlite::Connection {
    install_optional_fixtures(dir, &[OptionalFixture::Events]);
    use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};
    use naviwealth_app::domain::capture::{Draft, Record, Status};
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
    db.execute("INSERT INTO garmin_days(day,body,fetched_at_ms) VALUES('2026-12-05',?1,?2)",rusqlite::params![json!({"day":"2026-12-05","sleep_seconds":25200,"sleep_score":80,"resting_hr":49,"body_battery_high":85,"steps":1234,"burned_kcal":1800}).to_string(),ms]).unwrap();
    let event = StoredEvent {
        id: "00000000000000000000000000000009".into(),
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
        photo: None,
        attachments: vec![],
        answers: vec![],
        records: vec![Record::Weight {
            day: day(5),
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
        rusqlite::params![draft.id, ms, serde_json::to_string(&draft).unwrap()],
    )
    .unwrap();
    db
}

#[test]
fn generated_today_exact_totals_paged_records_contributions_and_native_commands()
-> Result<(), String> {
    use nsh_core::geometry::{Points, Size};
    use nsh_testing::StubRoute;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let fixed = TimeZone::UTC
        .to_timestamp(day(5).0.at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let mut prefs = account(true);
    let mut setting: Value = serde_json::from_str(&prefs[0].1).unwrap();
    setting["goal_kcal"] = json!(1800);
    prefs[0].1 = setting.to_string();
    prefs.extend([
        ("secret.garmin-key.v1".into(),"GCDC-fixture-key".into()),
        ("garmin.v1".into(),json!({"region":"china","last_sync_ms":fixed.as_millisecond(),"energy_history_synced":true}).to_string()),
    ]);
    let (send_held, held) = std::sync::mpsc::channel();
    let calls = AtomicUsize::new(0);
    let daily = json!({"data":[{"calendarDate":"2026-12-05","movement":{"steps":{"value":8888}},"calories":{"burnedTotal":1900}}]});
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
        "format":2,
        "manifest":{"id":"today-fixture-card","name":"Foreign Today","version":"1.0.0","api":"3","slots":["today-cards"],"permissions":["read-finance"],"inputs":{"transactions_days":1}},
        "script":r#"import {element,text,append,insert,component,prop,bindProp} from "nsh:rt";
import {signal,effect} from "nsh";
import {Button} from "nsh/base";
import {NativePages} from "naviwealth/native";
function label(value){const node=element("text");append(node,text(value));return node;}
function button(title,onPress,accessibilityLabel=title){return component(Button,{onPress,accessibilityLabel,get children(){return label(title)}});}
function view(render){const root=element("view");insert(root,render);return root;}
function data(props){const source=signal(null);NativePages.data(props.extension,props.scope).then(value=>source.set(value));return ()=>source()?.().data;}
export function Contribution(props){const value=data(props);return view(()=>{const d=value();return d?label("Foreign Today · "+d.today+" · "+(d.permissions.includes("read-finance")?"allowed":"denied")):null;});}"#,
        "contracts":[]});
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
        app.press_ready("text:/^Read CNY transactions/")?;
    }
    assert!(!granted());
    app.press_ready("label:Back")?;
    today_detail(&mut app)?;
    app.press_ready(RECORDS_GRANT)?;
    back_to_today(&mut app)?;
    app.wait_for("label:2026-12-05")?;
    app.wait_for("text:500 kcal")?;
    app.wait_for("text:距目标 1300 kcal")?;
    app.wait_for("text:¥74.04")?;
    app.wait_for("text:HKD 12.34")?;
    app.wait_for("text:最近体重 · 2026-12-04")?;
    app.wait_for("text:70.5 kg")?;
    assert!(!app.shows("text:体脂率 25.0%"));
    app.wait_for("text:7时0分")?;
    app.wait_for("text:1,800 kcal")?;
    assert!(!app.shows("text:49 bpm"));
    assert!(!app.shows("text:1,234"));
    assert!(!app.shows("id:extension-action-garmin-settings"));
    let screen = app.screen();
    let status = screen.layout("id:extension-action-garmin")?.unwrap();
    let sync = screen.layout("id:extension-action-sync-garmin")?.unwrap();
    assert!(
        status.bounds.origin.x.0 + status.bounds.size.width.0 <= sync.bounds.origin.x.0
            && (status.bounds.origin.y.0 + status.bounds.size.height.0 / 2.0
                - sync.bounds.origin.y.0
                - sync.bounds.size.height.0 / 2.0)
                .abs()
                <= 1.0,
        "Garmin connects detail and sync in a single row: {status:?}, {sync:?}"
    );
    app.wait_for("text:1 条待确认")?;
    app.wait_for("text:/^Pending lunch · 确认后才写入/")?;
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|text| text.contains("private tail"))
    );
    app.wait_for("上周回顾已就绪")?;
    app.wait_for("text:Foreign Today · 2026-12-05 · denied")?;
    app.wait_for("咖啡 +1 杯")?;
    app.wait_for("text:/^请授权读取今日记录/")?;
    assert!(!app.shows("Expense today-7"));
    assert!(network.requests().is_empty(), "{:?}", network.requests());
    // The Records provider independently authorizes Today's spending route
    // and preserves the invoking page on Back.
    ready(&mut app, "spending")?;
    app.wait_for("id:extension-action-all-days")?;
    app.wait_for("Expense today-7")?;
    assert!(!app.shows("Yesterday only"));
    assert!(!app.shows("Today's lunch"));
    app.press_ready("label:Back")?;
    app.wait_for("text:¥74.04")?;
    app.press_ready("label:Settings")?;
    app.wait_for("text:Connections")?;
    app.scroll("text:Connections", Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.press_ready("text:今日总览")?;
    app.press_ready(RECORDS_GRANT)?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.wait_for("text:共 9 条记录")?;
    app.wait_for("text:第 1–6 条")?;
    app.wait_for("Expense today-7")?;
    assert!(!app.shows("Yesterday only"));
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large Today text", |e| e.font_scale = 1.3)?;
    for selector in [
        "text:500 kcal",
        "text:¥74.04",
        "text:70.5 kg",
        "text:7时0分",
        "text:1,800 kcal",
        "text:最近体重 · 2026-12-04",
        "id:extension-action-garmin",
        "id:extension-action-sync-garmin",
        "id:extension-action-records-next",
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

    ready(&mut app, "records-next")?;
    app.wait_for("text:第 7–9 条")?;
    app.wait_for("Today's lunch")?;
    app.wait_for("咖啡")?;
    assert!(!app.shows("Yesterday only"));
    ready(&mut app, "records-prev")?;
    app.wait_for("text:第 1–6 条")?;
    ready(&mut app, "record-0")?;
    app.wait_for("text:Details")?;
    app.press_ready("task-sheet >> text:Edit")?;
    app.wait_for("label:Amount")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "14.20")?;
    app.press_ready("Save transaction")?;
    app.wait_for("text:HKD 14.20")?;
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
    app.scroll(
        "id:extension-action-body",
        nsh_core::geometry::Points(350.0),
    )?;
    ready(&mut app, "body")?;
    app.wait_for("text:Body metrics")?;
    app.wait_for("Edit weight")?;
    app.wait_for("text:25.0%")?;
    app.press_ready("task-sheet >> label:Back")?;
    app.wait_for_gone("task-sheet", GONE)?;

    assert!(network.requests().is_empty());
    ready(&mut app, "garmin")?;
    app.wait_for("text:49 bpm")?;
    app.wait_for("text:Score 80")?;
    app.wait_for("text:1,234")?;
    app.wait_for("text:Intake − burn · −1,300 kcal")?;
    app.press_ready("label:Close")?;
    ready(&mut app, "sync-garmin")?;
    app.wait_for("text:/^正在同步/")?;
    let reply = held
        .recv_timeout(GONE)
        .map_err(|_| "Garmin request not observed")?;
    reply.send(raw(429, "Too Many Requests"));
    app.wait_for("text:Garmin 请求过于频繁，请稍后重试。")?;
    ready(&mut app, "sync-garmin")?;
    app.wait_for("text:1,900 kcal")?;
    ready(&mut app, "garmin")?;
    app.wait_for("text:8,888")?;
    app.wait_for("text:Intake − burn · −1,400 kcal")?;
    app.press_ready("label:Close")?;
    let requests: Vec<_> = network
        .requests()
        .into_iter()
        .filter(|r| r.url.contains("/v2/dailysummaries?"))
        .collect();
    assert_eq!(requests.len(), 2);
    for request in requests {
        assert!(
            request.url.contains("startDate=2026-12-05")
                && request.url.contains("endDate=2026-12-05"),
            "{request:?}"
        );
    }
    ready(&mut app, "records")?;
    app.wait_for("text:共 1 条待审核草稿")?;
    app.wait_for("id:extension-action-record-review-0")?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM capture_drafts", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    app.press_ready("id:extension-action-record-review-0")?;
    app.wait_for("Confirm and save")?;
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
    app.wait_for("text:最近体重 · 2026-12-05")?;
    app.wait_for("text:69.0 kg")?;
    assert!(!app.screen().matches("id:extension-action-records")?);
    Ok(())
}
