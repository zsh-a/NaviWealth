//! The standalone semantic valuation provider works independently of the Assets tab.
#![cfg(feature = "extensions")]
mod common;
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
    app.press("label:Today")?;
    app.press("label:Settings")?;
    app.scroll("text:Connections", Points(500.0))?;
    app.press("text:Extensions")
}

fn provider(app: &mut Headless) -> Result<(), String> {
    app.wait_for("id:extension-valuation-maintenance")?;
    app.press("text:估值维护")
}

fn back_to_assets(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Assets")
}

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    app.wait_until(&selector, GONE, |screen| {
        screen.enabled(&selector).unwrap_or(false)
    })?;
    app.press(&selector)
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
fn standalone_valuation_provider_has_exact_pages_and_native_rate_task() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app)?;
    app.on_pick(|_| {
        vec![PickedFile::new(
            "valuation-maintenance.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::VALUATION_MAINTENANCE.to_vec()),
        )]
    });
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    provider(&mut app)?;
    assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='valuation-maintenance' AND permission='read-valuation-records'",[],|r|r.get::<_,bool>(0)).unwrap());
    app.press("Use for prices and rates")?;
    app.wait_for("Restore native prices and rates")?;
    assert!(storage.entries()["extension.entry-providers.v2"].contains("valuation-maintenance"));
    back_to_assets(&mut app)?;
    app.press("label:/^Valuation source/")?;
    app.wait_for("text:Prices & rates")?;
    app.press("label:Back")?;
    manager(&mut app)?;
    provider(&mut app)?;
    app.press("text:/^Read valuation records/")?;
    back_to_assets(&mut app)?;
    assert!(!app.shows("Use default page"), "Assets remains native");
    app.press("label:/^Valuation source/")?;
    app.wait_for("text:价格与汇率")?;
    app.wait_for("text:USD → CNY")?;
    app.wait_for("id:extension-sparkline")?;
    action(&mut app, "rates-next")?;
    app.wait_for("id:extension-action-rates-prev")?;
    action(&mut app, "pair-hkd")?;
    app.wait_for("text:1 HKD 兑人民币")?;
    app.wait_for("text:HK wallet")
        .map_err(|problem| format!("HKD exclusion: {problem}; {:?}", app.screen().texts()))?;
    action(&mut app, "edit-today-rate")?;
    app.wait_for("label:Exchange rate")?;
    app.press("Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:HK wallet")
        .map_err(|problem| format!("cancelled HKD edit: {problem}"))?;
    assert!(currency::rate_in(&currency::rates(&db).unwrap(), Currency::HKD, today().0).is_none());
    action(&mut app, "edit-today-rate")?;
    app.wait_for("label:Exchange rate")?;
    app.type_text("label:Exchange rate", "0.9")?;
    app.press("Save rate")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:价格与汇率")?;
    assert_eq!(
        currency::rate_in(&currency::rates(&db).unwrap(), Currency::HKD, today().0)
            .unwrap()
            .rate,
        900_000
    );
    app.wait_for("text:无受影响项目。")?;
    app.wait_for_gone("text:HK wallet", GONE)?;
    app.press("label:维护内容: 收盘价版本")?;
    let newest = format!("510300.SH · {}", today().plus_days(-2));
    app.wait_for(&newest)?;
    action(&mut app, "close-group-0")?;
    app.wait_for("id:extension-action-close-back")?;
    app.wait_for("text:124")?;
    action(&mut app, "close-back")?;
    action(&mut app, "close-groups-next")?;
    app.wait_for("id:extension-action-close-groups-prev")?;
    app.press("label:维护内容: 估值变动")?;
    app.wait_for("text:/.*HKD.*CNY.*/")?;
    action(&mut app, "changes-next")?;
    app.wait_for("id:extension-action-changes-prev")?;
    app.press("label:Back")?;
    app.press("label:/^Alpha Fund, /")?;
    app.wait_for("label:Record trade")?;
    app.press("Price history")?;
    app.wait_for("text:价格与汇率")?;
    app.wait_for("text:Alpha Fund")?;
    assert!(!app.shows("Beta Fund"));
    assert!(!app.shows("label:维护内容: 汇率"));
    app.press("label:维护内容: 收盘价版本")?;
    app.wait_for(&newest)?;
    assert!(!app.shows("text:/.*510500[.]SH.*/"));
    app.press("label:Back")?;
    app.press("label:Back")?;
    manager(&mut app)?;
    provider(&mut app)?;
    app.press("text:/^Read valuation records/")?;
    back_to_assets(&mut app)?;
    app.scroll("text:Holdings", Points(550.0))?;
    app.press("label:/^Valuation source/")?;
    app.wait_for("text:Prices & rates")?;
    Ok(())
}
