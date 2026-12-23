//! Cache offers, never download or installation authority. NSH owns the
//! selected APK and verifies it before handing it to Android.

use std::sync::OnceLock;

use nsh_core::{prelude::*, storage::Storage};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::infrastructure::{clock, tasks};

const KEY: &str = crate::infrastructure::kv_key!("updates");
const FRESH_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Check {
    #[default]
    Idle,
    Running,
    Failed,
    Downloading(Option<u16>),
    Cancelling,
    DownloadFailed,
    Ready,
    Installing,
    PermissionRequired,
    InstallFailed,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Release {
    pub version: String,
    pub notes: Option<String>,
    pub url: String,
    #[serde(rename = "canInstall")]
    pub can_install: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
struct Kept {
    checked_at_ms: i64,
    release: Option<Release>,
}

#[derive(Clone, Default, PartialEq)]
struct State {
    kept: Kept,
    status: Check,
    retry: tasks::RetryBackoff,
}

#[derive(Clone, Default)]
struct Bridge(Option<Callback<String, Value>>);

/// Connects the Rust settings and lifecycle to the mixed entry's NSH updater.
#[module]
pub struct Updates;

#[module]
impl Updates {
    /// Connect the packaged updater, not a URL supplied by the UI.
    pub fn connect(dispatch: Callback<String, Value>, _cx: &mut ModuleCx) {
        global::<Bridge>().set(Bridge(Some(dispatch)));
    }

    /// Percentage of the current APK received, if its size is known.
    pub fn progress(percent: u16, _cx: &mut ModuleCx) {
        state().update(|s| {
            if matches!(s.status, Check::Downloading(_)) {
                s.status = Check::Downloading(Some(percent.min(100)));
            }
        });
    }
}

fn state() -> Signal<State> {
    global::<State>()
}

pub fn enabled() -> bool {
    global::<Bridge>().with(|checker| checker.0.is_some())
}

pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Load the most recent check. An installed upgrade can supersede its offer.
pub fn load() {
    let kept = Storage::get_item(KEY).and_then(|raw| {
        let mut kept: Kept = serde_json::from_str(&raw).ok()?;
        kept.release = validate_offer(kept.release).ok()?;
        Some(kept)
    });
    state().set(State {
        kept: kept.unwrap_or_default(),
        status: Check::Idle,
        retry: tasks::RetryBackoff::default(),
    });
}

pub fn checked_at_ms() -> Option<i64> {
    state().with(|s| (s.kept.checked_at_ms > 0).then_some(s.kept.checked_at_ms))
}

pub fn latest() -> Option<Release> {
    state().with(|s| s.kept.release.clone())
}

pub fn status() -> Check {
    state().with(|s| s.status)
}

pub fn busy() -> bool {
    matches!(
        status(),
        Check::Running | Check::Downloading(_) | Check::Cancelling | Check::Installing
    )
}

pub fn check(force: bool) {
    refresh(force, None);
}

pub fn download() {
    if let Some(release) = latest() {
        // The last answer can outlive NSH's in-memory selection. Require
        // a fresh match before fetching the file the owner chose.
        refresh(true, Some(release.url));
    }
}

fn refresh(force: bool, requested: Option<String>) {
    // Track installation of the JS callback so the initial foreground
    // effect can run once the packaged updater is ready.
    let Some(bridge) = global::<Bridge>().with(|b| b.0.clone()) else {
        return;
    };
    if untracked(|| {
        busy()
            || (!force
                && (matches!(
                    status(),
                    Check::Ready | Check::PermissionRequired | Check::InstallFailed
                ) || fresh()
                    || !state().with_untracked(|s| s.retry.ready(clock::now_ms()))))
    }) {
        return;
    }
    state().update(|s| s.status = Check::Running);
    tasks::spawn_app(async move {
        let _permit = if force {
            None
        } else {
            let permit = tasks::automatic(tasks::AutomaticTask::Updates).await;
            if permit.is_none()
                || lifecycle() != nsh_core::platform::Lifecycle::Active
                || !network().online()
            {
                state().update(|s| s.status = Check::Idle);
                return;
            }
            permit
        };
        let result = async {
            let value = bridge.call_async("check".into()).await?;
            let release = serde_json::from_value::<Option<Release>>(value)
                .map_err(|error| error.to_string())?;
            validate_offer(release)
        }
        .await;
        let download = matches!(&result, Ok(Some(offer)) if requested.as_ref() == Some(&offer.url));
        state().update(|s| match result {
            Ok(release) => {
                s.kept = Kept {
                    checked_at_ms: clock::now_ms(),
                    release,
                };
                if let Ok(json) = serde_json::to_string(&s.kept) {
                    let _ = Storage::set_item(KEY, json);
                }
                s.status = if download {
                    Check::Downloading(None)
                } else {
                    Check::Idle
                };
                s.retry = tasks::RetryBackoff::default();
            }
            Err(error) => {
                log::warn!("updates: {error}");
                s.status = Check::Failed;
                s.retry.failed(clock::now_ms());
            }
        });
        if download {
            let result = bridge.call_async("download".into()).await;
            state().update(|s| {
                s.status = if s.status == Check::Cancelling {
                    Check::Idle
                } else {
                    match result.as_ref().ok().and_then(Value::as_str) {
                        Some("ready") => Check::Ready,
                        Some("cancelled") => Check::Idle,
                        _ => Check::DownloadFailed,
                    }
                };
            });
        }
    });
}

pub fn cancel() {
    if !matches!(status(), Check::Downloading(_)) {
        return;
    }
    if let Some(bridge) = global::<Bridge>().with(|b| b.0.clone()) {
        state().update(|s| s.status = Check::Cancelling);
        tasks::spawn_app(async move {
            let _ = bridge.call_async("cancel".into()).await;
        });
    }
}

pub fn install() {
    if !matches!(
        status(),
        Check::Ready | Check::PermissionRequired | Check::InstallFailed
    ) {
        return;
    }
    if let Some(bridge) = global::<Bridge>().with(|b| b.0.clone()) {
        state().update(|s| s.status = Check::Installing);
        tasks::spawn_app(async move {
            let result = bridge.call_async("install".into()).await;
            let next = match result.as_ref().ok().and_then(Value::as_str) {
                // Android opening its confirmation sheet is not proof of installation.
                Some("opened") => Check::Ready,
                Some("ERR_NSH_UPDATE_PERMISSION_REQUIRED") => Check::PermissionRequired,
                Some("ERR_NSH_UPDATE_NOT_DOWNLOADED") => Check::DownloadFailed,
                _ => Check::InstallFailed,
            };
            state().update(|s| s.status = next);
        });
    }
}

fn fresh() -> bool {
    checked_at_ms()
        .is_some_and(|checked| (0..FRESH_MS).contains(&clock::now_ms().saturating_sub(checked)))
}

fn repository() -> &'static str {
    static APP: OnceLock<Value> = OnceLock::new();
    APP.get_or_init(|| {
        serde_json::from_str(include_str!("../../nsh.json")).expect("valid packaged app metadata")
    })["updater"]["github"]
        .as_str()
        .expect("packaged updater names a GitHub repository")
}

// The repository also publishes catalogs. Only trust this version's exact release assets.
fn validate_offer(release: Option<Release>) -> Result<Option<Release>, String> {
    let Some(release) = release else {
        return Ok(None);
    };
    let version = Version::parse(&release.version).map_err(|error| error.to_string())?;
    let expected = format!(
        "https://github.com/{}/releases/download/nsh-v{version}/NaviWealth.apk",
        repository()
    );
    if !release.can_install || release.url != expected {
        return Err("unexpected Android release link".into());
    }
    let installed = Version::parse(current()).expect("the Rust package has a SemVer version");
    Ok((version > installed).then_some(release))
}
