//! AI-authored native packages are checked without executing code, persisted as inert
//! conversation cards, then installed only through the package review.
use crate::common;
use common::{provider::*, *};

fn supplement_package(version: &str) -> Value {
    json!({"manifest":{"id":"supplements","name":"Supplements","version":version,"api":"4","slots":[],"permissions":["write-events"],
        "record_kinds":[{"id":"vitd","name":"Vitamin D","value":{"type":"occurrence"},"pinned":true},{"id":"fishoil","name":"Fish oil","value":{"type":"occurrence"},"pinned":true}]},"script":""})
}

fn proposal(call_id: &'static str, package: Value) -> Reply {
    Reply::Tool(
        call_id,
        "propose_extension",
        json!({"summary":"Track supplements with one tap and review the week.","source_json":package.to_string()}),
    )
}

fn installed(db: &rusqlite::Connection, id: &str) -> bool {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM ext_packages WHERE ext=?1)",
        [id],
        |r| r.get(0),
    )
    .unwrap()
}

fn grant(db: &rusqlite::Connection, id: &str, permission: &str) -> Option<bool> {
    use rusqlite::OptionalExtension;
    db.query_row(
        "SELECT granted FROM ext_grants WHERE ext=?1 AND permission=?2",
        rusqlite::params![id, permission],
        |r| r.get(0),
    )
    .optional()
    .unwrap()
}

fn session(dir: &std::path::Path) -> Value {
    records(dir, "assistant_sessions").remove(0)
}

#[test]
fn ai_proposal_restarts_then_confirms_package_and_receipt_in_one_transaction() -> Result<(), String>
{
    let mut revised = supplement_package("1.1.0");
    revised["manifest"]["permissions"]
        .as_array_mut()
        .unwrap()
        .push(json!("publish-facts"));
    revised["manifest"]["record_kinds"].as_array_mut().unwrap().push(json!({"id":"magnesium","name":"Magnesium","value":{"type":"occurrence"},"pinned":true}));
    let model = Provider::new(vec![
        proposal("call-create", supplement_package("1.0.0")),
        proposal("call-revise", revised),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Build a supplement tracker for vitamin D and fish oil",
    )?;
    app.wait_for("text:Supplements")?;
    app.wait_for("text:Review extension")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(
        model.requests().len(),
        1,
        "a proposal terminates the model turn"
    );
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(!installed(&db, "supplements"));
    assert_eq!(grant(&db, "supplements", "write-events"), None);
    let pending = session(dir.path());
    let kind = &pending["pending"][0]["kind"];
    assert_eq!(kind["kind"], "extension");
    let signed: navi_extensions::Package =
        serde_json::from_value(kind["proposal"]["package"].clone()).unwrap();
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("text:Supplements")?;
    app.press_ready("text:Review extension")?;
    app.wait_for("text:Install and enable")?;
    assert!(!installed(&db, "supplements"));
    assert_eq!(
        model.requests().len(),
        1,
        "restart and metadata review never replay the model"
    );
    db.execute_batch("CREATE TRIGGER fail_ai_receipt BEFORE UPDATE ON assistant_sessions BEGIN SELECT RAISE(ABORT,'fixture rejects confirmation'); END;").unwrap();
    app.press_ready("text:Install and enable")?;
    app.wait_for("text:Extension changed; review again")?;
    assert!(
        !installed(&db, "supplements"),
        "package and receipt must roll back together"
    );
    assert_eq!(session(dir.path())["pending"].as_array().unwrap().len(), 1);
    db.execute_batch("DROP TRIGGER fail_ai_receipt").unwrap();
    app.press_ready("text:Install and enable")?;
    app.wait_for("text:Extension confirmed")?;
    assert!(installed(&db, "supplements"));
    let active: String = db
        .query_row(
            "SELECT body FROM ext_packages WHERE ext='supplements'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        navi_extensions::Package::decode(&active).unwrap(),
        signed,
        "installation commits the exact persisted reviewed signature and module bytes"
    );
    assert_eq!(grant(&db, "supplements", "write-events"), Some(true));
    let kept = session(dir.path());
    assert!(kept["pending"].as_array().unwrap().is_empty());
    assert_eq!(kept["action_outcomes"][0]["status"], "confirmed");
    assert!(
        kept["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["extension_receipt"]["id"] == "supplements"
                && m["extension_receipt"]["version"] == "1.0.0")
    );
    app.press_ready("text:View extension")?;
    app.wait_for("text:v1.0.0 · Local package")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Vitamin D")?;
    app.press_ready("text:Vitamin D")?;
    app.wait_for("text:Logged · Vitamin D")?;
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_events WHERE ext='supplements'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert_eq!(model.requests().len(), 1);
    // Revising a package from its detail opens unsent input in the same
    // conversation; publishing facts is a newly requested, opt-in grant.
    app.open_extension_manager()?;
    app.press_ready("text:Supplements")?;
    app.open_extension_section("Package")?;
    app.press_ready("text:Edit with AI")?;
    let input = app
        .screen()
        .input_text("label:Message")?
        .unwrap_or_default();
    assert!(input.contains("supplements") && input.contains("v1.0.0"));
    assert_eq!(
        model.requests().len(),
        1,
        "the edit entry never sends automatically"
    );
    app.press_ready("label:Send message")?;
    app.wait_for("text:Review extension")?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("text:Review extension")?;
    app.wait_for("text:New permissions")?;
    assert_eq!(grant(&db, "supplements", "publish-facts"), None);
    app.press_ready("text:Apply update")?;
    app.wait_for("text:Supplements · v1.1.0")?;
    assert_eq!(grant(&db, "supplements", "write-events"), Some(true));
    assert_eq!(grant(&db, "supplements", "publish-facts"), Some(false));
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_events WHERE ext='supplements'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_packages WHERE ext='supplements'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    assert_eq!(model.requests().len(), 2);
    Ok(())
}

fn native_card_package() -> Value {
    json!({"manifest":{"id":"transaction-count","name":"Transaction count","version":"1.0.0","api":"4","slots":["today-cards"],"permissions":["read-finance"],"inputs":{"transactions_days":7}},
        "script":r#"import { element,append,insert } from "nsh:rt";
import { signal } from "nsh";
import { NativePages } from "naviwealth/native";
export function Contribution({extension,scope}) {
    const source=signal(null);
    NativePages.data(extension,scope).then(memo=>source.set(memo));
    const root=element("view");
    const label=element("text");
    insert(label,()=>{
        const data=source()?.().data;
        return data?.transactions
            ? "Native count card: "+data.transactions.length
            : "Native count card: loading";
    });
    append(root,label);
    return root;
}"#})
}

#[test]
fn native_package_metadata_review_never_executes_uninstalled_code() -> Result<(), String> {
    let mut obsolete = native_card_package();
    obsolete["format"] = json!(1);
    let mut invalid = native_card_package();
    invalid["manifest"]["id"] = json!("INVALID ID");
    let model = Provider::new(vec![
        proposal("call-old-format", obsolete),
        proposal("call-invalid-manifest", invalid),
        proposal("call-native-package", native_card_package()),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Build a transaction count card")?;
    app.wait_for("text:Metadata checked · not executed")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(
        model.requests().len(),
        3,
        "obsolete format and invalid metadata cannot yield a successful proposal"
    );
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(!installed(&db, "transaction-count"));
    assert!(!app.shows("text:Native count card: 0"));
    let kept = session(dir.path());
    assert_eq!(kept["pending"].as_array().unwrap().len(), 1);
    let saved = &kept["pending"][0]["kind"]["proposal"];
    let signed: navi_extensions::Package =
        serde_json::from_value(saved["package"].clone()).unwrap();
    assert_eq!(signed.manifest.id, "transaction-count");
    assert_eq!(
        signed.script,
        native_card_package()["script"].as_str().unwrap()
    );
    assert!(saved.get("preview").is_none());
    app.press_ready("text:Review extension")?;
    app.wait_for("text:Install and enable")?;
    assert!(!app.shows("text:Native count card: 0"));
    app.press_ready("label:Back")?;
    app.wait_for("text:Review extension")?;
    assert!(!installed(&db, "transaction-count"));
    app.press_ready("text:Review extension")?;
    app.wait_for("text:Install and enable")?;
    app.press_ready("text:Install and enable")?;
    app.wait_for("text:Extension confirmed")?;
    assert!(installed(&db, "transaction-count"));
    // The module can now be mounted by the native extension runtime.
    app.press_ready("label:Back")?;
    app.wait_for("text:Native count card: 0")?;
    Ok(())
}

#[test]
fn inspector_exposes_manifest_and_code_not_storage_or_contracts() -> Result<(), String> {
    let model = Provider::new(vec![
        Reply::Tool("inspect", "inspect_extensions", json!({"id":"subs"})),
        Reply::Text("I inspected the installed extension code."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Subscriptions]);
    let (app, storage) = start_in(Some(dir.path()), model.account(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT OR REPLACE INTO ext_storage(ext,body) VALUES('subs',?1)",
        [r#"{"private":"NEVER_SHARE_EXTENSION_STORAGE"}"#],
    )
    .unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Personal Agent")?;
    send(
        &mut app,
        "Inspect my installed subscription extension for a revision",
    )?;
    app.wait_for("I inspected the installed extension code.")?;
    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    let result = requests[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|message| message["role"] == "tool")
        .expect("tool result");
    let output: Value = serde_json::from_str(result["content"].as_str().unwrap()).unwrap();
    let package = navi_extensions::Package::parse(navi_extensions::examples::SUBSCRIPTIONS)?;
    let source = json!({"manifest": package.manifest, "script": package.script});
    let encoded = source.to_string();
    if encoded.len() > navi_assistant::MAX_TOOL_RESULT_BYTES {
        // Only the first page is requested here. The continuation must start
        // exactly after the bytes delivered to the model, even for UTF-8.
        let next = output["next_offset"].as_u64().expect("next source page") as usize;
        assert!(next > 0 && next < encoded.len());
        assert_eq!(
            output,
            json!({"source_json_chunk": &encoded[..next], "next_offset": next})
        );
    } else {
        assert_eq!(output, source);
    }
    assert!(!result.to_string().contains("NEVER_SHARE_EXTENSION_STORAGE"));
    Ok(())
}

#[test]
fn pending_extension_can_be_inspected_and_revised_in_place_without_installing() -> Result<(), String>
{
    let mut wrong = supplement_package("1.0.0");
    wrong["manifest"]["id"] = json!("unrelated");
    let mut revised = supplement_package("1.0.0");
    revised["manifest"]["record_kinds"][1]["name"] = json!("Omega-3");
    let model = Provider::new(vec![
        proposal("call-create-pending", supplement_package("1.0.0")),
        Reply::InspectPendingExtension,
        Reply::Tool(
            "call-other-target",
            "propose_extension",
            json!({"proposal_id":"not-the-selected-card","summary":"Wrong target","source_json":supplement_package("1.0.0").to_string()}),
        ),
        Reply::ReviseExtension("call-wrong-identity", wrong),
        Reply::ReviseExtension("call-revise-pending", revised),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Build my supplement tracker")?;
    app.wait_for("text:Fish oil")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let pending_id = session(dir.path())["pending"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    app.press_ready("text:Edit proposal")?;
    let input = app
        .screen()
        .input_text("label:Message")?
        .unwrap_or_default()
        .to_owned();
    assert!(input.contains("Supplements") && !input.contains(&pending_id));
    assert_eq!(session(dir.path())["editing_extension"], pending_id);
    assert_eq!(model.requests().len(), 1, "editing does not send by itself");
    let entries = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    assert_eq!(
        app.screen()
            .input_text("label:Message")?
            .unwrap_or_default(),
        input
    );
    send(&mut app, "Rename fish oil to Omega-3")?;
    app.wait_for("text:Omega-3")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let kept = session(dir.path());
    assert_eq!(kept["pending"].as_array().unwrap().len(), 1);
    assert_eq!(kept["pending"][0]["id"], pending_id);
    let signed: navi_extensions::Package =
        serde_json::from_value(kept["pending"][0]["kind"]["proposal"]["package"].clone()).unwrap();
    assert_eq!(signed.manifest.record_kinds[1].name, "Omega-3");
    let requests = model.requests();
    assert_eq!(requests.len(), 5);
    let tool_outputs = |index: usize| {
        requests[index]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["role"] == "tool")
            .map(|m| m["content"].to_string())
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert!(tool_outputs(2).contains("supplements"));
    assert!(tool_outputs(3).contains("extension_revision_target_mismatch"));
    assert!(tool_outputs(4).contains("extension_revision_id_changed"));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert!(!installed(&db, "supplements") && !installed(&db, "unrelated"));
    assert_eq!(grant(&db, "supplements", "write-events"), None);
    app.press_ready("text:Review extension")?;
    app.wait_for("text:Install and enable")?;
    app.press_ready("text:Install and enable")?;
    app.wait_for("text:Extension confirmed")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Omega-3")?;
    assert!(installed(&db, "supplements"));
    Ok(())
}
