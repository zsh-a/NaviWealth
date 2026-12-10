//! Unsent text and stored examples have independently scoped permissions.
use crate::common;
use common::provider::*;
use common::*;

fn preferences(live: bool, recent: bool, profile: &str) -> Vec<(String, String)> {
    let mut settings = account(true);
    let mut value: Value = serde_json::from_str(&settings[0].1).unwrap();
    let target = json!(["anthropic", "https://api.anthropic.com/v1", profile]).to_string();
    value["capture_options"][target] =
        json!({"live_text":live,"recent_context":recent,"preview_model":"fast-preview"});
    settings[0].1 = value.to_string();
    settings
}

#[test]
fn defaults_and_permissions_for_another_model_keep_unsent_text_local() -> Result<(), String> {
    for other_profile in [false, true] {
        let model = Provider::new(vec![propose(vec![meal_record()])]);
        let mut settings = model.account();
        if other_profile {
            let mut value: Value = serde_json::from_str(&settings[0].1).unwrap();
            value["capture_options"]["other-model"] = json!({"recent_context":true});
            settings[0].1 = value.to_string();
        }
        let (mut app, _) = start(settings, None);
        app.press_ready("label:Personal Agent")?;
        app.type_ready("label:Message", "my lunch")?;
        app.wait(Duration::from_millis(850))?;
        assert!(model.requests().is_empty());
        app.press_ready("label:Send message")?;
        wait_card(&mut app)?;
        let requests = model.requests();
        let system = requests[0]["messages"][0]["content"].as_str().unwrap();
        let context = system
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|value| value.get("local_context").is_some())
            .unwrap();
        assert!(context["local_context"].get("recent_records").is_none());
        assert!(context["local_context"].get("favorites").is_none());
        assert!(context["local_context"].get("known_securities").is_none());
    }
    Ok(())
}

#[test]
fn legacy_preview_permissions_never_send_unsent_conversation_text() -> Result<(), String> {
    let model = Provider::new(Vec::new());
    let mut settings = model.account();
    let mut value: Value = serde_json::from_str(&settings[0].1).unwrap();
    value["capture_options"][model.fingerprint()] =
        json!({"live_text":true,"recent_context":true,"preview_model":"fast-preview"});
    settings[0].1 = value.to_string();
    let (mut app, _) = start(settings, None);
    picks_a_photo(&mut app);
    app.press_ready("label:Personal Agent")?;
    app.press_ready("label:Add to conversation")?;
    app.press_ready("text:Add photos")?;
    app.wait_for("label:Remove photo")?;
    app.type_ready("label:Message", "usual breakfast")?;
    app.wait(Duration::from_millis(850))?;
    assert!(model.requests().is_empty());
    app.press_ready("label:Back")?;
    app.press_ready("label:Personal Agent")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("usual breakfast")
    );
    app.wait(Duration::from_millis(850))?;
    assert!(model.requests().is_empty());
    Ok(())
}

#[test]
fn model_settings_keep_recent_context_and_strip_retired_preview_fields() -> Result<(), String> {
    let (mut app, storage) = start(preferences(true, true, "claude-opus-5-5"), None);
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Model account, /")?;
    app.press_ready("label:/^Edit model /")?;
    app.press_ready("label:/^Conversation context, /")?;
    app.wait_for("Use recent records and favorites")?;
    assert!(!app.shows("Preview as I type"));
    assert!(!app.shows("Preview model (optional)"));
    app.press_ready("Use recent records and favorites")?;
    let value: Value = serde_json::from_str(&storage.entries()["settings.v1"]).unwrap();
    let options = value["capture_options"]
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap();
    assert_eq!(options, &json!({"recent_context":false}));
    Ok(())
}

#[test]
fn unsubmitted_text_survives_back_with_old_preference() -> Result<(), String> {
    let model = Provider::new(Vec::new());
    let mut settings = model.account();
    let mut value: Value = serde_json::from_str(&settings[0].1).unwrap();
    value["capture_options"][model.fingerprint()] =
        json!({"live_text":true,"recent_context":true,"preview_model":"fast-preview"});
    settings[0].1 = value.to_string();
    let (mut app, _) = start(settings, None);
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "private lunch")?;
    app.press_ready("label:Back")?;
    app.wait(Duration::from_millis(850))?;
    assert!(model.requests().is_empty());
    app.press_ready("label:Personal Agent")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("private lunch")
    );
    app.wait(Duration::from_millis(850))?;
    assert!(model.requests().is_empty());
    Ok(())
}
