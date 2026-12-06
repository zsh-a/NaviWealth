//! The generated selectable Review page uses the exact same native period
//! calculations and keeps selected dates/currency when drilling into workflows.
#![cfg(feature = "extensions")]

mod common;
use common::*;
use jiff::{civil::date, tz::TimeZone};
use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};
use navi_finance::{
    account::{Account, AccountKind, defaults},
    currency::Currency,
    journal::{self, Entry, Source},
    repository,
};
use nsh_core::platform::{Locale, LocaleSettings};

const DEFAULT_WEEK: &str = "text:上周 · 2026-11-23 — 2026-11-29";
const MONTH: &str = "text:上月 · 2026-11-01 — 2026-11-30";
const GRANT: &str = "text:/^Read selected period summaries/";
const NOTE: &str = "Walked after dinner.";

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_until(selector, GONE, |screen| {
        screen.enabled(selector).unwrap_or(false)
    })?;
    app.press(selector)
}

fn day(y: i16, m: i8, d: i8) -> Day {
    Day(date(y, m, d))
}

fn seed(dir: &Path) -> rusqlite::Connection {
    let db = prepared_db(dir);
    let entry = |id: &str, day: Day| Entry {
        id: id.into(),
        at: day.0.at(12, 0, 0, 0),
        payee: "Fixture dining".into(),
        note: String::new(),
        source: Source::Manual,
    };
    let cny = Account::new(AccountKind::Assets, "Yuan cash").unwrap();
    let usd = Account::new_in(AccountKind::Assets, "Dollar cash", Currency::USD).unwrap();
    repository::create_account(&db, &cny).unwrap();
    repository::create_account(&db, &usd).unwrap();
    for (id, when, cash, amount) in [
        ("current-cny", day(2026, 11, 24), &cny, 12_055),
        ("previous-cny", day(2026, 11, 17), &cny, 8_000),
        ("current-usd", day(2026, 11, 24), &usd, 4_321),
    ] {
        repository::save(
            &db,
            &journal::spend(
                entry(id, when),
                cash,
                &defaults::expense("餐饮").in_currency(cash.currency()),
                amount,
            )
            .unwrap(),
        )
        .unwrap();
    }
    repository::save(
        &db,
        &journal::receive(
            entry("usd-pay", day(2026, 11, 24)),
            &usd,
            &defaults::income("工资").in_currency(Currency::USD),
            10_000,
        )
        .unwrap(),
    )
    .unwrap();
    for (name, when, kcal) in [
        ("Current lunch", day(2026, 11, 24), 400.0),
        ("Current dinner", day(2026, 11, 27), 600.0),
        ("Prior lunch", day(2026, 11, 17), 200.0),
    ] {
        let mut meal = food_meal(name, 100.0, Nutrients::new(kcal, 20.0, 30.0, 10.0));
        meal.day = when;
        navi_health::store::save_meal(&db, &meal).unwrap();
    }
    // Dense historical readings support real 30/90-day trailing trends;
    // stop before the existing selected week's independent baseline.
    let first_weight = day(2026, 8, 27);
    for offset in (0..=80).step_by(2) {
        let date = first_weight.plus_days(offset).to_string();
        db.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,72.0,0)",
            [&date],
        )
        .unwrap();
    }
    for (d, kg) in [
        (19, 71.0),
        (21, 71.0),
        (23, 71.0),
        (25, 70.0),
        (27, 70.0),
        (29, 70.0),
    ] {
        db.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,0)",
            rusqlite::params![day(2026, 11, d).to_string(), kg],
        )
        .unwrap();
    }
    for (d, algorithm, fat) in [
        (23, "segal_3a_male_lt20", 25.5),
        (25, "segal_3a_male_lt20", 24.0),
        (27, "wu2015_foot_to_foot_ffm", 26.0),
    ] {
        db.execute("INSERT INTO body_metrics(day,body,fetched_at_ms) VALUES(?1,?2,0)",rusqlite::params![day(2026,11,d).to_string(),json!({"body_fat_percent":fat,"muscle_percent":40.0,"water_percent":50.0,"resistance_ohm":null,"model":algorithm}).to_string()]).unwrap();
    }
    let when = day(2026, 11, 24);
    db.execute(
        "INSERT INTO garmin_days(day,body,fetched_at_ms) VALUES(?1,?2,0)",
        rusqlite::params![
            when.to_string(),
            json!({"day":when.to_string(),"sleep_seconds":25200,"resting_hr":60}).to_string()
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
            pinned: true,
            value: ValueSpec::Quantity {
                unit: "杯".into(),
                step: 1,
            },
        },
        day: when.to_string(),
        at_ms: TimeZone::UTC
            .to_timestamp(when.0.at(9, 0, 0, 0))
            .unwrap()
            .as_millisecond(),
        value: EventValue::Quantity(2),
    };
    db.execute(
        "INSERT INTO ext_events VALUES(?1,'events',?2)",
        rusqlite::params![event.id, serde_json::to_string(&event).unwrap()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO review_notes VALUES (?1, ?2, 0)",
        rusqlite::params![when.to_string(), NOTE],
    )
    .unwrap();
    // Six other days in November exercise the complete month notes page,
    // without changing the initial selected week's overview.
    for d in 1..=6 {
        db.execute(
            "INSERT INTO review_notes VALUES (?1, ?2, 0)",
            rusqlite::params![day(2026, 11, d).to_string(), format!("Earlier note {d}")],
        )
        .unwrap();
    }
    db
}

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")
}

#[test]
fn native_today_and_review_calendar_use_the_selected_records_day_entry_and_recover()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let selected_day = day(2026, 12, 5);
    let cash = Account::new(AccountKind::Assets, "Semantic cash").unwrap();
    for (id, payee, when) in [
        ("semantic-today", "Today coffee", selected_day),
        (
            "semantic-earlier",
            "Earlier coffee",
            selected_day.plus_days(-2),
        ),
    ] {
        repository::save(
            &db,
            &journal::spend(
                Entry {
                    id: id.into(),
                    at: when.0.at(9, 0, 0, 0),
                    payee: payee.into(),
                    note: String::new(),
                    source: Source::Manual,
                },
                &cash,
                &defaults::expense("餐饮"),
                3500,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let mut meal = food_meal(
        "Semantic lunch",
        100.0,
        Nutrients::new(400.0, 20.0, 30.0, 10.0),
    );
    meal.day = selected_day;
    navi_health::store::save_meal(&db, &meal).unwrap();
    let package =
        navi_extensions::Package::parse(navi_extensions::examples::RECORDS_OVERVIEW).unwrap();
    db.execute(
        "INSERT INTO ext_packages(ext,body) VALUES(?1,?2)",
        rusqlite::params![package.manifest.id, package.encode().unwrap()],
    )
    .unwrap();
    db.execute_batch("INSERT INTO ext_state VALUES('records-overview',1); INSERT INTO ext_grants VALUES('records-overview','read-records',1);").unwrap();
    let fixed = TimeZone::UTC
        .to_timestamp(selected_day.0.at(12, 0, 0, 0))
        .unwrap();
    let clock = nsh_core::time::Clock::manual(
        std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64),
    );
    let (mut app, storage) = start_in_with_clock(
        Some(dir.path()),
        vec![(
            "extension.providers.v3".into(),
            json!({"records":"records-overview"}).to_string(),
        )],
        None,
        clock,
    );
    app.wait_until("selected Records package ready", GONE, |_| db.query_row(
        "SELECT count(*) FROM ext_audit WHERE ext='records-overview' AND event='contract-passed'", [], |row|row.get::<_,i64>(0),
    ).is_ok_and(|count|count>0))?;
    app.wait_for("label:Spent today, ¥35.00")?;
    app.press("label:Spent today, ¥35.00")?;
    app.wait_for("text:记录日期")?;
    app.wait_for("text:Today coffee")?;
    assert!(!app.screen().matches("text:Semantic lunch")?);
    assert!(!app.screen().matches("text:Earlier coffee")?);
    assert!(!app.screen().matches("id:native-records-day")?);
    ready(&mut app, "id:extension-action-focus-prev")?;
    app.wait_for("text:Earlier coffee")?;
    assert!(!app.screen().matches("text:Today coffee")?);
    ready(&mut app, "id:extension-action-all-days")?;
    app.wait_for_gone("text:记录日期", GONE)?;
    app.wait_for("text:记录总览")?;
    app.wait_for("text:记录筛选")?;

    // Native Review's own calendar goes to the same selected provider,
    // but with the unfiltered exact day rather than the spending view.
    review_body(&mut app)?;
    app.press("Month")?;
    app.press(&format!("label:{selected_day}"))?;
    app.wait_for("text:记录日期")?;
    app.wait_for("text:Semantic lunch")?;
    app.wait_for("text:Today coffee")?;
    assert!(!app.screen().matches("text:Earlier coffee")?);
    ready(&mut app, "id:extension-action-all-days")?;
    app.wait_for_gone("text:记录日期", GONE)?;
    app.wait_for("text:记录总览")?;
    app.wait_for("text:记录筛选")?;

    // Revoking the new capability must not trap the native spending link
    // or silently replace the explicitly selected main page.
    manager(&mut app)?;
    app.press("text:记录总览")?;
    app.press("text:/^Read saved records and draft summaries/")?;
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Today")?;
    app.press("label:Spent today, ¥35.00")?;
    app.wait_for("id:native-records-day")?;
    app.wait_for("text:Today coffee")?;
    assert!(!app.screen().matches("text:Semantic lunch")?);
    app.press("All days")?;
    app.wait_for("text:/^允许读取记录后/")?;
    let choice: Value = serde_json::from_str(&storage.entries()["extension.providers.v3"]).unwrap();
    assert_eq!(choice["records"], "records-overview");
    Ok(())
}

#[test]
fn generated_review_provider_keeps_periods_currency_and_native_workflows() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let fixed = TimeZone::UTC
        .to_timestamp(day(2026, 12, 5).0.at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        vec![(
            "settings.v1".into(),
            json!({"goal_kg":68.0,"goal_kcal":1800.0}).to_string(),
        )],
        None,
        nsh_core::time::Clock::manual(now),
    );
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("Monday-first locale", |environment| {
        environment.locale = locale;
        environment.locale_settings = LocaleSettings::of(locale);
    })?;
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "review-overview.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::REVIEW_OVERVIEW.to_vec()),
        )]
    });
    manager(&mut app)?;
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-review-overview")?;
    app.press("text:回顾总览")?;
    assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='review-overview' AND permission='read-review'", [], |row| row.get::<_, bool>(0)).unwrap());
    app.press("Open extension page")?;
    app.wait_for("text:请在扩展权限中允许读取回顾汇总，才能查看所选期间的记录。")?;
    assert!(!app.shows("text:CNY 120.55"));
    app.press("label:Back")?;
    app.wait_for(
        "text:/holding contributions, income, spending and bookkeeping transaction details/",
    )?;
    app.wait_for("text:/dated weight and body-fat estimates by algorithm/")?;
    app.wait_for("text:/dated individual records .*selected-period sleep averages/")?;
    app.wait_for("text:/Saved AI period readings, exact cited figures and follow-up questions/")?;
    app.press(GRANT)?;
    app.press("Use as main page · Review")?;
    app.press("label:Back")?;
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "records-overview.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::RECORDS_OVERVIEW.to_vec()),
        )]
    });
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-records-overview")?;
    app.press("text:记录总览")?;
    app.press("text:/^Read saved records and draft summaries/")?;
    app.press("Use as main page · Records")?;
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Review")?;
    app.wait_for(DEFAULT_WEEK)?;
    app.wait_for("text:CNY 120.55")?;
    app.wait_for("text:前期 CNY 80.00 · 本期 1 笔 / 前期 1 笔")?;
    app.wait_for("text:500 kcal/日")?;
    app.wait_for("text:−0.8 kg")?;
    app.wait_for("text:7 小时 0 分")?;
    app.wait_for("text:2 杯")?;
    app.wait_for(&format!("text:{NOTE}"))?;

    // Exercise the real native page at a narrow phone width and larger
    // font scale, rather than accepting the declarative tree alone.
    use nsh_core::geometry::{Points, Size};
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large text", |environment| environment.font_scale = 1.3)?;
    app.wait_for(DEFAULT_WEEK)?;
    for selector in [DEFAULT_WEEK, "label:期间: 本周", "label:期间: 上周"] {
        let layout = app.screen().layout(selector)?.unwrap();
        assert!(
            !layout.hidden && !layout.clipped,
            "{selector} at narrow width: {layout:?}"
        );
        assert!(
            layout.bounds.origin.x.0 >= 0.0
                && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1
        );
    }
    ready(&mut app, "label:期间: 本周")?;
    app.wait_for("text:本周 · 2026-11-30 — 2026-12-05 · 进行中")?;
    app.wait_for("text:对比期间：2026-11-23 — 2026-11-28")?;
    assert!(!app.shows(&format!("text:{NOTE}")));
    app.set_environment("normal text", |environment| environment.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    // A week several weeks back belongs to November, not the month at the
    // same numerical offset. The detail route starts from that exact week.
    ready(&mut app, "label:期间: 上周")?;
    app.wait_for(DEFAULT_WEEK)?;
    for _ in 0..3 {
        ready(&mut app, "id:extension-action-older")?;
    }
    app.wait_for("text:前 4 周 · 2026-11-02 — 2026-11-08")?;
    ready(&mut app, "id:extension-action-open-finance")?;
    app.wait_for("text:财务详情")?;
    app.wait_for("text:前 4 周 · 2026-11-02 — 2026-11-08")?;
    ready(&mut app, "id:extension-action-show-month-flow")?;
    app.wait_for(MONTH)?;
    app.wait_for("id:extension-sankey")?;
    app.wait_for("text:收入 CNY 0.00 · 动用结余 CNY 200.55")?;
    app.press("label:Back")?;
    app.wait_for("text:前 4 周 · 2026-11-02 — 2026-11-08")?;

    ready(&mut app, "label:期间: 上月")?;
    app.wait_for(MONTH)?;
    app.wait_for("text:CNY 200.55")?;
    ready(&mut app, "id:extension-action-older")?;
    app.wait_for("text:前 2 月 · 2026-10-01 — 2026-10-31")?;
    ready(&mut app, "id:extension-action-newer")?;
    app.wait_for(MONTH)?;
    ready(&mut app, "label:金额币种: USD")?;
    app.wait_for("text:USD 43.21")?;
    ready(&mut app, "id:extension-action-open-finance")?;
    app.wait_for("text:财务详情")?;
    app.wait_for(MONTH)?;
    app.wait_for("id:extension-sankey")?;
    app.wait_for("label:留存, USD 56.79")?;
    assert!(!app.shows("id:extension-action-open-native"));
    assert!(!app.shows("id:extension-action-open-trend"));
    ready(&mut app, "id:extension-action-open-spending-categories")?;
    app.wait_for("text:财务分解")?;
    app.wait_for("text:支出分类")?;
    app.wait_for("text:第 1–1 / 共 1 项")?;
    ready(&mut app, "id:extension-action-category-spend-0")?;
    app.wait_for("text:Dining")?;
    app.wait_for("label:/^Fixture dining, −USD 43.21/")?;
    app.press("label:/^Fixture dining, −USD 43.21/")?;
    app.press("text:Edit")?;
    app.clear("label:Amount")?;
    app.type_text("label:Amount", "44.21")?;
    app.press("Save transaction")?;
    app.wait_for_gone("Save transaction", GONE)?;
    app.wait_for("label:/^Fixture dining, −USD 44.21/")?;
    app.press("label:Back")?;
    app.wait_for("text:财务分解")?;
    app.wait_for("text:USD 44.21")?;
    app.press("label:Back")?;
    app.wait_for("text:财务详情")?;
    app.wait_for(MONTH)?;
    app.wait_for("text:USD 44.21")?;
    app.wait_for("label:留存, USD 55.79")?;
    ready(&mut app, "id:extension-action-open-spending")?;
    app.wait_for("text:Recorded spending")?;
    app.wait_for("text:USD 44.21")?;
    app.press("label:Back")?;
    app.wait_for("text:财务详情")?;
    ready(&mut app, "id:extension-action-open-income-records")?;
    app.wait_for("text:各原币种普通收入记录（不含投资）；不是折算为 CNY 的净资产贡献。")?;
    app.wait_for("text:USD +100.00")?;
    app.press("label:Back")?;
    app.wait_for("text:财务详情")?;
    ready(&mut app, "id:extension-action-open-fx-usd")?;
    app.wait_for("text:USD → CNY")?;
    app.press("label:Back")?;
    app.wait_for("text:财务详情")?;
    app.press("label:Back")?;
    app.wait_for(MONTH)?;
    app.wait_for("text:USD 44.21")?;

    ready(&mut app, "id:extension-action-open-body")?;
    app.wait_for("text:身体详情")?;
    app.wait_for(MONTH)?;
    app.wait_for("text:400 kcal/日")?;
    app.wait_for("id:extension-heatmap")?;
    assert!(!app.shows("id:extension-action-day-2026-11-18"));
    ready(&mut app, "id:extension-action-day-2026-11-24")?;
    app.wait_for("text:记录日期")?;
    app.wait_for("Current lunch")?;
    assert!(!app.screen().matches("text:Prior lunch")?);
    assert!(!app.screen().matches("id:native-records-day")?);
    app.press("label:Back")?;
    app.wait_for("text:身体详情")?;
    app.wait_for(MONTH)?;
    app.wait_for("id:extension-heatmap")?;
    assert!(!app.shows("id:extension-action-open-native"));
    app.wait_for("text:Garmin 未连接")?;
    assert!(!app.shows("id:extension-action-sync-garmin"));
    ready(&mut app, "id:extension-action-open-body-trends")?;
    app.wait_for("text:体重与体脂趋势")?;
    app.wait_for("text:2026-11-01 — 2026-11-30")?;
    app.wait_for("text:七日滚动体重趋势")?;
    app.wait_for("id:trend-value")?;
    app.wait_for("text:−2.0 kg")?;
    app.wait_for("text:+2.0 kg")?;
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large trend text", |e| e.font_scale = 1.3)?;
    app.wait_for("text:2026-11-01 — 2026-11-30")?;
    for selector in ["text:2026-11-01 — 2026-11-30", "label:趋势窗口: 近 30 天"] {
        let layout = app.screen().layout(selector)?.unwrap();
        assert!(!layout.hidden && !layout.clipped, "{selector}: {layout:?}");
        assert!(
            layout.bounds.origin.x.0 >= 0.0
                && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1
        );
    }
    ready(&mut app, "label:趋势窗口: 近 90 天")?;
    app.wait_for("text:2026-09-02 — 2026-11-30")?;
    app.set_environment("normal trend text", |e| e.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    app.wait_for("text:七日滚动体重趋势")?;
    ready(&mut app, "label:曲线: 原始体重")?;
    app.wait_for("text:实测体重")?;
    ready(&mut app, "label:曲线: 体脂估计")?;
    app.wait_for("text:Segal BIA")?;
    app.wait_for("text:同算法体脂趋势")?;
    app.wait_for("text:24.0 %")?;
    ready(&mut app, "id:extension-action-fat-next")?;
    app.wait_for("text:Wu 2015")?;
    app.wait_for("text:26.0 %")?;
    app.wait_for("text:该算法只有一次可用估计；不绘制变化曲线。")?;
    assert!(!app.shows("id:extension-sparkline"));
    ready(&mut app, "id:extension-action-open-latest-weight")?;
    app.wait_for("text:Body metrics")?;
    app.wait_for("Edit weight")?;
    app.press("task-sheet >> label:Back")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:体重与体脂趋势")?;
    app.wait_for("text:2026-09-02 — 2026-11-30")?;
    app.press("label:Back")?;
    app.wait_for("text:身体详情")?;
    app.wait_for(MONTH)?;
    ready(&mut app, "label:期间: 上周")?;
    app.wait_for(DEFAULT_WEEK)?;
    app.wait_for("text:500 kcal/日")?;
    app.wait_for("text:每日摄入")?;
    ready(&mut app, "id:extension-action-open-calorie-goal")?;
    app.wait_for("text:Daily calorie goal")?;
    app.press("label:Back")?;
    app.wait_for("text:身体详情")?;
    ready(&mut app, "id:extension-action-open-body-profile")?;
    app.wait_for("text:You")?;
    app.press("label:Back")?;
    app.wait_for("text:身体详情")?;
    ready(&mut app, "id:extension-action-open-garmin-settings")?;
    app.wait_for("text:Paste your Garmin key")?;
    app.press("label:Back")?;
    app.wait_for("text:身体详情")?;
    app.wait_for(DEFAULT_WEEK)?;
    app.press("label:Back")?;
    app.wait_for(MONTH)?;

    ready(&mut app, "label:期间: 上周")?;
    app.wait_for(DEFAULT_WEEK)?;
    ready(&mut app, "id:extension-action-open-events")?;
    app.wait_for("text:事件详情")?;
    app.wait_for(DEFAULT_WEEK)?;
    ready(&mut app, "text:/^(已选|查看) · 咖啡 · 通用事件$/")?;
    app.wait_for("text:通用事件")?;
    app.wait_for("text:2026-11-24")?;
    app.wait_for("id:extension-sparkline")?;
    assert!(!app.shows("id:extension-action-open-native"));
    ready(&mut app, "id:extension-action-event-day-2026-11-24")?;
    app.wait_for("text:事件记录")?;
    app.wait_for("text:第 1–1 / 共 1 条记录")?;
    app.wait_for("text:2 杯")?;
    app.press("label:Back")?;
    app.wait_for("text:事件详情")?;
    ready(&mut app, "id:extension-action-open-event-association")?;
    app.wait_for("text:事件与睡眠")?;
    app.wait_for("text:两组各至少需要 2 个有睡眠记录的日期，目前不足以比较。")?;
    app.press("label:Back")?;
    app.wait_for("text:事件详情")?;
    app.press("label:Back")?;
    app.wait_for(DEFAULT_WEEK)?;
    ready(&mut app, "id:extension-action-open-notes")?;
    app.wait_for("text:复盘笔记")?;
    app.wait_for(DEFAULT_WEEK)?;
    app.wait_for("text:第 1–1 / 共 1 条笔记")?;
    app.wait_for("id:extension-control-note-day >> text:2026-11-24")?;
    ready(&mut app, "id:extension-action-edit-note-0")?;
    app.wait_for("id:review-note-day")?;
    assert_eq!(app.screen().input_text("label:One sentence")?, Some(NOTE));
    let first = "Walked and slept well. ".repeat(7);
    let long = format!(
        "{first}The original ending remains visible: {}",
        "观察".repeat(30)
    );
    assert!(long.chars().count() <= 280 && long.chars().count() > 160);
    app.clear("label:One sentence")?;
    app.type_text("label:One sentence", &long)?;
    app.press("label:Back")?;
    app.wait_for("text:复盘笔记")?;
    let first_chunk: String = long.chars().take(160).collect();
    let second_chunk: String = long.chars().skip(160).collect();
    app.wait_for(&format!("text:{first_chunk}"))?;
    app.wait_for(&format!("text:{second_chunk}"))?;
    let saved = || {
        db.query_row::<String, _, _>(
            "SELECT text FROM review_notes WHERE day='2026-11-24'",
            [],
            |row| row.get(0),
        )
        .unwrap()
    };
    assert_eq!(saved(), long);
    app.press("label:笔记日期")?;
    app.press("label:2026-11-29")?;
    app.wait_for("id:extension-control-note-day >> text:2026-11-29")?;
    ready(&mut app, "id:extension-action-edit-note")?;
    app.wait_for("id:review-note-day")?;
    assert_eq!(app.screen().input_text("label:One sentence")?, Some(""));
    app.type_text("label:One sentence", "New note on the selected day.")?;
    app.press("label:Back")?;
    app.wait_for("text:第 1–2 / 共 2 条笔记")?;
    app.wait_for("text:New note on the selected day.")?;
    assert_eq!(
        db.query_row::<String, _, _>(
            "SELECT text FROM review_notes WHERE day='2026-11-29'",
            [],
            |row| row.get(0),
        )
        .unwrap(),
        "New note on the selected day."
    );
    ready(&mut app, "id:extension-action-edit-note-0")?;
    app.wait_for("id:review-note-day")?;
    app.clear("label:One sentence")?;
    app.press("label:Back")?;
    app.wait_for("text:第 1–1 / 共 1 条笔记")?;
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM review_notes WHERE day='2026-11-29'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    assert_eq!(saved(), long);
    ready(&mut app, "label:期间: 上月")?;
    app.wait_for(MONTH)?;
    app.wait_for("text:第 1–6 / 共 7 条笔记")?;
    ready(&mut app, "id:extension-action-notes-next")?;
    app.wait_for("text:第 7–7 / 共 7 条笔记")?;
    app.wait_for("text:Earlier note 1")?;
    ready(&mut app, "id:extension-action-notes-prev")?;
    app.wait_for("text:第 1–6 / 共 7 条笔记")?;
    app.press("label:Back")?;
    app.wait_for(DEFAULT_WEEK)?;
    app.wait_for("id:extension-action-open-notes")?;

    // The focused semantic day did not change the selected Records provider.
    app.press("label:Records")?;
    app.wait_for("text:记录总览")?;
    manager(&mut app)?;
    app.press("text:回顾总览")?;
    app.press("Restore default page")?;
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Review")?;
    app.wait_for("id:period-strip")?;
    assert!(!app.shows(DEFAULT_WEEK));
    Ok(())
}

fn advanced_seed(dir: &Path) -> rusqlite::Connection {
    use navi_finance::{
        currency::{self, FxRate},
        holdings::{self, Kind, Quote, Security, Trade, store},
    };
    let db = prepared_db(dir);
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    let other = Account::new(AccountKind::Assets, "New cash").unwrap();
    let usd = Account::new_in(AccountKind::Assets, "USD cash", Currency::USD).unwrap();
    for account in [&cash, &other, &usd] {
        repository::create_account(&db, account).unwrap();
    }
    let entry = |id: &str, when: Day, source: Source| Entry {
        id: id.into(),
        at: when.0.at(12, 0, 0, 0),
        payee: id.into(),
        note: String::new(),
        source,
    };
    let baseline = day(2026, 10, 1);
    let current = day(2026, 11, 24);
    for transaction in [
        journal::opening(entry("Baseline", baseline, Source::Manual), &cash, 100_000),
        journal::opening(
            entry("USD baseline", baseline, Source::Manual),
            &usd,
            10_000,
        ),
        journal::spend(
            entry("Prior purchase", day(2026, 11, 17), Source::Manual),
            &cash,
            &Account::new(AccountKind::Expenses, "Prior only").unwrap(),
            1000,
        ),
        journal::receive(
            entry("CNY Salary", current, Source::Manual),
            &cash,
            &defaults::income("工资"),
            500_000,
        ),
        journal::receive(
            entry("USD Salary", day(2026, 11, 28), Source::Manual),
            &usd,
            &defaults::income("工资").in_currency(Currency::USD),
            1000,
        ),
        journal::spend(
            entry("USD purchase", day(2026, 11, 28), Source::Manual),
            &usd,
            &defaults::expense("餐饮").in_currency(Currency::USD),
            500,
        ),
        journal::opening(
            entry("Period opening", current, Source::Manual),
            &other,
            20_000,
        ),
        journal::adjustment(
            entry("Period correction", day(2026, 11, 25), Source::BalanceCheck),
            &cash,
            -2000,
        ),
        journal::spend(
            entry("December purchase", day(2026, 12, 2), Source::Manual),
            &cash,
            &defaults::expense("餐饮"),
            10_000,
        ),
    ] {
        repository::save(&db, &transaction.unwrap()).unwrap();
    }
    for i in 1..=9 {
        let category = Account::new(AccountKind::Expenses, &format!("Category {i}")).unwrap();
        repository::save(
            &db,
            &journal::spend(
                entry(&format!("Purchase {i}"), current, Source::Manual),
                &cash,
                &category,
                (10 - i) * 100,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let zero = Account::new(AccountKind::Expenses, "Zero net").unwrap();
    repository::save(
        &db,
        &journal::spend(
            entry("Zero spend", current, Source::Manual),
            &cash,
            &zero,
            1000,
        )
        .unwrap(),
    )
    .unwrap();
    let mut refund = journal::spend(
        entry("Zero refund", current, Source::Manual),
        &cash,
        &zero,
        1000,
    )
    .unwrap();
    for posting in &mut refund.postings {
        posting.amount = -posting.amount;
    }
    repository::save(&db, &refund).unwrap();
    currency::save_rates(
        &db,
        &[FxRate {
            currency: Currency::USD,
            day: baseline.0,
            rate: 7_000_000,
            source: "manual".into(),
        }],
    )
    .unwrap();
    let security = Security::new("fixture-etf", "Fixture ETF").unwrap();
    store::add_trade(
        &db,
        Some(&security),
        &Trade {
            id: "holding-open".into(),
            security: security.id.clone(),
            at: baseline.0.at(10, 0, 0, 0),
            kind: Kind::Opening,
            quantity: 100 * holdings::SCALE,
            price: 10 * holdings::SCALE,
            amount: 0,
            fee: 0,
            cash: None,
        },
        day(2026, 12, 5).0,
    )
    .unwrap();
    for (when, price) in [(baseline, 10), (day(2026, 11, 29), 12)] {
        store::set_quote(
            &db,
            &Quote {
                security: security.id.clone(),
                day: when.0,
                price: price * holdings::SCALE,
            },
            day(2026, 12, 5).0,
        )
        .unwrap();
    }
    db
}

#[test]
fn generated_advanced_finance_paginates_exact_details_and_opens_native_objects()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = advanced_seed(dir.path());
    let fixed = TimeZone::UTC
        .to_timestamp(day(2026, 12, 5).0.at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let settings = vec![(
        "settings.v1".into(),
        json!({"monthly_budget_minor":5000}).to_string(),
    )];
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        settings,
        None,
        nsh_core::time::Clock::manual(now),
    );
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("Monday-first locale", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
    })?;
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "review-overview.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::REVIEW_OVERVIEW.to_vec()),
        )]
    });
    manager(&mut app)?;
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-review-overview")?;
    app.press("text:回顾总览")?;
    app.press(GRANT)?;
    app.press("Use as main page · Review")?;
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Review")?;
    app.wait_for(DEFAULT_WEEK)?;
    ready(&mut app, "id:extension-action-open-finance")?;
    app.wait_for("text:财务详情")?;
    app.wait_for("text:净资产变化（CNY）")?;
    app.wait_for("text:CNY +5,370.00")?;
    app.wait_for("text:经济变化 CNY +5,190.00")?;
    app.wait_for("text:账务调整 CNY +180.00")?;
    assert!(!app.shows("id:extension-action-open-native"));
    ready(&mut app, "id:extension-action-open-spending-categories")?;
    app.wait_for("text:第 1–8 / 共 11 项")?;
    app.wait_for("text:Category 1")?;
    use nsh_core::geometry::{Points, Size};
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large breakdown text", |e| e.font_scale = 1.3)?;
    app.wait_for("text:第 1–8 / 共 11 项")?;
    for selector in ["text:第 1–8 / 共 11 项", "text:Category 1", "text:CNY 9.00"] {
        let layout = app.screen().layout(selector)?.unwrap();
        assert!(!layout.hidden && !layout.clipped, "{selector}: {layout:?}");
        assert!(
            layout.bounds.origin.x.0 >= 0.0
                && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1
        );
    }
    app.set_environment("normal breakdown text", |e| e.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    assert!(!app.shows("text:Prior only"));
    ready(&mut app, "id:extension-action-finance-next")?;
    app.wait_for("text:第 9–11 / 共 11 项")?;
    app.wait_for("text:Zero net")?;
    app.wait_for("text:CNY 0.00")?;
    app.wait_for("text:Prior only")?;
    assert!(!app.shows("查看分类 · Prior only"));
    ready(&mut app, "查看分类 · Zero net")?;
    app.wait_for("text:Zero net")?;
    app.wait_for("label:/^Zero spend, /")?;
    app.wait_for("label:/^Zero refund, /")?;
    app.press("label:Back")?;
    app.wait_for("text:第 9–11 / 共 11 项")?;
    ready(&mut app, "id:extension-action-finance-prev")?;
    app.wait_for("text:第 1–8 / 共 11 项")?;
    app.press("label:Back")?;
    app.wait_for("text:财务详情")?;

    ready(&mut app, "id:extension-action-open-investment")?;
    app.wait_for("text:投资收益明细")?;
    app.wait_for("text:Fixture ETF")?;
    app.wait_for("text:CNY +200.00")?;
    ready(&mut app, "id:extension-action-open-holding-0")?;
    app.wait_for_gone("text:投资收益明细", GONE)?;
    app.wait_for("text:Fixture ETF")?;
    app.press("label:Back")?;
    app.wait_for("text:投资收益明细")?;
    app.press("label:Back")?;
    app.wait_for("text:财务详情")?;
    ready(&mut app, "id:extension-action-open-openings")?;
    app.wait_for("text:期初录入明细")?;
    app.wait_for("text:Period opening")?;
    app.wait_for("text:CNY +200.00")?;
    ready(&mut app, "id:extension-action-open-transaction-0")?;
    app.wait_for("text:Opening balance")?;
    app.press("Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press("label:Back")?;
    app.wait_for("text:财务详情")?;
    ready(&mut app, "id:extension-action-open-adjustments")?;
    app.wait_for("text:余额调整明细")?;
    app.wait_for("text:Period correction")?;
    app.wait_for("text:CNY −20.00")?;
    ready(&mut app, "id:extension-action-open-transaction-0")?;
    app.wait_for("text:Balance adjustment")?;
    app.press("Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press("label:Back")?;
    app.wait_for("text:财务详情")?;

    ready(&mut app, "id:extension-action-open-spending-records")?;
    app.wait_for("text:各原币种普通支出记录（不含投资）；不是折算为 CNY 的净资产贡献。")?;
    app.wait_for("text:USD purchase")?;
    app.wait_for("text:USD +5.00")?;
    app.press("label:Back")?;
    app.wait_for("text:财务详情")?;
    ready(&mut app, "id:extension-action-net-income-records")?;
    app.wait_for("text:各原币种普通收入记录（不含投资）；不是折算为 CNY 的净资产贡献。")?;
    app.wait_for("text:USD +10.00")?;
    app.wait_for("text:CNY +5,000.00")?;
    ready(&mut app, "查看记录 · CNY Salary")?;
    app.wait_for("task-sheet")?;
    app.press("text:Edit")?;
    app.clear("label:Amount")?;
    app.type_text("label:Amount", "5100")?;
    app.press("Save transaction")?;
    app.wait_for_gone("Save transaction", GONE)?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:CNY +5,100.00")?;
    app.press("label:Back")?;
    app.wait_for("text:财务详情")?;
    app.wait_for("text:CNY +5,470.00")?;
    ready(&mut app, "id:extension-action-open-trend")?;
    app.wait_for("text:Asset changes")?;
    app.press("label:Back")?;
    app.wait_for("text:财务详情")?;
    app.press("label:Back")?;
    app.wait_for(DEFAULT_WEEK)?;

    ready(&mut app, "label:期间: 上月")?;
    app.wait_for(MONTH)?;
    ready(&mut app, "id:extension-action-newer")?;
    app.wait_for("text:本月 · 2026-12-01 — 2026-12-05 · 进行中")?;
    ready(&mut app, "id:extension-action-open-finance")?;
    app.wait_for("text:财务详情")?;
    app.wait_for("text:已超预算 CNY 50.00")?;
    app.wait_for("text:200%")?;
    app.wait_for("text:第 5/31 天 · 日历节奏参考 CNY 8.06")?;
    ready(&mut app, "id:extension-action-open-budget")?;
    app.wait_for("text:Monthly budget")?;
    app.clear("label:Monthly budget")?;
    app.type_text("label:Monthly budget", "120")?;
    app.press("Save")?;
    app.wait_for("text:财务详情")?;
    app.wait_for("text:预算剩余 CNY 20.00")?;
    app.wait_for("text:83%")?;
    app.wait_for("text:第 5/31 天 · 日历节奏参考 CNY 19.35")?;
    app.press("label:Back")?;
    manager(&mut app)?;
    app.press("text:回顾总览")?;
    app.press(GRANT)?;
    assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='review-overview' AND permission='read-review'", [], |row| row.get::<_,bool>(0)).unwrap());
    app.press("Open extension page")?;
    app.wait_for("text:请在扩展权限中允许读取回顾汇总，才能查看所选期间的记录。")?;
    Ok(())
}

#[test]
fn generated_body_detail_syncs_only_on_owner_action_and_keeps_sparse_latest() -> Result<(), String>
{
    use nsh_testing::StubRoute;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-10-01',70.5,0)",
        [],
    )
    .unwrap();
    let fixed = TimeZone::UTC
        .to_timestamp(day(2026, 12, 5).0.at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let entries = vec![
        ("secret.garmin-key.v1".into(),"GCDC-fixture-key".into()),
        ("garmin.v1".into(),json!({"region":"china","last_sync_ms":fixed.as_millisecond(),"energy_history_synced":true}).to_string()),
    ];
    let daily = json!({"data":[
       {"calendarDate":"2026-11-24","movement":{"steps":{"value":8000}},"calories":{"burnedTotal":2100}},
       {"calendarDate":"2026-11-17","movement":{"steps":{"value":6000}},"calories":{"burnedTotal":2000}}
    ]});
    let sleep = json!([{"calendarDate":"2026-11-24","sleepTimeSeconds":25200},{"calendarDate":"2026-11-17","sleepTimeSeconds":21600}]);
    let hrv = json!({"hrvSummaries":[{"calendarDate":"2026-11-24","lastNightAvg":75,"status":"BALANCED"}]});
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
            StubRoute::Response(raw(200, &sleep.to_string())),
        ),
        (
            format!("GET {GARMIN_CN}/hrv-service/*"),
            StubRoute::Response(raw(200, &hrv.to_string())),
        ),
    ]));
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        entries,
        Some(network.clone()),
        nsh_core::time::Clock::manual(now),
    );
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("Monday-first locale", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
    })?;
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "review-overview.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::REVIEW_OVERVIEW.to_vec()),
        )]
    });
    manager(&mut app)?;
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-review-overview")?;
    app.press("text:回顾总览")?;
    app.press(GRANT)?;
    app.press("Use as main page · Review")?;
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Review")?;
    app.wait_for(DEFAULT_WEEK)?;
    ready(&mut app, "id:extension-action-open-body")?;
    app.wait_for("text:身体详情")?;
    app.wait_for("text:Garmin 已连接")?;
    app.wait_for("text:本期覆盖不足 · 前期覆盖不足")?;
    assert!(
        network.requests().is_empty(),
        "read-only Review must not start Garmin transport"
    );
    ready(&mut app, "id:extension-action-open-body-trends")?;
    app.wait_for("text:2026-10-31 — 2026-11-29")?;
    app.wait_for("text:最近实测早于所选趋势窗口。")?;
    app.wait_for("text:70.5 kg")?;
    app.wait_for("text:所选趋势区间没有可绘制的体重观测。")?;
    assert!(!app.shows("id:extension-sparkline"));
    ready(&mut app, "id:extension-action-open-latest-weight")?;
    app.wait_for("text:Body metrics")?;
    app.wait_for("Edit weight")?;
    app.press("task-sheet >> label:Back")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:最近实测早于所选趋势窗口。")?;
    app.press("label:Back")?;
    app.wait_for("text:身体详情")?;
    assert!(network.requests().is_empty());

    ready(&mut app, "id:extension-action-sync-garmin")?;
    app.wait_for("text:/同步中/")?;
    let reply = held
        .recv_timeout(GONE)
        .map_err(|_| "Garmin request not observed")?;
    assert!(!app.shows("id:extension-action-sync-garmin"));
    reply.send(raw(429, "Too Many Requests"));
    app.wait_for("text:Garmin 请求受限，请稍后重试。")?;
    app.wait_for("重试同步本期及前期")?;
    let before = network.requests().len();
    assert!(before > 0);
    ready(&mut app, "id:extension-action-sync-garmin")?;
    app.wait_for("text:本期已覆盖 · 前期已覆盖")?;
    app.wait_for("text:7 小时 0 分")?;
    app.wait_for("text:本期 1 天 · 前期 6 小时 0 分（1 天）")?;
    app.wait_for("text:8000 步")?;
    app.wait_for("text:75.0 ms")?;
    let daily_requests: Vec<_> = network
        .requests()
        .into_iter()
        .filter(|r| r.url.contains("/v2/dailysummaries?"))
        .collect();
    assert_eq!(daily_requests.len(), 2);
    for request in daily_requests {
        assert!(
            request.url.contains("startDate=2026-11-16")
                && request.url.contains("endDate=2026-11-29"),
            "{request:?}"
        );
    }
    assert_eq!(
        db.query_row("SELECT count(*) FROM garmin_days", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        2
    );
    Ok(())
}

fn event_provider(owner: &str, name: &str, prefix: &str, contributes: bool) -> Vec<u8> {
    let kinds:Vec<_>=(1..=12).map(|i|json!({"id":format!("habit-{i:02}"),"name":format!("{prefix}{i:02}"),"value":{"type":"quantity","unit":"ml","step":1},"pinned":true})).collect();
    let mut manifest = json!({"id":owner,"name":name,"version":"1.0.0","api":"2","slots":[],"permissions":["write-events"],"record_kinds":kinds});
    let mut package = json!({"format":1,"manifest":manifest.clone(),"script":"","contracts":[]});
    if contributes {
        manifest["slots"] = json!(["review-sections"]);
        manifest["permissions"] = json!(["write-events", "read-finance"]);
        manifest["inputs"] = json!({"transactions_days":30});
        package = json!({"format":1,"manifest":manifest,
          "script":"function handle({slot,api}){return {views:[{slot,view:{type:'text',text:'Foreign period '+api.scope.from+' — '+api.scope.to+' · own '+(api.can('read-finance')?'allowed':'denied')}}]}}",
          "contracts":[{"id":"view-1","type":"view","case":{"slot":"review-sections","inputs":{"today":"2026-12-05","scope":{"type":"review","from":"2026-11-23","to":"2026-11-29"},"storage":{}},"expected":{"views":[{"slot":"review-sections","view":{"type":"text","text":"Foreign period 2026-11-23 — 2026-11-29 · own allowed"}}]}}}]});
    }
    package.to_string().into_bytes()
}

fn install_event_package(
    app: &mut Headless,
    owner: &str,
    name: &str,
    bytes: Vec<u8>,
) -> Result<(), String> {
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "events.nwx",
            "application/json",
            ImageData::new(bytes.clone()),
        )]
    });
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for(&format!("id:extension-{owner}"))?;
    app.press(&format!("text:{name}"))?;
    app.press("text:/^Add own event records/")?;
    app.press("label:Back")
}

fn choose_event(app: &mut Headless, name: &str, owner: &str) -> Result<(), String> {
    // Search actual host pages, not the bounded overview projection. Wait for
    // each requested page before using its accepted actions.
    let selector = format!("text:/^(已选|查看) · {name} · {owner}$/");
    let pages = [
        "text:第 1–8 / 共 26 个类型",
        "text:第 9–16 / 共 26 个类型",
        "text:第 17–24 / 共 26 个类型",
        "text:第 25–26 / 共 26 个类型",
    ];
    app.wait_until("event kind page rendered", GONE, |screen| {
        pages
            .iter()
            .any(|page| screen.matches(page).unwrap_or(false))
    })?;
    if app.screen().matches(&selector)? {
        ready(app, &selector)?;
        return app.wait_for(&format!("text:已选 · {name} · {owner}"));
    }
    let current = pages
        .iter()
        .position(|page| app.screen().matches(page).unwrap_or(false))
        .ok_or("No event page")?;
    for page in (0..current).rev() {
        ready(app, "id:extension-action-event-page-prev")?;
        app.wait_for(pages[page])?;
    }
    for (index, page) in pages.iter().enumerate() {
        app.wait_for(page)?;
        if app.screen().matches(&selector)? {
            ready(app, &selector)?;
            return app.wait_for(&format!("text:已选 · {name} · {owner}"));
        }
        if index + 1 < pages.len() {
            ready(app, "id:extension-action-event-page-next")?;
        }
    }
    Err(format!(
        "event kind {name} from {owner} was not in the complete pages"
    ))
}

#[test]
fn generated_events_review_paginates_real_kinds_records_and_observed_sleep() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let fixed = TimeZone::UTC
        .to_timestamp(day(2026, 12, 5).0.at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let clock = || nsh_core::time::Clock::manual(now);
    let (mut app, storage) = start_in_with_clock(Some(dir.path()), Vec::new(), None, clock());
    manager(&mut app)?;
    install_event_package(
        &mut app,
        "event-provider-a",
        "A Events",
        event_provider("event-provider-a", "A Events", "A", false),
    )?;
    install_event_package(
        &mut app,
        "event-provider-b",
        "B Events",
        event_provider("event-provider-b", "B Events", "B", true),
    )?;
    // Legacy scoped data grants may be preselected in the install review;
    // explicitly revoke this foreign provider's grant before mounting.
    app.press("text:B Events")?;
    let grants = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let read_finance = || -> bool {
        grants.query_row("SELECT granted FROM ext_grants WHERE ext='event-provider-b' AND permission='read-finance'",[],|row|row.get(0)).unwrap()
    };
    if read_finance() {
        app.press("text:/^Read CNY transactions/")?;
    }
    assert!(!read_finance());
    app.press("label:Back")?;
    drop(grants);
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "review-overview.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::REVIEW_OVERVIEW.to_vec()),
        )]
    });
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-review-overview")?;
    app.press("text:回顾总览")?;
    app.press(GRANT)?;
    app.press("Use as main page · Review")?;
    let stored = storage.entries().into_iter().collect();
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    // The mounted kind is B12, but the historical record keeps the name
    // and owner that were saved at the time.
    for i in 0..11 {
        let (d, hour) = if i < 5 {
            (24, 8 + i)
        } else if i < 10 {
            (27, 8 + i - 5)
        } else {
            (26, 9)
        };
        let when = day(2026, 11, d);
        let row = StoredEvent {
            id: format!("{:032x}", i + 1),
            extension_id: "event-provider-b".into(),
            extension_name: "Original B".into(),
            kind: RecordKind {
                id: "habit-12".into(),
                name: "Original B12".into(),
                value: ValueSpec::Quantity {
                    unit: "ml".into(),
                    step: 1,
                },
                pinned: true,
            },
            day: when.to_string(),
            at_ms: TimeZone::UTC
                .to_timestamp(when.0.at(hour, 0, 0, 0))
                .unwrap()
                .as_millisecond(),
            value: EventValue::Quantity((i + 1) as u32),
        };
        db.execute(
            "INSERT INTO ext_events VALUES(?1,'event-provider-b',?2)",
            rusqlite::params![row.id, serde_json::to_string(&row).unwrap()],
        )
        .unwrap();
    }
    for (d, seconds) in [(24, 25200), (27, 28800), (25, 21600), (28, 25200)] {
        let when = day(2026, 11, d).to_string();
        db.execute(
            "INSERT INTO garmin_days(day,body,fetched_at_ms) VALUES(?1,?2,0)",
            rusqlite::params![
                when,
                json!({"day":when,"sleep_seconds":seconds}).to_string()
            ],
        )
        .unwrap();
    }
    let (mut app, _) = start_in_with_clock(Some(dir.path()), stored, None, clock());
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("Monday-first locale", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
        e.locale_settings.time_zone = nsh_core::platform::TimeZone::parse("UTC").unwrap();
    })?;
    app.press("label:Review")?;
    app.wait_for(DEFAULT_WEEK)?;
    ready(&mut app, "id:extension-action-open-events")?;
    app.wait_for("text:事件详情")?;
    app.wait_for("text:第 1–8 / 共 26 个类型")?;
    app.wait_for("text:Foreign period 2026-11-23 — 2026-11-29 · own denied")?;
    assert!(!app.screen().matches("id:extension-action-open-native")?);
    use nsh_core::geometry::{Points, Size};
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large event text", |e| e.font_scale = 1.3)?;
    let layout = app.screen().layout("text:第 1–8 / 共 26 个类型")?.unwrap();
    assert!(
        !layout.hidden
            && layout.bounds.origin.x.0 >= 0.0
            && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1,
        "{layout:?}"
    );
    app.set_environment("normal events text", |e| e.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    for count in [
        "text:第 9–16 / 共 26 个类型",
        "text:第 17–24 / 共 26 个类型",
        "text:第 25–26 / 共 26 个类型",
    ] {
        ready(&mut app, "id:extension-action-event-page-next")?;
        app.wait_for(count)?;
    }
    choose_event(&mut app, "B12", "B Events")?;
    app.wait_for("text:66 ml")?;
    app.wait_for("id:extension-sparkline")?;
    ready(&mut app, "id:extension-action-open-event-records")?;
    app.wait_for("text:事件记录")?;
    app.wait_for("text:第 1–8 / 共 11 条记录")?;
    app.wait_for("text:Original B · Original B12")?;
    app.wait_for("text:2026-11-27 12:00:00")?;
    ready(&mut app, "id:extension-action-records-next")?;
    app.wait_for("text:第 9–11 / 共 11 条记录")?;
    ready(&mut app, "id:extension-action-open-event-record-0")?;
    app.wait_for("text:Event")?;
    app.wait_for("text:Original B12")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Delete record".into()));
    app.press("text:Delete record")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:第 9–10 / 共 10 条记录")?;
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_events WHERE ext='event-provider-b'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        10
    );
    app.press("Undo")?;
    app.wait_for("text:第 9–11 / 共 11 条记录")?;
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_events WHERE ext='event-provider-b'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        11
    );
    app.press("label:Back")?;
    app.wait_for("text:事件详情")?;
    app.wait_for("text:66 ml")?;
    ready(&mut app, "id:extension-action-event-day-2026-11-24")?;
    app.wait_for("text:第 1–5 / 共 5 条记录")?;
    app.wait_for("text:2026-11-24 08:00:00")?;
    app.press("label:Back")?;
    app.wait_for("text:事件详情")?;
    ready(&mut app, "id:extension-action-open-event-association")?;
    app.wait_for("text:事件与睡眠")?;
    app.wait_for("text:7 小时 30 分")?;
    app.wait_for("text:6 小时 30 分")?;
    app.wait_for("text:以上为两组平均睡眠时长。仅为观察关联，不能说明事件导致睡眠变化。")?;
    app.press("label:Back")?;
    app.wait_for("text:事件详情")?;
    ready(&mut app, "label:期间: 上月")?;
    app.wait_for(MONTH)?;
    app.wait_for("text:Foreign period 2026-11-01 — 2026-11-30 · own denied")?;
    app.wait_for("text:第 1–8 / 共 26 个类型")?;
    choose_event(&mut app, "B12", "B Events")?;
    app.wait_for("id:extension-heatmap")?;
    assert!(
        !app.screen()
            .matches("id:extension-action-event-day-2026-11-01")?
    );
    ready(&mut app, "id:extension-action-event-day-2026-11-27")?;
    app.wait_for("text:第 1–5 / 共 5 条记录")?;
    app.press("label:Back")?;
    app.wait_for("text:事件详情")?;
    choose_event(&mut app, "A01", "A Events")?;
    ready(&mut app, "id:extension-action-open-event-association")?;
    app.wait_for("text:两组各至少需要 2 个有睡眠记录的日期，目前不足以比较。")?;
    app.press("label:Back")?;
    app.wait_for("text:事件详情")?;
    app.press("label:Back")?;
    app.wait_for(DEFAULT_WEEK)?;
    Ok(())
}
