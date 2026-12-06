//! Host-owned model task cancellation and response validation through the real
//! bounded text completion path. A stopped or stale worker never writes a receipt.
#![cfg(feature = "extensions")]

mod common;
use common::provider::records;
use common::*;
use nsh_core::platform::Lifecycle;
use nsh_testing::StubRoute;

const INPUT: &str = "I wrote a reflection.";
const VALID: &str = r#"{"title":"Fixture completed title","summary":"A short summary.","next-action":"Read again."}"#;
const INVALID: &str = r#"{"title":"Unvalidated title","summary":"Missing required field."}"#;
const GRANT: &str = "text:/^Run declared AI tasks/";
const GENERATE: &str = "id:extension-action-generate";

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.press_ready(selector)
}

fn source(app: &mut Headless) -> Result<(), String> {
    app.wait_for("label:复盘原文")?;
    app.type_ready("label:复盘原文", INPUT)?;
    ready(app, "Save 复盘原文")
}

fn setup(app: &mut Headless) -> Result<(), String> {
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
    app.press_ready(GRANT)?;
    app.press_ready("Open extension page")?;
    source(app)
}

fn model_response(value: &str) -> Value {
    json!({"model":"fixture-model","stop_reason":"tool_use","content":[{
        "type":"tool_use","id":"fixture-result","name":"emit_result",
        "input":serde_json::from_str::<Value>(value).unwrap()
    }]})
}

fn receipts(path: &std::path::Path) -> usize {
    records(path, "assistant_sessions")
        .iter()
        .flat_map(|session| session["messages"].as_array().into_iter().flatten())
        .filter(|message| !message["model_task_receipt"].is_null())
        .count()
}

#[test]
fn stopped_invalid_and_background_model_tasks_never_deliver_or_persist_late_output()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (send_held, held) = std::sync::mpsc::channel();
    let requests = std::sync::atomic::AtomicUsize::new(0);
    let model = Arc::new(StubNetwork::new([(
        MESSAGES.to_owned(),
        StubRoute::Handler(Arc::new(move |_, reply| {
            if requests.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 1 {
                reply.send(response(200, model_response(INVALID)));
            } else {
                send_held.send(reply).unwrap();
            }
        })),
    )]));
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(model.clone()));
    setup(&mut app)?;
    ready(&mut app, GENERATE)?;
    app.wait_for("Review model request")?;
    assert!(model.requests().is_empty());
    app.wait_for("text:/I wrote a reflection/")?;
    assert!(!app.shows("sk-test-key"));
    ready(&mut app, "id:model-task-send")?;
    app.wait_for("id:model-task-stop")?;
    let stopped_reply = held
        .recv_timeout(GONE)
        .map_err(|_| "Model request not sent")?;
    ready(&mut app, "id:model-task-stop")?;
    app.wait_for_gone("Review model request", GONE)?;
    stopped_reply.send(response(200, model_response(VALID)));
    app.wait(Duration::from_millis(100))?;
    assert_eq!(receipts(dir.path()), 0);
    assert!(!app.shows("Fixture completed title"));

    ready(&mut app, GENERATE)?;
    ready(&mut app, "id:model-task-send")?;

    app.wait_for("Could not complete the extension action.")?;
    assert_eq!(receipts(dir.path()), 0);
    assert!(!app.shows("Unvalidated title"));

    ready(&mut app, GENERATE)?;
    ready(&mut app, "id:model-task-send")?;
    app.wait_for("id:model-task-stop")?;
    let stale_reply = held
        .recv_timeout(GONE)
        .map_err(|_| "Model request not sent")?;
    app.set_environment("background", |environment| {
        environment.lifecycle = Lifecycle::Background
    })?;
    app.wait_for_gone("Review model request", GONE)?;
    stale_reply.send(response(200, model_response(VALID)));
    app.set_environment("foreground", |environment| {
        environment.lifecycle = Lifecycle::Active
    })?;
    app.wait(Duration::from_millis(100))?;
    assert_eq!(
        model.requests().len(),
        3,
        "foreground must not replay a stopped request"
    );
    assert_eq!(receipts(dir.path()), 0);
    assert!(!app.shows("Fixture completed title"));

    app.press_ready("label:Back")?;
    app.press_ready(GRANT)?;
    app.press_ready("Open extension page")?;
    source(&mut app)?;
    app.wait_for("text:请在扩展权限中允许模型任务，才能生成 AI 建议。")?;
    assert!(!app.shows(GENERATE));
    assert_eq!(model.requests().len(), 3);
    Ok(())
}

#[test]
fn valid_model_receipt_survives_a_rejected_extension_continuation() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let model = network(200, model_response(r#"{"summary":"Keep this receipt"}"#));
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(model.clone()));
    let package=json!({
        "format":1,
        "manifest":{
            "id":"model-receipt-fixture","name":"Model receipt fixture","version":"1","api":"2",
            "slots":["extension-page"],"permissions":["model-tasks"],
            "model_tasks":[{"id":"summarize","label":"Summarize fixture","instructions":"Summarize this text.",
                "input":[{"name":"text","type":"text"}],"output":[{"name":"summary","type":"text"}],
                "max_output_tokens":128}]
        },
        "script":r#"function handle({slot,api}) {
            const event=api.event;
            if(event?.type==='model-result') {
                if(event.value.summary==='Keep this receipt') return {storage:{forbidden:event.value.summary}};
                return {views:[{slot,view:{type:'text',text:event.value.summary}}]};
            }
            if(event?.type==='action') return {effect:{type:'model',id:'request',task:'summarize',input:{text:'Exact reviewed input'}}};
            return {views:[{slot,view:{type:'button',label:'Request fixture model',action:'request'}}]};
        }"#,
        "contracts":[
            {"id":"view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"storage":{}},
                "event":{"type":"action","id":"request"},
                "expected":{"effect":{"type":"model","id":"request","task":"summarize","input":{"text":"Exact reviewed input"}}}}},
            {"id":"view-2","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-06","scope":{"type":"page"},"storage":{}},
                "event":{"type":"model-result","id":"request","task":"summarize","value":{"summary":"Sample"}},
                "expected":{"views":[{"slot":"extension-page","view":{"type":"text","text":"Sample"}}]}}}]}).to_string().into_bytes();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "model.nwx",
            "application/json",
            ImageData::new(package.clone()),
        )]
    });
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-model-receipt-fixture")?;
    app.press_ready("text:Model receipt fixture")?;
    app.press_ready(GRANT)?;
    app.press_ready("Open extension page")?;
    ready(&mut app, "Request fixture model")?;
    app.wait_for("Review model request")?;
    assert!(model.requests().is_empty());
    ready(&mut app, "id:model-task-send")?;
    app.wait_for("Could not complete the extension action.")?;
    assert_eq!(model.requests().len(), 1);
    assert_eq!(receipts(dir.path()), 1);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let storage=i64::from(db.query_row("SELECT EXISTS(SELECT 1 FROM ext_storage WHERE ext='model-receipt-fixture' AND body LIKE '%forbidden%')",[],|r|r.get::<_,bool>(0)).unwrap());
    assert_eq!(storage, 0);
    let sessions = records(dir.path(), "assistant_sessions");
    let receipt = sessions
        .iter()
        .flat_map(|session| session["messages"].as_array().into_iter().flatten())
        .map(|message| &message["model_task_receipt"])
        .find(|receipt| !receipt.is_null())
        .unwrap();
    assert_eq!(receipt["input"], json!({"text":"Exact reviewed input"}));
    assert_eq!(receipt["value"], json!({"summary":"Keep this receipt"}));
    assert_eq!(receipt["source"]["id"], "model-receipt-fixture");
    Ok(())
}
