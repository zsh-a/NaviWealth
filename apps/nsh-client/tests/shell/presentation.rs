//! Real task/record links use one presentation layer above the selected feature.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, defaults},
    journal::{self, Entry, Source},
    repository,
};

fn seed(dir: &Path) {
    drop(start_in(Some(dir), pasta_today(), None));
    let db = rusqlite::Connection::open(database_in(dir)).unwrap();
    let cash = Account::parse("资产:Link wallet").unwrap();
    let at = jiff::Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .datetime();
    for entry in [
        journal::opening(
            Entry {
                id: "link-opening".into(),
                at: at.date().yesterday().unwrap().at(12, 0, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: Source::Manual,
            },
            &cash,
            20_000,
        )
        .unwrap(),
        journal::spend(
            Entry {
                id: "link-lunch".into(),
                at,
                payee: "Linked lunch".into(),
                note: String::new(),
                source: Source::Manual,
            },
            &cash,
            &defaults::other_expense(),
            3150,
        )
        .unwrap(),
    ] {
        repository::save(&db, &entry).unwrap();
    }
}

#[test]
fn linked_account_and_meal_back_resume_the_exact_receipt() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    app.press_ready("label:Records")?;
    tab::press(&mut app, "pane-records", "text:Linked lunch")?;
    app.wait_for("task-sheet >> text:Spending")?;
    app.press_sheet_action("text:Link wallet")?;
    app.wait_for("id:native-assets-account")?;
    app.press_ready("label:Back")?;
    app.wait_for("task-sheet >> text:Linked lunch")?;
    app.press_ready("id:record-more")?;
    app.press_sheet_action("text:Choose a meal")?;
    app.press_sheet_action("text:Link meal")?;
    app.press_sheet_action("text:Confirm link")?;
    app.wait_for("task-sheet >> text:Linked meals")?;
    app.press_sheet_action("text:Tomato pasta")?;
    app.wait_for("task-sheet >> text:Nutrition")?;
    app.back()?;
    app.wait_for("task-sheet >> text:Linked lunch")?;
    app.press_sheet_action("text:Tomato pasta")?;
    app.wait_for("task-sheet >> text:Nutrition")?;
    // The reciprocal link returns to the previous record rather than building
    // an unbounded chain of repeated receipts.
    app.press_sheet_action("text:Linked lunch")?;
    app.wait_for("task-sheet >> text:Spending")?;
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:native-records-overview")?;
    Ok(())
}

#[test]
fn contextual_goal_is_a_compact_task_and_account_check_returns_to_same_page() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    tab::press(&mut app, "pane-today", "id:extension-action-calorie-goal")?;
    app.wait_for("task-sheet >> label:Daily calorie goal")?;
    app.type_ready("label:Daily calorie goal", "2000")?;
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:native-today-overview")?;
    app.press_ready("label:Assets")?;
    tab::press(&mut app, "pane-assets", "text:Link wallet")?;
    app.wait_for("id:native-assets-account")?;
    app.press_ready("id:extension-action-account-check-balance")?;
    app.wait_for("task-sheet >> text:Check balance")?;
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:native-assets-account")?;
    app.press_ready("label:Back")?;
    app.wait_for("id:native-assets-overview")?;
    Ok(())
}
