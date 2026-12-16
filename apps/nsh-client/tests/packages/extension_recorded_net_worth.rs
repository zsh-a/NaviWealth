//! Independent bundled recorded-net-worth route: immutable captured values and unavailable recovery.
use crate::common;
use common::*;
use navi_finance::{
    account::Account,
    currency::{self, Currency, FxRate},
    holdings::{self, Kind, Quote, Security, Trade, store},
    journal, repository, valuation,
};

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()
}

fn provider(app: &mut Headless) -> Result<(), String> {
    app.open_installed_extension("text:资产概览")
}

fn back_to_assets(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Assets")
}

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    app.press_ready(&selector)
}

fn at(day: Day) -> jiff::Timestamp {
    day.0
        .at(12, 0, 0, 0)
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .unwrap()
        .timestamp()
}

fn seed(dir: &Path) -> rusqlite::Connection {
    let mut db = prepared_db(dir);
    let day = today().plus_days(-20);
    for i in 0..9 {
        let account = Account::parse(&format!("资产:Cash {i:02} original")).unwrap();
        repository::save(
            &db,
            &journal::opening(
                journal::Entry {
                    id: format!("cash-{i}"),
                    at: day.0.at(9, 0, 0, 0),
                    payee: String::new(),
                    note: String::new(),
                    source: journal::Source::Manual,
                },
                &account,
                10_000,
            )
            .unwrap(),
        )
        .unwrap();
        let security =
            Security::new(&format!("fund-{i:02}"), &format!("Fund {i:02} original")).unwrap();
        store::add_trade(
            &db,
            Some(&security),
            &Trade {
                id: format!("opening-{i}"),
                security: security.id.clone(),
                at: day.0.at(10, 0, 0, 0),
                kind: Kind::Opening,
                quantity: holdings::SCALE,
                price: holdings::SCALE,
                amount: 0,
                fee: 0,
                cash: None,
            },
            day.0,
        )
        .unwrap();
        if i == 8 {
            store::set_quote(
                &db,
                &Quote {
                    security: security.id,
                    day: day.0,
                    price: 2_345_678,
                },
                day.0,
            )
            .unwrap();
        }
    }
    let usd = Account::parse("资产/USD:Dollar account").unwrap();
    repository::save(
        &db,
        &journal::opening(
            journal::Entry {
                id: "usd".into(),
                at: day.0.at(10, 0, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: journal::Source::Manual,
            },
            &usd,
            10_000,
        )
        .unwrap(),
    )
    .unwrap();
    let first = valuation::record_current(&db, day.0, at(day)).unwrap();
    assert_eq!(first.body.missing, [Currency::USD]);
    assert_eq!(first.body.net, 91_035);
    currency::save_rate(
        &db,
        &FxRate {
            currency: Currency::USD,
            day: day.plus_days(1).0,
            rate: 7_123_456,
            source: "manual".into(),
        },
    )
    .unwrap();
    for i in 1..=11 {
        let day = today().plus_days(i - 12);
        valuation::record_current(&db, day.0, at(day)).unwrap();
    }
    // A second capture on the same day remains independently inspectable.
    let yesterday = today().plus_days(-1);
    valuation::record_current(&db, yesterday.0, at(yesterday)).unwrap();
    let old = Account::parse("资产:Cash 08 original").unwrap();
    let new = Account::parse("资产:Live renamed cash").unwrap();
    let tx = db.transaction().unwrap();
    repository::rename_account(&tx, &old, &new).unwrap();
    tx.commit().unwrap();
    store::rename_security(&db, "fund-08", "Live renamed fund").unwrap();
    db
}

#[test]
fn recorded_net_worth_keeps_immutable_details_and_independent_recovery() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    assert!(db.query_row("SELECT granted FROM ext_grants WHERE ext='asset-overview' AND permission='read-valuation-snapshots'", [], |r| r.get::<_, bool>(0)).unwrap());
    app.press_ready("label:Assets")?;
    action(&mut app, "hero-full-history")?;
    app.wait_for("text:Net worth history")?;
    app.press_ready("label:History basis: Saved snapshots")?;
    app.wait_for("id:extension-sparkline")?;
    app.wait_for("label:CNY 1,622.70")?;
    app.wait_for("text:/.*Missing rates.*USD.*/")?;
    app.press_ready("label:Period: Last 7 days")?;
    app.wait_for(&format!("label:{} — {}", today().plus_days(-6), today()))?;
    app.wait_for_gone("text:/.*Missing rates.*USD.*/", GONE)?;
    app.press_ready("label:Period: All")?;
    app.wait_for("text:/.*Missing rates.*USD.*/")?;
    let original = format!("label:/^Saved {}T12:00/", today().plus_days(-1));
    app.wait_for(&original)?;
    app.press_ready(&format!("{original} >> nth=0"))?;
    app.wait_for("text:Snapshot details")?;
    action(&mut app, "balances-more")?;
    app.wait_for("text:Cash 08 original")?;
    assert!(!app.shows("text:Live renamed cash"));
    action(&mut app, "holdings-more")?;
    common::tab::scroll_until(
        &mut app,
        "id:holdings",
        "text:Fund 08 original",
        nsh_core::geometry::Points(400.0),
        8,
    )?;
    assert!(!app.shows("text:Live renamed fund"));
    app.wait_for("text:/.*2[.]345678.*/")?;
    app.wait_for("text:/.*7[.]123456.*/")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:snapshots")?;
    for _ in 0..8 {
        if app.screen().matches("id:extension-action-snapshot-8")? {
            break;
        }
        if let Err(error) = app.scroll("id:snapshots", nsh_core::geometry::Points(380.0)) {
            if !error.contains("cannot scroll by") {
                return Err(error);
            }
            break;
        }
    }
    app.wait_for("id:extension-action-snapshot-8")?;
    // The older rows remain in the same accumulated list; scroll until the
    // partial capture is in its native rendering window.
    common::tab::scroll_until(
        &mut app,
        "id:snapshots",
        "label:/.*Known amount CNY 910[.]35.*/",
        nsh_core::geometry::Points(380.0),
        8,
    )?;
    let partial = format!("label:/^Saved {}T12:00/", today().plus_days(-20));
    app.press_ready(&partial)?;
    app.wait_for("text:Snapshot details")?;
    app.wait_for("text:Known amount")?;
    app.wait_for("label:CNY 910.35")?;
    app.wait_for("text:/.*Missing rates.*USD.*/")?;
    app.press_ready("label:Back")?;
    app.wait_for(&partial)?;
    assert!(!app.shows("id:extension-action-native-detail"));
    app.press_ready("label:Back")?;
    manager(&mut app)?;
    provider(&mut app)?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Individual permissions")?;
    app.press_ready("text:/^Read recorded net worth/")?;
    back_to_assets(&mut app)?;
    action(&mut app, "hero-full-history")?;
    app.press_ready("label:History basis: Saved snapshots")?;
    app.wait_for("text:Needs permission to read net worth snapshots")?;
    assert!(!app.shows("id:extension-sparkline"));
    app.press_ready("label:Back")?;
    manager(&mut app)?;
    provider(&mut app)?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Individual permissions")?;
    app.press_ready("text:/^Read recorded net worth/")?;
    back_to_assets(&mut app)?;
    action(&mut app, "hero-full-history")?;
    app.press_ready("label:History basis: Saved snapshots")?;
    app.wait_for("id:extension-sparkline")?;
    Ok(())
}
