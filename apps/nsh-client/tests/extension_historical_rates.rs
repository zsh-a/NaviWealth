//! The selected valuation family owns exact Review rate spans, not a generic FX page.
use crate::common;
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
    app.press_ready("label:Today")?;
    app.open_extension_manager()
}

fn back_to_home(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    Ok(())
}

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    ready(app, &selector)
}

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.press_ready(selector)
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
    assert!(db.query_row("SELECT granted FROM ext_grants WHERE ext='valuation-maintenance' AND permission='read-valuation-records'",[],|r|r.get::<_,bool>(0)).unwrap());
    app.press_ready("label:Review")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for("id:extension-action-period-week-1 >> text:11月23日—29日")?;
    common::review::press(&mut app, "id:extension-action-open-finance")?;
    app.wait_for("text:财务详情")?;
    action(&mut app, "open-fx-usd")?;
    app.wait_for("text:历史汇率")?;
    app.wait_for("text:2026-11-22 — 2026-11-29")?;
    app.wait_for("text:缺少汇率 · 2026-11-22 — 2026-11-29")?;
    app.wait_for("text:下一条汇率记录")?;
    app.wait_for("text:7.123456")?;
    assert!(!app.shows("text:HKD → CNY"));
    assert!(!app.shows("id:extension-action-edit-historical-rate-0"));
    assert!(!app.shows("id:extension-action-native-detail"));
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    ready(&mut app, "label:期间: 本周")?;
    common::review::selected(&mut app, "week-0")?;
    app.wait_for("id:extension-action-period-week-0 >> text:进行中 · 11/30—12/5")?;
    common::review::press(&mut app, "id:extension-action-open-finance")?;
    action(&mut app, "open-fx-usd")?;
    app.wait_for("text:2026-11-29 — 2026-12-05")?;
    app.wait_for("text:缺少汇率 · 2026-11-29 — 2026-12-02")?;
    action(&mut app, "edit-historical-rate")?;
    app.wait_for("label:Exchange rate")?;
    assert_eq!(app.screen().input_text("label:Exchange rate")?, Some(""));
    app.press_ready("text:Sunday, November 29")?;
    app.wait_for("id:date-2026-11-28")?;
    assert!(!app.screen().enabled("id:date-2026-11-28")?);
    assert!(app.screen().enabled("id:date-2026-11-29")?);
    app.press_ready("task-header >> label:Back")?;
    app.wait_for("label:Exchange rate")?;
    app.press_ready("task-header >> label:Cancel")?;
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
    app.type_ready("label:Exchange rate", "7.000001")?;
    app.press_ready("Save rate")?;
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
    app.press_ready("label:Back")?;
    app.wait_for("text:净资产变化（CNY）")?;
    app.wait_for_gone("id:extension-action-open-fx-usd", GONE)?;
    app.press_ready("label:Back")?;
    ready(&mut app, "label:期间: 上月")?;
    common::review::selected(&mut app, "month-1")?;
    app.wait_for("id:extension-action-period-month-1 >> text:11月1日—30日")?;
    common::review::press(&mut app, "id:extension-action-open-finance")?;
    action(&mut app, "open-fx-hkd")?;
    app.wait_for("text:2026-10-31 — 2026-11-30")?;
    app.wait_for("text:缺少汇率 · 2026-10-31 — 2026-11-04")?;
    app.wait_for("text:共 12 个汇率")?;
    app.wait_for("id:historical-rates")?;
    // Scroll the page's viewport rather than replacing the visible batch.
    for _ in 0..15 {
        if app
            .screen()
            .layout("id:extension-action-edit-historical-rate-11")?
            .is_some_and(|row| !row.clipped)
        {
            break;
        }
        if app.scroll("id:historical-rates", Points(320.0)).is_err() {
            break;
        }
    }
    app.wait_for("id:extension-action-edit-historical-rate-11")?;
    app.wait_for("id:extension-action-edit-historical-rate-0")?;
    app.wait_for("text:0.9")?;
    assert!(
        !app.screen()
            .matches("id:extension-action-historical-rates-next")?
    );
    assert!(!app.shows("text:USD → CNY"));
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    manager(&mut app)?;
    app.press_ready("text:估值维护")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Read valuation records/")?;
    back_to_home(&mut app)?;
    app.press_ready("label:Review")?;
    app.wait_for("label:期间: 上月")?;
    if !app
        .screen()
        .accessibility(Some("id:extension-action-period-month-1"))?
        .is_some_and(|node| node.selected)
    {
        ready(&mut app, "label:期间: 上月")?;
    }
    common::review::selected(&mut app, "month-1")?;
    app.wait_for("id:extension-action-period-month-1 >> text:11月1日—30日")?;
    common::review::press(&mut app, "id:extension-action-open-finance")?;
    action(&mut app, "open-fx-hkd")?;
    app.wait_for("id:provider-unavailable")?;
    assert!(!app.shows("text:缺少汇率 · 2026-10-31 — 2026-11-04"));
    app.press_ready("Manage extension")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Read valuation records/")?;
    app.press_ready("label:Back")?;
    app.press_ready("Try again")?;
    app.wait_for("text:2026-10-31 — 2026-11-30")?;
    app.wait_for("text:缺少汇率 · 2026-10-31 — 2026-11-04")?;
    Ok(())
}
