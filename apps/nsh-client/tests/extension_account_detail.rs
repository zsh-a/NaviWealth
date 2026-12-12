//! Real selected account-detail provider: exact history, native tasks and recovery.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, AccountPurpose, defaults},
    journal,
    repository::{self, BalanceCheck},
};

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()
}

fn choose_asset(app: &mut Headless) -> Result<(), String> {
    app.wait_for("id:extension-asset-overview")?;
    app.press_ready("text:资产概览")
}

fn back_to_assets(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Assets")
}

fn action(app: &mut Headless, action: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{action}");
    tab::press(app, "pane-assets", &selector)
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
        "manifest":{"id":"account-contributor","name":"Account contributor","version":"1","api":"3","slots":["account-details"],"permissions":["read-portfolio","read-account-details"]},
        "script":r#"import {element,text,append,insert,component,prop,bindProp} from "nsh:rt";
import {signal,effect} from "nsh";
import {Button} from "nsh/base";
import {NativePages} from "naviwealth/native";
function label(value){const node=element("text");append(node,text(value));return node;}
function button(title,onPress,accessibilityLabel=title){return component(Button,{onPress,accessibilityLabel,get children(){return label(title)}});}
function view(render){const root=element("view");insert(root,render);return root;}
function data(props){const source=signal(null);NativePages.data(props.extension,props.scope).then(value=>source.set(value));return ()=>source()?.().data;}
export function Contribution(props){
  const source=data(props),result=signal("");
  effect(()=>{const d=source();if(!d)return;
    if(!d.permissions.includes("read-portfolio")||!d.permissions.includes("read-account-details")){result.set("Account contribution hidden");return;}
    NativePages.query(props.extension,props.scope,{type:"account-detail",id:props.scope.id,transactions:{offset:0,limit:1},checks:{offset:0,limit:1}}).then(value=>result.set("Account contribution "+value.account.id),()=>result.set(""));
  });
  return view(()=>label(result()));
}"#}).to_string().into_bytes();
    pick_extension_source(&mut app, "account.nshpkg", &child);
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-account-contributor")?;
    app.press_ready("text:Account contributor")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read current portfolio (account balances and holdings)")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Read selected account details/")?;
    app.press_ready("label:Back")?;
    choose_asset(&mut app)?;
    assert!(db.query_row("SELECT granted FROM ext_grants WHERE ext='asset-overview' AND permission='read-account-details'",[],|r|r.get::<_,bool>(0)).unwrap());
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Read selected account details/")?;
    back_to_assets(&mut app)?;
    app.wait_for("label:CNY 1,493.00")?;
    action(&mut app, "account-0")?;
    // A revoked scope cannot expose the old native details as a bypass.
    app.wait_for("id:provider-unavailable")?;
    assert!(!app.shows("id:extension-action-account-edit-account"));
    app.press_ready("label:Back")?;
    manager(&mut app)?;
    choose_asset(&mut app)?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Read selected account details/")?;
    back_to_assets(&mut app)?;
    app.wait_for("Checking")?;
    action(&mut app, "account-0")?;
    app.wait_for("id:native-assets-account")?;
    assert!(app.screen().layout_nodes().iter().any(|node| {
        node.test_id.as_deref() == Some("page-title")
            && node
                .text
                .as_ref()
                .is_some_and(|text| text.text.text == "Checking")
    }));
    app.wait_for("label:CNY 993.00")?;
    app.wait_for("id:trend-inspector")?;
    app.wait_for("text:vs 30 days ago")?;
    app.wait_for("text:Account contribution 资产:Checking")?;
    app.wait_for("text:Balance check history")?;
    assert!(!app.shows("unrelated private note"));
    // Scroll the real feature-page list; older transactions append without
    // replacing the first rows. The collapsed checks list stays independent.
    app.wait_for("id:account-transactions")?;
    for _ in 0..8 {
        if app.shows("Expense 01") {
            break;
        }
        app.scroll("id:account-transactions", nsh_core::geometry::Points(400.0))?;
    }
    app.wait_for("Expense 01")?;
    app.wait_for("Expense 09")?;
    assert!(
        !app.screen()
            .matches("id:extension-action-account-checks-more")?
    );
    action(&mut app, "account-checks-toggle")?;
    action(&mut app, "account-checks-more")?;
    app.wait_for("Expense 01")?;
    app.wait_for("Expense 09")?;
    assert!(
        !app.screen()
            .matches("id:extension-action-account-checks-prev")?
    );
    action(&mut app, "account-check-correction-0")?;
    app.wait_for("id:task-body-scroll >> label:Revoke balance entry")?;
    app.press_ready("Close")?;
    app.wait_for("id:native-assets-account")?;
    action(&mut app, "account-check-balance")?;
    app.wait_for("label:Actual balance")?;
    app.press_ready("Cancel")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:native-assets-account")?;
    assert_eq!(repository::balance_checks(&db).unwrap().len(), 9);
    action(&mut app, "account-check-balance")?;
    app.wait_for("label:Actual balance")?;
    app.type_ready("label:Actual balance", "1000")?;
    app.press_ready("Review difference")?;
    assert_eq!(repository::balance_checks(&db).unwrap().len(), 9);
    app.press_ready("Confirm balance")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:CNY 1,000.00")?;
    assert_eq!(repository::balance_checks(&db).unwrap().len(), 10);
    action(&mut app, "account-edit-account")?;
    app.wait_for("label:Account name")?;
    app.clear_ready("label:Account name")?;
    app.type_ready("label:Account name", "Travel checking")?;
    app.press_ready("Save changes")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Account contribution 资产:Travel checking")?;
    assert!(app.screen().layout_nodes().iter().any(|node| {
        node.test_id.as_deref() == Some("page-title")
            && node
                .text
                .as_ref()
                .is_some_and(|text| text.text.text == "Travel checking")
    }));
    app.wait_for("label:CNY 1,000.00")?;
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
    app.press_ready("label:Back")?;
    app.wait_for("text:Account contribution 资产:Travel checking")?;
    app.press_ready("label:Back")?;
    app.wait_for("Travel checking")?;
    assert!(!app.shows("Account contribution 资产:Travel checking"));
    Ok(())
}
