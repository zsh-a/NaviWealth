//! Portable preferences and the selected owner-model profile. Credentials live
//! in separate device-local secret slots (see `model_profiles`).

use crate::appearance::{self, Appearance, Look, Theme, VisualEffects};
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
pub(crate) use persistence::{STORE, read};
mod model_profiles;
pub use model_profiles::{
    ModelProfile, active_model_id, model_profile, model_profiles, model_switch_blocked,
    ready_account, remove_model, save_model_profile, select_model,
};

/// The lowest and highest daily goal accepted, in kcal.
pub const GOAL_RANGE: std::ops::RangeInclusive<f64> = 500.0..=10_000.0;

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
    /// Meal/food references already reviewed by the owner, never suggestion text.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub portion_responses: BTreeMap<String, Day>,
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

fn publish(value: Settings) {
    let look = Look {
        mode: value.appearance,
        theme: value.theme,
        effects: value.visual_effects,
    };
    batch(|| {
        appearance::show(look);
        settings().set(value);
    });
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

pub(crate) fn publish_edits(change: impl FnOnce(&mut Settings)) {
    let mut next = settings().get_untracked();
    change(&mut next);
    publish(next);
}

/// Edit only the durable metadata, leaving model secrets in their device slots.
/// The transaction owner reloads the mirror once after commit.
pub(crate) fn edit_in(
    tx: &rusqlite::Transaction<'_>,
    change: impl FnOnce(&mut Settings) -> Result<(), String>,
) -> Result<(), String> {
    let mut next = read(tx)?.unwrap_or_default();
    normalize(&mut next);
    change(&mut next)?;
    persistence::write(tx, &next)
}

fn write_metadata(value: &Settings) -> Result<(), String> {
    let error =
        || crate::i18n::catalog::copy("Could not save preferences", "偏好保存失败").to_owned();
    db::with(|c| persistence::write(c, value))
        .ok_or_else(error)?
        .map_err(|_| error())
}

pub(crate) fn targets(value: &Settings) -> (Option<i64>, Option<i64>) {
    (
        value.goal_kcal.map(|v| v.round() as i64),
        value.goal_kg.map(|v| (v * 10.).round() as i64),
    )
}

pub(crate) fn sync_targets(
    tx: &rusqlite::Transaction<'_>,
    before: (Option<i64>, Option<i64>),
    after: (Option<i64>, Option<i64>),
) -> Result<(), String> {
    use crate::features::goals::{Native, sync_native};
    sync_native(tx, Native::Energy, before.0, after.0)?;
    sync_native(tx, Native::Weight, before.1, after.1)
}

fn commit(next: Settings) -> Result<(), String> {
    if settings().with_untracked(|current| *current == next) {
        return Ok(());
    }
    let before = settings().with_untracked(targets);
    let after = targets(&next);
    if before == after {
        write_metadata(&next)?;
    } else {
        let error =
            || crate::i18n::catalog::copy("Could not save preferences", "偏好保存失败").to_owned();
        db::with(|c| -> Result<(), String> {
            let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
            sync_targets(&tx, before, after)?;
            persistence::write(&tx, &next)?;
            tx.commit().map_err(|e| e.to_string())
        })
        .ok_or_else(error)?
        .map_err(|_| error())?;
    }
    publish(next);
    Ok(())
}

/// Publish a preference change only once the complete snapshot is durable.
/// Whether a new photo keeps more detail, for code outside the interface.
pub(crate) fn photo_detail() -> bool {
    untracked(|| with(|s| s.photo_detail))
}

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

/// Last confirmed choices are preferences, not ledger truth. Accounts are
/// checked against the current ledger before the editor uses them.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LedgerDefaults {
    pub own: Option<String>,
    pub other: Option<String>,
    pub expense: Option<String>,
    pub income: Option<String>,
}
