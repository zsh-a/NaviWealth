//! Opt-in Android bank SMS capture. The host retains only validated payment
//! evidence in the shared receipt spool; the Rust engine never opens an inbox.

use nsh_core::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::infrastructure::tasks;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Status {
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub permission_granted: bool,
}

impl Status {
    pub fn active(self) -> bool {
        self.available && self.enabled && self.permission_granted
    }
}

pub fn status() -> Status {
    global::<Status>().get()
}

fn publish(data: &Value) {
    if let Ok(next) = Status::deserialize(data) {
        global::<Status>().set(next);
    }
}

pub fn listen() {
    on_host_event("sms.statusChanged", publish);
    refresh_status();
}

pub fn refresh_status() {
    tasks::spawn_app(async {
        if let Ok(answer) = host_call("sms.status", Value::Null).await {
            publish(&answer);
        }
    });
}

/// The Android permission dialog, if needed, is owned by the host. A denied
/// or revoked permission cannot be treated as an active capture setting.
pub fn set_enabled(enabled: bool) {
    tasks::spawn_app(async move {
        if let Ok(answer) = host_call("sms.setEnabled", json!({ "enabled": enabled })).await {
            publish(&answer);
        }
    });
}
