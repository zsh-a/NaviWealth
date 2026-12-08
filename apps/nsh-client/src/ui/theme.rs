//! The app's design tokens, the only place raw colors and sizes live.
//!
//! Glass & Iris: quiet reading planes, tonal content groups and lifted glass
//! overlays. Iris marks interaction and selection; status and signed changes
//! have semantic colors. Adaptive tokens are shared with extension TSX.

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

    /// The page: a cool near-white / a deep blue-black.
    pub const CANVAS: AdaptiveColor = c(0xF2F3F7, 0x0D0F15);
    /// Objects on the page: sheets, the rows of a group, a pending draft.
    pub const SURFACE: AdaptiveColor = c(0xFFFFFF, 0x171A22);
    /// A well inside a surface: detail rows, chips, quiet buttons.
    pub const SURFACE_2: AdaptiveColor = c(0xF0F1F6, 0x20242D);
    /// Fields: recessed beneath SURFACE in both appearances.
    pub const SUNKEN: AdaptiveColor = c(0xE8EAF1, 0x11141C);
    /// Hairlines.
    pub const LINE: AdaptiveColor = c(0xDFE1E8, 0x292D37);
    /// Stronger edges: unchecked boxes, the grabber.
    pub const LINE_STRONG: AdaptiveColor = c(0xC7CAD4, 0x414752);

    /// Titles and figures.
    pub const INK: AdaptiveColor = c(0x0C0C0E, 0xF3F5F9);
    /// Copy.
    pub const BODY: AdaptiveColor = c(0x2D303A, 0xD5D9E2);
    /// Secondary text.
    pub const MUTED: AdaptiveColor = c(0x5A5E6C, 0xA6ADBD);
    /// Tertiary marks and inactive controls; readable secondary text uses MUTED.
    pub const FAINT: AdaptiveColor = c(0x8B8F9B, 0x747B89);

    /// The accent: iris, for what can be pressed and for "now" (as a glyph).
    pub const ACCENT: AdaptiveColor = c(0x4D56D1, 0x8C98FF);
    /// The accent as text or a glyph on light fills (the soft platter
    /// included), a step deeper so small labels keep their contrast.
    pub const ACCENT_INK: AdaptiveColor = c(0x3D46B8, 0xC3C9FF);
    /// A soft accent fill: the chosen tab's platter, an accent chip.
    pub const ACCENT_SOFT: AdaptiveColor = c(0xDFE3F8, 0x252B48);

    /// The primary action's fill: iris, a deeper step than the dark-appearance
    /// glyph accent so white text keeps 4.5:1 on it.
    pub const ACTION: AdaptiveColor = c(0x4D56D1, 0x545DD8);
    /// Its pressed fill.
    pub const ACTION_PRESSED: AdaptiveColor = c(0x464FC6, 0x4A52CC);
    /// The top of its sheen.
    pub const ACTION_SHEEN: AdaptiveColor = c(0x5A63DC, 0x5F68E4);
    /// Text and icons on the action fill.
    pub const ON_ACTION: AdaptiveColor = c(0xFFFFFF, 0xFFFFFF);

    /// Navigation ink stays legible on the locally sampled glass even when
    /// the scrolling content is a bright photo or dark chart.
    pub const ON_GLASS_MUTED: AdaptiveColor = c(0x3B404A, 0xD6DCE7);
    /// The dock has its own optical face, independent of sheets and toasts.
    pub const DOCK_TOP: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xFFFFFFC4).to_hsla(),
        dark: super::rgba(0x3A4456D9).to_hsla(),
    };
    pub const DOCK_CENTER: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xF7FAFFB8).to_hsla(),
        dark: super::rgba(0x242B3ACC).to_hsla(),
    };
    pub const DOCK_BOTTOM: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xEAF0FBC9).to_hsla(),
        dark: super::rgba(0x1A2234DE).to_hsla(),
    };
    /// Neutral perimeter around the reflected top edge.
    pub const DOCK_EDGE: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0x5F6C8A38).to_hsla(),
        dark: super::rgba(0xC4D2EE52).to_hsla(),
    };
    /// The selection lens sits above the sampled glass, without a second blur.
    pub const LENS_TOP: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xFFFFFFE8).to_hsla(),
        dark: super::rgba(0x414D67D4).to_hsla(),
    };
    pub const LENS_BOTTOM: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xDDE5F9D9).to_hsla(),
        dark: super::rgba(0x303C59D4).to_hsla(),
    };
    pub const LENS_EDGE: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xFFFFFFF0).to_hsla(),
        dark: super::rgba(0xD8E0FF55).to_hsla(),
    };
    /// Reflected light on the edge of a floating material.
    pub const GLASS_EDGE: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xFFFFFFD9).to_hsla(),
        dark: super::rgba(0xFFFFFF29).to_hsla(),
    };

    /// A content group sits on the reading plane, without elevation.
    pub const GROUP: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xFFFFFFE8).to_hsla(),
        dark: super::rgba(0x171A22E8).to_hsla(),
    };
    /// Floating glass: dense enough for text over moving content, but still translucent.
    pub const GLASS_2_TOP: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xFFFFFFE2).to_hsla(),
        dark: super::rgba(0x333849D9).to_hsla(),
    };
    pub const GLASS_2_BOTTOM: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xF6F7FCBD).to_hsla(),
        dark: super::rgba(0x1C202EC0).to_hsla(),
    };
    /// A date band is part of the reading plane, not elevated floating glass.
    pub const TIMELINE_TOP: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xF2F3F7DC).to_hsla(),
        dark: super::rgba(0x0D0F15DC).to_hsla(),
    };
    pub const TIMELINE_BOTTOM: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0xF2F3F7E6).to_hsla(),
        dark: super::rgba(0x0D0F15E6).to_hsla(),
    };
    /// Dense glass face in a separate native dialog window.
    pub const GLASS_DIALOG_TOP: AdaptiveColor = c(0xFAFBFE, 0x242835);
    pub const GLASS_DIALOG_BOTTOM: AdaptiveColor = c(0xF2F3F7, 0x171A22);
    /// The glass rim.
    pub const GLASS_RIM: AdaptiveColor = AdaptiveColor {
        light: super::rgba(0x2A2E6012).to_hsla(),
        dark: super::rgba(0xFFFFFF12).to_hsla(),
    };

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
    /// Energy from carbohydrates: the accent at about 58%.
    pub const CARBS: AdaptiveColor = c(0x8C93E3, 0x4A51A6);
    /// Energy from fat: the accent at about 28%, lifted in dark for legibility.
    pub const FAT: AdaptiveColor = c(0xC6CAF2, 0x2E3266);
    /// A logged day in the month calendar at its fullest, from the same
    /// accent ramp; lighter days fade it toward the surface.
    pub const HEAT: AdaptiveColor = c(0x9AA0EA, 0x3C428C);
    /// Six-step iris-to-stone ramp for asset distribution segments (covering
    /// all six TypeBucket variants with no color collision), strictly monotonic
    /// in luminance across both light and dark surfaces.
    pub const ALLOCATION: [AdaptiveColor; 6] = [
        c(0x3D46B8, 0xC3C9FF),
        c(0x737ACB, 0x8A8FB6),
        c(0x9B9FD9, 0x616581),
        c(0xBCBEE4, 0x3F4256),
        c(0x9A9AA2, 0x45474F),
        c(0xC4C4CC, 0x33353C),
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

/// Corner radii, from the largest surfaces down, concentric where they
/// nest (an inner radius is the outer one less the padding). Controls are
/// pills.
pub mod radius {
    /// Sheets' top corners and the content rising over a photo.
    pub const SHEET: f32 = 28.0;
    /// Cards.
    pub const CARD: f32 = 18.0;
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
    pub const CARD: f32 = 16.0;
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
    /// Local blur and saturation on each of the two disjoint navigation shapes.
    pub const DOCK_BLUR: f32 = 40.0;
    pub const DOCK_SATURATION: f32 = 1.55;
    /// Live optical blur for floating, sticky and modal surfaces.
    pub const GLASS_BLUR: f32 = 40.0;
    /// Readable even over an entirely white photo, with or without blur.
    pub const MEDIA_OPACITY: f32 = 0.64;
    pub const MEDIA_PRESSED_OPACITY: f32 = 0.74;
    pub const DOCK_EDGE: f32 = 0.9;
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
            Type::LargeTitle => (24.0, 30.0, 600, -0.4),
            Type::Title => (19.0, 25.0, 560, -0.2),
            Type::Figure => (22.0, 28.0, 400, -0.3),
            Type::Headline => (15.5, 21.0, 500, -0.1),
            Type::Body => (15.0, 22.0, 400, 0.0),
            Type::Callout => (14.5, 20.0, 500, 0.0),
            Type::Subhead => (13.0, 18.0, 400, 0.0),
            Type::Label => (12.0, 16.0, 600, 0.2),
            Type::Caption => (12.0, 16.0, 400, 0.1),
        }
    }
}

/// The page light field per tab (V5): two lights, each repeated dimmer lower on the page
/// (the prototype's `--l1`/`--l2`).
pub mod field {
    use super::AdaptiveColor;

    const fn ad(light: u32, dark: u32) -> AdaptiveColor {
        AdaptiveColor {
            light: super::rgba(light).to_hsla(),
            dark: super::rgba(dark).to_hsla(),
        }
    }

    /// (first light, second light) for Today, Records, Assets and Review.
    pub const TODAY: (AdaptiveColor, AdaptiveColor) =
        (ad(0x8092FF48, 0x687AE84C), ad(0xB098FF29, 0x8C74E229));
    pub const RECORDS: (AdaptiveColor, AdaptiveColor) =
        (ad(0x7C8EFA36, 0x6074E03C), ad(0x96A0FF22, 0x7680E622));
    pub const ASSETS: (AdaptiveColor, AdaptiveColor) =
        (ad(0x7696FF40, 0x5C80EC46), ad(0xA894FF24, 0x8470DE24));
    pub const REVIEW: (AdaptiveColor, AdaptiveColor) =
        (ad(0xA08CFF42, 0x7C70E848), ad(0x7E96FF24, 0x647CE624));

    /// Secondary screens share this quiet field, independent of the selected tab.
    pub const READING: (AdaptiveColor, AdaptiveColor) =
        (ad(0x8092FF24, 0x687AE824), ad(0xB098FF13, 0x8C74E213));

    pub const fn for_tab(tab: crate::nav::Tab) -> (AdaptiveColor, AdaptiveColor) {
        match tab {
            crate::nav::Tab::Today => TODAY,
            crate::nav::Tab::Records => RECORDS,
            crate::nav::Tab::Assets => ASSETS,
            crate::nav::Tab::Review => REVIEW,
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
    pub const ACTION: [BoxShadow; 2] = [CONTACT[0], layer(5.0, 10.0, -4.0, 0x4D56D138)];
    /// A neutral overlay floats in one direction, clear of the reading surface.
    pub const FLOAT: [BoxShadow; 2] = [CONTACT[0], layer(8.0, 18.0, -6.0, 0x1111131A)];
    /// Floating navigation depth in dark appearance so glass clears dark surfaces.
    pub const FLOAT_DARK: [BoxShadow; 1] = [layer(8.0, 22.0, -4.0, 0x0000008C)];
    /// Specular top lines for the lifted lens and floating glass only.
    const SPECULAR: BoxShadow = BoxShadow {
        offset_x: px(0.0),
        offset_y: px(0.5),
        blur: px(0.0),
        spread: px(0.0),
        color: rgba(0xFFFFFFFF).to_packed(),
        inset: true,
    };
    const SPECULAR_DARK: BoxShadow = BoxShadow {
        offset_x: px(0.0),
        offset_y: px(0.5),
        blur: px(0.0),
        spread: px(0.0),
        color: rgba(0xFFFFFF33).to_packed(),
        inset: true,
    };
    pub const GLASS_2: [BoxShadow; 2] = [SPECULAR, layer(8.0, 22.0, -6.0, 0x2A2E6038)];
    pub const GLASS_2_DARK: [BoxShadow; 2] = [SPECULAR_DARK, FLOAT_DARK[0]];

    // The body of the dock appears lifted above reading content: an inset
    // reflection, a short contact shadow and a wider, offset cast shadow.
    pub const DOCK: [BoxShadow; 3] = [
        SPECULAR,
        layer(2.0, 5.0, -1.0, 0x242E442C),
        layer(10.0, 24.0, -3.0, 0x24314A42),
    ];
    pub const DOCK_DARK: [BoxShadow; 3] = [
        BoxShadow {
            color: rgba(0xE1EAFF65).to_packed(),
            ..SPECULAR_DARK
        },
        layer(2.0, 5.0, -1.0, 0x00000060),
        layer(10.0, 25.0, -3.0, 0x000000A8),
    ];
    pub const LENS: [BoxShadow; 2] = [SPECULAR, layer(2.0, 6.0, -1.0, 0x26334E35)];
    pub const LENS_DARK: [BoxShadow; 2] = [SPECULAR_DARK, layer(2.0, 6.0, -1.0, 0x00000066)];
    pub const LENS_LIFTED: [BoxShadow; 2] = [SPECULAR, layer(6.0, 15.0, -2.0, 0x17203A58)];
    pub const LENS_LIFTED_DARK: [BoxShadow; 2] =
        [SPECULAR_DARK, layer(6.0, 15.0, -2.0, 0x000000A4)];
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

#[cfg(test)]
mod tests {
    use super::{AdaptiveColor, color};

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
        for dark in [false, true] {
            for behind in [0x000000ff, 0xffffffff] {
                for tint in [color::DOCK_TOP, color::DOCK_CENTER, color::DOCK_BOTTOM] {
                    let face = composite(packed(tint, dark), behind);
                    for ink in [color::ON_GLASS_MUTED, color::INK] {
                        assert!(contrast(packed(ink, dark), face) >= 4.5);
                    }
                    for lens in [color::LENS_TOP, color::LENS_BOTTOM] {
                        let selected = composite(packed(lens, dark), face);
                        assert!(contrast(packed(color::ACCENT_INK, dark), selected) >= 4.5);
                    }
                }
            }
        }
    }

    #[test]
    fn native_and_base_theme_share_color_roles() {
        let base: serde_json::Value =
            serde_json::from_str(include_str!("../../theme.json")).unwrap();
        let roles = [
            ("background", color::CANVAS),
            ("foreground", color::INK),
            ("card", color::SURFACE),
            ("card-foreground", color::INK),
            ("popover", color::SURFACE),
            ("popover-foreground", color::INK),
            ("primary", color::ACTION),
            ("primary-foreground", color::ON_ACTION),
            ("secondary", color::SURFACE_2),
            ("secondary-foreground", color::INK),
            ("muted", color::SUNKEN),
            ("muted-foreground", color::MUTED),
            ("accent", color::ACCENT_SOFT),
            ("accent-foreground", color::ACCENT_INK),
            ("destructive", color::DANGER),
            ("border", color::LINE),
            ("input", color::LINE_STRONG),
            ("ring", color::ACCENT),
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
    fn shared_reading_and_action_colors_have_text_contrast() {
        let pairs = [
            color::INK,
            color::BODY,
            color::MUTED,
            color::ACCENT_INK,
            color::POSITIVE,
            color::DANGER,
            color::CAUTION,
        ]
        .into_iter()
        .flat_map(|foreground| {
            [
                color::CANVAS,
                color::SURFACE,
                color::SURFACE_2,
                color::SUNKEN,
            ]
            .into_iter()
            .map(move |background| (foreground, background))
        })
        .chain([
            (color::ON_ACTION, color::ACTION),
            (color::ACCENT_INK, color::ACCENT_SOFT),
            (color::POSITIVE, color::POSITIVE_SOFT),
            (color::DANGER, color::DANGER_SOFT),
            (color::CAUTION, color::CAUTION_SOFT),
        ]);
        for (foreground, background) in pairs {
            for dark in [false, true] {
                let l = |role: AdaptiveColor| {
                    let value = if dark { role.dark } else { role.light };
                    luminance(u32::from(value.to_rgb()))
                };
                let (a, b) = (l(foreground), l(background));
                let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(ratio >= 4.5, "contrast {ratio:.2} in dark={dark}");
            }
        }
    }
}
