//! Shared native design primitives for Rust surfaces and extension TSX.
//! Extensions own composition; these components own the optical finish and
//! the icon family, and never act on business data or navigation.

use nsh_core::prelude::*;
use serde_json::{Value, json};

use super::{Icon, Type, color, icon, material, radius, theme};

/// Theme roles shared by every native and extension surface.
#[module]
pub struct Design;

#[module]
impl Design {
    /// Saved app appearance, including changes made from Rust Settings. The
    /// mixed root applies it to NSH's script environment as well as the host.
    pub fn appearance(_cx: &mut ModuleCx) -> Memo<String> {
        computed(|| match crate::data::settings::appearance() {
            crate::data::settings::Appearance::System => "system".into(),
            crate::data::settings::Appearance::Light => "light".into(),
            crate::data::settings::Appearance::Dark => "dark".into(),
        })
    }

    /// Resolve adaptive colors once for the active appearance.
    pub fn palette(dark: bool) -> Value {
        let hex = |role: AdaptiveColor| {
            let color = if dark { role.dark } else { role.light };
            format!("#{:08X}", u32::from(color.to_rgb()))
        };
        json!({
            "canvas": hex(color::CANVAS),
            "surface": hex(color::SURFACE),
            "surface2": hex(color::SURFACE_2),
            "ink": hex(color::INK),
            "body": hex(color::BODY),
            "muted": hex(color::MUTED),
            "faint": hex(color::FAINT),
            "line": hex(color::LINE),
            "lineStrong": hex(color::LINE_STRONG),
            "well": hex(color::SUNKEN),
            "danger": hex(color::DANGER),
            "dangerSoft": hex(color::DANGER_SOFT),
            "caution": hex(color::CAUTION),
            "cautionSoft": hex(color::CAUTION_SOFT),
            "accent": hex(color::ACCENT),
            "accentSoft": hex(color::ACCENT_SOFT),
            "accentInk": hex(color::ACCENT_INK),
            "action": hex(color::ACTION),
            "actionPressed": hex(color::ACTION_PRESSED),
            "onAction": hex(color::ON_ACTION),
            "positive": hex(color::POSITIVE),
            "scrim": hex(color::SCRIM),
            "group": hex(color::GROUP),
            "glassTop": hex(color::GROUP),
            "glassBottom": hex(color::GROUP),
            "glassRim": hex(color::GLASS_RIM),
            "timelineTop": hex(color::TIMELINE_TOP),
            "timelineBottom": hex(color::TIMELINE_BOTTOM),
            "positiveSoft": hex(color::POSITIVE_SOFT),
            "track": hex(color::TRACK),
            "allocation": color::ALLOCATION.map(hex),
            "sheetRadius": radius::SHEET,
            "cardRadius": radius::CARD,
            "gutter": theme::space::GUTTER,
            "cardInset": theme::space::CARD,
            "touch": theme::size::TOUCH,
        })
    }

    /// Every text role comes from the same native metrics as Rust UI.
    pub fn typography() -> Value {
        let mut styles = serde_json::Map::new();
        for (name, role) in [
            ("display", Type::Display),
            ("lead", Type::Lead),
            ("largeTitle", Type::LargeTitle),
            ("title", Type::Title),
            ("figure", Type::Figure),
            ("headline", Type::Headline),
            ("body", Type::Body),
            ("callout", Type::Callout),
            ("subhead", Type::Subhead),
            ("label", Type::Label),
            ("caption", Type::Caption),
        ] {
            let (size, line, weight, tracking) = role.metrics();
            let family = match role {
                Type::Display | Type::Lead | Type::Figure => theme::font::DISPLAY,
                _ => theme::font::TEXT,
            };
            styles.insert(
                name.into(),
                json!({
                    "fontSize": size, "lineHeight": line, "fontWeight": weight,
                    "letterSpacing": tracking, "fontFamily": family,
                }),
            );
        }
        Value::Object(styles)
    }
}

/// In-flow faces share the host's sampled light field (or enclosing sheet).
/// The sticky date band instead samples the moving records underneath it.
#[derive(Clone, PartialEq, Props)]
pub struct DesignSurfaceProps {
    pub kind: Prop<String>,
    pub padding: Prop<f32>,
    pub gap: Prop<f32>,
    pub radius: Prop<f32>,
    #[prop(default)]
    pub content: Prop<Option<Slot>>,
}

#[component]
pub fn DesignSurface(props: DesignSurfaceProps) -> impl IntoElement {
    dynamic(move || {
        let face = view()
            .rounded(px(props.radius.get()))
            .p(px(props.padding.get()))
            .gap(px(props.gap.get()));
        let face = match props.kind.get().as_str() {
            "content" => material::glass_card_face(face),
            "control" => material::glass_control_face(face),
            "floating" => material::glass_float_face(face),
            "date" => material::date_band(face),
            _ => face,
        };
        face.children(props.content.get().map(|slot| slot.element()))
    })
}

/// The shared line glyphs can be placed freely in extension layouts.
#[derive(Clone, PartialEq, Props)]
pub struct DesignGlyphProps {
    pub name: Prop<String>,
    pub size: Prop<f32>,
    pub tone: Prop<String>,
}

#[component]
pub fn DesignGlyph(props: DesignGlyphProps) -> impl IntoElement {
    dynamic(move || {
        let glyph = match props.name.get().as_str() {
            "calendar" => Icon::Calendar,
            "plus" => Icon::Plus,
            "search" => Icon::Search,
            "import" => Icon::Receipt,
            "settings" | "filter" => Icon::Sliders,
            "chevron" => Icon::ChevronRight,
            "wallet" => Icon::Wallet,
            "card" => Icon::CreditCard,
            "meal" => Icon::Utensils,
            "scale" => Icon::Scale,
            "chart" => Icon::Chart,
            "clock" => Icon::Watch,
            "sparkle" => Icon::Bolt,
            "send" => Icon::Send,
            "more" => Icon::List,
            "photo" => Icon::Photo,
            "check" => Icon::Check,
            "pencil" => Icon::Pencil,
            "bank" => Icon::Bank,
            _ => return view().into_element(),
        };
        let tint = match props.tone.get().as_str() {
            "muted" => color::MUTED,
            "body" => color::BODY,
            "accent" => color::ACCENT_INK,
            "faint" => color::FAINT,
            "positive" => color::POSITIVE,
            "danger" => color::DANGER,
            "caution" => color::CAUTION,
            "onAction" => color::ON_ACTION,
            "canvas" => color::CANVAS,
            _ => color::INK,
        };
        icon(glyph, props.size.get(), tint).into_element()
    })
}

/// Host notices are placed by the extension's Screen, below its header.
#[derive(Clone, PartialEq, Props)]
pub struct DesignNoticesProps {
    pub today: Prop<bool>,
}

#[component]
pub fn DesignNotices(props: DesignNoticesProps) -> impl IntoElement {
    view()
        .gap_2()
        .child(crate::ui::feedback::offline_notice())
        .child(when(
            move || props.today.get(),
            super::extension_surfaces::foreground_cards,
        ))
}
