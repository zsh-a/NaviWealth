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

fn legacy_account(provider: &Provider) -> Value {
    let settings: Value = serde_json::from_str(&provider.account()[0].1).unwrap();
    settings["account"].clone()
}

fn second_account(provider: &Provider) -> Value {
    let mut account = legacy_account(provider);
    account["model"] = json!(SECOND_MODEL);
    account
}

fn settings(storage: &MemoryStorage) -> Value {
    serde_json::from_str(&storage.entries()["settings.v1"]).unwrap()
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
    if id == "legacy" && revision == "legacy" {
        "secret.model-key.v1".into()
    } else {
        format!("secret.model-key.v2.{id}.{revision}")
    }
}

fn fingerprint(account: &Value) -> String {
    json!(["openai", account["base_url"], account["model"]]).to_string()
}

fn open_model_manager(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Model account, /")?;
    app.wait_for("text:Add model")
}

fn add_second_model(app: &mut Headless, provider: &Provider) -> Result<(), String> {
    app.press_ready("text:Add model")?;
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
    let mut prefs = first.account();
    let mut kept: Value = serde_json::from_str(&prefs[0].1).unwrap();
    kept["ask_before_send"] = json!(true);
    prefs[0].1 = kept.to_string();
    let (mut app, storage) = start_in(Some(dir.path()), prefs, None);
    app.press_ready("label:Personal Agent")?;
    app.on_dialog(|dialog| {
        assert!(format!("{dialog:?}").contains("Send this message?"));
        DialogAnswer::Press("Send, stop asking here".into())
    });
    send(&mut app, "Remember my walking plan.")?;
    app.wait_for("The first profile remembers the walking plan.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(
        first.authorization_headers(),
        [Some(format!("Bearer {FIRST_KEY}"))]
    );
    let original = records(dir.path(), "assistant_sessions").remove(0);
    assert_eq!(
        settings(&storage)["send_check_off"],
        json!(["assistant:main"])
    );
    app.press_ready("label:/^Switch model, /")?;
    app.press_ready("text:Manage models")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Add model")?;
    add_second_model(&mut app, &second)?;
    let unsaved = settings(&storage);
    assert_eq!(unsaved["models"].as_array().unwrap().len(), 1);
    assert!(!storage.entries().values().any(|value| value == SECOND_KEY));
    app.press_ready("Save")?;
    let saved = settings(&storage);
    assert_eq!(saved["models"].as_array().unwrap().len(), 2);
    assert_eq!(
        saved["active_model"], "legacy",
        "adding a model never silently switches the destination"
    );
    assert!(
        saved["account"].is_null(),
        "single-account metadata retired after migration"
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
    // Editing sharing for this inactive profile does not enable it for the default.
    app.press_ready("label:/^Conversation context, /")?;
    app.press_ready("Use recent records and favorites")?;
    let scoped = settings(&storage);
    let second_scope = fingerprint(&second_destination);
    assert_eq!(
        scoped["capture_options"][&second_scope]["recent_context"],
        true
    );
    assert!(scoped["capture_options"][first.fingerprint()].is_null());
    assert_eq!(scoped["active_model"], "legacy");
    app.press_ready("label:Back")?; // Editor → manager.
    app.press_ready("label:Back")?; // Manage models opened from the Agent.
    app.wait_for("label:Message")?;
    choose_model(&mut app, SECOND_NAME)?;
    assert_eq!(settings(&storage)["active_model"], second_id);
    assert!(settings(&storage)["send_check_off"].is_null());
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
        if description.contains("Send to your configured model?") {
            DialogAnswer::Press("Agree and send".into())
        } else {
            assert!(
                description.contains("Send this message?"),
                "the prior model's quiet choice did not carry over"
            );
            DialogAnswer::Press("Send".into())
        }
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
        serde_json::from_str(&storage.entries()["assistant.consent.v3"]).unwrap();
    assert!(
        stored_consent
            .as_array()
            .unwrap()
            .contains(&json!(first.fingerprint()))
    );
    assert!(
        stored_consent
            .as_array()
            .unwrap()
            .contains(&json!(fingerprint(&second_destination)))
    );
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
    app.wait_for("label:/^Switch model, Second profile/")?;
    app.wait_for("The second profile sees the same thread.")?;
    app.press_ready("label:Back")?;
    open_model_manager(&mut app)?;
    app.press_ready("label:Edit model Second profile")?;
    app.on_dialog(|_| DialogAnswer::Press("Remove".into()));
    app.press_ready("text:Remove model")?;
    let saved = settings(&storage);
    assert_eq!(saved["models"].as_array().unwrap().len(), 1);
    assert_eq!(saved["active_model"], "legacy");
    assert_eq!(storage.entries()[&first_slot], FIRST_KEY);
    assert!(!storage.entries().contains_key(&second_slot));
    assert!(saved["capture_options"][&second_scope].is_null());
    let stored_consent: Value =
        serde_json::from_str(&storage.entries()["assistant.consent.v3"]).unwrap();
    assert_eq!(stored_consent, json!([first.fingerprint()]));
    app.press_ready("label:Back")?; // Manager → Settings.
    app.press_ready("label:Back")?; // Settings → home.
    app.press_ready("label:Personal Agent")?;
    app.on_dialog(|dialog| {
        assert!(format!("{dialog:?}").contains("Send this message?"));
        DialogAnswer::Press("Send".into())
    });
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
            {"id":"legacy", "name":"First profile", "account":legacy_account(&first), "credential_revision":"legacy"},
            {"id":SECOND_ID, "name":SECOND_NAME, "account":second_account(&second), "credential_revision":SECOND_REV},
        ],
        "active_model":"legacy",
    });
    let (mut app, storage) = start(
        vec![
            ("settings.v1".into(), prefs.to_string()),
            ("secret.model-key.v1".into(), FIRST_KEY.into()),
            (
                format!("secret.model-key.v2.{SECOND_ID}.{SECOND_REV}"),
                SECOND_KEY.into(),
            ),
            (
                "assistant.consent.v3".into(),
                json!([first.fingerprint()]).to_string(),
            ),
        ],
        None,
    );
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Stay on this model while I work.")?;
    first.wait_for_requests(1)?;
    app.wait_for("text:Stop")?;
    assert!(
        !app.screen().enabled("label:/^Switch model, /")?,
        "the model chooser cannot interrupt a running request"
    );
    assert_eq!(settings(&storage)["active_model"], "legacy");
    assert!(second.requests().is_empty());
    app.press_ready("text:Stop")?;
    app.wait_for_gone("text:Stop", GONE)?;
    choose_model(&mut app, SECOND_NAME)?;
    assert_eq!(settings(&storage)["active_model"], SECOND_ID);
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
            {"id":"legacy", "name":"First profile", "account":{"provider":"anthropic", "base_url":"https://api.anthropic.com/v1", "model":"old-review"}, "credential_revision":"legacy"},
            {"id":SECOND_ID, "name":SECOND_NAME, "account":{"provider":"anthropic", "base_url":REVIEW_URL, "model":REVIEW_MODEL}, "credential_revision":SECOND_REV},
        ],
        "active_model":"legacy"
    });
    let (mut app, storage) = start_in(
        Some(dir.path()),
        vec![
            ("settings.v1".into(), preferences.to_string()),
            ("secret.model-key.v1".into(), "sk-synthetic-old".into()),
            (
                format!("secret.model-key.v2.{SECOND_ID}.{SECOND_REV}"),
                REVIEW_KEY.into(),
            ),
        ],
        Some(network.clone()),
    );
    open_model_manager(&mut app)?;
    app.press_ready("label:Use Second profile")?;
    assert_eq!(settings(&storage)["active_model"], SECOND_ID);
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
    assert!(!sent.to_string().contains("Profile review dinner"));
    Ok(())
}
