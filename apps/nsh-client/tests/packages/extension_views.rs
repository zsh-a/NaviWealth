//! Native contribution mounts compose independently installed modules and
//! only execute package code after installation.
use crate::common;
use common::*;

fn open_extensions(app: &mut Headless) -> Result<(), String> {
    app.open_extension_manager()
}

fn pick_bytes(app: &mut Headless, bytes: Vec<u8>) -> Result<(), String> {
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "extension.nshpkg",
            "application/json",
            ImageData::new(bytes.clone()),
        )]
    });
    app.press_ready("Import from file")
}

fn child(id: &str, name: &str, slot: &str) -> Value {
    json!({"manifest":{"id":id,"name":name,"version":"1","api":"3","slots":[slot,"extension-page"]},
        "script":r#"import { element, text, append, insert, component } from "nsh:rt";
import { signal } from "nsh";
import { Button } from "nsh/base";
import { NativePages } from "naviwealth/native";
function label(value) { const node=element("text"); append(node,text(value)); return node; }
function button(title, action) { return component(Button,{onPress:action,get children(){return label(title);}}); }
function resource(extension,scope) {
    const source=signal(null);
    NativePages.data(extension,scope).then(memo=>source.set(memo));
    return ()=>source()?.().data?.storage.count ?? null;
}
export function Contribution({extension,scope}) {
    const count=resource(extension,scope);
    const root=element("view");
    insert(root,()=>label((scope.type==='review' ? `Contribution ${scope.from} — ${scope.to}` : "Today contribution")+" · "+(count()??0)));
    insert(root,button("Open contributor settings",()=>NativePages.openExtension(extension)));
    return root;
}
export function Page({extension,scope}) {
    const count=resource(extension,scope);
    const root=element("view");
    insert(root,()=>label("Contributor settings · "+(count()??0)));
    insert(root,button("Increment contribution",()=>{const value=count(); return NativePages.setPreference(extension,scope,"count",(value??0)+1,value); }));
    return root;
}"#})
}

fn installed_child(app: &mut Headless, id: &str, name: &str, slot: &str) -> Result<(), String> {
    open_extensions(app)?;
    pick_extension_source(
        app,
        "extension.nshpkg",
        child(id, name, slot).to_string().as_bytes(),
    );
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    assert!(!app.shows("text:Increment contribution"));
    assert!(!app.shows("text:Open contributor settings"));
    app.press_ready("Install and enable")?;
    app.wait_for(&format!("id:extension-{id}"))?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")
}

fn assert_owned_setting(db: &rusqlite::Connection, child: &str, parent: &str) {
    let stored: String = db
        .query_row(
            "SELECT body FROM ext_storage WHERE ext=?1",
            [child],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&stored).unwrap(),
        json!({"count":1})
    );
    assert_eq!(db.query_row("SELECT count(*) FROM ext_storage WHERE ext=?1 AND json_extract(body,'$.count') IS NOT NULL",[parent],|row|row.get::<_,i64>(0)).unwrap(),0);
}

#[test]
fn review_composition_uses_the_selected_period_and_contributor_owns_preferences()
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
    installed_child(
        &mut app,
        "review-contributor",
        "Review contributor",
        "review-sections",
    )?;
    app.press_ready("label:Review")?;
    common::review::choose(&mut app, "Last month")?;
    app.wait_for("text:Contribution 2026-11-01 — 2026-11-30 · 0")?;
    common::review::press(&mut app, "Open contributor settings")?;
    app.wait_for("text:Contributor settings · 0")?;
    app.press_ready("Increment contribution")?;
    app.wait_for("text:Contributor settings · 1")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Contribution 2026-11-01 — 2026-11-30 · 1")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_owned_setting(&db, "review-contributor", "review-overview");
    app.press_ready("label:Assets")?;
    app.wait_for_gone("text:Open contributor settings", GONE)?;
    // Removing the parent grant prevents any of its period mounts.
    open_extensions(&mut app)?;
    app.open_installed_extension("text:回顾总览")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Read selected period summaries/")?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Allow reading the review summary in extension permissions to see this period's records.")?;
    assert!(!app.shows("text:Open contributor settings"));
    assert_owned_setting(&db, "review-contributor", "review-overview");
    Ok(())
}

#[test]
fn today_composition_mounts_an_independent_contributor_and_preserves_its_storage()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    installed_child(
        &mut app,
        "today-contributor",
        "Today contributor",
        "today-cards",
    )?;
    app.wait_for("text:Today contribution · 0")?;
    tab::press(&mut app, "pane-today", "Open contributor settings")?;
    app.wait_for("text:Contributor settings · 0")?;
    app.press_ready("Increment contribution")?;
    app.wait_for("text:Contributor settings · 1")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Today contribution · 1")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_owned_setting(&db, "today-contributor", "today-overview");
    app.press_ready("label:Assets")?;
    app.wait_for_gone("text:Open contributor settings", GONE)?;
    app.press_ready("label:Today")?;
    app.wait_for("text:Today contribution · 1")?;
    Ok(())
}

#[test]
fn retired_handler_package_is_not_installable() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    open_extensions(&mut app)?;
    let package = json!({"format":1,"manifest":{"id":"obsolete-handler","name":"Obsolete handler","version":"1","api":"3","slots":["today-cards"]},"script":"function handle(){return {}}"});
    pick_bytes(&mut app, package.to_string().into_bytes())?;
    app.wait_for("text:package is not signed by a bundled extension root")?;
    assert!(!app.shows("Install and enable"));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_packages WHERE ext='obsolete-handler'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    Ok(())
}

#[test]
fn installed_native_contribution_reacts_to_own_events() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    open_extensions(&mut app)?;
    pick_extension_source(
        &mut app,
        "event-contribution-probe.nshpkg",
        include_bytes!("../fixtures/extensions/event-contribution-probe.json"),
    );
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    assert!(
        !app.shows("text:Fixture check-in"),
        "review never executes the native component"
    );
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-event-contribution-probe")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Fixture check-in")?;
    app.wait_for("text:0 / 2")?;
    tab::press(&mut app, "pane-today", "text:Check A")?;
    app.wait_for("text:1 / 2")?;
    app.press_ready("label:咖啡 +1 杯")?;
    app.wait_for("text:1 / 2")?;
    tab::press(&mut app, "pane-today", "text:Check B")?;
    app.wait_for("text:2 / 2")?;
    app.press_ready("label:Assets")?;
    app.press_ready("label:Today")?;
    app.wait_for("text:2 / 2")?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM ext_events WHERE ext='event-contribution-probe'",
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
