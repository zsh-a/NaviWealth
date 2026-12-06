//! The review category opens the matching journal and edits the original row.
mod common;
use common::*;
use navi_finance::{
    account::{Account, AccountKind, defaults},
    journal::{self, Entry, Source},
    repository,
};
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
    review_finance(&mut app)?;
    app.wait_for("Recorded spending")?;
    app.wait_for("text:¥33.50")?;
    app.press("text:Dining")?;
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
    review_finance(&mut app)?;
    app.wait_for("label:Previous week")?;
    assert!(!app.shows("Recorded spending"));
    assert!(!app.shows("text:¥0.00"));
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
    review_finance(&mut app)?;
    app.press("Month")?;
    app.wait_for("No spending recorded in the comparison period")?;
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
    review_finance(&mut app)?;
    // A week links to the month view instead of drawing a partial flow.
    app.wait_for("Where money went, by month")?;
    app.press("Month")?;
    app.wait_for("id:cash-flow")?;
    app.wait_for("text:Income ¥10,000.00 · kept ¥8,800.00")?;
    for label in [
        "label:Salary, ¥10,000.00",
        "label:Dining, ¥1,200.00",
        "label:Kept, ¥8,800.00",
    ] {
        app.wait_for(label)?;
    }
    assert!(!app.shows("text:Top up"), "transfers move nothing here");
    app.press("label:Dining, ¥1,200.00")?;
    app.press("label:Dining, ¥1,200.00")?;
    Ok(())
}
