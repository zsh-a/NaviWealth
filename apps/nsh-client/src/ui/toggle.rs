//! Two-state controls: a checkbox for a choice inside a decision, a switch
//! for a setting that applies at once. Both are rows whose whole width is
//! the target, the label included. Ink when on.

use nsh_base::{checkbox, switch};
use nsh_core::{Haptic, prelude::*};

use super::{
    Lift, Typo,
    icons::{Icon, icon},
    theme::{Type, color, motion, radius, shadow, size},
};

/// A checkbox row bound to `checked`.
pub fn checkbox_row(
    checked: Signal<bool>,
    label: impl Fn() -> SharedString + 'static,
) -> impl IntoElement {
    checkbox()
        .checked(checked)
        .on_change(move |next: &bool| {
            haptic(Haptic::Selection);
            checked.set(*next);
        })
        .flex_row()
        .items_center()
        .gap_3()
        .min_h(px(size::TOUCH))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
        .indicator_style(|s| {
            s.size(px(24.0))
                .items_center()
                .justify_center()
                .rounded(px(radius::BADGE))
                .border_2()
                .border_color(|| super::theme::active().line_strong)
                .transition_colors()
                .duration(motion::INSTANT)
                .checked(|s| {
                    s.bg(|| super::theme::active().action)
                        .border_color(|| super::theme::active().action)
                })
        })
        .indicator(when(checked, || {
            icon(Icon::Check, 16.0, || super::theme::active().on_action)
        }))
        .child(
            text(label)
                .typo(Type::Callout)
                .text_color(|| super::theme::active().body)
                .flex_shrink(1.0),
        )
}

/// A switch row bound to `on`, with its label leading and the switch at the
/// trailing edge.
pub fn switch_row(
    on: Signal<bool>,
    label: impl Fn() -> SharedString + 'static,
) -> impl IntoElement {
    bound_switch(move || on.get(), move |value| on.set(value), label)
}

/// A switch whose displayed state follows the persisted setting.
pub fn bound_switch(
    checked: impl Fn() -> bool + 'static,
    change: impl Fn(bool) + 'static,
    label: impl Fn() -> SharedString + 'static,
) -> impl IntoElement {
    switch_control(checked, change).child(
        text(label)
            .typo(Type::Body)
            .text_color(color::ink())
            .flex_1()
            .min_w(px(0.0)),
    )
}

/// A trailing switch when the surrounding row already names the setting.
/// The accessible name remains on the independent switch target.
pub fn compact_switch(
    checked: impl Fn() -> bool + 'static,
    change: impl Fn(bool) + 'static,
    label: impl Fn() -> SharedString + 'static,
) -> impl IntoElement {
    switch_control(checked, change)
        .accessibility_label(move || Some(label()))
        .w(px(50.0))
        .flex_shrink_0()
}

fn switch_control(
    checked: impl Fn() -> bool + 'static,
    change: impl Fn(bool) + 'static,
) -> nsh_base::SwitchElement {
    let travel = 20.0;
    switch()
        .checked(checked)
        .on_change(move |next: &bool| {
            haptic(Haptic::Selection);
            change(*next);
        })
        .flex_row_reverse()
        .items_center()
        .justify_between()
        .gap_3()
        .min_h(px(size::TOUCH))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
        .track_style(|s| {
            s.w(px(50.0))
                .h(px(30.0))
                .p(px(3.0))
                .rounded_full()
                .bg(|| super::theme::active().line_strong)
                .transition_colors()
                .duration(motion::FAST)
                .checked(|s| s.bg(|| super::theme::active().action))
        })
        .thumb_style(move |s| {
            s.size(px(24.0))
                .rounded_full()
                .bg(|| super::theme::active().surface)
                .lift(&shadow::CONTACT)
                .transition_transform()
                .duration(motion::FAST)
                .checked(move |s| {
                    s.translate_x(px(travel))
                        .bg(|| super::theme::active().on_action)
                })
        })
}
