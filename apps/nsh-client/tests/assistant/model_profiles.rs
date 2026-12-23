//! Multiple saved model destinations are selected by the owner, not by a run.
use crate::common;

use common::{provider::*, *};
use nsh_testing::DialogAnswer;

const SECOND_ID: &str = "0123456789abcdef0123456789abcdef";
const SECOND_REV: &str = "fedcba9876543210fedcba9876543210";
const FIRST_KEY: &str = "synthetic-owner-key";
const SECOND_KEY: &str = "synthetic-second-key";
const SECOND_NAME: &str = "Second profile";
const SECOND_MODEL: &str = "assistant-second";

fn first_account(provider: &Provider) -> Value {
    let settings: Value = serde_json::from_str(&provider.account()[0].1).unwrap();
    settings["models"][0]["account"].clone()
}

fn second_account(provider: &Provider) -> Value {
    let mut account = first_account(provider);
    account["model"] = json!(SECOND_MODEL);
    account
}

fn profile<'a>(settings: &'a Value, name: &str) -> &'a Value {
    settings["models"]
        .as_array()
        .expect("persisted model list")
        .iter()
        .find(|profile| profile["name"] == name)
        .expect("named profile is kept")
}

fn credential_slot(profile: &Value) -> String {
    let id = profile["id"].as_str().unwrap();
    let revision = profile["credential_revision"].as_str().unwrap();
    format!("nw.1.secret.model-key.{id}.{revision}")
}

fn open_model_manager(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Model account, /")?;
    app.wait_for("text:Add model")
}

fn add_second_model(app: &mut Headless, provider: &Provider) -> Result<(), String> {
    app.press_ready("text:Add model")?;
    app.press_ready("text:/^Advanced · /")?;
    app.type_ready("label:Profile name", SECOND_NAME)?;
    app.press_ready("label:API protocol")?;
    app.press_ready("role:option[OpenAI Chat]")?;
    app.clear_ready("label:Base URL")?;
    app.type_ready(
        "label:Base URL",
        second_account(provider)["base_url"].as_str().unwrap(),
    )?;
    app.clear_ready("label:Model")?;
    app.type_ready("label:Model", SECOND_MODEL)?;
    app.type_ready("label:API key", SECOND_KEY)
}

fn choose_model(app: &mut Headless, name: &str) -> Result<(), String> {
    app.press_ready("label:Threads")?;
    app.press_ready("label:/^Switch model, /")?;
    app.press_ready(&format!("label:/^Use model, {name}/"))?;
    app.wait_for_gone("task-sheet", GONE)
}

#[test]
fn saved_model_switch_routes_credentials_by_destination_and_preserves_main() -> Result<(), String> {
    let first = Provider::new(vec![
        Reply::Text("The first profile remembers the walking plan."),
        Reply::Text("The first profile is active again."),
    ]);
    let second = Provider::new(vec![Reply::Text(
        "The second profile sees the same thread.",
    )]);
    let dir = tempfile::tempdir().unwrap();
    let second_destination = second_account(&second);
    let second_host = second_destination["base_url"]
        .as_str()
        .unwrap()
        .trim_start_matches("http://")
        .trim_end_matches("/v1")
        .to_owned();
    let (mut app, storage) = start_in(Some(dir.path()), first.account(), None);
    app.press_ready("label:Personal Agent")?;
    app.on_dialog(|dialog| panic!("unexpected prompt: {dialog:?}"));
    send(&mut app, "Remember my walking plan.")?;
    app.wait_for("The first profile remembers the walking plan.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(
        first.authorization_headers(),
        [Some(format!("Bearer {FIRST_KEY}"))]
    );
    let original = records(dir.path(), "assistant_sessions").remove(0);
    app.press_ready("label:Threads")?;
    app.press_ready("label:/^Switch model, /")?;
    app.press_ready("text:Manage models")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Add model")?;
    add_second_model(&mut app, &second)?;
    let unsaved = saved_preferences(dir.path());
    assert_eq!(unsaved["models"].as_array().unwrap().len(), 1);
    assert!(!storage.entries().values().any(|value| value == SECOND_KEY));
    app.press_ready("Save")?;
    let saved = saved_preferences(dir.path());
    assert_eq!(saved["models"].as_array().unwrap().len(), 2);
    assert_eq!(
        saved["active_model"], FIRST_PROFILE,
        "adding a model never silently switches the destination"
    );
    let first_slot = credential_slot(profile(&saved, "assistant-fixture"));
    let second_profile = profile(&saved, SECOND_NAME);
    let second_id = second_profile["id"].as_str().unwrap().to_owned();
    let second_slot = credential_slot(second_profile);
    assert_ne!(first_slot, second_slot);
    assert_eq!(second_profile["account"], second_destination);
    assert_eq!(storage.entries()[&first_slot], FIRST_KEY);
    assert_eq!(storage.entries()[&second_slot], SECOND_KEY);
    assert!(!saved.to_string().contains(FIRST_KEY));
    assert!(!saved.to_string().contains(SECOND_KEY));
    assert_eq!(first.requests().len(), 1);
    assert!(second.requests().is_empty());
    app.press_ready("label:Model access")?;
    app.press_ready("role:option[Reviews only]")?;
    let grants: Value = serde_json::from_str(&storage.entries()["nw.1.assistant.access"]).unwrap();
    assert_eq!(grants[first.service_key()], "chat");
    assert_eq!(grants[second.service_key()], "reviews");
    assert_eq!(saved_preferences(dir.path())["active_model"], FIRST_PROFILE);
    app.press_ready("label:Back")?; // Editor → manager.
    app.press_ready("label:Back")?; // Manage models opened from the Agent.
    app.wait_for("label:Message")?;
    choose_model(&mut app, SECOND_NAME)?;
    assert_eq!(saved_preferences(dir.path())["active_model"], second_id);
    app.wait_for("The first profile remembers the walking plan.")?;
    assert!(
        second.requests().is_empty(),
        "selection itself sends nothing"
    );
    let expected_host = second_host.clone();
    app.on_dialog(move |dialog| {
        let description = format!("{dialog:?}");
        assert!(description.contains("Send to your configured model?"));
        assert!(description.contains(SECOND_MODEL));
        assert!(description.contains(&expected_host));
        DialogAnswer::Press("Cancel".into())
    });
    send(&mut app, "What did I say earlier?")?;
    assert!(second.requests().is_empty());
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("What did I say earlier?")
    );
    app.on_dialog(move |dialog| {
        let description = format!("{dialog:?}");
        assert!(description.contains(&second_host));
        assert!(description.contains("Send to your configured model?"));
        DialogAnswer::Press("Send with other services’ history".into())
    });
    app.press_ready("label:Send message")?;
    app.wait_for("The second profile sees the same thread.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(
        second.authorization_headers(),
        [Some(format!("Bearer {SECOND_KEY}"))]
    );
    let requests = second.requests();
    assert_eq!(requests[0]["model"], SECOND_MODEL);
    assert!(
        requests[0]
            .to_string()
            .contains("Remember my walking plan.")
    );
    assert_eq!(first.requests().len(), 1);
    let stored_consent: Value =
        serde_json::from_str(&storage.entries()["nw.1.assistant.access"]).unwrap();
    assert_eq!(stored_consent[first.service_key()], "chat");
    assert_eq!(stored_consent[second.service_key()], "shared");
    let contexts = records(dir.path(), "assistant_sessions");
    let archived = contexts
        .iter()
        .find(|session| session["id"] == original["id"])
        .unwrap();
    assert_eq!(archived["history"], original["history"]);
    assert_eq!(archived["messages"], original["messages"]);

    // The selected profile, separate credentials, and the permanent thread survive restart.
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, storage) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Threads")?;
    app.wait_for("label:/^Switch model, Second profile/")?;
    app.press_ready("label:Close")?;
    app.wait_for("The second profile sees the same thread.")?;
    app.press_ready("label:Back")?;
    open_model_manager(&mut app)?;
    app.press_ready("label:Edit model Second profile")?;
    app.on_dialog(|_| DialogAnswer::Press("Remove".into()));
    app.press_ready("text:Remove model")?;
    let saved = saved_preferences(dir.path());
    assert_eq!(saved["models"].as_array().unwrap().len(), 1);
    assert_eq!(saved["active_model"], FIRST_PROFILE);
    assert_eq!(storage.entries()[&first_slot], FIRST_KEY);
    assert!(!storage.entries().contains_key(&second_slot));
    let stored_consent: Value =
        serde_json::from_str(&storage.entries()["nw.1.assistant.access"]).unwrap();
    assert_eq!(stored_consent, json!({(first.service_key()):"chat"}));
    app.press_ready("label:Back")?; // Manager → Settings.
    app.press_ready("label:Back")?; // Settings → home.
    app.press_ready("label:Personal Agent")?;
    app.on_dialog(|dialog| panic!("unexpected prompt: {dialog:?}"));
    send(&mut app, "Which profile is active now?")?;
    app.wait_for("The first profile is active again.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(
        first.authorization_headers(),
        vec![Some(format!("Bearer {FIRST_KEY}")); 2]
    );
    assert_eq!(second.requests().len(), 1);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let segments: i64 = db
        .query_row(
            "SELECT count(*) FROM assistant_thread_segments WHERE thread_id='assistant:main'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        segments, 3,
        "switching destinations rotates contexts, not the logical thread"
    );
    Ok(())
}

#[test]
fn running_model_request_prevents_manual_switch_until_stopped() -> Result<(), String> {
    let first = Provider::new(vec![Reply::Wait]);
    let second = Provider::new(Vec::new());
    let prefs = json!({
        "models": [
            {"id":FIRST_PROFILE, "name":"First profile", "account":first_account(&first), "credential_revision":FIRST_PROFILE},
            {"id":SECOND_ID, "name":SECOND_NAME, "account":second_account(&second), "credential_revision":SECOND_REV},
        ],
        "active_model":FIRST_PROFILE,
    });
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        vec![
            ("fixture.settings".into(), prefs.to_string()),
            (FIRST_SLOT.into(), FIRST_KEY.into()),
            (
                format!("nw.1.secret.model-key.{SECOND_ID}.{SECOND_REV}"),
                SECOND_KEY.into(),
            ),
            (
                "nw.1.assistant.access".into(),
                json!({(first.service_key()):"chat"}).to_string(),
            ),
        ],
        None,
    );
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Stay on this model while I work.")?;
    first.wait_for_requests(1)?;
    app.wait_for("text:Stop")?;
    app.press_ready("label:Threads")?;
    app.wait_for("label:/^Switch model, /")?;
    assert!(
        !app.screen().enabled("label:/^Switch model, /")?,
        "the model chooser cannot interrupt a running request"
    );
    app.press_ready("label:Close")?;
    assert_eq!(saved_preferences(dir.path())["active_model"], FIRST_PROFILE);
    assert!(second.requests().is_empty());
    app.press_ready("text:Stop")?;
    app.wait_for_gone("text:Stop", GONE)?;
    choose_model(&mut app, SECOND_NAME)?;
    assert_eq!(saved_preferences(dir.path())["active_model"], SECOND_ID);
    assert!(second.requests().is_empty());
    Ok(())
}

#[test]
fn review_generation_uses_the_same_selected_default_and_credentials() -> Result<(), String> {
    use navi_finance::{
        account::{Account, AccountKind, defaults},
        journal::{self, Entry, Source},
        repository,
    };
    const REVIEW_URL: &str = "https://selected.example.test/v1";
    const REVIEW_MODEL: &str = "selected-review";
    const REVIEW_KEY: &str = "sk-synthetic-selected-review";
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    let entry = Entry {
        id: "profile-review-dinner".into(),
        at: today().plus_days(-7).0.at(19, 0, 0, 0),
        payee: "Profile review dinner".into(),
        note: String::new(),
        source: Source::Manual,
    };
    repository::save(
        &db,
        &journal::spend(entry, &cash, &defaults::expense("餐饮"), 12_000).unwrap(),
    )
    .unwrap();
    drop(db);
    let reply = json!({"model":REVIEW_MODEL,"stop_reason":"tool_use","content":[{"type":"tool_use","id":"reading-1","name":"emit_result","input":{
        "reading":[{"text":"Selected model reviewed ","fact":null},{"text":null,"fact":"spend"},{"text":".","fact":null}],
        "highlights":[{"claim":[{"text":"Largest: ","fact":null},{"text":null,"fact":"top_category"}],"note":"Dining","ask":"Compare?"}],
        "questions":["How does this compare?"]
    }}]});
    let network = Arc::new(StubNetwork::new([(
        format!("POST {REVIEW_URL}/messages"),
        response(200, reply),
    )]));
    let preferences = json!({
        "models": [
            {"id":FIRST_PROFILE, "name":"First profile", "account":{"provider":"anthropic", "base_url":"https://api.anthropic.com/v1", "model":"old-review"}, "credential_revision":FIRST_PROFILE},
            {"id":SECOND_ID, "name":SECOND_NAME, "account":{"provider":"anthropic", "base_url":REVIEW_URL, "model":REVIEW_MODEL}, "credential_revision":SECOND_REV},
        ],
        "active_model":FIRST_PROFILE
    });
    let (mut app, _) = start_in(
        Some(dir.path()),
        vec![
            ("fixture.settings".into(), preferences.to_string()),
            (FIRST_SLOT.into(), "sk-synthetic-old".into()),
            (
                format!("nw.1.secret.model-key.{SECOND_ID}.{SECOND_REV}"),
                REVIEW_KEY.into(),
            ),
        ],
        Some(network.clone()),
    );
    open_model_manager(&mut app)?;
    app.press_ready("label:Use Second profile")?;
    assert_eq!(saved_preferences(dir.path())["active_model"], SECOND_ID);
    assert!(network.requests().is_empty());
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Review")?;
    common::review::press(&mut app, "id:extension-action-open-reading")?;
    app.wait_for("text:AI reading")?;
    app.answer_dialogs_myself();
    let dialogs = app.screen().dialogs().len();
    common::review::press(&mut app, "id:extension-action-generate-reading")?;
    app.wait_until("Review destination confirmation", GONE, |screen| {
        screen.dialogs().len() > dialogs
    })?;
    let confirmation = app
        .pending_dialog()
        .expect("Review requires explicit consent");
    let message = confirmation.message.as_deref().unwrap_or_default();
    assert!(
        message.contains(REVIEW_MODEL) && message.contains(REVIEW_URL),
        "selected destination shown before send"
    );
    assert!(network.requests().is_empty());
    app.answer_dialog(DialogAnswer::Press("Send".into()))?;
    app.wait_for("text:Selected model reviewed ¥120.00.")?;
    let requests = network.requests();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0]
            .headers
            .iter()
            .any(|(name, value)| name.eq_ignore_ascii_case("x-api-key") && value == REVIEW_KEY)
    );
    let nsh_core::platform::HttpBody::Bytes(body) = &requests[0].body else {
        panic!("JSON request")
    };
    let sent: Value = serde_json::from_slice(body).unwrap();
    assert_eq!(sent["model"], REVIEW_MODEL);
    assert_eq!(sent["max_tokens"], 8_000);
    assert!(!sent.to_string().contains("Profile review dinner"));
    Ok(())
}

#[test]
fn copy_model_keeps_the_endpoint_but_not_credentials_or_selection() -> Result<(), String> {
    let first = Provider::new(vec![]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), first.account(), None);
    open_model_manager(&mut app)?;
    app.press_ready("label:/^Edit model /")?;
    let endpoint = app
        .screen()
        .input_text("label:Base URL")?
        .unwrap()
        .to_owned();
    app.press_ready("text:Copy without API key")?;
    app.wait_for("text:Add model")?;
    assert_eq!(
        app.screen().input_text("label:Base URL")?,
        Some(endpoint.as_str())
    );
    assert_eq!(app.screen().input_text("label:API key")?, Some(""));
    app.press_ready("label:Back")?;
    let saved = saved_preferences(dir.path());
    assert_eq!(saved["models"].as_array().unwrap().len(), 1);
    assert_eq!(saved["active_model"], saved["models"][0]["id"]);
    Ok(())
}
