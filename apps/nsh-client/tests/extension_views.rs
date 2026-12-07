//! Import real .nwx packages through Settings and inspect their mounted Today views.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use nsh_core::{AccessibilityRole, Points, Size};

fn open_extensions(app: &mut Headless) -> Result<(), String> {
    app.open_extension_manager()
}

fn pick_package(app: &mut Headless, id: &str, name: &str, views: Vec<Value>) -> Result<(), String> {
    let script = format!(
        "function handle({{api}}) {{ return {{views:{views}}}; }}",
        views = serde_json::to_string(&views).unwrap()
    );
    let package = json!({"format":1,"manifest":{"id":id,"name":name,"version":"1.0.0","api":"2","slots":["today-cards"]},"script":script,"contracts":[]});
    pick_bytes(app, package.to_string().into_bytes())
}

fn pick_bytes(app: &mut Headless, bytes: Vec<u8>) -> Result<(), String> {
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "chart.nwx",
            "application/json",
            ImageData::new(bytes.clone()),
        )]
    });
    app.press_ready("Import from file")
}

fn slot(view: Value) -> Value {
    json!({"slot":"today-cards","view":view})
}

#[test]
fn review_composition_preview_is_inert_and_live_contributions_own_their_actions()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let now = jiff::civil::date(2026, 12, 5)
        .at(12, 0, 0, 0)
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .unwrap()
        .timestamp();
    let clock = nsh_core::time::Clock::manual(
        std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(now.as_second() as u64),
    );
    let (mut app, _) = start_in_with_clock(Some(dir.path()), Vec::new(), None, clock);
    open_extensions(&mut app)?;
    let child = json!({
        "format":1,
        "manifest":{"id":"review-contributor","name":"Review contributor","version":"1","api":"2","slots":["review-sections"]},
        "script":r#"function handle({slot,api}) {
            const count = (api.storage.get('count') || 0) + (api.event?.id === 'increment' ? 1 : 0);
            return {views:[{slot,view:{type:'stack',children:[
                {type:'text',text:'Contribution '+api.scope.from+' — '+api.scope.to+' · '+count},
                {type:'button',label:'Increment contribution',action:'increment'}
            ]}}],...(api.event?.id === 'increment' ? {storage:{count}} : {})};
        }"#,
        "contracts":[]
    });
    pick_bytes(&mut app, child.to_string().into_bytes())?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-review-contributor")?;
    let selection = json!({"period":"month","back":1,"currency":"CNY"});
    let parent = json!({
        "format":1,
        "manifest":{"id":"review-composer","name":"Review composer","version":"1","api":"2","slots":["extension-page"],"permissions":["read-review"],"inputs":{"review":{"max_back":1,"sections":["events"],"event_details":true}}},
        "script":r#"function handle({slot,api}) {
            const mount = api.can('read-review') ? {type:'review-contributions',selection:{period:'month',back:1,currency:'CNY'}} : {type:'text',text:'Grant required'};
            return {views:[{slot,view:mount}]};
        }"#,
        "contracts":[{"id":"view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-05","scope":{"type":"page"},"storage":{}},"expected":{"views":[{"slot":"extension-page","view":{"type":"review-contributions","selection":selection}}]}}}]});
    pick_bytes(&mut app, parent.to_string().into_bytes())?;
    app.wait_for("text:Enabled Review contributions appear here for the selected period.")?;
    assert!(!app.shows("text:Contribution 2026-11-01 — 2026-11-30 · 0"));
    assert!(!app.shows("id:extension-action-increment"));
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-review-composer")?;
    app.press_ready("text:Review composer")?;
    let grant = "text:/^Read selected period summaries/";
    app.press_ready("Open extension page")?;
    app.wait_for("text:Grant required")?;
    assert!(!app.shows("id:extension-action-increment"));
    app.press_ready("label:Back")?;
    app.press_ready(grant)?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Contribution 2026-11-01 — 2026-11-30 · 0")?;
    app.press_ready("id:extension-action-increment")?;
    app.wait_for("text:Contribution 2026-11-01 — 2026-11-30 · 1")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let stored: String = db
        .query_row(
            "SELECT body FROM ext_storage WHERE ext='review-contributor'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&stored).unwrap(),
        json!({"count":1})
    );
    assert_eq!(db.query_row("SELECT count(*) FROM ext_storage WHERE ext='review-composer' AND json_extract(body,'$.count') IS NOT NULL",[],|row|row.get::<_,i64>(0)).unwrap(), 0);
    app.press_ready("label:Back")?;
    app.wait_for_gone("id:extension-action-increment", GONE)?;
    app.press_ready(grant)?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Grant required")?;
    assert!(!app.shows("id:extension-action-increment"));
    Ok(())
}

#[test]
fn today_composition_preview_is_inert_and_live_child_keeps_own_storage() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    open_extensions(&mut app)?;
    let child = json!({
        "format":1,
        "manifest":{"id":"today-contributor","name":"Today contributor","version":"1","api":"2","slots":["today-cards"]},
        "script":r#"function handle({slot,api}) {
            const count = (api.storage.get('count') || 0) + (api.event?.id === 'increment' ? 1 : 0);
            return {views:[{slot,view:{type:'stack',children:[
                {type:'text',text:'Today contribution '+count},
                {type:'button',label:'Increment Today contribution',action:'increment'}
            ]}}],...(api.event?.id === 'increment' ? {storage:{count}} : {})};
        }"#,
        "contracts":[]
    });
    pick_bytes(&mut app, child.to_string().into_bytes())?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-today-contributor")?;
    let parent = json!({
        "format":1,
        "manifest":{"id":"today-composer","name":"Today composer","version":"1","api":"2","slots":["extension-page"],"permissions":["read-today"]},
        "script":r#"function handle({slot,api}) {
            const mount = api.can('read-today') ? {type:'today-contributions'} : {type:'text',text:'Today grant required'};
            return {views:[{slot,view:mount}]};
        }"#,
        "contracts":[{"id":"view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-05","scope":{"type":"page"},"storage":{}},"expected":{"views":[{"slot":"extension-page","view":{"type":"today-contributions"}}]}}}]});
    pick_bytes(&mut app, parent.to_string().into_bytes())?;
    app.wait_for("text:Enabled Today cards, suggestions and event shortcuts appear here.")?;
    assert!(!app.shows("id:extension-action-increment"));
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-today-composer")?;
    app.press_ready("text:Today composer")?;
    let grant = "text:/^Read Today overview/";
    app.press_ready("Open extension page")?;
    app.wait_for("text:Today grant required")?;
    assert!(!app.shows("id:extension-action-increment"));
    app.press_ready("label:Back")?;
    app.press_ready(grant)?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Today contribution 0")?;
    app.press_ready("id:extension-action-increment")?;
    app.wait_for("text:Today contribution 1")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let stored: String = db
        .query_row(
            "SELECT body FROM ext_storage WHERE ext='today-contributor'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&stored).unwrap(),
        json!({"count":1})
    );
    assert_eq!(db.query_row("SELECT count(*) FROM ext_storage WHERE ext='today-composer' AND json_extract(body,'$.count') IS NOT NULL", [], |row| row.get::<_,i64>(0)).unwrap(), 0);
    app.press_ready("label:Back")?;
    app.wait_for_gone("id:extension-action-increment", GONE)?;
    app.press_ready(grant)?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Today grant required")?;
    assert!(!app.shows("id:extension-action-increment"));
    Ok(())
}

#[test]
fn normalized_progress_retains_exact_display_and_reference_geometry() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    open_extensions(&mut app)?;
    pick_package(
        &mut app,
        "progress-reference",
        "Progress reference",
        vec![slot(json!({
            "type":"progress","label":"Budget used","value":10001,"max":10000,"over":true,
            "display":"175%","marker":{"value":4000,"label":"Day 12/30"}
        }))],
    )?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Progress reference")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    let selector = "label:Budget used";
    app.wait_for(selector)?;
    let progress = app.screen().accessibility(Some(selector))?.unwrap();
    assert_eq!(progress.role, Some(AccessibilityRole::Progressbar));
    assert_eq!(
        progress.value.as_deref(),
        Some("175% · Over limit · Day 12/30")
    );
    for (width, scale) in [(390.0, 1.0), (320.0, 1.8)] {
        app.set_viewport(Size::new(Points(width), Points(1700.0)))?;
        app.set_environment("progress text scale", |e| e.font_scale = scale)?;
        let bounds = |part: &str| -> Result<_, String> {
            Ok(app
                .screen()
                .layout(&format!("{selector} >> id:{part}"))?
                .expect("progress component")
                .bounds)
        };
        let track = bounds("extension-chart-track")?;
        let fill = bounds("extension-chart-fill")?;
        let marker = bounds("extension-progress-marker")?;
        assert!(track.size.width.0 > 30.0 && track.origin.x.0 + track.size.width.0 <= width + 0.1);
        assert!((fill.size.width.0 / track.size.width.0 - 1.0).abs() < 0.02);
        assert!(((marker.origin.x.0 - track.origin.x.0) / track.size.width.0 - 0.4).abs() < 0.02);
        assert!(marker.size.height.0 >= track.size.height.0);
    }
    Ok(())
}

#[test]
fn inspected_sparse_sparkline_keeps_goal_and_missing_observations() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    open_extensions(&mut app)?;
    pick_package(
        &mut app,
        "inspect-weights",
        "Inspect weights",
        vec![slot(json!({
            "type":"sparkline","label":"Weight history","unit":"kg","inspect":true,"connect_observed":true,
            "reference":{"value":70,"label":"Goal"},"points":[{"day":"2026-12-01","value":71},{"day":"2026-12-02","value":null},{"day":"2026-12-03","value":70.5}]
        }))],
    )?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("text:Inspect weights")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.set_viewport(Size::new(Points(320.0), Points(1700.0)))?;
    app.set_environment("large chart text", |e| e.font_scale = 1.8)?;
    app.wait_for("text:Goal · 70 kg")?;
    app.wait_for("text:70.5 kg")?;
    let inspector = "id:trend-inspector";
    let layout = app
        .screen()
        .layout(inspector)?
        .expect("native chart inspector");
    assert!(
        layout.bounds.size.width.0 > 30.0
            && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 320.1
    );
    app.press_ready("id:extension-sparkline >> text:Expand chart")?;
    app.wait_until(inspector, GONE, |screen| {
        screen
            .layout(inspector)
            .ok()
            .flatten()
            .is_some_and(|layout| layout.bounds.size.height.0 > 180.0)
    })?;
    app.drag_and_hold(
        inspector,
        nsh_core::geometry::point(
            nsh_core::geometry::px(5.0 - layout.bounds.size.width.0 / 2.0),
            nsh_core::geometry::px(0.0),
        ),
        Default::default(),
    )?;
    app.drop_held()?;
    app.wait_for("text:71 kg")?;
    app.press_ready("id:extension-sparkline >> text:Latest")?;
    app.wait_for("text:70.5 kg")?;
    app.press_ready("id:extension-sparkline >> text:Collapse")?;
    // Inspect the full disclosure without the Today dock covering its button.
    app.set_viewport(Size::new(Points(320.0), Points(2400.0)))?;
    app.press_ready("id:extension-sparkline >> text:Show data")?;
    app.wait_for("text:2026-12-02")?;
    app.wait_for("text:No record")?;
    Ok(())
}

#[test]
fn malformed_chart_packages_fail_review_before_installation() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    open_extensions(&mut app)?;
    let many = json!({"type":"bars","items":vec![json!({"label":"x","value":1,"max":1,"display":"1"});24]});
    // Each view fits independently; the combined output does not.
    let excessive = vec![slot(many); 8];
    for views in [
        vec![slot(
            json!({"type":"progress","label":"Bad max","value":1,"max":0}),
        )],
        vec![slot(
            json!({"type":"bars","items":[{"label":"Outside range","value":2,"max":1,"display":"2"}]}),
        )],
        vec![slot(
            json!({"type":"dots","label":"Bad count","values":[100],"summary":"100"}),
        )],
        vec![slot(
            json!({"type":"dots","label":"No match","values":[1,2],"days":["Mon"],"summary":"3"}),
        )],
        vec![slot(
            json!({"type":"progress","label":"Callback","value":1,"max":2,"onPress":"run"}),
        )],
        excessive,
    ] {
        pick_package(&mut app, "invalid-charts", "Invalid charts", views)?;
        app.wait_for("text:extension contract check failed")?;
        assert!(!app.shows("Review extension"));
        assert!(!app.shows("Install and enable"));
    }
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_packages WHERE ext='invalid-charts'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    Ok(())
}

#[test]
fn installed_native_contribution_reacts_to_own_events_without_handler_views() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    open_extensions(&mut app)?;
    pick_bytes(
        &mut app,
        include_bytes!("../../../crates/navi-extensions/examples/supplement-tracker.nwx").to_vec(),
    )?;
    app.wait_for("text:Review extension")?;
    assert!(
        !app.shows("text:Supplements today"),
        "review never executes the native component"
    );
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-supplement-tracker")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Supplements today")?;
    app.wait_for("text:0 / 2")?;
    app.scroll("id:pane-today", Points(500.0))?;
    app.press_ready("text:Vitamin D")?;
    app.wait_for("text:1 / 2")?;
    app.press_ready("text:咖啡 +1 杯")?;
    app.wait_for("text:1 / 2")?;
    app.press_ready("text:Fish oil")?;
    app.wait_for("text:2 / 2")?;
    app.press_ready("label:Assets")?;
    app.press_ready("label:Today")?;
    app.wait_for("text:2 / 2")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM ext_events WHERE ext='supplement-tracker'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 2);
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:2 / 2")?;
    Ok(())
}
