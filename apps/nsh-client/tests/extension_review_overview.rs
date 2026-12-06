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
    db
}

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")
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
        Vec::new(),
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
    app.wait_for("text:财务详情")?;
    app.wait_for(MONTH)?;
    app.wait_for("text:USD 44.21")?;
    app.wait_for("label:留存, USD 55.79")?;
    ready(&mut app, "id:extension-action-open-native")?;
    app.wait_for("text:Finance")?;
    app.wait_for("text:Nov 1 – 30")?;
    app.wait_for("text:USD 44.21")?;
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
    assert!(!app.shows("id:extension-action-day-2026-11-02"));
    ready(&mut app, "id:extension-action-day-2026-11-24")?;
    app.wait_for("id:review-records-day")?;
    app.wait_for("Current lunch")?;
    assert!(!app.shows("Prior lunch"));
    app.press("label:Back")?;
    app.wait_for("text:身体详情")?;
    app.wait_for(MONTH)?;
    app.wait_for("id:extension-heatmap")?;
    ready(&mut app, "label:期间: 上周")?;
    app.wait_for(DEFAULT_WEEK)?;
    ready(&mut app, "id:extension-action-open-native")?;
    app.wait_for("text:Body")?;
    app.wait_for("text:Nov 23 – 29")?;
    app.wait_for("text:500")?;
    app.wait_for("text:2 of 7 days logged")?;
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
    ready(&mut app, "text:/^(已选|查看) · 咖啡$/")?;
    app.wait_for("text:通用事件")?;
    app.wait_for("text:2026-11-24")?;
    app.wait_for("id:extension-sparkline")?;
    ready(&mut app, "id:extension-action-open-native")?;
    app.wait_for("text:Events and extensions")?;
    app.wait_for("text:Nov 23 – 29")?;
    app.wait_for("text:咖啡")?;
    app.press("label:Back")?;
    app.wait_for("text:事件详情")?;
    app.press("label:Back")?;
    app.wait_for(DEFAULT_WEEK)?;
    ready(&mut app, "id:extension-action-open-notes")?;
    app.wait_for("text:Review notes")?;
    app.wait_for("text:Nov 23 – 29")?;
    assert_eq!(app.screen().input_text("label:One sentence")?, Some(NOTE));
    app.clear("label:One sentence")?;
    app.type_text("label:One sentence", "Walked and slept well.")?;
    app.press("label:Back")?;
    app.wait_for(DEFAULT_WEEK)?;
    app.wait_for("text:Walked and slept well.")?;
    assert_eq!(
        db.query_row::<String, _, _>(
            "SELECT text FROM review_notes WHERE day='2026-11-24'",
            [],
            |row| row.get(0)
        )
        .unwrap(),
        "Walked and slept well."
    );

    // The focused native day did not replace the selected Records provider.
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
