//! Exclusive choices with a native sliding underline.

use std::rc::Rc;

use nsh_base::{tab, tabs};
use nsh_core::{Haptic, prelude::*};

use super::{
    Lift, Typo,
    surface::HAIRLINE,
    theme::{Type, motion, shadow, size},
};

/// One choice: its value and its label (read in a binding).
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

/// The control over `segments`; `selected` reads the current value (the
/// caller owns it) and `select` asks for another.
pub fn segmented<T: Copy + PartialEq + 'static>(
    segments: Vec<Segment<T>>,
    selected: impl Fn() -> T + Copy + 'static,
    select: impl Fn(T) + Copy + 'static,
) -> impl IntoElement {
    // Margins resolve against the whole row. Inset by one third of a tab
    // on either side so the mark scales from a header switch to a full row.
    let count = segments.len();
    let inset = relative(1.0 / (3.0 * count.max(1) as f32));
    tabs()
        .flex_row()
        .border_b(px(HAIRLINE))
        .border_color(|| super::theme::active().line)
        .indicator_style(move |s| {
            s.bottom(px(0.0))
                .h(px(2.0))
                .mx(inset)
                .rounded_full()
                .bg(|| super::theme::active().accent)
        })
        .children(segments.into_iter().map(move |segment| {
            let value = segment.value;
            let label = segment.label;
            let is_selected = move || selected() == value;
            tab()
                .selected(is_selected)
                .on_press(move |_: &()| {
                    if selected() != value {
                        haptic(Haptic::Selection);
                        select(value);
                    }
                })
                .flex_1()
                .min_w(px(0.0))
                // With four or more choices, allow wider words to use the
                // spare space next to short labels before breaking a line.
                .style_when(
                    move || count >= 4 && window().width.0 / font_scale() < 360.0,
                    |s| s.basis(auto()),
                )
                .min_h(px(size::TOUCH))
                .py(px(9.0))
                .items_center()
                .justify_center()
                .rounded_full()
                .transition_colors()
                .duration(motion::INSTANT)
                .hover(|s| s.bg(|| super::theme::active().surface_2.opacity(0.6)))
                .active(|s| s.bg(|| super::theme::active().surface_2))
                .focus_visible(|s| {
                    s.outline(px(2.0))
                        .outline_color(|| super::theme::active().ink)
                })
                .child(
                    text(move || label())
                        .typo(Type::Subhead)
                        .font_weight(FontWeight::SEMIBOLD)
                        .number_of_lines(2)
                        .text_center()
                        .text_color(move || {
                            let p = super::theme::active();
                            if is_selected() { p.accent_ink } else { p.muted }
                        }),
                )
        }))
}

/// Compact pill segmented switcher: an inset track holding a crisp elevated
/// pill for the chosen option. Ideal for 2–3 choices in headers and Settings
/// (Week / Month, Appearance), keeping native `Tabs` accessibility semantics.
pub fn pill_segmented<T: Copy + PartialEq + 'static>(
    segments: Vec<Segment<T>>,
    selected: impl Fn() -> T + Copy + 'static,
    select: impl Fn(T) + Copy + 'static,
) -> impl IntoElement {
    tabs()
        .flex_row()
        .items_center()
        .p(px(3.0))
        .rounded_full()
        .bg(|| super::theme::active().surface_2)
        .border(px(HAIRLINE))
        .border_color(|| super::theme::active().line)
        .indicator_style(|s| s.hidden())
        .children(segments.into_iter().map(move |segment| {
            let value = segment.value;
            let label = segment.label;
            let is_selected = move || selected() == value;
            tab()
                .selected(is_selected)
                .on_press(move |_: &()| {
                    if selected() != value {
                        haptic(Haptic::Selection);
                        select(value);
                    }
                })
                .flex_1()
                .min_w(px(0.0))
                .min_h(px(38.0))
                .px(px(10.0))
                .py(px(7.0))
                .hit_slop(EdgeInsets {
                    top: px(5.0),
                    bottom: px(5.0),
                    left: px(0.0),
                    right: px(0.0),
                })
                .items_center()
                .justify_center()
                .rounded_full()
                .transition_colors()
                .duration(motion::FAST)
                .hover(|s| s.bg(|| super::theme::active().surface.opacity(0.5)))
                .active(|s| s.bg(|| super::theme::active().sunken))
                .focus_visible(|s| {
                    s.outline(px(2.0))
                        .outline_color(|| super::theme::active().ink)
                })
                .style_when(is_selected, |s| {
                    s.bg(|| super::theme::active().surface)
                        .border(px(HAIRLINE))
                        .border_color(|| super::theme::active().line)
                        .lift(&shadow::CONTACT)
                        .dark(|d| {
                            d.bg(|| super::theme::active().surface)
                                .border_color(|| super::theme::active().line_strong)
                        })
                })
                .child(
                    text(move || label())
                        .typo(Type::Subhead)
                        .font_weight(FontWeight::SEMIBOLD)
                        .number_of_lines(1)
                        .text_center()
                        .text_color(move || {
                            let p = super::theme::active();
                            if is_selected() { p.ink } else { p.muted }
                        }),
                )
        }))
}
