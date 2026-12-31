//! Host-contract fixture for the native diagnostics settings and trace drill-down.
use crate::common::*;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

#[test]
fn diagnostics_page_reads_activity_and_opens_trace() -> Result<(), String> {
    const TRACE: &str = "1234567890abcdef1234567890abcdef";
    let detailed = Arc::new(AtomicBool::new(false));
    let requested = Arc::new(Mutex::new(Vec::<serde_json::Value>::new()));
    let status = {
        let detailed = detailed.clone();
        move || {
            json!({
                "available": true,
                "detailed_until_ms": if detailed.load(Ordering::Relaxed) { 4_000_000_000_000i64 } else { 0 },
                "detailed_module": null, "dropped": 0, "suppressed": 0,
            })
        }
    };
    let event = |name: &str, outcome: &str, reason: Option<&str>| {
        json!({
            "schema_version":1, "ts_ms":1_798_000_000_000i64,
            "session_id":TRACE, "runtime":"kotlin", "level":"INFO",
            "module":"payment.accessibility", "event":name,
            "outcome":outcome, "reason":reason, "trace_id":TRACE,
            "count":18, "source":"wechat",
            "details": {"nodes_visited":320,"limit_reason":"nodes"},
        })
    };
    let config = mixed_config();
    naviwealth_app::disable_live_market_data();
    let read = status.clone();
    config
        .host
        .handle("diagnostics.status", move |call| call.resolve(read()));
    let set = detailed.clone();
    config.host.handle("diagnostics.setDetailed", move |call| {
        set.store(call.data()["enabled"].as_bool().unwrap(), Ordering::Relaxed);
        call.resolve(status());
    });
    let seen = requested.clone();
    let events = json!([
        event("scan.finished", "skipped", Some("tree_limit")),
        event("event.received", "received", None),
        {
            "schema_version": 1, "ts_ms": 1_798_000_000_000i64,
            "session_id": TRACE, "engine_id": TRACE, "runtime": "kotlin", "level": "ERROR",
            "module": "app", "event": "app.engine_uncaught", "outcome": "failed"
        }
    ]);
    config.host.handle("diagnostics.query", move |call| {
        seen.lock().unwrap().push(call.data().clone());
        call.resolve(json!({"events": events, "dropped": 0}));
    });
    config.host.handle("diagnostics.export", |call| {
        call.resolve(json!({"path":"relative-path-is-not-shareable"}));
    });
    let mut app = Headless::start(config).unwrap();
    app.press_ready("label:Settings")?;
    app.wait_for("id:settings-index")?;
    assert!(!app.shows("label:/^Diagnostics & logs/"));
    app.type_ready("id:settings-search", "diagnostics & logs")?;
    app.wait_for("label:Diagnostics & logs, About NaviWealth")?;
    app.clear_ready("id:settings-search")?;
    app.press_ready("label:/^About NaviWealth, /")?;
    app.press_ready("label:/^Diagnostics & logs/")?;
    app.wait_for("Export report")?;
    let export = app.screen().layout("text:Export report")?.unwrap();
    assert!(
        !export.hidden && !export.clipped,
        "export requires scrolling"
    );
    app.press_ready("text:Export report")?;
    app.wait_for("Could not export report")?;
    app.wait_for("Scan result")?;
    app.wait_for("Window too complex")?;
    app.wait_for("Uncaught NSH exception")?;
    app.press_ready("text:Detailed recording · 15 min")?;
    app.wait_for("Stop detailed recording")?;
    assert!(detailed.load(Ordering::Relaxed));
    app.press_ready("text:Scan result")?;
    app.wait_for("Activity trace")?;
    app.wait_for(TRACE)?;
    app.wait_for("text:/nodes_visited: 320/")?;
    assert!(
        requested
            .lock()
            .unwrap()
            .iter()
            .any(|query| query["trace_id"] == TRACE)
    );
    Ok(())
}
