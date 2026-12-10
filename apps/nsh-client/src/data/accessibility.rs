//! Android payment evidence handoff (Accessibility, opt-in notifications and bank SMS).
//!
//! The Android `PaymentAccessibilityService` extracts payment evidence strictly
//! on-device from allowlisted payment apps and spools normalized receipt files
//! into `<filesDir>/naviwealth-auto-receipts/`. Notification and bank SMS hosts use the
//! same spool for normalized transactions, never raw messages. This module validates those
//! paths, reads and deletes each spooled copy, and feeds it into the existing
//! signed `statement-importers` receipt parser and `finance_receipt_queue`.
//! No ledger entry is written without explicit owner confirmation.

use std::path::{Path, PathBuf};

use nsh_core::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{statement_import, tasks};

/// App-private spool folder shared with `AccessibilityReceiptSpool.DIR`.
pub const AUTO_FOLDER: &str = "naviwealth-auto-receipts";
/// Maximum size of one spooled canonical receipt file.
const MAX_BYTES: u64 = 4096;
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
    pub enabled: bool,
    #[serde(default)]
    pub notify: bool,
    #[serde(default)]
    pub spooled: usize,
    #[serde(default)]
    pub last_source: String,
    #[serde(default)]
    pub last_nodes: usize,
    #[serde(default)]
    pub last_reason: String,
}

impl Status {
    /// Active only when both the system Accessibility service and the in-app
    /// toggle are turned on.
    pub fn active(&self) -> bool {
        self.available && self.service_enabled && self.enabled
    }
}

/// Foreground UI action requested by the accessibility bridge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// One or more newly captured receipts entered the pending review queue.
    Queued(usize),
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

/// Reads and deletes one spooled file. Refuses links, oversized files, and any
/// path outside [`AUTO_FOLDER`].
fn take_text(path: &Path) -> Option<String> {
    if !inside_auto_folder(path) {
        log::warn!("accessibility: refused a path outside the spool folder");
        return None;
    }
    let meta = std::fs::symlink_metadata(path)
        .ok()
        .filter(|m| m.is_file() && m.len() > 0 && m.len() <= MAX_BYTES);
    let text = meta.and_then(|_| std::fs::read_to_string(path).ok());
    let _ = std::fs::remove_file(path);
    text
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
            tasks::spawn_app(async move {
                let added = ingest_batch(batch).await;
                if added > 0 {
                    global::<PendingEvent>().set(PendingEvent(Some(Event::Queued(added))));
                }
            });
        }
    });
    on_host_event("accessibility.openReceipts", |_| {
        global::<PendingEvent>().set(PendingEvent(Some(Event::OpenReceipts)));
    });
    refresh_status();
    drain();
}

async fn ingest_batch(batch: ReceiptBatch) -> usize {
    let mut added = 0usize;
    for file in batch.files.into_iter().take(MAX_FILES_PER_BATCH) {
        let Some(raw) = take_text(&file.path) else {
            continue;
        };
        let text = raw.trim();
        if text.is_empty() || text.chars().count() >= MAX_TEXT {
            continue;
        }
        match statement_import::enqueue_receipt(text).await {
            Ok(true) => added += 1,
            Ok(false) => {}
            Err(error) => log::warn!("accessibility: ignored spooled receipt: {error}"),
        }
    }
    added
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
    tasks::spawn_app(async move {
        let payload = json!({ "enabled": enabled, "notify": notify });
        if let Ok(answer) = host_call("accessibility.setConfig", payload).await
            && let Ok(next) = serde_json::from_value::<Status>(answer)
        {
            global::<Status>().set(next);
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
    fn only_plain_txt_files_directly_inside_auto_folder_are_accepted() {
        let ok = Path::new(
            "/data/user/0/com.naviwealth.app/files/naviwealth-auto-receipts/ab12cd34.txt",
        );
        assert!(inside_auto_folder(ok));
        for refused in [
            "naviwealth-auto-receipts/a.txt",
            "/data/files/naviwealth-auto-receipts/../secret.db",
            "/data/files/other/a.txt",
            "/data/files/naviwealth-auto-receipts/sub/a.txt",
            "/data/files/naviwealth-auto-receipts/.tmp-a.txt",
            "/data/files/naviwealth-auto-receipts/a.json",
            "/data/files/naviwealth-auto-receipts/a b.txt",
        ] {
            assert!(!inside_auto_folder(Path::new(refused)), "{refused}");
        }
    }
}
