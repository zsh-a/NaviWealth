//! The AI-native Review: a reading is explicit and consented, its figures are app facts that open
//! their calculation, a reply that writes a number is rejected, and without a model the page names
//! the fix instead of inventing a rule-written summary.
mod common;
use common::*;
use navi_finance::{
    account::{Account, AccountKind, defaults},
    journal::{self, Entry, Source},
    repository,
};

fn reading_reply(text: &str) -> Value {
    json!({"model":"test-model","stop_reason":"tool_use","content":[{
        "type":"tool_use","id":"reading-1","name":"emit_result",
        "input":{
            "reading":[{"text":text,"fact":null},{"text":null,"fact":"spend"},{"text":".","fact":null}],
            "highlights":[{"claim":[{"text":"Largest: ","fact":null},{"text":null,"fact":"top_category"}],
                "note":"Most of it was dining","ask":"Where did the money go?"}],
            "questions":["How does this compare?"]
        }
    }]})
}

fn seeded(dir: &Path) {
    let db = prepared_db(dir);
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    // Last week's dinner, so the last complete week has a reading to generate.
    let entry = Entry {
        id: "dinner".into(),
        at: today().plus_days(-7).0.at(19, 0, 0, 0),
        payee: "Dinner".into(),
        note: String::new(),
        source: Source::Manual,
    };
    repository::save(
        &db,
        &journal::spend(entry, &cash, &defaults::expense("餐饮"), 12_000).unwrap(),
    )
    .unwrap();
}

fn generate(app: &mut Headless) -> Result<(), String> {
    app.wait_until("the selected period's extension facts settle", GONE, |a| {
        a.enabled("Generate reading").unwrap_or(false)
    })?;
    app.press("Generate reading")
}

#[test]
fn without_a_model_the_reading_names_the_fix() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Review")?;
    app.press("This week")?;
    app.wait_for("This week is still in progress.")?;
    app.press("Last week")?;
    generate(&mut app)?;
    app.wait_for("No model account yet")?;
    app.wait_for("text:Code MODEL-NONE")?;
    app.press("Set up model account")?;
    app.wait_for("label:Back")?;
    Ok(())
}

#[test]
fn a_reading_cites_app_facts_and_a_written_number_is_rejected() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let model = network(200, reading_reply("Last week you spent "));
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(model.clone()));
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Send".into()));
    app.press("label:Review")?;
    app.press("Last week")?;
    generate(&mut app)?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    assert_eq!(model.requests().len(), 1);
    let nsh_core::platform::HttpBody::Bytes(bytes) = &model.requests()[0].body else {
        panic!("JSON request")
    };
    let sent = String::from_utf8_lossy(bytes).to_string();
    assert!(sent.contains("top_category"), "facts go by id");
    assert!(!sent.contains("Dinner"), "no individual records are sent");
    // The figure opens its calculation.
    app.on_dialog(|d| {
        assert!(
            d.message
                .as_deref()
                .unwrap_or("")
                .contains("Confirmed spending ¥120.00")
        );
        nsh_testing::DialogAnswer::Press("Done".into())
    });
    app.press("id:reading-facts >> Spending ¥120.00")?;
    app.wait_for("Regenerate")?;
    // A reading that writes its own figure is not shown.
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let liar = network(200, reading_reply("You spent 120 yuan, i.e. "));
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(liar));
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Send".into()));
    app.press("label:Review")?;
    app.press("Last week")?;
    generate(&mut app)?;
    app.wait_for("text:Code READING-NUMBER")?;
    assert!(!app.shows("text:/You spent 120/"));
    Ok(())
}

#[cfg(feature = "extensions")]
#[test]
fn extension_review_opens_same_period_fact_filled_native_reading() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let package = navi_extensions::Package::parse(include_bytes!(
        "../../../crates/navi-extensions/examples/review-overview.nwx"
    ))
    .unwrap();
    db.execute(
        "INSERT INTO ext_packages(ext,body) VALUES(?1,?2)",
        rusqlite::params![package.manifest.id, package.encode().unwrap()],
    )
    .unwrap();
    db.execute_batch(
        "INSERT INTO ext_state VALUES('review-overview',1);
         INSERT INTO ext_grants VALUES('review-overview','read-review',1);",
    )
    .unwrap();
    drop(db);
    let model = network(200, reading_reply("Last week you spent "));
    let mut entries = account(true);
    entries.push((
        "extension.tab-providers.v2".into(),
        json!([null, null, null, "review-overview"]).to_string(),
    ));
    let (mut app, _) = start_in(Some(dir.path()), entries, Some(model.clone()));
    app.press("label:Review")?;
    app.wait_for("id:extension-action-open-reading")?;
    assert!(
        model.requests().is_empty(),
        "review summary is entirely local"
    );
    app.press("id:extension-action-open-reading")?;
    app.wait_for("id:review-reading")?;
    assert!(model.requests().is_empty(), "opening a reading never sends");
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Cancel".into()));
    generate(&mut app)?;
    assert!(model.requests().is_empty(), "cancelled reading never sends");
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Send".into()));
    generate(&mut app)?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    assert_eq!(model.requests().len(), 1);
    let nsh_core::platform::HttpBody::Bytes(body) = &model.requests()[0].body else {
        panic!("JSON request");
    };
    let sent = String::from_utf8_lossy(body);
    assert!(sent.contains("top_category"));
    assert!(!sent.contains("Dinner"), "reading still sends facts only");
    app.press("label:Back")?;
    app.wait_for("id:extension-action-open-reading")?;
    assert_eq!(
        model.requests().len(),
        1,
        "Back does not replay the reading"
    );
    Ok(())
}

#[test]
fn a_gateway_failure_returns_only_the_safe_status_without_retry() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let model = network(
        401,
        json!({"error":{"message":"private fixture credential contents"}}),
    );
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(model.clone()));
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Send".into()));
    app.press("label:Review")?;
    app.press("Last week")?;
    generate(&mut app)?;
    app.wait_for("text:Code HTTP 401")?;
    assert_eq!(model.requests().len(), 1);
    assert!(!app.shows("private fixture credential contents"));
    Ok(())
}

#[test]
fn the_ask_bar_keeps_a_note_or_opens_the_question_in_the_conversation() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Review")?;
    app.press("Last week")?;
    app.type_text("label:Ask about this period", "Note: cooked at home more")?;
    app.press("label:Send")?;
    app.wait_for("Noted for this period")?;
    app.type_text("label:Ask about this period", "Why did dining drop?")?;
    app.press("label:Send")?;
    app.wait_for("label:Message")?;
    let draft = app
        .screen()
        .input_text("label:Message")?
        .unwrap_or_default();
    assert!(draft.starts_with("Why did dining drop?\n\nReview period:"));
    assert!(draft.contains("spending currency: CNY."));
    Ok(())
}

fn month(back: i32) -> (Day, Day) {
    let days = navi_health::review::period_days(navi_health::review::Period::Month, today(), back);
    (*days.first().unwrap(), *days.last().unwrap())
}

fn choose_previous_month(app: &mut Headless) -> Result<(), String> {
    app.press(&format!("text:{}", month(1).0.0.strftime("%B")))
}

fn weight_reply() -> Value {
    json!({"model":"test-model","stop_reason":"tool_use","content":[{
        "type":"tool_use","id":"reading-weight","name":"emit_result","input":{
            "reading":[{"text":"Weight trend: ","fact":null},{"text":null,"fact":"weight_change"}],
            "highlights":[],"questions":[]
        }
    }]})
}

#[test]
fn historical_weight_strip_and_reading_use_the_same_seven_day_means() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let (from, to) = month(1);
    // Endpoint means differ materially from first/last raw measurements.
    let length = to.days_since(from);
    for offset in -6..=length {
        let kg = if offset < 0 {
            80.0
        } else if offset == 0 {
            70.0
        } else if offset == length {
            60.0
        } else {
            72.0
        };
        db.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,0)",
            rusqlite::params![from.plus_days(offset).to_string(), kg],
        )
        .unwrap();
    }
    let model = network(200, weight_reply());
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(model.clone()));
    app.press("label:Review")?;
    choose_previous_month(&mut app)?;
    app.wait_for("id:review-figures >> text:−8.3 kg")?;
    app.wait_for("label:/^Body, Weight −8.3 kg/")?;
    assert!(!app.shows("id:review-figures >> text:−10.0 kg"));
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Send".into()));
    generate(&mut app)?;
    app.wait_for("text:Weight trend: −8.3 kg")?;
    let nsh_core::platform::HttpBody::Bytes(bytes) = &model.requests()[0].body else {
        panic!("JSON request")
    };
    let sent = String::from_utf8_lossy(bytes);
    assert!(
        sent.contains("weight_change") && sent.contains("−8.3 kg"),
        "{sent}"
    );
    app.on_dialog(move |d| {
        let body = d.message.as_deref().unwrap_or_default();
        assert!(body.contains("Trailing seven-calendar-day means"));
        assert!(body.contains(&from.to_string()) && body.contains(&to.to_string()));
        assert!(body.contains("78.57 kg") && body.contains("70.29 kg"));
        nsh_testing::DialogAnswer::Press("Done".into())
    });
    app.press("id:reading-facts >> text:Weight trend change −8.3 kg")?;
    drop(app);

    // The same records reach the general assistant through its actual
    // bounded summary tool, not a second UI approximation.
    let provider = common::provider::Provider::new(vec![
        common::provider::Reply::Tool(
            "weight-period",
            "summarize_health",
            json!({"from":from.to_string(),"to":to.to_string()}),
        ),
        common::provider::Reply::Text("The recorded trend fell."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press("label:Review")?;
    choose_previous_month(&mut app)?;
    app.press("text:How is my weight trending?")?;
    app.wait_for("label:Message")?;
    assert!(provider.requests().is_empty());
    app.press("label:Send message")?;
    app.wait_for("The recorded trend fell.")?;
    let requests = provider.requests();
    let message = requests[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "tool" && m["tool_call_id"] == "weight-period")
        .unwrap();
    let result: Value = serde_json::from_str(message["content"].as_str().unwrap()).unwrap();
    assert_eq!(result["current"]["weight"]["trend_change_kg"], -8.3);
    assert_eq!(result["current"]["range"]["from"], from.to_string());
    assert_eq!(result["current"]["range"]["to"], to.to_string());
    Ok(())
}

#[test]
fn sparse_weight_does_not_become_a_first_last_change() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let (from, to) = month(1);
    for (day, kg) in [(from, 70.0), (to, 65.0)] {
        db.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,0)",
            rusqlite::params![day.to_string(), kg],
        )
        .unwrap();
    }
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press("label:Review")?;
    choose_previous_month(&mut app)?;
    app.wait_for("label:/^Body, Weight —/")?;
    assert!(!app.shows("id:review-figures >> text:−5.0 kg"));
    Ok(())
}

#[test]
fn a_historical_question_opens_a_new_unsent_draft_with_dates_and_currency() -> Result<(), String> {
    use common::provider::{Provider, Reply, attach_photo, records};
    use navi_finance::currency::Currency;
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let (from, to) = month(1);
    let (pf, pt) = month(2);
    let usd = Account::new_in(AccountKind::Assets, "Dollar bank", Currency::USD).unwrap();
    repository::create_account(&db, &usd).unwrap();
    repository::save(
        &db,
        &journal::spend(
            Entry {
                id: "historical-dollar".into(),
                at: from.0.at(12, 0, 0, 0),
                payee: "Foreign meal".into(),
                note: String::new(),
                source: Source::Manual,
            },
            &usd,
            &defaults::expense("餐饮").in_currency(Currency::USD),
            4250,
        )
        .unwrap(),
    )
    .unwrap();
    let model = Provider::new(vec![Reply::Text("That historical period is clear.")]);
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.press("label:Conversation")?;
    app.type_text("label:Message", "Unsent lunch draft")?;
    attach_photo(&mut app)?;
    app.press("label:Back")?;
    app.press("label:Review")?;
    choose_previous_month(&mut app)?;
    app.wait_for("id:review-figures >> text:USD 42.50")?;
    app.type_text("label:Ask about this period", "What changed in spending?")?;
    app.press("id:review-ask >> label:Send")?;
    app.wait_for("label:Message")?;
    let expected = format!(
        "What changed in spending?\n\nReview period: {from} to {to} (inclusive); previous comparison: {pf} to {pt}; spending currency: USD."
    );
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some(expected.as_str())
    );
    assert!(!app.shows("label:Remove photo"));
    assert!(
        model.requests().is_empty(),
        "opening a question never sends it"
    );
    let drafts = records(dir.path(), "assistant_sessions");
    assert_eq!(drafts.len(), 2);
    let old = drafts
        .iter()
        .find(|s| s["composer"] == "Unsent lunch draft")
        .unwrap();
    assert_eq!(old["attachments"].as_array().unwrap().len(), 1);
    assert!(
        drafts
            .iter()
            .any(|s| s["composer"] == expected && s["attachments"].as_array().unwrap().is_empty())
    );

    let kept = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), kept, None);
    app.press("label:Conversation")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some(expected.as_str())
    );
    assert!(model.requests().is_empty(), "restart never sends the draft");
    app.press("label:Send message")?;
    app.wait_for("That historical period is clear.")?;
    assert_eq!(model.requests().len(), 1);
    assert!(model.requests()[0].to_string().contains(&from.to_string()));
    assert!(model.requests()[0].to_string().contains(&to.to_string()));
    app.press("label:Conversations")?;
    app.press("text:Unsent lunch draft")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Unsent lunch draft")
    );
    app.wait_for("label:Remove photo")?;
    Ok(())
}

#[test]
fn current_week_questions_stop_at_today_and_reading_questions_keep_historical_dates()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let model = network(200, reading_reply("Last week you spent "));
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(model.clone()));
    app.press("label:Review")?;
    app.press("This week")?;
    app.press("text:How is my weight trending?")?;
    app.wait_for("label:Message")?;
    let draft = app
        .screen()
        .input_text("label:Message")?
        .unwrap_or_default()
        .to_owned();
    assert!(draft.starts_with("How is my weight trending?"));
    assert!(draft.contains(&format!("to {} (inclusive)", today())));
    assert!(model.requests().is_empty());
    app.press("label:Back")?;
    app.press("Last week")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Send".into()));
    generate(&mut app)?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    app.press("id:review-reading >> text:How does this compare?")?;
    app.wait_for("label:Message")?;
    let current = app
        .screen()
        .input_text("label:Message")?
        .unwrap_or_default()
        .to_owned();
    assert!(current.starts_with("How does this compare?"));
    assert!(!current.contains(&format!("to {} (inclusive)", today())));
    assert_eq!(
        model.requests().len(),
        1,
        "reading follow-up is still unsent"
    );
    let drafts = common::provider::records(dir.path(), "assistant_sessions");
    assert!(drafts.iter().any(|s| s["composer"] == draft));
    assert!(drafts.iter().any(|s| s["composer"] == current));
    Ok(())
}
