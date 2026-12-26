//! The goal and the budget are changed where they are read: Today's goal line and Review's budget
//! line open a small edit page; invalid input is never applied.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, AccountKind, defaults},
    journal::{self, Entry, Source},
    repository,
};

#[test]
fn todays_goal_line_edits_the_goal() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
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
    assert_eq!(saved_preferences(dir.path())["goal_kcal"], 2100.0);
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
    repository::set_monthly_budget(&db, Some(300_000)).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    review_finance(&mut app)?;
    common::review::choose(&mut app, "Last month")?;
    app.wait_for("id:extension-action-open-budget")?;
    app.press_ready("id:extension-action-open-budget")?;
    app.wait_for("label:Monthly budget")?;
    assert!(!app.screen().enabled("Save")?);
    app.clear_ready("label:Monthly budget")?;
    app.type_ready("label:Monthly budget", "3000.0")?;
    assert!(!app.screen().enabled("Save")?);
    app.clear_ready("label:Monthly budget")?;
    app.type_ready("label:Monthly budget", "abc")?;
    assert!(!app.screen().enabled("Save")?);
    app.clear_ready("label:Monthly budget")?;
    app.type_ready("label:Monthly budget", "4500")?;
    app.press_ready("Save")?;
    app.wait_for("text:¥4,500.00")?;
    assert_eq!(repository::monthly_budget(&db).unwrap(), Some(450_000));
    Ok(())
}
