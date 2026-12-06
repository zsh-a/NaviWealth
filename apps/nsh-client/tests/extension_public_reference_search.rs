//! The generated source example uses only the host-owned bounded search
//! endpoint, and only after a current owner approves the disclosed query.
#![cfg(feature = "extensions")]

mod common;
use common::*;
use nsh_core::platform::{HttpBody, HttpCache};
use rusqlite::Connection;

const QUERY: &str = "daily review & reflection";
const URL: &str =
    "https://api.search.brave.com/res/v1/web/search?q=daily+review+%26+reflection&count=5";
const GRANT: &str = "text:/^Search public sources/";
const SEARCH: &str = "id:extension-action-search";
const REVIEW: &str = "Review source request";
const KEY: &str = "source-fixture-key";

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.wait_until(selector, GONE, |screen| {
        screen.enabled(selector).unwrap_or(false)
    })?;
    app.press(selector)
}

fn enter(app: &mut Headless, query: &str) -> Result<(), String> {
    app.wait_for("label:搜索关键词")?;
    app.type_text("label:搜索关键词", query)?;
    ready(app, "Save 搜索关键词")
}

fn granted(db: &Connection) -> bool {
    db.query_row(
        "SELECT granted FROM ext_grants WHERE ext='public-reference-search' AND permission='source-tasks'",
        [],
        |row| row.get(0),
    ).unwrap()
}

#[test]
fn generated_public_search_discloses_exact_query_and_returns_inert_leads() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let long_url = format!("https://example.org/{}", "path/".repeat(40));
    let prefix: String = long_url.chars().take(140).collect();
    let network = Arc::new(StubNetwork::new([(
        format!("GET {URL}"),
        response(
            200,
            json!({"web":{"results":[
                {"url":"https://example.org/guide","title":"Reflection guide","description":"A short public reference for reflective writing."},
                {"url":long_url,"title":"Another reference","description":"An unverified public snippet."}
            ]}}),
        ),
    )]));
    let settings = vec![("secret.assistant-search-key.v1".into(), KEY.into())];
    let (mut app, _) = start_in(Some(dir.path()), settings, Some(network.clone()));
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
    let db = Connection::open(database_in(dir.path())).unwrap();
    assert!(!granted(&db));
    app.press("Open extension page")?;
    enter(&mut app, QUERY)?;
    app.wait_for("text:请在扩展权限中允许搜索公开资料，才能发起查阅。")?;
    assert!(!app.shows(SEARCH));
    assert!(network.requests().is_empty());
    app.press("label:Back")?;
    app.press(GRANT)?;
    assert!(granted(&db));
    app.press("Open extension page")?;
    enter(&mut app, QUERY)?;
    ready(&mut app, SEARCH)?;
    app.wait_for(REVIEW)?;
    app.wait_for("text:/daily review & reflection/")?;
    assert!(!app.shows(KEY));
    assert!(network.requests().is_empty());
    ready(&mut app, "id:source-task-cancel")?;
    app.wait_for_gone(REVIEW, GONE)?;
    assert!(network.requests().is_empty());
    ready(&mut app, SEARCH)?;
    app.wait_for(REVIEW)?;
    assert!(network.requests().is_empty());
    ready(&mut app, "id:source-task-search")?;
    app.wait_for("text:公开资料线索 · 未核验")?;
    app.wait_for_gone(REVIEW, GONE)?;
    app.wait_for("text:2 条结果")?;
    app.wait_for("text:Reflection guide")?;
    app.wait_for("text:A short public reference for reflective writing.")?;
    app.wait_for("text:https://example.org/guide")?;
    app.wait_for("text:来源地址（前 140 字符）")?;
    app.wait_for(&format!("text:{prefix}"))?;
    let requests = network.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, "GET");
    assert_eq!(request.url, URL);
    assert!(matches!(request.body, HttpBody::Empty));
    assert_eq!(request.cache, HttpCache::NoStore);
    assert!(!request.follow_redirects);
    assert!(
        request
            .headers
            .iter()
            .any(|(name, value)| name.eq_ignore_ascii_case("X-Subscription-Token") && value == KEY)
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_storage WHERE ext='public-reference-search' AND body != '{}'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );

    // A changed query clears old public leads without starting a new call.
    app.clear("label:搜索关键词")?;
    enter(&mut app, "another topic")?;
    app.wait_for_gone("text:公开资料线索 · 未核验", GONE)?;
    assert!(!app.shows("text:Reflection guide"));
    assert_eq!(network.requests().len(), 1);
    app.press("label:Back")?;
    app.press(GRANT)?;
    assert!(!granted(&db));
    app.press("Open extension page")?;
    enter(&mut app, QUERY)?;
    app.wait_for("text:请在扩展权限中允许搜索公开资料，才能发起查阅。")?;
    assert!(!app.shows(SEARCH));
    assert_eq!(network.requests().len(), 1);
    Ok(())
}
