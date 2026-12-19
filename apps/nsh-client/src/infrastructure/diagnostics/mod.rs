//! Typed, payload-free diagnostics over the Android application-level writer.
//! The writer is independent of this runtime, so background captures remain
//! visible when the Rust engine subsequently starts.

mod operation;
pub(crate) use operation::{Operation, observe};

use nsh_core::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Status {
    pub available: bool,
    pub detailed_until_ms: i64,
    pub detailed_module: Option<String>,
    pub dropped: u64,
    #[serde(default)]
    pub suppressed: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Event {
    pub schema_version: u32,
    pub ts_ms: i64,
    pub session_id: String,
    pub runtime: String,
    pub level: String,
    pub module: String,
    pub event: String,
    pub outcome: String,
    pub reason: Option<String>,
    pub trace_id: Option<String>,
    pub duration_ms: Option<u64>,
    pub count: Option<u32>,
    pub source: Option<String>,
    #[serde(default)]
    pub details: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Query {
    pub events: Vec<Event>,
    pub dropped: u64,
}

/// Foreground instrumentation uses the last host mode, never a poll per event.
#[derive(Clone, Default, PartialEq)]
struct RecordingMode {
    deadline: Option<Instant>,
    module: Option<String>,
}

impl RecordingMode {
    fn from_status(status: &Status, wall_ms: i64, now: Instant) -> Self {
        let remaining = status
            .detailed_until_ms
            .saturating_sub(wall_ms)
            .clamp(0, 15 * 60 * 1000);
        Self {
            deadline: (status.available && remaining > 0)
                .then(|| now + Duration::from_millis(remaining as u64)),
            module: status.detailed_module.clone(),
        }
    }

    fn active(&self, module: &str, now: Instant) -> bool {
        self.deadline.is_some_and(|deadline| now < deadline)
            && self.module.as_deref().is_none_or(|selected| {
                selected == module || selected == "payment" && module.starts_with("payment.")
            })
    }
}

fn update_mode(status: &Status) {
    global::<RecordingMode>().set(RecordingMode::from_status(
        status,
        crate::infrastructure::clock::now_ms(),
        Instant::now(),
    ));
}

pub(crate) fn detailed(module: &str) -> bool {
    global::<RecordingMode>().with_untracked(|mode| mode.active(module, Instant::now()))
}

/// The Android recorder keeps the mode across process recreation. Refresh
/// once on foreground entry, not at every keyboard/frame event.
pub(crate) fn watch_mode() {
    if cfg!(target_os = "android") {
        effect(|| {
            if lifecycle() == nsh_core::platform::Lifecycle::Active {
                crate::infrastructure::tasks::spawn_app(async {
                    let _ = status().await;
                });
            }
        });
    }
}

pub(crate) fn new_trace() -> String {
    let mut random = [0u8; 16];
    if getrandom::fill(&mut random).is_err() {
        return String::new();
    }
    random.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn valid_trace(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Only fixed event codes, opaque trace IDs and typed measurements cross this boundary.
/// The Android writer independently validates each field before persistence.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit(
    module: &'static str,
    event: &'static str,
    outcome: &'static str,
    reason: Option<&'static str>,
    trace_id: Option<&str>,
    duration_ms: Option<u64>,
    count: Option<u32>,
    source: Option<&'static str>,
) {
    emit_with_details(
        module,
        event,
        outcome,
        reason,
        trace_id,
        duration_ms,
        count,
        source,
        Value::Null,
    );
}

pub(crate) fn receipt_duplicate(
    trace: Option<&str>,
    rule: navi_finance::import::receipts::DuplicateRule,
    related_trace: Option<&str>,
    source: Option<&'static str>,
) {
    let mut details = json!({"match_rule": rule.code()});
    if let Some(id) = related_trace.filter(|id| valid_trace(id)) {
        details["related_trace_id"] = json!(id);
    }
    emit_with_details(
        "payment.ingest",
        "queue.inserted",
        "duplicate",
        Some("duplicate"),
        trace,
        None,
        None,
        source,
        details,
    );
}

#[allow(clippy::too_many_arguments)]
fn emit_with_details(
    module: &'static str,
    event: &'static str,
    outcome: &'static str,
    reason: Option<&'static str>,
    trace_id: Option<&str>,
    duration_ms: Option<u64>,
    count: Option<u32>,
    source: Option<&'static str>,
    details: Value,
) {
    #[cfg(target_os = "android")]
    {
        let args = json!({
            "module": module, "event": event, "outcome": outcome,
            "reason": reason, "trace_id": trace_id.filter(|id| valid_trace(id)),
            "duration_ms": duration_ms, "count": count, "source": source, "details": details,
        });
        crate::infrastructure::tasks::spawn_app(async move {
            if host_call("diagnostics.record", args).await.is_ok()
                && module == "payment.ingest"
                && matches!(
                    event,
                    "queue.inserted"
                        | "ledger.committed"
                        | "ledger.undone"
                        | "review.discarded"
                        | "review.linked"
                        | "review.corrected"
                        | "review.prepared"
                        | "parse.finished"
                )
            {
                global::<ReceiptActivity>().update(|v| v.0 += 1);
            }
        });
    }
    #[cfg(not(target_os = "android"))]
    {
        let level = if outcome == "failed" {
            log::Level::Warn
        } else {
            log::Level::Debug
        };
        log::log!(target: "naviwealth::diagnostics", level,
            "{module} {event} {outcome} reason={reason:?} trace={:?} duration_ms={duration_ms:?} count={count:?} source={source:?} details={details}",
            trace_id.filter(|id| valid_trace(id)));
    }
}

async fn call<T: serde::de::DeserializeOwned>(name: &str, payload: Value) -> Result<T, ()> {
    let value = host_call(name, payload).await.map_err(|_| ())?;
    serde_json::from_value(value).map_err(|_| ())
}

#[derive(Clone, Default, PartialEq)]
struct ReceiptActivity(u64);

/// Reload recent results after the Android writer acknowledges the event.
pub(crate) fn receipt_activity() -> u64 {
    global::<ReceiptActivity>().with(|v| v.0)
}

pub async fn status() -> Result<Status, ()> {
    let status: Status = call("diagnostics.status", Value::Null).await?;
    update_mode(&status);
    Ok(status)
}

pub async fn query(
    module: Option<&str>,
    trace: Option<&str>,
    level: Option<&str>,
    limit: u32,
) -> Result<Query, ()> {
    call(
        "diagnostics.query",
        json!({"module": module, "trace_id": trace, "level": level, "limit": limit}),
    )
    .await
}

pub async fn detail(enabled: bool, module: Option<&str>) -> Result<Status, ()> {
    let status: Status = call(
        "diagnostics.setDetailed",
        json!({"enabled": enabled, "module": module}),
    )
    .await?;
    update_mode(&status);
    Ok(status)
}

pub async fn clear() -> Result<(), ()> {
    call::<bool>("diagnostics.clear", Value::Null)
        .await?
        .then_some(())
        .ok_or(())
}

pub async fn export() -> Result<bool, ()> {
    #[derive(Deserialize)]
    struct Export {
        path: std::path::PathBuf,
    }
    let file: Export = call("diagnostics.export", Value::Null).await?;
    if !file.path.is_absolute() {
        return Err(());
    }
    let result = nsh_extra::share::show(
        nsh_extra::share::ShareRequest::new()
            .title("NaviWealth diagnostics".to_owned())
            .file(file.path),
    )
    .await
    .map_err(|_| ())?;
    Ok(result.action != nsh_extra::share::ShareAction::Dismissed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_mode_is_scoped_and_expires_without_polling() {
        let now = Instant::now();
        let status = Status {
            available: true,
            detailed_until_ms: 20_000,
            detailed_module: Some("keyboard".into()),
            ..Status::default()
        };
        let mode = RecordingMode::from_status(&status, 10_000, now);
        assert!(mode.active("keyboard", now));
        assert!(!mode.active("ble", now));
        assert!(!mode.active("keyboard", now + Duration::from_secs(10)));
        let expired = RecordingMode::from_status(&status, 20_001, now);
        assert!(!expired.active("keyboard", now));
    }

    #[test]
    fn generated_trace_is_random_and_valid() {
        let a = new_trace();
        let b = new_trace();
        assert!(valid_trace(&a));
        assert!(valid_trace(&b));
        assert_ne!(a, b);
        assert!(!valid_trace("private-order-123"));
    }
}
