//! Responses protocol settings and durable, explicitly confirmed capture flows.
use crate::common;
use common::{provider::*, *};

fn responses_account() -> Vec<(String, String)> {
    vec![
        ("fixture.settings".into(), model_settings(json!({"provider":"open_ai_responses", "base_url":"https://api.openai.com/v1", "model":"responses-test"})).to_string()),
        (FIRST_SLOT.into(), "sk-synthetic".into()),
    ]
}

fn active_profile(settings: &Value) -> &Value {
    settings["models"]
        .as_array()
        .unwrap()
        .iter()
        .find(|profile| profile["id"] == settings["active_model"])
        .unwrap()
}

fn credential_slot(profile: &Value) -> String {
    let id = profile["id"].as_str().unwrap();
    let revision = profile["credential_revision"].as_str().unwrap();
    format!("nw.1.secret.model-key.{id}.{revision}")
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

fn check_response(model: Option<&str>) -> Value {
    let mut reply = output_response(json!([{
        "id":"fc_probe", "call_id":"call_probe", "type":"function_call", "name":"check_connection",
        "arguments":json!({"status":"OK"}).to_string(), "status":"completed"
    }]));
    if let Some(model) = model {
        reply["model"] = json!(model);
    } else {
        reply.as_object_mut().unwrap().remove("model");
    }
    reply
}

fn body(request: &HttpRequest) -> Value {
    let nsh_core::platform::HttpBody::Bytes(bytes) = &request.body else {
        panic!("JSON request")
    };
    serde_json::from_slice(bytes).unwrap()
}

#[test]
fn model_picker_only_fetches_on_open_and_saves_the_selected_id() -> Result<(), String> {
    let stub = Arc::new(StubNetwork::new([(
        "GET https://api.openai.com/v1/models".into(),
        response(
            200,
            json!({"data":[{"id":"alpha"},{"id":"beta"},{"id":"beta"}]}),
        ),
    )]));
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), responses_account(), Some(stub.clone()));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^AI models, /")?;
    app.press_ready("label:Edit model responses-test")?;
    app.clear_ready("label:Model")?;
    assert!(stub.requests().is_empty());
    app.press_ready("label:Choose model")?;
    app.wait_for("role:option[beta]")?;
    app.type_ready("text:Search models", "bet")?;
    assert!(!app.screen().matches("role:option[alpha]")?);
    app.press_ready("role:option[beta]")?;
    app.press_ready("Save")?;
    assert_eq!(
        active_profile(&saved_preferences(dir.path()))["account"]["model"],
        "beta"
    );
    let requests = stub.requests();
    assert_eq!(requests.len(), 1);
    assert!(!requests[0].follow_redirects);
    assert!(
        requests[0]
            .headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("authorization") && v == "Bearer sk-synthetic")
    );
    Ok(())
}

#[test]
fn switching_hosts_drops_the_key_and_a_missing_catalog_allows_manual_entry() -> Result<(), String> {
    let stub = Arc::new(StubNetwork::new([(
        "GET http://localhost:8080/v1/models".into(),
        response(404, json!({})),
    )]));
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), responses_account(), Some(stub.clone()));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^AI models, /")?;
    app.press_ready("label:Edit model responses-test")?;
    app.press_ready("label:API protocol")?;
    app.press_ready("role:option[OpenAI Chat]")?;
    app.clear_ready("label:Base URL")?;
    app.type_ready("label:Base URL", "http://localhost:8080")?;
    app.press_ready("label:Choose model")?;
    app.wait_for("text:/Could not load models/")?;
    app.press_key("escape")?;
    app.clear_ready("label:Model")?;
    app.type_ready("label:Model", "local-model")?;
    app.press_ready("Save")?;
    assert_eq!(
        active_profile(&saved_preferences(dir.path()))["account"]["model"],
        "local-model"
    );
    let requests = stub.requests();
    assert_eq!(requests.len(), 1);
    assert!(
        !requests[0]
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("authorization"))
    );
    Ok(())
}

#[test]
fn anthropic_picker_requires_key_and_follows_provider_cursor() -> Result<(), String> {
    let stub = Arc::new(StubNetwork::new([
        (
            "GET https://api.anthropic.com/v1/models".into(),
            response(
                200,
                json!({"data":[{"id":"first"}],"has_more":true,"last_id":"first"}),
            ),
        ),
        (
            "GET https://api.anthropic.com/v1/models?after_id=first".into(),
            response(200, json!({"data":[{"id":"second"}]})),
        ),
    ]));
    let (mut app, _) = start(Vec::new(), Some(stub.clone()));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^AI models, /")?;
    app.press_ready("label:Choose model")?;
    app.wait_for("text:Enter your API key.")?;
    app.press_key("escape")?;
    assert!(stub.requests().is_empty());
    app.type_ready("text:Paste your key", "synthetic")?;
    app.press_ready("label:Choose model")?;
    app.wait_for("role:option[second]")?;
    app.press_ready("role:option[first]")?;
    let requests = stub.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests.iter().all(|r| {
        r.headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("x-api-key") && v == "synthetic")
    }));
    Ok(())
}

#[test]
fn settings_keep_custom_values_and_test_the_selected_responses_endpoint() -> Result<(), String> {
    let endpoint = "POST https://models.example.test/custom/v1/responses";
    let stub = Arc::new(StubNetwork::new([(
        endpoint.into(),
        response(200, check_response(Some("responses-test"))),
    )]));
    let mut entries = responses_account();
    let settings: Value = model_settings(
        json!({"provider":"open_ai_compatible", "base_url":"https://models.example.test/custom/v1", "model":"custom-image-model"}),
    );
    entries[0].1 = settings.to_string();
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), entries, Some(stub.clone()));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^AI models, /")?;
    app.press_ready("label:Edit model custom-image-model")?;
    app.press_ready("label:API protocol")?;
    app.press_key("escape")?;
    let unchanged: Value = saved_preferences(dir.path());
    assert_eq!(
        active_profile(&unchanged)["account"]["provider"],
        "open_ai_compatible"
    );
    app.press_ready("label:API protocol")?;
    app.press_ready("role:option[Anthropic]")?;
    app.press_ready("label:API protocol")?;
    app.press_ready("role:option[OpenAI Responses]")?;
    app.press_ready("label:Context window")?;
    app.press_ready("role:option[64K]")?;
    app.press_ready("label:Context window")?;
    app.press_ready("role:option[Custom]")?;
    app.type_ready("label:Custom window (tokens)", "128k")?;
    app.press_ready("Test model")?;
    app.wait_for("text:/requested custom-image-model and the service returned responses-test/")?;
    assert!(!app.screen().matches("text:/^Model ID matched/")?);
    assert_eq!(stub.requests().len(), 1);
    let request = body(&stub.requests()[0]);
    assert_eq!(request["model"], "custom-image-model");
    assert_eq!(request["tools"].as_array().unwrap().len(), 1);
    assert_eq!(request["tools"][0]["name"], "check_connection");
    assert_eq!(request["store"], false);
    assert!(request.get("messages").is_none());
    app.press_ready("Save")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:/^AI models, OpenAI Responses/")?;
    let entries = storage.entries();
    let settings: Value = saved_preferences(dir.path());
    assert_eq!(
        active_profile(&settings)["account"]["context_window"],
        131072
    );
    assert_eq!(
        active_profile(&settings)["account"]["provider"],
        "open_ai_responses"
    );
    assert_eq!(
        active_profile(&settings)["account"]["base_url"],
        "https://models.example.test/custom/v1"
    );
    assert_eq!(
        active_profile(&settings)["account"]["model"],
        "custom-image-model"
    );
    assert_eq!(
        entries[&credential_slot(active_profile(&settings))],
        "sk-synthetic"
    );
    assert!(!settings.to_string().contains("sk-synthetic"));
    app.press_ready("label:Back")?;
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries.into_iter().collect(), None);
    app.press_ready("label:Settings")?;
    app.wait_for("label:/^AI models, OpenAI Responses/")?;
    Ok(())
}

#[test]
fn responses_defaults_require_an_explicit_model_and_allow_a_keyless_local_server()
-> Result<(), String> {
    let endpoint = "POST http://localhost:8080/v1/responses";
    let stub = Arc::new(StubNetwork::new([(
        endpoint.into(),
        response(200, check_response(Some("local-image-model"))),
    )]));
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(stub.clone()));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^AI models, /")?;
    app.press_ready("label:API protocol")?;
    app.press_ready("role:option[OpenAI Responses]")?;
    // Nothing is kept until Save: switching the protocol stays a draft.
    assert!(
        saved_preferences(dir.path()).is_null() || {
            let kept: Value = saved_preferences(dir.path());
            kept["models"].as_array().is_none_or(Vec::is_empty) && kept["account"].is_null()
        }
    );
    app.clear_ready("text:https://api.openai.com/v1")?;
    app.type_ready("text:https://api.openai.com/v1", "http://localhost:8080/v1")?;
    app.type_ready("text:Select or enter a model ID", "local-image-model")?;
    // Test model checks the typed draft before it is saved.
    app.press_ready("Test model")?;
    app.wait_for("text:/^Model ID matched and tool call succeeded/")?;
    app.press_ready("Save")?;
    let entered: Value = saved_preferences(dir.path());
    assert_eq!(
        active_profile(&entered)["account"]["base_url"],
        "http://localhost:8080/v1"
    );
    assert_eq!(
        active_profile(&entered)["account"]["model"],
        "local-image-model"
    );
    let request = body(&stub.requests()[0]);
    assert_eq!(request["model"], "local-image-model");
    assert_eq!(request["store"], false);
    assert_eq!(
        active_profile(&entered)["account"]["provider"],
        "open_ai_responses"
    );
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
    meal["images"] = json!([1]);
    let model = Provider::responses(vec![
        Reply::Responses(vec![
            json!({"id":"rs_1", "type":"reasoning", "summary":[], "encrypted_content":"opaque-reasoning"}),
            json!({"id":"fc_call_1","type":"function_call","call_id":"call_1","name":"ask_user","arguments":request.to_string(),"status":"completed"}),
        ]),
        Reply::Responses(vec![
            json!({"id":"fc_call_2","type":"function_call","call_id":"call_2","name":"call_tool","arguments":json!({"name":"propose_record","arguments":proposal(vec![meal])}).to_string(),"status":"completed"}),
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
fn model_check_does_not_pass_on_missing_metadata_plain_ok_or_provider_rejection()
-> Result<(), String> {
    for (status, reply, expected) in [
        (200, check_response(None), "No model ID was available"),
        (200, message_response("OK".into()), "Tool check failed"),
        (
            400,
            json!({"error":{"code":"model_not_found","message":"private provider detail"}}),
            "Model not found",
        ),
        (
            403,
            json!({"error":{"type":"permission_error"}}),
            "HTTP 403",
        ),
        (
            400,
            json!({"error":{"code":"tools_not_supported"}}),
            "Tool calling is not supported",
        ),
    ] {
        let stub = Arc::new(StubNetwork::new([(
            "POST https://api.openai.com/v1/responses".into(),
            response(status, reply),
        )]));
        let (mut app, _) = start(responses_account(), Some(stub.clone()));
        app.press_ready("label:Settings")?;
        app.press_ready("label:/^AI models, /")?;
        app.press_ready("label:Edit model responses-test")?;
        app.press_ready("Test model")?;
        app.wait_for(&format!("text:/{expected}/"))?;
        assert!(!app.screen().matches("text:/^Model ID matched/")?);
        assert!(!app.screen().matches("text:/private provider detail/")?);
        assert_eq!(stub.requests().len(), 1);
    }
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
    app.press_ready("label:/^AI models, /")?;
    app.type_ready("text:Paste your key", "sk-ant-wrong")?;
    app.press_ready("Test model")?;
    app.wait_for("text:/Diagnostic code: HTTP 401/")?;
    app.on_dialog(|dialog| {
        assert_eq!(dialog.title.as_deref(), Some("Discard unsaved changes?"));
        nsh_testing::DialogAnswer::Press("Keep editing".into())
    });
    app.press_ready("label:Back")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Discard".into()));
    app.back()?;
    assert!(
        !storage
            .entries()
            .iter()
            .any(|(slot, value)| slot.starts_with("nw.1.secret.model-key.")
                && value.contains("sk-ant-wrong")),
        "a typed key is not kept without Save"
    );
    app.wait_for("label:/^AI models, Not set up/")?;
    Ok(())
}

#[test]
fn changing_model_keeps_service_access_and_invalidates_in_flight_test() -> Result<(), String> {
    let mut entries = responses_account();
    let service = json!(["openai_responses", "https://api.openai.com/v1"]).to_string();
    let grants = json!({(service):"chat"}).to_string();
    entries.push(("nw.1.assistant.access".into(), grants.clone()));
    let mut reply = response(200, check_response(Some("responses-test")));
    reply.delay = Duration::from_millis(600);
    let stub = Arc::new(StubNetwork::new([(
        "POST https://api.openai.com/v1/responses".into(),
        reply,
    )]));
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), entries, Some(stub));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^AI models, /")?;
    app.press_ready("label:Edit model responses-test")?;
    app.press_ready("Test model")?;
    app.clear_ready("label:Model")?;
    app.type_ready("label:Model", "replacement-model")?;
    app.wait(Duration::from_millis(750))?;
    assert!(!app.screen().matches("text:/^Model ID matched/")?);
    app.wait_for("text:Unsaved changes")?;
    app.press_ready("text:Save")?;
    let saved: Value = saved_preferences(dir.path());
    assert_eq!(
        active_profile(&saved)["account"]["model"],
        "replacement-model"
    );
    assert_eq!(storage.entries()["nw.1.assistant.access"], grants);
    assert_eq!(
        storage.entries()[&credential_slot(active_profile(&saved))],
        "sk-synthetic"
    );
    Ok(())
}

#[test]
fn confirmed_model_removal_revokes_its_key_and_consent_and_returns_to_attention()
-> Result<(), String> {
    let mut entries = responses_account();
    let service = json!(["openai_responses", "https://api.openai.com/v1"]).to_string();
    entries.push((
        "nw.1.assistant.access".into(),
        json!({(service):"chat", "another-target":"reviews"}).to_string(),
    ));
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^AI models, /")?;
    app.press_ready("label:Edit model responses-test")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Cancel".into()));
    app.press_ready("text:Remove model")?;
    let kept: Value = saved_preferences(dir.path());
    let slot = credential_slot(active_profile(&kept));
    assert_eq!(storage.entries()[&slot], "sk-synthetic");
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Remove".into()));
    app.press_ready("text:Remove model")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:AI models, Not set up")?;
    assert!(!storage.entries().contains_key(&slot));
    let saved: Value = saved_preferences(dir.path());
    assert!(saved["models"].as_array().is_none_or(Vec::is_empty));
    assert!(saved["active_model"].is_null());
    let consent: Value = serde_json::from_str(&storage.entries()["nw.1.assistant.access"]).unwrap();
    assert_eq!(consent, json!({"another-target":"reviews"}));
    Ok(())
}
