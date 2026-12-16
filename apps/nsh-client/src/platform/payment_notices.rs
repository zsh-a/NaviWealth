//! Owner-authorized Android payment notification capture; only normalized receipts enter Rust.

use nsh_core::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::infrastructure::tasks;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Status {
    #[serde(default)]
    pub available: bool,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub permission_granted: bool,
    #[serde(default)]
    pub connected: bool,
}

impl Status {
    pub fn active(&self) -> bool {
        self.available && self.enabled && self.permission_granted && self.connected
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
    on_host_event("paymentNotices.statusChanged", publish);
    refresh_status();
}

pub fn refresh_status() {
    tasks::spawn_app(async {
        if let Ok(answer) = host_call("paymentNotices.status", Value::Null).await {
            publish(&answer);
        }
    });
}

pub fn set_enabled(enabled: bool) {
    tasks::spawn_app(async move {
        if let Ok(answer) =
            host_call("paymentNotices.setEnabled", json!({ "enabled": enabled })).await
        {
            publish(&answer);
            let state = untracked(status);
            if enabled && state.available && state.enabled && !state.permission_granted {
                open_settings();
            }
        }
    });
}

pub fn open_settings() {
    tasks::spawn_app(async {
        let _ = host_call("paymentNotices.openSettings", Value::Null).await;
    });
}
