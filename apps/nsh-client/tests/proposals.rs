//! AI proposals replace the account form and the budget field: one sentence becomes
//! draft cards that save atomically on Confirm and save and undo together.
use crate::common;
use common::provider::*;
use common::*;

#[test]
fn an_account_and_a_budget_card_save_together_and_undo() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let row = |kind: &str, value: Value| {
        let mut r = json!({"kind":kind, "day":today().to_string(), "weight_kg":null,"money":null,"meal":null,
            "slot":null,"trade":null,"balance":null,"price":null,"note":null,"evidence":[]});
        r[kind] = value;
        r
    };
    let model = Provider::new(vec![propose(vec![
        row(
            "account",
            json!({"name":"HSBC One","purpose":"bank","currency":"HKD","opening":"1500.00"}),
        ),
        row("budget", json!({"monthly":"6000.00"})),
    ])]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    app.type_ready(
        "label:Message",
        "Open an HSBC One account with HK$1,500 and set my budget to 6000",
    )?;
    app.press_ready("label:Send message")?;
    wait_card(&mut app)?;
    app.wait_for("Confirm and save (2)")?;
    for label in [
        "text:New account",
        "text:HSBC One",
        "text:Monthly budget",
        "text:¥6,000.00",
    ] {
        app.wait_for(label)?;
    }
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let accounts = || navi_finance::repository::accounts(&db).unwrap();
    let hsbc = navi_finance::account::Account::parse("资产/HKD:HSBC One").unwrap();
    let before = accounts();
    assert!(
        !before.contains(&hsbc),
        "nothing is written before confirmation"
    );
    // A failed write leaves nothing behind and the card can be confirmed again.
    db.execute_batch("CREATE TRIGGER fail_open BEFORE INSERT ON finance_postings BEGIN SELECT RAISE(ABORT,'disk full'); END;").unwrap();
    app.press_ready("Confirm and save (2)")?;
    app.wait_for("Confirm and save (2)")?;
    assert_eq!(accounts(), before);
    db.execute_batch("DROP TRIGGER fail_open").unwrap();
    app.press_ready("Confirm and save (2)")?;
    app.wait_for("Saved 2 records")?;
    assert!(accounts().contains(&hsbc));
    let entries = navi_finance::repository::transactions(&db).unwrap();
    assert_eq!(
        navi_finance::journal::balance_on(&entries, &hsbc, today().0),
        150_000
    );
    app.press_ready("Undo")?;
    app.wait_for("Save undone")?;
    assert_eq!(accounts(), before);
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    assert_eq!(model.requests().len(), 1);
    Ok(())
}
