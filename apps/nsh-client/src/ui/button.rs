//! Shared press feedback, focus rings and disabled states for native actions.
//!
//! ```ignore
//! Btn::primary().size(Size::Large).icon(Icon::Photo).label(|| "Log a meal".into()).on_press(pick)
//! ```

use std::rc::Rc;

use nsh_base::{ButtonElement, ToggleElement, button, toggle};
use nsh_core::prelude::*;

use super::{
    Typo,
    feedback::spinner,
    icons::{Icon, icon},
    material::control_face,
    theme::{Type, color, material, motion, size},
};

/// What a button means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Variant {
    /// The one commitment of a decision area: the accent.
    #[default]
    Primary,
    /// A tinted control for shortcuts and distinct decisions.
    Tonal,
    /// A quiet alternative to the primary action on the canvas.
    Secondary,
    /// No fill: low-emphasis inline actions.
    Ghost,
    /// Unfilled actions in a card footer. Only navigation has a chevron.
    Inline,
    Link,
    Quiet,
    /// A destructive action.
    Danger,
    /// Frosted glass over a photo.
    Glass,
}

impl Variant {
    fn pressed_fill(self) -> AdaptiveColor {
        let p = super::theme::active();
        match self {
            Variant::Primary => p.action_pressed,
            Variant::Tonal | Variant::Secondary | Variant::Ghost => p.sunken,
            Variant::Inline | Variant::Link | Variant::Quiet => AdaptiveColor::TRANSPARENT,
            Variant::Danger => p.danger_soft.map(|c| c.darken(0.05)),
            Variant::Glass => p.media_scrim.opacity(material::MEDIA_PRESSED_OPACITY),
        }
    }

    fn ink(self) -> AdaptiveColor {
        let p = super::theme::active();
        match self {
            Variant::Primary => p.on_action,
            Variant::Tonal | Variant::Inline | Variant::Link => p.accent_ink,
            Variant::Quiet => p.muted,
            Variant::Secondary | Variant::Ghost => p.ink,
            Variant::Danger => p.danger,
            Variant::Glass => p.on_media,
        }
    }

    fn surface<E: Styled>(self, element: E) -> E {
        match self {
            Variant::Primary => element.bg(color::action),
            Variant::Tonal => element.bg(color::tonal),
            Variant::Secondary => control_face(element),
            Variant::Ghost | Variant::Inline | Variant::Link | Variant::Quiet => {
                element.bg(AdaptiveColor::TRANSPARENT)
            }
            Variant::Danger => element.bg(|| super::theme::active().danger_soft),
            Variant::Glass => super::material::media_face(element),
        }
    }
}

pub(crate) fn press_motion(scale: nsh_core::element::AnimatedValue, down: bool, pressed: f32) {
    if reduce_motion() {
        scale.set(1.0);
    } else {
        scale.spring(if down { pressed } else { 1.0 }, motion::PRESS);
    }
}

/// A small visible circle, with the same target and press feedback in bars and sheets.
pub(super) fn navigation_button(
    diameter: f32,
    label: impl Fn() -> SharedString + 'static,
    press: impl Fn() + 'static,
) -> ButtonElement {
    let scale = animated_value(1.0);
    button()
        .accessibility_label(move || Some(label()))
        .on_press_down(move || press_motion(scale, true, motion::PRESS_SCALE_ICON))
        .on_press_up(move || press_motion(scale, false, motion::PRESS_SCALE_ICON))
        .on_press(press)
        .bind_scale(&scale)
        .size(px(diameter))
        .flex_shrink_0()
        .hit_slop(EdgeInsets::all(px((size::TOUCH - diameter) / 2.0)))
        .items_center()
        .justify_center()
        .rounded_full()
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(|| super::theme::active().surface_2))
        .active(|s| s.bg(|| super::theme::active().sunken))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
}

/// How big a button is: height, padding, text and icon together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    /// Inside rows and cards (the touch target stays 48 pt).
    Small,
    /// Ordinary actions.
    #[default]
    Medium,
    /// A screen's main action.
    Large,
}

impl Size {
    fn height(self) -> f32 {
        match self {
            Size::Small => size::SMALL,
            Size::Medium => size::MEDIUM,
            Size::Large => size::LARGE,
        }
    }

    fn padding(self) -> f32 {
        match self {
            Size::Small => 16.0,
            Size::Medium => 22.0,
            Size::Large => 26.0,
        }
    }

    fn icon(self) -> f32 {
        match self {
            Size::Small => 18.0,
            Size::Medium => 20.0,
            Size::Large => 22.0,
        }
    }

    fn type_(self) -> Type {
        match self {
            Size::Small => Type::Subhead,
            Size::Medium | Size::Large => Type::Headline,
        }
    }
}

type Label = Rc<dyn Fn() -> SharedString>;
type Flag = Rc<dyn Fn() -> bool>;

/// A button being configured; [`Btn::on_press`] makes it.
pub struct Btn {
    variant: Variant,
    size: Size,
    icon: Option<Icon>,
    label: Option<Label>,
    busy: Option<Flag>,
    disabled: Option<Flag>,
}

impl Btn {
    /// A button of `variant`, medium-sized, with no content yet.
    pub fn new(variant: Variant) -> Self {
        Self {
            variant,
            size: Size::Medium,
            icon: None,
            label: None,
            busy: None,
            disabled: None,
        }
    }

    pub fn primary() -> Self {
        Self::new(Variant::Primary)
    }

    pub fn tonal() -> Self {
        Self::new(Variant::Tonal)
    }

    pub fn inline() -> Self {
        Self::new(Variant::Inline).size(Size::Small)
    }

    pub fn link() -> Self {
        Self::new(Variant::Link).size(Size::Small)
    }

    pub fn quiet() -> Self {
        Self::new(Variant::Quiet).size(Size::Small)
    }

    pub fn secondary() -> Self {
        Self::new(Variant::Secondary)
    }

    pub fn ghost() -> Self {
        Self::new(Variant::Ghost)
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Its label, read in a binding (follows the language).
    pub fn label(mut self, label: impl Fn() -> SharedString + 'static) -> Self {
        self.label = Some(Rc::new(label));
        self
    }

    /// Working: a spinner instead of the icon, no presses, same size.
    pub fn busy(mut self, busy: impl Fn() -> bool + 'static) -> Self {
        self.busy = Some(Rc::new(busy));
        self
    }

    pub fn disabled(mut self, disabled: impl Fn() -> bool + 'static) -> Self {
        self.disabled = Some(Rc::new(disabled));
        self
    }

    /// The button, calling `press` when pressed.
    pub fn on_press(self, press: impl Fn() + 'static) -> ButtonElement {
        let primary = self.variant == Variant::Primary;
        self.on_press_silent(move || {
            if primary {
                super::haptics::impact();
            }
            press();
        })
    }

    /// Synchronous saves signal the outcome rather than the tap.
    pub fn on_save(self, save: impl Fn() -> bool + 'static) -> ButtonElement {
        self.on_press_silent(move || super::haptics::outcome(save()))
    }

    /// The handler owns feedback when a confirmation or another step comes first.
    pub(crate) fn on_press_silent(self, press: impl Fn() + 'static) -> ButtonElement {
        let Btn {
            variant,
            size,
            icon: glyph,
            label,
            busy,
            disabled,
        } = self;
        let scale = animated_value(1.0);
        let is_busy = {
            let busy = busy.clone();
            move || busy.as_ref().is_some_and(|busy| busy())
        };
        let is_disabled = move || disabled.as_ref().is_some_and(|disabled| disabled());
        let inactive = {
            let (is_busy, is_disabled) = (is_busy.clone(), is_disabled.clone());
            move || is_busy() || is_disabled()
        };
        // Disabled goes flat and quiet; busy keeps its full look (the
        // spinner says it is working).
        let dim = {
            let is_busy = is_busy.clone();
            move || is_disabled() && !is_busy()
        };
        let tint = {
            let dim = dim.clone();
            move || {
                if dim() && variant == Variant::Primary {
                    color::muted()
                } else if dim() {
                    super::theme::active().faint
                } else {
                    variant.ink()
                }
            }
        };
        let inline = matches!(variant, Variant::Inline | Variant::Link | Variant::Quiet);
        let mut element = button()
            .disabled(inactive)
            .on_press_down(move || {
                press_motion(scale, true, motion::PRESS_SCALE);
            })
            .on_press_up(move || {
                press_motion(scale, false, motion::PRESS_SCALE);
            })
            .on_press(press)
            .bind_scale(&scale)
            .flex_row()
            .items_center()
            .justify_center()
            .gap(px(if size == Size::Small { 6.0 } else { 8.0 }))
            .min_h(px(size.height()))
            .px(px(size.padding()))
            .rounded_full()
            .transition_colors()
            .duration(motion::INSTANT)
            .active(move |s| {
                if inline {
                    s.opacity(0.6)
                } else {
                    s.bg(variant.pressed_fill())
                }
            })
            .hover(move |s| s.bg(variant.pressed_fill()))
            .focus_visible(|s| {
                s.outline(px(2.0))
                    .outline_color(color::ink())
                    .outline_offset(px(2.0))
            });
        element = variant.surface(element);
        if variant == Variant::Primary {
            element = element.bg(move || {
                if dim() {
                    color::accent().opacity(0.09)
                } else {
                    color::action()
                }
            });
        }
        if inline {
            element = element
                .min_h(px(size::TOUCH))
                .min_w(px(size::TOUCH))
                .px_0()
                .gap_1()
                .self_start();
        } else if size == Size::Small {
            let slop = (size::TOUCH - size.height()) / 2.0;
            element = element.hit_slop(EdgeInsets::all(px(slop)));
        }
        let icon_size = size.icon();
        let leading = glyph.map(|glyph| {
            let is_busy = is_busy.clone();
            let tint = tint.clone();
            when(
                move || !is_busy(),
                move || icon(glyph, icon_size, tint.clone()).into_element(),
            )
            .otherwise(move || spinner(icon_size, variant.ink()).into_element())
        });
        let busy_without_icon = glyph.is_none().then(|| {
            when(
                move || busy.as_ref().is_some_and(|busy| busy()),
                move || spinner(icon_size, variant.ink()),
            )
        });
        let trailing =
            (variant == Variant::Link).then(|| icon(Icon::ChevronRight, 14., tint.clone()));
        element
            .child(leading)
            .child(busy_without_icon)
            .child(label.map(move |label| {
                text(move || label())
                    .typo(size.type_())
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tint)
                    .flex_shrink_1()
                    .text_center()
            }))
            .child(trailing)
    }
}

/// An icon-only button: a circle of the touch size, named for screen
/// readers.
pub struct IconBtn {
    icon: Icon,
    variant: Variant,
    label: Label,
    side: f32,
    disabled: Option<Flag>,
}

impl IconBtn {
    /// A quiet (ghost) button showing `icon`, named `label`.
    pub fn new(icon: Icon, label: impl Fn() -> SharedString + 'static) -> Self {
        Self {
            icon,
            variant: Variant::Ghost,
            label: Rc::new(label),
            side: size::TOUCH,
            disabled: None,
        }
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    /// Its diameter, at least the touch size.
    pub fn side(mut self, side: f32) -> Self {
        self.side = side.max(size::TOUCH);
        self
    }

    pub fn disabled(mut self, disabled: impl Fn() -> bool + 'static) -> Self {
        self.disabled = Some(Rc::new(disabled));
        self
    }

    pub fn on_press(self, press: impl Fn() + 'static) -> ButtonElement {
        let IconBtn {
            icon: glyph,
            variant,
            label,
            side,
            disabled,
        } = self;
        let scale = animated_value(1.0);
        let is_disabled = move || disabled.as_ref().is_some_and(|disabled| disabled());
        let ink = variant.ink();
        let icon_tint = {
            let is_disabled = is_disabled.clone();
            move || {
                if variant == Variant::Primary && is_disabled() {
                    color::faint()
                } else {
                    ink
                }
            }
        };
        let mut element = button()
            .disabled(is_disabled.clone())
            .accessibility_label(move || Some(label()))
            .on_press_down(move || {
                press_motion(scale, true, motion::PRESS_SCALE_ICON);
            })
            .on_press_up(move || {
                press_motion(scale, false, motion::PRESS_SCALE_ICON);
            })
            .on_press(move || {
                if matches!(variant, Variant::Primary) {
                    super::haptics::impact();
                }
                press();
            })
            .bind_scale(&scale)
            .size(px(side))
            .items_center()
            .justify_center()
            .rounded_full()
            .transition_colors()
            .duration(motion::INSTANT)
            .hover(move |s| s.bg(variant.pressed_fill()))
            .active(move |s| s.bg(variant.pressed_fill()))
            .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
            .child(icon(
                glyph,
                if side > 48.0 { 24.0 } else { 22.0 },
                icon_tint,
            ));
        element = variant.surface(element);
        if variant == Variant::Primary {
            element.bg(move || {
                if is_disabled() {
                    color::sunken()
                } else {
                    color::action()
                }
            })
        } else {
            element.disabled_style(|s| s.opacity(0.35))
        }
    }
}

/// A compact choice. Only the selected value gets a persistent fill.
pub fn chip(
    label: impl Fn() -> SharedString + 'static,
    selected: impl Fn() -> bool + Copy + 'static,
    press: impl Fn() + 'static,
) -> ToggleElement {
    let scale = animated_value(1.0);
    toggle()
        .pressed(selected)
        .on_press_down(move || {
            press_motion(scale, true, motion::PRESS_SCALE);
        })
        .on_press_up(move || {
            press_motion(scale, false, motion::PRESS_SCALE);
        })
        .on_change(move |_: &bool| {
            if !selected() {
                super::haptics::selection();
            }
            press();
        })
        .bind_scale(&scale)
        .min_w(px(52.0))
        .min_h(px(size::SMALL))
        .px_4()
        .items_center()
        .justify_center()
        .rounded_full()
        .hit_slop(EdgeInsets::all(px((size::TOUCH - size::SMALL) / 2.0)))
        .transition_colors()
        .duration(motion::FAST)
        .hover(|s| s.bg(|| super::theme::active().sunken))
        .active(|s| s.bg(|| super::theme::active().sunken))
        .pressed_style(|s| s.bg(|| super::theme::active().accent_soft))
        .focus_visible(|s| {
            s.outline(px(2.0))
                .outline_color(|| super::theme::active().ink)
        })
        .child(
            text(label)
                .typo(Type::Subhead)
                .font_weight(FontWeight::SEMIBOLD)
                .tabular_nums()
                .text_color(move || {
                    let p = super::theme::active();
                    if selected() { p.accent_ink } else { p.body }
                }),
        )
}

/// One of an open-ended set, such as an account or a suggestion. A soft
/// fill shows what can be pressed before anything is chosen.
pub fn suggestion_chip(
    label: impl Fn() -> SharedString + 'static,
    selected: impl Fn() -> bool + Copy + 'static,
    press: impl Fn() + 'static,
) -> ToggleElement {
    chip(label, selected, press)
        .bg(|| super::theme::active().sunken)
        .pressed_style(|s| s.bg(|| super::theme::active().accent_soft))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    #[component]
    fn Choices() -> impl IntoElement {
        let choice = signal(Some(0));
        view()
            .child(
                nsh_base::toggle_group().flex_row().children(
                    ["First", "Unavailable", "Last"]
                        .into_iter()
                        .enumerate()
                        .map(move |(index, label)| {
                            chip(
                                move || label.into(),
                                move || choice.get() == Some(index),
                                move || {
                                    choice.update(|v| *v = (*v != Some(index)).then_some(index));
                                },
                            )
                            .disabled(index == 1)
                        }),
                ),
            )
            .child(text(move || format!("choice: {:?}", choice.get())))
    }

    #[test]
    fn choice_chips_use_group_navigation_and_allow_clearing_the_pressed_value() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Choices>())).unwrap();
        app.set_environment("keyboard", |env| env.os = nsh_core::platform::Os::Linux)
            .unwrap();
        app.wait_for("text:choice: Some(0)").unwrap();
        app.press_key("tab").unwrap();
        app.press_key("right").unwrap();
        app.wait_for("text:choice: Some(0)").unwrap();
        app.press_key("space").unwrap();
        app.wait_for("text:choice: Some(2)").unwrap();
        assert_eq!(
            app.screen()
                .accessibility_state("role:button[Last]")
                .unwrap()
                .pressed,
            Some(nsh_core::Checked::True)
        );
        app.press("Last").unwrap();
        app.wait_for("text:choice: None").unwrap();
    }
}
