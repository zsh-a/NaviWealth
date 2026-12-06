//! Declared same-package pages use exact typed parameters, native Back and
//! the same active-scope lease as root/primary extension pages.
#![cfg(feature = "extensions")]
mod common;
use common::*;

fn fixture() -> Vec<u8> {
    let script = r#"
function handle(request) {
  const api = request.api;
  const scope = api.scope;
  const feature = scope.type === 'feature';
  const depth = feature ? scope.params.depth : 0;
  const params = feature ? scope.params : {label:'Project: Alpha', depth:0, pinned:true, day:'2026-12-05'};
  if(api.event?.type === 'action') {
    if (api.event.id === 'next') return {effect:{type:'command',command:{type:'open-page',route:'detail',params:{...params,depth:depth+1}}}};
    if (api.event.id === 'duplicate') return {effect:{type:'command',command:{type:'open-page',route:'detail',params}}};
  }
  const remember = api.event?.type === 'action' && api.event.id === 'remember';
  const count = (api.state.count || 0) + (remember ? 1 : 0);
  const summary = feature ? `Feature ${depth} · ${params.label} · ${params.pinned} · ${params.day}` : scope.type === 'tab' ? 'Tab root' : 'Package root';
  const children = [{type:'text',text:summary},{type:'text',text:`Local count ${count}`},{type:'button',label:'Remember',action:'remember'},{type:'button',label:feature?'Open next':'Open detail',action:'next'}];
  if (feature) children.push({type:'button',label:'Open duplicate',action:'duplicate'});
  return {views:[{slot:'extension-page',view:{type:'stack',children}}],...(remember ? {state:{count}} : {})};
}
"#;
    let params = json!({"label":"Project: Alpha","depth":1,"pinned":true,"day":"2026-12-05"});
    json!({"format":1,"manifest":{
        "id":"route-fixture","name":"Route fixture","version":"1","api":"2",
        "slots":["extension-page"],"page_tab":"review",
        "routes":[{"id":"detail","title":"Declared detail","params":{"label":"text","depth":"integer","pinned":"boolean","day":"day"}}]
    },"script":script,"contracts":[
        {"id":"view-1","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-05","scope":{"type":"page"},"storage":{}},"expected":{"views":[{"slot":"extension-page","view":{"type":"stack","children":[{"type":"text","text":"Package root"},{"type":"text","text":"Local count 0"},{"type":"button","label":"Remember","action":"remember"},{"type":"button","label":"Open detail","action":"next"}]}}]}}},
        {"id":"view-2","type":"view","case":{"slot":"extension-page","inputs":{"today":"2026-12-05","scope":{"type":"feature","route":"detail","params":params},"storage":{}},"expected":{"views":[{"slot":"extension-page","view":{"type":"stack","children":[{"type":"text","text":"Feature 1 · Project: Alpha · true · 2026-12-05"},{"type":"text","text":"Local count 0"},{"type":"button","label":"Remember","action":"remember"},{"type":"button","label":"Open next","action":"next"},{"type":"button","label":"Open duplicate","action":"duplicate"}]}}]}}}]}).to_string().into_bytes()
}

fn install(app: &mut Headless) -> Result<(), String> {
    let body = fixture();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "routes.nwx",
            "application/json",
            ImageData::new(body.clone()),
        )]
    });
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-route-fixture")?;
    app.press_ready("text:Route fixture")?;
    app.wait_for("text:Open extension page")
}

fn feature(app: &mut Headless, depth: usize) -> Result<(), String> {
    app.wait_for("text:Declared detail")?;
    app.wait_for(&format!(
        "text:Feature {depth} · Project: Alpha · true · 2026-12-05"
    ))
}

#[test]
fn declared_pages_open_from_root_and_tab_back_restores_exact_parent_and_depth_is_bounded()
-> Result<(), String> {
    let (mut app, _) = start(Vec::new(), None);
    install(&mut app)?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Package root")?;
    app.press_ready("Remember")?;
    app.wait_for("text:Local count 1")?;
    app.press_ready("Open detail")?;
    feature(&mut app, 1)?;
    app.wait_for("text:Local count 0")?;
    app.press_ready("Remember")?;
    app.wait_for("text:Local count 1")?;
    app.press_ready("Open next")?;
    feature(&mut app, 2)?;
    app.press_ready("Open duplicate")?;
    app.wait_for("text:Could not complete the extension action.")?;
    feature(&mut app, 2)?;
    app.press_ready("label:Back")?;
    feature(&mut app, 1)?;
    app.wait_for("text:Local count 1")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Package root")?;
    app.wait_for("text:Local count 1")?;
    app.press_ready("label:Back")?;
    app.press_ready("Use as main page · Review")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Review")?;
    app.wait_for("text:Tab root")?;
    app.wait_for("text:Local count 0")?;
    app.press_ready("Remember")?;
    app.wait_for("text:Local count 1")?;
    app.press_ready("Remember")?;
    app.wait_for("text:Local count 2")?;
    app.press_ready("Open detail")?;
    feature(&mut app, 1)?;
    for depth in 2..=8 {
        app.press_ready("Open next")?;
        feature(&mut app, depth)?;
    }
    app.press_ready("Open next")?;
    app.wait_for("text:Could not complete the extension action.")?;
    feature(&mut app, 8)?;
    for depth in (1..8).rev() {
        app.press_ready("label:Back")?;
        feature(&mut app, depth)?;
    }
    app.press_ready("label:Back")?;
    app.wait_for("text:Tab root")?;
    app.wait_for("text:Local count 2")?;
    assert!(!app.shows("text:Declared detail"));
    // Resetting an alternative selects the actual bundled Review provider.
    app.press_ready("label:Settings")?;
    app.scroll("text:Connections", nsh_core::geometry::Points(500.0))?;
    app.press_ready("text:Extensions")?;
    app.press_ready("text:Route fixture")?;
    app.press_ready("Use built-in provider")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Review")?;
    app.wait_for("text:回顾期间")?;
    assert!(!app.shows("text:Tab root"));
    Ok(())
}
