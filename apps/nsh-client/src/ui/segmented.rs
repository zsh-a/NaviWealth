//! A single native sliding track for host forms and signed TSX pages.
use std::rc::Rc;

use nsh_base::{tab, tabs};
use nsh_core::{
    PanActivation,
    element::{ElementRef, LayoutTransition, Spring},
    geometry::Axis,
    prelude::*,
};

use super::{
    Typo,
    theme::{Type, motion, size},
};

pub struct Segment<T> {
    pub value: T,
    pub label: Rc<dyn Fn() -> SharedString>,
}

impl<T> Segment<T> {
    pub fn new(value: T, label: impl Fn() -> SharedString + 'static) -> Self {
        Self {
            value,
            label: Rc::new(label),
        }
    }
}

pub fn segmented<T: Copy + PartialEq + 'static>(
    segments: Vec<Segment<T>>,
    selected: impl Fn() -> T + Copy + 'static,
    select: impl Fn(T) + Copy + 'static,
) -> impl IntoElement {
    control(segments, selected, select, Layout::Form)
}

pub fn pill_segmented<T: Copy + PartialEq + 'static>(
    segments: Vec<Segment<T>>,
    selected: impl Fn() -> T + Copy + 'static,
    select: impl Fn(T) + Copy + 'static,
) -> impl IntoElement {
    control(segments, selected, select, Layout::Pill)
}

/// A short track that may have nothing chosen, such as today or yesterday
/// while the calendar below holds another day. Pressing the chosen one
/// again still answers, because it may confirm the choice.
pub fn optional_segments(
    options: Vec<DesignOption>,
    selected: impl Fn() -> Option<usize> + Copy + 'static,
    select: impl Fn(usize) + Copy + 'static,
) -> impl IntoElement {
    track(options, Layout::Pill, None, true, selected, select)
}

fn control<T: Copy + PartialEq + 'static>(
    segments: Vec<Segment<T>>,
    selected: impl Fn() -> T + Copy + 'static,
    select: impl Fn(T) + Copy + 'static,
    layout: Layout,
) -> impl IntoElement {
    let values = stored(segments.iter().map(|s| s.value).collect::<Vec<_>>());
    dynamic(move || {
        let options = segments
            .iter()
            .map(|segment| DesignOption {
                label: (segment.label)(),
                ..Default::default()
            })
            .collect();
        track(
            options,
            layout,
            None,
            false,
            move || values.with(|v| v.iter().position(|&x| x == selected())),
            move |i| select(values.with(|v| v[i])),
        )
    })
}

/// One visible choice in a single-selection track.
#[derive(Clone, Default, PartialEq, JsObject)]
pub struct DesignOption {
    /// Visible title.
    pub label: SharedString,
    /// Optional second line.
    pub detail: Option<SharedString>,
    /// Accessible name, including the group when needed.
    pub hint: Option<SharedString>,
    /// Stable test selector for the tab.
    pub target: Option<SharedString>,
    /// Disabled choices are never selected by a drag.
    #[prop(default)]
    pub disabled: bool,
}

/// A controlled tab list. The owner receives only committed changes.
#[derive(Clone, PartialEq, Props)]
pub struct DesignSegmentsProps {
    /// Options in display order.
    pub options: Prop<Vec<DesignOption>>,
    /// Selected index, or -1 for no selection.
    pub selected: Prop<i32>,
    /// Accessible name of the list.
    pub label: Prop<Option<SharedString>>,
    /// Size the track to its labels rather than the parent.
    pub compact: Prop<bool>,
}

/// The selected option changed through a press, keyboard or horizontal drag.
#[derive(Debug, Clone, PartialEq, Event)]
pub enum DesignSegmentsEvent {
    /// Index in the displayed options.
    #[args(index)]
    Change(i32),
}

/// Native implementation of the SDK Tabs and PillSwitch controls.
#[component]
pub fn DesignSegments(
    props: DesignSegmentsProps,
    cx: Scope<DesignSegmentsEvent>,
) -> impl IntoElement {
    dynamic(move || {
        let layout = if props.compact.get() {
            Layout::Header
        } else {
            Layout::Filter
        };
        track(
            props.options.get(),
            layout,
            props.label.get(),
            false,
            move || usize::try_from(props.selected.get()).ok(),
            move |i| cx.emit(DesignSegmentsEvent::Change(i as i32)),
        )
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Layout {
    Form,
    Pill,
    Header,
    Filter,
}

struct SlotFrame {
    target: ElementRef,
    bounds: Bounds<Points>,
    enabled: bool,
}

/// Return the tab under the finger and the displacement of its lens. Use
/// actual edges: compact labels may have very different widths.
fn hit(slots: &[SlotFrame], x: f32) -> Option<(usize, f32)> {
    let mut left = slots.first()?.bounds.origin.x.0;
    let mut right = left;
    for slot in slots {
        left = left.min(slot.bounds.origin.x.0);
        right = right.max(slot.bounds.origin.x.0 + slot.bounds.size.width.0);
    }
    let x = x.clamp(left, right);
    let (index, slot) = slots.iter().enumerate().find(|(_, slot)| {
        let start = slot.bounds.origin.x.0;
        let width = slot.bounds.size.width.0;
        width > 0.0 && x >= start && x <= start + width
    })?;
    let half = slot.bounds.size.width.0 * 0.5;
    let lens_left = (x - half).max(left).min(right - slot.bounds.size.width.0);
    slot.enabled
        .then_some((index, lens_left - slot.bounds.origin.x.0))
}

fn track(
    options: Vec<DesignOption>,
    layout: Layout,
    label: Option<SharedString>,
    repeat: bool,
    selected: impl Fn() -> Option<usize> + Copy + 'static,
    select: impl Fn(usize) + Copy + 'static,
) -> impl IntoElement {
    let count = options.len();
    let dense = count as f32 * 64.0;
    // Let long form labels borrow space from shorter neighbours before wrapping.
    let uneven = options.iter().any(|o| o.label.contains(' '));
    let long = options.iter().any(|o| o.label.chars().count() >= 5);
    let slots = stored(
        options
            .iter()
            .map(|o| SlotFrame {
                target: element_ref(),
                bounds: Bounds::default(),
                enabled: !o.disabled,
            })
            .collect::<Vec<_>>(),
    );
    let preview = signal(None::<usize>);
    let shown = move || preview.get().or_else(selected);
    let drift = animated_value(0.0);
    let lens = view()
        .absolute()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .follow(move || shown().and_then(|i| slots.with(|s| s.get(i).map(|v| v.target))))
        .follow_transition(move || {
            (!reduce_motion() && preview.get().is_none())
                .then(|| LayoutTransition::spring(Spring::new(motion::FAST).damping_ratio(0.94)))
        })
        .style_when(move || shown().is_none(), |s| s.hidden())
        .top(px(3.0))
        .bottom(px(3.0))
        .mx(px(3.0))
        .rounded_full()
        .bg(|| super::theme::active().lens())
        .bind_translate_x(&drift);

    // Only the optical layer moves per frame. Labels and haptics change
    // on a boundary crossing, and the caller sees only the final result.
    let tick = super::haptics::detent;
    let scrub = move |start: usize, event: &ResponderEvent| {
        let target =
            slots.with(|slots| hit(slots, slots[start].bounds.origin.x.0 + event.location.x.0));
        let next = target.map(|(i, _)| i);
        let previous = preview.get_untracked();
        if next != previous {
            if next.is_some() && next != previous.or_else(selected) {
                tick();
            }
            preview.set(next);
        }
        if !reduce_motion() {
            drift.set(target.map_or(0.0, |(_, offset)| offset));
        }
    };
    let finish = move |commit: bool| {
        let last = preview.get_untracked();
        if reduce_motion() {
            drift.set(0.0);
        } else {
            drift.spring(0.0, motion::PRESS);
        }
        preview.set(None);
        if commit && let Some(i) = last.filter(|&i| Some(i) != selected()) {
            select(i);
        }
    };
    let native = matches!(layout, Layout::Form | Layout::Pill);
    let pill = layout == Layout::Pill;
    let header = layout == Layout::Header;
    let list = tabs()
        .orientation(Some(Axis::Horizontal))
        .accessibility_label(label)
        .flex_row()
        .rounded_full()
        .bg(move || {
            super::theme::active()
                .sunken
                .opacity(if native { 0.82 } else { 1.0 })
        })
        .style_when(move || header, |s| s.self_center())
        .style_when(move || pill, |s| s.p(px(3.0)))
        .child(lens);
    list.children(options.into_iter().enumerate().map(move |(i, option)| {
        let disabled = option.disabled;
        let title = option.label;
        // One word cannot wrap, so a long one shrinks instead of overlapping its neighbors.
        let word = title.is_ascii() && !title.contains(' ');
        let fit = !native && (word || title.chars().count() <= 6);
        // Responder locations are relative to the original hit node. Keep that
        // node the full tab even for a drag starting on a short text label.
        let item = tab()
            .pointer_events(PointerEvents::BoxOnly)
            .selected(move || selected() == Some(i))
            .disabled(disabled)
            .accessibility_label(option.hint)
            .on_press(move |_: &()| {
                if !disabled {
                    let changed = selected() != Some(i);
                    if changed {
                        super::haptics::selection();
                    }
                    if changed || repeat {
                        select(i);
                    }
                }
            })
            .min_h(px(if pill { 38.0 } else { size::TOUCH }))
            .flex_grow(1.0)
            .hit_slop(EdgeInsets {
                top: px(if pill { 5.0 } else { 0.0 }),
                bottom: px(if pill { 5.0 } else { 0.0 }),
                ..Default::default()
            })
            .items_center()
            .justify_center()
            .rounded_full()
            .gap(px(2.0))
            .px(px(if header || pill {
                10.0
            } else if native {
                6.0
            } else {
                2.0
            }))
            .py(px(if pill { 7.0 } else { 8.0 }))
            .hover(|s| s.opacity(0.88))
            .active(|s| s.opacity(0.72))
            .focus_visible(|s| {
                s.outline(px(2.0))
                    .outline_color(|| super::theme::active().ink)
            })
            .child(
                text(title)
                    .typo(if native { Type::Subhead } else { Type::Callout })
                    .style_when(
                        move || !native && long && window().width.0 / font_scale() < dense,
                        |s| s.typo(Type::Subhead),
                    )
                    .style_when(move || native, |s| s.font_weight(FontWeight::SEMIBOLD))
                    .when(fit, |s| s.max_w(relative(1.0)).shrink_to_fit(0.6))
                    .number_of_lines(if fit || pill { 1 } else { 2 })
                    .text_center()
                    .text_color(move || {
                        let p = super::theme::active();
                        if disabled {
                            p.faint
                        } else if shown() == Some(i) {
                            p.accent_ink
                        } else {
                            p.muted
                        }
                    }),
            )
            .child(option.detail.map(|detail| {
                text(detail)
                    .typo(Type::Caption)
                    .text_color(|| super::theme::active().muted)
            }));
        let item = match option.target {
            Some(id) => item.test_id(&id).into_element(),
            None => item.into_element(),
        };
        let wrapper = view()
            .element_ref(&slots.with(|s| s[i].target))
            .on_layout(move |b: &Bounds<Points>| slots.with(|s| s[i].bounds = *b))
            .claim_touches(TouchClaim::on_pan(PanActivation::horizontal(
                px(7.0),
                px(8.0),
            )))
            .on_responder_grant(move |e: &ResponderEvent| scrub(i, e))
            .on_responder_move(move |e: &ResponderEvent| scrub(i, e))
            .on_responder_release(move |e: &ResponderEvent| {
                scrub(i, e);
                finish(true);
            })
            .on_responder_terminate(move |_: &ResponderEvent| finish(false));
        let wrapper = if header {
            wrapper.min_w(px(size::TOUCH))
        } else {
            wrapper.flex_1().min_w(px(0.0))
        };
        wrapper
            .style_when(
                move || native && (uneven || count >= 4 && window().width.0 / font_scale() < 360.0),
                |s| s.basis(auto()),
            )
            .child(item)
    }))
}
