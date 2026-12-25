//! Currency boundaries through the actual editors, valuation and restart.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, AccountKind, defaults},
    currency::{self, Currency},
    journal::{self, Entry, Source},
    repository,
};
fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    app.press_ready(&selector)
}
fn selected_pair(app: &mut Headless, currency: &str) -> Result<(), String> {
    let tile = format!("id:extension-action-pair-{currency}");
    app.wait_until(&tile, GONE, |screen| {
        screen
            .accessibility(Some(&tile))
            .ok()
            .flatten()
            .is_some_and(|node| node.selected)
    })
}
fn stub() -> Arc<StubNetwork> {
    Arc::new(StubNetwork::new(Vec::<(String, StubResponse)>::new()))
}
fn seed(dir: &Path, expense: bool) {
    let (app, _) = start_in(Some(dir), Vec::new(), Some(stub()));
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir)).unwrap();
    let usd = Account::new_in(AccountKind::Assets, "Dollar bank", Currency::USD).unwrap();
    let cny = Account::new(AccountKind::Assets, "Yuan bank").unwrap();
    repository::create_account(&db, &usd).unwrap();
    repository::create_account(&db, &cny).unwrap();
    let entry = |id: &str, payee: &str| Entry {
        id: id.into(),
        at: today().0.at(12, 0, 0, 0),
        payee: payee.into(),
        note: "".into(),
        source: Source::Manual,
    };
    repository::save(
        &db,
        &journal::opening(entry("opening", "Opening balance"), &usd, 100_000).unwrap(),
    )
    .unwrap();
    if expense {
        repository::save(
            &db,
            &journal::spend(
                entry("lunch", "Dollar lunch"),
                &usd,
                &defaults::expense("餐饮").in_currency(Currency::USD),
                3150,
            )
            .unwrap(),
        )
        .unwrap();
    }
}
#[test]
fn editing_foreign_expense_keeps_currency_and_category_after_restart() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), true);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(stub()));
    app.press_ready("label:Records")?;
    app.wait_for("text:Dollar lunch")?;
    app.press_ready("text:Dollar lunch")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("label:Amount")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "42.25")?;
    app.press_ready("Save transaction")?;
    app.wait_for_gone("Save transaction", GONE)?;
    app.wait_for("text:−US$42.25")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let entries = repository::transactions(&db).unwrap();
    let t = entries.iter().find(|t| t.id == "lunch").unwrap();
    assert!(
        t.postings
            .iter()
            .all(|p| p.account.currency() == Currency::USD)
    );
    assert_eq!(
        t.amount_in(&defaults::expense("餐饮").in_currency(Currency::USD)),
        4225
    );
    drop(app);
    let (mut again, _) = start_in(Some(dir.path()), Vec::new(), Some(stub()));
    again.press_ready("label:Records")?;
    again.wait_for("text:−US$42.25")?;
    Ok(())
}
#[test]
fn cross_currency_transfer_records_both_explicit_amounts() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), false);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let usd = Account::parse("资产/USD:Dollar bank").unwrap();
    let cny = Account::parse("资产:Yuan bank").unwrap();
    repository::save(
        &db,
        &journal::exchange(
            Entry {
                id: "exchange".into(),
                at: today().0.at(12, 0, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: Source::Manual,
            },
            &usd,
            &cny,
            10000,
            65000,
        )
        .unwrap(),
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(stub()));
    app.press_ready("label:Records")?;
    app.wait_for("text:Transfer")?;
    app.press_ready("text:Transfer")?;
    app.wait_for("task-sheet >> text:From account · Dollar bank · USD")?;
    app.wait_for("task-sheet >> text:To account · Yuan bank")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("label:Amount")?;
    app.press_ready("label:Swap accounts")?;
    assert_eq!(app.screen().input_text("label:Amount")?, Some("650.00"));
    app.press_ready("label:Swap accounts")?;
    app.press_ready("To account")?;
    assert!(!app.shows("label:Dollar bank, Asset account · USD"));
    app.press_ready("Swap accounts")?;
    assert_eq!(app.screen().input_text("label:Amount")?, Some("650.00"));
    assert_eq!(
        app.screen().input_text("label:Amount received")?,
        Some("100.00")
    );
    app.press_ready("From account")?;
    app.press_ready("Swap accounts")?;
    // Two swaps restore both legs. Saving requires an actual correction.
    assert!(!app.screen().enabled("text:Save transaction")?);
    app.clear_ready("label:Amount received")?;
    app.type_ready("label:Amount received", "700.00")?;
    app.press_ready("Save transaction")?;
    app.wait_for_gone("Save transaction", GONE)?;
    // Transfers now lay out each currency on its own baseline. Both exact
    // amounts must remain on the same accessible record row.
    app.wait_for("label:Transfer · USD −100.00 · CNY 700.00 · 12:00 · Dollar bank → Yuan bank")?;
    app.wait_for("id:extension-action-record-0 >> text:Dollar bank → Yuan bank")?;
    app.wait_for("id:extension-action-record-0 >> text:−US$100.00")?;
    app.wait_for("id:extension-action-record-0 >> text:¥700.00")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let entries = repository::transactions(&db).unwrap();
    let t = entries.iter().find(|t| t.id != "opening").unwrap();
    assert!(t.validate().is_ok());
    assert_eq!(t.postings.len(), 4);
    assert_eq!(
        t.amount_in(&Account::parse("资产/USD:Dollar bank").unwrap()),
        -10_000
    );
    assert_eq!(
        t.amount_in(&Account::parse("资产:Yuan bank").unwrap()),
        70_000
    );
    assert!(t.postings.iter().all(|p| !matches!(
        p.account.kind(),
        AccountKind::Expenses | AccountKind::Income
    )));
    Ok(())
}
#[test]
fn missing_fx_and_stored_provider_rates_are_visible_without_update_controls() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), false);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(stub()));
    app.press_ready("label:Assets")?;
    app.wait_for("id:asset-net-worth >> text:No convertible asset or liability amounts yet.")?;
    app.wait_for("text:Missing USD rates. Excluded from totals.")?;
    app.wait_for("text:US$1,000.00")?;
    assert!(!app.shows("text:Convertible liabilities"));
    assert!(!app.shows("id:native-assets-allocation"));
    app.wait_for("id:extension-action-hero-full-history")?;
    action(&mut app, "missing-rate-usd")?;
    selected_pair(&mut app, "usd")?;
    app.wait_for("text:Dollar bank")?;
    assert!(!app.shows("Save rate") && !app.shows("Refresh prices and rates"));
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    currency::save_rate(
        &db,
        &currency::FxRate {
            currency: Currency::USD,
            day: today().0,
            rate: 7_000_000,
            source: "frankfurter:ecb".into(),
        },
    )
    .unwrap();
    let (mut again, _) = start_in(Some(dir.path()), Vec::new(), Some(stub()));
    again.press_ready("label:Assets")?;
    again.wait_for("label:CNY 7,000.00")?;
    again.wait_for("text:Net worth")?;
    assert!(!again.shows("text:Convertible assets"));
    assert!(!again.shows("id:extension-action-missing-rate-usd"));
    action(&mut again, "asset-tools")?;
    action(&mut again, "tool-exchange-rates")?;
    again.wait_for("text:/ECB reference rate$/")?;
    action(&mut again, "rate-changes")?;
    let change = "id:valuation-change-0";
    again.wait_for(&format!("{change} >> text:/^USD/"))?;
    again.wait_for(&format!("{change} >> text:/^ECB reference rate/"))?;
    again.wait_for(&format!("{change} >> text:7"))?;
    Ok(())
}

#[test]
fn missing_rate_routes_to_its_pair_and_names_only_excluded_balances_and_open_positions()
-> Result<(), String> {
    use navi_finance::holdings::{self, Kind, Security, Trade, store};
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), false);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let long_names = [
        "Hong Kong family travel reserve wallet",
        "Hong Kong long-term savings account",
    ];
    for (i, name) in long_names.iter().enumerate() {
        let account = Account::new_in(AccountKind::Assets, name, Currency::HKD).unwrap();
        repository::create_account(&db, &account).unwrap();
        let entry = Entry {
            id: format!("hkd-wallet-{i}"),
            at: today().0.at(8, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(&db, &journal::opening(entry, &account, 1000).unwrap()).unwrap();
    }
    let card = Account::new_in(AccountKind::Liabilities, "Hong Kong card", Currency::HKD).unwrap();
    let empty = Account::new_in(AccountKind::Assets, "Unused HKD wallet", Currency::HKD).unwrap();
    for a in [&card, &empty] {
        repository::create_account(&db, a).unwrap();
    }
    repository::save(
        &db,
        &journal::opening(
            Entry {
                id: "card-opening".into(),
                at: today().0.at(8, 0, 0, 0),
                payee: "".into(),
                note: "".into(),
                source: Source::Manual,
            },
            &card,
            -10_000,
        )
        .unwrap(),
    )
    .unwrap();
    let security = Security::new_in("hk", "Hong Kong fund", Currency::HKD).unwrap();
    let trade = Trade {
        id: "hk-opening".into(),
        security: security.id.clone(),
        at: today().0.at(9, 0, 0, 0),
        kind: Kind::Opening,
        quantity: holdings::SCALE,
        price: 10 * holdings::SCALE,
        amount: 0,
        fee: 0,
        cash: None,
    };
    store::add_trade(&db, Some(&security), &trade, today().0).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(stub()));
    app.press_ready("label:Assets")?;
    app.wait_for("id:extension-action-missing-rate-usd")?;
    action(&mut app, "missing-rate-hkd")?;
    selected_pair(&mut app, "hkd")?;
    for name in long_names
        .into_iter()
        .chain(["Hong Kong card", "Hong Kong fund"])
    {
        app.wait_for(&format!("text:{name}"))?;
    }
    assert!(!app.shows("text:Unused HKD wallet"));
    assert!(!app.shows("text:Dollar bank"));
    // Nothing was ever saved, so there is no history to open.
    assert!(!app.shows("id:extension-action-rate-changes"));
    app.press_ready("label:Back")?;
    action(&mut app, "missing-rate-usd")?;
    selected_pair(&mut app, "usd")?;
    app.wait_for("text:Dollar bank")?;
    assert!(!app.shows("text:Hong Kong card"));
    Ok(())
}

#[test]
fn short_history_names_the_first_convertible_day_in_its_change() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), false);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let usd = Account::parse("资产/USD:Dollar bank").unwrap();
    let start = today().plus_days(-5).0;
    let first_complete = today().plus_days(-3).0;
    // Today's USD opening is already in the fixture; before the first rate
    // this older opening made the headline partial.
    repository::save(
        &db,
        &journal::opening(
            Entry {
                id: "prior-usd".into(),
                at: start.at(8, 0, 0, 0),
                payee: "".into(),
                note: "".into(),
                source: Source::Manual,
            },
            &usd,
            500,
        )
        .unwrap(),
    )
    .unwrap();
    currency::save_rate(
        &db,
        &currency::FxRate {
            currency: Currency::USD,
            day: first_complete,
            rate: 7_000_000,
            source: "manual".into(),
        },
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(stub()));
    app.press_ready("label:Assets")?;
    app.wait_for(&format!("label:vs {first_complete}: CNY +7,000.00"))?;
    let comparison = format!(
        "text:vs {}: +¥7,000.00",
        comparison_date(first_complete, today().0)
    );
    tab::press(
        &mut app,
        "pane-assets",
        "id:extension-action-hero-full-history",
    )?;
    app.wait_for(&comparison)?;
    app.wait_for("text:Opening entries")?;
    app.wait_for("text:+¥7,000.00")?;
    assert!(!app.shows("text:/^缺少 USD 汇率/"));
    app.wait_for("label:Period: Last 30 days")?;
    app.press_ready("label:Period: Last 30 days")?;
    app.wait_for("id:extension-action-history-gap-0 >> text:Missing USD rate")?;
    app.wait_for(&format!(
        "id:extension-action-history-gap-0 >> text:{}",
        history_interval(start, first_complete.yesterday().unwrap())
    ))?;
    Ok(())
}
