//! The app's bottom sheet: `nsh_base`'s sheet (slide, backdrop, Escape,
//! back, swipe down) in the app's surface, with a grabber, the safe area
//! and the keyboard taken into account.

use nsh_base::{ButtonElement, OpenChangeReason, SheetEvent, button, sheet};
use nsh_core::prelude::*;
use std::rc::Rc;

use crate::shell::presentation::ModalRole;

#[derive(Clone)]
struct Lifecycle {
    opened: Signal<bool>,
    requested: Rc<dyn Fn() -> bool>,
    closed: Rc<dyn Fn()>,
}

#[derive(Clone)]
struct TaskHost {
    /// The active panel's step back (its Back button and the system back).
    close: Stored<Option<Rc<dyn Fn()>>>,
    /// The active panel's guarded exit from the whole task (swipe, backdrop).
    dismiss: Stored<Option<Rc<dyn Fn()>>>,
    open: Rc<dyn Fn() -> bool>,
}

/// Inside a task host, how a swipe or a backdrop press leaves the whole task
/// from the current panel (after its own discard guard). Back still steps
/// back. Cleared when the panel unmounts; outside a host it does nothing.
pub fn task_dismiss(dismiss: impl Fn() + 'static) {
    let Some(host) = use_context::<TaskHost>() else {
        return;
    };
    let dismiss: Rc<dyn Fn()> = Rc::new(dismiss);
    host.dismiss.replace(Some(dismiss.clone()));
    cleanup(move || {
        if host
            .dismiss
            .with(|d| d.as_ref().is_some_and(|d| Rc::ptr_eq(d, &dismiss)))
        {
            host.dismiss.replace(None);
        }
    });
}

/// Retain the task and its reactive scope until the native sheet has finished
/// leaving. Closing the requested value must never remove its animation owner.
pub fn retained<T: Clone + PartialEq + 'static>(
    requested: impl Fn() -> Option<T> + 'static,
    render: impl Fn(T) -> AnyElement + 'static,
) -> impl IntoElement {
    retained_after_close(requested, render, || {})
}

/// A standalone task route may finish its navigation after the actual native
/// sheet Close event. Keep the sheet's animation owner until then.
pub(crate) fn retained_after_close<T: Clone + PartialEq + 'static>(
    requested: impl Fn() -> Option<T> + 'static,
    render: impl Fn(T) -> AnyElement + 'static,
    after_close: impl Fn() + 'static,
) -> impl IntoElement {
    let requested = Rc::new(requested);
    let render = Rc::new(render);
    let mounted = signal(None::<T>);
    let opened = signal(false);
    let finish = Rc::new(move || {
        if mounted.with_untracked(Option::is_some) {
            mounted.set(None);
            after_close();
        }
    });
    let watch = requested.clone();
    let host = use_context::<TaskHost>();
    let embedded = host.is_some();
    let early_finish = finish.clone();
    effect(move || {
        if let Some(next) = watch() {
            if mounted.with_untracked(|value| value.as_ref() != Some(&next)) {
                opened.set(false);
                mounted.set(Some(next));
            }
        } else if host.as_ref().is_some_and(|h| (h.open)()) {
            // Inner Back changes only the frame; closing the host retains it.
            mounted.set(None);
        } else if !embedded && !opened.get_untracked() {
            // NSH emits neither Open nor Close when a popup is cancelled
            // during its entrance. There is no settled modal to retain.
            untracked(|| early_finish());
        }
    });
    dynamic(move || {
        let Some(value) = mounted.get() else {
            return view().into_element();
        };
        let requested = requested.clone();
        let render = render.clone();
        let finish = finish.clone();
        untracked(move || {
            if !embedded {
                provide_context(Lifecycle {
                    opened,
                    requested: Rc::new({
                        let requested = requested.clone();
                        move || requested().is_some()
                    }),
                    closed: Rc::new(move || {
                        if requested().is_none() {
                            finish();
                        }
                    }),
                });
            }
            render(value)
        })
    })
}

/// Focus only after the real Sheet Open lifecycle, never during its entrance.
/// Inner task panels already have an open host, so focus follows their mount.
pub fn initial_focus() -> nsh_core::element::ElementRef {
    let target = element_ref();
    if let Some(lifecycle) = use_context::<Lifecycle>() {
        effect(move || {
            if lifecycle.opened.get() {
                let requested = lifecycle.requested.clone();
                spawn(async move {
                    next_frame().await;
                    if lifecycle.opened.try_get() == Some(true) && requested() {
                        target.focus();
                    }
                });
            }
        });
    }
    target
}

/// One native sheet for a menu and all of its task panels. Embedded panels
/// contribute their own layout and dismissal guard without another overlay.
pub fn task_host(
    open: impl Fn() -> bool + Copy + 'static,
    close: impl Fn() + Copy + 'static,
    content: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement {
    retained(
        move || open().then_some(()),
        move |_| {
            let host = TaskHost {
                close: stored(None),
                dismiss: stored(None),
                open: Rc::new(open),
            };
            provide_context(host.clone());
            shell(
                open,
                move |reason| {
                    // A swipe or backdrop press means "leave"; declining it
                    // would bounce the sheet back up with a different panel.
                    let leave = matches!(
                        reason,
                        OpenChangeReason::Swipe | OpenChangeReason::BackdropPress
                    );
                    let handler = if leave {
                        host.dismiss.with(|f| f.clone())
                    } else {
                        host.close.with(|f| f.clone())
                    };
                    match handler {
                        Some(handler) => handler(),
                        None => close(),
                    }
                },
                content(),
            )
            .into_element()
        },
    )
}

use super::{
    Typo,
    icons::{Icon, icon},
    material,
    surface::{HAIRLINE, hairline},
    theme::{Type, color, motion, radius, size, space},
};

/// A sheet shown while `open` reads true; `close` is asked to set it false
/// when the user dismisses it. `content` is made on each opening (use a
/// `#[component]` for state that should start fresh).
pub fn bottom_sheet(
    open: impl Fn() -> bool + 'static,
    close: impl Fn() + 'static,
    content: impl IntoElement,
) -> impl IntoElement {
    shell(
        open,
        move |_| close(),
        super::surface::form_scroll().flex_shrink(1.0).child(
            view()
                .px(px(space::GUTTER))
                .pt_2()
                .pb_safe_area_plus(px(16.0))
                .gap_4()
                .child(content),
        ),
    )
}

#[derive(Clone)]
struct RecordScroll;

/// Only linked saved-record receipts participate in the detail return trail.
pub(crate) fn track_record_scroll() {
    provide_context(RecordScroll);
}

/// The semantic sheet role determines size, not the calling feature or a
/// guessed keyboard height. Both reading and compact tasks fit their content;
/// editors keep a generous stable viewport until actual keyboard space changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetMode {
    Compact,
    Detail,
    Editor,
}

pub fn task_sheet(
    open: impl Fn() -> bool + 'static,
    close: impl Fn() + 'static,
    mode: impl Fn() -> SheetMode + Copy + 'static,
    header: impl IntoElement,
    body: impl IntoElement,
    actions: impl IntoElement,
) -> impl IntoElement {
    task_sheet_for(ModalRole::General, open, close, mode, header, body, actions)
}

/// The external task owns its own disclosure; its consent must not invalidate
/// the captured provider while still blocking new actions behind the sheet.
pub(crate) fn consent_sheet(
    open: impl Fn() -> bool + 'static,
    close: impl Fn() + 'static,
    header: impl IntoElement,
    body: impl IntoElement,
    actions: impl IntoElement,
) -> impl IntoElement {
    task_sheet_for(
        ModalRole::Consent,
        open,
        close,
        || SheetMode::Compact,
        header,
        body,
        actions,
    )
}

fn task_sheet_for(
    role: ModalRole,
    open: impl Fn() -> bool + 'static,
    close: impl Fn() + 'static,
    mode: impl Fn() -> SheetMode + Copy + 'static,
    header: impl IntoElement,
    body: impl IntoElement,
    actions: impl IntoElement,
) -> impl IntoElement {
    let height = move || height_budget(mode());
    let available = move || (height() - GRABBER_HEIGHT).max(0.0);
    let fills = move || mode() == SheetMode::Editor;
    // Let a fitted sheet lift without also changing its height. Reclaim
    // internal padding only when the keyboard leaves little reading room.
    let tight =
        move || keyboard_height().0 > safe_area().bottom.0 && available() / font_scale() < 460.0;
    let body_ref = element_ref();
    let record = use_context::<RecordScroll>().is_some();
    let restore = if record {
        crate::shell::presentation::take_record_scroll()
    } else {
        None
    };
    let restoring = signal(restore.is_some());
    if let Some(offset) = restore {
        let lifecycle = use_context::<Lifecycle>();
        effect(move || {
            if lifecycle.as_ref().is_none_or(|l| l.opened.get()) && restoring.get_untracked() {
                spawn(async move {
                    next_frame().await;
                    body_ref.scroll_to(
                        nsh_core::geometry::Point {
                            x: px(0.0),
                            y: px(offset),
                        },
                        false,
                    );
                    restoring.set(false);
                });
            }
        });
    }
    let layout = view()
        .max_h(move || px(available()))
        .style_when(fills, move |s| s.h(move || px(available())))
        .child(
            view()
                .test_id("task-header")
                .flex_shrink(0.0)
                .px(px(space::GUTTER))
                .pt(move || px(if tight() { 0.0 } else { 4.0 }))
                .pb(move || px(if tight() { 4.0 } else { 8.0 }))
                .child(header),
        )
        .child(hairline(0.0))
        .child(
            super::surface::form_scroll()
                .test_id("task-body-scroll")
                .element_ref(&body_ref)
                .on_scroll(move |event: &nsh_core::element::ScrollEvent| {
                    if record && mode() == SheetMode::Detail && !restoring.get_untracked() {
                        crate::shell::presentation::record_scroll(event.offset.y.0);
                    }
                })
                .flex_shrink(1.0)
                .style_when(fills, |s| s.flex_1())
                .min_h(px(0.0))
                .child(
                    view()
                        .px(px(space::GUTTER))
                        .py(move || px(if tight() { 8.0 } else { 12.0 }))
                        .child(body),
                ),
        )
        .child(
            view()
                .test_id("task-actions")
                .flex_shrink(0.0)
                .px(px(space::GUTTER))
                .pt(move || px(if tight() { 4.0 } else { 8.0 }))
                .pb(move || px(safe_area().bottom.0 + if tight() { 6.0 } else { 12.0 }))
                .child(super::toast::toast_inline())
                .child(actions),
        );
    if let Some(host) = use_context::<TaskHost>() {
        let close: Rc<dyn Fn()> = Rc::new(close);
        host.close.replace(Some(close.clone()));
        cleanup(move || {
            if host.close.with(|handler| {
                handler
                    .as_ref()
                    .is_some_and(|handler| Rc::ptr_eq(handler, &close))
            }) {
                host.close.replace(None);
            }
        });
        layout.into_element()
    } else {
        shell_with_height(role, open, move |_| close(), layout, height).into_element()
    }
}

/// The native sheet already lifts with the keyboard. Its content must fit
/// the same remaining space; never reserve a keyboard before one is visible.
const GRABBER_HEIGHT: f32 = 20.0;

fn height_budget(mode: SheetMode) -> f32 {
    let viewport = window().height.0;
    let area = safe_area();
    // NSH lifts its full-window modal by keyboard overlap *past* navigation
    // padding. The panel already pads that inset, so deduct it exactly once.
    // A resized surface with no keyboard overlap reports zero here.
    let lift = (keyboard_height().0 - area.bottom.0).max(0.0);
    // On a short window, reclaim the decorative gap, never the status inset.
    let top = if lift > 0.0 || viewport < 600.0 {
        area.top.0 + 4.0
    } else {
        area.top.0.max(viewport * 0.06)
    };
    let visible = (viewport - top - lift).max(0.0);
    match mode {
        SheetMode::Compact => visible.min(viewport * 0.76),
        SheetMode::Detail => visible,
        SheetMode::Editor => visible.min(viewport * 0.82),
    }
}

fn shell(
    open: impl Fn() -> bool + 'static,
    close: impl Fn(OpenChangeReason) + 'static,
    content: impl IntoElement,
) -> impl IntoElement {
    shell_with_height(ModalRole::General, open, close, content, || {
        height_budget(SheetMode::Detail)
    })
}

fn shell_with_height(
    role: ModalRole,
    open: impl Fn() -> bool + 'static,
    close: impl Fn(OpenChangeReason) + 'static,
    content: impl IntoElement,
    height: impl Fn() -> f32 + Copy + 'static,
) -> impl IntoElement {
    let lifecycle = use_context::<Lifecycle>();
    let opened = lifecycle.as_ref().map(|l| l.opened);
    let open = Rc::new(open);
    let requested = open.clone();
    let lease = crate::shell::presentation::modal_lease(role);
    let native_open = Rc::new(std::cell::Cell::new(false));
    let tracked_flag = native_open.clone();
    let tracked_lease = lease.clone();
    effect(move || {
        if requested() {
            tracked_lease(true);
        } else if !tracked_flag.get() {
            tracked_lease(false);
        }
    });
    let cleanup_lease = lease.clone();
    cleanup(move || cleanup_lease(false));
    let open_flag = native_open.clone();
    let open_lease = lease.clone();
    sheet()
        .open(move || Some(open()))
        .on_open(move |_: &()| {
            open_flag.set(true);
            open_lease(true);
            if let Some(opened) = opened {
                opened.try_set(true);
            }
        })
        .on_close(move |_: &()| {
            native_open.set(false);
            lease(false);
            if let Some(lifecycle) = &lifecycle
                && lifecycle.opened.try_set(false)
            {
                (lifecycle.closed)();
            }
        })
        .on_open_change(move |event: &SheetEvent| {
            if let SheetEvent::OpenChange(false, reason) = event {
                if matches!(reason, OpenChangeReason::Swipe) {
                    super::haptics::threshold();
                }
                close(*reason);
            }
        })
        .close_on_swipe(true)
        .backdrop_style(|s| s.bg(color::scrim()))
        .popup_style(|s| {
            material::dialog_finish(s)
                .rounded_t(px(radius::SHEET))
                .border_curve(BorderCurve::Continuous)
        })
        .child(
            view()
                .test_id("task-sheet")
                .max_h(move || px(height()))
                .child(
                    view()
                        .w(px(38.0))
                        .h(px(4.0))
                        .mt_2()
                        .mb(px(2.0))
                        .self_center()
                        .rounded_full()
                        .bg(color::muted().opacity(0.42))
                        .accessibility_elements_hidden(true),
                )
                .child(content),
        )
}

/// Refined 32 pt circular sheet close button with a full 48 pt touch area.
pub fn sheet_close(
    label: impl Fn() -> SharedString + 'static,
    close: impl Fn() + 'static,
) -> ButtonElement {
    sheet_navigation(Icon::Close, label, close)
}

pub fn sheet_back(
    label: impl Fn() -> SharedString + 'static,
    back: impl Fn() + 'static,
) -> ButtonElement {
    sheet_navigation(Icon::ChevronLeft, label, back)
}

fn sheet_navigation(
    glyph: Icon,
    label: impl Fn() -> SharedString + 'static,
    close: impl Fn() + 'static,
) -> ButtonElement {
    let visual = 32.0;
    let slop = (size::TOUCH - visual) / 2.0;
    let scale = animated_value(1.0);
    button()
        .on_press(close)
        .accessibility_label(move || Some(label()))
        .on_press_down(move || {
            if !reduce_motion() {
                scale.spring(motion::PRESS_SCALE_ICON, motion::PRESS);
            }
        })
        .on_press_up(move || {
            if !reduce_motion() {
                scale.spring(1.0, motion::PRESS);
            }
        })
        .bind_scale(&scale)
        .size(px(visual))
        .hit_slop(EdgeInsets::all(px(slop)))
        .items_center()
        .justify_center()
        .rounded_full()
        .border(px(HAIRLINE))
        .border_color(color::line())
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(color::sunken()))
        .active(|s| s.bg(color::sunken()))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::ink()))
        .child(icon(glyph, 17.0, color::ink()))
}

pub(crate) fn header_title(
    title: impl Fn() -> SharedString + 'static,
    subtitle: Option<Box<dyn Fn() -> SharedString>>,
) -> View {
    view()
        .flex_1()
        .min_w(px(0.0))
        .gap(px(2.0))
        .child(
            text(title)
                .typo(Type::Title)
                .text_color(color::ink())
                .role(AccessibilityRole::Header),
        )
        .child(subtitle.map(|sub| {
            text(sub)
                .typo(Type::Caption)
                .tabular_nums()
                .text_color(color::muted())
        }))
}

/// A simple reading sheet with its close action at the trailing edge.
pub fn sheet_header(
    title: impl Fn() -> SharedString + 'static,
    subtitle: Option<Box<dyn Fn() -> SharedString>>,
    close_label: impl Fn() -> SharedString + 'static,
    close: impl Fn() + 'static,
) -> View {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(header_title(title, subtitle))
        .child(sheet_close(close_label, close))
}

/// An editing workflow: a genuine nested step has a leading Back arrow.
/// Otherwise the trailing Close control asks the same guarded Cancel action.
pub(crate) fn step_header(
    title: impl Fn() -> SharedString + 'static,
    is_step: impl Fn() -> bool + Copy + 'static,
    close: impl Fn() + Copy + 'static,
) -> View {
    navigable_header(title, is_step, || crate::i18n::s().cancel.into(), close)
}

pub(crate) fn navigable_header(
    title: impl Fn() -> SharedString + 'static,
    is_step: impl Fn() -> bool + Copy + 'static,
    close_label: impl Fn() -> SharedString + Copy + 'static,
    close: impl Fn() + Copy + 'static,
) -> View {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(when(is_step, move || {
            sheet_back(|| crate::i18n::s().back.into(), close)
        }))
        .child(header_title(title, None))
        .child(when(
            move || !is_step(),
            move || sheet_close(close_label, close),
        ))
}
