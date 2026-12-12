//! Four labeled tabs share a sliding glass lens and a separate writing action.
//! A drag previews its destination; ordinary taps and keyboard selection stay native.

use nsh_base::{tab, tabs};
use nsh_core::{
    Haptic, TouchEvent, TouchPhase, TransformKind,
    element::{AnimatedValue, ElementRef, LayoutTransition, Spring},
    input::VelocityTracker,
    prelude::*,
};

use crate::{
    i18n::s,
    shell::{nav, nav::Tab},
    ui::{Icon, IconBtn, Type, Typo, Variant, icon, material, motion},
};

/// Preserve the 48 pt target and leave room for scaled labels.
pub(crate) fn bar_height() -> f32 {
    56.0 + (font_scale() - 1.0).max(0.0) * 18.0
}
/// Clear reading space between the final row and the raised surface.
pub(crate) const CONTENT_CLEARANCE: f32 = 16.0;
const ACTION_SIDE: f32 = 52.0;
fn gutter() -> f32 {
    if window().width.0 < 360.0 || font_scale() > 1.15 {
        10.0
    } else {
        16.0
    }
}
/// The bar's padding around the lens.
const PAD: f32 = 4.0;
fn travel() -> LayoutTransition {
    LayoutTransition::spring(Spring::new(510.0).damping_ratio(0.89))
}

/// Each mounted tab retains its own scroll reading. A hidden pane finishing
/// a programmatic scroll must not move the active tab's dock or light field.
#[derive(Clone, Copy, Default, PartialEq)]
struct ScrollOffsets([f32; 4]);

pub(crate) fn scroll_offset(tab: Tab) -> f32 {
    global::<ScrollOffsets>().get().0[tab_index(tab)]
}

/// A tab scroll's handler: records the pane's reading position. The dock
/// keeps its size and labels while reading; icons alone are ambiguous.
pub(crate) fn follow_scroll(tab: Tab) -> impl Fn(&ScrollEvent) + 'static {
    move |event: &ScrollEvent| {
        let y = event.offset.y.0.max(0.0);
        let offsets = global::<ScrollOffsets>();
        let index = tab_index(tab);
        if offsets.get_untracked().0[index] != y {
            offsets.update(|offsets| offsets.0[index] = y);
        }
    }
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
    let span = (width - 2.0 * PAD).max(1.0);
    let slot = ((x - PAD) / span * Tab::ALL.len() as f32).floor();
    Tab::ALL[slot.clamp(0.0, (Tab::ALL.len() - 1) as f32) as usize]
}

/// A finger on the bar: the lens goes where it is; lifting it after a drag
/// onto another tab chooses that tab. A tap is left to the tab's own press,
/// so the bar never second-guesses it.
#[derive(Debug, Default)]
struct Steer {
    start: Option<Tab>,
    dragged: bool,
}

impl Steer {
    /// The tab the lens should be on while the finger is down, and the tab
    /// to choose once it lifts.
    fn touch(&mut self, phase: TouchPhase, under: Tab) -> (Option<Tab>, Option<Tab>) {
        match phase {
            TouchPhase::Start => {
                *self = Steer {
                    start: Some(under),
                    dragged: false,
                };
                (Some(under), None)
            }
            TouchPhase::Move if self.start.is_some() => {
                self.dragged |= self.start != Some(under);
                (Some(under), None)
            }
            TouchPhase::End if self.start.is_some() => {
                let commit = self.dragged.then_some(under);
                *self = Steer::default();
                (None, commit)
            }
            _ => {
                *self = Steer::default();
                (None, None)
            }
        }
    }
}

pub(crate) fn dock() -> impl IntoElement {
    let targets = std::array::from_fn(|_| element_ref());
    // The tab a finger is on, while one is down on the bar.
    let pressed: Signal<Option<Tab>> = signal(None);
    let lens_tab = move || pressed.get().unwrap_or_else(nav::tab);
    let bar_width = stored(0.0_f32);
    let drift = animated_value(0.0);
    let stretch = animated_value(0.0);
    let speed = stored(VelocityTracker::default());
    let steer = stored(Steer::default());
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
                    // The touches of the whole bar steer the lens; the tabs inside
                    // keep their own presses.
                    view()
                        .flex_1()
                        .on_layout(move |b: &Bounds<Points>| {
                            bar_width.replace(b.size.width.0);
                        })
                        .on_touch(move |e: &TouchEvent| {
                            let Some(point) = e.points.iter().find(|p| p.changed) else {
                                return;
                            };
                            let width = bar_width.get();
                            if width <= 0.0 {
                                return; // Not laid out yet: the tabs' own presses suffice.
                            }
                            // page.x is in surface space. The gutter is the bar's
                            // only left inset; do not subtract its layout origin twice.
                            let x = point.page.x.0 - untracked(gutter);
                            let under = tab_at(x, width);
                            let velocity = speed.with(|tracker| {
                                if e.phase == TouchPhase::Start {
                                    *tracker = VelocityTracker::default();
                                }
                                tracker.add(e.timestamp, point.page);
                                tracker.velocity().0.abs()
                            });
                            let was = pressed.get_untracked();
                            let (now, commit) = steer.with(|steer| steer.touch(e.phase, under));
                            if !untracked(reduce_motion) {
                                if let Some(tab) = now {
                                    // Lean within the slot without moving the glyph or target.
                                    let slot = (width - 2.0 * PAD) / Tab::ALL.len() as f32;
                                    let center = PAD + (tab_index(tab) as f32 + 0.5) * slot;
                                    drift.spring(
                                        ((x - center) * 0.16).clamp(-5.0, 5.0),
                                        motion::PRESS,
                                    );
                                } else {
                                    drift.spring(0.0, motion::PRESS);
                                }
                            } else {
                                drift.set(0.0);
                                stretch.set(0.0);
                            }
                            if now != was {
                                if was.is_some() && now.is_some() {
                                    haptic(Haptic::Selection);
                                    // One optical impulse per boundary, at finger speed. The lens
                                    // relaxes even when the drag pauses without lifting.
                                    if !untracked(reduce_motion) {
                                        stretch.spring(
                                            0.0,
                                            Spring {
                                                velocity: Some((velocity / 260.0).min(4.6)),
                                                ..motion::PRESS
                                            },
                                        );
                                    }
                                }
                                pressed.set(now);
                            }
                            if let Some(chosen) = commit.filter(|t| *t != nav::tab()) {
                                // The boundary crossing already supplied the selection tick.
                                nav::select(chosen);
                            }
                        })
                        .child(
                            tabs()
                                .flex_row()
                                .h(|| px(bar_height()))
                                .p(px(PAD))
                                .test_id("floating-dock-bar")
                                .style_with(material::dock_face)
                                .child(lens(targets, pressed, lens_tab, drift, stretch))
                                .children(
                                    Tab::ALL.iter().zip(targets).map(|(tab_of, target)| {
                                        tab_item(*tab_of, target, lens_tab)
                                    }),
                                ),
                        ),
                )
                .child({
                    let has_activity = move || {
                        crate::features::assistant::busy()
                            || !crate::features::capture::workflow::all().is_empty()
                    };
                    view()
                        .relative()
                        .child(
                            // The separate glass action opens the focused composer.
                            IconBtn::new(Icon::Pencil, || {
                                crate::features::assistant::ui::title().into()
                            })
                            .variant(Variant::Primary)
                            .side(ACTION_SIDE)
                            .on_press(|| {
                                crate::features::assistant::ui::open_to(
                                    crate::features::assistant::ui::Opening::Type,
                                )
                            })
                            .test_id("floating-dock-agent")
                            .style_with(material::dock_action),
                        )
                        .child(when(has_activity, || {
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

/// The selected tab follows a drag without scaling text or shifting its baseline.
fn lens(
    targets: [ElementRef; 4],
    pressed: Signal<Option<Tab>>,
    lens_tab: impl Fn() -> Tab + Copy + 'static,
    drift: AnimatedValue,
    stretch: AnimatedValue,
) -> impl IntoElement {
    // Only the optical layer moves. Hit areas and label baselines stay fixed.
    let lift = animated_value(0.0);
    effect(move || {
        let down = pressed.get().is_some();
        if reduce_motion() {
            lift.set(0.0);
            drift.set(0.0);
            stretch.set(0.0);
        } else {
            lift.spring(if down { 1.0 } else { 0.0 }, motion::PRESS);
        }
    });
    view()
        .absolute()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        // `follow` places it along the bar; its height is the bar's inside.
        .follow(move || Some(targets[tab_index(lens_tab())]))
        .follow_transition(move || (!reduce_motion()).then(travel))
        .top(px(PAD))
        .bottom(px(PAD))
        .test_id("floating-dock-lens")
        .style_with(material::dock_lens)
        .bind_translate_x(&drift)
        .bind_transform(
            TransformKind::ScaleX,
            &lift.interpolate(&[0.0, 1.0], &[1.0, 1.085]).add(&stretch),
        )
        .bind_transform(
            TransformKind::ScaleY,
            &lift
                .interpolate(&[0.0, 1.0], &[1.0, 1.085])
                .sub(&stretch.mul(0.35)),
        )
        .bind_translate_y(&lift.interpolate(&[0.0, 1.0], &[0.0, -1.5]))
}

fn tab_item(
    tab_of: Tab,
    target: ElementRef,
    lens_tab: impl Fn() -> Tab + Copy + 'static,
) -> impl IntoElement {
    let chosen = move || nav::tab() == tab_of;
    // The lens and its label share the same selection role as in-page tabs.
    let tint = move || {
        let p = crate::ui::theme::active();
        if lens_tab() == tab_of {
            p.accent_ink
        } else {
            p.on_glass_muted
        }
    };
    let glyph = match tab_of {
        Tab::Today => Icon::TabToday,
        Tab::Records => Icon::TabRecords,
        Tab::Review => Icon::TabReview,
        Tab::Assets => Icon::TabAssets,
    };
    tab()
        .selected(chosen)
        .on_press(move |_: &()| {
            haptic(Haptic::Selection);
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
        // The lens's target: the whole tab.
        .child(view().absolute().inset_0().element_ref(&target))
        .child(
            view()
                .flex_1()
                .items_center()
                .justify_center()
                .gap(px(2.0))
                .child(icon(glyph, 19.0, tint))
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
                            move || lens_tab() == tab_of,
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
    fn a_tap_is_left_to_the_tab_and_only_a_drag_onto_another_tab_chooses() {
        let mut steer = Steer::default();
        assert_eq!(
            steer.touch(TouchPhase::Start, Tab::Records),
            (Some(Tab::Records), None)
        );
        assert_eq!(steer.touch(TouchPhase::End, Tab::Records), (None, None));

        assert_eq!(
            steer.touch(TouchPhase::Start, Tab::Today),
            (Some(Tab::Today), None)
        );
        assert_eq!(
            steer.touch(TouchPhase::Move, Tab::Records),
            (Some(Tab::Records), None)
        );
        assert_eq!(
            steer.touch(TouchPhase::Move, Tab::Assets),
            (Some(Tab::Assets), None)
        );
        assert_eq!(
            steer.touch(TouchPhase::End, Tab::Assets),
            (None, Some(Tab::Assets))
        );

        // Dragging away and back still chooses where the finger lifts.
        steer.touch(TouchPhase::Start, Tab::Today);
        steer.touch(TouchPhase::Move, Tab::Review);
        assert_eq!(
            steer.touch(TouchPhase::End, Tab::Today),
            (None, Some(Tab::Today))
        );

        // A cancelled touch chooses nothing, nor does a stray end.
        steer.touch(TouchPhase::Start, Tab::Today);
        steer.touch(TouchPhase::Move, Tab::Review);
        assert_eq!(steer.touch(TouchPhase::Cancel, Tab::Review), (None, None));
        assert_eq!(steer.touch(TouchPhase::End, Tab::Review), (None, None));
    }
}
