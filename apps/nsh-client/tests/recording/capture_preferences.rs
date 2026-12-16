//! Only explicit sends can transmit drafts; records are retrieved on demand.
use crate::common;
use common::{provider::*, *};

#[test]
fn typing_does_not_send_and_initial_context_skips_stored_examples() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let meal = food_meal("FavoriteNoodles", 120., Nutrients::new(200., 6., 30., 5.));
    let favorite = navi_health::favorite::Favorite::from_meal(
        &meal,
        "saved-noodles".into(),
        None,
        meal.logged_at_ms,
    );
    navi_health::store::save_favorite(&db, &favorite).unwrap();
    let model = Provider::new(vec![
        Reply::Tool(
            "read-favorites",
            "read_records",
            json!({"kind":"favorites"}),
        ),
        propose(vec![meal_record()]),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "my lunch")?;
    app.wait(Duration::from_millis(850))?;
    assert!(model.requests().is_empty());
    app.press_ready("label:Send message")?;
    wait_card(&mut app)?;
    let requests = model.requests();
    assert!(!requests[0].to_string().contains("FavoriteNoodles"));
    assert!(requests[1].to_string().contains("FavoriteNoodles"));
    let system = requests[0]["messages"][0]["content"].as_str().unwrap();
    let context = system
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| value.get("local_context").is_some())
        .unwrap();
    assert!(context["local_context"].get("recent_records").is_none());
    assert!(context["local_context"].get("favorites").is_none());
    assert!(context["local_context"].get("known_securities").is_none());
    Ok(())
}

#[test]
fn photo_and_text_draft_stay_local_across_navigation() -> Result<(), String> {
    let model = Provider::new(Vec::new());
    let (mut app, _) = start(model.account(), None);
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
