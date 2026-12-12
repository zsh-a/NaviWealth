//! First-party feature packages: bundled defaults and owner-selected alternatives,
//! query the real ledger, and prepare the normal confirmation draft.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, defaults},
    currency::Currency,
    journal, repository,
};

fn manager(app: &mut Headless, id: &str, name: &str) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()?;
    app.wait_for(&format!("id:extension-{id}"))?;
    app.press_ready(&format!("text:{name}"))?;
    app.wait_for("text:Open extension page")
}

/// Asset rows can remain mounted beneath the floating dock. Scroll the
/// selected control into the actual reading viewport before pressing it.
fn press_asset_action(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_for(selector)?;
    let screen = app.screen();
    if let (Some(pane), Some(dock), Some(control)) = (
        screen.layout("id:pane-assets")?,
        screen.layout("label:Assets")?,
        screen.layout(selector)?,
    ) {
        let top = pane.bounds.origin.y.0;
        let bottom = dock.bounds.origin.y.0;
        let center = control.bounds.origin.y.0 + control.bounds.size.height.0 / 2.0;
        if control.clipped || center < top || center >= bottom {
            app.scroll(
                "id:pane-assets",
                nsh_core::geometry::Points(center - (top + bottom) / 2.0),
            )?;
        }
    }
    app.press_ready(selector)
}

#[test]
fn installed_feature_owns_review_only_when_selected_and_uses_native_budget_confirmation()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let package = navi_extensions::Package::from_source_json(include_bytes!(
        "../fixtures/extensions/review-provider-probe.json"
    ))
    .unwrap();
    db.execute(
        "INSERT INTO ext_packages VALUES(?1,?2)",
        rusqlite::params![package.manifest.id, package.encode().unwrap()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO ext_grants VALUES(?1,'propose-records',0)",
        [&package.manifest.id],
    )
    .unwrap();
    db.execute("INSERT INTO ext_state VALUES(?1,1)", [&package.manifest.id])
        .unwrap();
    let account = Account::parse("资产:Cash").unwrap();
    for (id, currency, minor) in [
        ("domestic", Currency::CNY, 12_345),
        ("foreign", Currency::USD, 9_876),
    ] {
        let entry = journal::Entry {
            id: id.into(),
            at: today().0.at(9, 0, 0, 0),
            payee: id.into(),
            note: String::new(),
            source: journal::Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(
                entry,
                &account.in_currency(currency),
                &defaults::other_expense().in_currency(currency),
                minor,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let (mut app, storage) = start_in(
        Some(dir.path()),
        vec![(
            "settings.v1".into(),
            json!({"monthly_budget_minor":200_000}).to_string(),
        )],
        None,
    );
    let budget = || {
        serde_json::from_str::<Value>(&storage.entries()["settings.v1"]).unwrap()["monthly_budget_minor"].clone()
    };
    app.press_ready("label:Review")?;
    assert!(!app.shows("Use default page"));
    manager(&mut app, "review-provider-probe", "Alternate Review probe")?;
    app.press_ready("Use as main page · Review")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Prepare record drafts/")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Review")?;
    app.wait_for("text:Alternate Review fixture")?;
    app.press_ready("Prepare budget fixture")?;
    app.wait_for("text:Monthly budget")?;
    app.wait_for("Confirm and save")?;
    assert_eq!(
        budget(),
        200_000,
        "opening a proposal never changes the budget"
    );
    app.press_ready("Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(budget(), 310_000);
    app.press_ready("Undo")?;
    app.wait_for("Save undone")?;
    assert_eq!(budget(), 200_000);
    app.press_ready("label:Back")?;
    app.wait_for("text:Alternate Review fixture")?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 2);
    manager(&mut app, "review-provider-probe", "Alternate Review probe")?;
    app.press_ready("Use built-in provider")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Review")?;
    app.wait_for_gone("text:Alternate Review fixture", GONE)?;
    app.wait_for("id:review-presented-period")?;

    // Disabling an optional provider restores the bundled extension.
    manager(&mut app, "review-provider-probe", "Alternate Review probe")?;
    app.press_ready("Use as main page · Review")?;
    app.press_ready("Disable")?;
    app.wait_for("Enable")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Review")?;
    app.wait_for("id:review-presented-period")?;
    assert!(!app.shows("text:Alternate Review fixture"));
    Ok(())
}

#[test]
fn asset_provider_discloses_missing_fx_and_opens_exact_native_objects() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    for (id, name, balance) in [
        ("asset", "资产:储蓄卡", 500_000),
        ("debt", "负债:信用卡", -100_000),
        ("foreign", "资产/USD:美元储蓄", 200_000),
    ] {
        let account = Account::parse(name).unwrap();
        let entry = journal::Entry {
            id: id.into(),
            at: today().0.at(9, 0, 0, 0),
            payee: name.into(),
            note: String::new(),
            source: journal::Source::Manual,
        };
        repository::save(&db, &journal::opening(entry, &account, balance).unwrap()).unwrap();
    }
    use navi_finance::holdings::{self, Kind, Security, Trade, store};
    let security = Security::new("fund-a", "基金 A").unwrap();
    store::add_trade(
        &db,
        Some(&security),
        &Trade {
            id: "holding-open".into(),
            security: security.id.clone(),
            at: today().0.at(10, 0, 0, 0),
            kind: Kind::Opening,
            quantity: 10 * holdings::SCALE,
            price: 20 * holdings::SCALE,
            amount: 0,
            fee: 0,
            cash: None,
        },
        today().0,
    )
    .unwrap();
    // Unobserved debts participate in their own count/page, not a fabricated
    // zero balance or the positive allocation denominator.
    for i in 1..=9 {
        let account = Account::parse(&format!("负债:Debt {i:02}")).unwrap();
        repository::create_account(&db, &account).unwrap();
    }
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app, "asset-overview", "资产概览")?;
    // Revoking the bundled provider's portfolio grant removes its data.
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read current portfolio (account balances and holdings)")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Assets")?;
    app.wait_for("text:/^Allow reading the asset overview/")?;
    assert!(!app.shows("label:CNY 4,200.00"));
    manager(&mut app, "asset-overview", "资产概览")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read current portfolio (account balances and holdings)")?;
    // Historical read is optional; the current ledger and maintenance still work.
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Read estimated portfolio history/")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Assets")?;
    app.wait_for("text:Convertible net worth")?;
    app.wait_for("label:CNY 4,200.00")?;
    assert!(!app.shows("id:extension-action-hero-week"));
    app.wait_for("text:/.*USD.*/")?;
    press_asset_action(&mut app, "id:extension-action-account-0")?;
    app.wait_for("id:native-assets-account")?;
    app.wait_for("id:extension-action-account-check-balance")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:CNY 4,200.00")?;
    app.wait_for("id:extension-action-holding-0 >> text:/^Valued at cost/")?;
    app.wait_for("id:extension-action-holding-0 >> label:CNY 200.00")?;
    press_asset_action(&mut app, "id:extension-action-holding-0")?;
    app.wait_for("id:native-assets-holding")?;
    app.wait_for("id:extension-action-holding-record")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:CNY 4,200.00")?;
    app.wait_for("label:CNY 1,000.00")?;
    press_asset_action(&mut app, "id:extension-action-debts-more")?;
    app.wait_for("Debt 09")?;
    app.wait_for("label:CNY 4,200.00")?;
    press_asset_action(&mut app, "id:extension-action-open-allocation")?;
    app.wait_for("text:Asset allocation")?;
    app.wait_for("label:CNY 5,200.00")?;
    app.wait_for("id:extension-sankey")?;
    app.press_ready("id:extension-action-allocation-slice-0")?;
    app.wait_for("储蓄卡")?;
    app.press_ready("id:extension-action-allocation-account-0")?;
    app.wait_for("id:extension-action-account-check-balance")?;
    app.press_ready("label:Back")?;
    app.wait_for("储蓄卡")?;
    app.press_ready("id:extension-action-allocation-currency")?;
    app.wait_until("id:extension-action-allocation-currency", GONE, |screen| {
        screen
            .accessibility(Some("id:extension-action-allocation-currency"))
            .ok()
            .flatten()
            .is_some_and(|node| node.selected)
    })?;
    app.wait_for("label:CNY 5,200.00")?;
    assert!(!app.shows("美元储蓄"));
    app.press_ready("label:Back")?;
    // The allocation link is near the top. Its return position can put
    // the last loaded liability outside the virtual list's mounted window.
    common::tab::scroll_until(
        &mut app,
        "id:pane-assets",
        "text:Debt 09",
        nsh_core::geometry::Points(450.0),
        5,
    )?;
    press_asset_action(&mut app, "id:extension-action-tool-create-account")?;
    app.wait_for("text:New account")?;
    app.press_ready("text:Add stock or holding via AI")?;
    app.wait_for("label:Message")?;
    assert_eq!(app.screen().input_text("label:Message")?, Some("Add "));
    app.press_ready("label:Back")?;
    app.wait_for("label:CNY 4,200.00")?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 4);
    Ok(())
}

#[test]
fn portfolio_provider_pages_complete_values_and_opens_history_recovery() -> Result<(), String> {
    use navi_finance::{
        currency::{self, FxRate},
        holdings::{self, Kind, Security, Trade, store},
    };
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let first = today().plus_days(-2).0;
    for i in 1..=34 {
        let account = Account::parse(&format!("资产:Paging account {i:02}")).unwrap();
        repository::save(
            &db,
            &journal::opening(
                journal::Entry {
                    id: format!("account-{i:02}"),
                    at: first.at(9, 0, 0, 0),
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
        if i == 34 {
            repository::set_account_archived(&db, &account, true).unwrap();
        }
        let security =
            Security::new(&format!("paging-{i:02}"), &format!("Paging holding {i:02}")).unwrap();
        store::add_trade(
            &db,
            Some(&security),
            &Trade {
                id: format!("trade-{i:02}"),
                security: security.id.clone(),
                at: first.at(10, 0, 0, 0),
                kind: Kind::Opening,
                quantity: holdings::SCALE,
                price: 10 * holdings::SCALE,
                amount: 0,
                fee: 0,
                cash: None,
            },
            today().0,
        )
        .unwrap();
    }
    let foreign = Account::parse("资产/USD:Paging dollar").unwrap();
    repository::save(
        &db,
        &journal::opening(
            journal::Entry {
                id: "dollar-opening".into(),
                at: first.at(11, 0, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: journal::Source::Manual,
            },
            &foreign,
            10_000,
        )
        .unwrap(),
    )
    .unwrap();
    currency::save_rate(
        &db,
        &FxRate {
            currency: Currency::USD,
            day: today().0,
            rate: 7 * currency::RATE_SCALE,
            source: "manual".into(),
        },
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Assets")?;
    app.wait_for("label:CNY 4,440.00")?;
    app.wait_for("Paging account 01")?;
    assert!(!app.shows("Paging account 34"));
    for page in 1..=4 {
        press_asset_action(&mut app, "id:extension-action-accounts-more")?;
        app.wait_for(&format!("Paging account {:02}", page * 8))?;
        app.wait_for("label:CNY 4,440.00")?;
    }
    app.wait_for("Paging account 34")?;
    app.wait_for("label:CNY 4,440.00")?;
    app.wait_for("Paging holding 01")?;
    for page in 1..=4 {
        press_asset_action(&mut app, "id:extension-action-holdings-more")?;
        app.wait_for(&format!("Paging holding {:02}", page * 8 + 1))?;
        app.wait_for("label:CNY 4,440.00")?;
    }
    app.wait_for("Paging holding 34")?;
    common::tab::scroll_until(
        &mut app,
        "id:pane-assets",
        "text:Paging account 34",
        nsh_core::geometry::Points(-600.0),
        12,
    )?;
    common::tab::scroll_until(
        &mut app,
        "id:pane-assets",
        "text:Paging holding 34",
        nsh_core::geometry::Points(600.0),
        12,
    )?;
    app.wait_for("label:CNY 4,440.00")?;
    press_asset_action(&mut app, "text:Paging holding 34")?;
    app.wait_for("id:extension-action-holding-record")?;
    app.press_ready("label:Back")?;
    app.wait_for("Paging holding 34")?;
    common::tab::scroll_until(
        &mut app,
        "id:pane-assets",
        "text:Paging account 34",
        nsh_core::geometry::Points(-600.0),
        12,
    )?;
    press_asset_action(&mut app, "id:extension-action-open-allocation")?;
    app.wait_for("text:Convertible positive assets")?;
    app.wait_for("label:CNY 4,440.00")?;
    app.press_ready("id:extension-action-allocation-slice-0")?;
    app.wait_for("id:allocation")?;
    for _ in 0..8 {
        if app
            .screen()
            .matches("id:extension-action-allocation-account-5")?
        {
            break;
        }
        app.scroll("id:allocation", nsh_core::geometry::Points(400.0))?;
    }
    app.wait_for("id:extension-action-allocation-account-5")?;
    app.wait_for("id:extension-action-allocation-account-0")?;
    app.wait_for("label:CNY 4,440.00")?;
    app.press_ready("label:Back")?;
    common::tab::scroll_until(
        &mut app,
        "id:pane-assets",
        "text:Paging account 34",
        nsh_core::geometry::Points(600.0),
        12,
    )?;
    common::tab::scroll_until(
        &mut app,
        "id:pane-assets",
        "text:Paging holding 34",
        nsh_core::geometry::Points(600.0),
        12,
    )?;
    press_asset_action(&mut app, "id:extension-action-hero-full-history")?;
    // Unified net-worth history is bundled inside asset-overview.
    app.wait_for("text:Net worth history")?;
    app.wait_for("id:extension-action-history-gap-0 >> text:Missing USD rate")?;
    app.wait_for(&format!(
        "id:extension-action-history-gap-0 >> text:{}",
        history_interval(first, first.tomorrow().unwrap())
    ))?;
    app.press_ready("label:Back")?;
    common::tab::scroll_until(
        &mut app,
        "id:pane-assets",
        "text:Paging holding 34",
        nsh_core::geometry::Points(600.0),
        18,
    )?;
    app.wait_for("label:CNY 4,440.00")?;
    press_asset_action(&mut app, "text:Prices & rates")?;
    app.wait_for("text:价格与汇率")?;
    app.wait_for("text:USD → CNY")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:CNY 4,440.00")?;
    // Revoking the current portfolio removes its object rows and all
    // maintenance links; the independent history provider has its own grant.
    manager(&mut app, "asset-overview", "资产概览")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read current portfolio (account balances and holdings)")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Assets")?;
    app.wait_for("text:/^Allow reading the asset overview/")?;
    assert!(!app.shows("Paging account 01"));
    assert!(!app.shows("价格与汇率"));
    assert!(!app.shows("id:extension-action-hero-full-history"));
    assert_eq!(repository::transactions(&db).unwrap().len(), 69);
    Ok(())
}
