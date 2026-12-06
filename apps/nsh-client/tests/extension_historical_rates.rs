//! The selected valuation family owns exact Review rate spans, not a generic FX page.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use jiff::{civil::date, tz::TimeZone};
use navi_finance::{
    account::{Account, AccountKind},
    currency::{self, Currency, FxRate},
    journal::{self, Entry, Source},
    repository,
};
use nsh_core::{
    geometry::Points,
    platform::{Locale, LocaleSettings},
};

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press("label:Today")?;
    app.press("label:Settings")?;
    app.scroll("text:Connections", Points(500.0))?;
    app.press("text:Extensions")
}

fn install(app: &mut Headless, id: &str, bytes: &'static [u8]) -> Result<(), String> {
    let filename = format!("{id}.nwx");
    app.on_pick(move |_| {
        vec![PickedFile::new(
            filename.clone(),
            "application/json",
            ImageData::new(bytes.to_vec()),
        )]
    });
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for(&format!("id:extension-{id}"))
}

fn back_to_home(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    Ok(())
}

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    ready(app, &selector)
}

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_until(selector, GONE, |screen| {
        screen.enabled(selector).unwrap_or(false)
    })?;
    app.press(selector)
}

fn seed(dir: &Path) -> rusqlite::Connection {
    let db = prepared_db(dir);
    for (id, currency, day) in [
        ("Dollar", Currency::USD, date(2026, 11, 1)),
        ("HK", Currency::HKD, date(2026, 10, 15)),
    ] {
        let account = Account::new_in(AccountKind::Assets, id, currency).unwrap();
        repository::save(
            &db,
            &journal::opening(
                Entry {
                    id: id.into(),
                    at: day.at(9, 0, 0, 0),
                    payee: String::new(),
                    note: String::new(),
                    source: Source::Manual,
                },
                &account,
                10_000,
            )
            .unwrap(),
        )
        .unwrap();
    }
    for (day, rate) in [(3, 7_123_456), (4, 7_234_567), (5, 7_345_678)] {
        currency::save_rate(
            &db,
            &FxRate {
                currency: Currency::USD,
                day: date(2026, 12, day),
                rate,
                source: "manual".into(),
            },
        )
        .unwrap();
    }
    for i in 0..12 {
        currency::save_rate(
            &db,
            &FxRate {
                currency: Currency::HKD,
                day: date(2026, 11, 5 + 2 * i),
                rate: 900_000 + i64::from(i),
                source: "manual".into(),
            },
        )
        .unwrap();
    }
    db
}

#[test]
fn historical_valuation_family_preserves_review_period_and_owner_editor() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let fixed = TimeZone::UTC
        .to_timestamp(date(2026, 12, 5).at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let (mut app, storage) = start_in_with_clock(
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
    manager(&mut app)?;
    install(
        &mut app,
        "valuation-maintenance",
        navi_extensions::examples::VALUATION_MAINTENANCE,
    )?;
    app.press("text:估值维护")?;
    app.press("Use for prices and rates")?;
    app.wait_for("Restore native prices and rates")?;
    let choice = &storage.entries()["extension.entry-providers.v2"];
    assert!(choice.contains("valuation-maintenance") && !choice.contains("historical-rate"));
    assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='valuation-maintenance' AND permission='read-valuation-records'",[],|r|r.get::<_,bool>(0)).unwrap());
    back_to_home(&mut app)?;
    review_finance(&mut app)?;
    app.press("Missing exchange rates · USD")?;
    app.wait_for("text:2026-11-29 – 2026-12-05")?;
    app.wait_for("text:/Missing rate.*2026-11-29.*2026-12-02/")?;
    app.press("label:Back")?;
    app.press("label:Back")?;
    manager(&mut app)?;
    app.press("text:估值维护")?;
    app.press("text:/^Read valuation records/")?;
    app.press("label:Back")?;
    install(
        &mut app,
        "review-overview",
        navi_extensions::examples::REVIEW_OVERVIEW,
    )?;
    app.press("text:回顾总览")?;
    app.press("text:/^Read selected period summaries/")?;
    app.press("Use as main page · Review")?;
    back_to_home(&mut app)?;
    app.press("label:Review")?;
    app.wait_for("text:上周 · 2026-11-23 — 2026-11-29")?;
    action(&mut app, "open-finance")?;
    app.wait_for("text:财务详情")?;
    action(&mut app, "open-fx-usd")?;
    app.wait_for("text:历史汇率")?;
    app.wait_for("text:2026-11-22 — 2026-11-29")?;
    app.wait_for("text:缺少汇率 · 2026-11-22 — 2026-11-29")?;
    app.wait_for("text:下一条汇率记录")?;
    app.wait_for("text:7.123456")?;
    assert!(!app.shows("text:HKD → CNY"));
    assert!(!app.shows("id:extension-action-edit-historical-rate-0"));
    action(&mut app, "native-detail")?;
    app.wait_for("text:2026-11-22 – 2026-11-29")?;
    app.wait_for("text:Next recorded rate")?;
    app.press("label:Back")?;
    app.wait_for("text:下一条汇率记录")?;
    app.press("label:Back")?;
    app.press("label:Back")?;
    ready(&mut app, "label:期间: 本周")?;
    app.wait_for("text:本周 · 2026-11-30 — 2026-12-05 · 进行中")?;
    action(&mut app, "open-finance")?;
    action(&mut app, "open-fx-usd")?;
    app.wait_for("text:2026-11-29 — 2026-12-05")?;
    app.wait_for("text:缺少汇率 · 2026-11-29 — 2026-12-02")?;
    action(&mut app, "edit-historical-rate")?;
    app.wait_for("label:Exchange rate")?;
    assert_eq!(app.screen().input_text("label:Exchange rate")?, Some(""));
    app.press("text:Sunday, November 29")?;
    app.wait_for("id:date-2026-11-28")?;
    assert!(!app.screen().enabled("id:date-2026-11-28")?);
    assert!(app.screen().enabled("id:date-2026-11-29")?);
    app.press("Cancel")?;
    app.wait_for("label:Exchange rate")?;
    app.press("Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:缺少汇率 · 2026-11-29 — 2026-12-02")?;
    assert!(
        currency::rate_in(
            &currency::rates(&db).unwrap(),
            Currency::USD,
            date(2026, 11, 29)
        )
        .is_none()
    );
    action(&mut app, "edit-historical-rate")?;
    app.wait_for("label:Exchange rate")?;
    app.type_text("label:Exchange rate", "7.000001")?;
    app.press("Save rate")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:7.000001")?;
    assert!(!app.shows("text:/^缺少汇率 ·/"));
    assert_eq!(
        currency::rate_in(
            &currency::rates(&db).unwrap(),
            Currency::USD,
            date(2026, 11, 29)
        )
        .unwrap()
        .rate,
        7_000_001
    );
    app.press("label:Back")?;
    app.wait_for("text:净资产变化（CNY）")?;
    app.wait_for_gone("id:extension-action-open-fx-usd", GONE)?;
    app.press("label:Back")?;
    ready(&mut app, "label:期间: 上月")?;
    app.wait_for("text:上月 · 2026-11-01 — 2026-11-30")?;
    action(&mut app, "open-finance")?;
    action(&mut app, "open-fx-hkd")?;
    app.wait_for("text:2026-10-31 — 2026-11-30")?;
    app.wait_for("text:缺少汇率 · 2026-10-31 — 2026-11-04")?;
    app.wait_for("text:第 1–8 / 共 12 个汇率")?;
    action(&mut app, "historical-rates-next")?;
    app.wait_for("text:第 9–12 / 共 12 个汇率")?;
    app.wait_for("text:0.9")?;
    assert!(!app.shows("text:USD → CNY"));
    app.press("label:Back")?;
    app.press("label:Back")?;
    manager(&mut app)?;
    app.press("text:估值维护")?;
    app.press("text:/^Read valuation records/")?;
    back_to_home(&mut app)?;
    app.press("label:Review")?;
    app.wait_for("label:期间: 上月")?;
    if !app.shows("text:上月 · 2026-11-01 — 2026-11-30") {
        ready(&mut app, "label:期间: 上月")?;
    }
    app.wait_for("text:上月 · 2026-11-01 — 2026-11-30")?;
    action(&mut app, "open-finance")?;
    action(&mut app, "open-fx-hkd")?;
    app.wait_for("text:2026-10-31 – 2026-11-30")?;
    app.wait_for("text:/Missing rate.*2026-10-31.*2026-11-04/")?;
    Ok(())
}
