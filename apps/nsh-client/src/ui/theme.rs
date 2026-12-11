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

use crate::data::settings::{self, Theme};

/// Complete semantic color palette for a built-in theme (light & dark).
#[derive(Clone, Copy)]
pub struct ThemePalette {
    pub canvas: AdaptiveColor,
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
    pub action_sheen: AdaptiveColor,
    pub on_action: AdaptiveColor,
    pub on_glass_muted: AdaptiveColor,
    pub dock_top: AdaptiveColor,
    pub dock_center: AdaptiveColor,
    pub dock_bottom: AdaptiveColor,
    pub dock_edge: AdaptiveColor,
    pub lens_top: AdaptiveColor,
    pub lens_bottom: AdaptiveColor,
    pub lens_edge: AdaptiveColor,
    pub glass_edge: AdaptiveColor,
    pub group: AdaptiveColor,
    pub glass_2_top: AdaptiveColor,
    pub glass_2_bottom: AdaptiveColor,
    pub timeline_top: AdaptiveColor,
    pub timeline_bottom: AdaptiveColor,
    pub glass_dialog_top: AdaptiveColor,
    pub glass_dialog_bottom: AdaptiveColor,
    pub glass_rim: AdaptiveColor,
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

/// Ambient radial light field pairs for each tab and secondary reading planes.
#[derive(Clone, Copy)]
pub struct LightFields {
    pub today: (AdaptiveColor, AdaptiveColor),
    pub records: (AdaptiveColor, AdaptiveColor),
    pub assets: (AdaptiveColor, AdaptiveColor),
    pub review: (AdaptiveColor, AdaptiveColor),
    pub reading: (AdaptiveColor, AdaptiveColor),
}

impl LightFields {
    pub const fn for_tab(&self, tab: crate::nav::Tab) -> (AdaptiveColor, AdaptiveColor) {
        match tab {
            crate::nav::Tab::Today => self.today,
            crate::nav::Tab::Records => self.records,
            crate::nav::Tab::Assets => self.assets,
            crate::nav::Tab::Review => self.review,
        }
    }
}

const fn rgb(light: u32, dark: u32) -> AdaptiveColor {
    AdaptiveColor::rgb(light, dark)
}

const fn ad(light: u32, dark: u32) -> AdaptiveColor {
    AdaptiveColor {
        light: rgba(light).to_hsla(),
        dark: rgba(dark).to_hsla(),
    }
}

const IRIS_PALETTE: ThemePalette = ThemePalette {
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
    action_sheen: iris::ACTION_SHEEN,
    on_action: iris::ON_ACTION,
    on_glass_muted: iris::ON_GLASS_MUTED,
    dock_top: iris::DOCK_TOP,
    dock_center: iris::DOCK_CENTER,
    dock_bottom: iris::DOCK_BOTTOM,
    dock_edge: iris::DOCK_EDGE,
    lens_top: iris::LENS_TOP,
    lens_bottom: iris::LENS_BOTTOM,
    lens_edge: iris::LENS_EDGE,
    glass_edge: iris::GLASS_EDGE,
    group: iris::GROUP,
    glass_2_top: iris::GLASS_2_TOP,
    glass_2_bottom: iris::GLASS_2_BOTTOM,
    timeline_top: iris::TIMELINE_TOP,
    timeline_bottom: iris::TIMELINE_BOTTOM,
    glass_dialog_top: iris::GLASS_DIALOG_TOP,
    glass_dialog_bottom: iris::GLASS_DIALOG_BOTTOM,
    glass_rim: iris::GLASS_RIM,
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
    canvas: rgb(0xEFF4F2, 0x0D1412),
    surface: rgb(0xFFFFFF, 0x151E1C),
    surface_2: rgb(0xE8F0ED, 0x1E2926),
    sunken: rgb(0xDFE9E5, 0x101816),
    line: rgb(0xD3DFDA, 0x283733),
    line_strong: rgb(0xB8CAC3, 0x3E524C),
    ink: rgb(0x0E1614, 0xEEF5F2),
    body: rgb(0x2A3834, 0xCEE0DA),
    muted: rgb(0x50615C, 0x9CB3AC),
    faint: rgb(0x7F928C, 0x6D827B),
    accent: rgb(0x167460, 0x62D0B4),
    accent_ink: rgb(0x115D4C, 0x9DE8D4),
    accent_soft: rgb(0xD8EFE8, 0x18332C),
    action: rgb(0x156E5B, 0x167460),
    action_pressed: rgb(0x105D4C, 0x116250),
    action_sheen: rgb(0x1E826D, 0x208872),
    on_action: rgb(0xFFFFFF, 0xFFFFFF),
    on_glass_muted: rgb(0x364440, 0xD2E2DC),
    dock_top: ad(0xFFFFFFC4, 0x334C46D9),
    dock_center: ad(0xF5FBF9B8, 0x20322ECC),
    dock_bottom: ad(0xE6F4EFC9, 0x162623DE),
    dock_edge: ad(0x52756B38, 0xB8DECFA2),
    lens_top: ad(0xFFFFFFE8, 0x3B5952D4),
    lens_bottom: ad(0xD7EFE7D9, 0x29443ED4),
    lens_edge: ad(0xFFFFFFF0, 0xCCF0E455),
    glass_edge: iris::GLASS_EDGE,
    group: ad(0xFFFFFFE8, 0x151E1CE8),
    glass_2_top: ad(0xFFFFFFE2, 0x2E3D39D9),
    glass_2_bottom: ad(0xF3F9F7BD, 0x182320C0),
    timeline_top: ad(0xEFF4F2DC, 0x0D1412DC),
    timeline_bottom: ad(0xEFF4F2E6, 0x0D1412E6),
    glass_dialog_top: rgb(0xF8FCFA, 0x212D2A),
    glass_dialog_bottom: rgb(0xEFF4F2, 0x151E1C),
    glass_rim: ad(0x1B4A3E14, 0xFFFFFF12),
    danger: iris::DANGER,
    danger_soft: iris::DANGER_SOFT,
    caution: iris::CAUTION,
    caution_soft: iris::CAUTION_SOFT,
    positive: rgb(0x16694A, 0x9AD8BB),
    positive_soft: rgb(0xE1EFE8, 0x13261E),
    protein: rgb(0x167460, 0x62D0B4),
    carbs: rgb(0x63B3A0, 0x388573),
    fat: rgb(0xB4DDD3, 0x224D43),
    allocation: [
        rgb(0x115D4C, 0x9DE8D4),
        rgb(0x3D8B79, 0x6FB1A0),
        rgb(0x74B2A3, 0x4E7C71),
        rgb(0xA6CFC5, 0x35534C),
        rgb(0x8B9A96, 0x434F4C),
        rgb(0xBAC6C2, 0x313A38),
    ],
    track: rgb(0xD3DFDA, 0x283733),
    scrim: iris::SCRIM,
    photo_well: rgb(0xE0EAE6, 0x131B19),
    on_media: iris::ON_MEDIA,
    media_scrim: iris::MEDIA_SCRIM,
};

const PARCHMENT_PALETTE: ThemePalette = ThemePalette {
    canvas: rgb(0xF6F2EA, 0x141210),
    surface: rgb(0xFFFDFA, 0x1E1B18),
    surface_2: rgb(0xEFE9DE, 0x28231F),
    sunken: rgb(0xE6DFD2, 0x181512),
    line: rgb(0xDCD4C6, 0x352F29),
    line_strong: rgb(0xC5BAA8, 0x4E463D),
    ink: rgb(0x1A1713, 0xF5F1EB),
    body: rgb(0x363029, 0xDAD2C8),
    muted: rgb(0x61584D, 0xB2A79A),
    faint: rgb(0x8F8578, 0x80766A),
    accent: rgb(0x9A5B14, 0xE2AA5A),
    accent_ink: rgb(0x7A460A, 0xF2CA8A),
    accent_soft: rgb(0xF3E6D0, 0x332717),
    action: rgb(0x8C510F, 0x945611),
    action_pressed: rgb(0x77430B, 0x7E480D),
    action_sheen: rgb(0xA06019, 0xA8661D),
    on_action: rgb(0xFFFFFF, 0xFFFFFF),
    on_glass_muted: rgb(0x463E35, 0xE2D9CE),
    dock_top: ad(0xFFFDFAC4, 0x4C4136D9),
    dock_center: ad(0xFAF6EEB8, 0x312A23CC),
    dock_bottom: ad(0xEFE8DBC9, 0x241F1ADE),
    dock_edge: ad(0x7E6D5838, 0xE6D5BE52),
    lens_top: ad(0xFFFDFCE8, 0x5B4D3ED4),
    lens_bottom: ad(0xF1E4CED9, 0x43372BD4),
    lens_edge: ad(0xFFFFFFF0, 0xF4DFC055),
    glass_edge: iris::GLASS_EDGE,
    group: ad(0xFFFDFAE8, 0x1E1B18E8),
    glass_2_top: ad(0xFFFDFAE2, 0x3F372FD9),
    glass_2_bottom: ad(0xF6F1E8BD, 0x24201BC0),
    timeline_top: ad(0xF6F2EADC, 0x141210DC),
    timeline_bottom: ad(0xF6F2EAE6, 0x141210E6),
    glass_dialog_top: rgb(0xFBF8F2, 0x2B2621),
    glass_dialog_bottom: rgb(0xF4EFE6, 0x1E1B18),
    glass_rim: ad(0x5A452814, 0xFFFFFF12),
    danger: rgb(0x9E352C, 0xF0ADA3),
    danger_soft: rgb(0xF7E5E2, 0x2E1815),
    caution: rgb(0x7A4F09, 0xE9C98F),
    caution_soft: rgb(0xF6ECD9, 0x2D2414),
    positive: rgb(0x166647, 0x9AD8BB),
    positive_soft: rgb(0xE1EFE6, 0x16271F),
    protein: rgb(0x9A5B14, 0xE2AA5A),
    carbs: rgb(0xC69354, 0x9A6F37),
    fat: rgb(0xE3C9A5, 0x5B4324),
    allocation: [
        rgb(0x7A460A, 0xF2CA8A),
        rgb(0xA67437, 0xB89362),
        rgb(0xC59E6E, 0x866A48),
        rgb(0xDFC6A6, 0x5A4935),
        rgb(0x9B9388, 0x524C45),
        rgb(0xC7C0B6, 0x3D3833),
    ],
    track: rgb(0xDCD4C6, 0x352F29),
    scrim: iris::SCRIM,
    photo_well: rgb(0xEAE3D6, 0x1A1714),
    on_media: iris::ON_MEDIA,
    media_scrim: iris::MEDIA_SCRIM,
};

const TERRACOTTA_PALETTE: ThemePalette = ThemePalette {
    canvas: rgb(0xF6F1EF, 0x151010),
    surface: rgb(0xFFFFFF, 0x1F1818),
    surface_2: rgb(0xEFE7E4, 0x292020),
    sunken: rgb(0xE7DDD9, 0x181212),
    line: rgb(0xDFD3CE, 0x372B2B),
    line_strong: rgb(0xC8B8B2, 0x504040),
    ink: rgb(0x191211, 0xF6F0EF),
    body: rgb(0x382B29, 0xDFD3D1),
    muted: rgb(0x655552, 0xB5A3A0),
    faint: rgb(0x92817E, 0x82706E),
    accent: rgb(0xB3493D, 0xEC9187),
    accent_ink: rgb(0x94362C, 0xF7BCB5),
    accent_soft: rgb(0xF5DFDC, 0x38201E),
    action: rgb(0xA63F34, 0xAD4439),
    action_pressed: rgb(0x90342A, 0x97382E),
    action_sheen: rgb(0xB84E43, 0xBF5449),
    on_action: rgb(0xFFFFFF, 0xFFFFFF),
    on_glass_muted: rgb(0x473937, 0xE3D6D4),
    dock_top: ad(0xFFFFFFC4, 0x503B39D9),
    dock_center: ad(0xFAF5F4B8, 0x342625CC),
    dock_bottom: ad(0xF1E6E4C9, 0x261B1BDE),
    dock_edge: ad(0x825E5938, 0xEBCBC752),
    lens_top: ad(0xFFFFFFE8, 0x5F4442D4),
    lens_bottom: ad(0xF4DFDCD9, 0x47302ED4),
    lens_edge: ad(0xFFFFFFF0, 0xF8D5D155),
    glass_edge: iris::GLASS_EDGE,
    group: ad(0xFFFFFFE8, 0x1F1818E8),
    glass_2_top: ad(0xFFFFFFE2, 0x423332D9),
    glass_2_bottom: ad(0xF7F1EFBD, 0x261D1DC0),
    timeline_top: ad(0xF6F1EFDC, 0x151010DC),
    timeline_bottom: ad(0xF6F1EFE6, 0x151010E6),
    glass_dialog_top: rgb(0xFCF8F7, 0x2D2323),
    glass_dialog_bottom: rgb(0xF6F1EF, 0x1F1818),
    glass_rim: ad(0x642C2614, 0xFFFFFF12),
    danger: rgb(0x9E352C, 0xF0ADA3),
    danger_soft: rgb(0xF7E5E2, 0x2E1815),
    caution: rgb(0x7A520B, 0xE9C98F),
    caution_soft: rgb(0xF6EDDB, 0x2A2314),
    positive: rgb(0x16694A, 0x9AD8BB),
    positive_soft: rgb(0xE1EFE8, 0x13261E),
    protein: rgb(0xB3493D, 0xEC9187),
    carbs: rgb(0xD5857B, 0xA4544C),
    fat: rgb(0xECC0BA, 0x623430),
    allocation: [
        rgb(0x94362C, 0xF7BCB5),
        rgb(0xBC6A60, 0xBF8680),
        rgb(0xD69992, 0x8B605C),
        rgb(0xE8C3BE, 0x5C413F),
        rgb(0x9D9290, 0x534B4A),
        rgb(0xC9BFBD, 0x3D3736),
    ],
    track: rgb(0xDFD3CE, 0x372B2B),
    scrim: iris::SCRIM,
    photo_well: rgb(0xEBE2DF, 0x1B1414),
    on_media: iris::ON_MEDIA,
    media_scrim: iris::MEDIA_SCRIM,
};

const GRAPHITE_PALETTE: ThemePalette = ThemePalette {
    canvas: rgb(0xF3F4F6, 0x0F1115),
    surface: rgb(0xFFFFFF, 0x181B21),
    surface_2: rgb(0xECEEF2, 0x22262E),
    sunken: rgb(0xE4E7EC, 0x13161C),
    line: rgb(0xD9DDE4, 0x2D313B),
    line_strong: rgb(0xC0C6D0, 0x454B58),
    ink: rgb(0x101216, 0xF3F4F7),
    body: rgb(0x2D3139, 0xD5D8E0),
    muted: rgb(0x575D69, 0xA6ACB9),
    faint: rgb(0x878D99, 0x747A86),
    accent: rgb(0x2D3340, 0xC6CDD9),
    accent_ink: rgb(0x1E222B, 0xE2E7F0),
    accent_soft: rgb(0xE4E7EE, 0x262B35),
    action: rgb(0x252A34, 0x4B5364),
    action_pressed: rgb(0x1B1F27, 0x3E4554),
    action_sheen: rgb(0x343B49, 0x596275),
    on_action: rgb(0xFFFFFF, 0xFFFFFF),
    on_glass_muted: rgb(0x3B404A, 0xD8DCE4),
    dock_top: ad(0xFFFFFFC4, 0x3C414CD9),
    dock_center: ad(0xF7F8FAB8, 0x262A32CC),
    dock_bottom: ad(0xECEEF2C9, 0x1C1F26DE),
    dock_edge: ad(0x5F667338, 0xCCD2DE52),
    lens_top: ad(0xFFFFFFE8, 0x474D5AD4),
    lens_bottom: ad(0xE4E7EED9, 0x343944D4),
    lens_edge: ad(0xFFFFFFF0, 0xDDE2EC55),
    glass_edge: iris::GLASS_EDGE,
    group: ad(0xFFFFFFE8, 0x181B21E8),
    glass_2_top: ad(0xFFFFFFE2, 0x343944D9),
    glass_2_bottom: ad(0xF4F5F8BD, 0x1E222AC0),
    timeline_top: ad(0xF3F4F6DC, 0x0F1115DC),
    timeline_bottom: ad(0xF3F4F6E6, 0x0F1115E6),
    glass_dialog_top: rgb(0xFAFBFD, 0x252932),
    glass_dialog_bottom: rgb(0xF3F4F6, 0x181B21),
    glass_rim: ad(0x22262E14, 0xFFFFFF12),
    danger: iris::DANGER,
    danger_soft: iris::DANGER_SOFT,
    caution: iris::CAUTION,
    caution_soft: iris::CAUTION_SOFT,
    positive: iris::POSITIVE,
    positive_soft: iris::POSITIVE_SOFT,
    protein: rgb(0x2D3340, 0xC6CDD9),
    carbs: rgb(0x767E8E, 0x7A8294),
    fat: rgb(0xB8BFC9, 0x444A57),
    allocation: [
        rgb(0x1E222B, 0xE2E7F0),
        rgb(0x4E5563, 0xACB3C2),
        rgb(0x7A8190, 0x7D8494),
        rgb(0xA4AAB6, 0x575E6B),
        rgb(0xBEC3CC, 0x414651),
        rgb(0xD5D9E0, 0x30343D),
    ],
    track: rgb(0xD9DDE4, 0x2D313B),
    scrim: iris::SCRIM,
    photo_well: rgb(0xE6E8EC, 0x16181E),
    on_media: iris::ON_MEDIA,
    media_scrim: iris::MEDIA_SCRIM,
};

const IRIS_FIELDS: LightFields = LightFields {
    today: field::TODAY,
    records: field::RECORDS,
    assets: field::ASSETS,
    review: field::REVIEW,
    reading: field::READING,
};

const JADE_FIELDS: LightFields = LightFields {
    today: (ad(0x5CC8AF3E, 0x3FA89044), ad(0x7FD8C626, 0x58B49E26)),
    records: (ad(0x52C0A632, 0x389D8638), ad(0x74CFC020, 0x4FA99420)),
    assets: (ad(0x4ABFA238, 0x34A08940), ad(0x7ACFC822, 0x52ACA422)),
    review: (ad(0x68CBB83A, 0x46A89642), ad(0x5EC0B422, 0x3D9E9222)),
    reading: (ad(0x5CC8AF20, 0x3FA89022), ad(0x7FD8C612, 0x58B49E12)),
};

const PARCHMENT_FIELDS: LightFields = LightFields {
    today: (ad(0xE2B4743E, 0xB8823A3E), ad(0xEAC59226, 0x9C6B2E26)),
    records: (ad(0xDCB07032, 0xAC793634), ad(0xE6C49420, 0x90642A20)),
    assets: (ad(0xDFAF6B38, 0xB47E383A), ad(0xE8C89922, 0x966A3022)),
    review: (ad(0xE4BA7C3A, 0xBC86403C), ad(0xDCAD6E22, 0x98682C22)),
    reading: (ad(0xE2B47420, 0xB8823A20), ad(0xEAC59212, 0x9C6B2E12)),
};

const TERRACOTTA_FIELDS: LightFields = LightFields {
    today: (ad(0xE695883C, 0xB8584E40), ad(0xEBA99E26, 0x9E4B4224)),
    records: (ad(0xDF8E8230, 0xAC524834), ad(0xE8A89D20, 0x92463E20)),
    assets: (ad(0xE3928536, 0xB2564B3A), ad(0xECAFA422, 0x994B4322)),
    review: (ad(0xE89B903A, 0xBC5D523C), ad(0xE0928622, 0x96494022)),
    reading: (ad(0xE695881E, 0xB8584E20), ad(0xEBA99E12, 0x9E4B4212)),
};

const GRAPHITE_FIELDS: LightFields = LightFields {
    today: (ad(0x9CA4B534, 0x60697C36), ad(0xB4BCCB22, 0x4E556622)),
    records: (ad(0x949CAD2A, 0x5860722E), ad(0xAEB6C61C, 0x484F5E1C)),
    assets: (ad(0x98A0B230, 0x5C657832), ad(0xB0B8C81E, 0x4A52621E)),
    review: (ad(0xA0A7B832, 0x626A7E34), ad(0x969EAF1E, 0x4C54641E)),
    reading: (ad(0x9CA4B51A, 0x60697C1C), ad(0xB4BCCB10, 0x4E556610)),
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

pub const fn fields_for(theme: Theme) -> &'static LightFields {
    match theme {
        Theme::Iris => &IRIS_FIELDS,
        Theme::Jade => &JADE_FIELDS,
        Theme::Parchment => &PARCHMENT_FIELDS,
        Theme::Terracotta => &TERRACOTTA_FIELDS,
        Theme::Graphite => &GRAPHITE_FIELDS,
    }
}

/// Active theme palette (tracked reactive read of `settings::theme()`).
pub fn active() -> &'static ThemePalette {
    palette_for(settings::theme())
}

/// Active ambient light fields (tracked reactive read of `settings::theme()`).
pub fn active_fields() -> &'static LightFields {
    fields_for(settings::theme())
}

/// The Iris palette's color roles: the default theme's constants. Screens
/// read [`color`] instead, which follows the chosen theme.
pub mod iris {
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

/// Color roles of the chosen theme. Each read is an untracked snapshot: the
/// root rebuilds the shell when the theme changes, so values captured while
/// building a screen stay current without subscribing every closure to all
/// settings.
pub mod color {
    use super::{AdaptiveColor, ThemePalette, palette_for};

    fn p() -> &'static ThemePalette {
        palette_for(crate::data::settings::theme_snapshot())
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
    pub fn action() -> AdaptiveColor {
        p().action
    }
    pub fn action_sheen() -> AdaptiveColor {
        p().action_sheen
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
    ///
    /// Only the numeric roles (Display, Lead, Figure) tighten their tracking.
    /// Text roles carry CJK, which may break before any character, and the
    /// pinned Android text runtime measures negatively tracked runs narrower
    /// than its line breaker needs, so a short title would drop its last
    /// character onto a second line ("精品手冲咖 / 啡").
    pub const fn metrics(self) -> (f32, f32, u16, f32) {
        match self {
            Type::Display => (52.0, 58.0, 300, -1.5),
            Type::Lead => (34.0, 40.0, 300, -1.0),
            Type::LargeTitle => (24.0, 30.0, 600, 0.0),
            Type::Title => (19.0, 25.0, 560, 0.0),
            Type::Figure => (22.0, 28.0, 400, -0.3),
            Type::Headline => (15.5, 21.0, 500, 0.0),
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
        for theme in crate::data::settings::Theme::ALL {
            let p = super::palette_for(theme);
            for dark in [false, true] {
                for behind in [0x000000ff, 0xffffffff] {
                    for tint in [p.dock_top, p.dock_center, p.dock_bottom] {
                        let face = composite(packed(tint, dark), behind);
                        for ink in [p.on_glass_muted, p.ink] {
                            let ratio = contrast(packed(ink, dark), face);
                            assert!(
                                ratio >= 4.5,
                                "theme={theme:?} dark={dark} behind={behind:#x} ratio={ratio:.2}"
                            );
                        }
                        for lens in [p.lens_top, p.lens_bottom] {
                            let selected = composite(packed(lens, dark), face);
                            let ratio = contrast(packed(p.accent_ink, dark), selected);
                            assert!(
                                ratio >= 4.5,
                                "theme={theme:?} lens dark={dark} behind={behind:#x} ratio={ratio:.2}"
                            );
                        }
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
            ("background", iris::CANVAS),
            ("foreground", iris::INK),
            ("card", iris::SURFACE),
            ("card-foreground", iris::INK),
            ("popover", iris::SURFACE),
            ("popover-foreground", iris::INK),
            ("primary", iris::ACTION),
            ("primary-foreground", iris::ON_ACTION),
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
    fn shared_reading_and_action_colors_have_text_contrast() {
        for theme in crate::data::settings::Theme::ALL {
            let p = super::palette_for(theme);
            let pairs = [
                ("ink", p.ink),
                ("body", p.body),
                ("muted", p.muted),
                ("accent_ink", p.accent_ink),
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
