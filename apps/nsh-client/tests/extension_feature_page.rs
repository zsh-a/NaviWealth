//! First-party feature package: replace a semantic page only by owner choice,
//! query the real ledger, and prepare the normal confirmation draft.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use navi_finance::{
    account::{Account, defaults},
    currency::Currency,
    journal, repository,
};

fn manager(app: &mut Headless, id: &str, name: &str) -> Result<(), String> {
    app.press("label:Today")?;
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")?;
    app.wait_for(&format!("id:extension-{id}"))?;
    app.press(&format!("text:{name}"))?;
    app.wait_for("text:Open extension page")
}

#[test]
fn bundled_feature_owns_review_only_when_selected_and_uses_native_budget_confirmation()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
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
    app.press("label:Review")?;
    assert!(!app.shows("Use default page"));
    manager(&mut app, "budget-spending", "消费与预算")?;
    app.press("Use as main page · Review")?;
    app.press("text:Prepare budget change drafts (confirmation required)")?;
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Review")?;
    app.wait_for("text:人民币净支出")?;
    app.wait_for("text:¥123.45")?;
    app.press("近 7 天")?;
    let week = format!("text:{} — {}", today().plus_days(-6), today());
    app.wait_for(&week)?;
    app.press("label:Increase 拟设月预算")?;
    app.wait_for("id:extension-control-budget-yuan >> text:3100 元")?;
    app.wait_for(&week)?;
    app.wait_for("预览月预算草稿")?;
    app.press("预览月预算草稿")?;
    app.wait_for("text:Monthly budget")?;
    app.wait_for("Confirm and save")?;
    assert_eq!(
        budget(),
        200_000,
        "opening a proposal never changes the budget"
    );
    app.press("Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(budget(), 310_000);
    app.press("Undo")?;
    app.wait_for("Save undone")?;
    assert_eq!(budget(), 200_000);
    app.press("label:Back")?;
    app.wait_for("Use default page")?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 2);
    app.press("Use default page")?;
    app.wait_for_gone("text:人民币净支出", GONE)?;
    assert!(!app.shows("Use default page"));

    // A selected provider is only a presentation choice. Disable it and
    // the native tab is still accessible, including its normal navigation.
    manager(&mut app, "budget-spending", "消费与预算")?;
    app.press("Use as main page · Review")?;
    app.press("Disable")?;
    app.wait_for("Enable")?;
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Review")?;
    assert!(!app.shows("Use default page"));
    assert!(!app.shows("text:人民币净支出"));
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
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app, "asset-overview", "资产概览")?;
    // A bundled provider cannot read an account or holding without the
    // explicit portfolio grant, even when it is selected as the main page.
    app.press("Use as main page · Assets")?;
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Assets")?;
    app.wait_for("Use default page")?;
    assert!(!app.shows("text:CNY 4,200.00"));
    manager(&mut app, "asset-overview", "资产概览")?;
    app.press("text:Read current portfolio (account balances and holdings)")?;
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Assets")?;
    app.wait_for("text:可折算净资产")?;
    app.wait_for("text:CNY 4,200.00")?;
    app.wait_for("text:/.*USD.*/")?;
    app.press("储蓄卡")?;
    app.wait_for("Check balance")?;
    app.press("label:Back")?;
    app.wait_for("text:CNY 4,200.00")?;
    app.wait_for("text:成本估值")?;
    app.wait_for("text:CNY 200.00")?;
    app.scroll("text:账户", nsh_core::geometry::Points(600.0))?;
    app.press("基金 A")?;
    app.wait_for("Record trade")?;
    app.press("label:Back")?;
    app.wait_for("text:CNY 4,200.00")?;
    app.press("Use default page")?;
    app.wait_for_gone("text:可折算净资产", GONE)?;
    assert_eq!(repository::transactions(&db).unwrap().len(), 4);
    Ok(())
}
