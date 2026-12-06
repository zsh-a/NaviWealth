//! The review category opens the matching journal and edits the original row.
mod common;
use common::*;
use navi_finance::{
    account::{Account, AccountKind, defaults},
    journal::{self, Entry, Source},
    repository,
};
fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    app.wait_until(&selector, GONE, |screen| {
        screen.enabled(&selector).unwrap_or(false)
    })?;
    app.press(&selector)
}

fn current_finance(app: &mut Headless) -> Result<(), String> {
    app.press("label:Review")?;
    let selector = "label:期间: 本周";
    app.wait_until(selector, GONE, |screen| {
        screen.enabled(selector).unwrap_or(false)
    })?;
    app.press(selector)?;
    app.wait_for("id:extension-action-open-finance")?;
    app.scroll(
        "id:extension-action-open-finance",
        nsh_core::geometry::Points(300.0),
    )?;
    action(app, "open-finance")?;
    app.wait_for("id:extension-action-open-spending-categories")
}

#[test]
fn category_drilldown_edits_the_original_transaction() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    for (id, category, amount) in [("Lunch shop", "餐饮", 3150), ("Bus", "交通", 200)] {
        let entry = Entry {
            id: id.into(),
            at: today().0.at(12, 0, 0, 0),
            payee: id.into(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(entry, &cash, &defaults::expense(category), amount).unwrap(),
        )
        .unwrap();
    }
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    current_finance(&mut app)?;
    app.wait_for("text:CNY 33.50")?;
    action(&mut app, "open-spending-categories")?;
    action(&mut app, "category-spend-0")?;
    app.wait_for("label:/^Lunch shop, −¥31.50/")?;
    assert!(!app.shows("label:/^Bus, /"));
    app.press("label:/^Lunch shop, −¥31.50/")?;
    app.press("text:Edit")?;
    app.clear("label:Amount")?;
    app.type_text("label:Amount", "42.00")?;
    app.press("Save transaction")?;
    app.wait_for_gone("Save transaction", GONE)?;
    app.wait_for("label:/^Lunch shop, −¥42.00/")?;
    Ok(())
}
#[test]
fn health_only_review_does_not_invent_financial_zero() -> Result<(), String> {
    let (mut app, _) = start(pasta_today(), None);
    current_finance(&mut app)?;
    app.wait_for("text:没有足够的资产记录。")?;
    app.wait_for("text:前期 — · 本期 0 笔 / 前期 0 笔")?;
    assert!(!app.shows("text:CNY 0.00"));
    Ok(())
}

#[test]
fn current_month_compares_only_elapsed_days() -> Result<(), String> {
    let today = today();
    let previous = today
        .0
        .first_of_month()
        .checked_sub(jiff::Span::new().days(1))
        .unwrap();
    if today.0.day() >= previous.day() || today.0 == today.0.last_of_month() {
        return Ok(());
    }
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    for (id, day) in [("Current", today.0), ("After comparison cutoff", previous)] {
        let e = Entry {
            id: id.into(),
            at: day.at(12, 0, 0, 0),
            payee: id.into(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(e, &cash, &defaults::expense("餐饮"), 3150).unwrap(),
        )
        .unwrap();
    }
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    current_finance(&mut app)?;
    app.wait_for("label:期间: 上月")?;
    app.press("label:期间: 上月")?;
    app.wait_for("id:extension-action-newer")?;
    action(&mut app, "newer")?;
    app.wait_for("text:/^本月 · .*进行中$/")?;
    app.wait_for("text:前期 — · 本期 1 笔 / 前期 0 笔")?;
    Ok(())
}

#[test]
fn the_month_cash_flow_balances_income_spending_and_kept() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let bank = Account::new(AccountKind::Assets, "Bank").unwrap();
    let wallet = Account::new(AccountKind::Assets, "Wallet").unwrap();
    let entry = |id: &str| Entry {
        id: id.into(),
        at: today().0.at(9, 0, 0, 0),
        payee: id.into(),
        note: String::new(),
        source: Source::Manual,
    };
    let rows = [
        journal::receive(entry("Pay"), &bank, &defaults::income("工资"), 1_000_000).unwrap(),
        journal::spend(entry("Dinner"), &bank, &defaults::expense("餐饮"), 120_000).unwrap(),
        journal::transfer(entry("Top up"), &bank, &wallet, 50_000).unwrap(),
    ];
    for row in &rows {
        repository::save(&db, row).unwrap();
    }
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    current_finance(&mut app)?;
    // A week links to the month view instead of drawing a partial flow.
    action(&mut app, "show-month-flow")?;
    app.wait_for("id:extension-sankey")?;
    app.wait_for("text:收入 CNY 10,000.00 · 动用结余 CNY 0.00")?;
    for label in [
        "label:Salary, ¥10,000.00",
        "label:Dining, ¥1,200.00",
        "label:留存, ¥8,800.00",
    ] {
        app.wait_for(label)?;
    }
    assert!(!app.shows("text:Top up"), "transfers move nothing here");
    Ok(())
}
