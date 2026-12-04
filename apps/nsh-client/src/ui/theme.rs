//! The app's design tokens, the only place raw colors and sizes live.
//!
//! "精密仪表 · Instrument": one plane, one accent, numbers first. A quiet
//! near-white (or near-black) canvas, content grouped by space and hairlines
//! rather than lifted cards, and a single cobalt accent reserved for the one
//! action of a screen and for "now" (the chosen tab, today, the latest
//! point). Money stays in neutral ink, gains and losses included. Every
//! color is an `AdaptiveColor`, so light and dark switch natively.

use nsh_core::{
    color::rgba,
    element::{AdaptiveColor, BoxShadow, Easing, Spring, Timing},
    geometry::px,
};

/// Color roles.
pub mod color {
    use super::AdaptiveColor;

    const fn c(light: u32, dark: u32) -> AdaptiveColor {
        AdaptiveColor::rgb(light, dark)
    }

    /// The page: a warm fine-paper near-white / deep obsidian near-black.
    pub const CANVAS: AdaptiveColor = c(0xF8F7F4, 0x0B0B0D);
    /// Objects on the page: sheets, the rows of a group, a pending draft.
    pub const SURFACE: AdaptiveColor = c(0xFFFFFF, 0x16161A);
    /// A well inside a surface: detail rows, chips, quiet buttons.
    pub const SURFACE_2: AdaptiveColor = c(0xF1EFEA, 0x202026);
    /// Fields: recessed beneath SURFACE in both appearances.
    pub const SUNKEN: AdaptiveColor = c(0xEAE7E0, 0x121216);
    /// Hairlines.
    pub const LINE: AdaptiveColor = c(0xE4E1DA, 0x2B2B33);
    /// Stronger edges: unchecked boxes, the grabber.
    pub const LINE_STRONG: AdaptiveColor = c(0xCBC7BE, 0x454550);

    /// Titles and figures.
    pub const INK: AdaptiveColor = c(0x141413, 0xF3F2EE);
    /// Copy.
    pub const BODY: AdaptiveColor = c(0x2C2B29, 0xD8D6D0);
    /// Secondary text.
    pub const MUTED: AdaptiveColor = c(0x63615C, 0x989691);
    /// Tertiary marks and inactive controls; readable secondary text uses MUTED.
    pub const FAINT: AdaptiveColor = c(0x9C9992, 0x5E5D5A);

    /// The accent: cobalt, for the one action of a screen and for "now".
    pub const ACCENT: AdaptiveColor = c(0x2A56E4, 0x7E9EFF);
    /// The accent as text or a glyph on light fills (the soft platter
    /// included), a step deeper so small labels keep their contrast.
    pub const ACCENT_INK: AdaptiveColor = c(0x2044BD, 0xA1B7FF);
    /// A soft accent fill: the chosen tab's platter, an accent chip.
    pub const ACCENT_SOFT: AdaptiveColor = c(0xE4E9FA, 0x1C2342);

    /// The primary action's fill: the accent.
    pub const ACTION: AdaptiveColor = ACCENT;
    /// Its pressed fill.
    pub const ACTION_PRESSED: AdaptiveColor = c(0x2145BC, 0x6A8BF2);
    /// The top of its sheen.
    pub const ACTION_SHEEN: AdaptiveColor = c(0x456EF2, 0x96B0FF);
    /// Text and icons on the action fill.
    pub const ON_ACTION: AdaptiveColor = c(0xFFFFFF, 0x0B0B0D);

    /// The tint of floating glass (the dock and its capture button).
    pub const GLASS: AdaptiveColor = c(0xF5F3EE, 0x23232A);
    /// Secondary navigation text over translucent material (not ordinary surfaces).
    pub const ON_GLASS_MUTED: AdaptiveColor = c(0x464440, 0xBAB8B2);
    /// Reflected light on the edge of a floating material.
    pub const GLASS_EDGE: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xFFFFFFD9).to_hsla(),
        dark: super::rgba(0xFFFFFF29).to_hsla(),
    };

    /// Destructive actions and errors.
    pub const DANGER: AdaptiveColor = c(0xB42830, 0xFF6B70);
    pub const DANGER_SOFT: AdaptiveColor = c(0xFCEBEC, 0x3B171A);
    /// Estimates to check and over-goal states.
    pub const CAUTION: AdaptiveColor = c(0x88530A, 0xFFC34D);
    pub const CAUTION_SOFT: AdaptiveColor = c(0xFDF1D8, 0x38290A);
    /// Done, connected.
    pub const POSITIVE: AdaptiveColor = c(0x1B6D4B, 0x4FC890);
    pub const POSITIVE_SOFT: AdaptiveColor = c(0xE3F4EC, 0x143326);

    /// Energy from protein: the full accent. The macronutrients are three
    /// steps of one accent ramp, so the ring reads as one quiet figure.
    pub const PROTEIN: AdaptiveColor = ACCENT;
    /// Energy from carbohydrates: the accent at about 58%.
    pub const CARBS: AdaptiveColor = c(0x7F9AEF, 0x5B73B8);
    /// Energy from fat: the accent at about 28%, lifted in dark for legibility.
    pub const FAT: AdaptiveColor = c(0xC2CFF5, 0x3D4C7A);
    /// A logged day in the month calendar at its fullest, from the same
    /// accent ramp; lighter days fade it toward the surface.
    pub const HEAT: AdaptiveColor = c(0x93A9F0, 0x4B5FA0);
    /// Six-step cobalt-to-stone ramp for asset distribution segments (covering
    /// all six TypeBucket variants with no color collision), strictly monotonic
    /// in luminance across both light and dark surfaces.
    pub const ALLOCATION: [AdaptiveColor; 6] = [
        ACCENT,
        c(0x4E72E8, 0x6785E0),
        c(0x7895F0, 0x526DC0),
        c(0xA1B6F4, 0x42569A),
        c(0x98958E, 0x454A58),
        c(0xC2BEB4, 0x333742),
    ];
    /// Empty tracks for rings, ribbons and bar charts; distinct from CANVAS in dark.
    pub const TRACK: AdaptiveColor = c(0xEAE7E0, 0x222229);

    /// Behind modal surfaces. The alpha is part of the material on both hosts.
    pub const SCRIM: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0x0A0A0B4D).to_hsla(),
        dark: super::rgba(0x0000008C).to_hsla(),
    };
    /// Behind photos while they load.
    pub const PHOTO_WELL: AdaptiveColor = c(0xE6E6E2, 0x1C1C1F);
    /// Text and marks over a photo, on [`MEDIA_SCRIM`].
    pub const ON_MEDIA: AdaptiveColor = c(0xFFFFFF, 0xFFFFFF);
    /// The shade that keeps text over a photo readable.
    pub const MEDIA_SCRIM: AdaptiveColor = c(0x050506, 0x050506);
}

/// Corner radii, from the largest surfaces down, concentric where they
/// nest (an inner radius is the outer one less the padding). Controls are
/// pills.
pub mod radius {
    /// Sheets' top corners and the content rising over a photo.
    pub const SHEET: f32 = 28.0;
    /// Cards.
    pub const CARD: f32 = 20.0;
    /// Wells inside cards: tiles, detail groups.
    pub const WELL: f32 = 14.0;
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
    pub const CARD: f32 = 18.0;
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

/// Translucent layers; content cards and fields remain opaque.
pub mod material {
    /// Light enough that the page keeps moving under the dock; the dock's
    /// text (muted labels and the accent) keeps 4.5:1 over a black or white
    /// backdrop at this opacity.
    pub const DOCK_OPACITY: f32 = 0.84;
    pub const DOCK_BLUR: f32 = 24.0;
    /// Readable even over an entirely white photo, with or without blur.
    pub const MEDIA_OPACITY: f32 = 0.64;
    pub const MEDIA_PRESSED_OPACITY: f32 = 0.74;
    pub const EDGE: f32 = 0.75;
}

/// Text roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    /// The one headline number of a page: large and light.
    Display,
    /// A section's or a record's lead figure: light, a step under Display.
    Lead,
    /// A page's title.
    LargeTitle,
    /// Sheet titles and empty-state headings (sections use Headline).
    Title,
    /// Figures in cards and tiles.
    Figure,
    /// Row titles, buttons, section headers.
    Headline,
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
    pub const fn metrics(self) -> (f32, f32, u16, f32) {
        match self {
            Type::Display => (52.0, 58.0, 300, -1.5),
            Type::Lead => (34.0, 40.0, 300, -1.0),
            Type::LargeTitle => (30.0, 36.0, 600, -0.6),
            Type::Title => (20.0, 26.0, 600, -0.2),
            Type::Figure => (22.0, 28.0, 400, -0.3),
            Type::Headline => (16.0, 22.0, 600, -0.1),
            Type::Body => (15.5, 22.0, 400, 0.0),
            Type::Callout => (14.5, 20.0, 400, 0.0),
            Type::Subhead => (13.0, 18.0, 500, 0.0),
            Type::Label => (12.0, 16.0, 600, 0.2),
            Type::Caption => (12.0, 16.0, 500, 0.1),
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

    /// Just the contact at the foot of a raised control or pending draft.
    pub const CONTACT: [BoxShadow; 1] = [layer(1.0, 2.0, 0.0, 0x1111130A)];
    /// The accent reflecting under a primary action, localized to its base.
    pub const ACTION: [BoxShadow; 2] = [CONTACT[0], layer(5.0, 10.0, -4.0, 0x2F5BEA38)];
    /// A neutral overlay floats in one direction, clear of the reading surface.
    pub const FLOAT: [BoxShadow; 2] = [CONTACT[0], layer(8.0, 18.0, -6.0, 0x1111131A)];
    /// Floating navigation depth in dark appearance so glass clears dark surfaces.
    pub const FLOAT_DARK: [BoxShadow; 1] = [layer(8.0, 22.0, -4.0, 0x0000008C)];
    /// The dock's lifted lens.
    pub const LENS: [BoxShadow; 1] = [layer(6.0, 16.0, -6.0, 0x1111131A)];
}

/// Typefaces. The engine resolves a family from the app's registered font
/// assets first (`assets/AdwaitaSans-Regular.ttf`, variable Inter, SIL OFL 1.1),
/// then falls back to the system sans for CJK and other scripts.
pub mod font {
    /// Body, labels and controls.
    pub const TEXT: &str = "sans-serif";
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
    pub const INSTANT: f32 = 120.0;
    /// A press, a control's state.
    pub const FAST: f32 = 180.0;
    /// Reveals: a result arriving.
    pub const SLOW: f32 = 380.0;

    /// Rows arriving one after another, this far apart (capped at 8).
    pub const STAGGER: f32 = 50.0;
    /// How far arriving content rises, in points.
    pub const RISE: f32 = 14.0;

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
    /// The dock's lens lifting under the finger and settling back (a
    /// 250 ms critically damped spring).
    pub const LIFT: Spring = Spring {
        stiffness: 631.7,
        damping: 50.3,
        mass: 1.0,
        velocity: None,
        frame_rate: None,
    };
    /// The lens's jelly: underdamped (ζ 0.4), so a stretched lens wobbles
    /// once into shape.
    pub const JELLY: Spring = Spring {
        stiffness: 100.0,
        damping: 8.0,
        mass: 1.0,
        velocity: None,
        frame_rate: None,
    };
    /// How far a pressed button shrinks.
    pub const PRESS_SCALE: f32 = 0.98;
    /// How far a pressed card shrinks.
    pub const PRESS_SCALE_CARD: f32 = 0.98;
    /// How far a pressed icon button shrinks.
    pub const PRESS_SCALE_ICON: f32 = 0.96;
}
