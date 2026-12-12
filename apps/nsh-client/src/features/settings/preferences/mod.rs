//! Local preferences and the selected owner-model profile. Credentials live
//! in separate device-local secret slots (see `model_profiles`).

use nsh_core::{prelude::*, storage::Storage};
use serde::{Deserialize, Serialize};

use crate::features::models::profile::ModelAccount;
use navi_health::{
    bodycomp::{Algorithm, Sex},
    meal::Day,
    weight::records as weight,
};

const KEY: &str = "settings.v1";
mod model_profiles;
pub use model_profiles::{
    ModelProfile, active_model_id, model_profile, model_profiles, model_switch_blocked,
    ready_account, remove_model, save_model_profile, select_model,
};

/// The lowest and highest daily goal accepted, in kcal.
pub const GOAL_RANGE: std::ops::RangeInclusive<f64> = 500.0..=10_000.0;

/// Built-in curated color themes. Every theme ships a WCAG AA-verified
/// light and dark palette, matching ambient light field and chart ramps.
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
            Self::Iris => copy("Iris", "鸢尾蓝"),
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

/// The plausible height range, in centimetres (the scale profiles agree).
pub const HEIGHT_RANGE: std::ops::RangeInclusive<u16> = 80..=230;
/// The plausible age range, in years (the scale profiles agree).
pub use navi_health::profile::AGE_RANGE;

/// Everything the user set.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    models: Vec<ModelProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    active_model: Option<String>,
    // Read-only migration input for the original single-account format.
    #[serde(default, rename = "account", skip_serializing)]
    legacy_account: Option<ModelAccount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insight_options: Option<crate::features::assistant::studio::insights::Options>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_kcal: Option<f64>,
    #[serde(default)]
    pub ledger: LedgerDefaults,
    /// Saved-record context is scoped to the configured model target.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub capture_options: std::collections::BTreeMap<String, CaptureOptions>,
    /// The body profile: BMI now, scale estimates later. Never a secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_cm: Option<u16>,
    /// An actual user-supplied calendar date, never inferred from legacy age.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "read_birth_date"
    )]
    pub birth_date: Option<Day>,
    /// Legacy fallback only, until the owner supplies a birth date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_years: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sex: Option<Sex>,
    /// The goal weight, in kilograms (`None` clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_kg: Option<f64>,
    /// Optional monthly CNY spending budget, in integer minor units (`None` clears it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_budget_minor: Option<i64>,
    /// Light, dark, or the device's choice.
    #[serde(default)]
    pub appearance: Appearance,
    /// Active built-in color palette.
    #[serde(default)]
    pub theme: Theme,
    /// The default for new scale sessions, never a historical recalculation.
    #[serde(default, deserialize_with = "read_scale_algorithm")]
    pub scale_algorithm: Algorithm,
    /// Show what a conversation message sends before each request (V5).
    #[serde(default)]
    pub ask_before_send: bool,
    /// Conversations where the owner chose to stop being asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub send_check_off: Vec<String>,
}

fn settings() -> Signal<Settings> {
    global::<Settings>()
}

thread_local! {
    static ACTIVE_THEME: std::cell::Cell<Theme> = const { std::cell::Cell::new(Theme::Iris) };
}

/// Non-reactive snapshot of the active theme for synchronous JS bridge calls
/// running on the engine thread outside a reactive component scope.
pub fn theme_snapshot() -> Theme {
    ACTIVE_THEME.with(|cell| cell.get())
}

/// Reads the kept settings; the root calls it once.
pub fn load() {
    let raw = Storage::get_item(KEY);
    let parsed = raw
        .as_ref()
        .and_then(|raw| serde_json::from_str::<Settings>(raw).ok());
    let readable = raw.is_none() || parsed.is_some();
    let mut loaded = parsed.unwrap_or_default();
    loaded.goal_kcal = loaded.goal_kcal.filter(|goal| GOAL_RANGE.contains(goal));
    loaded.height_cm = loaded
        .height_cm
        .filter(|height| HEIGHT_RANGE.contains(height));
    loaded.age_years = loaded.age_years.filter(|age| AGE_RANGE.contains(age));
    loaded.goal_kg = loaded
        .goal_kg
        .filter(|goal| weight::valid_kg(*goal))
        .map(weight::rounded);
    loaded.monthly_budget_minor = loaded
        .monthly_budget_minor
        .filter(|budget| *budget > 0 && *budget <= 10_000_000_000);
    model_profiles::load(&mut loaded, readable);
    ACTIVE_THEME.with(|cell| cell.set(loaded.theme));
    settings().set(loaded);
}

fn persist(value: &Settings) {
    if serde_json::to_string(value)
        .ok()
        .is_none_or(|json| Storage::set_item(KEY, json).is_err())
    {
        log::error!("settings: device storage is full; the change was not kept");
    }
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
    let mut next = settings().get_untracked();
    change(next.insight_options.get_or_insert_default());
    let raw = serde_json::to_string(&next).map_err(|_| "settings_format")?;
    Storage::set_item(KEY, raw)
        .map_err(|_| crate::i18n::catalog::copy("Could not save preferences", "偏好保存失败"))?;
    settings().set(next);
    Ok(())
}

/// The daily goal in kcal, when set (tracked).
pub fn goal() -> Option<f64> {
    settings().with(|s| s.goal_kcal)
}

/// Optional monthly spending budget in CNY minor units (tracked).
pub fn monthly_budget() -> Option<i64> {
    settings().with(|s| s.monthly_budget_minor)
}

/// Keeps (or clears) the optional monthly spending budget in CNY minor units.
pub fn save_monthly_budget(budget: Option<i64>) {
    settings().update(|s| {
        s.monthly_budget_minor = budget.filter(|v| *v > 0 && *v <= 10_000_000_000);
        persist(s);
    });
}

/// Keeps the daily goal (`None` clears it; out of range is not kept).
pub fn save_goal(goal_kcal: Option<f64>) {
    settings().update(|s| {
        s.goal_kcal = goal_kcal.filter(|goal| GOAL_RANGE.contains(goal));
        persist(s);
    });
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
/// Legacy age is used only when there is no saved birth date. Scale sessions
/// take their own immutable snapshot of this value.
pub fn age_years() -> Option<u16> {
    settings().with(|s| match s.birth_date {
        Some(birth_date) => age_on(birth_date, crate::infrastructure::clock::today()),
        None => s.age_years,
    })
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

/// Publish only after the preference was actually kept. This writes no
/// measurement and leaves credentials in their separate storage key.
pub fn save_scale_algorithm(algorithm: Algorithm) -> Result<(), String> {
    let mut next = settings().get_untracked();
    next.scale_algorithm = algorithm;
    let body = serde_json::to_string(&next).map_err(|_| "Invalid settings")?;
    Storage::set_item(KEY, body).map_err(|_| "Could not keep the algorithm preference")?;
    settings().set(next);
    Ok(())
}

/// The sex the estimates need, when set (tracked).
pub fn sex() -> Option<Sex> {
    settings().with(|s| s.sex)
}

/// The goal weight in kilograms, when set (tracked).
pub fn goal_kg() -> Option<f64> {
    settings().with(|s| s.goal_kg)
}

/// Keeps the height (`None` clears it; outside the range is not kept).
pub fn save_height(height_cm: Option<u16>) {
    settings().update(|s| {
        s.height_cm = height_cm.filter(|height| HEIGHT_RANGE.contains(height));
        persist(s);
    });
}

/// Legacy compatibility for old fixtures and development previews. The
/// editor collects birth date; a saved birth date always takes precedence.
pub fn save_age(age_years: Option<u16>) {
    settings().update(|s| {
        s.age_years = age_years.filter(|age| AGE_RANGE.contains(age));
        persist(s);
    });
}

/// Keeps a genuine birth date, or clears it. Invalid ages leave the saved
/// profile unchanged; supplying a date retires the legacy static age.
pub fn save_birth_date(birth_date: Option<Day>) -> bool {
    if birth_date.is_some_and(|date| age_on(date, crate::infrastructure::clock::today()).is_none())
    {
        return false;
    }
    settings().update(|s| {
        s.birth_date = birth_date;
        if birth_date.is_some() {
            s.age_years = None;
        }
        persist(s);
    });
    true
}

/// Keeps the sex the estimates need (`None` clears it).
pub fn save_sex(sex: Option<Sex>) {
    settings().update(|s| {
        s.sex = sex;
        persist(s);
    });
}

/// Keeps the goal weight (`None` clears it; out of range is not kept).
pub fn save_goal_kg(goal_kg: Option<f64>) {
    settings().update(|s| {
        s.goal_kg = goal_kg
            .filter(|goal| weight::valid_kg(*goal))
            .map(weight::rounded);
        persist(s);
    });
}

/// The appearance the app asks for (tracked); the root hands each change to
/// the engine.
pub fn appearance() -> Appearance {
    settings().with(|s| s.appearance)
}

/// Keeps the appearance. Takes effect at once; there is no Save.
/// Whether each conversation message shows what it sends first (tracked).
pub fn ask_before_send() -> bool {
    settings().with(|s| s.ask_before_send)
}

pub fn save_ask_before_send(on: bool) {
    settings().update(|s| {
        s.ask_before_send = on;
        persist(s);
    });
}

/// Whether conversation `id` asks before sending (the setting, unless turned off there).
pub fn asks_before_send_in(id: &str) -> bool {
    settings().with(|s| s.ask_before_send && !s.send_check_off.iter().any(|x| x == id))
}

/// Stops asking for the rest of conversation `id`.
pub fn stop_asking_in(id: &str) {
    settings().update(|s| {
        if !s.send_check_off.iter().any(|x| x == id) {
            s.send_check_off.push(id.to_owned());
            // Bounded: only recent conversations need remembering.
            let excess = s.send_check_off.len().saturating_sub(200);
            s.send_check_off.drain(..excess);
        }
        persist(s);
    });
}

pub fn save_appearance(appearance: Appearance) {
    settings().update(|s| {
        s.appearance = appearance;
        persist(s);
    });
}

/// The active built-in color theme (tracked).
pub fn theme() -> Theme {
    settings().with(|s| s.theme)
}

/// Persists the chosen built-in color theme immediately.
pub fn save_theme(theme: Theme) {
    ACTIVE_THEME.with(|cell| cell.set(theme));
    settings().update(|s| {
        s.theme = theme;
        persist(s);
    });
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

pub fn save_ledger_defaults(defaults: LedgerDefaults) {
    settings().update(|s| {
        s.ledger = defaults;
        persist(s);
    });
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CaptureOptions {
    pub recent_context: bool,
}

pub fn capture_options(account: &ModelAccount) -> CaptureOptions {
    settings().with(|s| {
        s.capture_options
            .get(&account.fingerprint())
            .cloned()
            .unwrap_or_default()
    })
}

pub fn save_capture_options(
    account: &ModelAccount,
    update: impl FnOnce(&mut CaptureOptions),
) -> bool {
    let mut next = settings().get_untracked();
    if !next
        .models
        .iter()
        .any(|profile| profile.account.fingerprint() == account.fingerprint())
    {
        return false;
    }
    update(
        next.capture_options
            .entry(account.fingerprint())
            .or_default(),
    );
    // These options authorize external requests: persist before enabling them.
    if serde_json::to_string(&next)
        .ok()
        .is_some_and(|s| Storage::set_item(KEY, s).is_ok())
    {
        settings().set(next);
        true
    } else {
        false
    }
}
