//! Responses protocol settings and durable, explicitly confirmed capture flows.
use crate::common;
use common::provider::*;
use common::*;

fn responses_account() -> Vec<(String, String)> {
    let fingerprint = json!([
        "openai_responses",
        "https://api.openai.com/v1",
        "responses-test"
    ])
    .to_string();
    vec![
        ("settings.v1".into(), json!({
            "account": {"provider":"open_ai_responses", "base_url":"https://api.openai.com/v1", "model":"responses-test"},
            "trusted_capture":[fingerprint],
        }).to_string()),
        ("secret.model-key.v1".into(), "sk-synthetic".into()),
    ]
}

fn output_response(output: Value) -> Value {
    json!({"id":"resp-test", "object":"response", "status":"completed", "model":"responses-test", "output":output})
}

fn message_response(text: String) -> Value {
    output_response(
        json!([{"type":"message", "id":"msg-final", "role":"assistant", "status":"completed",
        "content":[{"type":"output_text", "text":text, "annotations":[]}]}]),
    )
}

fn body(request: &HttpRequest) -> Value {
    let nsh_core::platform::HttpBody::Bytes(bytes) = &request.body else {
        panic!("JSON request")
    };
    serde_json::from_slice(bytes).unwrap()
}

#[test]
fn settings_keep_custom_values_and_test_the_selected_responses_endpoint() -> Result<(), String> {
    let endpoint = "POST https://models.example.test/custom/v1/responses";
    let stub = Arc::new(StubNetwork::new([(
        endpoint.into(),
        response(200, message_response("OK".into())),
    )]));
    let mut entries = responses_account();
    let settings: Value = json!({"account": {"provider":"open_ai_compatible", "base_url":"https://models.example.test/custom/v1", "model":"custom-image-model"}});
    entries[0].1 = settings.to_string();
    let (mut app, storage) = start(entries, Some(stub.clone()));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Model account, /")?;
    app.press_ready("label:API protocol")?;
    app.press_key("escape")?;
    let unchanged: Value = serde_json::from_str(&storage.entries()["settings.v1"]).unwrap();
    assert_eq!(unchanged["account"]["provider"], "open_ai_compatible");
    app.press_ready("label:API protocol")?;
    app.press_ready("role:option[Anthropic]")?;
    app.press_ready("label:API protocol")?;
    app.press_ready("role:option[OpenAI Responses]")?;
    app.press_ready("Test connection")?;
    app.wait_for("text:/^Connected/")?;
    assert_eq!(stub.requests().len(), 1);
    let request = body(&stub.requests()[0]);
    assert_eq!(request["model"], "custom-image-model");
    assert_eq!(request["store"], false);
    assert!(request.get("messages").is_none());
    app.press_ready("Save")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:/^Model account, OpenAI Responses/")?;
    let entries = storage.entries();
    let settings: Value = serde_json::from_str(&entries["settings.v1"]).unwrap();
    assert_eq!(settings["account"]["provider"], "open_ai_responses");
    assert_eq!(
        settings["account"]["base_url"],
        "https://models.example.test/custom/v1"
    );
    assert_eq!(settings["account"]["model"], "custom-image-model");
    assert_eq!(entries["secret.model-key.v1"], "sk-synthetic");
    assert!(!entries["settings.v1"].contains("sk-synthetic"));
    app.press_ready("label:Back")?;
    drop(app);
    let (mut app, _) = start(entries.into_iter().collect(), None);
    app.press_ready("label:Settings")?;
    app.wait_for("label:/^Model account, OpenAI Responses/")?;
    Ok(())
}

#[test]
fn responses_defaults_require_an_explicit_model_and_allow_a_keyless_local_server()
-> Result<(), String> {
    let endpoint = "POST http://localhost:8080/v1/responses";
    let stub = Arc::new(StubNetwork::new([(
        endpoint.into(),
        response(200, message_response("OK".into())),
    )]));
    let (mut app, storage) = start(Vec::new(), Some(stub.clone()));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Model account, /")?;
    app.press_ready("label:API protocol")?;
    app.press_ready("role:option[OpenAI Responses]")?;
    // Nothing is kept until Save: switching the protocol stays a draft.
    assert!(
        !storage.entries().contains_key("settings.v1") || {
            let kept: Value = serde_json::from_str(&storage.entries()["settings.v1"]).unwrap();
            kept["account"].is_null()
        }
    );
    app.clear_ready("text:https://api.openai.com/v1")?;
    app.type_ready("text:https://api.openai.com/v1", "http://localhost:8080/v1")?;
    app.type_ready("text:A model that accepts images", "local-image-model")?;
    // Test connection checks the typed draft before it is saved.
    app.press_ready("Test connection")?;
    app.wait_for("text:/^Connected/")?;
    app.press_ready("Save")?;
    let entered: Value = serde_json::from_str(&storage.entries()["settings.v1"]).unwrap();
    assert_eq!(entered["account"]["base_url"], "http://localhost:8080/v1");
    assert_eq!(entered["account"]["model"], "local-image-model");
    let request = body(&stub.requests()[0]);
    assert_eq!(request["model"], "local-image-model");
    assert_eq!(request["store"], false);
    let entries = storage.entries();
    let settings: Value = serde_json::from_str(&entries["settings.v1"]).unwrap();
    assert_eq!(settings["account"]["provider"], "open_ai_responses");
    Ok(())
}

#[test]
fn responses_choice_and_native_reasoning_survive_restart_and_image_followup() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let request = json!({"questions":[{
        "id":"decision", "text":"Does the label describe this meal?", "reason":"The serving size needs confirmation.", "required":true,
        "options":[{"id":"same", "label":"Same meal", "description":"The label belongs to the photographed meal"}]
    }]});
    let mut meal = meal_record();
    meal["meal"]["source_image"] = json!(1);
    let model = Provider::responses(vec![
        Reply::Responses(vec![
            json!({"id":"rs_1", "type":"reasoning", "summary":[], "encrypted_content":"opaque-reasoning"}),
            json!({"id":"fc_call_1","type":"function_call","call_id":"call_1","name":"ask_user","arguments":request.to_string(),"status":"completed"}),
        ]),
        Reply::Responses(vec![
            json!({"id":"fc_call_2","type":"function_call","call_id":"call_2","name":"propose_record","arguments":proposal(vec![meal]).to_string(),"status":"completed"}),
        ]),
    ]);
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    attach_photo(&mut app)?;
    app.press_ready("label:Send message")?;
    app.wait_for("Does the label describe this meal?")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("label:Same meal")?;
    assert_eq!(model.requests().len(), 1);
    assert!(stored_meals(dir.path()).is_empty());
    let kept = records(dir.path(), "assistant_sessions")[0].clone();
    assert!(kept.to_string().contains("opaque-reasoning"));
    assert!(kept.to_string().contains("same"));
    drop(app);
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    app.wait_for("Does the label describe this meal?")?;
    let mut detail = Cursor::new(Vec::new());
    RgbImage::from_pixel(48, 128, image::Rgb([240, 240, 240]))
        .write_to(&mut detail, ImageFormat::Png)
        .unwrap();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "label.png",
            "image/png",
            ImageData::new(detail.get_ref().clone()),
        )]
    });
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_for("label:Remove photo")?;
    app.press_ready("Continue")?;
    wait_card(&mut app)?;
    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0]["store"], false);
    assert_eq!(requests[1]["store"], false);
    let input = requests[1]["input"].as_array().unwrap();
    assert!(
        input
            .iter()
            .any(|i| i["type"] == "reasoning" && i["encrypted_content"] == "opaque-reasoning")
    );
    assert!(
        input
            .iter()
            .any(|i| i["type"] == "function_call" && i["call_id"] == "call_1")
    );
    assert!(
        input
            .iter()
            .any(|i| i["type"] == "function_call_output" && i["call_id"] == "call_1")
    );
    assert!(requests[1].to_string().contains("Same meal"));
    assert!(stored_meals(dir.path()).is_empty());
    app.press_ready("text:Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(stored_meals(dir.path()).len(), 1);
    Ok(())
}

#[test]
fn a_failed_test_reports_its_code_and_an_unsaved_key_never_becomes_active() -> Result<(), String> {
    let stub = network(
        401,
        json!({"type":"error","error":{"type":"authentication_error","message":"bad key"}}),
    );
    let (mut app, storage) = start(Vec::new(), Some(stub));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Model account, /")?;
    app.type_ready("text:Paste your key", "sk-ant-wrong")?;
    app.press_ready("Test connection")?;
    app.wait_for("text:/Code HTTP 401$/")?;
    app.wait_for("text:Save a valid account to use AI features.")?;
    app.on_dialog(|dialog| {
        assert_eq!(dialog.title.as_deref(), Some("Discard unsaved changes?"));
        nsh_testing::DialogAnswer::Press("Keep editing".into())
    });
    app.press_ready("label:Back")?;
    app.wait_for("text:Save a valid account to use AI features.")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Discard".into()));
    app.back()?;
    assert!(
        !storage
            .entries()
            .get("secret.model-key.v1")
            .is_some_and(|k| k.contains("sk-ant-wrong")),
        "a typed key is not kept without Save"
    );
    app.wait_for("label:/^Model account, Not set up/")?;
    Ok(())
}

#[test]
fn changing_model_clears_session_send_exemptions_and_invalidates_in_flight_test()
-> Result<(), String> {
    let mut entries = responses_account();
    let mut settings: Value = serde_json::from_str(&entries[0].1).unwrap();
    settings["send_check_off"] = json!(["old-conversation"]);
    entries[0].1 = settings.to_string();
    let mut reply = response(200, message_response("OK".into()));
    reply.delay = Duration::from_millis(600);
    let stub = Arc::new(StubNetwork::new([(
        "POST https://api.openai.com/v1/responses".into(),
        reply,
    )]));
    let (mut app, storage) = start(entries, Some(stub));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Model account, /")?;
    app.press_ready("Test connection")?;
    app.clear_ready("label:Model")?;
    app.type_ready("label:Model", "replacement-model")?;
    app.wait(Duration::from_millis(750))?;
    assert!(!app.shows("text:/^Connected/"));
    app.wait_for("text:Unsaved account changes")?;
    app.press_ready("text:Save")?;
    let saved: Value = serde_json::from_str(&storage.entries()["settings.v1"]).unwrap();
    assert_eq!(saved["account"]["model"], "replacement-model");
    assert!(saved["send_check_off"].is_null());
    assert_eq!(storage.entries()["secret.model-key.v1"], "sk-synthetic");
    Ok(())
}

#[test]
fn confirmed_model_removal_revokes_its_key_and_consent_and_returns_to_attention()
-> Result<(), String> {
    let mut entries = responses_account();
    let fingerprint = json!([
        "openai_responses",
        "https://api.openai.com/v1",
        "responses-test"
    ])
    .to_string();
    entries.push((
        "assistant.consent.v3".into(),
        json!([fingerprint, "another-target"]).to_string(),
    ));
    let (mut app, storage) = start(entries, None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Model account, /")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Cancel".into()));
    app.press_ready("text:Remove model account")?;
    assert_eq!(storage.entries()["secret.model-key.v1"], "sk-synthetic");
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Remove".into()));
    app.press_ready("text:Remove model account")?;
    app.wait_for("label:/^Connect a model account, /")?;
    assert!(!storage.entries().contains_key("secret.model-key.v1"));
    let saved: Value = serde_json::from_str(&storage.entries()["settings.v1"]).unwrap();
    assert!(saved["account"].is_null());
    let consent: Value = serde_json::from_str(&storage.entries()["assistant.consent.v3"]).unwrap();
    assert_eq!(consent, json!(["another-target"]));
    Ok(())
}
