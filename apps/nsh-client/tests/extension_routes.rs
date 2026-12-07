//! Declared same-package pages use exact typed parameters, native Back and
//! the same active-scope lease as root/primary extension pages.
#![cfg(feature = "extensions")]
mod common;
use common::*;

fn fixture() -> Vec<u8> {
    let script = r#"
import { element, text, append, insert, component } from "nsh:rt";
import { signal } from "nsh";
import { Button } from "nsh/base";
import { NativePages } from "naviwealth/native";
function label(value) { const node=element("text"); append(node,text(value)); return node; }
function button(title, action) { return component(Button,{onPress:action,get children(){return label(title);}}); }
export function Page({extension,scope}) {
    const feature=scope.type==='feature';
    const depth=feature?scope.params.depth:0;
    const params=feature?scope.params:{label:'Project: Alpha',depth:0,pinned:true,day:'2026-12-05'};
    const count=signal(0), failure=signal('');
    async function open(params) {
        try { await NativePages.command(extension,scope,{type:'open-page',route:'detail',params}); }
        catch (error) { failure.set('Could not complete the extension action.'); }
    }
    const root=element('view');
    insert(root,label(feature?`Feature ${depth} · ${params.label} · ${params.pinned} · ${params.day}`:scope.type==='tab'?'Tab root':'Package root'));
    insert(root,()=>label(`Local count ${count()}`));
    insert(root,button('Remember',()=>count.set(count()+1)));
    insert(root,button(feature?'Open next':'Open detail',()=>open({...params,depth:depth+1})));
    if (feature) insert(root,button('Open duplicate',()=>open(params)));
    insert(root,()=>label(failure()));
    return root;
}
"#;
    json!({"format":2,"manifest":{
        "id":"route-fixture","name":"Route fixture","version":"1","api":"3",
        "slots":["extension-page"],"page_tab":"review",
        "routes":[{"id":"detail","title":"Declared detail","params":{"label":"text","depth":"integer","pinned":"boolean","day":"day"}}]
    },"script":script,"contracts":[]}).to_string().into_bytes()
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
    app.open_extension_manager()?;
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
    app.open_extension_manager()?;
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
