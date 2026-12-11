//! Shared native design primitives for Rust surfaces and extension TSX.
//! Extensions own composition; these components own the optical finish and
//! the icon family, and never act on business data or navigation.

use nsh_core::prelude::*;
use serde_json::{Value, json};

use super::{Icon, Type, Typo, icon, material, radius, theme};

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

    /// Saved built-in color theme ID (tracked across Rust Settings changes).
    pub fn theme(_cx: &mut ModuleCx) -> Memo<String> {
        computed(|| crate::data::settings::theme().id().into())
    }

    /// Resolve adaptive colors once for the active theme and appearance.
    pub fn palette(dark: bool) -> Value {
        let active = crate::data::settings::theme_snapshot();
        let p = theme::palette_for(active);
        let hex = |role: AdaptiveColor| {
            let color = if dark { role.dark } else { role.light };
            format!("#{:08X}", u32::from(color.to_rgb()))
        };
        json!({
            "theme": active.id(),
            "canvas": hex(p.canvas),
            "surface": hex(p.surface),
            "surface2": hex(p.surface_2),
            "ink": hex(p.ink),
            "body": hex(p.body),
            "muted": hex(p.muted),
            "faint": hex(p.faint),
            "line": hex(p.line),
            "lineStrong": hex(p.line_strong),
            "well": hex(p.sunken),
            "danger": hex(p.danger),
            "dangerSoft": hex(p.danger_soft),
            "caution": hex(p.caution),
            "cautionSoft": hex(p.caution_soft),
            "accent": hex(p.accent),
            "accentSoft": hex(p.accent_soft),
            "accentInk": hex(p.accent_ink),
            "action": hex(p.action),
            "actionPressed": hex(p.action_pressed),
            "onAction": hex(p.on_action),
            "positive": hex(p.positive),
            // Market direction follows the mainland convention: red rises, green falls.
            "gain": hex(p.danger),
            "loss": hex(p.positive),
            "scrim": hex(p.scrim),
            "group": hex(p.group),
            "glassTop": hex(p.group),
            "glassBottom": hex(p.group),
            "glassRim": hex(p.glass_rim),
            "timelineTop": hex(p.timeline_top),
            "timelineBottom": hex(p.timeline_bottom),
            "positiveSoft": hex(p.positive_soft),
            "track": hex(p.track),
            "allocation": p.allocation.map(hex),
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
            "settings" => Icon::Gear,
            "filter" => Icon::Sliders,
            "chevron" => Icon::ChevronRight,
            "back" => Icon::ChevronLeft,
            "wallet" => Icon::Wallet,
            "card" => Icon::CreditCard,
            "meal" => Icon::Utensils,
            "scale" => Icon::Scale,
            "chart" => Icon::Chart,
            "clock" => Icon::Watch,
            "sparkle" => Icon::Bolt,
            "send" => Icon::Send,
            "more" => Icon::More,
            "photo" => Icon::Photo,
            "check" => Icon::Check,
            "pencil" => Icon::Pencil,
            "bank" => Icon::Bank,
            _ => return view().into_element(),
        };
        let p = theme::active();
        let tint = match props.tone.get().as_str() {
            "muted" => p.muted,
            "body" => p.body,
            "accent" => p.accent_ink,
            "faint" => p.faint,
            "positive" => p.positive,
            "danger" => p.danger,
            "caution" => p.caution,
            "onAction" => p.on_action,
            "canvas" => p.canvas,
            _ => p.ink,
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

/// A date field for extension forms: the trigger shows the localized day and
/// opens the app's one native date sheet (Today/Yesterday, record limits,
/// keyboard calendar). `immediate` is for choosing which day to look at;
/// leave it off for a date that is saved, which keeps explicit confirmation.
#[derive(Clone, PartialEq, Props)]
pub struct DesignDateFieldProps {
    /// The ISO day shown and selected (`"2026-11-24"`); empty for none.
    pub value: Prop<String>,
    /// What the field is: its accessible name and the sheet's title.
    pub label: Prop<String>,
    /// The first choosable ISO day, if any.
    pub earliest: Prop<Option<String>>,
    /// The last choosable ISO day, if any.
    pub latest: Prop<Option<String>>,
    /// Future days cannot be chosen.
    pub no_future: Prop<bool>,
    /// Pressing a day chooses it at once; the sheet has no confirmation.
    pub immediate: Prop<bool>,
}

/// The events of a [`DesignDateField`].
#[derive(Debug, Clone, PartialEq, Event)]
pub enum DesignDateFieldEvent {
    /// The owner chose an ISO day.
    #[args(value)]
    Change(String),
}

#[component]
pub fn DesignDateField(
    props: DesignDateFieldProps,
    cx: Scope<DesignDateFieldEvent>,
) -> impl IntoElement {
    use super::date_picker::{Limits, Picker, sheet};
    use crate::domain::meal::Day;
    let day = |text: Option<String>| text.and_then(|text| text.parse::<Day>().ok());
    let open = signal(false);
    let state = Picker::new(
        day(Some(props.value.get_untracked())),
        crate::data::clock::today(),
    );
    let choose = move || {
        state.reset(
            day(Some(props.value.get_untracked())),
            crate::data::clock::today(),
        );
        open.set(true);
    };
    let shown = move || {
        day(Some(props.value.get()))
            .map(|day| crate::i18n::s().short_date(day))
            .unwrap_or_default()
    };
    view()
        .child(
            nsh_base::button()
                .accessibility_label(move || Some(props.label.get().into()))
                .on_press(choose)
                .flex_row()
                .items_center()
                .gap_2()
                .min_h(px(48.0))
                .px_4()
                .rounded(px(radius::FIELD))
                .bg(theme::color::sunken())
                .active(|s| s.opacity(0.72))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(theme::color::ink()))
                .child(
                    text(shown)
                        .flex_1()
                        .min_w(px(0.0))
                        .number_of_lines(1)
                        .typo(Type::Body)
                        .tabular_nums()
                        .text_color(theme::color::ink()),
                )
                .child(icon(Icon::Calendar, 18.0, theme::color::muted())),
        )
        .child(dynamic(move || {
            let limits = Limits {
                earliest: day(props.earliest.get()),
                latest: day(props.latest.get()),
                no_future: props.no_future.get(),
                quick: true,
                immediate: props.immediate.get(),
                ..Default::default()
            };
            sheet(
                open,
                move || props.label.get().into(),
                state,
                limits,
                None,
                move |day| cx.emit(DesignDateFieldEvent::Change(day.to_string())),
            )
            .into_element()
        }))
}
