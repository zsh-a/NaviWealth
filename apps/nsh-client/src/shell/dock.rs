//! Four labeled tabs share a sliding selection and a separate Personal Agent action.
//! A drag previews its destination; ordinary taps and keyboard selection stay native.

use nsh_base::{tab, tabs};
use nsh_core::{
    PanActivation, TransformKind,
    element::{AnimatedValue, ElementRef, Spring},
    prelude::*,
};

use crate::{
    i18n::s,
    shell::{nav, nav::Tab},
    ui::{Icon, Type, Typo, button::press_motion, icon, material, motion, theme::color},
};

/// Preserve the 48 pt target and leave room for scaled labels.
pub(crate) fn bar_height() -> f32 {
    56.0 + (font_scale() - 1.0).max(0.0) * 18.0
}
/// Clear reading space between the final row and the raised surface.
pub(crate) const CONTENT_CLEARANCE: f32 = 16.0;
const ACTION_SIDE: f32 = 52.0;
const ICON_SIDE: f32 = 19.0;
fn gutter() -> f32 {
    if window().width.0 < 360.0 || font_scale() > 1.15 {
        10.0
    } else {
        16.0
    }
}
/// The bar's padding around the lens.
const PAD: f32 = 4.0;
/// How far the lens stands in from the tab it marks.
const LENS_INSET: f32 = 2.0;
/// How far the lens grows under the finger.
const LENS_LIFT: f32 = 1.04;
fn slot_width(width: f32) -> f32 {
    (width - 2.0 * PAD).max(1.0) / Tab::ALL.len() as f32
}

// The finger locates the centre, but neither end of the lens can leave the track.
fn lens_offset(x: f32, width: f32) -> f32 {
    let slot = slot_width(width);
    (x - PAD - slot * 0.5).clamp(0.0, slot * (Tab::ALL.len() - 1) as f32)
}

pub(crate) fn tab_name(tab: Tab) -> &'static str {
    match tab {
        Tab::Today => s().today,
        Tab::Records => s().records,
        Tab::Review => s().review,
        Tab::Assets => s().assets,
    }
}

/// A tab's place in the dock.
pub(crate) fn tab_index(tab: Tab) -> usize {
    Tab::ALL
        .iter()
        .position(|known| *known == tab)
        .unwrap_or_default()
}

/// The tab under `x` points from the bar's leading edge, `width` wide.
fn tab_at(x: f32, width: f32) -> Tab {
    let slot = ((x - PAD) / slot_width(width)).floor();
    Tab::ALL[slot.clamp(0.0, (Tab::ALL.len() - 1) as f32) as usize]
}

pub(crate) fn dock() -> impl IntoElement {
    let origin = element_ref();
    // The tab a finger is on, while one is down on the bar.
    let pressed: Signal<Option<Tab>> = signal(None);
    let lens_tab = move || pressed.get().unwrap_or_else(nav::tab);
    let bar_width = signal(0.0_f32);
    let offset = animated_value(0.0);
    let travel = Spring::new(motion::LENS).damping_ratio(0.94);
    // While held, only the gesture writes the transform. On release (including
    // cancellation) settle at the selected tab, also covering keyboard navigation.
    effect(move || {
        let width = bar_width.get();
        let instant = reduce_motion();
        if width > 0.0 && pressed.get().is_none() {
            let target = slot_width(width) * tab_index(nav::tab()) as f32;
            if instant {
                offset.set(target);
            } else {
                offset.spring(target, travel);
            }
        }
    });
    let stretch = animated_value(0.0);
    // Android can dispatch the starting tab's press in the same frame as
    // release when the pan stops just inside its neighbour. Consume it once.
    let releasing = stored(false);
    let tick = crate::ui::haptics::detent;
    let scrub = move |event: &ResponderEvent| {
        let width = bar_width.get_untracked();
        // Page coordinates include the outer gutter, not the track padding.
        let x = event.page.x.0 - untracked(gutter);
        let under = tab_at(x, width);
        let previous = pressed.get_untracked();
        let instant = untracked(reduce_motion);
        if !instant {
            offset.set(lens_offset(x, width));
        }
        if previous != Some(under) {
            if instant {
                offset.set(slot_width(width) * tab_index(under) as f32);
            }
            if previous.unwrap_or_else(nav::tab) != under {
                tick();
                if !instant {
                    stretch.spring(
                        0.0,
                        Spring {
                            velocity: Some((event.gesture.vx.abs() / 260.0).min(4.6)),
                            ..motion::PRESS
                        },
                    );
                }
            }
            pressed.set(Some(under));
        }
    };
    view()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .z_index(10)
        .test_id("floating-dock")
        .pointer_events(PointerEvents::BoxNone)
        .child(
            view()
                .px(|| px(gutter()))
                .pb(move || px(safe_area().bottom.0 + crate::shell::home::DOCK_GAP))
                .flex_row()
                .items_center()
                .pointer_events(PointerEvents::BoxNone)
                .gap(px(10.0))
                .child(
                    // Claim only a horizontal pan. The child press must not
                    // reselect its starting tab when a short drag ends.
                    view()
                        .flex_1()
                        .on_layout(move |b: &Bounds<Points>| {
                            if bar_width.get_untracked() != b.size.width.0 {
                                bar_width.set(b.size.width.0);
                            }
                        })
                        .claim_touches(TouchClaim::on_pan(PanActivation::horizontal(
                            px(7.0),
                            px(8.0),
                        )))
                        .on_responder_grant(scrub)
                        .on_responder_move(scrub)
                        .on_responder_release(move |event: &ResponderEvent| {
                            scrub(event);
                            releasing.replace(true);
                            spawn(async move {
                                next_frame().await;
                                releasing.replace(false);
                            });
                            if let Some(chosen) =
                                pressed.get_untracked().filter(|t| *t != nav::tab())
                            {
                                nav::select(chosen);
                            }
                            pressed.set(None);
                        })
                        .on_responder_terminate(move |_: &ResponderEvent| pressed.set(None))
                        .child(
                            tabs()
                                .flex_row()
                                .h(|| px(bar_height()))
                                .p(px(PAD))
                                .test_id("floating-dock-bar")
                                .style_with(material::dock_face)
                                .children(lens(origin, pressed, offset, stretch))
                                .children(Tab::ALL.into_iter().map(|tab_of| {
                                    tab_item(
                                        tab_of,
                                        (tab_of == Tab::ALL[0]).then_some(origin),
                                        lens_tab,
                                        move || {
                                            releasing.get() || pressed.get_untracked().is_some()
                                        },
                                    )
                                })),
                        ),
                )
                .child({
                    let has_drafts = || !crate::features::capture::workflow::all().is_empty();
                    view()
                        .relative()
                        .child(assistant_button())
                        .child(when(has_drafts, || {
                            view()
                                .absolute()
                                .top(px(8.0))
                                .right(px(8.0))
                                .size(px(9.0))
                                .rounded_full()
                                .bg(|| crate::ui::theme::active().accent)
                                .border(px(1.5))
                                .border_color(|| crate::ui::theme::active().surface)
                                .pointer_events(PointerEvents::None)
                                .accessibility_elements_hidden(true)
                        }))
                        .into_element()
                }),
        )
}

/// One gesture, one destination. A long press can be followed by a native
/// press on release; the photo route already owns the composer by then.
fn assistant_button() -> impl IntoElement {
    use crate::features::assistant::ui::{Opening, open_to, title};
    let scale = animated_value(1.0);
    let open = |opening| {
        if nav::open().is_empty() {
            crate::ui::haptics::impact();
            open_to(opening);
        }
    };
    let tint = || crate::ui::theme::active().on_accent();
    view()
        .test_id("floating-dock-agent")
        .role(AccessibilityRole::Button)
        .label(title)
        .hint(|| crate::i18n::catalog::copy("Hold to add photos", "长按添加照片"))
        .on_press_down(move || press_motion(scale, true, motion::PRESS_SCALE_ICON))
        .on_press_up(move || press_motion(scale, false, motion::PRESS_SCALE_ICON))
        .on_long_press(move || open(Opening::Photos))
        .on_press(move || open(Opening::Type))
        .bind_scale(&scale)
        .size(px(ACTION_SIDE))
        .items_center()
        .justify_center()
        .rounded_full()
        .style_with(material::dock_action)
        .active(|s| s.bg(color::accent_ink))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
        .child(
            view()
                .size(px(26.0))
                .child(view().absolute().left(px(0.0)).bottom(px(0.0)).child(icon(
                    Icon::AssistantStar,
                    23.0,
                    tint,
                )))
                .child(
                    view()
                        .absolute()
                        .right(px(0.0))
                        .top(px(0.0))
                        .transition_opacity()
                        .duration(motion::REFLOW)
                        .opacity(|| {
                            if !reduce_motion() && crate::features::assistant::busy() {
                                0.55_f32
                            } else {
                                1.0
                            }
                        })
                        .child(icon(Icon::AssistantStar, 8.0, tint)),
                ),
        )
}

/// The selected tab follows a drag without scaling text or shifting its baseline.
fn lens(
    origin: ElementRef,
    pressed: Signal<Option<Tab>>,
    offset: AnimatedValue,
    stretch: AnimatedValue,
) -> [View; 2] {
    // Only the optical layer moves. Hit areas and label baselines stay fixed.
    let lift = animated_value(0.0);
    let down = computed(move || pressed.get().is_some());
    effect(move || {
        if reduce_motion() {
            lift.set(0.0);
            stretch.set(0.0);
        } else {
            lift.spring(if down.get() { 1.0 } else { 0.0 }, motion::PRESS);
        }
    });
    let grow = lift.interpolate(&[0.0, 1.0], &[1.0, LENS_LIFT]);
    let layer = move || {
        view()
            .absolute()
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true)
            // A single measured slot supplies the width. Crossing a label never
            // retargets layout or starts a second animation under the finger.
            // Only the native side knows it, so a nested layer would be empty.
            .follow(move || Some(origin))
            .top(px(PAD + LENS_INSET))
            .bottom(px(PAD + LENS_INSET))
            .bind_translate_x(&offset)
            .bind_transform(TransformKind::ScaleX, &grow.add(&stretch))
            .bind_transform(TransformKind::ScaleY, &grow.sub(&stretch.mul(0.35)))
            .bind_translate_y(&lift.interpolate(&[0.0, 1.0], &[0.0, -1.0]))
    };
    [
        layer()
            .test_id("floating-dock-lens")
            .style_with(material::dock_lens),
        // Glass belongs to the gesture: it fades in with the lift.
        layer()
            .style_with(material::dock_lens_lifted)
            .bind_opacity(&lift),
    ]
}

fn tab_item(
    tab_of: Tab,
    target: Option<ElementRef>,
    lens_tab: impl Fn() -> Tab + Copy + 'static,
    dragging: impl Fn() -> bool + 'static,
) -> impl IntoElement {
    let chosen = move || nav::tab() == tab_of;
    // The lens and its label share the same selection role as in-page tabs.
    let highlighted = computed(move || lens_tab() == tab_of);
    let tint = move || {
        let p = crate::ui::theme::active();
        if highlighted.get() {
            p.accent_ink
        } else {
            p.on_glass_muted
        }
    };
    let (outline, filled) = match tab_of {
        Tab::Today => (Icon::TabToday, Icon::TabTodayFilled),
        Tab::Records => (Icon::TabRecords, Icon::TabRecordsFilled),
        Tab::Review => (Icon::TabReview, Icon::TabReviewFilled),
        Tab::Assets => (Icon::TabAssets, Icon::TabAssetsFilled),
    };
    // Both glyphs stay mounted, so a crossing fades instead of swapping.
    let glyph = move |glyph: Icon, when_chosen: bool| {
        view()
            .absolute()
            .inset_0()
            .transition_opacity()
            .duration(motion::FAST)
            .opacity(move || {
                if highlighted.get() == when_chosen {
                    1.0_f32
                } else {
                    0.0
                }
            })
            .child(icon(glyph, ICON_SIDE, tint))
    };
    tab()
        .selected(chosen)
        .on_press(move |_: &()| {
            if dragging() {
                return;
            }
            crate::ui::haptics::selection();
            if chosen() {
                nav::retap(tab_of);
            } else {
                nav::select(tab_of);
            }
        })
        .accessibility_label(move || Some(tab_name(tab_of).into()))
        .flex_1()
        .h(|| px(bar_height() - 2.0 * PAD))
        .rounded_full()
        // The lens's target, a little narrower than the tab.
        .child(target.map(|target| {
            view()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(LENS_INSET))
                .right(px(LENS_INSET))
                .element_ref(&target)
        }))
        .child(
            view()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(2.0))
                .child(
                    view()
                        .size(px(ICON_SIDE))
                        .child(glyph(outline, false))
                        .child(glyph(filled, true)),
                )
                .child(
                    text(move || tab_name(tab_of))
                        .typo(Type::Caption)
                        .text_size(px(12.0))
                        .number_of_lines(1)
                        .shrink_to_fit(0.7)
                        .text_center()
                        .max_w(relative(1.0))
                        .font_weight(FontWeight::MEDIUM)
                        .style_when(
                            move || highlighted.get(),
                            |s| s.font_weight(FontWeight::SEMIBOLD),
                        )
                        .text_color(tint),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_touch_maps_to_the_tab_under_it_and_clamps_at_the_ends() {
        let width = 280.0;
        assert_eq!(tab_at(-20.0, width), Tab::Today);
        assert_eq!(tab_at(10.0, width), Tab::Today);
        assert_eq!(tab_at(100.0, width), Tab::Records);
        assert_eq!(tab_at(170.0, width), Tab::Assets);
        assert_eq!(tab_at(270.0, width), Tab::Review);
        assert_eq!(tab_at(400.0, width), Tab::Review);
    }

    #[test]
    fn lens_tracks_the_finger_across_boundaries_and_stays_in_the_bar() {
        let width = 280.0; // 68 pt slots, starting at 4
        assert_eq!(lens_offset(-10.0, width), 0.0);
        assert_eq!(lens_offset(71.0, width), 33.0);
        assert_eq!(lens_offset(73.0, width), 35.0);
        assert_eq!(lens_offset(174.0, width), 136.0);
        assert_eq!(lens_offset(300.0, width), 204.0);
    }
}
