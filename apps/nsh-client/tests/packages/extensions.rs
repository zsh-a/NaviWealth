//! Native extensions on NSH: the installed 固定收付 runs over a grant-filtered
//! ledger projection and contributes a Today card; a revoked grant
//! (persisted) keeps it away.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, defaults},
    currency::Currency,
    journal, repository,
};

fn confirmed_plans(db: &rusqlite::Connection, items: &[(&str, &str, i64, String)]) {
    let mut plans = json!({});
    for (i, (name, account, minor, due)) in items.iter().enumerate() {
        plans[format!("bill-{i}")] = json!({
            "name": name, "payee": name, "account": account, "minor": minor,
            "cycle": 1, "due": due, "anchor": due[8..].parse::<u8>().unwrap(), "state": "active",
        });
    }
    db.execute(
        "INSERT OR REPLACE INTO ext_storage(ext,body) VALUES('subs',?1)",
        [json!({"plans":plans,"pinToday":true}).to_string()],
    )
    .unwrap();
}

/// Four recurring payments, one-off spending and a foreign-currency control.
fn seed_subscriptions(dir: &std::path::Path, confirmed: bool) {
    install_optional_fixtures(dir, &[OptionalFixture::Subscriptions]);
    let db = rusqlite::Connection::open(database_in(dir)).unwrap();
    let card = Account::parse("资产:Checking").unwrap();
    let mut n = 0;
    let mut spend = |days_ago: i32, payee: &str, minor: i64| {
        n += 1;
        let entry = journal::Entry {
            id: format!("seed-{n}"),
            at: today().plus_days(-days_ago).0.at(9, 0, 0, 0),
            payee: payee.into(),
            note: String::new(),
            source: journal::Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(entry, &card, &defaults::other_expense(), minor).unwrap(),
        )
        .unwrap();
    };
    let charges = [
        ("健身房月卡", 19900),
        ("Apple Music", 1100),
        ("iCloud+ 200GB", 2100),
        ("网易云音乐", 1500),
    ];
    if confirmed {
        let plans = charges.map(|(name, minor)| {
            (
                name,
                "资产:Checking",
                minor,
                today().plus_days(10).to_string(),
            )
        });
        confirmed_plans(&db, &plans);
    }
    for (payee, minor) in charges {
        spend(61, payee, minor);
        spend(31, payee, minor);
    }
    spend(1, "健身房月卡", 19900);
    spend(20, "盒马鲜生", 15630);
    spend(12, "盒马鲜生", 8820);
    // The extension reads CNY only. Repeated USD expenses must not
    // become fictitious yuan subscription charges.
    for days in [61, 31] {
        let entry = journal::Entry {
            id: format!("foreign-{days}"),
            at: today().plus_days(-days).0.at(9, 0, 0, 0),
            payee: "Foreign subscription".into(),
            note: String::new(),
            source: journal::Source::Manual,
        };
        repository::save(
            &db,
            &journal::spend(
                entry,
                &card.in_currency(Currency::USD),
                &defaults::other_expense().in_currency(Currency::USD),
                1200,
            )
            .unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn the_subscription_extension_contributes_a_today_card() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    seed_subscriptions(dir.path(), false);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:Recurring payments")?;
    app.wait_for("text:Pending: 4")?;
    assert!(!app.shows("text:¥246.00"));
    common::tab::press(
        &mut app,
        "pane-today",
        "id:extension-action-subscription-page",
    )?;
    app.wait_for("text:Plans")?;
    app.wait_for("text:−¥199.00")?;
    assert!(!app.shows("text:Monthly average"));
    app.press_ready("text:健身房月卡")?;
    app.press_ready("id:extension-action-save-plan")?;
    app.wait_for_gone("id:plan-editor", GONE)?;
    app.wait_for("text:¥199.00")?;
    app.wait_for("text:¥2,388.00 per year · Expenses: 1")?;
    app.press_ready("text:健身房月卡")?;
    let save = "id:extension-action-save-plan";
    app.wait_for(save)?;
    assert!(!app.screen().enabled(save)?);
    app.clear_ready("label:Charge amount")?;
    app.type_ready("label:Charge amount", "199.001")?;
    app.wait_for("text:Enter a positive CNY amount with up to two decimals.")?;
    assert!(!app.screen().enabled(save)?);
    app.clear_ready("label:Charge amount")?;
    app.type_ready("label:Charge amount", "199")?;
    app.wait_for_gone(
        "text:Enter a positive CNY amount with up to two decimals.",
        GONE,
    )?;
    assert!(!app.screen().enabled(save)?);
    app.press_ready("id:extension-action-pause")?;
    app.wait_for_gone("id:plan-editor", GONE)?;
    app.wait_for_gone("text:Monthly average", GONE)?;
    app.press_ready("id:extension-action-plans-inactive")?;
    app.press_ready("text:健身房月卡")?;
    app.press_ready("id:extension-action-save-plan")?;
    app.wait_for_gone("id:plan-editor", GONE)?;
    app.wait_for("text:¥199.00")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Pending: 3")?;
    assert!(!app.shows("text:¥199.00"));
    Ok(())
}

#[test]
fn all_detected_subscriptions_are_available_beyond_the_old_24_row_cutoff() -> Result<(), String> {
    use nsh_core::geometry::Points;
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Subscriptions]);
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let card = Account::parse("资产:Subscription list").unwrap();
    for index in 1..=27 {
        for days_ago in [31, 1] {
            let entry = journal::Entry {
                id: format!("long-subs-{index}-{days_ago}"),
                at: today().plus_days(-days_ago).0.at(9, 0, 0, 0),
                payee: format!("Subscription {index:02}"),
                note: String::new(),
                source: journal::Source::Manual,
            };
            repository::save(
                &db,
                &journal::spend(entry, &card, &defaults::other_expense(), index * 100).unwrap(),
            )
            .unwrap();
        }
    }
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:Pending: 27")?;
    common::tab::press(
        &mut app,
        "pane-today",
        "id:extension-action-subscription-page",
    )?;
    app.wait_for("Subscription 27")?;
    let plans = |app: &Headless| {
        app.screen()
            .layout_nodes()
            .iter()
            .filter(|node| {
                node.test_id
                    .as_deref()
                    .is_some_and(|id| id.starts_with("extension-action-plan-bill-"))
            })
            .map(|node| node.id)
            .collect::<Vec<_>>()
    };
    let initial = plans(&app);
    assert_eq!(initial.len(), 12);
    let more = "id:extension-action-more";
    for _ in 0..6 {
        if app.screen().press_target(more)?.is_some() {
            break;
        }
        app.scroll("text:Plans", Points(380.0))?;
    }
    app.press_ready(more)?;
    app.wait_for("Subscription 05")?;
    let expanded = plans(&app);
    assert_eq!(expanded.len(), 24);
    assert!(expanded.starts_with(&initial));

    app.press_ready("id:extension-toolbar-settings")?;
    app.wait_for("id:payment-settings")?;
    app.press_ready("id:extension-action-d7")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    app.wait_until("saved reminder", GONE, |_| {
        db.query_row(
            "SELECT json_extract(body, '$.leadDays') FROM ext_storage WHERE ext='subs'",
            [],
            |row| row.get::<_, String>(0),
        )
        .is_ok_and(|value| value == "d7")
    })?;
    app.back()?;
    app.wait_for_gone("id:payment-settings", GONE)?;
    assert_eq!(plans(&app), expanded);
    // The lowest-priced rows become visible when scrolling, not only in the count.
    assert!(!app.screen().matches("text:/显示前 24 项/")?);
    for _ in 0..16 {
        if app
            .screen()
            .press_target("id:extension-action-more")?
            .is_some()
        {
            app.press_ready("id:extension-action-more")?;
        }
        if app
            .screen()
            .layout("Subscription 01")?
            .is_some_and(|row| !row.clipped)
        {
            break;
        }
        if app.scroll("text:Plans", Points(380.0)).is_err() {
            break;
        }
    }
    assert!(
        app.screen()
            .layout("Subscription 01")?
            .is_some_and(|row| !row.clipped)
    );
    Ok(())
}

fn open_cash_forecast(dir: &Path) -> Result<Headless, String> {
    let (mut app, _) = start_in(Some(dir), Vec::new(), None);
    app.press_ready("label:Assets")?;
    common::tab::press(&mut app, "pane-assets", "id:extension-action-liquid-cash")?;
    common::tab::press(&mut app, "pane-assets", "id:extension-action-open-forecast")?;
    app.wait_for("id:native-assets-forecast")?;
    Ok(app)
}

#[test]
fn a_shared_shortfall_dismisses_only_its_occurrence_and_revocation_removes_the_plan()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Subscriptions]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let bank = Account::parse("资产:Salary card").unwrap();
    let entry = journal::Entry {
        id: "opening".into(),
        at: today().plus_days(-1).0.at(9, 0, 0, 0),
        payee: String::new(),
        note: String::new(),
        source: journal::Source::Manual,
    };
    repository::save(&db, &journal::opening(entry, &bank, 5000).unwrap()).unwrap();
    let due = today().plus_days(2).to_string();
    confirmed_plans(&db, &[("Rent", bank.as_str(), 9000, due)]);
    let grant = |enabled: bool| {
        assert_eq!(
            db.execute(
                "UPDATE ext_grants SET granted=?1 WHERE ext='subs' AND permission='publish-cash-plans'",
                [enabled],
            ).unwrap(),
            1
        );
    };
    grant(true);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:Rent · ¥40.00 short")?;
    assert!(!app.shows("text:Rent due in 2 days"));
    common::tab::press(&mut app, "pane-today", "label:Dismiss")?;
    assert_eq!(
        db.query_row(
            "SELECT count(DISTINCT ext) FROM ext_dismissals WHERE ext IN ('asset-overview','subs')",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    drop(app);

    let mut app = open_cash_forecast(dir.path())?;
    app.wait_for("text:Manage recurring payments")?;
    app.wait_for("id:extension-action-flow-gap")?;
    app.press_ready("id:extension-action-flow-fixed")?;
    app.wait_for("text:Plans")?;
    app.wait_for("text:Rent")?;
    drop(app);
    grant(false);
    let mut app = open_cash_forecast(dir.path())?;
    app.wait_for("text:Allow recurring payments in forecasts")?;
    app.wait_for("id:forecast-amount >> text:¥50.00")?;
    assert!(!app.shows("id:extension-action-flow-gap"));
    assert!(!app.shows("id:extension-action-flow-event-0"));
    Ok(())
}

#[test]
fn asking_about_a_forecast_previews_one_expense_without_editing_the_plan() -> Result<(), String> {
    use common::provider::{Provider, Reply};
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Subscriptions]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let bank = Account::parse("资产:Daily").unwrap();
    let entry = journal::Entry {
        id: "opening".into(),
        at: today().plus_days(-1).0.at(12, 0, 0, 0),
        payee: String::new(),
        note: String::new(),
        source: journal::Source::Manual,
    };
    repository::save(&db, &journal::opening(entry, &bank, 200_000).unwrap()).unwrap();
    let day = today().plus_days(3).to_string();
    confirmed_plans(&db, &[("Rent", bank.as_str(), 250_000, day.clone())]);
    db.execute(
        "UPDATE ext_grants SET granted=1 WHERE ext='subs' AND permission='publish-cash-plans'",
        [],
    )
    .unwrap();
    let provider = Provider::new(vec![
        Reply::Tool(
            "baseline",
            "summarize_finances",
            json!({"use_selection":true}),
        ),
        Reply::Tool(
            "trial",
            "summarize_finances",
            json!({"use_selection":true,"expense_change":{"day":day,"name":"Rent","delta":"-500.00"}}),
        ),
        Reply::Text("Scenario verified."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Assets")?;
    common::tab::press(&mut app, "pane-assets", "id:extension-action-liquid-cash")?;
    common::tab::press(&mut app, "pane-assets", "id:extension-action-open-forecast")?;
    app.press_ready("id:extension-action-flow-gap")?;
    app.press_ready("id:extension-action-ask-forecast")?;
    app.wait_for("label:Message")?;
    let prompt = app.screen().input_text("label:Message")?.unwrap();
    assert!(prompt.contains("Daily") && prompt.contains(&day));
    assert!(provider.requests().is_empty());
    app.type_ready("label:Message", " What if Rent costs 500 less?")?;
    app.press_ready("label:Send message")?;
    app.wait_for("Scenario verified.")?;
    let requests = provider.requests();
    let facts = |call: &str| -> Value {
        let response = requests.last().unwrap()["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["tool_call_id"] == call)
            .unwrap();
        serde_json::from_str::<Value>(response["content"].as_str().unwrap()).unwrap()["facts"]
            .clone()
    };
    let base = facts("baseline");
    assert_eq!(base["selected_day"], day);
    assert_eq!(base["balances"]["before_selected_day"], "200000");
    assert_eq!(base["balances"]["first_gap"]["minor"], "-50000");
    assert_eq!(base["selected_day_items"][0]["name"], "Rent");
    assert_eq!(base["outflow"], "250000");
    let result = facts("trial");
    assert_eq!(result["simulation"]["balances"]["selected_day_close"], "0");
    assert!(result["simulation"]["balances"]["first_gap"].is_null());
    assert_eq!(repository::transactions(&db).unwrap().len(), 1);
    assert_eq!(
        db.query_row(
            "SELECT json_extract(body, '$.plans.bill-0.minor') FROM ext_storage WHERE ext='subs'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        250_000
    );
    Ok(())
}

#[test]
fn forecast_keeps_the_wallet_and_opens_a_payment_beyond_the_first_page() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Subscriptions]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let bank = Account::parse("资产:Z Bank").unwrap();
    let other = Account::parse("资产:A Wallet").unwrap();
    for (account, minor) in [(&bank, 10_000), (&other, 5500)] {
        let entry = journal::Entry {
            id: account.name().into(),
            at: today().plus_days(-1).0.at(9, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source: journal::Source::Manual,
        };
        repository::save(&db, &journal::opening(entry, account, minor).unwrap()).unwrap();
    }
    db.execute(
        "UPDATE ext_grants SET granted=1 WHERE ext='subs' AND permission='publish-cash-plans'",
        [],
    )
    .unwrap();
    let due = today().plus_days(10).to_string();
    let mut plans = ["A", "B", "C", "D", "E", "F", "G", "H"]
        .map(|name| (name, bank.as_str(), 100, today().plus_days(4).to_string()))
        .to_vec();
    plans.push((
        "Other",
        other.as_str(),
        200,
        today().plus_days(3).to_string(),
    ));
    plans.push(("Rent", bank.as_str(), 12_000, due.clone()));
    confirmed_plans(&db, &plans);
    let mut app = open_cash_forecast(dir.path())?;
    app.wait_for("id:extension-action-flow-choose >> text:Z Bank")?;
    app.wait_for("id:forecast-amount >> text:−¥28.00")?;
    // With no 7-day shortfall the default would be A Wallet. Keep Z Bank.
    app.press_ready("id:extension-control-flow-days-7")?;
    app.wait_for("id:forecast-amount >> text:¥92.00")?;
    app.wait_for("id:extension-action-flow-choose >> text:Z Bank")?;
    app.press_ready("id:extension-control-flow-days-30")?;
    app.wait_for("id:forecast-amount >> text:−¥28.00")?;
    app.press_ready("id:extension-action-flow-gap")?;
    app.wait_for("id:extension-action-flow-event-0 >> text:Rent")?;
    assert!(!app.shows("id:extension-action-flow-event-1"));
    app.press_ready("id:extension-action-flow-event-0")?;
    app.wait_for("id:plan-editor")?;
    app.press_ready("id:extension-action-adjust-once")?;
    app.type_ready("label:This payment", "80")?;
    app.press_ready("id:extension-action-save-plan")?;
    app.wait_for_gone("id:plan-editor", GONE)?;
    app.wait_for("id:forecast-amount >> text:¥12.00")?;
    let plans: String = db
        .query_row("SELECT body FROM ext_storage WHERE ext='subs'", [], |r| {
            r.get(0)
        })
        .unwrap();
    let plan = &serde_json::from_str::<serde_json::Value>(&plans).unwrap()["plans"]["bill-9"];
    assert_eq!(plan["once"], json!({"day":due,"minor":8000}));
    assert_eq!(plan["minor"], 12_000);
    assert_eq!(repository::transactions(&db).unwrap().len(), 2);
    Ok(())
}

#[test]
fn salary_moves_from_the_schedule_to_the_ledger_once_and_returns_on_undo() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Subscriptions]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let bank = Account::parse("资产:Bank").unwrap();
    let entry = |id: &str, day: Day| journal::Entry {
        id: id.into(),
        at: day.0.at(8, 0, 0, 0),
        payee: "Payroll".into(),
        note: String::new(),
        source: journal::Source::Manual,
    };
    let opening = journal::opening(entry("opening", today().plus_days(-1)), &bank, 5000).unwrap();
    repository::save(&db, &opening).unwrap();
    db.execute(
        "UPDATE ext_grants SET granted=1 WHERE ext='subs' AND permission='publish-cash-plans'",
        [],
    )
    .unwrap();
    let due = today().plus_days(1).0;
    let plan = json!({
        "name":"Payroll", "kind":"income", "payee":null, "account":bank.as_str(),
        "minor":9000, "due":due.to_string(), "anchor":due.day(), "cycle":3, "state":"active"
    });
    db.execute(
        "INSERT INTO ext_storage(ext,body) VALUES('subs',?1)",
        [json!({"plans":{"bill-pay":plan}}).to_string()],
    )
    .unwrap();

    let check = |scheduled: bool| -> Result<(), String> {
        let mut app = open_cash_forecast(dir.path())?;
        app.wait_for("text:Manage recurring payments")?;
        app.wait_for("id:forecast-amount >> text:¥140.00")?;
        if scheduled {
            app.wait_for("id:extension-action-flow-event-0 >> text:Payroll")?;
            app.wait_for("id:extension-action-flow-start >> text:¥50.00")?;
        } else {
            app.wait_for("text:No payments scheduled for this period.")?;
            assert!(!app.shows("id:extension-action-flow-event-0"));
        }
        Ok(())
    };
    check(true)?;
    let salary = journal::receive(
        entry("salary", today()),
        &bank,
        &defaults::other_income(),
        9000,
    )
    .unwrap();
    repository::save(&db, &salary).unwrap();
    check(false)?;
    repository::remove_confirmed(&db, &salary).unwrap();
    check(true)
}

#[test]
fn subscription_reminders_are_owner_dismissed_and_account_sections_use_exact_postings()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Subscriptions]);
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let due = today().0.checked_add(jiff::Span::new().days(2)).unwrap();
    let card = Account::parse("资产:Renewal card").unwrap();
    let other = Account::parse("资产:Other card").unwrap();
    for (account, payee, minor) in [
        (&card, "Scoped renewal", 3200),
        (&other, "Other subscription", 1200),
    ] {
        for months in [1, 2] {
            let expected = if payee == "Scoped renewal" {
                due
            } else {
                due.checked_add(jiff::Span::new().days(6)).unwrap()
            };
            let day = expected
                .checked_sub(jiff::Span::new().months(months))
                .unwrap();
            let entry = journal::Entry {
                id: format!("{payee}-{months}"),
                at: day.at(9, 0, 0, 0),
                payee: payee.into(),
                note: String::new(),
                source: journal::Source::Manual,
            };
            repository::save(
                &db,
                &journal::spend(entry, account, &defaults::other_expense(), minor).unwrap(),
            )
            .unwrap();
        }
    }
    confirmed_plans(
        &db,
        &[
            ("Scoped renewal", "资产:Renewal card", 3200, due.to_string()),
            (
                "Other subscription",
                "资产:Other card",
                1200,
                today().plus_days(8).to_string(),
            ),
        ],
    );
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:¥44.00")?;
    app.wait_for("text:Scoped renewal due in 2 days")?;
    common::tab::press(&mut app, "pane-today", "label:Dismiss")?;
    // Dismissal persists in a host-owned table.
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_dismissals WHERE ext='subs'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert!(!app.shows("text:Scoped renewal due in 2 days"));
    app.wait_for("text:¥44.00")?;
    common::tab::press(
        &mut app,
        "pane-today",
        "id:extension-action-subscription-page",
    )?;
    app.wait_for("text:Plans")?;
    assert!(!app.shows("id:extension-action-subscription-page"));
    app.press_ready("label:Back")?;
    app.press_ready("label:Assets")?;
    common::tab::press(&mut app, "pane-assets", "text:Renewal card")?;
    app.wait_for("text:Recurring payments")?;
    app.wait_for("text:Monthly average: ¥32.00")?;
    assert!(!app.shows("text:Scoped renewal"));
    app.press_ready("id:extension-action-account-plans")?;
    app.wait_for("text:Scoped renewal")?;
    assert!(!app.shows("text:Other subscription"));
    app.press_ready("label:Back")?;
    app.wait_for("text:Other card")?;
    app.press_ready("text:Other card")?;
    app.wait_for("text:Monthly average: ¥12.00")?;
    assert!(!app.shows("text:Scoped renewal"));
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:¥44.00")?;
    assert!(!app.shows("text:Scoped renewal due in 2 days"));
    Ok(())
}

#[test]
fn multi_slot_native_reads_preserve_private_storage_and_review_uses_selected_period()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    seed_subscriptions(dir.path(), true);
    let reply = json!({"model":"test-model","stop_reason":"tool_use","content":[{"type":"tool_use","id":"scoped-reading","name":"emit_result","input":{"reading":[{"text":"Scoped count: ","fact":null},{"text":null,"fact":"ext:scoped-test.selected"}],"highlights":[],"questions":[]}}]});
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(network(200, reply)));
    let package = json!({"manifest":{"id":"scoped-test","name":"Scoped test","version":"1.0.0","api":"4","slots":["today-cards","today-suggestions","review-sections"],"permissions":["read-finance","publish-facts"],"inputs":{"transactions_days":90}},
        "script":r#"import { element,insert } from "nsh:rt";
export function Contribution({scope,granted}) {
    const label=element("text");
    if(scope.type==="today"){insert(label,()=>"Scoped card");return label;}
    if(!granted.includes("read-finance")) return null;
    insert(label,()=>"Scoped period "+scope.from+" "+scope.to);
    return label;
}
export function readSuggestions(data) {
    return [{key:"one",title:"Scoped suggestion",subtitle:"Based on granted data"}];
}
export function readFacts(data) {
    if(data.scope.type!=="review"||!data.transactions)return [];
    return [{id:"selected",label:"Scoped rows",value:data.transactions.length,unit:"count"}];
}
"#});
    // Passive native rendering does not mutate private preferences.
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT INTO ext_storage VALUES('scoped-test','{\"a\":7,\"b\":9}')",
        [],
    )
    .unwrap();
    pick_extension_source(&mut app, "scoped.nshpkg", package.to_string().as_bytes());
    open_extensions(&mut app)?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Scoped test")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Scoped card")?;
    // The unpriced USD transactions outrank the ordinary extension notice.
    app.wait_for("id:today-insight >> text:Check asset valuations")?;
    app.wait_for("id:today-attention-more >> text:1 more")?;
    assert!(!app.shows("text:Scoped suggestion"));
    app.press_ready("id:today-attention-more")?;
    app.wait_for("id:today-task-list >> text:Scoped suggestion")?;
    app.wait_for("id:today-task-list >> text:Based on granted data")?;
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    let storage: String = db
        .query_row(
            "SELECT body FROM ext_storage WHERE ext='scoped-test'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&storage).unwrap(),
        json!({"a":7,"b":9})
    );
    app.press_ready("label:Review")?;
    app.wait_for("text:/^Scoped period /")?;
    let days = crate::common::today();
    let from = days.plus_days(-i32::from(
        (days.0.weekday().to_monday_zero_offset() + 1) % 7,
    ));
    let prev_from = from.plus_days(-7);
    let prev_to = from.plus_days(-1);
    app.wait_for(&format!("text:Scoped period {prev_from} {prev_to}"))?;
    let expected = repository::transactions(&db)
        .unwrap()
        .iter()
        .filter(|t| {
            t.at.date() >= prev_from.0
                && t.at.date() <= prev_to.0
                && t.own_postings()
                    .any(|p| p.account.currency() == Currency::CNY)
        })
        .count();
    common::review::press(&mut app, "id:extension-action-open-reading")?;
    extension_action(&mut app, "generate-reading")?;
    app.wait_for(&format!("text:Scoped count: {expected}"))?;
    app.wait_for("id:extension-action-reading-fact-1 >> text:Scoped rows · Scoped test")?;
    app.wait_for(&format!(
        "id:extension-action-reading-fact-1 >> text:{expected}"
    ))?;
    app.press_ready("label:Back")?;
    app.wait_for("id:review-presented-period")?;
    common::review::choose(&mut app, "This week")?;
    app.wait_for(&format!("text:Scoped period {from} {days}"))?;
    assert!(!app.shows(&format!("text:Scoped period {prev_from} {prev_to}")));
    app.press_ready("label:Today")?;
    app.wait_for("text:Scoped card")?;
    open_extensions(&mut app)?;
    app.press_ready("text:Scoped test")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read CNY transactions (recent days only)")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Review")?;
    app.wait(Duration::from_millis(250))?;
    assert!(!app.shows("text:/^Scoped period /"));
    Ok(())
}

#[test]
fn holding_and_money_detail_mounts_read_only_the_exact_granted_object() -> Result<(), String> {
    use navi_finance::holdings::{self, store};
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let fund = holdings::Security::new("exact-fund", "Exact ETF").unwrap();
    store::add_trade(
        &db,
        Some(&fund),
        &holdings::Trade {
            id: "opening".into(),
            security: fund.id.clone(),
            at: today().0.at(9, 0, 0, 0),
            kind: holdings::Kind::Opening,
            quantity: 1234567,
            price: 4125000,
            amount: 0,
            fee: 0,
            cash: None,
        },
        today().0,
    )
    .unwrap();
    let account = Account::parse("资产:Cash").unwrap();
    repository::save(
        &db,
        &journal::spend(
            journal::Entry {
                id: "exact-money".into(),
                at: today().0.at(12, 0, 0, 0),
                payee: "Core expense".into(),
                note: String::new(),
                source: journal::Source::Manual,
            },
            &account,
            &defaults::other_expense(),
            3150,
        )
        .unwrap(),
    )
    .unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    pick_extension_source(
        &mut app,
        "scopes.nshpkg",
        include_bytes!("../fixtures/extensions/scoped-object-probe.json"),
    );
    open_extensions(&mut app)?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Scoped object probe")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("Core expense")?;
    app.press_ready("Core expense")?;
    app.wait_for("text:Confirmed expense")?;
    app.wait_for("text:CNY minor units: -3150")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("label:Assets")?;
    common::tab::press(&mut app, "pane-assets", "Exact ETF")?;
    app.wait_for("text:Position snapshot")?;
    app.wait_for("text:Quantity (millionths): 1234567")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Today")?;
    open_extensions(&mut app)?;
    app.press_ready("text:Scoped object probe")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read selected holding position")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Assets")?;
    common::tab::press(&mut app, "pane-assets", "Exact ETF")?;
    app.wait(Duration::from_millis(250))?;
    assert!(!app.shows("text:Position snapshot"));
    Ok(())
}

#[test]
fn today_reserves_only_unpaid_dues_and_restores_the_reserve_after_undo() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Subscriptions]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    repository::set_monthly_budget(&db, Some(600_000)).unwrap();
    let card = Account::parse("资产:Checking").unwrap();
    confirmed_plans(
        &db,
        &[("Rent", card.as_str(), 160_000, today().to_string())],
    );
    db.execute("UPDATE ext_storage SET body=json_set(body,'$.plans.bill-0.reserve',json('true')) WHERE ext='subs'",[]).unwrap();
    let check = |paid: bool| -> Result<(), String> {
        let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
        app.press_ready("id:today-budget-details")?;
        if paid {
            app.wait_for("text:Fixed payments today ¥1,600.00")?;
            app.wait_for("text:/^Spent before today .*reserved ¥0.00/")?;
        } else {
            app.wait_for("text:/^Spent before today .*reserved ¥1,600.00/")?;
        }
        app.wait_for("text:/^Daily allowance .*used today ¥0.00/")?;
        Ok(())
    };
    check(false)?;
    let entry = journal::Entry {
        id: "rent".into(),
        at: today().0.at(8, 0, 0, 0),
        payee: "Rent".into(),
        note: String::new(),
        source: journal::Source::Manual,
    };
    repository::save(
        &db,
        &journal::spend(entry, &card, &defaults::other_expense(), 160_000).unwrap(),
    )
    .unwrap();
    check(true)?;
    // A payment follows the original account through a rename and a reissue.
    let renamed = Account::parse("资产:Everyday").unwrap();
    let tx = db.unchecked_transaction().unwrap();
    repository::rename_account(&tx, &card, &renamed).unwrap();
    repository::create_account(&tx, &card).unwrap();
    tx.commit().unwrap();
    check(true)?;
    let rent = repository::transactions(&db)
        .unwrap()
        .into_iter()
        .find(|entry| entry.id == "rent")
        .unwrap();
    repository::remove_confirmed(&db, &rent).unwrap();
    check(false)
}

#[test]
fn saved_costs_survive_revoked_ledger_access_across_restarts() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    seed_subscriptions(dir.path(), true);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:¥246.00")?;
    drop(app);
    // The owner revoked the grant (as the extension page will write it).
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "UPDATE ext_grants SET granted=0 WHERE ext='subs' AND permission='read-finance'",
        [],
    )
    .unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("label:Today")?;
    app.wait_for("text:¥246.00")?;
    Ok(())
}

#[test]
fn without_subscriptions_there_is_no_card() -> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    app.wait_for("label:Today")?;
    app.wait(std::time::Duration::from_millis(500))?;
    assert!(!app.shows("id:extension-action-subscription-page"));
    Ok(())
}

#[test]
fn the_extensions_page_turns_one_off_and_revokes_a_permission() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    seed_subscriptions(dir.path(), true);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:¥246.00")?;
    app.press_ready("label:Settings")?;
    let granted = |ext: &str, permission: &str| {
        let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
        db.query_row(
            "SELECT granted FROM ext_grants WHERE ext=?1 AND permission=?2",
            [ext, permission],
            |row| row.get::<_, bool>(0),
        )
        .unwrap()
    };
    assert!(granted("subs", "read-finance") && granted("subs", "publish-facts"));
    app.wait_for("text:8 extensions")?;
    app.scroll("text:Personal Agent", nsh_core::geometry::Points(500.0))?;
    assert!(!app.shows("text:Data flow"));
    app.press_ready("text:Extensions")?;
    app.wait_for("id:extension-subs")?;
    app.press_ready("text:固定收付")?;
    app.open_extension_section("Permissions")?;
    app.wait_for("text:Read CNY transactions (recent days only)")?;
    app.wait_for("text:Provide figures for Today and Review")?;
    app.press_ready("label:Back")?;
    // Off: its card leaves at once; the unrelated event extension stays granted.
    app.press_ready("id:extension-subs >> label:Enable 固定收付")?;
    app.press_ready("text:日常追踪")?;
    app.open_extension_section("Permissions")?;
    assert!(!app.shows("text:/^Add own event records/"));
    app.wait_for("text:Provide figures for Today and Review")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    assert!(granted("events", "write-events") && granted("events", "publish-facts"));
    app.wait_for("text:7/8 running")?;
    app.press_ready("label:Back")?;
    app.wait_for_gone("text:¥246.00", GONE)?;
    // Revoking ledger access must not hide costs the owner saved.
    app.open_extension_manager()?;
    app.press_ready("id:extension-subs >> label:Enable 固定收付")?;
    app.press_ready("text:固定收付")?;
    app.wait_for("text:Permissions")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read CNY transactions (recent days only)")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:¥246.00")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let granted: bool = db
        .query_row(
            "SELECT granted FROM ext_grants WHERE ext='subs' AND permission='read-finance'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(!granted, "the revocation is kept");
    let facts: bool = db
        .query_row(
            "SELECT granted FROM ext_grants WHERE ext='subs' AND permission='publish-facts'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(facts, "unrelated grant remains enabled");
    drop(db);
    open_extensions(&mut app)?;
    app.press_ready("text:固定收付")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:Read CNY transactions (recent days only)")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:¥246.00")?;
    Ok(())
}

#[test]
fn historical_reading_rejects_today_only_subscription_costs() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    seed_subscriptions(dir.path(), true);
    let reply = json!({"model":"test-model","stop_reason":"tool_use","content":[{
        "type":"tool_use","id":"reading-ext","name":"emit_result",
        "input":{"reading":[{"text":"Subscriptions come to ","fact":null},
            {"text":null,"fact":"ext:subs.monthly"},{"text":" a month.","fact":null}],
            "highlights":[],"questions":[]}}]});
    let model = network(200, reply);
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(model.clone()));
    app.wait_for("text:¥246.00")?;
    app.press_ready("label:Review")?;
    extension_action(&mut app, "open-reading")?;
    extension_action(&mut app, "generate-reading")?;
    // A current plan is not evidence of a charge in the selected week.
    app.wait_for("text:Code READING-FACT")?;
    let nsh_core::platform::HttpBody::Bytes(body) = &model.requests()[0].body else {
        panic!("expected a JSON reading request");
    };
    assert!(!String::from_utf8_lossy(body).contains("ext:subs."));
    assert!(!app.shows("id:extension-action-reading-fact-1"));
    Ok(())
}

fn extension_action(app: &mut Headless, action: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{action}");
    app.press_ready(&selector)
}

fn open_extensions(app: &mut Headless) -> Result<(), String> {
    app.open_extension_manager()?;
    Ok(())
}

#[test]
fn picked_package_requires_metadata_review_then_owner_preference_persists() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let package = json!({"manifest":{"id":"local-test","name":"Local example","version":"1.0.0","api":"4","slots":["today-cards","settings"]},
        "script":r#"import { element,append,text,component } from "nsh:rt";
import { Button } from "nsh/base";
import { NativePages } from "naviwealth/native";
export function Contribution({extension,scope}) {
    const label=element("text");
    if(scope.type==="settings"){
        append(label,text("Save preference"));
        return component(Button,{onPress:()=>NativePages.setPreference(extension,scope,"n",1,null),get children(){return label}});
    }
    append(label,text("Example extension output"));
    return label;
}"#});
    let bytes = package.to_string().into_bytes();
    pick_extension_source(&mut app, "example.nshpkg", &bytes);
    open_extensions(&mut app)?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    assert!(!app.shows("text:Example extension output"));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_packages WHERE ext='local-test'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    app.press_ready("Install and enable")?;
    app.wait_for("text:Local example")?;
    app.press_ready("text:Local example")?;
    app.press_ready("text:Save preference")?;
    app.wait_until("native preference committed", GONE, |_| {
        db.query_row(
            "SELECT body FROM ext_storage WHERE ext='local-test'",
            [],
            |r| r.get::<_, String>(0),
        )
        .is_ok_and(|body| body == r#"{"n":1}"#)
    })?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Example extension output")?;
    assert_eq!(
        db.query_row(
            "SELECT body FROM ext_storage WHERE ext='local-test'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "{\"n\":1}"
    );
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:Example extension output")?;
    open_extensions(&mut app)?;
    app.press_ready("text:Local example")?;
    app.open_extension_section("Package")?;
    app.wait_for("text:Package details")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Uninstall and keep data".into()));
    app.open_extension_section("Package")?;
    app.press_ready("Uninstall extension")?;
    app.wait_for_gone("text:Local example", GONE)?;
    assert_eq!(
        db.query_row(
            "SELECT body FROM ext_storage WHERE ext='local-test'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "{\"n\":1}"
    );
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait(Duration::from_millis(300))?;
    assert!(!app.shows("text:Example extension output"));
    Ok(())
}

#[test]
fn encrypted_restore_reloads_packages_and_grants_against_the_restored_ledger() -> Result<(), String>
{
    use naviwealth_app::infrastructure::backup::{bundle::Bundle, format as backup};
    let source = tempfile::tempdir().unwrap();
    install_optional_fixtures(source.path(), &[OptionalFixture::Subscriptions]);
    let (app, _) = start_in(Some(source.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(source.path())).unwrap();
    let body = json!({
        "manifest":{"id":"recovered","name":"Recovered package","version":"2.0.0","api":"4","slots":["today-cards"]},
        "script":"import { element,insert } from 'nsh:rt'; import { signal } from 'nsh'; import { NativePages } from 'naviwealth/native'; export function Contribution({extension,scope}){const source=signal(null);NativePages.data(extension,scope).then(memo=>source.set(memo));const label=element('text');insert(label,()=>source() ? 'Recovered counter '+(source()().data?.storage.n??0) : 'Loading');return label;}"
    }).to_string();
    let active = navi_extensions::Package::from_source_json(body.as_bytes())
        .unwrap()
        .encode()
        .unwrap();
    db.execute("INSERT INTO ext_packages VALUES('recovered',?1)", [&active])
        .unwrap();
    db.execute_batch(
        "INSERT INTO ext_state VALUES('recovered',1);
        INSERT INTO ext_storage VALUES('recovered','{\"n\":7}');
        INSERT INTO ext_dismissals VALUES('subs','renewal-fixture',1);
        UPDATE ext_grants SET granted=0 WHERE ext='subs' AND permission='read-finance';",
    )
    .unwrap();
    let schema = db
        .pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
        .unwrap();
    let database = navi_storage::snapshot(&db, &source.path().join("backup.sqlite")).unwrap();
    let passphrase = "extension backup test";
    let sealed = backup::seal(
        &Bundle {
            database,
            photos: vec![],
        },
        passphrase,
        schema,
        42,
    )
    .unwrap();

    let target = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(target.path()), Vec::new(), None);
    drop(app);
    seed_subscriptions(target.path(), true);
    let (mut app, _) = start_in(Some(target.path()), Vec::new(), None);
    app.wait_for("text:¥246.00")?;
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Storage & backup, /")?;
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "extensions.nwbk",
            "application/octet-stream",
            ImageData::new(sealed.clone()),
        )]
    });
    app.press_ready("Restore from file…")?;
    app.type_ready("label:Restore passphrase", passphrase)?;
    app.press_ready("text:Verify backup")?;
    app.wait_for_within("id:restore-review", Duration::from_secs(30))?;
    app.press_ready("text:I understand the data on this phone will be replaced")?;
    app.press_ready("text:Replace and restore")?;
    app.wait_for_within("text:/^Backup restored/", Duration::from_secs(30))?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Recovered counter 7")?;
    // Only the replaced database contained these saved plans.
    assert!(!app.shows("text:¥246.00"));
    let db = rusqlite::Connection::open(database_in(target.path())).unwrap();
    assert_eq!(
        db.pragma_query_value(None, "user_version", |r| r.get::<_, u32>(0))
            .unwrap(),
        schema
    );
    assert_eq!(
        db.query_row(
            "SELECT body FROM ext_packages WHERE ext='recovered'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        active
    );
    assert_eq!(
        db.query_row("SELECT key FROM ext_dismissals WHERE ext='subs'", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "renewal-fixture"
    );
    Ok(())
}

#[test]
fn imported_record_kind_grants_and_retained_data_keep_their_type() -> Result<(), String> {
    use nsh_testing::DialogAnswer;
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    let package = json!({
        "manifest": {"id":"water","name":"Water logging","version":"1.0.0","api":"4","slots":[],"permissions":["write-events","publish-facts"],
            "record_kinds":[{"id":"glass","name":"Water glass","value":{"type":"quantity","unit":"glasses","step":2},"pinned":true}]},
        "script":""
    });
    let pick = |app: &mut Headless, package: Value| {
        let bytes = package.to_string().into_bytes();
        pick_extension_source(app, "water.nshpkg", &bytes);
    };
    let signed =
        navi_extensions::Package::from_source_json(package.to_string().as_bytes()).unwrap();
    pick_signed_extension(&mut app, "water.nshpkg", signed.bytes(), signed.root());
    open_extensions(&mut app)?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.wait_for("text:Water glass")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Water logging")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("Water glass +2 glasses")?;
    app.press_ready("text:Water glass +2 glasses")?;
    app.wait_for("text:Logged · Water glass +2 glasses")?;
    app.wait_for("text:Water glass")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let record_count = || {
        db.query_row(
            "SELECT count(*) FROM ext_events WHERE ext='water'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert_eq!(record_count(), 1);

    open_extensions(&mut app)?;
    app.press_ready("text:Water logging")?;
    app.open_extension_section("Permissions")?;
    assert!(!app.shows("text:/^Add own event records/"));
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Water glass")?;
    app.wait_for("text:Water glass +2 glasses")?;
    assert_eq!(record_count(), 1);

    open_extensions(&mut app)?;
    app.press_ready("text:Water logging")?;
    app.on_dialog(|_| DialogAnswer::Press("Uninstall and keep data".into()));
    app.open_extension_section("Package")?;
    app.press_ready("Uninstall extension")?;
    app.wait_for_gone("text:Water logging", GONE)?;
    assert_eq!(record_count(), 1);

    let mut incompatible = package.clone();
    incompatible["manifest"]["record_kinds"][0]["value"]["unit"] = json!("ml");
    pick(&mut app, incompatible);
    app.press_ready("Import from file")?;
    app.wait_for("text:record kind conflicts with retained data")?;
    assert_eq!(record_count(), 1);
    pick_signed_extension(&mut app, "water.nshpkg", signed.bytes(), signed.root());
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Water logging")?;
    app.press_ready("text:Water logging")?;
    app.on_dialog(|_| DialogAnswer::Press("Uninstall and delete data".into()));
    app.open_extension_section("Package")?;
    app.press_ready("Uninstall extension")?;
    app.wait_for_gone("text:Water logging", GONE)?;
    assert_eq!(record_count(), 0);
    Ok(())
}

#[test]
fn today_contributions_keep_their_mounts_across_tabs_and_meal_details() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(
        dir.path(),
        &[OptionalFixture::Events, OptionalFixture::Subscriptions],
    );
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    confirmed_plans(
        &db,
        &[
            (
                "Scoped renewal",
                "资产:Renewal card",
                3200,
                today().plus_days(2).to_string(),
            ),
            (
                "Later renewal",
                "资产:Other card",
                1800,
                today().plus_days(3).to_string(),
            ),
        ],
    );
    let (mut app, _) = start_in(Some(dir.path()), pasta_today(), None);
    let notice = "text:Scoped renewal due in 2 days";
    let trackers = "id:today-trackers";
    let expenses = "id:extension-action-subscription-page";
    app.wait_for(notice)?;
    app.wait_for(trackers)?;
    app.wait_for(expenses)?;
    let mounted = |app: &Headless| [trackers, expenses].map(|id| app.screen().id(id).unwrap());
    let before = mounted(&app);
    let notice_id = app.screen().id(notice)?;
    app.press_ready("label:Records")?;
    app.wait_for("id:records-timeline")?;
    app.press_ready("label:Today")?;
    app.wait_for(notice)?;
    app.wait(Duration::from_millis(400))?;
    assert_eq!(mounted(&app), before);
    tab::press(&mut app, "pane-today", "text:Tomato pasta")?;
    app.wait_for("text:Nutrition")?;
    assert_eq!(mounted(&app), before);
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for(notice)?;
    assert_eq!(mounted(&app), before);
    assert_eq!(app.screen().id(notice)?, notice_id);
    let later = "text:Later renewal due in 3 days";
    assert!(!app.shows(later));
    app.press_ready("id:today-attention-more")?;
    app.wait_for("id:today-task-list")?;
    app.wait_for(later)?;
    let row = format!("id:today-task-list >> {later}");
    let retained = app.screen().id(&row)?;
    app.press_ready("task-sheet >> label:Dismiss >> nth=0")?;
    app.wait_for_gone(notice, GONE)?;
    assert_eq!(app.screen().id(&row)?, retained);
    app.back()?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for(later)?;
    assert!(!app.shows("id:today-attention-more"));
    assert_eq!(mounted(&app), before);
    Ok(())
}
