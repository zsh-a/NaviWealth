//! Financial entry flows across the editor, timeline, restart and disk failures.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, AccountPurpose, defaults},
    journal::{self, Entry, Source},
    money, repository,
};
use nsh_testing::DialogAnswer;

fn stored(dir: &Path) -> Vec<journal::Transaction> {
    let db = rusqlite::Connection::open(database_in(dir)).unwrap();
    repository::transactions(&db).unwrap()
}

fn seed_expense(dir: &Path, more: bool) {
    let (app, _) = start_in(
        Some(dir),
        if more { pasta_today() } else { Vec::new() },
        None,
    );
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir)).unwrap();
    let cash = Account::parse("资产:Cash").unwrap();
    let card = Account::parse("负债:Card").unwrap();
    let entry = |id: &str, payee: &str| Entry {
        id: id.into(),
        at: today().0.at(12, 0, 0, 0),
        payee: payee.into(),
        note: String::new(),
        source: Source::Manual,
    };
    repository::save(
        &db,
        &journal::spend(
            entry("lunch", "Lunch shop"),
            &cash,
            &defaults::other_expense(),
            3150,
        )
        .unwrap(),
    )
    .unwrap();
    if more {
        repository::save(
            &db,
            &journal::receive(
                entry("income", "Employer"),
                &cash,
                &defaults::other_income(),
                9900,
            )
            .unwrap(),
        )
        .unwrap();
        repository::save(
            &db,
            &journal::transfer(entry("transfer", ""), &cash, &card, 2000).unwrap(),
        )
        .unwrap();
        repository::set_account_purpose(&db, &card, Some(AccountPurpose::Credit)).unwrap();
    }
}

fn open_expense(app: &mut Headless) -> Result<(), String> {
    // Today shows only the latest record; Records lists them all.
    app.press_ready("label:Records")?;
    tab::press(app, "pane-records", "text:Lunch shop")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("Save transaction")?;
    assert!(!app.shows("Add account"));
    Ok(())
}

fn press_delete(app: &mut Headless) -> Result<(), String> {
    app.press_sheet_action("label:Delete transaction")
}

#[test]
fn expense_income_and_transfer_share_one_balanced_persistent_journal() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed_expense(dir.path(), true);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Records")?;
    tab::press(&mut app, "pane-records", "text:Employer")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("label:Amount")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "100.00")?;
    app.press_ready("Save transaction")?;
    app.wait_for_gone("Save transaction", GONE)?;
    let entries = stored(dir.path());
    assert_eq!(entries.len(), 3);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let types = repository::account_purposes(&db).unwrap();
    assert_eq!(
        types.get(&Account::parse("负债:Card").unwrap()),
        Some(&navi_finance::account::AccountPurpose::Credit)
    );
    assert!(entries.iter().all(|t| t.validate().is_ok()));
    assert_eq!(
        money::sum(journal::spending(&entries, today().0, today().0).into_values()),
        3150
    );
    let balances = journal::balances(&entries);
    assert_eq!(balances[&Account::parse("资产:Cash").unwrap()], 4850);
    assert_eq!(balances[&Account::parse("负债:Card").unwrap()], 2000);
    app.press_ready("label:Records")?;
    app.wait_for("text:Net spent ¥31.50")?;
    app.wait_for("text:Tomato pasta")?;
    app.wait_for("text:Employer")?;
    app.press_ready("label:Record type: Transaction")?;
    app.wait_for_gone("text:Tomato pasta", GONE)?;
    app.wait_for("text:Lunch shop")?;
    app.press_ready("text:Meal")?;
    app.wait_for("text:Tomato pasta")?;
    app.wait_for_gone("text:Lunch shop", GONE)?;
    drop(app);
    let (mut again, _) = start_in(Some(dir.path()), Vec::new(), None);
    again.press_ready("label:Records")?;
    again.wait_for("text:Lunch shop")?;
    assert_eq!(stored(dir.path()), entries);
    Ok(())
}

#[test]
fn invalid_money_does_not_change_saved_record_and_cancel_discards_edits() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed_expense(dir.path(), false);
    let original = stored(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    open_expense(&mut app)?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "1.005")?;
    app.press_ready("Account")?;
    assert!(!app.shows("Add account"));
    app.press_ready("label:Cash, Asset account · CNY")?;
    app.press_ready("Save transaction")?;
    assert!(app.shows("Save transaction"));
    assert_eq!(stored(dir.path()), original);
    app.on_dialog(|_| DialogAnswer::Press("Discard".into()));
    app.press_ready("task-header >> label:Back")?;
    app.wait_for_gone("Save transaction", GONE)?;
    app.wait_for("task-sheet >> text:Spending")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("label:Amount")?;
    // Reopening must not resurrect the discarded amount or its dirty guard.
    app.on_dialog(|_| panic!("the reopened draft should be clean"));
    app.press_ready("task-header >> label:Back")?;
    app.wait_for("task-sheet >> text:Spending")?;
    app.press_ready("task-header >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    assert_eq!(stored(dir.path()), original);
    Ok(())
}

#[test]
fn edited_date_is_reachable_from_calendar_and_delete_can_be_undone() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed_expense(dir.path(), false);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Records")?;
    tab::press(&mut app, "pane-records", "text:Lunch shop")?;
    app.press_ready("id:record-edit")?;
    let previous = today().plus_days(-1);
    app.press_ready("Date")?;
    app.press_ready("Yesterday")?;
    app.press_ready("text:/^Choose /")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "42.25")?;
    app.press_ready("Save transaction")?;
    app.wait_for_gone("Save transaction", GONE)?;
    assert!(!app.shows("text:Lunch shop"));
    assert_eq!(stored(dir.path())[0].at.date(), previous.0);
    app.press_ready("label:Records")?;
    app.wait_for("text:Lunch shop")?;
    app.wait_for("id:extension-action-open-calendar")?;
    app.press_ready("id:extension-action-open-calendar")?;
    if previous.0.month() != today().0.month() {
        app.press_ready("label:Previous month")?;
    }
    app.wait_for(&format!("id:date-{previous}"))?;
    app.press_ready(&format!("id:date-{previous}"))?;
    app.wait_for("id:extension-action-clear-record-filters")?;
    app.press_ready("text:Lunch shop")?;
    app.wait_for("task-sheet >> text:Spending")?;
    assert!(!app.shows("label:Amount"));
    app.on_dialog(|_| DialogAnswer::Press("Delete transaction".into()));
    app.press_ready("id:record-more")?;
    press_delete(&mut app)?;
    app.wait_for("Undo")?;
    assert!(stored(dir.path()).is_empty());
    app.press_ready("Undo")?;
    app.wait_for("text:Lunch shop")?;
    assert_eq!(stored(dir.path()).len(), 1);
    Ok(())
}

#[test]
fn save_stays_above_keyboard_and_cancelled_delete_keeps_the_record() -> Result<(), String> {
    use nsh_core::geometry::{Points, Size};
    let dir = tempfile::tempdir().unwrap();
    seed_expense(dir.path(), false);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Records")?;
    tab::press(&mut app, "pane-records", "text:Lunch shop")?;
    app.press_ready("id:record-edit")?;
    app.wait_for("label:Amount")?;
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large text with keyboard", |env| {
        env.font_scale = 1.3;
        env.keyboard_height = Points(280.0);
    })?;
    let footer = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|n| n.test_id.as_deref() == Some("task-actions"))
        .unwrap();
    assert!(footer.bounds.origin.y.0 >= 0.0);
    assert!(footer.bounds.origin.y.0 + footer.bounds.size.height.0 <= 360.5);
    assert!(footer.bounds.size.height.0 >= 48.0);
    // Deleting stays in the record's menu, away from Save.
    assert!(!app.shows("label:Delete transaction"));
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "42.25")?;
    app.set_environment("keyboard dismissed", |env| {
        env.keyboard_height = Points(0.0)
    })?;
    app.press_ready("Save transaction")?;
    app.wait_for_gone("Save transaction", GONE)?;
    assert_eq!(stored(dir.path())[0].postings[0].amount.abs(), 4225);
    tab::press(&mut app, "pane-records", "text:Lunch shop")?;
    app.press_ready("id:record-more")?;
    app.on_dialog(|dialog| {
        assert_eq!(dialog.title.as_deref(), Some("Delete this transaction?"));
        let summary = dialog.message.as_deref().unwrap();
        assert!(summary.contains("Lunch shop"));
        assert!(summary.contains("42.25"));
        assert!(summary.contains("Cash"));
        DialogAnswer::Press("Cancel".into())
    });
    press_delete(&mut app)?;
    assert_eq!(stored(dir.path()).len(), 1);
    Ok(())
}

#[test]
fn failed_delete_and_failed_undo_can_retry_without_partial_postings() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed_expense(dir.path(), false);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let original = stored(dir.path());
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch("CREATE TRIGGER reject_delete BEFORE DELETE ON finance_postings WHEN OLD.position=1 BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
    app.press_ready("label:Records")?;
    tab::press(&mut app, "pane-records", "text:Lunch shop")?;
    app.press_ready("id:record-more")?;
    app.on_dialog(|_| DialogAnswer::Press("Delete transaction".into()));
    press_delete(&mut app)?;
    app.wait_for("Could not delete this record. Please try again.")?;
    assert_eq!(stored(dir.path()), original);
    app.wait_for("label:Delete transaction")?;
    db.execute_batch("DROP TRIGGER reject_delete").unwrap();
    press_delete(&mut app)?;
    app.wait_for("Transaction deleted")?;
    assert!(stored(dir.path()).is_empty());
    db.execute_batch("CREATE TRIGGER reject_restore BEFORE INSERT ON finance_postings WHEN NEW.position=1 BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
    app.press_ready("Undo")?;
    app.wait_for("Could not restore this record. Tap Try again to retry.")?;
    assert!(stored(dir.path()).is_empty());
    db.execute_batch("DROP TRIGGER reject_restore").unwrap();
    app.press_ready("Try again")?;
    app.wait_for("text:Lunch shop")?;
    assert_eq!(stored(dir.path()), original);
    Ok(())
}

#[test]
fn undo_refuses_to_overwrite_a_newer_transaction_with_the_same_identity() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed_expense(dir.path(), false);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let mut newer = stored(dir.path())[0].clone();
    app.press_ready("label:Records")?;
    tab::press(&mut app, "pane-records", "text:Lunch shop")?;
    app.press_ready("id:record-more")?;
    app.on_dialog(|_| DialogAnswer::Press("Delete transaction".into()));
    press_delete(&mut app)?;
    app.wait_for("Transaction deleted")?;
    newer.note = "Newer evidence".into();
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    repository::save(&db, &newer).unwrap();
    app.press_ready("Undo")?;
    app.wait_for("This record or its account changed. Undo cannot overwrite newer data.")?;
    assert_eq!(stored(dir.path()), [newer]);
    Ok(())
}

#[test]
fn unreadable_database_blocks_capture_instead_of_saving_to_memory() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    // First find the runtime's private data directory, then replace the DB with
    // known invalid bytes while it is closed. Startup must preserve those bytes.
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let path = database_in(dir.path());
    drop(app);
    std::fs::write(&path, b"not a SQLite database").unwrap();
    let mut config = mixed_config();
    config.data_dir = Some(dir.path().to_path_buf());
    config.storage = Some(MemoryStorage::new(Vec::<(String, String)>::new()));
    let mut app = Headless::start(config).map_err(|e| e.to_string())?;
    app.wait_for("Local data unavailable")?;
    assert!(!app.shows("Conversation"));
    assert_eq!(std::fs::read(&path).unwrap(), b"not a SQLite database");
    Ok(())
}

#[test]
fn failed_save_keeps_editor_open_and_retry_writes_exactly_once() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed_expense(dir.path(), false);
    let original = stored(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch("CREATE TRIGGER reject_second_posting BEFORE INSERT ON finance_postings WHEN NEW.position = 1 BEGIN SELECT RAISE(ABORT, 'simulated full disk'); END;").unwrap();
    open_expense(&mut app)?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "12.34")?;
    app.press_ready("Save transaction")?;
    app.wait_for("Could not save changes. Check device storage and try again.")?;
    assert!(app.shows("Save transaction"));
    assert_eq!(stored(dir.path()), original);
    db.execute_batch("DROP TRIGGER reject_second_posting;")
        .unwrap();
    app.press_ready("Save transaction")?;
    app.wait_for_gone("Save transaction", GONE)?;
    let entries = stored(dir.path());
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].postings.len(), 2);
    assert_eq!(
        entries[0].amount_in(&Account::parse("资产:Cash").unwrap()),
        -1234
    );
    assert_eq!(entries[0].validate(), Ok(()));
    Ok(())
}
