//! A stopped or stale public source request never delivers late data.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use nsh_core::platform::Lifecycle;
use nsh_testing::StubRoute;

const ACTION: &str = "id:extension-action-search";
const REVIEW: &str = "Review source request";
const QUERY: &str = "bounded query";
const URL: &str = "https://api.search.brave.com/res/v1/web/search?q=bounded+query&count=5";

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_until(selector, GONE, |screen| {
        screen.enabled(selector).unwrap_or(false)
    })?;
    app.press(selector)
}
fn reply() -> StubResponse {
    response(
        200,
        json!({"web":{"results":[{"url":"https://example.org/reference","title":"Late fixture title","description":"Do not deliver a stale search."}]}}),
    )
}

fn setup(app: &mut Headless) -> Result<(), String> {
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "public-reference-search.nwx",
            "application/json",
            ImageData::new(navi_extensions::examples::PUBLIC_REFERENCE_SEARCH.to_vec()),
        )]
    });
    app.press("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press("text:Extensions")?;
    app.press("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press("Install and enable")?;
    app.wait_for("id:extension-public-reference-search")?;
    app.press("text:公开资料查阅")?;
    app.press("text:/^Search public sources/")?;
    app.press("Open extension page")?;
    app.wait_for("label:搜索关键词")?;
    app.type_text("label:搜索关键词", QUERY)?;
    ready(app, "Save 搜索关键词")?;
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
        vec![(
            "secret.assistant-search-key.v1".into(),
            "source-fixture-key".into(),
        )],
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
    assert!(!app.shows("公开资料线索 · 未核验"));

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
            "SELECT count(*) FROM ext_storage WHERE ext='public-reference-search' AND body!='{}'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, 0);
    let completed:i64=db.query_row("SELECT count(*) FROM ext_audit WHERE ext='public-reference-search' AND event='source-task-completed'",[],|r|r.get(0)).unwrap();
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
