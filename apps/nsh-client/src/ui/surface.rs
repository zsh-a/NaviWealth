//! Shared page background, grouped surfaces, interactive rows and headings.

use nsh_base::{ButtonElement, button};
use nsh_core::{TransformKind, prelude::*};

use super::{
    Typo,
    icons::{Icon, icon},
    theme::{Type, motion, radius, space},
};

/// Keep the wash fixed under the scrolling page and match pinned headers.
pub fn viewport() -> View {
    view()
        .flex_1()
        .bg_linear_to_b()
        .gradient_from(|| super::theme::active().accent_soft)
        .gradient_from_position(percentage(0.14))
        .gradient_via(|| super::theme::active().canvas)
        .gradient_via_position(percentage(0.68))
        .gradient_to(|| {
            let p = super::theme::active();
            AdaptiveColor {
                light: p.surface_2.light,
                dark: p.canvas.dark,
            }
        })
}

/// Keep the first tap on a control actionable while an editor has focus.
/// Tapping the background or dragging still dismisses the software keyboard.
pub fn form_scroll() -> Scroll {
    scroll()
        .keyboard_taps(KeyboardTaps::Handled)
        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag)
}

/// A hairline's thickness.
pub const HAIRLINE: f32 = 0.5;

/// A distinct object, such as a draft in a conversation.
pub fn card() -> View {
    super::material::card_face(
        view()
            .rounded(px(radius::CARD))
            .border_curve(BorderCurve::Continuous),
    )
}

/// One face around related controls, never one face per setting. The inset
/// keeps a full 20 pt rail for compact rows on small screens.
pub fn group() -> View {
    card()
        .mx(px(-8.0))
        .px(px(12.0))
        .py(px(4.0))
        .overflow_hidden()
}

/// A hairline between rows, with the same inset at both edges.
pub fn hairline(inset: f32) -> View {
    // Subpixel layout can round every other separator down to zero at 1×.
    view()
        .h(|| px(HAIRLINE.max(pixel_ratio().recip())))
        .flex_shrink_0()
        .mx(px(inset))
        .bg(|| super::theme::active().line)
}

/// A hairline with independent leading and trailing insets (for aligning
/// row dividers to icon-prefixed titles).
pub fn inset_hairline(left: f32, right: f32) -> View {
    view()
        .h(|| px(HAIRLINE.max(pixel_ratio().recip())))
        .flex_shrink_0()
        .ml(px(left))
        .mr(px(right))
        .bg(|| super::theme::active().line)
}

/// A section's title, a header for screen readers, with an optional
/// trailing element on the same line.
pub fn section_header(
    title: impl IntoReactive<SharedString>,
    trailing: Option<AnyElement>,
) -> View {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .min_h(px(36.0))
        .gap_3()
        .child(
            text(title)
                .typo(Type::Headline)
                .text_color(|| super::theme::active().ink)
                .role(AccessibilityRole::Header),
        )
        .child(trailing)
}

/// A pressable row inside a card: it fills the card's width and darkens
/// while pressed.
pub fn row_button(press: impl Fn() + 'static) -> ButtonElement {
    button()
        .on_press(press)
        .flex_row()
        .items_center()
        .gap_3()
        .min_h(px(56.0))
        .px(px(space::CARD))
        .py_2()
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(|| super::theme::active().surface_2))
        .active(|s| s.bg(|| super::theme::active().sunken))
        .focus_visible(|s| s.bg(|| super::theme::active().surface_2))
}

/// A row that shows or hides the content under it; its chevron turns as
/// it opens.
pub fn disclosure(open: Signal<bool>, label: impl Fn() -> SharedString + 'static) -> ButtonElement {
    button()
        .on_press(move || open.update(|open| *open = !*open))
        .flex_row()
        .items_center()
        .justify_between()
        .min_h(px(48.0))
        .rounded(px(radius::BADGE))
        .focus_visible(|s| {
            s.outline(px(2.0))
                .outline_color(|| super::theme::active().ink)
        })
        .active(|s| s.opacity(0.7))
        .child(
            text(label)
                .typo(Type::Headline)
                .text_color(|| super::theme::active().ink),
        )
        .child(disclosure_chevron(open))
}

/// The native clip stays mounted through the exit. Fade its contents before
/// the remaining space closes, without remounting edits or losing focus.
pub fn reveal(
    open: Signal<bool>,
    content: impl IntoElement,
    trigger: impl IntoElement,
) -> impl IntoElement {
    let opacity = animated_value(if open.get_untracked() { 1.0 } else { 0.0 });
    effect(move || {
        let shown = open.get();
        let target = if shown { 1.0 } else { 0.0 };
        if reduce_motion() {
            opacity.set(target);
        } else {
            opacity.timing(
                target,
                if shown { motion::REFLOW } else { motion::FAST },
                motion::SETTLE,
            );
        }
    });
    nsh_base::collapsible()
        .reveal_spring(Some(Spring::new(motion::REVEAL)))
        .open(move || open.get())
        .reveal(true)
        .content(view().bind_opacity(&opacity).child(content))
        .child(trigger)
}

pub fn disclosure_chevron(open: Signal<bool>) -> impl IntoElement {
    let angle = animated_value(if untracked(|| open.get()) {
        std::f32::consts::PI
    } else {
        0.0
    });
    effect(move || {
        let target = if open.get() {
            std::f32::consts::PI
        } else {
            0.0
        };
        if untracked(reduce_motion) {
            angle.set(target);
        } else {
            angle.timing(target, motion::FAST, motion::SETTLE);
        }
    });
    view()
        .bind_transform(TransformKind::Rotate, &angle)
        .child(icon(Icon::ChevronDown, 18.0, || {
            super::theme::active().muted
        }))
}

/// A quiet label above a group of settings.
pub fn group_label(title: impl IntoReactive<SharedString>) -> impl IntoElement {
    text(title)
        .typo(Type::Subhead)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(|| super::theme::active().muted)
        .role(AccessibilityRole::Header)
}

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, sync::mpsc, time::Duration};

    use nsh_core::MountItem;
    use nsh_engine::EngineConfig;

    use crate::ui::{Btn, IconBtn, Variant, material, toolbar::ToolbarIcon};

    use super::*;

    #[component]
    fn MaterialFixture() -> impl IntoElement {
        viewport()
            .children((0..12).map(|_| {
                card().child(card().child(Btn::tonal().label(|| "Action".into()).on_press(|| {})))
            }))
            .child(ToolbarIcon::new(Icon::ChevronLeft, || "Back".into()).on_press(|| {}))
            // These surfaces intentionally intersect moving or unrelated
            // foreground content, unlike the cards above.
            .child(material::date_band(view().h(px(32.0))))
            .child(material::floating(view().h(px(32.0))))
            .child(material::dock_face(view().h(px(56.0))).child(material::dock_lens(view())))
            .child(material::dock_action(view().size(px(52.0))))
            .child(
                IconBtn::new(Icon::ChevronLeft, || "Photo".into())
                    .variant(Variant::Glass)
                    .on_press(|| {}),
            )
    }

    #[test]
    fn only_overlapping_controls_sample_the_backdrop() {
        let (engine, batches) =
            nsh_testing::start(EngineConfig::new(nsh_testing::windowed_root::<
                MaterialFixture,
            >()))
            .unwrap();
        let (done, settled) = mpsc::channel();
        engine.control().flush(move |_| done.send(()).unwrap());
        settled.recv_timeout(Duration::from_secs(5)).unwrap();
        let mut samples = HashSet::new();
        for item in batches.try_iter().flat_map(|batch| batch.items) {
            match item {
                MountItem::ViewStyle { id, style } => {
                    if style
                        .effects
                        .as_ref()
                        .is_some_and(|e| !e.backdrop_filters.is_empty())
                    {
                        samples.insert(id);
                    } else {
                        samples.remove(&id);
                    }
                }
                MountItem::Delete { id } => {
                    samples.remove(&id);
                }
                _ => {}
            }
        }
        // Only the composer, dock and photo control sample their surroundings.
        assert_eq!(samples.len(), 3);
    }
}
