//! Android payment evidence handoff (Accessibility, opt-in notifications and bank SMS).
//!
//! The Android `PaymentAccessibilityService` extracts payment evidence strictly
//! on-device from allowlisted payment apps and spools normalized receipt files
//! into `<filesDir>/naviwealth-auto-receipts-v1/`. Notification and bank SMS hosts use the
//! same spool for normalized transactions, never raw messages. This module validates those
//! paths and keeps the file until the receipt is handled by the
//! signed `statement-importers` receipt parser and `finance_receipt_queue`.
//! Only a new, unambiguous capture can use the separate auto-record grant.

use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

use nsh_core::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    features::import::statement_import,
    infrastructure::{diagnostics, tasks},
};

// The host delivers oldest files first. Serialize drains and a reminder tap
// so review cannot open while its captured receipt is still being parsed.
static DRAIN: LazyLock<futures::lock::Mutex<()>> = LazyLock::new(|| futures::lock::Mutex::new(()));

/// App-private spool folder shared with `AccessibilityReceiptSpool.DIR`.
pub const AUTO_FOLDER: &str = "naviwealth-auto-receipts-v1";
/// Maximum size of one spooled canonical receipt file.
const MAX_BYTES: u64 = 4096;
const TRACE_PREFIX: &str = "NAVI-TRACE/1 ";
const TRACE_HEADER_BYTES: u64 = (TRACE_PREFIX.len() + 32 + 1) as u64;
/// Maximum text length accepted for a single receipt.
const MAX_TEXT: usize = 4000;
/// Upper bound on files drained in a single host event.
const MAX_FILES_PER_BATCH: usize = 200;

/// Live status reported by the Android Accessibility host bridge.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Status {
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub service_enabled: bool,
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub notify: bool,
}

impl Status {
    /// Active only when both the system Accessibility service and the in-app
    /// toggle are turned on.
    pub fn active(&self) -> bool {
        self.available && self.service_enabled && self.enabled && self.connected
    }
}

/// Foreground UI action requested by the accessibility bridge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// One or more newly captured receipts entered the pending review queue.
    Queued(usize),
    Recorded {
        saved: usize,
        pending: usize,
    },
    /// The owner tapped a local capture notification to review pending receipts.
    OpenReceipts,
}

#[derive(Clone, Default, PartialEq)]
struct PendingEvent(Option<Event>);

#[derive(Debug, Clone, Default, Deserialize)]
struct ReceiptBatch {
    #[serde(default)]
    files: Vec<SpooledFile>,
}

#[derive(Debug, Clone, Deserialize)]
struct SpooledFile {
    path: PathBuf,
}

/// Current accessibility auto-capture status (tracked).
pub fn status() -> Status {
    global::<Status>().get()
}

/// Pending foreground event from the accessibility host (tracked).
pub fn event() -> Option<Event> {
    global::<PendingEvent>().with(|pending| pending.0)
}

/// Marks the pending foreground event as handled.
pub fn clear_event() {
    global::<PendingEvent>().set(PendingEvent(None));
}

/// Whether `path` names a plain `.txt` file directly inside [`AUTO_FOLDER`].
pub(crate) fn inside_auto_folder(path: &Path) -> bool {
    path.is_absolute()
        && path.parent().and_then(Path::file_name) == Some(AUTO_FOLDER.as_ref())
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                !name.starts_with('.')
                    && name.ends_with(".txt")
                    && name
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
            })
}

/// Read without consuming the evidence. Refuses links, oversized files, and any
/// path outside [`AUTO_FOLDER`].
fn read_text(path: &Path) -> Result<String, &'static str> {
    if !inside_auto_folder(path) {
        return Err("invalid_path");
    }
    let meta = std::fs::symlink_metadata(path).map_err(|_| "read_failed")?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_BYTES + TRACE_HEADER_BYTES {
        return Err("invalid_file");
    }
    std::fs::read_to_string(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::InvalidData => "invalid_file",
        _ => "read_failed",
    })
}

/// Only the canonical body reaches the signed reader.
fn receipt_envelope(raw: &str) -> Result<(&str, &str), &'static str> {
    let (trace, body) = raw
        .strip_prefix(TRACE_PREFIX)
        .and_then(|s| s.split_once('\n'))
        .filter(|(trace, _)| diagnostics::valid_trace(trace))
        .ok_or("invalid_envelope")?;
    if body.len() as u64 > MAX_BYTES {
        return Err("invalid_file");
    }
    let body = body.trim();
    if body.is_empty() || body.chars().count() >= MAX_TEXT {
        return Err("empty_receipt");
    }
    Ok((trace, body))
}

/// Subscribes to Android accessibility host events and syncs initial status.
pub fn listen() {
    on_host_event("accessibility.statusChanged", |data| {
        if let Ok(next) = Status::deserialize(data) {
            global::<Status>().set(next);
        }
    });
    on_host_event("accessibility.receipts", |data| {
        if let Ok(batch) = ReceiptBatch::deserialize(data) {
            let captures = statement_import::automatic::Batch::new();
            tasks::spawn_app(async move {
                let (pending, saved) = ingest_batch(batch, captures).await;
                if saved > 0 {
                    global::<PendingEvent>()
                        .set(PendingEvent(Some(Event::Recorded { saved, pending })));
                } else if pending > 0 {
                    global::<PendingEvent>().set(PendingEvent(Some(Event::Queued(pending))));
                }
            });
        }
    });
    on_host_event("accessibility.openReceipts", |_| {
        tasks::spawn_app(async {
            let _drain = DRAIN.lock().await;
            global::<PendingEvent>().set(PendingEvent(Some(Event::OpenReceipts)));
        });
    });
    refresh_status();
    drain();
}

async fn ingest_batch(
    batch: ReceiptBatch,
    mut captures: statement_import::automatic::Batch,
) -> (usize, usize) {
    let _drain = DRAIN.lock().await;
    for file in batch.files.into_iter().take(MAX_FILES_PER_BATCH) {
        let raw = read_text(&file.path);
        let envelope = raw
            .as_ref()
            .map_err(|reason| *reason)
            .and_then(|raw| receipt_envelope(raw));
        let (trace, text) = match envelope {
            Ok(envelope) => envelope,
            Err(reason) => {
                if reason == "read_failed" {
                    captures.require_review();
                }
                if matches!(
                    reason,
                    "invalid_file" | "invalid_envelope" | "empty_receipt"
                ) {
                    let _ = std::fs::remove_file(&file.path);
                }
                diagnostics::emit(
                    "payment.ingest",
                    "spool.read",
                    "failed",
                    Some(reason),
                    None,
                    None,
                    None,
                    None,
                );
                continue;
            }
        };
        diagnostics::emit(
            "payment.ingest",
            "host.delivered",
            "success",
            None,
            Some(trace),
            None,
            None,
            None,
        );
        diagnostics::emit(
            "payment.ingest",
            "spool.read",
            "success",
            None,
            Some(trace),
            None,
            None,
            None,
        );
        use statement_import::OpenFailure;
        match captures.stage(text, trace).await {
            Ok(())
            | Err(OpenFailure::Unreadable | OpenFailure::TooLarge | OpenFailure::ReaderMismatch) => {
                let _ = std::fs::remove_file(&file.path);
            }
            // Retry on the next drain; keep this delivery out of automatic posting.
            Err(_) => captures.require_review(),
        }
    }
    let outcome = captures.finish().await;
    if statement_import::receipt_count() == 0 {
        clear_reminder();
    }
    outcome
}

pub(crate) fn clear_reminder() {
    if cfg!(target_os = "android") {
        tasks::spawn_app(async {
            let _ = host_call("accessibility.clearReminder", Value::Null).await;
        });
    }
}

/// Queries the Android host for current Accessibility service and config state.
pub fn refresh_status() {
    tasks::spawn_app(async {
        if let Ok(answer) = host_call("accessibility.status", Value::Null).await
            && let Ok(next) = serde_json::from_value::<Status>(answer)
        {
            global::<Status>().set(next);
        }
    });
}

/// Persists the in-app auto-capture toggle and local notification preference on
/// the Android host so `PaymentAccessibilityService` honors them in background.
pub fn set_config(enabled: bool, notify: bool) {
    let turning_on = enabled && !untracked(status).enabled;
    tasks::spawn_app(async move {
        let payload = json!({ "enabled": enabled, "notify": notify });
        if let Ok(answer) = host_call("accessibility.setConfig", payload).await
            && let Ok(next) = serde_json::from_value::<Status>(answer)
        {
            let link = turning_on && next.available && next.enabled && !next.service_enabled;
            global::<Status>().set(next);
            if link {
                open_settings();
            }
        }
    });
}

/// Opens Android's system Accessibility Settings screen.
pub fn open_settings() {
    tasks::spawn_app(async {
        let _ = host_call("accessibility.openSettings", Value::Null).await;
    });
}

/// Asks the Android host to emit any spooled receipts captured while closed.
pub fn drain() {
    tasks::spawn_app(async {
        let _ = host_call("accessibility.drain", Value::Null).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_envelope_keeps_only_canonical_receipt_for_parser() {
        let trace = "1234567890abcdef1234567890abcdef";
        let text = "微信支付\n实付金额：¥24.00";
        let raw = format!("{TRACE_PREFIX}{trace}\n{text}");
        assert_eq!(receipt_envelope(&raw), Ok((trace, text)));
        assert_eq!(receipt_envelope(text), Err("invalid_envelope"));
        assert_eq!(
            receipt_envelope("NAVI-TRACE/1 invalid\n微信支付"),
            Err("invalid_envelope")
        );
        assert_eq!(
            receipt_envelope("NAVI-TRACE/2 unknown\n微信支付"),
            Err("invalid_envelope")
        );
    }

    #[test]
    fn only_plain_txt_files_directly_inside_auto_folder_are_accepted() {
        let ok = Path::new(
            "/data/user/0/com.naviwealth.app/files/naviwealth-auto-receipts-v1/ab12cd34.txt",
        );
        assert!(inside_auto_folder(ok));
        for refused in [
            "naviwealth-auto-receipts-v1/a.txt",
            "/data/files/naviwealth-auto-receipts-v1/../secret.db",
            "/data/files/other/a.txt",
            "/data/files/naviwealth-auto-receipts-v1/sub/a.txt",
            "/data/files/naviwealth-auto-receipts-v1/.tmp-a.txt",
            "/data/files/naviwealth-auto-receipts-v1/a.json",
            "/data/files/naviwealth-auto-receipts-v1/a b.txt",
        ] {
            assert!(!inside_auto_folder(Path::new(refused)), "{refused}");
        }
    }
}
