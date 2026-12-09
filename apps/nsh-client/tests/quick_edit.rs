//! The goal and the budget are changed where they are read: Today's goal line and Review's budget
//! line open a small edit page; invalid input is never applied.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, AccountKind, defaults},
    journal::{self, Entry, Source},
    repository,
};

fn kept(storage: &MemoryStorage) -> Value {
    serde_json::from_str(&storage.entries()["settings.v1"]).unwrap()
}

#[test]
fn todays_goal_line_edits_the_goal() -> Result<(), String> {
    let (mut app, storage) = start(Vec::new(), None);
    app.wait_for("id:extension-action-calorie-goal")?;
    app.press_ready("id:extension-action-calorie-goal")?;
    app.wait_for("label:Daily calorie goal")?;
    app.type_ready("label:Daily calorie goal", "99")?;
    assert!(
        !app.screen().enabled("Save")?,
        "an out-of-range goal is never applied"
    );
    app.clear_ready("label:Daily calorie goal")?;
    app.type_ready("label:Daily calorie goal", "2100")?;
    app.press_ready("Save")?;
    app.wait_for("Daily goal saved")?;
    assert_eq!(kept(&storage)["goal_kcal"], 2100.0);
    Ok(())
}

#[test]
fn reviews_budget_line_edits_the_budget() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    let entry = Entry {
        id: "groceries".into(),
        at: today().0.at(10, 0, 0, 0),
        payee: "Groceries".into(),
        note: String::new(),
        source: Source::Manual,
    };
    repository::save(
        &db,
        &journal::spend(entry, &cash, &defaults::expense("餐饮"), 12_000).unwrap(),
    )
    .unwrap();
    drop(db);
    let settings = json!({"monthly_budget_minor": 300_000}).to_string();
    let (mut app, storage) = start_in(
        Some(dir.path()),
        vec![("settings.v1".into(), settings)],
        None,
    );
    review_finance(&mut app)?;
    app.wait_for("text:上月")?;
    app.press_ready("text:上月")?;
    app.wait_for("id:extension-action-open-budget")?;
    app.scroll(
        "id:extension-action-open-budget",
        nsh_core::geometry::Points(400.0),
    )?;
    app.press_ready("id:extension-action-open-budget")?;
    app.wait_for("label:Monthly budget")?;
    app.clear_ready("label:Monthly budget")?;
    app.type_ready("label:Monthly budget", "abc")?;
    assert!(!app.screen().enabled("Save")?);
    app.clear_ready("label:Monthly budget")?;
    app.type_ready("label:Monthly budget", "4500")?;
    app.press_ready("Save")?;
    app.wait_for("text:/CNY 4,500.00/")?;
    assert_eq!(kept(&storage)["monthly_budget_minor"], 450_000);
    Ok(())
}
