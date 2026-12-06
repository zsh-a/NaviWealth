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
    app.wait_for("text:Why did dining drop?")?;
    app.wait_for("label:Message")?;
    Ok(())
}
