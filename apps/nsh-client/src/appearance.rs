//! How the app looks: the choices Settings saves and the interface draws.
//! It depends on neither, so both can.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::Cell;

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

/// The look on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    pub mode: Appearance,
    pub theme: Theme,
    pub effects: VisualEffects,
}

thread_local! {
    static SHOWN: Cell<Look> = Cell::default();
    static ANDROID_API: Cell<Option<u16>> = const { Cell::new(None) };
}

/// Settings publishes each saved change here.
pub fn show(look: Look) {
    // Synchronous extension palette calls run outside the reactive runtime.
    // Capture the platform alongside the look while os_version is available.
    ANDROID_API.set(cfg!(target_os = "android").then(|| os_version().0));
    SHOWN.set(look);
    global::<Look>().set(look);
}

/// The look on screen (tracked).
pub fn look() -> Look {
    global::<Look>().get()
}

/// The same look outside the reactive runtime, where the palette bridge runs.
pub fn snapshot() -> Look {
    SHOWN.get()
}

pub fn android_api() -> Option<u16> {
    ANDROID_API.get()
}
