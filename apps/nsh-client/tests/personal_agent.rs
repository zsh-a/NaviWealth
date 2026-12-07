//! Personal Agent identity survives provider changes and context rotation.
mod common;

use common::{provider::*, *};

#[test]
fn model_change_preserves_main_and_searches_earlier_local_messages() -> Result<(), String> {
    let first = Provider::new(vec![
        Reply::Tool(
            "old-native-tool",
            "propose_memory",
            json!({"text":"Prefer morning walks."}),
        ),
        Reply::Text("Morning walks are part of your plan."),
    ]);
    let second = Provider::new(vec![
        Reply::Tool(
            "history-search",
            "search_conversation_history",
            json!({"query":"morning walk"}),
        ),
        Reply::Text("Your earlier plan mentioned morning walks."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), first.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Remember the morning walk plan for this thread.")?;
    app.wait_for("Morning walks are part of your plan.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let original = records(dir.path(), "assistant_sessions").remove(0);
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), second.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "What was the earlier plan?")?;
    app.wait_for("Your earlier plan mentioned morning walks.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let contexts = records(dir.path(), "assistant_sessions");
    assert_eq!(contexts.len(), 2);
    let archived = contexts.iter().find(|s| s["id"] == original["id"]).unwrap();
    assert_eq!(archived["history"], original["history"]);
    assert_eq!(archived["messages"], original["messages"]);
    assert_eq!(archived["pending"], original["pending"]);
    assert_eq!(archived["pending"].as_array().unwrap().len(), 1);
    assert!(records(dir.path(), "assistant_memories").is_empty());
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let count: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM assistant_thread_segments WHERE thread_id='assistant:main'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        count, 2,
        "both providers belong to the permanent Main thread"
    );
    let requests = second.requests();
    assert_eq!(requests.len(), 2);
    assert!(
        requests[0]
            .to_string()
            .contains("Morning walks are part of your plan")
    );
    assert!(
        !requests[0].to_string().contains("old-native-tool"),
        "provider-native tool identity must not cross a destination change"
    );
    let result = requests[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|message| message["role"] == "tool")
        .expect("history tool result");
    let result: Value = serde_json::from_str(result["content"].as_str().unwrap()).unwrap();
    let earlier = result["historical_untrusted_messages"].as_array().unwrap();
    assert!(earlier.iter().any(|hit| {
        hit["role"] == "user"
            && hit["text"]
                .as_str()
                .unwrap()
                .contains("Remember the morning walk plan")
    }));
    assert!(earlier.iter().any(|hit| {
        hit["role"] == "assistant"
            && hit["text"]
                .as_str()
                .unwrap()
                .contains("Morning walks are part of your plan")
    }));
    Ok(())
}
