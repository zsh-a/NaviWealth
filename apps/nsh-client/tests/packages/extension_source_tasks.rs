//! A stopped or stale public source request never delivers late data.
use crate::common;
use common::*;
use nsh_core::platform::Lifecycle;
use nsh_testing::StubRoute;

const ACTION: &str = "id:extension-action-search";
const REVIEW: &str = "Review source request";
const QUERY: &str = "bounded query";
const URL: &str = "https://api.search.brave.com/res/v1/web/search?q=bounded+query&count=5";

fn brave(key: &str) -> Vec<(String, String)> {
    vec![(
        "nw.1.secret.assistant-search".into(),
        json!({"provider":"Brave","key":key}).to_string(),
    )]
}

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.press_ready(selector)
}
fn reply() -> StubResponse {
    response(
        200,
        json!({"web":{"results":[{"url":"https://example.org/reference","title":"Late fixture title","description":"Do not deliver a stale search."}]}}),
    )
}

fn setup(app: &mut Headless) -> Result<(), String> {
    pick_extension_source(
        app,
        "source-task-probe.nshpkg",
        include_bytes!("../fixtures/extensions/source-task-probe.json"),
    );
    app.open_extension_manager()?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-source-task-probe")?;
    app.press_ready("text:Source task probe")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Search public sources/")?;
    app.press_ready("Open extension page")?;
    app.wait_for("label:Test query")?;
    app.type_ready("label:Test query", QUERY)?;
    ready(app, "Save Test query")?;
    Ok(())
}

#[test]
fn custom_provider_uses_the_reviewed_endpoint_and_new_key_only() -> Result<(), String> {
    let network = Arc::new(StubNetwork::new([(
        "POST https://example.org/find".into(),
        raw(
            200,
            r#"{"results":[{"url":"https://example.com/item","title":"Custom result","snippet":"lead"}]}"#,
        ),
    )]));
    let (mut app, _) = start_in(None, brave("old-key"), Some(network.clone()));
    app.press_ready("label:Settings")?;
    app.press_ready("label:/^Web search, Brave/")?;
    app.press_ready("label:Search provider")?;
    app.press_ready("role:option[Custom]")?;
    assert_eq!(app.screen().input_text("label:API key")?, Some(""));
    app.type_ready("label:Base URL", "https://example.org/find?key=ignored")?;
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for("text:/^Enter an HTTPS URL/")?;
    assert!(network.requests().is_empty());
    app.clear_ready("label:Base URL")?;
    app.type_ready("label:Base URL", "https://example.org/find")?;
    app.type_ready("label:API key", "new-key")?;
    app.press_ready("label:Method")?;
    app.press_ready("role:option[POST JSON]")?;
    app.press_ready("task-sheet >> text:Save")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("label:/^Web search, example.org/")?;
    app.press_ready("label:Back")?;
    setup(&mut app)?;
    ready(&mut app, ACTION)?;
    app.wait_for(REVIEW)?;
    app.wait_for("text:https://example.org/find")?;
    assert!(network.requests().is_empty());
    ready(&mut app, "id:source-task-search")?;
    app.wait_for("Custom result")?;
    let requests = network.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert!(!request.follow_redirects);
    assert!(
        request
            .headers
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("authorization") && v == "Bearer new-key")
    );
    let nsh_core::platform::HttpBody::Bytes(body) = &request.body else {
        panic!("missing POST body")
    };
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(body).unwrap(),
        serde_json::json!({"q":QUERY})
    );
    Ok(())
}

#[test]
fn source_stop_invalid_response_and_background_discard_without_persistence() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (send_held, held) = std::sync::mpsc::channel();
    let count = std::sync::atomic::AtomicUsize::new(0);
    let network = Arc::new(StubNetwork::new([(
        format!("GET {URL}"),
        StubRoute::Handler(Arc::new(move |_, reply| {
            if count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 1 {
                reply.send(raw(200, "invalid JSON"));
            } else {
                send_held.send(reply).unwrap();
            }
        })),
    )]));
    let (mut app, _) = start_in(
        Some(dir.path()),
        brave("source-fixture-key"),
        Some(network.clone()),
    );
    setup(&mut app)?;
    ready(&mut app, ACTION)?;
    app.wait_for(REVIEW)?;
    assert!(network.requests().is_empty());
    assert!(!app.shows("source-fixture-key"));
    ready(&mut app, "id:source-task-search")?;
    let stopped = held
        .recv_timeout(GONE)
        .map_err(|_| "Search request not sent")?;
    ready(&mut app, "id:source-task-stop")?;
    app.wait_for_gone(REVIEW, GONE)?;
    stopped.send(reply());
    app.wait(Duration::from_millis(100))?;
    assert!(!app.shows("Late fixture title"));

    ready(&mut app, ACTION)?;
    ready(&mut app, "id:source-task-search")?;
    app.wait_for("Could not complete the extension action.")?;
    app.wait_for_gone(REVIEW, GONE)?;
    assert!(!app.shows("Test source result"));

    ready(&mut app, ACTION)?;
    ready(&mut app, "id:source-task-search")?;
    let stale = held
        .recv_timeout(GONE)
        .map_err(|_| "Search request not sent")?;
    app.set_environment("background", |e| e.lifecycle = Lifecycle::Background)?;
    app.wait_for_gone(REVIEW, GONE)?;
    stale.send(reply());
    app.set_environment("foreground", |e| e.lifecycle = Lifecycle::Active)?;
    app.wait(Duration::from_millis(100))?;
    assert!(!app.shows("Late fixture title"));
    assert_eq!(network.requests().len(), 3);

    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let stored: i64 = db
        .query_row(
            "SELECT count(*) FROM ext_storage WHERE ext='source-task-probe' AND body!='{}'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, 0);
    let completed:i64=db.query_row("SELECT count(*) FROM ext_audit WHERE ext='source-task-probe' AND event='source-task-completed'",[],|r|r.get(0)).unwrap();
    assert_eq!(completed, 0);
    Ok(())
}

#[test]
fn missing_search_key_names_configuration_without_opening_review_or_sending() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let network = Arc::new(StubNetwork::new([(format!("GET {URL}"), reply())]));
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(network.clone()));
    setup(&mut app)?;
    ready(&mut app, ACTION)?;
    app.wait_for("Could not complete the extension action.")?;
    app.wait_for("Configure public search first.")?;
    assert!(!app.shows(REVIEW));
    assert!(network.requests().is_empty());
    Ok(())
}
