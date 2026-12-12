//! Keep the last successful answer from the packaged NSH updater. Settings
//! can request a fresh check and open the approved release link.

use std::sync::OnceLock;

use nsh_core::{prelude::*, storage::Storage};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::infrastructure::{clock, tasks};

const KEY: &str = "updates.v3";
const LEGACY_KEY: &str = "updates.v2";
const FRESH_MS: i64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Check {
    #[default]
    Idle,
    Running,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Release {
    pub version: String,
    pub notes: Option<String>,
    pub url: String,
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
struct Checker(Option<Callback<(), Value>>);

/// Connects the Rust settings and lifecycle to the mixed entry's NSH updater.
#[module]
pub struct Updates;

#[module]
impl Updates {
    /// Registers the packaged runtime's asynchronous update check.
    pub fn set_checker(check: Callback<(), Value>, _cx: &mut ModuleCx) {
        global::<Checker>().set(Checker(Some(check)));
    }
}

fn state() -> Signal<State> {
    global::<State>()
}

pub fn enabled() -> bool {
    global::<Checker>().with(|checker| checker.0.is_some())
}

pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Load the most recent check. An installed upgrade can supersede its offer.
pub fn load() {
    let kept = Storage::get_item(KEY).map_or_else(legacy_kept, |raw| {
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

pub fn check(force: bool) {
    // Track installation of the JS callback so the initial foreground
    // effect can run once the packaged updater is ready.
    let Some(checker) = global::<Checker>().with(|checker| checker.0.clone()) else {
        return;
    };
    if untracked(|| {
        status() == Check::Running
            || (!force && (fresh() || !state().with_untracked(|s| s.retry.ready(clock::now_ms()))))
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
            let value = checker.call_async(()).await?;
            let release = serde_json::from_value::<Option<Release>>(value)
                .map_err(|error| error.to_string())?;
            validate_offer(release)
        }
        .await;
        state().update(|s| match result {
            Ok(release) => {
                s.kept = Kept {
                    checked_at_ms: clock::now_ms(),
                    release,
                };
                if let Ok(json) = serde_json::to_string(&s.kept) {
                    let _ = Storage::set_item(KEY, json);
                }
                s.status = Check::Idle;
                s.retry = tasks::RetryBackoff::default();
            }
            Err(error) => {
                log::warn!("updates: {error}");
                s.status = Check::Failed;
                s.retry.failed(clock::now_ms());
            }
        });
    });
}

fn fresh() -> bool {
    checked_at_ms()
        .is_some_and(|checked| (0..FRESH_MS).contains(&clock::now_ms().saturating_sub(checked)))
}

fn app_metadata() -> &'static Value {
    static APP: OnceLock<Value> = OnceLock::new();
    APP.get_or_init(|| {
        serde_json::from_str(include_str!("../../nsh.json")).expect("valid packaged app metadata")
    })
}

/// The repository also publishes catalog releases. Only accept the Android
/// release URL generated for this exact app version by the release workflow.
fn validate_offer(release: Option<Release>) -> Result<Option<Release>, String> {
    let Some(release) = release else {
        return Ok(None);
    };
    let version = Version::parse(&release.version).map_err(|error| error.to_string())?;
    let repo = app_metadata()["updater"]["github"]
        .as_str()
        .expect("packaged updater names a GitHub repository");
    let expected = format!("https://github.com/{repo}/releases/tag/nsh-v{version}");
    if release.url != expected {
        return Err("unexpected Android release link".into());
    }
    let installed = Version::parse(current()).expect("the Rust package has a SemVer version");
    Ok((version > installed).then_some(release))
}

fn legacy_kept() -> Option<Kept> {
    let record: Value = serde_json::from_str(&Storage::get_item(LEGACY_KEY)?).ok()?;
    let manifest: Value = serde_json::from_str(record["manifest"].as_str()?).ok()?;
    if manifest["id"] != app_metadata()["id"] {
        return None;
    }
    let release = Release {
        version: manifest["version"].as_str()?.into(),
        notes: manifest["notes"].as_str().map(str::to_owned),
        url: manifest["platforms"]["android"]["url"].as_str()?.into(),
    };
    Some(Kept {
        checked_at_ms: record["checked_at_ms"].as_i64()?,
        release: validate_offer(Some(release)).ok()?,
    })
}
