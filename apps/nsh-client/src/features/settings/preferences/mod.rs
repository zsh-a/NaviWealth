//! Portable preferences and the selected owner-model profile. Credentials live
//! in separate device-local secret slots (see `model_profiles`).

use crate::extension_host::registry::providers::ProviderKey;
use crate::infrastructure::database as db;
use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use navi_health::{
    bodycomp::{Algorithm, Sex},
    meal::Day,
    weight::records as weight,
};

mod persistence;
pub(crate) use persistence::{RestoreSettings, prepare_export, prepare_restore, read};
mod model_profiles;
pub use model_profiles::{
    ModelProfile, active_model_id, model_profile, model_profiles, model_switch_blocked,
    ready_account, remove_model, save_model_profile, select_model,
};

/// The lowest and highest daily goal accepted, in kcal.
pub const GOAL_RANGE: std::ops::RangeInclusive<f64> = 500.0..=10_000.0;

/// Built-in curated color themes. Every theme ships a WCAG AA-verified
/// light and dark palette, including chart ramps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Porcelain & Ink with an indigo accent.
    #[default]
    Iris,
    /// Celadon mist & deep emerald-jade.
    Jade,
    /// Warm parchment paper & burnished amber.
    Parchment,
    /// Warm mineral alabaster & restrained terracotta.
    Terracotta,
    /// Neutral paper gray & monochrome graphite.
    Graphite,
}

impl Theme {
    pub const ALL: [Self; 5] = [
        Self::Iris,
        Self::Jade,
        Self::Parchment,
        Self::Terracotta,
        Self::Graphite,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Iris => "iris",
            Self::Jade => "jade",
            Self::Parchment => "parchment",
            Self::Terracotta => "terracotta",
            Self::Graphite => "graphite",
        }
    }

    pub const fn test_id(self) -> &'static str {
        match self {
            Self::Iris => "theme-option-iris",
            Self::Jade => "theme-option-jade",
            Self::Parchment => "theme-option-parchment",
            Self::Terracotta => "theme-option-terracotta",
            Self::Graphite => "theme-option-graphite",
        }
    }

    pub fn label(self) -> &'static str {
        use crate::i18n::catalog::copy;
        match self {
            Self::Iris => copy("Mineral Ink", "矿物墨蓝"),
            Self::Jade => copy("Jade", "松石青"),
            Self::Parchment => copy("Parchment", "暖纸琥珀"),
            Self::Terracotta => copy("Terracotta", "赤陶霞红"),
            Self::Graphite => copy("Graphite", "石墨极简"),
        }
    }
}

/// The appearance the app asks for, whatever the device is set to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Appearance {
    /// Follow the device (default).
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl Appearance {
    /// The engine override this choice asks for.
    pub fn scheme(self) -> nsh_core::platform::Appearance {
        match self {
            Self::System => nsh_core::platform::Appearance::System,
            Self::Light => nsh_core::platform::Appearance::Light,
            Self::Dark => nsh_core::platform::Appearance::Dark,
        }
    }
}

/// Independent of the color theme and light/dark appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VisualEffects {
    Simple,
    Frosted,
    #[default]
    Liquid,
}

/// The plausible height range, in centimetres (the scale profiles agree).
pub const HEIGHT_RANGE: std::ops::RangeInclusive<u16> = 80..=230;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub(crate) struct TopicOrder {
    pub pinned: BTreeSet<String>,
    pub archived: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BackupPlan {
    pub paused: bool,
    pub images: bool,
    pub url: String,
    pub username: String,
}

/// Everything the user set.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    models: Vec<ModelProfile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    active_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insight_options: Option<crate::features::assistant::studio::insights::Options>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal_kcal: Option<f64>,
    pub ledger: LedgerDefaults,
    pub topics: TopicOrder,
    pub providers: BTreeMap<ProviderKey, String>,
    pub price_mode: Option<navi_extensions::PriceMode>,
    pub photo_detail: bool,
    pub backup: BackupPlan,
    /// The body profile: BMI now, scale estimates later. Never a secret.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_cm: Option<u16>,
    /// An actual user-supplied calendar date, never inferred from an estimate.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "read_birth_date"
    )]
    pub birth_date: Option<Day>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sex: Option<Sex>,
    /// The goal weight, in kilograms (`None` clears it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal_kg: Option<f64>,
    /// Light, dark, or the device's choice.
    pub appearance: Appearance,
    /// Active built-in color palette.
    pub theme: Theme,
    pub visual_effects: VisualEffects,
    /// The default for new scale sessions, never a historical recalculation.
    #[serde(deserialize_with = "read_scale_algorithm")]
    pub scale_algorithm: Algorithm,
}

fn settings() -> Signal<Settings> {
    global::<Settings>()
}

thread_local! {
    static ACTIVE_STYLE: std::cell::Cell<(Theme, VisualEffects, Option<u16>)> =
        const { std::cell::Cell::new((Theme::Iris, VisualEffects::Liquid, None)) };
}

pub fn android_api() -> Option<u16> {
    cfg!(target_os = "android").then(|| nsh_core::prelude::os_version().0)
}

/// The synchronous palette bridge runs outside the reactive runtime.
pub fn style_snapshot() -> (Theme, VisualEffects, Option<u16>) {
    ACTIVE_STYLE.with(|cell| cell.get())
}

pub fn theme_snapshot() -> Theme {
    style_snapshot().0
}

fn publish(value: Settings) {
    ACTIVE_STYLE.with(|cell| cell.set((value.theme, value.visual_effects, android_api())));
    settings().set(value);
}

/// Publish only after SQLite is available, both on startup and after replacement.
pub(crate) fn load() -> Result<(), String> {
    #[cfg(debug_assertions)]
    if let Some(raw) = nsh_core::storage::Storage::get_item("fixture.settings") {
        let seed = serde_json::from_str::<Settings>(&raw).map_err(|e| e.to_string())?;
        write_metadata(&seed)?;
        nsh_core::storage::Storage::remove_item("fixture.settings");
    }
    let loaded = match db::with(read).ok_or("database unavailable")?? {
        Some(mut value) => {
            normalize(&mut value);
            model_profiles::load(&mut value);
            value
        }
        None => Settings::default(),
    };
    publish(loaded);
    Ok(())
}

pub(crate) fn with<T>(f: impl FnOnce(&Settings) -> T) -> T {
    settings().with(f)
}

fn normalize(value: &mut Settings) {
    value.goal_kcal = value.goal_kcal.filter(|goal| GOAL_RANGE.contains(goal));
    value.height_cm = value
        .height_cm
        .filter(|height| HEIGHT_RANGE.contains(height));
    value.goal_kg = value
        .goal_kg
        .filter(|goal| weight::valid_kg(*goal))
        .map(weight::rounded);
}

fn write_metadata(value: &Settings) -> Result<(), String> {
    let error =
        || crate::i18n::catalog::copy("Could not save preferences", "偏好保存失败").to_owned();
    db::with(|c| persistence::write(c, value))
        .ok_or_else(error)?
        .map_err(|_| error())
}

fn commit(next: Settings) -> Result<(), String> {
    if settings().with_untracked(|current| *current == next) {
        return Ok(());
    }
    write_metadata(&next)?;
    publish(next);
    Ok(())
}

/// Publish a preference change only once the complete snapshot is durable.
pub(crate) fn edit(change: impl FnOnce(&mut Settings)) -> Result<(), String> {
    let mut next = settings().get_untracked();
    change(&mut next);
    normalize(&mut next);
    commit(next)
}

#[derive(Clone, Default, PartialEq)]
struct SaveFailure(Option<String>);

/// Immediate controls and post-commit updates have no inline error field.
pub(crate) fn edit_or_notify(change: impl FnOnce(&mut Settings)) {
    if let Err(error) = edit(change) {
        notify_save_failure(error);
    }
}

fn notify_save_failure(error: String) {
    global::<SaveFailure>().set(SaveFailure(Some(error)));
}

pub(crate) fn take_save_failure() -> Option<String> {
    let failure = global::<SaveFailure>();
    let message = failure.get().0?;
    failure.set(SaveFailure(None));
    Some(message)
}

/// The settings (tracked).
pub fn current() -> Settings {
    settings().get()
}

pub(crate) fn insight_options() -> crate::features::assistant::studio::insights::Options {
    settings().with(|s| s.insight_options.clone().unwrap_or_default())
}
pub(crate) fn edit_insight_options(
    change: impl FnOnce(&mut crate::features::assistant::studio::insights::Options),
) -> Result<(), String> {
    edit(|s| change(s.insight_options.get_or_insert_default()))
}

/// The daily goal in kcal, when set (tracked).
pub fn goal() -> Option<f64> {
    settings().with(|s| s.goal_kcal)
}

/// The height in centimetres, when set (tracked).
pub fn height_cm() -> Option<u16> {
    settings().with(|s| s.height_cm)
}

/// The saved birth date (tracked).
pub fn birth_date() -> Option<Day> {
    settings().with(|s| s.birth_date)
}

/// Current completed years in the device's local calendar (tracked).
pub fn age_years() -> Option<u16> {
    age_on(birth_date()?, crate::infrastructure::clock::today())
}

pub fn age_on(birth_date: Day, today: Day) -> Option<u16> {
    let parts = |day: Day| (day.0.year(), day.0.month(), day.0.day());
    navi_health::profile::age_years_on(parts(birth_date), parts(today))
}

/// A malformed date must not discard unrelated settings or credentials.
fn read_birth_date<'de, D: serde::Deserializer<'de>>(reader: D) -> Result<Option<Day>, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(reader)?;
    Ok(value.and_then(|v| v.as_str()?.parse().ok()))
}

fn read_scale_algorithm<'de, D: serde::Deserializer<'de>>(
    reader: D,
) -> Result<Algorithm, D::Error> {
    let value = serde_json::Value::deserialize(reader)?;
    Ok(value
        .as_str()
        .and_then(Algorithm::from_id)
        .unwrap_or_default())
}

pub fn scale_algorithm() -> Algorithm {
    settings().with(|s| s.scale_algorithm)
}

/// The sex the estimates need, when set (tracked).
pub fn sex() -> Option<Sex> {
    settings().with(|s| s.sex)
}

/// The goal weight in kilograms, when set (tracked).
pub fn goal_kg() -> Option<f64> {
    settings().with(|s| s.goal_kg)
}

/// The appearance the app asks for (tracked); the root hands each change to
/// the engine.
pub fn appearance() -> Appearance {
    settings().with(|s| s.appearance)
}

/// The active built-in color theme (tracked).
pub fn theme() -> Theme {
    settings().with(|s| s.theme)
}

pub fn visual_effects() -> VisualEffects {
    settings().with(|s| s.visual_effects)
}

/// Last confirmed choices are preferences, not ledger truth. Accounts are
/// checked against the current ledger before the editor uses them.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LedgerDefaults {
    pub own: Option<String>,
    pub other: Option<String>,
    pub expense: Option<String>,
    pub income: Option<String>,
}
