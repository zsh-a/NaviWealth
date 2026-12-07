//! Run the generated model-task package through the actual model transport adapter. Its result is
//! inert until a distinct owner action opens the ordinary native note draft.
#![cfg(feature = "extensions")]

mod common;
use common::*;
use rusqlite::Connection;

const INPUT: &str = "I delayed reading until bedtime.";
const MODEL_REPLY: &str = r#"{"title":"把读书安排提前","summary":"读书计划拖到睡前，开始得偏晚。","next-action":"明天晚饭后先读十分钟。"}"#;
const DRAFT: &str =
    "AI 复盘建议：把读书安排提前；读书计划拖到睡前，开始得偏晚。；下一步：明天晚饭后先读十分钟。";
const GENERATE: &str = "id:extension-action-generate";
const PROPOSE: &str = "id:extension-action-propose-note";
const MODEL_GRANT: &str = "text:/^Run declared AI tasks/";
const NOTE_GRANT: &str = "text:/^Prepare record drafts/";

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.press_ready(selector)
}

fn enter_source(app: &mut Headless, input: &str) -> Result<(), String> {
    app.wait_for("label:复盘原文")?;
    app.type_ready("label:复盘原文", input)?;
    ready(app, "Save 复盘原文")
}

fn granted(db: &Connection, permission: &str) -> bool {
    db.query_row(
        "SELECT granted FROM ext_grants WHERE ext='review-note-ai' AND permission=?1",
        [permission],
        |row| row.get(0),
    )
    .unwrap()
}

#[test]
fn generated_review_note_requires_consent_and_separate_native_draft_confirmation()
-> Result<(), String> {
    let manifest =
        navi_extensions::Package::parse(navi_extensions::examples::REVIEW_NOTE_AI)?.manifest;
    let dir = tempfile::tempdir().unwrap();
    let model = network(
        200,
        json!({
            "model":"claude-opus-5-5", "stop_reason":"tool_use", "content":[{
                "type":"tool_use", "id":"fixture-result", "name":"emit_result",
                "input":serde_json::from_str::<Value>(MODEL_REPLY).unwrap()
            }]
        }),
    );
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(model.clone()));
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "review-note-ai.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::REVIEW_NOTE_AI.to_vec()),
        )]
    });
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-review-note-ai")?;
    app.press_ready("text:AI 复盘笔记")?;
    let db = Connection::open(database_in(dir.path())).unwrap();
    let notes = || -> i64 {
        db.query_row("SELECT count(*) FROM review_notes", [], |row| row.get(0))
            .unwrap()
    };
    assert!(!granted(&db, "model-tasks"));
    assert!(!granted(&db, "propose-records"));
    app.press_ready("Open extension page")?;
    enter_source(&mut app, INPUT)?;
    app.wait_for("text:请在扩展权限中允许模型任务，才能生成 AI 建议。")?;
    assert!(!app.shows(GENERATE));
    assert!(model.requests().is_empty());
    app.press_ready("label:Back")?;
    app.press_ready(MODEL_GRANT)?;
    assert!(granted(&db, "model-tasks"));
    assert!(!granted(&db, "propose-records"));
    app.press_ready("Open extension page")?;
    enter_source(&mut app, INPUT)?;
    ready(&mut app, GENERATE)?;
    app.wait_for("Review model request")?;
    app.wait_for("Send to model")?;
    assert!(model.requests().is_empty());
    app.press_ready("Cancel")?;
    app.wait_for_gone("Review model request", GONE)?;
    assert!(model.requests().is_empty());
    ready(&mut app, GENERATE)?;
    app.wait_for("Send to model")?;
    assert!(model.requests().is_empty());
    ready(&mut app, "id:model-task-send")?;
    app.wait_for("text:把读书安排提前")?;
    app.wait_for_gone("Review model request", GONE)?;
    app.wait_for("text:下一步：明天晚饭后先读十分钟。")?;
    assert_eq!(model.requests().len(), 1);
    assert_eq!(notes(), 0);
    assert!(!app.shows(PROPOSE));
    app.wait_for("text:如需保存为复盘笔记，请单独授予笔记草稿权限。")?;

    // An edited source must not retain an AI suggestion tied to old text.
    app.clear_ready("label:复盘原文")?;
    enter_source(&mut app, "I read ten minutes before dinner.")?;
    app.wait_for_gone("text:把读书安排提前", GONE)?;
    assert_eq!(model.requests().len(), 1);
    app.press_ready("label:Back")?;
    app.press_ready(NOTE_GRANT)?;
    assert!(granted(&db, "propose-records"));
    app.press_ready("Open extension page")?;
    enter_source(&mut app, INPUT)?;
    ready(&mut app, GENERATE)?;
    app.wait_for("Send to model")?;
    assert_eq!(model.requests().len(), 1);
    ready(&mut app, "id:model-task-send")?;
    app.wait_for("text:把读书安排提前")?;
    app.wait_for_gone("Review model request", GONE)?;
    app.wait_for(PROPOSE)?;
    assert_eq!(notes(), 0);
    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    for request in &requests {
        let nsh_core::platform::HttpBody::Bytes(bytes) = &request.body else {
            panic!("model request body must be JSON bytes");
        };
        let wire: Value = serde_json::from_slice(bytes).unwrap();
        let messages = wire["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 1);
        let user = &messages[0];
        assert_eq!(user["role"], "user");
        let content = &user["content"];
        let text = content.as_str().unwrap_or_else(|| {
            let parts = content.as_array().unwrap();
            assert_eq!(parts.len(), 1);
            parts[0]["text"].as_str().unwrap()
        });
        assert_eq!(
            serde_json::from_str::<Value>(text).unwrap(),
            json!({"text":INPUT})
        );
    }
    ready(&mut app, PROPOSE)?;
    app.wait_for("Confirm and save")?;
    assert_eq!(notes(), 0);
    app.press_ready("Confirm and save")?;
    app.wait_for("Saved 1 record")?;
    assert_eq!(
        db.query_row::<String, _, _>("SELECT text FROM review_notes", [], |row| row.get(0))
            .unwrap(),
        DRAFT
    );
    app.press_ready("Undo")?;
    app.wait_for("Save undone")?;
    assert_eq!(notes(), 0);

    app.wait_for("label:Conversations")?;
    app.press_ready("label:Conversations")?;
    app.press_ready("text:AI task · 整理复盘建议 >> nth=0")?;
    app.wait_for(&format!(
        "text:{} · v{} · claude-opus-5-5",
        manifest.name, manifest.version
    ))?;
    app.wait_for("text:把读书安排提前")?;
    app.wait_for("text:明天晚饭后先读十分钟。")?;
    app.press_ready("Show sent data")?;
    app.wait_for("text:Task instructions")?;
    app.wait_for(&format!("text:{INPUT}"))?;
    assert_eq!(
        model.requests().len(),
        2,
        "reading a receipt never replays a task"
    );
    Ok(())
}
