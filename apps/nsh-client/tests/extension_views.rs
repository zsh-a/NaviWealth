//! Import real .nwx packages through Settings and inspect their mounted Today views.
#![cfg(feature = "extensions")]
mod common;
use common::*;
use nsh_core::{AccessibilityRole, Points, Size};

fn open_extensions(app: &mut Headless) -> Result<(), String> {
    app.press("label:Settings")?;
    app.scroll("text:Connections", Points(500.0))?;
    app.press("text:Extensions")
}

fn pick_package(app: &mut Headless, id: &str, name: &str, views: Vec<Value>) -> Result<(), String> {
    let script = format!(
        "function handle({{api}}) {{ return {{views:{views}}}; }}",
        views = serde_json::to_string(&views).unwrap()
    );
    let package = json!({"manifest":{"id":id,"name":name,"version":"1.0.0","api":"2","slots":["today-cards"]},"script":script});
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
    app.press("Import from file")
}

fn slot(view: Value) -> Value {
    json!({"slot":"today-cards","view":view})
}

#[test]
fn typed_charts_render_from_an_imported_today_package_and_are_read_only() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    open_extensions(&mut app)?;
    pick_bytes(
        &mut app,
        include_bytes!("../../../crates/navi-extensions/examples/typed-charts.nwx").to_vec(),
    )?;
    app.wait_for("text:Review extension")?;
    app.wait_for("text:Habit dashboard")?;
    app.press("Install and enable")?;
    app.wait_for("text:Typed charts")?;
    app.press("label:Back")?;
    app.press("label:Back")?;
    let bar = "label:Coffee, 1.5 cups, 1.5 / 3";
    let progress = "label:Daily limit";
    let dots = "label:/^Walks, 4 walks, Mon: 0 walks, Tue: 2 walks/";
    app.wait_for("text:Habit dashboard")?;
    app.wait_for(bar)?;
    app.wait_for(progress)?;
    app.wait_for(dots)?;
    app.wait_for("text:Chart examples · sample data")?;
    app.wait_for("label:/^Example weight, Latest 2026-12-07: 69.7 kg/")?;
    app.wait_for("label:2026-12-01: No record")?;
    app.wait_for("label:2026-12-02: 0 walks")?;
    app.wait_for("text:Example flows")?;
    app.set_viewport(Size::new(Points(390.0), Points(3000.0)))?;
    app.press("id:extension-sparkline >> text:Show data")?;
    app.wait_for("text:No record")?;
    app.wait_for("text:70.2 kg")?;
    app.press("id:extension-sparkline >> text:Hide data")?;
    app.press("id:extension-sankey >> text:Show data")?;
    app.wait_for("text:Income → Saving")?;
    app.press("id:extension-sankey >> text:Hide data")?;
    let meter = app.screen().accessibility(Some(progress))?.unwrap();
    assert_eq!(meter.role, Some(AccessibilityRole::Progressbar));
    assert_eq!(meter.value.as_deref(), Some("460.5 / 400 · Over limit"));
    let a = app.screen().accessibility(Some(bar))?.unwrap();
    assert_eq!(a.role, Some(AccessibilityRole::Image));
    let d = app.screen().accessibility(Some(dots))?.unwrap();
    assert_eq!(d.role, Some(AccessibilityRole::Image));
    assert!(d.name.contains("Sun: 0 walks"));
    assert!(d.name.ends_with("+1"));
    for (width, scale) in [(390.0, 1.0), (320.0, 1.8)] {
        app.set_viewport(Size::new(Points(width), Points(1700.0)))?;
        app.set_environment("chart text scale", |e| e.font_scale = scale)?;
        for selector in [bar, progress, dots] {
            let layout = app.screen().layout(selector)?.expect("mounted chart");
            assert!(!layout.hidden);
            assert!(
                layout.bounds.size.width.0 > 0.0 && layout.bounds.size.width.0 <= width,
                "{selector}: {:?}",
                layout.bounds
            );
            assert!(layout.bounds.size.height.0 > 0.0);
        }
        for (selector, expected) in [(bar, 0.5), (progress, 1.0)] {
            let track = app
                .screen()
                .layout(&format!("{selector} >> id:extension-chart-track"))?
                .expect("track");
            let fill = app
                .screen()
                .layout(&format!("{selector} >> id:extension-chart-fill"))?
                .expect("fill");
            let available = track.bounds.size.width.0;
            assert!(
                available > 30.0,
                "readable track for {selector}: {available}"
            );
            assert!(
                (fill.bounds.size.width.0 / available - expected).abs() < 0.02,
                "actual geometry for {selector}: {:?}",
                fill.bounds
            );
        }
    }
    assert!(app.press(progress).is_err(), "a meter is not a control");
    assert!(app.press(dots).is_err(), "dots are not a control");
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.wait_for("text:Habit dashboard")?;
    app.wait_for(progress)?;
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
    app.press("Install and enable")?;
    app.wait_for("text:Progress reference")?;
    app.press("label:Back")?;
    app.press("label:Back")?;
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
    app.press("Install and enable")?;
    app.wait_for("text:Inspect weights")?;
    app.press("label:Back")?;
    app.press("label:Back")?;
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
    app.press("id:extension-sparkline >> text:Expand chart")?;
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
    app.press("id:extension-sparkline >> text:Latest")?;
    app.wait_for("text:70.5 kg")?;
    app.press("id:extension-sparkline >> text:Collapse")?;
    // Inspect the full disclosure without the Today dock covering its button.
    app.set_viewport(Size::new(Points(320.0), Points(2400.0)))?;
    app.press("id:extension-sparkline >> text:Show data")?;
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
