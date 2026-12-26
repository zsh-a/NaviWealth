//! Unified conversation card review, local editing, and explicit atomic writes.
use crate::common;
use common::{provider::*, *};

#[test]
fn transfer_completion_excludes_its_source_and_view_reveals_a_multi_day_batch() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let mut transfer = money_record("20.00");
    transfer["money"]["kind"] = json!("transfer");
    transfer["money"]["account"] = Value::Null;
    transfer["money"]["category"] = Value::Null;
    transfer["money"]["payee"] = json!("");
    let weight = json!({"kind":"weight","day":today().0.yesterday().unwrap().to_string(),
        "trade":null,"balance":null,"price":null,"note":null,"evidence":[],"weight_kg":74.2,"money":null,"meal":null,"slot":null});
    let model = Provider::new(vec![propose(vec![transfer, weight])]);
    seed_accounts(
        dir.path(),
        &[
            (
                "资产:Cash",
                Some(navi_finance::account::AccountPurpose::Bank),
            ),
            (
                "资产:Bank",
                Some(navi_finance::account::AccountPurpose::Bank),
            ),
        ],
    );
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Records")?;
    app.wait_for("text:Meal")?;
    app.press_ready("text:Meal")?;
    app.press_ready("label:Personal Agent")?;
    // Keep this account/batch contract on the normal viewport. The compact
    // composer test below owns small-screen/IME coverage; simulating an IME
    // here leaves native sheet hit-test geometry stale during account picking.
    app.type_ready(
        "label:Message",
        "Transfer 20 yuan and yesterday's weight 74.2 kg",
    )?;
    app.press_ready("label:Send message")?;
    wait_card(&mut app)?;
    app.wait_for("Which account was used?")?;
    app.press_ready("label:From account, Choose account")?;
    app.press_ready("label:Cash, Bank account · CNY")?;
    app.wait_for("label:From account, Cash")?;
    app.press_ready("label:To account, Choose account")?;
    assert!(
        !app.shows("label:Cash, Bank account · CNY"),
        "transfer destination excludes its source"
    );
    app.press_ready("label:Bank, Bank account · CNY")?;
    app.wait_for("label:To account, Bank")?;
    app.press_ready("label:To account, Bank")?;
    app.press_ready("Swap accounts")?;
    app.press_ready("label:From account, Bank")?;
    app.press_ready("Swap accounts")?;
    app.press_ready("Confirm and save (2)")?;
    app.wait_for("Saved 2 records")?;
    app.press_ready("View")?;
    app.wait_for("text:74.2 kg")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let entries = navi_finance::repository::transactions(&db).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(entries[0].validate().is_ok());
    let balances = navi_finance::journal::balances(&entries);
    assert_eq!(
        balances[&navi_finance::account::Account::parse("资产:Cash").unwrap()],
        -2000
    );
    assert_eq!(
        balances[&navi_finance::account::Account::parse("资产:Bank").unwrap()],
        2000
    );
    assert_eq!(model.requests().len(), 1);
    Ok(())
}

#[test]
fn account_completion_is_local_durable_and_never_posts_before_confirmation() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let mut money = money_record("32.00");
    money["money"]["account"] = Value::Null;
    let model = Provider::new(vec![propose(vec![money])]);
    seed_accounts(
        dir.path(),
        &[
            (
                "资产:Cash",
                Some(navi_finance::account::AccountPurpose::Bank),
            ),
            (
                "资产:Card",
                Some(navi_finance::account::AccountPurpose::Bank),
            ),
        ],
    );
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "Lunch 32 yuan")?;
    app.press_ready("label:Send message")?;
    wait_card(&mut app)?;
    app.wait_for("Which account was used?")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch("CREATE TRIGGER reject_draft BEFORE UPDATE ON capture_drafts BEGIN SELECT RAISE(ABORT,'disk failure'); END;").unwrap();
    app.press_ready("label:Account, Choose account")?;
    app.press_ready("label:Cash, Bank account · CNY")?;
    app.wait_for("Could not save changes. Check device storage and try again.")?;
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    let body: String = db
        .query_row("SELECT body FROM capture_drafts", [], |r| r.get(0))
        .unwrap();
    let kept: naviwealth_app::features::capture::model::Draft =
        serde_json::from_str(&body).unwrap();
    let naviwealth_app::features::capture::model::Record::Money { draft, .. } = &kept.records[0]
    else {
        panic!("money draft");
    };
    assert!(
        draft.account.is_none(),
        "failed selection did not change the stored draft"
    );
    db.execute_batch("DROP TRIGGER reject_draft").unwrap();
    app.press_ready("label:Cash, Bank account · CNY")?;
    app.wait_for("label:Account, Cash")?;
    let before = records(dir.path(), "capture_drafts");
    // An account chosen while editing the amount stays local until Done.
    app.press_ready("Edit amount")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "41.00")?;
    app.press_ready("label:Account, Cash")?;
    app.press_ready("label:Card, Bank account · CNY")?;
    app.wait_for("label:Account, Card")?;
    app.press_ready("text:Cancel")?;
    app.wait_for("label:Account, Cash")?;
    assert_eq!(records(dir.path(), "capture_drafts"), before);
    app.press_ready("Edit amount")?;
    app.press_ready("text:Done editing")?;
    app.wait_for("Edit amount")?;
    assert_eq!(
        records(dir.path(), "capture_drafts"),
        before,
        "viewing the amount leaves its original source intact"
    );
    app.press_ready("Edit amount")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "35.05")?;
    app.press_ready("label:Account, Cash")?;
    app.press_ready("label:Card, Bank account · CNY")?;
    app.wait_for("label:Account, Card")?;
    app.press_ready("label:Date")?;
    app.press_ready("task-sheet >> text:Yesterday")?;
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("label:Date")?;
    app.press_ready("task-sheet >> text:Yesterday")?;
    app.press_ready("task-actions >> text:/^Choose /")?;
    app.press_ready("text:Done editing")?;
    app.wait_for("text:−¥35.05")?;
    assert!(app.screen().enabled("Confirm and save")?);
    app.press_ready("label:Back")?;
    assert_eq!(
        model.requests().len(),
        1,
        "account selection never calls AI"
    );
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    drop(app);

    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    // View must reveal the saved transaction even after a meal-only filter.
    app.press_ready("label:Records")?;
    app.wait_for("text:Meal")?;
    app.press_ready("text:Meal")?;
    app.wait_for("id:extension-action-record-review-0")?;
    app.press_ready("id:extension-action-record-review-0")?;
    app.wait_for("label:Account, Card")?;
    app.press_ready("Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    app.press_ready("View")?;
    app.wait_for("task-sheet >> text:Spending")?;
    app.wait_for("text:−¥35.05")?;
    let saved = navi_finance::repository::transactions(&db).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].at.date(), today().plus_days(-1).0);
    assert_eq!(model.requests().len(), 1);
    Ok(())
}

#[test]
fn same_named_debit_and_credit_require_an_explicit_funding_choice() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountPurpose},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (seed, _) = start_in(Some(dir.path()), account(true), None);
    drop(seed);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let credit = Account::parse("负债:Cash").unwrap();
    for name in ["资产:Cash", "负债:Cash"] {
        repository::create_account(&db, &Account::parse(name).unwrap()).unwrap();
    }
    for (name, purpose) in [
        ("资产:A broker", AccountPurpose::Brokerage),
        ("资产:Z wallet", AccountPurpose::Wallet),
    ] {
        let a = Account::parse(name).unwrap();
        repository::create_account(&db, &a).unwrap();
        repository::set_account_purpose(&db, &a, Some(purpose)).unwrap();
    }
    let model = Provider::new(vec![propose(vec![money_record("32.00")])]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "Lunch 32 yuan from Cash")?;
    app.press_ready("label:Send message")?;
    wait_card(&mut app)?;
    app.wait_for("label:Use this account · Cash · Asset account")?;
    assert!(!app.screen().enabled("text:/^Confirm and save/")?);
    app.press_ready("label:Account, Cash · Asset account")?;
    app.wait_for("label:Cash, Asset account · CNY")?;
    app.wait_for("label:Z wallet, Digital wallet · CNY")?;
    app.wait_for("label:A broker, Brokerage cash · CNY")?;
    let options = app.screen().layout_nodes();
    let option_top = |name: &str| {
        options
            .iter()
            .find(|n| {
                !n.hidden
                    && n.bounds.size.height.0 > 0.0
                    && n.text.as_ref().is_some_and(|v| v.text.text == name)
            })
            .unwrap()
            .bounds
            .origin
            .y
            .0
    };
    assert!(
        option_top("Z wallet") < option_top("A broker"),
        "expense options put daily spending accounts first"
    );
    app.press_ready("label:Cash, Liability account · CNY")?;
    app.press_ready("Confirm and save")?;
    app.wait_for("View")?;
    assert_eq!(
        repository::transactions(&db).unwrap()[0].amount_in(&credit),
        -3200
    );
    Ok(())
}

#[test]
fn inferred_funding_requires_a_tap_and_undo_reverts_the_whole_batch() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seed_accounts(dir.path(), &[("资产:Cash", None)]);
    let model = Provider::new(vec![propose(vec![money_record("32.00"), meal_record()])]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "Lunch was 32 yuan. I ate noodles.")?;
    app.press_ready("label:Send message")?;
    wait_card(&mut app)?;
    app.wait_for("label:Account · Inferred")?;
    let source = app
        .screen()
        .layout("label:Account · Inferred")?
        .unwrap()
        .bounds;
    let picker = app.screen().layout("label:Account, Cash")?.unwrap().bounds;
    assert!(
        source.origin.x.0 + source.size.width.0 <= picker.origin.x.0
            && (source.origin.y.0 - picker.origin.y.0).abs() <= 1.0,
        "source and picker should share a row without overlapping: {source:?} {picker:?}"
    );
    assert!(!app.screen().enabled("text:/^Confirm and save/")?);
    let approval = app
        .screen()
        .layout("label:Use this account · Cash")?
        .unwrap()
        .bounds;
    assert!(
        picker.origin.x.0 + picker.size.width.0 <= approval.origin.x.0
            && (picker.origin.y.0 - approval.origin.y.0).abs() <= 1.0
            && approval.size.height.0 >= 48.0
    );
    app.press_ready("label:Account · Inferred")?;
    app.press_ready("label:Use this account · Cash")?;
    app.wait_for("Confirm and save (2)")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    assert!(stored_meals(dir.path()).is_empty());
    app.press_ready("Confirm and save (2)")?;
    app.wait_for("Saved 2 records")?;
    assert_eq!(
        navi_finance::repository::transactions(&db).unwrap().len(),
        1
    );
    assert_eq!(stored_meals(dir.path()).len(), 1);
    db.execute_batch("CREATE TRIGGER reject_undo BEFORE DELETE ON meals BEGIN SELECT RAISE(ABORT,'disk failure'); END;").unwrap();
    app.press_ready("Undo")?;
    app.wait_for("text:/^Could not undo this save/")?;
    assert_eq!(stored_meals(dir.path()).len(), 1);
    assert_eq!(
        navi_finance::repository::transactions(&db).unwrap().len(),
        1
    );
    db.execute_batch("DROP TRIGGER reject_undo").unwrap();
    app.press_ready("text:Undo")?;
    app.wait_for("Save undone")?;
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    assert!(stored_meals(dir.path()).is_empty());
    assert_eq!(model.requests().len(), 1);
    Ok(())
}

#[test]
fn holding_balance_price_and_note_cards_share_one_review() -> Result<(), String> {
    use navi_finance::{
        account::Account,
        holdings::{self, Kind, Security, Trade, store},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (seed, _) = start_in(Some(dir.path()), account(true), None);
    drop(seed);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let day = today();
    let cash = Account::parse("资产:Cash").unwrap();
    repository::create_account(&db, &cash).unwrap();
    for account in ["负债:Cash", "资产/USD:Foreign", "资产:Closed"] {
        repository::create_account(&db, &Account::parse(account).unwrap()).unwrap();
    }
    let wallet = Account::parse("资产:Phone wallet").unwrap();
    repository::create_account(&db, &wallet).unwrap();
    repository::set_account_purpose(
        &db,
        &wallet,
        Some(navi_finance::account::AccountPurpose::Wallet),
    )
    .unwrap();
    repository::set_account_archived(&db, &Account::parse("资产:Closed").unwrap(), true).unwrap();
    let security = Security::new("fund", "Fund A").unwrap();
    let opening = Trade {
        id: "opening-fund".into(),
        security: security.id.clone(),
        at: day.0.yesterday().unwrap().at(12, 0, 0, 0),
        kind: Kind::Opening,
        quantity: 10 * holdings::SCALE,
        price: 4 * holdings::SCALE,
        amount: 0,
        fee: 0,
        cash: None,
    };
    store::add_trade(&db, Some(&security), &opening, day.0).unwrap();
    let row = |kind: &str, value: Value| {
        let mut r = json!({"kind":kind, "day":day.to_string(), "weight_kg":null,"money":null,"meal":null,
            "slot":null,"trade":null,"balance":null,"price":null,"note":null,"evidence":[]});
        r[kind] = value;
        r
    };
    let model = Provider::new(vec![propose(vec![
        row(
            "trade",
            json!({"security":"fund","currency":"CNY","kind":"buy","quantity":"2","unit_price":"4.25","amount":null,"fee":"0.10","cash":"资产:Cash"}),
        ),
        row("balance", json!({"account":"资产:Cash","actual":"91.40"})),
        row(
            "price",
            json!({"security":"fund","currency":"CNY","unit_price":"4.125005"}),
        ),
        row("note", json!("Stayed on budget")),
    ])]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "Bought two Fund A with Cash, then checked Cash at 91.40. Closing price 4.125005. Note: Stayed on budget.")?;
    app.press_ready("label:Send message")?;
    wait_card(&mut app)?;
    app.wait_for("Confirm and save (4)")?;
    app.press_ready("label:Settlement account, Cash · Asset account")?;
    for excluded in [
        "Cash, Liability account · CNY",
        "Foreign, Asset account · USD",
        "Phone wallet, Digital wallet · CNY",
        "Closed, Asset account · CNY",
    ] {
        assert!(!app.shows(&format!("label:{excluded}")));
    }
    app.press_ready("label:Cash, Asset account · CNY")?;
    app.press_ready("label:Account, Cash · Asset account")?;
    app.press_ready("label:Cash, Asset account · CNY")?;
    for label in [
        "text:Buy",
        "text:Balance check",
        "text:Manual price",
        "text:Review note",
        "text:¥4.125005",
    ] {
        app.wait_for(label)?;
    }
    assert_eq!(store::load(&db).unwrap().trades.len(), 1);
    assert!(repository::balance_checks(&db).unwrap().is_empty());
    press_thread_action(&mut app, "label:Edit review note")?;
    app.clear_ready("label:One sentence")?;
    app.type_ready("label:One sentence", "Skipped an impulse purchase")?;
    app.press_ready("text:Done editing")?;
    app.wait_for("text:Skipped an impulse purchase")?;
    app.press_ready("Confirm and save (4)")?;
    app.wait_for("Saved 4 records")?;
    let book = store::load(&db).unwrap();
    assert_eq!(book.trades.len(), 2);
    assert_eq!(book.quotes[0].price, 4_125_005);
    assert_eq!(repository::balance_checks(&db).unwrap().len(), 1);
    assert_eq!(
        db.query_row::<String, _, _>("SELECT text FROM review_notes", [], |r| r.get(0))
            .unwrap(),
        "Skipped an impulse purchase"
    );
    app.press_ready("Undo")?;
    app.wait_for("Save undone")?;
    assert_eq!(store::load(&db).unwrap().trades, vec![opening]);
    assert!(store::load(&db).unwrap().quotes.is_empty());
    assert!(repository::balance_checks(&db).unwrap().is_empty());
    assert_eq!(
        db.query_row::<i64, _, _>("SELECT COUNT(*) FROM review_notes", [], |r| r.get(0))
            .unwrap(),
        0
    );
    assert_eq!(model.requests().len(), 1);

    Ok(())
}

#[test]
fn batch_view_returns_to_both_records_and_opens_a_note_on_its_own_day() -> Result<(), String> {
    let saved_note = "label:/^Review note, Evening walk/";
    let saved_meal = "label:/^Meals · Beef noodle soup/";
    let day = today().plus_days(-7);
    let note = json!({"kind":"note","day":day.to_string(),"trade":null,"balance":null,"price":null,"note":"Evening walk","evidence":[],"weight_kg":null,"money":null,"meal":null,"slot":null});
    for records in [vec![note.clone(), meal_record()], vec![meal_record(), note]] {
        let model = Provider::new(vec![propose(records)]);
        let (mut app, _) = start(model.account(), None);
        app.press_ready("label:Personal Agent")?;
        app.type_ready("label:Message", "Lunch today and last week's walk")?;
        app.press_ready("label:Send message")?;
        wait_card(&mut app)?;
        app.press_ready("Confirm and save (2)")?;

        app.wait_for("View")?;
        app.press_ready("View")?;
        app.wait_for(saved_note)?;
        app.press_ready(saved_note)?;
        app.wait_for("Evening walk")?;
        app.press_ready("label:Back")?;
        app.wait_for(saved_meal)?;
        app.press_ready(saved_meal)?;
        app.wait_for("text:Nutrition")?;
        app.press_ready("task-sheet >> label:Close")?;
        app.wait_for(saved_meal)?;
        app.press_ready("label:Back")?; // return to conversation
        app.press_ready("label:Back")?;
        // Review opens on the note's own week, an older one than this week.
        app.press_ready("label:Review")?;
        assert!(!app.shows("This week is still in progress."));
        app.wait_for("Evening walk")?;
    }
    Ok(())
}

#[test]
fn natural_correction_shows_previous_values_and_saves_mixed_batch_atomically() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    seed_accounts(dir.path(), &[("资产:Cash", None)]);
    let weight = json!({"kind":"weight","day":today().to_string(),"weight_kg":74.2});
    let mut initial = money_record("31.50");
    initial["money"]["account"] = Value::Null;
    let model = Provider::new(vec![
        propose(vec![initial, meal_record(), weight.clone()]),
        Reply::Revise(proposal(vec![money_record("32.00"), meal_record(), weight])),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Lunch, noodles and today's weight")?;
    wait_card(&mut app)?;
    app.press_ready("id:draft-options")?;
    app.press_ready("text:Edit in chat")?;
    send(&mut app, "Use Cash; amount is 32 yuan")?;
    wait_card(&mut app)?;
    app.wait_for("text:−¥32.00")?;
    app.wait_for("text:Was −¥31.50")?;
    press_thread_action(&mut app, "label:Use this account · Cash")?;
    press_thread_action(&mut app, "Edit meal")?;
    app.clear_ready("label:Name")?;
    app.type_ready("label:Name", "Lunch noodles")?;
    let portion = "label:Beef noodle soup, Amount eaten";
    app.clear_ready(portion)?;
    app.type_ready(portion, "5001")?;
    app.press_ready("text:Done editing")?;
    app.wait_for("text:/Beef noodle soup · Enter/")?;
    app.clear_ready(portion)?;
    app.type_ready(portion, "185.5")?;
    app.press_ready("text:Done editing")?;
    app.press_ready("label:Edit weight")?;
    app.clear_ready("label:Weight")?;
    app.type_ready("label:Weight", "74.3")?;
    app.press_ready("text:Done editing")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute_batch("CREATE TRIGGER reject_meal BEFORE INSERT ON meals BEGIN SELECT RAISE(ABORT,'disk failure'); END;").unwrap();
    app.press_ready("text:/^Confirm and save/")?;
    settle();
    assert!(
        navi_finance::repository::transactions(&db)
            .unwrap()
            .is_empty()
    );
    assert!(stored_weights(dir.path()).is_empty());
    assert!(stored_meals(dir.path()).is_empty());
    assert_eq!(records(dir.path(), "capture_drafts").len(), 1);
    db.execute_batch("DROP TRIGGER reject_meal").unwrap();
    app.press_ready("text:/^Confirm and save/")?;
    app.wait_for("Saved 3 records")?;
    assert_eq!(stored_weights(dir.path()), [(today().to_string(), 74.3)]);
    let meals = stored_meals(dir.path());
    assert_eq!(meals[0]["title"], "Lunch noodles");
    assert_eq!(meals[0]["foods"][0]["grams"], 185.5);
    assert_eq!(
        navi_finance::repository::transactions(&db).unwrap().len(),
        1
    );
    assert_eq!(model.requests().len(), 2);
    Ok(())
}

#[test]
fn optional_refinement_can_be_skipped_without_fabricating_an_answer() -> Result<(), String> {
    let model = Provider::new(vec![
        Reply::Tool(
            "call-optional",
            "ask_user",
            json!({"questions":[{"id":"detail","text":"Any preparation detail to add?","reason":"","required":false,"options":[]}]}),
        ),
        propose(vec![meal_record()]),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "I ate a bowl of noodles")?;
    app.wait_for("Any preparation detail to add?")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("Continue")?;
    wait_card(&mut app)?;
    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[1].to_string().contains("Skip optional questions"));
    assert!(stored_meals(dir.path()).is_empty());
    Ok(())
}

#[test]
fn malformed_or_unknown_tool_calls_never_write_or_echo_private_fields() -> Result<(), String> {
    let bad = money_record("1.005");
    let mut malformed = proposal(vec![bad]);
    malformed["private_field"] = json!("secret_from_provider");
    let model = Provider::new(vec![
        Reply::Tool("bad-tool", "propose_record", malformed),
        Reply::Tool("unknown-tool", "save_records", json!({})),
        Reply::Text("No valid record was prepared."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Lunch was 32 yuan")?;
    app.wait_for("No valid record was prepared.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(!app.shows("text:/^Confirm and save/"));
    assert!(records(dir.path(), "capture_drafts").is_empty());
    assert!(stored_meals(dir.path()).is_empty());
    assert!(
        navi_finance::repository::transactions(
            &rusqlite::Connection::open(database_in(dir.path())).unwrap()
        )
        .unwrap()
        .is_empty()
    );
    assert!(
        !app.screen()
            .texts()
            .iter()
            .any(|s| s.contains("secret_from_provider"))
    );
    Ok(())
}

#[test]
fn ordinary_question_does_not_create_a_draft_or_navigate_away() -> Result<(), String> {
    let model = Provider::new(vec![Reply::Text("You can inspect saved accounts.")]);
    let (mut app, _) = start(model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "What do I own?")?;
    app.wait_for("You can inspect saved accounts.")?;
    app.wait_for("label:Message")?;
    assert!(!app.shows("text:/^Confirm and save/"));
    Ok(())
}

#[test]
fn unsent_four_photos_survive_reopen_without_a_model_request() -> Result<(), String> {
    use nsh_core::geometry::{Points, Size};
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(Vec::new());
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.set_viewport(Size::new(Points(320.0), Points(640.0)))?;
    app.press_ready("label:Personal Agent")?;
    attach_photo(&mut app)?;
    let rail = "id:composer-attachments";
    let single = app.screen().layout(rail)?.unwrap().bounds.size.height;
    app.press_ready("label:Remove photo")?;
    app.wait_for_gone("label:Remove photo", GONE)?;
    let bytes = photo();
    app.on_pick(move |pick| {
        let nsh_core::picker::Pick::Images(request) = pick else {
            panic!("image picker");
        };
        assert_eq!(request.limit, 4);
        assert_eq!(request.max_dimension, None);
        assert_eq!(request.quality, None);
        (0..4)
            .map(|i| {
                PickedFile::new(
                    format!("view-{i}.png"),
                    "image/png",
                    ImageData::new(bytes.clone()),
                )
            })
            .collect()
    });
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_until("four prepared images", GONE, |screen| {
        screen
            .count("label:Remove photo")
            .is_ok_and(|count| count == 4)
    })?;
    assert_eq!(
        app.screen().layout(rail)?.unwrap().bounds.size.height,
        single
    );
    app.press_ready("label:Back")?;
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    assert_eq!(app.screen().count("label:Remove photo")?, 4);
    assert!(model.requests().is_empty());
    assert!(stored_meals(dir.path()).is_empty());
    Ok(())
}

#[test]
fn an_image_that_cannot_be_kept_is_not_attached_or_sent() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = Provider::new(Vec::new());
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    let folder = database_in(dir.path()).parent().unwrap().join("photos-v1");
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    std::fs::write(&folder, b"not a directory").unwrap();
    app.press_ready("label:Personal Agent")?;
    picks_a_photo(&mut app);
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_for("Could not save changes. Check device storage and try again.")?;
    assert!(!app.shows("label:Remove photo"));
    assert!(model.requests().is_empty());
    assert!(
        records(dir.path(), "assistant_sessions")[0]["attachments"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    std::fs::remove_file(&folder).unwrap();
    attach_photo(&mut app)?;
    assert!(model.requests().is_empty());
    Ok(())
}

#[test]
fn meal_review_and_controls_fit_width_and_large_text() -> Result<(), String> {
    use nsh_core::{Points, Size};
    let mut meal = meal_record();
    let name = "手工番茄牛肉汤面（大份，加一份青菜和一颗溏心蛋）";
    meal["meal"]["foods"][0]["name"] = json!(name);
    let model = Provider::new(vec![propose(vec![meal])]);
    let (mut app, _) = start(model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "A bowl of noodles")?;
    wait_card(&mut app)?;
    for theme in [
        nsh_core::platform::ColorScheme::Light,
        nsh_core::platform::ColorScheme::Dark,
    ] {
        app.set_environment("theme", |e| e.color_scheme = theme)?;
        for (width, scale) in [(390.0, 1.0), (320.0, 1.0), (390.0, 1.35), (320.0, 1.3)] {
            app.set_viewport(Size::new(Points(width), Points(844.0)))?;
            app.set_environment("text", |e| e.font_scale = scale)?;
            let screen = app.screen();
            let food = screen.layout(&format!("text:{name}"))?.unwrap().bounds;
            let portion = screen.layout("text:480 g · 442 kcal")?.unwrap().bounds;
            assert!(
                portion.origin.y >= food.origin.y + food.size.height,
                "the portion should move below the long name: {food:?}, {portion:?}"
            );
            let sodium = screen.layout("text:/^Sodium .* mg$/")?.unwrap().bounds;
            for value in [portion, sodium] {
                assert!(
                    value.size.height.0 <= 23.0 * scale
                        && value.origin.x.0 + value.size.width.0 <= width,
                    "the full value and unit should fit on one line: {value:?}"
                );
            }
            app.press_ready("id:draft-options")?;
            for label in ["Edit in chat", "Confirm and save", "Discard draft"] {
                let nodes = app.screen().layout_nodes();
                let text = nodes
                    .iter()
                    .find(|n| !n.hidden && n.text.as_ref().is_some_and(|t| t.text.text == label))
                    .expect(label);
                assert!(
                    text.bounds.origin.x.0 >= 0.0
                        && text.bounds.origin.x.0 + text.bounds.size.width.0 <= width + 0.5
                );
            }
            app.back()?;
            app.wait_for_gone("id:draft-discard", GONE)?;
        }
    }
    Ok(())
}

#[test]
fn chinese_safe_diagnostic_fits_a_small_phone_with_large_text() -> Result<(), String> {
    use nsh_core::{
        Points, Size,
        platform::{Locale, LocaleSettings},
    };
    let model = Provider::new(vec![Reply::HttpError(401), Reply::HttpError(401)]);
    let (mut app, _) = start(model.account(), None);
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    let locale = Locale::parse("zh-CN").unwrap();
    app.set_environment("Chinese large text", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
        e.font_scale = 1.3;
    })?;
    app.press_ready("label:个人助理")?;
    app.type_ready("label:消息", "午餐面条")?;
    app.press_ready("label:发送消息")?;
    app.wait_for("text:/assistant_authentication/")?;
    let detail = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|n| {
            !n.hidden
                && n.text
                    .as_ref()
                    .is_some_and(|t| t.text.text.contains("assistant_authentication"))
        })
        .unwrap();
    assert!(
        detail.bounds.origin.x.0 >= 0.0
            && detail.bounds.origin.x.0 + detail.bounds.size.width.0 <= 360.0
    );
    app.press_ready("text:重试")?;
    app.wait_for("text:/assistant_authentication/")?;
    Ok(())
}

/// Follow-to-latest may already reveal a card action before a CI frame settles.
/// Move only if the actual action is outside the conversation viewport.
fn press_thread_action(app: &mut Headless, selector: &str) -> Result<(), String> {
    let viewport = "id:assistant-thread-scroll";
    app.wait_until(selector, GONE, |screen| {
        screen.layout(selector).is_ok_and(|layout| layout.is_some())
    })?;
    let screen = app.screen();
    if let (Some(viewport_bounds), Some(control)) =
        (screen.layout(viewport)?, screen.layout(selector)?)
    {
        let center = control.bounds.origin.y.0 + control.bounds.size.height.0 / 2.0;
        let top = viewport_bounds.bounds.origin.y.0;
        let bottom = top + viewport_bounds.bounds.size.height.0;
        if center < top || center > bottom || control.clipped {
            app.scroll(viewport, nsh_core::Points(center - (top + bottom) / 2.0))?;
        }
    }
    app.press_ready(selector)
}
