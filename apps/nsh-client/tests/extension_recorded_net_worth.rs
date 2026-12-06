//! Independent recorded-net-worth route: immutable captured values and native recovery.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use navi_finance::{
    account::Account,
    currency::{self, Currency, FxRate},
    holdings::{self, Kind, Quote, Security, Trade, store},
    journal, repository, valuation,
};
use nsh_core::geometry::Points;

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press("label:Today")?;
    app.press("label:Settings")?;
    app.scroll("text:Connections", Points(500.0))?;
    app.press("text:Extensions")
}

fn provider(app: &mut Headless) -> Result<(), String> {
    app.wait_for("id:extension-recorded-net-worth")?;
    app.press("text:净值快照")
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

fn native_entry(app: &mut Headless) -> Result<(), String> {
    app.press("label:/^Asset changes/")?;
    app.press("Net worth snapshots")
}

#[test]
fn recorded_net_worth_keeps_immutable_details_and_independent_native_recovery() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app)?;
    app.on_pick(|_| {
        vec![PickedFile::new(
            "recorded-net-worth.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::RECORDED_NET_WORTH.to_vec()),
        )]
    });
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    provider(&mut app)?;
    assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='recorded-net-worth' AND permission='read-valuation-snapshots'", [], |r| r.get::<_, bool>(0)).unwrap());
    app.press("Use for net worth snapshots")?;
    app.wait_for("Restore native net worth snapshots")?;
    assert!(storage.entries()["extension.entry-providers.v2"].contains("recorded-net-worth"));
    back_to_assets(&mut app)?;
    native_entry(&mut app)?;
    app.wait_for("text:Recorded net worth")?;
    app.press("label:Back")?;
    app.press("label:Back")?;
    manager(&mut app)?;
    provider(&mut app)?;
    app.press("text:/^Read recorded net worth/")?;
    back_to_assets(&mut app)?;
    native_entry(&mut app)?;
    app.wait_for("text:净值快照")?;
    app.wait_for("id:extension-sparkline")?;
    app.wait_for("text:CNY 1,622.70")?;
    app.wait_for("text:/.*缺少汇率.*USD.*/")?;
    app.press("label:期间: 近 7 天")?;
    app.wait_for(&format!("text:{} — {}", today().plus_days(-6), today()))?;
    app.wait_for_gone("text:/.*缺少汇率.*USD.*/", GONE)?;
    app.press("label:期间: 全部")?;
    app.wait_for("text:/.*缺少汇率.*USD.*/")?;
    let original = format!("留存于 {}", at(today().plus_days(-1)));
    app.wait_for(&original)?;
    app.press(&format!("text:{original} >> nth=0"))?;
    app.wait_for("text:快照明细")?;
    action(&mut app, "balances-next")?;
    app.wait_for("text:Cash 08 original")?;
    assert!(!app.shows("text:Live renamed cash"));
    action(&mut app, "holdings-next")?;
    app.wait_for("text:Fund 08 original")?;
    assert!(!app.shows("text:Live renamed fund"));
    app.wait_for("text:/.*2[.]345678.*/")?;
    app.wait_for("text:/.*7[.]123456.*/")?;
    action(&mut app, "snapshot-back")?;
    action(&mut app, "snapshots-next")?;
    app.wait_for("id:extension-action-snapshots-prev")?;
    app.wait_for("text:/.*已知金额 CNY 910[.]35.*/")?;
    let partial = format!("留存于 {}", at(today().plus_days(-20)));
    app.press(&partial)?;
    app.wait_for("text:快照明细")?;
    app.wait_for("text:已知金额 CNY 910.35")?;
    app.wait_for("text:/.*缺少汇率.*USD.*/")?;
    action(&mut app, "snapshot-back")?;
    app.wait_for("id:extension-action-snapshots-prev")?;
    action(&mut app, "native-detail")?;
    app.wait_for("text:Recorded net worth")?;
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    manager(&mut app)?;
    app.press("text:资产概览")?;
    app.press("Use as main page · Assets")?;
    app.press("text:Read current portfolio (account balances and holdings)")?;
    back_to_assets(&mut app)?;
    action(&mut app, "tool-asset-snapshots")?;
    app.wait_for("text:净值快照")?;
    app.press("label:Back")?;
    manager(&mut app)?;
    provider(&mut app)?;
    app.press("text:/^Read recorded net worth/")?;
    back_to_assets(&mut app)?;
    action(&mut app, "tool-asset-snapshots")?;
    app.wait_for("text:Recorded net worth")?;
    Ok(())
}
