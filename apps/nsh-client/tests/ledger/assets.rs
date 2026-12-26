//! Owner-visible account lifecycle, balance confirmation and storage recovery.
use crate::common;
use common::{provider::*, *};
use navi_finance::{account::Account, assets, journal, repository};
use nsh_core::geometry::{Points, Size};

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    common::tab::press(app, "pane-assets", &selector)
}
fn open_account(app: &mut Headless, name: &str) -> Result<(), String> {
    app.wait_until(name, GONE, |screen| screen.enabled(name).unwrap_or(false))?;
    common::tab::press(app, "pane-assets", name)?;
    app.wait_for("id:native-assets-account")
}

/// An unused account opens its extension detail; editing remains an explicit native task.
fn create(app: &mut Headless, name: &str, debt: bool) -> Result<(), String> {
    app.press_ready("label:Assets")?;
    open_account(app, name)?;
    action(app, "account-check-balance")?;
    app.wait_for(if debt {
        "label:Actual debt"
    } else {
        "label:Actual balance"
    })?;
    app.press_ready("Cancel")?;
    app.wait_for_gone("task-sheet", GONE)?;
    Ok(())
}

fn cash(dir: &Path, names: &[&str]) {
    let accounts: Vec<_> = names.iter().map(|n| (*n, None)).collect();
    seed_accounts(dir, &accounts);
}
fn verify(app: &mut Headless, value: &str, debt: bool) -> Result<(), String> {
    app.wait_for_gone("task-sheet", GONE)?;
    action(app, "account-check-balance")?;
    app.wait_for(if debt {
        "label:Actual debt"
    } else {
        "label:Actual balance"
    })?;
    app.type_ready(
        if debt {
            "label:Actual debt"
        } else {
            "label:Actual balance"
        },
        value,
    )?;
    app.press_ready("Review difference")?;
    if debt {
        app.wait_for("Book debt")?;
    }
    app.press_ready("Confirm balance")?;
    app.wait_for("Balance checked")?;
    // The receipt can appear while the balance sheet is still exiting.
    // Wait for it to release hit testing before interacting with the account.
    app.wait_for_gone("task-sheet", GONE)?;
    Ok(())
}

#[test]
fn accounts_balances_rename_and_net_worth_survive_restart() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed_accounts(
        dir.path(),
        &[
            ("资产:Cash", None),
            (
                "负债:Card",
                Some(navi_finance::account::AccountPurpose::Credit),
            ),
        ],
    );
    let model = Provider::new(vec![propose(vec![money_record("31.50")])]);
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    create(&mut app, "Cash", false)?;
    verify(&mut app, "1000.00", false)?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "Lunch 31.50 yuan from Cash")?;
    app.press_ready("label:Send message")?;
    wait_card(&mut app)?;
    app.wait_for("Confirm and save")?;
    app.press_ready("label:Back")?;
    assert!(!app.shows("text:/^Balance checked through/"));
    open_account(&mut app, "Cash")?;
    action(&mut app, "account-edit-account")?;
    app.wait_for("label:Account name")?;
    app.clear_ready("label:Account name")?;
    app.type_ready("label:Account name", "Wallet")?;
    app.press_ready("Save changes")?;
    app.wait_for("Account updated")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("label:Back")?;
    app.wait_for("Wallet")?;
    open_account(&mut app, "Card")?;
    verify(&mut app, "250.00", true)?;
    app.press_ready("label:Back")?;
    app.wait_for("label:CNY 750.00")?;
    action(&mut app, "hero-full-history")?;
    app.wait_for("text:Asset analysis")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:CNY 750.00")?;
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let entries = repository::transactions(&c).unwrap();
    assert_eq!(assets::snapshot(&entries, today().0).net, 75000);
    assert!(journal::spending(&entries, today().0, today().0).is_empty());
    assert!(
        !repository::accounts(&c)
            .unwrap()
            .contains(&Account::parse("资产:Cash").unwrap())
    );
    assert_eq!(repository::balance_checks(&c).unwrap().len(), 2);
    let body: String = c
        .query_row("SELECT body FROM capture_drafts", [], |r| r.get(0))
        .unwrap();
    let draft: naviwealth_app::features::capture::model::Draft =
        serde_json::from_str(&body).unwrap();
    let naviwealth_app::features::capture::model::Record::Money { draft: money, .. } =
        &draft.records[0]
    else {
        panic!("money draft")
    };
    assert_eq!(
        money.account.as_ref().unwrap().as_str(),
        "资产:Wallet",
        "rename also updates durable recognition references"
    );
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Assets")?;
    app.wait_for("label:CNY 750.00")?;
    open_account(&mut app, "Card")?;
    // Reconfirming the same actual debt adds an observation, not fake spending.
    verify(&mut app, "250.00", true)?;
    assert_eq!(repository::transactions(&c).unwrap(), entries);
    assert_eq!(repository::balance_checks(&c).unwrap().len(), 3);
    Ok(())
}

#[test]
fn deactivated_account_keeps_its_balance_and_can_be_reactivated_from_list_footer()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    cash(dir.path(), &["资产:Reserve"]);
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    create(&mut app, "Reserve", false)?;
    verify(&mut app, "135.50", false)?;
    action(&mut app, "account-edit-account")?;
    app.wait_for("Deactivate account")?;
    app.press_ready("Deactivate account")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:/Archived/")?;
    app.press_ready("label:Back")?;
    // It still counts, so it stays in the list rather than in the archive.
    app.wait_for("Reserve")?;
    assert!(!app.shows("id:extension-action-archived-accounts"));
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Assets")?;
    open_account(&mut app, "Reserve")?;
    action(&mut app, "account-edit-account")?;
    app.wait_for("Reactivate account")?;
    app.press_ready("Reactivate account")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Check balance")?;
    app.press_ready("label:Back")?;
    app.wait_for_gone("text:Archived", GONE)?;
    app.wait_for("Reserve")?;
    app.wait_for("label:CNY 135.50")?;
    Ok(())
}

#[test]
fn new_account_keeps_its_opening_action_until_a_balance_is_recorded() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    cash(dir.path(), &["资产:Wallet"]);
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    create(&mut app, "Wallet", false)?;
    app.wait_for("text:No opening balance set")?;
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    create(&mut app, "Wallet", false)?;
    app.wait_for("text:No opening balance set")?;
    assert!(!app.shows("id:trend-inspector"));
    assert!(!app.shows("text:vs 30 days ago"));
    assert!(!app.shows("text:Balance source"));
    verify(&mut app, "0.00", false)?;
    app.wait_for("label:CNY 0.00")?;
    assert!(!app.shows("text:Balance source"));
    app.wait_for("id:extension-action-account-checks-toggle")?;
    assert!(!app.shows("text:vs 30 days ago"));
    assert!(!app.shows("id:trend-inspector"));
    app.wait_for("text:Check balance")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(repository::balance_checks(&db).unwrap().len(), 1);
    assert!(repository::transactions(&db).unwrap().is_empty());
    action(&mut app, "account-edit-account")?;
    app.wait_for("Deactivate account")?;
    app.press_ready("Deactivate account")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("label:Back")?;
    app.wait_for_gone("text:Wallet", GONE)?;
    action(&mut app, "archived-accounts")?;
    app.wait_for("id:extension-action-archived-account-0 >> text:Wallet")?;
    app.wait_for("id:extension-action-archived-account-0 >> text:¥0.00")?;
    Ok(())
}

#[test]
fn failed_balance_confirmation_preserves_preview_and_can_retry_once() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    cash(dir.path(), &["资产:Cash"]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    create(&mut app, "Cash", false)?;
    action(&mut app, "account-check-balance")?;
    app.wait_for("label:Actual balance")?;
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large text with IME", |e| {
        e.font_scale = 1.3;
        e.keyboard_height = Points(280.0);
    })?;
    app.type_ready("label:Actual balance", "500.01")?;
    app.press_ready("Review difference")?;
    app.set_environment("IME dismissed", |e| e.keyboard_height = Points(0.0))?;
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(repository::transactions(&c).unwrap().is_empty());
    c.execute_batch("CREATE TRIGGER fail_post BEFORE INSERT ON finance_postings BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
    app.press_ready("Confirm balance")?;
    app.wait_for("Could not save changes. Check device storage and try again.")?;
    assert!(repository::transactions(&c).unwrap().is_empty());
    assert!(repository::balance_checks(&c).unwrap().is_empty());
    c.execute_batch("DROP TRIGGER fail_post").unwrap();
    app.press_ready("Confirm balance")?;
    app.wait_for("Balance checked")?;
    // The receipt can appear while the balance sheet is still exiting.
    // Wait for it to release hit testing before interacting with the account.
    app.wait_for_gone("task-sheet", GONE)?;
    assert_eq!(repository::transactions(&c).unwrap().len(), 1);
    assert_eq!(repository::balance_checks(&c).unwrap().len(), 1);
    action(&mut app, "account-checks-toggle")?;
    action(&mut app, "account-check-correction-0")?;
    app.wait_for(
        "This entry comes from a balance check. Check the account again, or revoke this entry to recalculate its balance.",
    )?;
    Ok(())
}

#[test]
fn balance_entry_revocation_and_undo_keep_the_check_and_journal_together() -> Result<(), String> {
    use nsh_testing::DialogAnswer;
    let dir = tempfile::tempdir().unwrap();
    cash(dir.path(), &["资产:Cash"]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    create(&mut app, "Cash", false)?;
    verify(&mut app, "500.00", false)?;
    app.wait_for_gone("task-sheet", GONE)?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let entries = repository::transactions(&db).unwrap();
    let checks = repository::balance_checks(&db).unwrap();
    action(&mut app, "account-checks-toggle")?;
    action(&mut app, "account-check-correction-0")?;
    app.press_ready("id:record-more")?;
    app.wait_for("id:task-body-scroll >> label:Revoke balance entry")?;
    app.on_dialog(|dialog| {
        assert_eq!(dialog.title.as_deref(), Some("Revoke this balance entry?"));
        let summary = dialog.message.as_deref().unwrap();
        assert!(summary.contains("Cash"));
        assert!(summary.contains("500.00"));
        DialogAnswer::Press("Cancel".into())
    });
    app.press_sheet_action("label:Revoke balance entry")?;
    assert_eq!(repository::transactions(&db).unwrap(), entries);
    assert_eq!(repository::balance_checks(&db).unwrap(), checks);
    app.on_dialog(|_| DialogAnswer::Press("Revoke balance entry".into()));
    app.press_sheet_action("label:Revoke balance entry")?;
    app.wait_for("Balance entry removed")?;
    app.wait_for_gone("task-sheet", GONE)?;
    assert!(repository::transactions(&db).unwrap().is_empty());
    assert!(repository::balance_checks(&db).unwrap().is_empty());
    assert!(
        repository::accounts(&db)
            .unwrap()
            .contains(&Account::parse("资产:Cash").unwrap())
    );
    app.press_ready("Undo")?;
    app.wait_for("label:CNY 500.00")?;
    assert_eq!(repository::transactions(&db).unwrap(), entries);
    assert_eq!(repository::balance_checks(&db).unwrap(), checks);
    Ok(())
}

#[test]
fn adding_starts_a_sentence_to_the_ai_or_a_statement_import() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.press_ready("label:Assets")?;
    // With no accounts, the primary action opens the native account sheet.
    action(&mut app, "tool-create-account")?;
    app.wait_for("text:New account")?;
    app.press_ready("text:Add stock or holding via AI")?;
    app.wait_for("label:Message")?;
    assert_eq!(app.screen().input_text("label:Message")?, Some("Add "));
    app.press_ready("label:Back")?;
    action(&mut app, "tool-statement-import")?;
    app.wait_for("Import statement")?;
    Ok(())
}

#[test]
fn adding_a_holding_cannot_silently_drop_a_partly_entered_account() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.press_ready("label:Assets")?;
    action(&mut app, "tool-create-account")?;
    app.type_ready("label:Account name", "Wallet")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Keep editing".into()));
    app.press_ready("text:Add stock or holding via AI")?;
    app.press_ready("label:/^Account type, /")?;
    app.press_ready("task-sheet >> Digital wallet")?;
    app.wait_for("label:Account type, Digital wallet")?;
    assert_eq!(
        app.screen().input_text("label:Account name")?,
        Some("Wallet")
    );
    app.press_ready("text:Create account")?;
    app.wait_for_gone("task-sheet", GONE)?;
    open_account(&mut app, "text:Wallet")?;
    app.wait_for("text:Digital wallet · CNY")?;
    Ok(())
}

#[test]
fn a_showing_keyboard_lifts_a_task_sheet_without_resizing_it() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    cash(dir.path(), &["资产:Cash"]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    app.set_environment("still", |e| e.reduce_motion = true)?;
    app.press_ready("label:Assets")?;
    open_account(&mut app, "Cash")?;
    action(&mut app, "account-check-balance")?;
    app.wait_for("label:Actual balance")?;
    let frame = |app: &Headless| {
        app.screen()
            .layout_nodes()
            .into_iter()
            .find(|n| n.test_id.as_deref() == Some("task-sheet"))
            .map(|n| n.bounds)
            .unwrap()
    };
    let before = frame(&app);
    // Within the planned height (38% of the window before any keyboard).
    app.set_environment("IME", |e| e.keyboard_height = Points(300.0))?;
    let after = frame(&app);
    assert_eq!(after.size, before.size, "the panel keeps its size");
    assert!(
        after.origin.y.0 + after.size.height.0 <= 844.0 - 300.0 + 0.5,
        "the sheet sits above the keyboard: {after:?}"
    );
    assert!(after.origin.y.0 >= 0.0, "and stays on screen: {after:?}");
    Ok(())
}

#[test]
fn narrow_large_text_keeps_account_suffixes_and_foreign_balances_readable() -> Result<(), String> {
    use navi_finance::{account::AccountKind, currency::Currency};
    use nsh_core::{ApproxTextEngine, TextEngine};
    let dir = tempfile::tempdir().unwrap();
    let (app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let names = [
        "Brokerage settlement account 1234",
        "Brokerage settlement account 5678",
    ];
    for (index, name) in names.iter().enumerate() {
        let account = Account::new_in(AccountKind::Assets, name, Currency::USD).unwrap();
        repository::create_account(&db, &account).unwrap();
        let entry = journal::Entry {
            id: name.to_string(),
            at: today().0.at(12, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source: journal::Source::Manual,
        };
        repository::save(
            &db,
            &journal::opening(entry, &account, 123456789 + index as i64).unwrap(),
        )
        .unwrap();
    }
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large text", |env| env.font_scale = 1.5)?;
    app.press_ready("label:Assets")?;
    app.wait_for(names[0])?;
    app.wait_for(names[1])?;
    // Inspect the actual visible native account rows, not offscreen layout nodes.
    let first = app.screen().layout(names[0])?.unwrap();
    app.scroll("id:pane-assets", Points(first.bounds.origin.y.0 - 180.0))?;
    let nodes = app.screen().layout_nodes();
    for name in names {
        let label = name;
        let node = nodes
            .iter()
            .find(|n| {
                !n.hidden
                    && n.bounds.size.width.0 > 0.0
                    && n.text.as_ref().is_some_and(|t| t.text.text == label)
            })
            .unwrap();
        let content = node.text.as_ref().unwrap();
        let mut written = (*content.text).clone();
        written.max_lines = 0;
        let measured = ApproxTextEngine.measure(
            &ApproxTextEngine.prepare(&written),
            Some(content.content.size.width),
        );
        assert!(
            measured.height.0 <= content.content.size.height.0 + 0.5,
            "{label} clipped"
        );
    }
    for value in ["US$1,234,567.89", "US$1,234,567.90"] {
        let node = nodes
            .iter()
            .find(|n| {
                !n.hidden
                    && n.bounds.size.width.0 > 0.0
                    && n.text.as_ref().is_some_and(|t| t.text.text == value)
            })
            .unwrap();
        assert!(
            node.bounds.size.width.0 > 0.0
                && node.bounds.origin.x.0 + node.bounds.size.width.0 <= 360.0,
            "{value}: {:?}",
            node.bounds
        );
    }
    Ok(())
}

#[test]
fn extension_allocation_handles_types_currencies_and_exclusions() -> Result<(), String> {
    use navi_finance::{
        account::{AccountKind, AccountPurpose},
        currency::{self, Currency, FxRate},
        holdings::{self, Kind, Security, Trade, store},
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();

    // A single account needs neither a duplicate balance nor a 100% chart.
    let bank = Account::new_in(AccountKind::Assets, "CMB", Currency::CNY).unwrap();
    repository::create_account(&db, &bank).unwrap();
    repository::set_account_purpose(&db, &bank, Some(AccountPurpose::Bank)).unwrap();
    repository::save(
        &db,
        &journal::opening(
            journal::Entry {
                id: "bank-open".into(),
                at: today().0.at(9, 0, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: journal::Source::Manual,
            },
            &bank,
            300_000, // ¥3,000.00
        )
        .unwrap(),
    )
    .unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Assets")?;
    app.wait_for("id:asset-net-worth >> text:¥3,000.00")?;
    assert!(!app.shows("id:asset-balance-sheet"));
    assert!(!app.shows("id:native-assets-allocation"));
    action(&mut app, "hero-full-history")?;
    app.press_ready("id:extension-control-analysis-allocation")?;
    app.wait_for("id:native-assets-allocation >> text:¥3,000.00")?;
    assert!(!app.shows("id:extension-control-allocation-mode"));
    drop(app);

    // Bank ¥3,000 + Holding ¥3,000 + USD Brokerage $500 * 8 = ¥4,000 => Gross ¥10,000.00 (40% Brokerage, 30% Bank, 30% Holdings; 60% CNY, 40% USD)
    // Plus a Debt card ¥1,500 and a missing-FX HKD account (excluded explicitly).
    let sec = Security::new("csi300", "CSI 300 ETF").unwrap();
    store::add_trade(
        &db,
        Some(&sec),
        &Trade {
            id: "open-etf".into(),
            security: sec.id.clone(),
            at: today().0.at(9, 30, 0, 0),
            kind: Kind::Opening,
            quantity: 1_000 * holdings::SCALE,
            price: 3 * holdings::SCALE,
            amount: 0,
            fee: 0,
            cash: None,
        },
        today().0,
    )
    .unwrap();
    let usd_broker = Account::new_in(AccountKind::Assets, "IBKR", Currency::USD).unwrap();
    repository::create_account(&db, &usd_broker).unwrap();
    repository::set_account_purpose(&db, &usd_broker, Some(AccountPurpose::Brokerage)).unwrap();
    repository::save(
        &db,
        &journal::opening(
            journal::Entry {
                id: "usd-open".into(),
                at: today().0.at(10, 0, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: journal::Source::Manual,
            },
            &usd_broker,
            50_000, // USD 500.00
        )
        .unwrap(),
    )
    .unwrap();
    currency::save_rate(
        &db,
        &FxRate {
            currency: Currency::USD,
            day: today().0,
            rate: 8 * holdings::SCALE,
            source: "manual".into(),
        },
    )
    .unwrap();
    let card = Account::new_in(AccountKind::Liabilities, "Card", Currency::CNY).unwrap();
    repository::create_account(&db, &card).unwrap();
    repository::save(
        &db,
        &journal::opening(
            journal::Entry {
                id: "card-open".into(),
                at: today().0.at(10, 30, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: journal::Source::Manual,
            },
            &card,
            -150_000, // ¥1,500.00 debt
        )
        .unwrap(),
    )
    .unwrap();
    let hkd = Account::new_in(AccountKind::Assets, "HK Cash", Currency::HKD).unwrap();
    repository::create_account(&db, &hkd).unwrap();
    repository::save(
        &db,
        &journal::opening(
            journal::Entry {
                id: "hkd-open".into(),
                at: today().0.at(10, 45, 0, 0),
                payee: String::new(),
                note: String::new(),
                source: journal::Source::Manual,
            },
            &hkd,
            10_000, // HKD 100.00 without rate -> excluded
        )
        .unwrap(),
    )
    .unwrap();

    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Assets")?;
    app.wait_for("id:asset-balance-sheet >> text:¥1,500.00")?;
    action(&mut app, "hero-full-history")?;
    app.press_ready("id:extension-control-analysis-allocation")?;
    app.wait_for("id:native-assets-allocation >> text:Brokerage cash")?;
    app.wait_for("id:native-assets-allocation >> text:40%")?;
    app.press_ready("id:extension-control-allocation-mode-currency")?;
    app.wait_for("id:native-assets-allocation >> text:¥6,000.00")?;
    app.wait_for("id:native-assets-allocation >> text:60%")?;
    app.press_ready("label:Back")?;
    app.wait_for_gone("id:native-assets-allocation", GONE)?;
    app.wait_for("text:/^Missing HKD rates[.]/")?;
    app.wait_for("id:extension-action-group-accounts >> text:¥7,000.00")?;
    app.wait_for("id:extension-action-group-holdings >> text:¥3,000.00")?;
    app.wait_for("id:extension-action-group-debts >> text:¥1,500.00")?;
    action(&mut app, "asset-tools")?;
    app.wait_for("id:extension-action-tool-statement-import")?;
    app.press_ready("id:extension-action-tool-transfer")?;
    app.wait_for("task-sheet >> text:Save transfer")?;
    app.press_ready("task-sheet >> text:From account")?;
    app.press_ready("task-sheet >> text:CMB")?;
    app.press_ready("task-sheet >> text:To account")?;
    app.press_ready("task-sheet >> text:IBKR")?;
    app.type_ready("label:Amount", "80")?;
    app.type_ready("label:Amount received", "10")?;
    let before = repository::transactions(&db).unwrap();
    app.press_ready("task-sheet >> text:Save transfer")?;
    app.wait_for_gone("task-sheet", GONE)?;
    let after = repository::transactions(&db).unwrap();
    assert_eq!(after.len(), before.len() + 1);
    let entry = after.iter().find(|t| !before.contains(t)).unwrap();
    entry.validate().unwrap();
    assert!(
        entry
            .own_postings()
            .any(|p| p.account == bank && p.amount == -8000)
    );
    assert!(
        entry
            .own_postings()
            .any(|p| p.account == usd_broker && p.amount == 1000)
    );
    Ok(())
}

#[test]
fn unchecked_cash_opens_reconciliation_or_fixed_plans_without_assuming_zero() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    cash(dir.path(), &["资产:Bank"]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Assets")?;
    app.wait_for("id:extension-action-liquid-cash >> text:—")?;
    action(&mut app, "liquid-cash")?;
    action(&mut app, "open-forecast")?;
    app.wait_for("id:extension-action-forecast-check")?;
    assert!(!app.shows("id:forecast-amount"));
    assert!(!app.shows("id:extension-action-flow-gap"));
    assert!(!app.shows("id:extension-action-flow-transfer"));
    action(&mut app, "forecast-check")?;
    app.wait_for("task-sheet >> label:Actual balance")?;
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:native-assets-forecast")?;
    action(&mut app, "flow-fixed")?;
    app.wait_for("id:store-subs")?;
    assert!(!app.shows("id:store-garmin-health"));
    Ok(())
}

#[test]
fn reserves_and_loan_payments_use_confirmed_entries_and_only_interest_is_spending()
-> Result<(), String> {
    use navi_finance::{account::AccountPurpose, plans};
    let dir = tempfile::tempdir().unwrap();
    seed_accounts(
        dir.path(),
        &[
            ("资产:Salary", Some(AccountPurpose::Bank)),
            ("负债:Mortgage", Some(AccountPurpose::Loan)),
        ],
    );
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let bank = Account::parse("资产:Salary").unwrap();
    let loan = Account::parse("负债:Mortgage").unwrap();
    for (a, value) in [(&bank, 150_000), (&loan, -70_000)] {
        let entry = journal::Entry {
            id: a.name().into(),
            at: today().0.at(0, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source: journal::Source::Manual,
        };
        repository::save(&db, &journal::opening(entry, a, value).unwrap()).unwrap();
    }
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Assets")?;
    // The entry is already present before either plan exists.
    app.wait_for("id:extension-action-liquid-cash >> text:¥1,500.00")?;
    action(&mut app, "liquid-cash")?;
    action(&mut app, "manage-reserves")?;
    app.type_ready("label:Reserve amount", "200")?;
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:extension-action-liquid-cash >> text:¥1,300.00")?;
    if app
        .screen()
        .accessibility(Some("id:extension-action-liquid-cash"))?
        .and_then(|node| node.expanded)
        == Some(false)
    {
        action(&mut app, "liquid-cash")?;
    }
    app.wait_for("id:extension-action-manage-reserves >> text:Salary")?;
    action(&mut app, "manage-repayments")?;
    app.type_ready("label:Installments", "7")?;
    app.type_ready("label:Monthly principal", "100")?;
    app.type_ready("label:Estimated interest", "5.50")?;
    app.press_ready("task-sheet >> text:Salary")?;
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for_gone("task-sheet", GONE)?;
    assert_eq!(plans::load(&db).unwrap()[&loan].funding, Some(bank.clone()));
    app.wait_for("id:extension-action-manage-repayments >> text:/Mortgage · /")?;
    assert!(!app.shows("id:asset-directory"));
    action(&mut app, "debt-0")?;
    app.wait_for("id:extension-action-account-schedule >> text:¥105.50")?;
    action(&mut app, "account-schedule")?;
    action(&mut app, "account-plan-reminder")?;
    app.wait_for("id:reminder-preview")?;
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    action(&mut app, "account-record")?;
    app.wait_for("label:Principal")?;
    assert_eq!(app.screen().input_text("label:Principal")?, Some("100.00"));
    assert_eq!(app.screen().input_text("label:Interest")?, Some("5.50"));
    assert_eq!(repository::transactions(&db).unwrap().len(), 2);
    app.press_ready("text:Confirm repayment")?;
    app.wait_for("Repayment recorded")?;
    app.wait_for_gone("task-sheet", GONE)?;
    let rows = repository::transactions(&db).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(journal::balance_on(&rows, &bank, today().0), 139450);
    assert_eq!(journal::balance_on(&rows, &loan, today().0), -60000);
    assert_eq!(
        journal::balance_on(
            &rows,
            &navi_finance::account::defaults::expense("利息"),
            today().0
        ),
        550
    );
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Assets")?;
    open_account(&mut app, "Mortgage")?;
    app.wait_for("text:/6 installments left/")?;
    action(&mut app, "account-schedule")?;
    action(&mut app, "ask-repayment")?;
    app.wait_for("label:Message")?;
    assert!(
        app.screen()
            .input_text("label:Message")?
            .is_some_and(|s| s.contains("Mortgage"))
    );
    assert_eq!(repository::transactions(&db).unwrap().len(), 3);
    Ok(())
}
