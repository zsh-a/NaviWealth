//! The app's design tokens, the only place raw colors and sizes live.
//!
//! Mineral Ink: uninterrupted reading planes, open groups and quiet
//! overlays. Iris marks interaction and selection; status and signed changes
//! have semantic colors. Adaptive tokens are shared with extension TSX.

use nsh_core::{
    color::rgba,
    element::{AdaptiveColor, BoxShadow, Easing, Spring, Timing},
    geometry::px,
};

use crate::appearance::{Theme, VisualEffects, android_api, look};

/// Complete semantic color palette for a built-in theme (light & dark).
#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub canvas: AdaptiveColor,
    /// Broad pools of light under the page, never painted onto the text.
    pub dawn: AdaptiveColor,
    pub dusk: AdaptiveColor,
    pub surface: AdaptiveColor,
    pub surface_2: AdaptiveColor,
    pub sunken: AdaptiveColor,
    pub line: AdaptiveColor,
    pub line_strong: AdaptiveColor,
    pub ink: AdaptiveColor,
    pub body: AdaptiveColor,
    pub muted: AdaptiveColor,
    pub faint: AdaptiveColor,
    pub accent: AdaptiveColor,
    pub accent_ink: AdaptiveColor,
    pub accent_soft: AdaptiveColor,
    pub action: AdaptiveColor,
    pub action_pressed: AdaptiveColor,
    pub on_action: AdaptiveColor,
    pub on_glass_muted: AdaptiveColor,
    pub danger: AdaptiveColor,
    pub danger_soft: AdaptiveColor,
    pub caution: AdaptiveColor,
    pub caution_soft: AdaptiveColor,
    pub positive: AdaptiveColor,
    pub positive_soft: AdaptiveColor,
    pub protein: AdaptiveColor,
    pub carbs: AdaptiveColor,
    pub fat: AdaptiveColor,
    pub allocation: [AdaptiveColor; 6],
    pub track: AdaptiveColor,
    pub scrim: AdaptiveColor,
    pub photo_well: AdaptiveColor,
    pub on_media: AdaptiveColor,
    pub media_scrim: AdaptiveColor,
}

const fn rgb(light: u32, dark: u32) -> AdaptiveColor {
    AdaptiveColor::rgb(light, dark)
}

impl ThemePalette {
    /// Shared tint over the page wash. Palette exports also run outside the
    /// render loop, so only the view may query backdrop support.
    pub fn panel(&self, effects: VisualEffects) -> AdaptiveColor {
        if effects == VisualEffects::Simple {
            return self.surface;
        }
        material::adaptive(self.surface, 0.53, 0.68)
    }

    /// Unlike action fills, accent fills become light in dark mode.
    #[cfg(test)]
    pub fn on_accent(&self) -> AdaptiveColor {
        AdaptiveColor {
            light: self.on_action.light,
            dark: self.canvas.dark,
        }
    }

    /// A light lens lifts off the track; at night the accent lights it from within.
    pub fn lens(&self) -> AdaptiveColor {
        AdaptiveColor {
            light: self.surface.light,
            dark: self.accent.opacity(0.18).dark,
        }
    }
}

const IRIS_PALETTE: ThemePalette = ThemePalette {
    dawn: rgb(0xD3E3FF, 0x1C3154),
    dusk: rgb(0xE9DFFB, 0x241F38),
    canvas: iris::CANVAS,
    surface: iris::SURFACE,
    surface_2: iris::SURFACE_2,
    sunken: iris::SUNKEN,
    line: iris::LINE,
    line_strong: iris::LINE_STRONG,
    ink: iris::INK,
    body: iris::BODY,
    muted: iris::MUTED,
    faint: iris::FAINT,
    accent: iris::ACCENT,
    accent_ink: iris::ACCENT_INK,
    accent_soft: iris::ACCENT_SOFT,
    action: iris::ACTION,
    action_pressed: iris::ACTION_PRESSED,
    on_action: iris::ON_ACTION,
    on_glass_muted: iris::ON_GLASS_MUTED,
    danger: iris::DANGER,
    danger_soft: iris::DANGER_SOFT,
    caution: iris::CAUTION,
    caution_soft: iris::CAUTION_SOFT,
    positive: iris::POSITIVE,
    positive_soft: iris::POSITIVE_SOFT,
    protein: iris::PROTEIN,
    carbs: iris::CARBS,
    fat: iris::FAT,
    allocation: iris::ALLOCATION,
    track: iris::TRACK,
    scrim: iris::SCRIM,
    photo_well: iris::PHOTO_WELL,
    on_media: iris::ON_MEDIA,
    media_scrim: iris::MEDIA_SCRIM,
};

const JADE_PALETTE: ThemePalette = ThemePalette {
    dawn: rgb(0xC6EDDD, 0x153A31),
    dusk: rgb(0xD4E8F5, 0x162B38),
    canvas: rgb(0xF1F6F4, 0x090F0E),
    surface: rgb(0xFFFFFF, 0x1B2523),
    surface_2: rgb(0xF4FAF7, 0x25312E),
    sunken: rgb(0xEEF6F2, 0x101816),
    line: rgb(0xE5EEE9, 0x30413D),
    line_strong: rgb(0xD4E4DD, 0x3E524C),
    ink: rgb(0x0E1614, 0xEEF5F2),
    body: rgb(0x2A3834, 0xCEE0DA),
    muted: rgb(0x50615C, 0xAEC2BC),
    faint: rgb(0x7F928C, 0x6D827B),
    accent: rgb(0x167460, 0x62D0B4),
    accent_ink: rgb(0x115D4C, 0x9DE8D4),
    accent_soft: rgb(0xE1F1EB, 0x204338),
    action: rgb(0x156E5B, 0x167460),
    action_pressed: rgb(0x105D4C, 0x116250),
    on_action: rgb(0xFFFFFF, 0xFFFFFF),
    on_glass_muted: rgb(0x3E4D49, 0xCCDCD6),
    danger: iris::DANGER,
    danger_soft: iris::DANGER_SOFT,
    caution: iris::CAUTION,
    caution_soft: iris::CAUTION_SOFT,
    positive: rgb(0x16694A, 0x9AD8BB),
    positive_soft: rgb(0xE1EFE8, 0x13261E),
    protein: rgb(0x167460, 0x62D0B4),
    carbs: rgb(0x63B3A0, 0x4FA08C),
    fat: rgb(0xB4DDD3, 0x3F7B6C),
    allocation: [
        rgb(0x115D4C, 0x9DE8D4),
        rgb(0x3D8B79, 0x6FB1A0),
        rgb(0x74B2A3, 0x4E7C71),
        rgb(0xA6CFC5, 0x35534C),
        rgb(0x8B9A96, 0x434F4C),
        rgb(0xBAC6C2, 0x313A38),
    ],
    track: rgb(0xD3DFDA, 0x30413D),
    scrim: iris::SCRIM,
    photo_well: rgb(0xE0EAE6, 0x131B19),
    on_media: iris::ON_MEDIA,
    media_scrim: iris::MEDIA_SCRIM,
};

const PARCHMENT_PALETTE: ThemePalette = ThemePalette {
    dawn: rgb(0xF1DBAF, 0x3B2B19),
    dusk: rgb(0xFAE0D0, 0x32201D),
    canvas: rgb(0xF8F5EF, 0x100E0D),
    surface: rgb(0xFFFDFA, 0x25211E),
    surface_2: rgb(0xFAF6EE, 0x302A25),
    sunken: rgb(0xF7F1E8, 0x181512),
    line: rgb(0xF0E9DF, 0x413931),
    line_strong: rgb(0xE6DCCF, 0x4E463D),
    ink: rgb(0x1A1713, 0xF5F1EB),
    body: rgb(0x363029, 0xDAD2C8),
    muted: rgb(0x61584D, 0xBEB4A7),
    faint: rgb(0x8F8578, 0x80766A),
    accent: rgb(0x9A5B14, 0xE2AA5A),
    accent_ink: rgb(0x7A460A, 0xF2CA8A),
    accent_soft: rgb(0xF7EEDC, 0x493622),
    action: rgb(0x8C510F, 0x945611),
    action_pressed: rgb(0x77430B, 0x7E480D),
    on_action: rgb(0xFFFFFF, 0xFFFFFF),
    on_glass_muted: rgb(0x50473E, 0xDFD6CB),
    danger: rgb(0x9E352C, 0xF0ADA3),
    danger_soft: rgb(0xF7E5E2, 0x2E1815),
    caution: rgb(0x7A4F09, 0xE9C98F),
    caution_soft: rgb(0xF6ECD9, 0x2D2414),
    positive: rgb(0x166647, 0x9AD8BB),
    positive_soft: rgb(0xE1EFE6, 0x16271F),
    protein: rgb(0x9A5B14, 0xE2AA5A),
    carbs: rgb(0xC69354, 0xB98645),
    fat: rgb(0xE3C9A5, 0x87683E),
    allocation: [
        rgb(0x7A460A, 0xF2CA8A),
        rgb(0xA67437, 0xB89362),
        rgb(0xC59E6E, 0x866A48),
        rgb(0xDFC6A6, 0x5A4935),
        rgb(0x9B9388, 0x524C45),
        rgb(0xC7C0B6, 0x3D3833),
    ],
    track: rgb(0xDCD4C6, 0x413931),
    scrim: iris::SCRIM,
    photo_well: rgb(0xEAE3D6, 0x1A1714),
    on_media: iris::ON_MEDIA,
    media_scrim: iris::MEDIA_SCRIM,
};

const TERRACOTTA_PALETTE: ThemePalette = ThemePalette {
    dawn: rgb(0xF9D5CB, 0x43251F),
    dusk: rgb(0xF7E4CC, 0x352819),
    canvas: rgb(0xF8F3F1, 0x110D0E),
    surface: rgb(0xFFFFFF, 0x271F20),
    surface_2: rgb(0xFCF6F4, 0x342728),
    sunken: rgb(0xF9F0EC, 0x181212),
    line: rgb(0xF0E7E4, 0x443334),
    line_strong: rgb(0xE7DAD6, 0x504040),
    ink: rgb(0x191211, 0xF6F0EF),
    body: rgb(0x382B29, 0xDFD3D1),
    muted: rgb(0x655552, 0xC0B0AE),
    faint: rgb(0x92817E, 0x82706E),
    accent: rgb(0xB3493D, 0xEC9187),
    accent_ink: rgb(0x94362C, 0xF7BCB5),
    accent_soft: rgb(0xF8EAE7, 0x4A2E30),
    action: rgb(0xA63F34, 0xAD4439),
    action_pressed: rgb(0x90342A, 0x97382E),
    on_action: rgb(0xFFFFFF, 0xFFFFFF),
    on_glass_muted: rgb(0x554644, 0xE1D4D2),
    danger: rgb(0x9E352C, 0xF0ADA3),
    danger_soft: rgb(0xF7E5E2, 0x2E1815),
    caution: rgb(0x7A520B, 0xE9C98F),
    caution_soft: rgb(0xF6EDDB, 0x2A2314),
    positive: rgb(0x16694A, 0x9AD8BB),
    positive_soft: rgb(0xE1EFE8, 0x13261E),
    protein: rgb(0xB3493D, 0xEC9187),
    carbs: rgb(0xD5857B, 0xCE7068),
    fat: rgb(0xECC0BA, 0xA25A54),
    allocation: [
        rgb(0x94362C, 0xF7BCB5),
        rgb(0xBC6A60, 0xBF8680),
        rgb(0xD69992, 0x8B605C),
        rgb(0xE8C3BE, 0x5C413F),
        rgb(0x9D9290, 0x534B4A),
        rgb(0xC9BFBD, 0x3D3736),
    ],
    track: rgb(0xDFD3CE, 0x443334),
    scrim: iris::SCRIM,
    photo_well: rgb(0xEBE2DF, 0x1B1414),
    on_media: iris::ON_MEDIA,
    media_scrim: iris::MEDIA_SCRIM,
};

const GRAPHITE_PALETTE: ThemePalette = ThemePalette {
    dawn: rgb(0xDAE1EC, 0x222A36),
    dusk: rgb(0xE3E1F0, 0x222331),
    canvas: rgb(0xF4F5F7, 0x090B0F),
    surface: rgb(0xFFFFFF, 0x1D2028),
    surface_2: rgb(0xF7F8FA, 0x292E38),
    sunken: rgb(0xF2F3F6, 0x13161C),
    line: rgb(0xE9EBEF, 0x363C49),
    line_strong: rgb(0xDBDFE5, 0x454B58),
    ink: rgb(0x101216, 0xF3F4F7),
    body: rgb(0x2D3139, 0xD5D8E0),
    muted: rgb(0x575D69, 0xB4BBC9),
    faint: rgb(0x878D99, 0x747A86),
    accent: rgb(0x2D3340, 0xC6CDD9),
    accent_ink: rgb(0x1E222B, 0xE2E7F0),
    accent_soft: rgb(0xEBEEF4, 0x373F4C),
    action: rgb(0x252A34, 0x4B5364),
    action_pressed: rgb(0x1B1F27, 0x3E4554),
    on_action: rgb(0xFFFFFF, 0xFFFFFF),
    on_glass_muted: rgb(0x454A55, 0xD2D6DF),
    danger: iris::DANGER,
    danger_soft: iris::DANGER_SOFT,
    caution: iris::CAUTION,
    caution_soft: iris::CAUTION_SOFT,
    positive: iris::POSITIVE,
    positive_soft: iris::POSITIVE_SOFT,
    protein: rgb(0x2D3340, 0xC6CDD9),
    carbs: rgb(0x767E8E, 0x8B93A5),
    fat: rgb(0xB8BFC9, 0x696F7D),
    allocation: [
        rgb(0x1E222B, 0xE2E7F0),
        rgb(0x4E5563, 0xACB3C2),
        rgb(0x7A8190, 0x7D8494),
        rgb(0xA4AAB6, 0x575E6B),
        rgb(0xBEC3CC, 0x414651),
        rgb(0xD5D9E0, 0x30343D),
    ],
    track: rgb(0xD9DDE4, 0x363C49),
    scrim: iris::SCRIM,
    photo_well: rgb(0xE6E8EC, 0x16181E),
    on_media: iris::ON_MEDIA,
    media_scrim: iris::MEDIA_SCRIM,
};

pub const fn palette_for(theme: Theme) -> &'static ThemePalette {
    match theme {
        Theme::Iris => &IRIS_PALETTE,
        Theme::Jade => &JADE_PALETTE,
        Theme::Parchment => &PARCHMENT_PALETTE,
        Theme::Terracotta => &TERRACOTTA_PALETTE,
        Theme::Graphite => &GRAPHITE_PALETTE,
    }
}

/// Active theme palette (tracked).
pub fn active() -> &'static ThemePalette {
    palette_for(look().theme)
}

/// Market changes are not errors or successes, regardless of theme.
/// Use the same mainland convention on a jade or terracotta interface.
pub mod market {
    use super::{AdaptiveColor, rgb};

    pub const GAIN: AdaptiveColor = rgb(0xB12D47, 0xFF97AA);
    pub const LOSS: AdaptiveColor = rgb(0x096646, 0x75D8AD);
}

/// Timeline marks distinguish the kind of a saved fact, never its sign.
pub mod journal {
    use super::{AdaptiveColor, rgb};

    pub const MONEY: AdaptiveColor = rgb(0x304DB2, 0xAFC0FF);
    pub const MEAL: AdaptiveColor = rgb(0xAF632C, 0xF1B47F);
    pub const BODY: AdaptiveColor = rgb(0x265E61, 0x88D3CE);
    pub const EVENT: AdaptiveColor = rgb(0x81659F, 0xC6ABEC);
}

/// The Iris palette's color roles: the default theme's constants. Screens
/// read [`color`] instead, which follows the chosen theme.
pub mod iris {
    use super::AdaptiveColor;

    const fn c(light: u32, dark: u32) -> AdaptiveColor {
        AdaptiveColor::rgb(light, dark)
    }

    /// The page: porcelain / midnight.
    pub const CANVAS: AdaptiveColor = c(0xF3F5F9, 0x0A0E16);
    /// Objects on the page: sheets, menus and floating navigation.
    pub const SURFACE: AdaptiveColor = c(0xFFFFFF, 0x1C2431);
    /// Quiet interaction feedback and disabled actions.
    pub const SURFACE_2: AdaptiveColor = c(0xF6F8FB, 0x263142);
    /// A pressed state, not a persistent field background.
    pub const SUNKEN: AdaptiveColor = c(0xF0F3F7, 0x111722);
    /// Hairlines.
    pub const LINE: AdaptiveColor = c(0xE6E9ED, 0x313C4E);
    /// Stronger edges: unchecked boxes, the grabber.
    pub const LINE_STRONG: AdaptiveColor = c(0xC9D2DE, 0x435365);

    /// Titles and figures.
    pub const INK: AdaptiveColor = c(0x182331, 0xEDF1F6);
    /// Copy.
    pub const BODY: AdaptiveColor = c(0x354558, 0xD2D7DE);
    /// Secondary text.
    pub const MUTED: AdaptiveColor = c(0x59687B, 0xB4C0D2);
    /// Tertiary marks and inactive controls; readable secondary text uses MUTED.
    pub const FAINT: AdaptiveColor = c(0x8B8F9B, 0x747B89);

    /// The accent: iris, for what can be pressed and for "now" (as a glyph).
    pub const ACCENT: AdaptiveColor = c(0x304DB2, 0xA6B6FF);
    /// The accent as text or a glyph on light fills (the soft platter
    /// included), a step deeper so small labels keep their contrast.
    pub const ACCENT_INK: AdaptiveColor = c(0x273F96, 0xB8C6FF);
    /// A soft accent fill: the chosen tab's platter, an accent chip.
    pub const ACCENT_SOFT: AdaptiveColor = c(0xE9EFF9, 0x2A3964);

    /// The primary action's fill: iris, a deeper step than the dark-appearance
    /// glyph accent so white text keeps 4.5:1 on it.
    pub const ACTION: AdaptiveColor = c(0x304DB2, 0x4059B4);
    /// Its pressed fill.
    pub const ACTION_PRESSED: AdaptiveColor = c(0x233B90, 0x34499A);
    /// Text and icons on the action fill.
    pub const ON_ACTION: AdaptiveColor = c(0xFFFFFF, 0xFFFFFF);

    /// Navigation ink stays legible on the locally sampled glass even when
    /// the scrolling content is a bright photo or dark chart.
    pub const ON_GLASS_MUTED: AdaptiveColor = c(0x3F4A5C, 0xD2DAE8);
    /// Destructive actions and errors.
    pub const DANGER: AdaptiveColor = c(0xA2382F, 0xF0ADA3);
    pub const DANGER_SOFT: AdaptiveColor = c(0xF7E6E4, 0x2A1715);
    /// Estimates to check and over-goal states.
    pub const CAUTION: AdaptiveColor = c(0x7A520B, 0xE9C98F);
    pub const CAUTION_SOFT: AdaptiveColor = c(0xF6EDDB, 0x2A2314);
    /// Done, connected.
    pub const POSITIVE: AdaptiveColor = c(0x16694A, 0x9AD8BB);
    pub const POSITIVE_SOFT: AdaptiveColor = c(0xE1EFE8, 0x13261E);

    /// Energy from protein: the full accent. The macronutrients are three
    /// steps of one accent ramp, so the ring reads as one quiet figure.
    pub const PROTEIN: AdaptiveColor = ACCENT;
    /// Energy from carbohydrates: a step below the accent.
    pub const CARBS: AdaptiveColor = c(0x8C93E3, 0x7C85DA);
    /// Energy from fat: the quietest step, still 3:1 on a dark sheet.
    pub const FAT: AdaptiveColor = c(0xC6CAF2, 0x616AB3);
    /// Distinct category hues, independent of the gain and loss colors.
    pub const ALLOCATION: [AdaptiveColor; 6] = [
        c(0x495DB0, 0x98ACFF),
        c(0x318286, 0x65BFC0),
        c(0x9175AD, 0xC1A4DB),
        c(0x657B94, 0x91A6BE),
        c(0xB78A50, 0xDDB379),
        c(0x9CA5AF, 0x737F91),
    ];
    /// Empty tracks for rings, ribbons and bar charts; distinct from CANVAS in dark.
    pub const TRACK: AdaptiveColor = c(0xDFE1E8, 0x292D37);

    /// Behind modal surfaces. The alpha is part of the material on both hosts.
    pub const SCRIM: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0x0A0A0B4D).to_hsla(),
        dark: super::rgba(0x0000008C).to_hsla(),
    };
    /// Behind photos while they load.
    pub const PHOTO_WELL: AdaptiveColor = c(0xE6E6EC, 0x15161C);
    /// Text and marks over a photo, on [`MEDIA_SCRIM`].
    pub const ON_MEDIA: AdaptiveColor = c(0xFFFFFF, 0xFFFFFF);
    /// The shade that keeps text over a photo readable.
    pub const MEDIA_SCRIM: AdaptiveColor = c(0x050506, 0x050506);
}

/// Color roles of the chosen theme. Each read is an untracked snapshot: the
/// root rebuilds the shell when the theme changes, so values captured while
/// building a screen stay current without subscribing every closure to all
/// settings.
pub mod color {
    use super::{AdaptiveColor, ThemePalette, palette_for};

    fn p() -> &'static ThemePalette {
        palette_for(crate::appearance::snapshot().theme)
    }

    pub fn canvas() -> AdaptiveColor {
        p().canvas
    }
    pub fn surface() -> AdaptiveColor {
        p().surface
    }
    pub fn surface_2() -> AdaptiveColor {
        p().surface_2
    }
    pub fn sunken() -> AdaptiveColor {
        p().sunken
    }
    pub fn line() -> AdaptiveColor {
        p().line
    }
    pub fn line_strong() -> AdaptiveColor {
        p().line_strong
    }
    pub fn ink() -> AdaptiveColor {
        p().ink
    }
    pub fn body() -> AdaptiveColor {
        p().body
    }
    pub fn muted() -> AdaptiveColor {
        p().muted
    }
    pub fn faint() -> AdaptiveColor {
        p().faint
    }
    pub fn accent() -> AdaptiveColor {
        p().accent
    }
    pub fn accent_ink() -> AdaptiveColor {
        p().accent_ink
    }
    pub fn accent_soft() -> AdaptiveColor {
        p().accent_soft
    }
    /// A control over a dark panel needs more contrast than the page wash.
    pub fn tonal() -> AdaptiveColor {
        let palette = p();
        AdaptiveColor {
            light: palette.accent_soft.light,
            dark: palette.lens().dark,
        }
    }
    pub fn action() -> AdaptiveColor {
        p().action
    }
    pub fn on_action() -> AdaptiveColor {
        p().on_action
    }
    pub fn danger() -> AdaptiveColor {
        p().danger
    }
    pub fn danger_soft() -> AdaptiveColor {
        p().danger_soft
    }
    pub fn caution() -> AdaptiveColor {
        p().caution
    }
    pub fn caution_soft() -> AdaptiveColor {
        p().caution_soft
    }
    pub fn positive() -> AdaptiveColor {
        p().positive
    }
    pub fn positive_soft() -> AdaptiveColor {
        p().positive_soft
    }
    pub fn track() -> AdaptiveColor {
        p().track
    }
    pub fn scrim() -> AdaptiveColor {
        p().scrim
    }
    pub fn photo_well() -> AdaptiveColor {
        p().photo_well
    }
    pub fn on_media() -> AdaptiveColor {
        p().on_media
    }
    pub fn media_scrim() -> AdaptiveColor {
        p().media_scrim
    }
}

/// Corner radii, from the largest surfaces down, concentric where they
/// nest (an inner radius is the outer one less the padding). Controls are
/// pills.
pub mod radius {
    /// Sheets' top corners and the content rising over a photo.
    pub const SHEET: f32 = 32.0;
    /// A focal reading or an independent proposal.
    pub const CARD: f32 = 22.0;
    /// Related controls in a list or a form.
    pub const GROUP: f32 = 16.0;
    /// Wells inside cards: tiles, detail groups.
    pub const WELL: f32 = 12.0;
    /// Fields.
    pub const FIELD: f32 = 12.0;
    /// Photo thumbnails.
    pub const THUMB: f32 = 12.0;
    /// Small marks.
    pub const BADGE: f32 = 6.0;
}

/// Spacing that is not on the 4 pt scale's methods.
pub mod space {
    /// The page's leading and trailing inset on phones.
    pub const GUTTER: f32 = 20.0;
    /// A card's inset.
    pub const CARD: f32 = 16.0;
    /// Gap between independently titled groups on a pushed page.
    pub const SECTION: f32 = 28.0;
}

/// Control heights (touch: at least 48 pt).
pub mod size {
    /// A screen's main action.
    pub const LARGE: f32 = 56.0;
    /// Ordinary buttons and fields.
    pub const MEDIUM: f32 = 50.0;
    /// Compact buttons inside rows and cards (48 pt hit area kept).
    pub const SMALL: f32 = 38.0;
    /// The touch target every pressable keeps.
    pub const TOUCH: f32 = 48.0;
}

/// Optical material values; form fields remain matte.
pub mod material {
    use super::{AdaptiveColor, VisualEffects, android_api, look, rgb};
    pub const HIGHLIGHT: AdaptiveColor = rgb(0xffffff, 0xffffff);
    const EDGE: AdaptiveColor = rgb(0x18263a, 0xffffff);

    pub fn adaptive(color: AdaptiveColor, day: f32, night: f32) -> AdaptiveColor {
        AdaptiveColor {
            light: color.opacity(day).light,
            dark: color.opacity(night).dark,
        }
    }

    pub fn toolbar_tint(p: &super::ThemePalette) -> AdaptiveColor {
        adaptive(p.surface, 0.34, 0.48)
    }

    /// Counter the regular shader's white base without covering its rim.
    pub fn glass_ink(p: &super::ThemePalette) -> AdaptiveColor {
        adaptive(p.surface, 0.0, 0.69)
    }

    pub fn edge() -> AdaptiveColor {
        adaptive(EDGE, 0.05, 0.09)
    }

    pub fn rim() -> AdaptiveColor {
        adaptive(HIGHLIGHT, 0.92, 0.19)
    }

    pub fn sheen() -> AdaptiveColor {
        adaptive(HIGHLIGHT, 0.32, 0.046)
    }

    pub fn enhanced() -> bool {
        look().effects != VisualEffects::Simple
    }

    pub fn rich() -> bool {
        look().effects == VisualEffects::Liquid
    }

    pub fn supports_blur(effects: VisualEffects, api: Option<u16>) -> bool {
        effects != VisualEffects::Simple && api.is_none_or(|level| level >= 31)
    }

    pub fn refracts(effects: VisualEffects, api: Option<u16>) -> bool {
        effects == VisualEffects::Liquid && api.is_some_and(|level| level >= 33)
    }

    pub fn live() -> bool {
        supports_blur(look().effects, android_api())
    }

    pub fn liquid() -> bool {
        refracts(look().effects, android_api())
    }

    pub const DATE_BLUR: f32 = 12.0;
    pub const PANEL_BLUR: f32 = 18.0;
    pub const SHEET_BLUR: f32 = 32.0;
    /// Local blur for the floating composer and dock.
    pub const GLASS_BLUR: f32 = 24.0;
    /// Readable even over an entirely white photo, with or without blur.
    pub const MEDIA_OPACITY: f32 = 0.64;
    pub const MEDIA_PRESSED_OPACITY: f32 = 0.74;
    pub const DOCK_OPACITY: f32 = 0.74;
    pub const DOCK_SELECTION_OPACITY: f32 = 0.75;
    // Let the fixed light continue through the title at rest.
    pub const HEADER_OPACITY: f32 = 0.05;
    /// A header with content moving under it. Close to opaque, so it meets
    /// the status inset, which has no content to sample, without a seam.
    pub const PINNED_OPACITY: f32 = 0.94;
    /// The timeline's reading plane, below its fading top.
    pub const JOURNAL_OPACITY: f32 = 0.92;
    pub const DATE_OPACITY: f32 = 0.94;
    pub const SHEET_OPACITY: f32 = 0.95;
}

/// Text roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    /// The one headline number of a page: large and medium-weight.
    Display,
    /// A selected chart value, between paired figures and the net balance.
    Report,
    /// A section's or a record's lead figure: medium, a step under Display.
    Lead,
    /// A page's title.
    LargeTitle,
    /// Pushed pages sit between tab titles and sheet titles.
    PageTitle,
    /// Sheet titles and empty-state headings (sections use Headline).
    Title,
    /// Figures in cards and tiles.
    Figure,
    /// Row titles, buttons, section headers.
    Headline,
    /// Right-aligned amounts in journal rows.
    Amount,
    /// Copy.
    Body,
    /// Secondary copy.
    Callout,
    /// Metadata, labels.
    Subhead,
    /// Quiet semibold micro-labels (field titles, metric captions).
    Label,
    /// Units, badges.
    Caption,
}

impl Type {
    /// Size, line height, weight (100–900) and tracking, in points. Large
    /// numbers are light and small labels medium, so the figures lead
    /// without shouting.
    ///
    /// Only the numeric roles (Display, Report, Lead, Figure) tighten their tracking.
    /// Text roles carry CJK, which may break before any character, and the
    /// pinned Android text runtime measures negatively tracked runs narrower
    /// than its line breaker needs, so a short title would drop its last
    /// character onto a second line ("精品手冲咖 / 啡").
    pub const fn metrics(self) -> (f32, f32, u16, f32) {
        match self {
            Type::Display => (48.0, 56.0, 500, -1.3),
            Type::Report => (38.0, 46.0, 500, -1.0),
            Type::Lead => (34.0, 42.0, 500, -0.9),
            Type::LargeTitle => (30.0, 38.0, 600, 0.0),
            Type::PageTitle => (22.0, 29.0, 600, 0.0),
            Type::Title => (19.0, 25.0, 560, 0.0),
            Type::Figure => (24.0, 30.0, 500, -0.3),
            Type::Headline => (17.0, 23.0, 560, 0.0),
            Type::Amount => (16.0, 22.0, 520, 0.0),
            Type::Body => (15.0, 22.0, 400, 0.0),
            Type::Callout => (16.0, 22.0, 500, 0.0),
            Type::Subhead => (14.0, 20.0, 400, 0.0),
            Type::Label => (14.0, 20.0, 600, 0.0),
            Type::Caption => (13.0, 18.0, 400, 0.0),
        }
    }
}

/// Shadows belong only to what floats; everything else separates by tone
/// and hairlines.
pub mod shadow {
    use super::{BoxShadow, px, rgba};

    const fn layer(y: f32, blur: f32, spread: f32, color: u32) -> BoxShadow {
        BoxShadow {
            offset_x: px(0.0),
            offset_y: px(y),
            blur: px(blur),
            spread: px(spread),
            color: rgba(color).to_packed(),
            inset: false,
        }
    }

    pub const LENS: [BoxShadow; 1] = [layer(1.0, 3.0, -0.5, 0x15284B19)];
    pub const LENS_DARK: [BoxShadow; 1] = [layer(1.0, 3.0, -0.5, 0x00000038)];

    pub const DOCK: [BoxShadow; 1] = [layer(5.0, 18.0, -3.0, 0x15284B14)];
    pub const DOCK_DARK: [BoxShadow; 1] = [layer(5.0, 18.0, -3.0, 0x00000036)];

    /// A narrow contact shadow and a second, broad shadow for the lift.
    pub const FLOAT: [BoxShadow; 2] = [
        layer(1.0, 3.0, -0.5, 0x15284B0D),
        layer(7.0, 21.0, -4.0, 0x15284B18),
    ];
    pub const FLOAT_DARK: [BoxShadow; 2] = [
        layer(1.0, 3.0, -0.5, 0x00000029),
        layer(7.0, 21.0, -4.0, 0x00000042),
    ];
}

/// Typefaces. The engine resolves a family from the app's registered font
/// assets first (`assets/AdwaitaSans-Regular.ttf`, variable Inter, SIL OFL 1.1),
/// then falls back to the system sans for CJK and other scripts.
pub mod font {
    /// Body, labels and controls.
    pub const TEXT: &str = "Adwaita Sans, sans-serif";
    /// The figures: Display, Lead and Figure sizes. Variable Inter (`Adwaita Sans`)
    /// gives light weights and tabular numerals an authored Instrument voice,
    /// falling back to system sans for non-Latin units.
    pub const DISPLAY: &str = "Adwaita Sans, sans-serif";
}

/// Motion: durations in ms, curves and springs. Reduced motion turns every
/// one of them off.
pub mod motion {
    use super::{Easing, Spring, Timing};

    /// A hover wash, a color change.
    pub const INSTANT: f32 = 90.0;
    /// A press, a control's state.
    pub const FAST: f32 = 160.0;
    /// A change in reading depth within one surface.
    pub const REFLOW: f32 = 240.0;
    /// Floating navigation lens.
    pub const LENS: f32 = 340.0;
    /// Reveals: a result arriving.
    pub const SLOW: f32 = 300.0;

    /// Rows arriving one after another, this far apart (capped at 8).
    pub const STAGGER: f32 = 30.0;
    /// How far arriving content rises, in points.
    pub const RISE: f32 = 8.0;

    /// A soft settle: fast out, long gentle landing.
    pub const SETTLE: Easing = Easing::Bezier(0.22, 1.0, 0.36, 1.0);
    /// Content arriving.
    pub const ENTER: Timing = Timing::new(SLOW, SETTLE);
    /// Sinking under the finger and back: quick, just short of critical.
    pub const PRESS: Spring = Spring {
        stiffness: 600.0,
        damping: 38.0,
        mass: 1.0,
        velocity: None,
        frame_rate: None,
    };
    /// How far a pressed button shrinks.
    pub const PRESS_SCALE: f32 = 0.97;
    /// How far a pressed card shrinks.
    pub const PRESS_SCALE_CARD: f32 = 0.98;
    /// How far a pressed icon button shrinks.
    pub const PRESS_SCALE_ICON: f32 = 0.96;
}

#[cfg(test)]
mod tests {
    use super::{AdaptiveColor, iris};

    fn luminance(packed: u32) -> f64 {
        let channel = |shift: u32| {
            let value = ((packed >> shift) & 0xff) as f64 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(24) + 0.7152 * channel(16) + 0.0722 * channel(8)
    }

    fn packed(role: AdaptiveColor, dark: bool) -> u32 {
        u32::from(if dark { role.dark } else { role.light }.to_rgb())
    }

    fn composite(foreground: u32, background: u32) -> u32 {
        let alpha = foreground & 0xff;
        [24, 16, 8].into_iter().fold(0xff, |result, shift| {
            let f = (foreground >> shift) & 0xff;
            let b = (background >> shift) & 0xff;
            result | (((f * alpha + b * (255 - alpha) + 127) / 255) << shift)
        })
    }

    fn contrast(foreground: u32, background: u32) -> f64 {
        let (a, b) = (luminance(foreground), luminance(background));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn dock_labels_remain_readable_on_extreme_backdrops() {
        for theme in crate::appearance::Theme::ALL {
            let p = super::palette_for(theme);
            for dark in [false, true] {
                for behind in [0x000000ff, 0xffffffff] {
                    let tint = p.surface.opacity(super::material::DOCK_OPACITY);
                    let face = composite(packed(tint, dark), behind);
                    for ink in [p.on_glass_muted, p.ink] {
                        let ratio = contrast(packed(ink, dark), face);
                        assert!(
                            ratio >= 4.5,
                            "theme={theme:?} dark={dark} behind={behind:#x} ratio={ratio:.2}"
                        );
                    }
                    let lens = p
                        .accent_soft
                        .opacity(super::material::DOCK_SELECTION_OPACITY);
                    let selected = composite(packed(lens, dark), face);
                    assert!(
                        contrast(packed(p.accent_ink, dark), face) >= 3.0,
                        "agent icon: {theme:?}, dark={dark}"
                    );
                    let ratio = contrast(packed(p.accent_ink, dark), selected);
                    assert!(
                        ratio >= 4.5,
                        "theme={theme:?} lens dark={dark} ratio={ratio:.2}"
                    );
                }
            }
        }
    }

    #[test]
    fn macro_shares_stand_out_on_a_dark_sheet() {
        for theme in crate::appearance::Theme::ALL {
            let p = super::palette_for(theme);
            for (name, part) in [("protein", p.protein), ("carbs", p.carbs), ("fat", p.fat)] {
                let ratio = contrast(packed(part, true), packed(p.surface, true));
                assert!(ratio >= 3.0, "{theme:?} {name} ratio={ratio:.2}");
            }
        }
    }

    #[test]
    fn segmented_labels_are_legible_on_the_moving_lens() {
        for theme in crate::appearance::Theme::ALL {
            let p = super::palette_for(theme);
            for dark in [false, true] {
                let lens = composite(packed(p.lens(), dark), packed(p.sunken, dark));
                let ratio = contrast(packed(p.accent_ink, dark), lens);
                assert!(ratio >= 4.5, "{theme:?} dark={dark} ratio={ratio:.2}");
            }
        }
    }

    #[test]
    fn native_and_base_theme_share_color_roles() {
        let base: serde_json::Value =
            serde_json::from_str(include_str!("../../theme.json")).unwrap();
        let roles = [
            ("background", iris::CANVAS),
            ("foreground", iris::INK),
            ("card", iris::SURFACE),
            ("card-foreground", iris::INK),
            ("popover", iris::SURFACE),
            ("popover-foreground", iris::INK),
            // NSH also draws the primary token directly as dialog action text.
            ("primary", iris::ACCENT),
            ("primary-foreground", super::IRIS_PALETTE.on_accent()),
            ("secondary", iris::SURFACE_2),
            ("secondary-foreground", iris::INK),
            ("muted", iris::SUNKEN),
            ("muted-foreground", iris::MUTED),
            ("accent", iris::ACCENT_SOFT),
            ("accent-foreground", iris::ACCENT_INK),
            ("destructive", iris::DANGER),
            ("border", iris::LINE),
            ("input", iris::LINE_STRONG),
            ("ring", iris::ACCENT),
        ];
        for (appearance, dark) in [("light", false), ("dark", true)] {
            for (role, token) in roles {
                let value = if dark { token.dark } else { token.light };
                let expected = format!("#{:06X}", u32::from(value.to_rgb()) >> 8);
                assert_eq!(
                    base["cssVars"][appearance][role].as_str(),
                    Some(expected.as_str()),
                    "{appearance} {role}"
                );
            }
        }
    }

    #[test]
    fn glass_keeps_reading_contrast_across_the_page_wash() {
        for theme in crate::appearance::Theme::ALL {
            let p = super::palette_for(theme);
            for dark in [false, true] {
                for paper in [p.canvas, p.accent_soft, p.dawn, p.dusk] {
                    let face = composite(
                        packed(p.panel(super::VisualEffects::Frosted), dark),
                        packed(paper, dark),
                    );
                    for ink in [p.ink, p.body, p.muted, p.accent_ink] {
                        let ratio = contrast(packed(ink, dark), face);
                        assert!(ratio >= 4.5, "{theme:?} dark={dark} ratio={ratio:.2}");
                    }
                }
            }
        }
    }

    #[test]
    fn shared_reading_and_action_colors_have_text_contrast() {
        for theme in crate::appearance::Theme::ALL {
            let p = super::palette_for(theme);
            let pairs = [
                ("ink", p.ink),
                ("body", p.body),
                ("muted", p.muted),
                ("accent_ink", p.accent_ink),
                ("gain", super::market::GAIN),
                ("loss", super::market::LOSS),
                ("positive", p.positive),
                ("danger", p.danger),
                ("caution", p.caution),
            ]
            .into_iter()
            .flat_map(|(fg_name, foreground)| {
                [
                    ("canvas", p.canvas),
                    ("surface", p.surface),
                    ("surface_2", p.surface_2),
                    ("sunken", p.sunken),
                ]
                .into_iter()
                .map(move |(bg_name, background)| (fg_name, foreground, bg_name, background))
            })
            .chain([
                ("on_action", p.on_action, "action", p.action),
                ("on_accent", p.on_accent(), "accent", p.accent),
                ("on_accent", p.on_accent(), "accent_ink", p.accent_ink),
                ("ink", p.ink, "accent_soft", p.accent_soft),
                ("body", p.body, "accent_soft", p.accent_soft),
                ("muted", p.muted, "accent_soft", p.accent_soft),
                ("accent_ink", p.accent_ink, "accent_soft", p.accent_soft),
                ("positive", p.positive, "positive_soft", p.positive_soft),
                ("danger", p.danger, "danger_soft", p.danger_soft),
                ("caution", p.caution, "caution_soft", p.caution_soft),
            ]);
            for (fg_name, foreground, bg_name, background) in pairs {
                for dark in [false, true] {
                    let l = |role: AdaptiveColor| {
                        let value = if dark { role.dark } else { role.light };
                        luminance(u32::from(value.to_rgb()))
                    };
                    let (a, b) = (l(foreground), l(background));
                    let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(
                        ratio >= 4.5,
                        "theme={theme:?} {fg_name} on {bg_name} dark={dark} ratio={ratio:.2}"
                    );
                }
            }
        }
    }
}
