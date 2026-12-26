//! Account and budget proposals: parsed like every record, written in the batch's one
//! transaction, and undone together.
use super::*;
use crate::features::capture::{model, model::Status, workflow as capture};
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use serde_json::json;

fn parse(records: serde_json::Value) -> Result<Vec<Record>, &'static str> {
    model::parse_records(&records)
}

#[test]
fn account_and_budget_payloads_parse_exactly_and_reject_guesses() {
    let day = "2026-12-01";
    let records = parse(json!([
        {"kind":"account","day":day,"account":{"name":"招商信用卡","purpose":"credit","currency":"CNY","opening":"1200.50"}},
        {"kind":"budget","day":day,"budget":{"monthly":"6000"}}
    ]))
    .unwrap();
    let Record::Account {
        account,
        purpose,
        opening,
        ..
    } = &records[0]
    else {
        panic!("account record");
    };
    assert_eq!(
        account.kind(),
        navi_finance::account::AccountKind::Liabilities
    );
    assert_eq!(*purpose, navi_finance::account::AccountPurpose::Credit);
    assert_eq!(
        *opening,
        Some(-120_050),
        "debt owed is a negative book value"
    );
    assert!(matches!(
        records[1],
        Record::Budget {
            monthly: Some(600_000),
            ..
        }
    ));
    let account = |name: &str, purpose: &str, opening: serde_json::Value| json!({"kind":"account","day":day,"account":{"name":name,"purpose":purpose,"currency":"USD","opening":opening}});
    assert!(parse(json!([account("IBKR", "brokerage", json!(null))])).is_ok());
    for bad in [
        account("", "bank", json!(null)),
        account("A:B", "bank", json!(null)),
        account("Bank", "savings", json!(null)),
        account("Bank", "bank", json!("1.234")),
        account("Bank", "bank", json!(12)),
    ] {
        assert!(parse(json!([bad.clone()])).is_err(), "{bad}");
    }
    assert!(
        parse(json!([
            account("Bank", "bank", json!(null)),
            account("bank", "cash", json!(null))
        ]))
        .is_err(),
        "one account record per name"
    );
    for monthly in [json!("0"), json!("-1"), json!("6000.001"), json!(6000)] {
        let bad = json!({"kind":"budget","day":day,"budget":{"monthly":monthly}});
        assert!(parse(json!([bad])).is_err());
    }
    let cleared = parse(json!([{"kind":"budget","day":day,"budget":{"monthly":null}}])).unwrap();
    assert!(matches!(cleared[0], Record::Budget { monthly: None, .. }));
    let mixed = json!({"kind":"budget","day":day,"budget":{"monthly":"1"},"note":"x"});
    assert!(parse(json!([mixed])).is_err());
}

fn exercise() -> Result<(), String> {
    db::open()?;
    finance::load()?;
    let day = clock::today().to_string();
    finance::set_monthly_budget(Some(300_000))?;
    let mut draft = capture::new();
    draft.input = "New HSBC account with HKD 500 and a 5000 budget".into();
    draft.transcript.push(model::Turn::Owner {
        text: draft.input.clone(),
        images: Vec::new(),
    });
    draft.records = parse(json!([
        {"kind":"budget","day":day,"budget":{"monthly":"5000.00"}},
        {"kind":"account","day":day,"account":{"name":"HSBC","purpose":"bank","currency":"HKD","opening":"500.00"}}
    ]))
    .map_err(|_| "parse")?;
    draft.status = Status::Ready;
    draft.model = "test".into();
    capture::put(draft.clone())?;
    if !capture::ready(&draft) {
        return Err("draft should be ready".into());
    }
    // A late failure must roll back the budget and leave the proposal usable.
    db::with(|c| c.execute_batch("CREATE TRIGGER reject_account BEFORE INSERT ON finance_accounts BEGIN SELECT RAISE(ABORT,'rejected'); END;")).unwrap().unwrap();
    assert!(capture::confirm_review(&draft).is_err());
    db::with(|c| {
        assert_eq!(repository::monthly_budget(c).unwrap(), Some(300_000));
        c.execute_batch("DROP TRIGGER reject_account").unwrap();
    });
    let receipt = capture::confirm_review(&draft)?;
    let hsbc = Account::parse("资产/HKD:HSBC").map_err(|e| e.to_string())?;
    if !finance::accounts_snapshot().contains(&hsbc)
        || finance::account_purpose(&hsbc) != Some(navi_finance::account::AccountPurpose::Bank)
    {
        return Err("account not created with its purpose".into());
    }
    let balance = navi_finance::journal::balance_on(
        finance::transactions_snapshot().iter(),
        &hsbc,
        clock::today().0,
    );
    if balance != 50_000 {
        return Err(format!("opening balance {balance}"));
    }
    if finance::monthly_budget() != Some(500_000) {
        return Err("budget not applied".into());
    }
    // The same name again is blocked before saving.
    let mut again = capture::new();
    again.records = parse(json!([
        {"kind":"account","day":day,"account":{"name":"hsbc","purpose":"cash","currency":"CNY","opening":null}}
    ]))
    .map_err(|_| "parse")?;
    again.status = Status::Ready;
    if record_issue(&again, 0) != Some(CaptureIssue::ExistingAccount) {
        return Err("duplicate name not flagged".into());
    }
    finance::set_monthly_budget(Some(400_000))?;
    assert!(undo(&receipt).is_err());
    assert!(finance::accounts_snapshot().contains(&hsbc));
    finance::set_monthly_budget(Some(500_000))?;
    undo(&receipt)?;
    if finance::accounts_snapshot().contains(&hsbc)
        || finance::transactions_snapshot()
            .iter()
            .any(|t| t.postings.iter().any(|p| p.account == hsbc))
    {
        return Err("undo left the account".into());
    }
    if finance::monthly_budget() != Some(300_000) {
        return Err("undo did not restore the budget".into());
    }
    Ok(())
}

#[component]
fn ProposalProbe() -> impl IntoElement {
    let result = signal(String::from("ready"));
    view().child(text(move || result.get())).child(
        text("exercise")
            .on_press(move || result.set(exercise().err().unwrap_or_else(|| "passed".into()))),
    )
}

#[test]
fn account_and_budget_commit_and_undo_as_one_batch() {
    let mut app = Headless::start(EngineConfig::new(Root::of::<ProposalProbe>())).unwrap();
    app.wait_for("ready").unwrap();
    app.press("exercise").unwrap();
    app.wait_for("passed").unwrap();
}
