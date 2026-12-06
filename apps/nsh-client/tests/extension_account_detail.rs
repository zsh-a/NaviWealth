//! Real selected account-detail provider: exact history, native tasks and recovery.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use navi_finance::{
    account::{Account, AccountPurpose, defaults},
    journal,
    repository::{self, BalanceCheck},
};
use nsh_core::geometry::Points;

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press("label:Today")?;
    app.press("label:Settings")?;
    app.scroll("text:Connections", Points(500.0))?;
    app.press("text:Extensions")
}

fn choose_asset(app: &mut Headless) -> Result<(), String> {
    app.wait_for("id:extension-asset-overview")?;
    app.press("text:资产概览")
}

fn back_to_assets(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press("label:Back")?;
    }
    app.press("label:Assets")
}

fn action(app: &mut Headless, action: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{action}");
    app.wait_until(&selector, GONE, |screen| {
        screen.enabled(&selector).unwrap_or(false)
    })?;
    app.press(&selector)
}

fn seed(dir: &Path) -> rusqlite::Connection {
    seed_accounts(
        dir,
        &[
            ("资产:Checking", Some(AccountPurpose::Bank)),
            ("资产:Other", None),
        ],
    );
    let db = prepared_db(dir);
    let own = Account::parse("资产:Checking").unwrap();
    let other = Account::parse("资产:Other").unwrap();
    for (id, account, amount) in [
        ("opening", &own, 100_000),
        ("unrelated-opening", &other, 50_000),
    ] {
        repository::save(
            &db,
            &journal::opening(
                journal::Entry {
                    id: id.into(),
                    at: today().plus_days(-31).0.at(9, 0, 0, 0),
                    payee: id.into(),
                    note: if account == &other {
                        "unrelated private note".into()
                    } else {
                        String::new()
                    },
                    source: journal::Source::Manual,
                },
                account,
                amount,
            )
            .unwrap(),
        )
        .unwrap();
    }
    for i in 1..=9 {
        let day = today().plus_days(i - 10).0;
        repository::save(
            &db,
            &journal::spend(
                journal::Entry {
                    id: format!("expense-{i:02}"),
                    at: day.at(12, 0, 0, 0),
                    payee: format!("Expense {i:02}"),
                    note: format!("Memo {i:02}"),
                    source: journal::Source::Manual,
                },
                &own,
                &defaults::other_expense(),
                100,
            )
            .unwrap(),
        )
        .unwrap();
        let book = 100_000 - 100 * i as i64;
        let check = BalanceCheck {
            id: format!("check-{i:02}"),
            account: own.clone(),
            day,
            actual: book + if i == 9 { 200 } else { 0 },
            checked_at: day.at(19, 0, 0, 0),
        };
        repository::confirm_balance(&db, &check, book).unwrap();
    }
    db
}

#[test]
fn generated_account_detail_scopes_history_and_reuses_native_tasks() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    manager(&mut app)?;
    let child = json!({
        "format":1,
        "manifest":{"id":"account-contributor","name":"Account contributor","version":"1","api":"2","slots":["account-details"],"permissions":["read-portfolio","read-account-details"]},
        "script":r#"function handle({slot,api}) {
            if (!api.can('read-portfolio') || !api.can('read-account-details')) {
                return {views:[{slot,view:{type:'text',text:'Account contribution hidden'}}]};
            }
            if (api.event?.type === 'query-result' && api.event.query === 'account-detail') {
                return {views:[{slot,view:{type:'text',text:'Account contribution '+api.event.value.account.id}}]};
            }
            return {effect:{type:'query',id:'account',query:{type:'account-detail',id:api.scope.id,
                transactions:{offset:0,limit:1},checks:{offset:0,limit:1}}}};
        }"#,
        "contracts":[{"id":"view-1","type":"view","case":{"slot":"account-details","inputs":{"today":"2026-12-06","scope":{"type":"account","id":"资产:Sample"},"storage":{}},"expected":{"effect":{"type":"query","id":"account","query":{"type":"account-detail","id":"资产:Sample","transactions":{"offset":0,"limit":1},"checks":{"offset":0,"limit":1}}}}}}]}).to_string().into_bytes();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "account.nwx",
            "application/json",
            ImageData::new(child.clone()),
        )]
    });
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-account-contributor")?;
    app.press("text:Account contributor")?;
    app.press("text:Read current portfolio (account balances and holdings)")?;
    app.press("text:/^Read selected account details/")?;
    app.press("label:Back")?;
    choose_asset(&mut app)?;
    assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='asset-overview' AND permission='read-account-details'",[],|r|r.get::<_,bool>(0)).unwrap());
    app.press("Use as main page · Assets")?;
    app.press("text:Read current portfolio (account balances and holdings)")?;
    back_to_assets(&mut app)?;
    app.wait_for("text:CNY 1,493.00")?;
    app.scroll("text:账户", Points(400.0))?;
    app.press("Checking")?;
    // Without the additional grant the same semantic entry stays native.
    app.wait_for("Check balance")?;
    app.press("label:Back")?;
    manager(&mut app)?;
    choose_asset(&mut app)?;
    app.press("text:/^Read selected account details/")?;
    back_to_assets(&mut app)?;
    app.wait_for("Checking")?;
    app.press("Checking")?;
    app.wait_for("text:账户详情")?;
    app.wait_for("text:CNY 993.00")?;
    app.wait_for("text:Account contribution 资产:Checking")?;
    app.wait_for("text:余额核对历史")?;
    assert!(!app.shows("unrelated private note"));
    action(&mut app, "account-transactions-next")?;
    app.wait_for("Expense 01")?;
    action(&mut app, "account-checks-next")?;
    app.wait_for("Expense 01")?;
    action(&mut app, "account-checks-prev")?;
    action(&mut app, "account-check-correction-0")?;
    app.wait_for("id:task-header >> label:Revoke balance entry")?;
    app.press("Close")?;
    app.wait_for("text:账户详情")?;
    action(&mut app, "account-check-balance")?;
    app.wait_for("label:Actual balance")?;
    app.press("Cancel")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:账户详情")?;
    assert_eq!(repository::balance_checks(&db).unwrap().len(), 9);
    action(&mut app, "account-check-balance")?;
    app.wait_for("label:Actual balance")?;
    app.type_text("label:Actual balance", "1000")?;
    app.press("Review difference")?;
    assert_eq!(repository::balance_checks(&db).unwrap().len(), 9);
    app.press("Confirm balance")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:CNY 1,000.00")?;
    assert_eq!(repository::balance_checks(&db).unwrap().len(), 10);
    action(&mut app, "account-edit-account")?;
    app.wait_for("label:Account name")?;
    app.clear("label:Account name")?;
    app.type_text("label:Account name", "Travel checking")?;
    app.press("Save changes")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Account contribution 资产:Travel checking")?;
    app.wait_for("text:CNY 1,000.00")?;
    assert!(
        repository::accounts(&db)
            .unwrap()
            .contains(&Account::parse("资产:Travel checking").unwrap())
    );
    action(&mut app, "account-record")?;
    app.wait_for("label:Message")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Travel checking ")
    );
    app.press("label:Back")?;
    app.wait_for("text:Account contribution 资产:Travel checking")?;
    app.press("label:Back")?;
    app.wait_for("Travel checking")?;
    assert!(!app.shows("Account contribution 资产:Travel checking"));
    Ok(())
}
