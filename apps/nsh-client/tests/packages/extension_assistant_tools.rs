//! The real model loop receives only installed, explicitly granted native extension
//! tools. Revocation changes the next registration and rejects a stale call.
use crate::common;
use common::{provider::*, *};
use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};

const TOOL: &str = "ext_shared-event-probe_today-summary";
const GRANT: &str = "/^Allow AI to use this extension/";
const PAIR: &str = "Read from 日常追踪";
const PROBE: &[u8] = include_bytes!("../fixtures/extensions/shared-event-probe.json");

const PROBE_VERSION: &str = "1.0.0";

fn pick(app: &mut Headless, package: &navi_extensions::Package) {
    pick_signed_extension(app, "extension.nshpkg", package.bytes(), package.root());
}
fn manager(app: &mut Headless) -> Result<(), String> {
    app.open_extension_manager()
}
fn probe_detail(app: &mut Headless) -> Result<(), String> {
    manager(app)?;
    app.press_ready("text:Shared event probe")?;
    app.wait_for(&format!("text:v{PROBE_VERSION} · Local package"))
}
fn leave_detail(app: &mut Headless) -> Result<(), String> {
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    Ok(())
}
fn install(
    app: &mut Headless,
    package: &navi_extensions::Package,
    label: &str,
) -> Result<(), String> {
    manager(app)?;
    pick(app, package);
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for(label)?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")
}
fn ask(app: &mut Headless, question: &str, answer: &str) -> Result<(), String> {
    app.press_ready("label:Personal Agent")?;
    send(app, question)?;
    app.wait_for(answer)?;
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("label:Back")
}
fn advertised(request: &Value, name: &str) -> bool {
    request["tools"].as_array().unwrap().iter().any(|tool| {
        tool["function"]["name"] == "call_tool"
            && tool["function"]["parameters"]["properties"]["name"]["enum"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == name)
    })
}
fn result(request: &Value, id: &str) -> String {
    request["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|message| message["role"] == "tool" && message["tool_call_id"] == id)
        .unwrap()["content"]
        .as_str()
        .unwrap()
        .to_owned()
}
fn grant(db: &rusqlite::Connection) -> bool {
    db.query_row(
        "SELECT granted FROM ext_grants WHERE ext='shared-event-probe' AND permission='assistant-tools'",
        [],
        |r| r.get(0),
    )
    .unwrap()
}
fn audit(db: &rusqlite::Connection, event: &str) -> i64 {
    db.query_row(
        "SELECT count(*) FROM ext_audit WHERE ext='shared-event-probe' AND event=?1",
        [event],
        |r| r.get(0),
    )
    .unwrap()
}
fn seed_other_day(db: &rusqlite::Connection) {
    let previous = StoredEvent {
        id: "00000000000000000000000000000001".into(),
        extension_id: "events".into(),
        extension_name: "日常追踪".into(),
        kind: RecordKind {
            id: "coffee".into(),
            name: "咖啡".into(),
            value: ValueSpec::Quantity {
                unit: "杯".into(),
                step: 1,
            },
            pinned: true,
        },
        day: today().plus_days(-1).to_string(),
        at_ms: jiff::Timestamp::now().as_millisecond() - 86_400_000,
        value: EventValue::Quantity(8),
    };
    db.execute(
        "INSERT INTO ext_events VALUES(?1,'events',?2)",
        rusqlite::params![previous.id, serde_json::to_string(&previous).unwrap()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO ext_storage VALUES('events',?1)",
        [json!({"secret":"OTHER-PRIVATE-DATA"}).to_string()],
    )
    .unwrap();
}

#[test]
fn selecting_all_install_permissions_still_waits_for_installation() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let count = || {
        db.query_row(
            "SELECT count(*) FROM ext_grants WHERE ext='garmin-health' AND granted=1",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    manager(&mut app)?;
    pick_bundled_extension(
        &mut app,
        "garmin.nshpkg",
        navi_extensions::examples::GARMIN_HEALTH,
    );
    app.press_ready("Import from file")?;
    app.press_ready("text:Allow all listed permissions")?;
    assert_eq!(count(), 0);
    app.press_ready("Install and enable")?;
    app.wait_for("id:extension-garmin-health")?;
    assert_eq!(count(), 4);
    Ok(())
}

#[test]
fn shared_tool_is_opt_in_and_returns_exact_owner_parameters_on_today_only() -> Result<(), String> {
    let model = Provider::new(vec![
        Reply::Text("No registered shared tool."),
        Reply::Text("No granted shared coffee data."),
        Reply::Tool("call-shared", TOOL, json!({})),
        Reply::Text("Your weighted count is 200 points."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let db = prepared_db(dir.path());
    seed_other_day(&db);
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.wait_for("label:咖啡 +1 杯")?;
    app.press_ready("label:咖啡 +1 杯")?;
    app.wait_for("text:Logged · 咖啡 +1 杯")?;
    app.press_ready("label:咖啡 +1 杯")?;
    install(
        &mut app,
        &navi_extensions::Package::from_source_json(PROBE).unwrap(),
        "text:Shared event probe",
    )?;
    assert!(!grant(&db));
    ask(
        &mut app,
        "Shared event summary today?",
        "No registered shared tool.",
    )?;
    assert!(!advertised(&model.requests()[0], TOOL));
    probe_detail(&mut app)?;
    app.press_ready(format!("text:{GRANT}").as_str())?;
    assert!(grant(&db));
    leave_detail(&mut app)?;
    ask(
        &mut app,
        "Shared event summary now?",
        "No granted shared coffee data.",
    )?;
    assert!(!advertised(&model.requests()[1], TOOL));
    probe_detail(&mut app)?;
    app.open_extension_section("Permissions")?;
    app.press_ready(format!("text:{PAIR}").as_str())?;
    app.wait_for("id:extension-control-weight >> text:95 points")?;
    app.press_ready("label:Increase Fixture weight")?;
    app.wait_for("id:extension-control-weight >> text:100 points")?;
    app.press_ready("label:Increase Fixture limit")?;
    app.wait_for("id:extension-control-limit >> text:275 points")?;
    leave_detail(&mut app)?;
    app.wait_for("text:200 points")?;
    ask(
        &mut app,
        "What is my weighted event count?",
        "Your weighted count is 200 points.",
    )?;
    let requests = model.requests();
    assert_eq!(requests.len(), 4);
    assert!(advertised(&requests[2], TOOL));
    let raw = result(&requests[3], "call-shared");
    let data: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(data["extension_id"], "shared-event-probe");
    assert_eq!(data["version"], PROBE_VERSION);
    assert_eq!(data["as_of"], today().to_string());
    let fact = |id: &str| {
        data["facts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(fact("shared-count")["value"], 2);
    assert_eq!(fact("weighted-count")["value"], 200);
    assert_eq!(fact("weighted-count")["unit"], "count");
    assert_eq!(fact("limit")["value"], 275);
    assert_eq!(fact("weight")["value"], 100);
    assert_eq!(fact("weight")["unit"], "count");
    assert!(!raw.contains("OTHER-PRIVATE-DATA"));
    assert!(!raw.contains("synthetic-owner-key"));
    assert_eq!(
        db.query_row("SELECT count(*) FROM ext_events", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        3
    );
    assert_eq!(audit(&db, "assistant-tool-requested"), 1);
    assert_eq!(audit(&db, "assistant-tool-ran"), 1);
    let kept = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), kept, None);
    app.press_ready("label:Personal Agent")?;
    app.wait_for("Your weighted count is 200 points.")?;
    settle();
    assert_eq!(
        model.requests().len(),
        4,
        "restart never repeats tool/model calls"
    );
    assert_eq!(audit(&db, "assistant-tool-ran"), 1);
    Ok(())
}

#[test]
fn installed_health_subscription_and_asset_capabilities_are_opt_in_and_read_only()
-> Result<(), String> {
    use navi_finance::{
        account::{Account, defaults},
        journal, repository,
    };

    const HEALTH: &str = "extc_garmin-health_health-history";
    const SUBS: &str = "ext_subs_monthly-charges";
    const HISTORY: &str = "extc_asset-overview_period-summary";
    const BREAKDOWN: &str = "extc_asset-overview_period-breakdown";
    let day = today().to_string();
    let page = json!({"offset":0,"limit":4});
    let model = Provider::new(vec![
        Reply::Text("No optional agent tools."),
        Reply::Tool("health", HEALTH, json!({"from":day,"to":day})),
        Reply::Tool("subscriptions", SUBS, json!({})),
        Reply::Tool(
            "history",
            HISTORY,
            json!({"period":"month","page":page,"gaps":page}),
        ),
        Reply::Tool(
            "breakdown",
            BREAKDOWN,
            json!({"period":"month","end":day,"page":page}),
        ),
        Reply::Text("Read the three optional sources."),
        Reply::Tool("denied-subscriptions", SUBS, json!({})),
        Reply::Text("The financial and health permissions were revoked."),
        Reply::Text("The optional tools are no longer available."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(
        dir.path(),
        &[
            OptionalFixture::GarminHealth,
            OptionalFixture::Subscriptions,
        ],
    );
    let db = prepared_db(dir.path());
    let entry = |id: &str, days_ago: i32, payee: &str| journal::Entry {
        id: id.into(),
        at: today().plus_days(-days_ago).0.at(9, 0, 0, 0),
        payee: payee.into(),
        note: String::new(),
        source: journal::Source::Manual,
    };
    let cash = Account::parse("资产:Agent ledger").unwrap();
    repository::save(
        &db,
        &journal::opening(entry("opening", 40, "Opening"), &cash, 100_000).unwrap(),
    )
    .unwrap();
    for (id, days_ago) in [("subscription-last", 1), ("subscription-first", 31)] {
        repository::save(
            &db,
            &journal::spend(
                entry(id, days_ago, "Test recurring"),
                &cash,
                &defaults::other_expense(),
                1999,
            )
            .unwrap(),
        )
        .unwrap();
    }
    for (date, steps) in [
        (day.clone(), 1234),
        (today().plus_days(-1).to_string(), 9999),
    ] {
        db.execute(
            "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,0)",
            rusqlite::params![date, json!({"day":date,"steps":steps}).to_string()],
        )
        .unwrap();
    }
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    ask(
        &mut app,
        "What optional tools are available?",
        "No optional agent tools.",
    )?;
    let all = [HEALTH, SUBS, HISTORY, BREAKDOWN];
    assert!(
        all.iter()
            .all(|name| !advertised(&model.requests()[0], name))
    );
    for name in ["Garmin 健康", "固定支出管理", "资产概览"] {
        manager(&mut app)?;
        app.press_ready(&format!("text:{name}"))?;
        app.press_ready(&format!("text:{GRANT}"))?;
        leave_detail(&mut app)?;
    }
    ask(
        &mut app,
        "Read my health, recurring costs and asset change.",
        "Read the three optional sources.",
    )?;
    let requests = model.requests();
    assert!(all.iter().all(|name| advertised(&requests[1], name)));
    let health: Value = serde_json::from_str(&result(&requests[2], "health")).unwrap();
    let series = &health["data"]["series"];
    assert_eq!(series["garmin"].as_array().unwrap().len(), 1, "{health}");
    assert_eq!(series["garmin"][0]["steps"], 1234, "{health}");
    assert!(series["weight"].is_null());
    let subscriptions: Value =
        serde_json::from_str(&result(&requests[3], "subscriptions")).unwrap();
    assert!(
        subscriptions["text"]
            .as_str()
            .is_some_and(|text| text.contains("¥19.99")),
        "{subscriptions}"
    );
    assert_eq!(subscriptions["facts"][0]["value"], 0, "{subscriptions}");
    assert_eq!(
        subscriptions["facts"][1]["value"], 0,
        "unconfirmed items are not costs"
    );
    let history: Value = serde_json::from_str(&result(&requests[4], "history")).unwrap();
    assert_eq!(history["data"]["latest"]["net_minor"], "96002", "{history}");
    assert_eq!(history["data"]["points"]["limit"], 4);
    let breakdown: Value = serde_json::from_str(&result(&requests[5], "breakdown")).unwrap();
    assert_eq!(breakdown["data"]["end_minor"], "96002", "{breakdown}");
    assert_eq!(breakdown["data"]["details"]["limit"], 4);
    let grant_rows = |permission: &str| -> i64 {
        db.query_row("SELECT count(*) FROM ext_grants WHERE ext IN ('garmin-health','subs','asset-overview') AND permission=?1 AND granted=1", [permission], |r| r.get(0)).unwrap()
    };
    assert_eq!(grant_rows("assistant-tools"), 3);
    for (name, selector) in [
        ("Garmin 健康", "text:/^Read recent health series/"),
        ("固定支出管理", "text:/^Read CNY transactions/"),
        ("资产概览", "text:Allow AI to use this extension"),
    ] {
        manager(&mut app)?;
        app.press_ready(&format!("text:{name}"))?;
        if name != "资产概览" {
            app.open_extension_section("Permissions")?;
        }
        app.press_ready(selector)?;
        leave_detail(&mut app)?;
    }
    ask(
        &mut app,
        "Read those sources again.",
        "The financial and health permissions were revoked.",
    )?;
    let requests = model.requests();
    assert!(!advertised(&requests[6], HEALTH));
    assert!(!advertised(&requests[6], HISTORY));
    assert!(!advertised(&requests[6], BREAKDOWN));
    let denied: Value =
        serde_json::from_str(&result(&requests[7], "denied-subscriptions")).unwrap();
    assert_eq!(denied["facts"], subscriptions["facts"]);
    assert!(!denied["text"].as_str().unwrap().contains("¥19.99"));
    for name in ["Garmin 健康", "固定支出管理"] {
        manager(&mut app)?;
        app.press_ready(&format!("text:{name}"))?;
        app.press_ready(&format!("text:{GRANT}"))?;
        leave_detail(&mut app)?;
    }
    ask(
        &mut app,
        "Read optional data again.",
        "The optional tools are no longer available.",
    )?;
    assert!(
        all.iter()
            .all(|name| !advertised(&model.requests()[8], name))
    );
    assert_eq!(grant_rows("assistant-tools"), 0);
    assert_eq!(repository::transactions(&db).unwrap().len(), 3);
    assert_eq!(
        db.query_row("SELECT count(*) FROM wearable_days", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        2
    );
    Ok(())
}

#[test]
fn a_revoked_then_regranted_pair_invalidates_the_running_turn() -> Result<(), String> {
    let (release, gate) = std::sync::mpsc::channel();
    let model = Provider::new(vec![
        Reply::AfterSignal(Box::new(Reply::Tool("stale-shared", TOOL, json!({}))), gate),
        Reply::Text("Extension data is unavailable."),
        Reply::Text("Tool is no longer registered."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    install(
        &mut app,
        &navi_extensions::Package::from_source_json(PROBE).unwrap(),
        "text:Shared event probe",
    )?;
    probe_detail(&mut app)?;
    app.press_ready(format!("text:{GRANT}").as_str())?;
    app.open_extension_section("Permissions")?;
    app.press_ready(format!("text:{PAIR}").as_str())?;
    app.wait_for("id:extension-control-limit >> text:250 points")?;
    leave_detail(&mut app)?;
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Read my shared event summary")?;
    model.wait_for_requests(1)?;
    assert!(advertised(&model.requests()[0], TOOL));
    app.press_ready("label:Back")?;
    probe_detail(&mut app)?;
    app.open_extension_section("Permissions")?;
    app.press_ready(format!("text:{PAIR}").as_str())?;
    app.wait_for("text:Waiting for dependency")?;
    // Even when the identical permission is granted again, the registration
    // captured before revocation is stale and cannot run.
    app.press_ready(format!("text:{PAIR}").as_str())?;
    app.wait_for("id:extension-control-limit >> text:250 points")?;
    leave_detail(&mut app)?;
    release.send(()).unwrap();
    app.press_ready("label:Personal Agent")?;
    app.wait_for("Extension data is unavailable.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    let requests = model.requests();
    assert_eq!(requests.len(), 2);
    let raw = result(&requests[1], "stale-shared");
    assert!(raw.contains("extension_tool_unavailable"), "{raw}");
    assert!(!raw.contains("weighted-count"), "{raw}");
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        audit(&db, "assistant-tool-requested"),
        0,
        "revoked tool never dispatched"
    );
    app.press_ready("label:Back")?;
    probe_detail(&mut app)?;
    app.press_ready(format!("text:{GRANT}").as_str())?;
    assert!(!grant(&db));
    leave_detail(&mut app)?;
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Can you read it now?")?;
    app.wait_for("Tool is no longer registered.")?;
    assert!(!advertised(&model.requests()[2], TOOL));
    Ok(())
}

#[test]
fn published_fact_tool_reads_today_publications_not_the_selected_review_period()
-> Result<(), String> {
    let model = Provider::new(vec![
        Reply::Text("Only Review has access."),
        Reply::Tool("fact-call", "read_extension_facts", json!({})),
        Reply::Text("Current publication read."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let mut entries = model.account();
    entries.extend(pasta_today());
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    let package = json!({"manifest":{"id":"scope-facts","name":"Scope fact fixture","version":"1.0.0","api":"4","slots":["today-cards","review-sections"],"permissions":["publish-facts","assistant-tools"],"tools":[{"id":"summary","label":"Summary","description":"Fixture summary"}]},
        "script":r#"import { element,append,text } from "nsh:rt";
export function Contribution({scope}) {
    const label=element("text");
    append(label,text(scope.type==="today" ? "Today publication" : "Review publication"));
    return label;
}
export function readFacts(data) {
    return data.scope.type==="today"
        ? [{id:"total",label:"Today fixture",value:10,unit:"count"}]
        : [{id:"total",label:"Review fixture",value:999,unit:"count"}];
}
export function assistantTool({id,data}) {
    return {text:"Synthetic fixture",facts:[]};
}"#});
    install(
        &mut app,
        &navi_extensions::Package::from_source_json(package.to_string().as_bytes()).unwrap(),
        "text:Scope fact fixture",
    )?;
    app.wait_for("text:Today publication")?;
    ask(
        &mut app,
        "What facts are available?",
        "Only Review has access.",
    )?;
    assert!(!advertised(&model.requests()[0], "read_extension_facts"));
    manager(&mut app)?;
    app.press_ready("text:Scope fact fixture")?;
    app.press_ready(format!("text:{GRANT}").as_str())?;
    leave_detail(&mut app)?;
    app.press_ready("label:Review")?;
    common::review::choose(&mut app, "This week")?;
    app.wait_for("text:Review publication")?;
    ask(
        &mut app,
        "What is currently published?",
        "Current publication read.",
    )?;
    let requests = model.requests();
    assert!(advertised(&requests[1], "read_extension_facts"));
    let raw = result(&requests[2], "fact-call");
    let data: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(data["scope"], "today-slot");
    let own = data["providers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["extension_id"] == "scope-facts")
        .unwrap_or_else(|| panic!("provider unavailable: {raw}"));
    assert_eq!(own["facts"][0]["value"], 10);
    assert_eq!(own["facts"][0]["label"], "Today fixture");
    assert!(!raw.contains("Review fixture"));
    Ok(())
}

#[test]
fn ai_authored_native_tool_is_inert_until_install_and_separate_grant() -> Result<(), String> {
    let package = json!({
        "manifest":{"id":"fixture-tool","name":"Fixture tool","version":"1.0.0","api":"4","slots":[],
            "permissions":["assistant-tools"],"tools":[{"id":"summary","label":"Fixture summary","description":"Read the synthetic fixture value"}]},
        "script":r#"export function assistantTool({id,data}) {
    return {text:"Synthetic fixture value",facts:[{id:"fixture",label:"Fixture value",value:42,unit:"count"}]};
}"#});
    let model = Provider::new(vec![
        Reply::Tool(
            "create-tool",
            "propose_extension",
            json!({"summary":"A read-only tool returning a fixed fixture value.","source_json":package.to_string()}),
        ),
        Reply::Text("The tool is not granted."),
        Reply::Tool("call-granted-tool", "ext_fixture-tool_summary", json!({})),
        Reply::Text("The fixture value is available."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    send(&mut app, "Create a sample read-only assistant tool")?;
    app.wait_for("text:Metadata checked · not executed")?;
    assert!(!app.shows("text:Fixture value · 42"));
    app.wait_for("text:Read-only assistant tools")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert_eq!(model.requests().len(), 1);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let installed = || {
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM ext_packages WHERE ext='fixture-tool')",
            [],
            |r| r.get::<_, bool>(0),
        )
        .unwrap()
    };
    assert!(!installed());
    app.press_ready("text:Review extension")?;
    app.wait_for("text:Install and enable")?;
    app.press_ready("text:Install and enable")?;
    app.wait_for("text:Extension confirmed")?;
    assert!(installed());
    assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='fixture-tool' AND permission='assistant-tools'",[],|r|r.get::<_,bool>(0)).unwrap());
    send(&mut app, "Call the fixture tool")?;
    app.wait_for("The tool is not granted.")?;
    app.wait_for_gone("text:Stop", GONE)?;
    assert!(!advertised(
        &model.requests()[1],
        "ext_fixture-tool_summary"
    ));
    app.press_ready("label:Back")?;
    manager(&mut app)?;
    app.press_ready("text:Fixture tool")?;
    app.press_ready(&format!("text:{GRANT}"))?;
    leave_detail(&mut app)?;
    ask(
        &mut app,
        "Read the fixture value",
        "The fixture value is available.",
    )?;
    let requests = model.requests();
    assert!(advertised(&requests[2], "ext_fixture-tool_summary"));
    let raw = result(&requests[3], "call-granted-tool");
    let output: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(output["text"], "Synthetic fixture value");
    assert_eq!(output["facts"][0]["value"], 42);
    Ok(())
}

#[test]
fn one_switch_enables_today_context_and_structured_tasks() -> Result<(), String> {
    const CONTEXT: &str = "extc_today-overview_day-summary";
    const TASK: &str = "extm_today-overview_day-reflection";
    let date = today().to_string();
    let model = Provider::new(vec![
        Reply::Text("No agent capability enabled."),
        Reply::Tool("day-context", CONTEXT, json!({})),
        Reply::Text("Today's context is available."),
        Reply::Tool(
            "invalid-task",
            TASK,
            json!({"input":{"day":date,"observations":"No meals."},"output":{"unexpected":true}}),
        ),
        Reply::Tool(
            "invalid-native",
            TASK,
            json!({"input":{"day":"2026-02-30","observations":"No meals."},"output":{"summary":"Impossible date."}}),
        ),
        Reply::Tool(
            "valid-task",
            TASK,
            json!({"input":{"day":date,"observations":"No meals."},"output":{"summary":"No meal records today."}}),
        ),
        Reply::Text("A structured reflection was saved."),
        Reply::Text("The capability was revoked."),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), model.account(), None);
    ask(
        &mut app,
        "Read today's summary.",
        "No agent capability enabled.",
    )?;
    assert!(!advertised(&model.requests()[0], CONTEXT));
    assert!(!advertised(&model.requests()[0], TASK));
    manager(&mut app)?;
    app.press_ready("text:今日总览")?;
    app.press_ready(&format!("text:{GRANT}"))?;
    leave_detail(&mut app)?;
    ask(
        &mut app,
        "Read today's summary.",
        "Today's context is available.",
    )?;
    let requests = model.requests();
    assert!(advertised(&requests[1], CONTEXT));
    assert!(advertised(&requests[1], TASK));
    let context: Value = serde_json::from_str(&result(&requests[2], "day-context")).unwrap();
    assert_eq!(context["extension_id"], "today-overview");
    assert_eq!(context["scope"], "agent-context");
    assert_eq!(context["as_of"], date);
    assert!(context["data"].is_object());
    ask(
        &mut app,
        "Write a structured reflection for today based on the summary.",
        "A structured reflection was saved.",
    )?;
    let requests = model.requests();
    assert_eq!(
        requests.len(),
        7,
        "structured completion never calls a second model endpoint"
    );
    assert!(advertised(&requests[3], CONTEXT));
    assert!(advertised(&requests[3], TASK));
    let rejected = result(&requests[4], "invalid-task");
    assert!(
        rejected.contains("schema error")
            && rejected.contains("summary")
            && rejected.contains("unexpected"),
        "rejected result: {rejected}"
    );
    let native_rejected = result(&requests[5], "invalid-native");
    assert!(
        native_rejected.contains("extension_model_task_invalid"),
        "native rejected result: {native_rejected}"
    );
    let accepted: Value = serde_json::from_str(&result(&requests[6], "valid-task")).unwrap();
    assert_eq!(accepted["validated"], true);
    let sessions = records(dir.path(), "assistant_sessions");
    let receipts = sessions
        .iter()
        .flat_map(|session| session["messages"].as_array().into_iter().flatten())
        .filter_map(|message| {
            message
                .get("model_task_receipt")
                .filter(|value| !value.is_null())
        })
        .collect::<Vec<_>>();
    assert_eq!(
        receipts.len(),
        1,
        "invalid and ungranted tasks produce no receipts"
    );
    assert_eq!(receipts[0]["source"]["id"], "today-overview");
    assert_eq!(receipts[0]["task"]["id"], "day-reflection");
    assert_eq!(
        receipts[0]["value"],
        json!({"summary":"No meal records today."})
    );
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM assistant_artifacts WHERE kind='model_task_receipt'",
            [],
            |row| row.get::<_, u32>(0)
        )
        .unwrap(),
        1
    );
    manager(&mut app)?;
    app.press_ready("text:今日总览")?;
    app.press_ready(&format!("text:{GRANT}"))?;
    leave_detail(&mut app)?;
    ask(
        &mut app,
        "Read today's context again.",
        "The capability was revoked.",
    )?;
    assert!(!advertised(&model.requests()[7], CONTEXT));
    assert!(!advertised(&model.requests()[7], TASK));
    Ok(())
}
