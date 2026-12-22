//! Shared native design primitives for Rust surfaces and extension TSX.
//! Extensions own composition; these components own the optical finish and
//! the icon family, and never act on business data or navigation.

use nsh_core::prelude::*;
use serde_json::{Value, json};

use crate::features::settings::preferences::{self as settings, VisualEffects};

use super::{Icon, Type, Typo, icon, material, radius, theme};

fn style_key(theme: settings::Theme, effects: VisualEffects) -> String {
    format!("{}:{effects:?}", theme.id())
}

/// Theme roles shared by every native and extension surface.
#[module]
pub struct Design;

#[module]
impl Design {
    /// Saved app appearance, including changes made from Rust Settings. The
    /// mixed root applies it to NSH's script environment as well as the host.
    pub fn appearance(_cx: &mut ModuleCx) -> Memo<String> {
        computed(
            || match crate::features::settings::preferences::appearance() {
                crate::features::settings::preferences::Appearance::System => "system".into(),
                crate::features::settings::preferences::Appearance::Light => "light".into(),
                crate::features::settings::preferences::Appearance::Dark => "dark".into(),
            },
        )
    }

    /// Saved built-in color theme ID (tracked across Rust Settings changes).
    pub fn theme(_cx: &mut ModuleCx) -> Memo<String> {
        computed(|| crate::features::settings::preferences::theme().id().into())
    }

    /// The SDK caches both colors and material styles, not just the theme ID.
    pub fn palette_key(_cx: &mut ModuleCx) -> Memo<String> {
        computed(|| settings::with(|s| style_key(s.theme, s.visual_effects)))
    }

    /// Whether content has scrolled under a main tab's pinned header.
    pub fn reading(tab: String, _cx: &mut ModuleCx) -> Memo<bool> {
        use crate::shell::nav::{self, Tab};
        let tab = match tab.as_str() {
            "today" => Some(Tab::Today),
            "records" => Some(Tab::Records),
            "assets" => Some(Tab::Assets),
            "review" => Some(Tab::Review),
            _ => None,
        };
        computed(move || tab.is_some_and(nav::compact_heading))
    }

    /// A discrete drag boundary. Host and signed pages share the motor limit.
    pub fn detent(_cx: &mut ModuleCx) {
        super::haptics::detent();
    }

    /// Bottom area occupied by the floating dock on the four main pages.
    pub fn dock_clearance(_cx: &mut ModuleCx) -> f32 {
        if crate::shell::nav::open().is_empty() {
            crate::shell::home::dock_top_inset() + crate::shell::dock::CONTENT_CLEARANCE
        } else {
            0.0
        }
    }

    /// Resolve adaptive colors once for the active theme and appearance.
    pub fn palette(dark: bool) -> Value {
        let (active, effects, api) = settings::style_snapshot();
        let p = theme::palette_for(active);
        let hex = |role: AdaptiveColor| {
            let color = if dark { role.dark } else { role.light };
            format!("#{:08X}", u32::from(color.to_rgb()))
        };
        json!({
            "theme": active.id(),
            "paletteKey": style_key(active, effects),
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
            "gain": hex(theme::market::GAIN),
            "moneyMark": hex(theme::journal::MONEY),
            "mealMark": hex(theme::journal::MEAL),
            "bodyMark": hex(theme::journal::BODY),
            "eventMark": hex(theme::journal::EVENT),
            "loss": hex(theme::market::LOSS),
            "scrim": hex(p.scrim),
            "group": hex(p.panel(effects)),
            "glass": material::styles(p, effects, api, hex),
            "lens": hex(p.lens()),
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
            ("report", Type::Report),
            ("lead", Type::Lead),
            ("largeTitle", Type::LargeTitle),
            ("title", Type::Title),
            ("figure", Type::Figure),
            ("headline", Type::Headline),
            ("amount", Type::Amount),
            ("body", Type::Body),
            ("callout", Type::Callout),
            ("subhead", Type::Subhead),
            ("label", Type::Label),
            ("caption", Type::Caption),
        ] {
            let (size, line, weight, tracking) = role.metrics();
            let family = match role {
                Type::Display | Type::Report | Type::Lead | Type::Figure => theme::font::DISPLAY,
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

/// Shared native faces for extension content, controls and overlays.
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
            "content" | "control" => material::card_face(face),
            "floating" => material::floating(face),
            "date" => material::date_band(face),
            _ => face,
        };
        face.children(props.content.get().map(|slot| slot.element()))
    })
}

/// Loading state for an extension page or inline contribution.
#[derive(Clone, PartialEq, Props)]
pub struct DesignPendingProps {
    /// Empty for embedded contributions and pushed features.
    pub tab: Prop<String>,
    /// Localized progress announcement.
    pub label: Prop<String>,
}

/// Match the SDK header while a cold tab links. Only slow imports need a
/// progress indicator. Keep the first group in the same column as the result.
#[component]
pub fn DesignPending(props: DesignPendingProps) -> impl IntoElement {
    use crate::i18n::s;
    dynamic(move || {
        let title: fn() -> &'static str = match props.tab.get().as_str() {
            "today" => || s().today,
            "records" => || s().records,
            "assets" => || s().assets,
            "review" => || s().review,
            _ => {
                return view()
                    .p_4()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(super::feedback::spinner(16.0, theme::color::accent()))
                    .child(
                        text(move || props.label.get())
                            .typo(Type::Subhead)
                            .text_color(theme::color::muted()),
                    );
            }
        };
        let records = props.tab.get() == "records";
        view()
            .pt(px(4.0))
            .px(px(theme::space::GUTTER))
            .child(
                view()
                    .min_h(px(theme::size::TOUCH))
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(title)
                            .flex_1()
                            .typo(Type::LargeTitle)
                            .text_color(theme::color::ink),
                    )
                    .child(when(
                        move || !props.label.get().is_empty(),
                        move || {
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    text(move || props.label.get())
                                        .typo(Type::Subhead)
                                        .text_color(theme::color::muted()),
                                )
                                .child(super::feedback::spinner(18.0, theme::color::accent()))
                        },
                    )),
            )
            // Module linking can occupy the script thread before a delayed
            // progress label runs. Paint geometry with the first native frame.
            .child(tab_placeholder(records))
    })
}

fn tab_placeholder(records: bool) -> impl IntoElement {
    let bars = if records {
        [(0.76, 26.0), (0.58, 26.0), (0.86, 26.0)]
    } else {
        [(0.32, 12.0), (0.64, 30.0), (0.48, 12.0)]
    };
    let bar = |fraction, height| {
        view()
            .w(relative(fraction))
            .h(px(height))
            .rounded_full()
            .bg(theme::color::line().opacity(0.65))
    };
    view()
        .mt_3()
        .gap_3()
        .accessibility_elements_hidden(true)
        .child(records.then(|| bar(1.0, 38.0)))
        .child(
            (if records {
                view().py_4()
            } else {
                super::surface::card().mx(px(-8.0)).p_4()
            })
            .gap(px(14.0))
            .children(bars.map(|(width, height)| bar(width, height))),
        )
}

/// A tab title follows the reading position of the active pane.
#[derive(Clone, PartialEq, Props)]
pub struct DesignTitleProps {
    /// Localized page title.
    pub title: Prop<String>,
    /// Compact the title while scrolling a pinned header.
    pub pinned: Prop<bool>,
}

/// The SDK owns the surrounding date, toolbar and sticky layout.
#[component]
pub fn DesignTitle(props: DesignTitleProps) -> impl IntoElement {
    use crate::shell::nav;
    let heading = text(move || props.title.get())
        .role(AccessibilityRole::Header)
        .text_color(theme::color::ink)
        .number_of_lines(1)
        .shrink_to_fit(0.75);
    super::toolbar::reading_title(heading, move || {
        let tab = props.pinned.get().then(nav::tab);
        (tab, tab.is_some_and(nav::compact_heading))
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
            "eye" => Icon::Eye,
            "eye-off" => Icon::EyeOff,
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
            "bell" => Icon::Bell,
            "clock" => Icon::Watch,
            "sparkle" => Icon::Bolt,
            "send" => Icon::Send,
            "info" => Icon::Info,
            "close" => Icon::Close,
            "more" => Icon::More,
            "photo" => Icon::Photo,
            "check" => Icon::Check,
            "pencil" => Icon::Pencil,
            "trash" => Icon::Trash,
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
    use super::date_picker::{Limits, field};
    field(
        move || props.label.get().into(),
        move || props.value.get().parse().ok(),
        move || Limits {
            earliest: props.earliest.get().and_then(|v| v.parse().ok()),
            latest: props.latest.get().and_then(|v| v.parse().ok()),
            no_future: props.no_future.get(),
            quick: true,
            immediate: props.immediate.get(),
            ..Default::default()
        },
        move |day| cx.emit(DesignDateFieldEvent::Change(day.to_string())),
    )
}
