//! The standalone semantic valuation provider works independently of the Assets tab.
use crate::common;
use common::*;
use navi_finance::{
    account::Account,
    catalog::{self, SecurityBinding},
    currency::{self, Currency, FxRate},
    history::{self, DailyBar},
    holdings::{self, Kind, Quote, Security, Trade, store},
    journal, repository,
};
use nsh_core::geometry::Points;

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()
}

fn provider(app: &mut Headless) -> Result<(), String> {
    app.wait_for("id:extension-valuation-maintenance")?;
    app.press_ready("text:估值维护")
}

fn back_to_assets(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Assets")
}

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    tab::press(app, "pane-assets", &selector)
}

/// Reach a later virtualized row by scrolling the feature's sole viewport.
fn scroll_to(app: &mut Headless, list: &str, row: &str) -> Result<(), String> {
    let list = format!("id:{list}");
    app.wait_for(&list)?;
    for _ in 0..30 {
        if app
            .screen()
            .layout(row)?
            .is_some_and(|layout| !layout.clipped)
        {
            return Ok(());
        }
        if app.scroll(&list, Points(360.0)).is_err() {
            break;
        }
    }
    app.wait_until(row, GONE, |screen| {
        screen
            .layout(row)
            .is_ok_and(|layout| layout.is_some_and(|layout| !layout.clipped))
    })
}

fn seed(dir: &Path) -> rusqlite::Connection {
    let db = prepared_db(dir);
    let hkd = Account::parse("资产/HKD:HK wallet").unwrap();
    repository::save(
        &db,
        &journal::opening(
            journal::Entry {
                id: "hkd-opening".into(),
                at: today().plus_days(-25).0.at(9, 0, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: journal::Source::Manual,
            },
            &hkd,
            10_000,
        )
        .unwrap(),
    )
    .unwrap();
    // More than one page of excluded HKD accounts. Expanding these must
    // leave the independent saved-rate list and chart available.
    for i in 1..=9 {
        let other = Account::parse(&format!("资产/HKD:HK wallet {i:02}")).unwrap();
        repository::save(
            &db,
            &journal::opening(
                journal::Entry {
                    id: format!("hkd-extra-{i}"),
                    at: today().plus_days(-25).0.at(9, 0, 0, 0),
                    payee: String::new(),
                    note: String::new(),
                    source: journal::Source::Manual,
                },
                &other,
                10_000,
            )
            .unwrap(),
        )
        .unwrap();
    }
    for i in 0..12 {
        currency::save_rate(
            &db,
            &FxRate {
                currency: Currency::USD,
                day: today().plus_days(-2 * i).0,
                rate: 7_100_000 + i64::from(i) * 1000,
                source: "manual".into(),
            },
        )
        .unwrap();
    }
    let observed = jiff::Timestamp::now();
    let older = observed.checked_sub(jiff::Span::new().minutes(30)).unwrap();
    for (id, name, symbol) in [
        ("fund-a", "Alpha Fund", "510300"),
        ("fund-b", "Beta Fund", "510500"),
    ] {
        let security = Security::new(id, name).unwrap();
        store::add_trade(
            &db,
            Some(&security),
            &Trade {
                id: format!("opening-{id}"),
                security: id.into(),
                at: today().plus_days(-25).0.at(10, 0, 0, 0),
                kind: Kind::Opening,
                quantity: 10 * holdings::SCALE,
                price: 10 * holdings::SCALE,
                amount: 0,
                fee: 0,
                cash: None,
            },
            today().0,
        )
        .unwrap();
        let binding = SecurityBinding {
            security: id.into(),
            market: "cn_a".into(),
            symbol: symbol.into(),
            currency: "CNY".into(),
        };
        catalog::bind(&db, &binding).unwrap();
        for i in 2..=12 {
            let row = DailyBar {
                market: "cn_a".into(),
                symbol: format!("{symbol}.SH"),
                currency: "CNY".into(),
                provider: "tencent:raw".into(),
                day: today().plus_days(-i).0,
                open: 10 * holdings::SCALE,
                high: 12 * holdings::SCALE,
                low: 9 * holdings::SCALE,
                close: 11 * holdings::SCALE,
                volume: Some(123),
                fetched_at: older,
            };
            history::save_bars(&db, &binding, std::slice::from_ref(&row), observed).unwrap();
            if id == "fund-a" && i == 2 {
                // A dense single group crosses the six-row native batch.
                for j in 1..=6 {
                    let revision = DailyBar {
                        volume: Some(200 + j),
                        fetched_at: older.checked_add(jiff::Span::new().minutes(j)).unwrap(),
                        ..row.clone()
                    };
                    history::save_bars(&db, &binding, &[revision], observed).unwrap();
                }
                let revised = DailyBar {
                    close: 12 * holdings::SCALE,
                    volume: Some(124),
                    fetched_at: observed,
                    ..row
                };
                history::save_bars(&db, &binding, &[revised], observed).unwrap();
            }
        }
        store::set_quote(
            &db,
            &Quote {
                security: id.into(),
                day: today().0,
                price: 13 * holdings::SCALE,
            },
            today().0,
        )
        .unwrap();
    }
    db
}

#[test]
fn standalone_valuation_provider_scrolls_exact_records_and_native_rate_task() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app)?;
    provider(&mut app)?;
    assert!(db.query_row("SELECT granted FROM ext_grants WHERE ext='valuation-maintenance' AND permission='read-valuation-records'",[],|r|r.get::<_,bool>(0)).unwrap());
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Read valuation records/")?;
    back_to_assets(&mut app)?;
    action(&mut app, "tool-prices-and-rates")?;
    app.wait_for("id:provider-unavailable")?;
    app.press_ready("label:Back")?;
    manager(&mut app)?;
    provider(&mut app)?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Read valuation records/")?;
    back_to_assets(&mut app)?;
    action(&mut app, "tool-prices-and-rates")?;
    app.wait_for("text:Prices & rates")?;
    app.wait_for("text:USD → CNY")?;
    app.wait_for("id:extension-sparkline")?;
    assert!(!app.shows("id:rates"));
    action(&mut app, "rate-history")?;
    app.wait_for("id:rates")?;
    scroll_to(&mut app, "rates", "id:extension-action-edit-rate-11")?;
    app.wait_for("id:extension-action-edit-rate-0")?;
    assert!(!app.screen().matches("id:extension-action-rates-next")?);
    assert!(!app.screen().matches("id:extension-action-rates-prev")?);
    action(&mut app, "pair-hkd")?;
    app.wait_until("selected HKD", GONE, |s| {
        s.accessibility(Some("id:extension-action-pair-hkd"))
            .ok()
            .flatten()
            .is_some_and(|a| a.selected)
    })?;
    app.wait_for("text:HK wallet")
        .map_err(|problem| format!("HKD exclusion: {problem}; {:?}", app.screen().texts()))?;
    app.wait_for("text:Items: 10")?;
    action(&mut app, "affected-more")?;
    app.wait_for("text:HK wallet 09")?;
    app.wait_for("text:HK wallet")?;
    app.wait_for("text:No saved rates in this period.")?;
    action(&mut app, "edit-today-rate")?;
    app.wait_for("label:Exchange rate")?;
    app.press_ready("task-sheet >> label:Cancel")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:HK wallet")
        .map_err(|problem| format!("cancelled HKD edit: {problem}"))?;
    assert!(currency::rate_in(&currency::rates(&db).unwrap(), Currency::HKD, today().0).is_none());
    action(&mut app, "edit-today-rate")?;
    app.wait_for("label:Exchange rate")?;
    app.type_ready("label:Exchange rate", "0.9")?;
    app.press_ready("Save rate")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Prices & rates")?;
    assert_eq!(
        currency::rate_in(&currency::rates(&db).unwrap(), Currency::HKD, today().0)
            .unwrap()
            .rate,
        900_000
    );
    assert!(!app.shows("text:No affected items."));
    app.wait_for_gone("text:HK wallet", GONE)?;
    app.press_ready("label:View: Securities")?;
    app.wait_for("text:Alpha Fund")?;
    app.wait_for("text:Beta Fund")?;
    assert!(!app.shows("id:close-groups"));
    action(&mut app, "security-0")?;
    app.wait_for("id:price-explorer")?;
    app.wait_for("text:¥13")?;
    assert!(!app.shows("text:Beta Fund"));
    action(&mut app, "price-period-half-year")?;
    app.wait_for("id:extension-action-price-period-half-year")?;
    action(&mut app, "price-prev")?;
    app.wait_for("text:¥12")?;
    action(&mut app, "edit-price")?;
    app.wait_for("task-sheet >> label:Price")?;
    app.press_ready("task-sheet >> label:Cancel")?;
    app.wait_for_gone("task-sheet", GONE)?;
    action(&mut app, "price-mode-candles")?;
    app.wait_for("text:/.*Unadjusted close.*/")?;
    app.wait_for("text:124")?;
    action(&mut app, "price-interval-week")?;
    app.wait_for("text:/.*Based on .* sessions.*/")?;
    assert!(!app.shows("id:extension-action-price-versions"));
    action(&mut app, "price-interval-month")?;
    // Only the newest daily revision contributes to the monthly volume.
    let sessions = i32::from(today().plus_days(-2).0.day()).min(11);
    app.wait_for(&format!("text:{}", 123 * sessions + 1))?;
    action(&mut app, "price-interval-day")?;
    app.wait_for("text:124")?;
    action(&mut app, "price-versions")?;
    app.wait_for("text:Versions: 8")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:price-explorer")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Beta Fund")?;
    action(&mut app, "open-records")?;
    let newest = format!("label:/^510300[.]SH · {} /", today().plus_days(-2));
    app.wait_for(&newest)?;
    action(&mut app, "close-group-0")?;
    app.wait_for("text:Closing price versions")?;
    app.wait_for("text:124")?;
    app.wait_for("text:Versions: 8")?;
    scroll_to(&mut app, "close-versions", "id:close-version-7")?;
    app.wait_for("text:123")?;
    app.wait_for("text:124")?;
    app.press_ready("label:Back")?;
    scroll_to(
        &mut app,
        "close-groups",
        "id:extension-action-close-group-8",
    )?;
    app.wait_for("id:extension-action-close-group-0")?;
    let later = format!("510300.SH · {}", today().plus_days(-6));
    action(&mut app, "close-group-8")?;
    app.wait_for(&later)?;
    app.wait_for("text:Closing price versions")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:extension-action-close-group-8")?;
    app.wait_for("id:extension-action-close-group-0")?;
    app.wait_until("restored close group position", GONE, |screen| {
        screen
            .layout("id:extension-action-close-group-8")
            .is_ok_and(|layout| layout.is_some_and(|row| !row.clipped))
    })?;
    assert!(
        !app.screen()
            .matches("id:extension-action-close-groups-prev")?
    );
    app.press_ready("label:Valuation records: Valuation changes")?;
    app.wait_for("text:HKD → CNY")?;
    scroll_to(&mut app, "changes", "id:valuation-change-8")?;
    app.wait_for("id:valuation-change-0")?;
    assert!(!app.screen().matches("id:extension-action-changes-prev")?);
    app.press_ready("label:Back")?;
    app.wait_for("text:Beta Fund")?;
    app.press_ready("label:Back")?;
    app.wait_for("Alpha Fund")?;
    app.press_ready("Alpha Fund")?;
    app.wait_for("id:native-assets-holding")?;
    action(&mut app, "holding-price-history")?;
    app.wait_for("id:price-explorer")?;
    assert!(!app.shows("id:extension-control-section"));
    action(&mut app, "price-binding")?;
    app.wait_for("Find a security")?;
    app.press_ready("Cancel")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Alpha Fund")?;
    // Returning through the holding reuses the selected daily chart.
    app.wait_for("text:/.*Unadjusted close.*/")?;
    assert!(!app.shows("Beta Fund"));
    assert!(!app.shows("label:View: Rates"));
    action(&mut app, "open-records")?;
    app.press_ready("label:Valuation records: Close versions")?;
    app.wait_for(&newest)?;
    assert!(!app.shows("text:/.*510500[.]SH.*/"));
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    manager(&mut app)?;
    provider(&mut app)?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Read valuation records/")?;
    back_to_assets(&mut app)?;
    action(&mut app, "tool-prices-and-rates")?;
    app.wait_for("id:provider-unavailable")?;
    Ok(())
}
