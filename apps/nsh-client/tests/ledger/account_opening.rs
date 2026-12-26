use crate::common;
use common::*;
use navi_finance::{
    account::{Account, defaults},
    journal, repository,
};
use nsh_core::geometry::{Points, Size};

#[test]
fn editing_a_debt_account_keeps_its_purpose_family_and_requires_a_name() -> Result<(), String> {
    // Accounts arrive through AI account cards (see tests/recording/proposals.rs); editing stays a form.
    let dir = tempfile::tempdir().unwrap();
    seed_accounts(
        dir.path(),
        &[(
            "负债:Card",
            Some(navi_finance::account::AccountPurpose::Credit),
        )],
    );
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.press_ready("label:Assets")?;
    app.wait_for("text:Card")?;
    app.press_ready("text:Card")?;
    app.wait_for("id:extension-action-account-check-balance")?;
    app.press_ready("id:extension-action-account-check-balance")?;
    app.wait_for("label:Actual debt")?;
    app.set_viewport(Size::new(Points(320.0), Points(640.0)))?;
    app.set_environment("large text with keyboard", |e| {
        e.font_scale = 1.3;
        e.keyboard_height = Points(280.0);
    })?;
    let screen = app.screen();
    let date = screen.layout("label:/^Date, /")?.unwrap().bounds;
    let footer = screen.layout("id:task-actions")?.unwrap().bounds;
    assert!(date.size.height.0 >= 48.0);
    assert!(
        date.origin.y.0 + date.size.height.0 <= footer.origin.y.0,
        "{date:?} {footer:?}"
    );
    assert!(footer.origin.y.0 + footer.size.height.0 <= 360.5);
    app.set_environment("keyboard dismissed", |e| e.keyboard_height = Points(0.0))?;
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.press_ready("Cancel")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.set_environment("large text", |e| e.font_scale = 1.3)?;
    app.wait_for("text:Set opening balance")?;
    // Check the interactive Button bounds, not its inner text/decoration slot.
    let screen = app.screen();
    let check = screen
        .layout("id:extension-action-account-check-balance")?
        .unwrap()
        .bounds;
    let record = screen
        .layout("id:extension-action-account-record")?
        .unwrap()
        .bounds;
    assert!(check.origin.x.0 + check.size.width.0 <= record.origin.x.0);
    assert!(check.size.height.0 >= 44.0 && record.size.height.0 >= 44.0);
    app.set_environment("default text", |e| e.font_scale = 1.0)?;
    app.wait_for("id:extension-action-account-edit-account")?;
    app.press_ready("id:extension-action-account-edit-account")?;
    app.wait_for("label:Account name")?;
    assert!(!app.screen().enabled("Save changes")?);
    assert!(app.screen().enabled("Deactivate account")?);
    app.press_ready("label:Account type, Consumer credit")?;
    app.wait_for("task-sheet >> Loan")?;
    assert!(!app.shows("task-sheet >> Brokerage cash"));
    app.press_ready("task-header >> Back")?;
    app.clear_ready("label:Account name")?;
    assert!(!app.screen().enabled("Save changes")?);
    app.type_ready("label:Account name", "Travel card")?;
    assert!(app.screen().enabled("Save changes")?);
    Ok(())
}

#[test]
fn first_spending_can_be_preceded_by_an_explicit_zero_opening() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let card = Account::parse("资产:Checking").unwrap();
    // Keep both sides of the opening cutoff in the same calendar grid.
    let first_day = Day(today().0.first_of_month()).plus_days(-10);
    let expense = journal::spend(
        journal::Entry {
            id: "groceries".into(),
            at: first_day.0.at(14, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source: journal::Source::Manual,
        },
        &card,
        &defaults::other_expense(),
        3000,
    )
    .unwrap();
    repository::save(&db, &expense).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Assets")?;
    app.wait_for("text:Checking")?;
    common::tab::press(&mut app, "pane-assets", "id:extension-action-account-0")?;
    app.wait_for("id:extension-action-account-check-balance")?;
    app.press_ready("id:extension-action-account-checks-toggle")?;
    app.press_ready("id:extension-action-account-backfill-opening")?;
    app.wait_for("label:Actual balance")?;
    app.press_ready("label:/^Date, /")?;
    let cutoff = first_day.plus_days(-1);
    app.wait_for(&format!("id:date-{cutoff}"))?;
    assert!(app.screen().enabled(&format!("id:date-{cutoff}"))?);
    assert!(!app.screen().enabled(&format!("id:date-{first_day}"))?);
    assert!(!app.shows("task-sheet >> Today"));
    assert!(!app.shows("task-sheet >> Yesterday"));
    app.press_ready("text:/^Choose /")?;
    app.type_ready("label:Actual balance", "0")?;
    app.press_ready("Review difference")?;
    app.press_ready("Confirm balance")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:extension-action-account-check-balance")?;
    assert!(!app.shows("id:extension-action-account-backfill-opening"));
    let checks = repository::balance_checks(&db).unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0].day, cutoff.0);
    assert_eq!(checks[0].actual, 0);
    assert_eq!(repository::transactions(&db).unwrap(), vec![expense]);
    Ok(())
}

#[test]
fn existing_unclassified_account_can_set_its_purpose_without_renaming() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let account = Account::parse("资产:Metro").unwrap();
    repository::create_account(&db, &account).unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Assets")?;
    app.wait_for("text:Metro")?;
    app.press_ready("text:Metro")?;
    app.wait_for("text:CNY")?;
    app.wait_for("id:extension-action-account-edit-account")?;
    app.press_ready("id:extension-action-account-edit-account")?;
    app.wait_for("label:Account name")?;
    app.press_ready("label:Account type, Asset account")?;
    app.wait_for("task-sheet >> Digital wallet")?;
    assert!(!app.shows("task-sheet >> Loan"));
    app.back()?;
    assert!(!app.screen().enabled("Save changes")?);
    app.press_ready("label:Account type, Asset account")?;
    app.press_ready("task-sheet >> Digital wallet")?;
    assert!(app.screen().enabled("Save changes")?);
    assert!(!app.shows("Deactivate account"));
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Keep editing".into()));
    app.back()?;
    app.wait_for("label:Account type, Digital wallet")?;
    app.press_ready("Save changes")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Digital wallet · CNY")?;
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Assets")?;
    app.wait_for("text:Metro")?;
    app.press_ready("text:Metro")?;
    app.wait_for("text:Digital wallet · CNY")?;
    assert!(repository::balance_checks(&db).unwrap().is_empty());
    assert!(repository::transactions(&db).unwrap().is_empty());
    Ok(())
}
