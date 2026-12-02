//! The app's bottom sheet: `nsh_base`'s sheet (slide, backdrop, Escape,
//! back, swipe down) in the app's surface, with a grabber, the safe area
//! and the keyboard taken into account.

use nsh_base::{ButtonElement, OpenChangeReason, SheetEvent, button, sheet};
use nsh_core::prelude::*;
use std::rc::Rc;

#[derive(Clone)]
struct Lifecycle {
    opened: Signal<bool>,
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

#[derive(Clone)]
struct ConversationKeyboard;

#[derive(Clone)]
struct KeyboardBudget(Rc<dyn Fn() -> bool>);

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
    let requested = Rc::new(requested);
    let render = Rc::new(render);
    let mounted = signal(None::<T>);
    let watch = requested.clone();
    let host = use_context::<TaskHost>();
    let embedded = host.is_some();
    effect(move || {
        if let Some(next) = watch() {
            mounted.set(Some(next));
        } else if host.as_ref().is_some_and(|h| (h.open)()) {
            // Inner Back changes only the frame; closing the host retains it.
            mounted.set(None);
        }
    });
    dynamic(move || {
        let Some(value) = mounted.get() else {
            return view().into_element();
        };
        let requested = requested.clone();
        let render = render.clone();
        untracked(move || {
            if !embedded {
                provide_context(Lifecycle {
                    opened: signal(false),
                    closed: Rc::new(move || {
                        if requested().is_none() {
                            mounted.set(None);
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
                spawn(async move {
                    next_frame().await;
                    if lifecycle.opened.get_untracked() {
                        target.focus();
                    }
                });
            }
        });
    }
    target
}

pub fn is_task_panel() -> bool {
    use_context::<TaskHost>().is_some()
}

/// Reserve space in advance for text-first panels. Forms with a fixed receipt
/// can use the space above the visible keyboard until entry actually starts.
pub(crate) fn reserve_keyboard_when(reserve: impl Fn() -> bool + 'static) {
    provide_context(KeyboardBudget(Rc::new(reserve)));
}

/// One native sheet for a menu and all of its task panels. Embedded task sheets
/// contribute their layout and dismissal guard without making another overlay.
/// A reading panel can use the full sheet. Switching to entry reserves the
/// keyboard's space using the same native host, without stacked overlays.
pub fn task_host_with_keyboard(
    open: impl Fn() -> bool + Copy + 'static,
    close: impl Fn() + Copy + 'static,
    editing: impl Fn() -> bool + Copy + 'static,
    content: impl Fn() -> AnyElement + 'static,
) -> impl IntoElement {
    retained(
        move || open().then_some(()),
        move |_| {
            reserve_keyboard_when(editing);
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
    material::{self, Glass},
    surface::{HAIRLINE, hairline, row_button},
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
        scroll().flex_shrink(1.0).child(
            view()
                .px(px(space::GUTTER))
                .pt_2()
                .pb_safe_area_plus(px(16.0))
                .gap_4()
                .child(content),
        ),
    )
}

/// A task sheet with a fixed header and actions; only its body scrolls.
/// The available height excludes the keyboard, including on small phones.
pub fn task_sheet(
    open: impl Fn() -> bool + 'static,
    close: impl Fn() + 'static,
    header: impl IntoElement,
    body: impl IntoElement,
    actions: impl IntoElement,
) -> impl IntoElement {
    task_layout(open, close, header, body, actions, || Some(540.0))
}

/// Content-led capture: short drafts stay compact; long results scroll under
/// the fixed header and action. The keyboard limits the same available space.
pub fn fitted_task_sheet(
    open: impl Fn() -> bool + 'static,
    close: impl Fn() + 'static,
    header: impl IntoElement,
    body: impl IntoElement,
    actions: impl IntoElement,
) -> impl IntoElement {
    task_layout(open, close, header, body, actions, || None)
}

/// Capture starts content-sized. A conversation occupies the available screen
/// above the live keyboard, including when reopened directly into review.
pub fn conversation_sheet(
    open: impl Fn() -> bool + 'static,
    close: impl Fn() + 'static,
    expanded: impl Fn() -> bool + Copy + 'static,
    header: impl IntoElement,
    body: impl IntoElement,
    actions: impl IntoElement,
) -> impl IntoElement {
    provide_context(ConversationKeyboard);
    task_layout(open, close, header, body, actions, move || {
        expanded().then_some(f32::INFINITY)
    })
}

fn task_layout(
    open: impl Fn() -> bool + 'static,
    close: impl Fn() + 'static,
    header: impl IntoElement,
    body: impl IntoElement,
    actions: impl IntoElement,
    fill_height: impl Fn() -> Option<f32> + Copy + 'static,
) -> impl IntoElement {
    // One height calculation, shared with the outer shell. The grabber uses 20pt.
    let planned = untracked(planned_keyboard);
    let height = height_budget(planned);
    let available = move || (height() - 20.0).max(100.0);
    let layout = view()
        .max_h(move || px(available()))
        .style_when(
            move || fill_height().is_some(),
            move |s| s.h(move || px(available().min(fill_height().unwrap_or_default()))),
        )
        .child(
            view()
                .test_id("task-header")
                .flex_shrink(0.0)
                .px(px(space::GUTTER))
                .pt_2()
                .pb(px(10.0))
                .child(header),
        )
        .child(hairline(0.0))
        .child(
            view()
                .relative()
                .flex_shrink(1.0)
                .style_when(move || fill_height().is_some(), |s| s.flex_1())
                .min_h(px(0.0))
                .child(
                    scroll()
                        .test_id("task-body-scroll")
                        .flex_shrink(1.0)
                        .style_when(move || fill_height().is_some(), |s| s.flex_1())
                        .min_h(px(0.0))
                        .child(view().px(px(space::GUTTER)).py(px(12.0)).child(body)),
                )
                .child(
                    view()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top_0()
                        .h(px(10.0))
                        .pointer_events(PointerEvents::None)
                        .accessibility_elements_hidden(true)
                        .bg_linear_to_b()
                        .gradient_from(color::SURFACE)
                        .gradient_to(color::SURFACE.opacity(0.0)),
                )
                .child(
                    view()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(10.0))
                        .pointer_events(PointerEvents::None)
                        .accessibility_elements_hidden(true)
                        .bg_linear_to_t()
                        .gradient_from(color::SURFACE)
                        .gradient_to(color::SURFACE.opacity(0.0)),
                ),
        )
        .child(
            view()
                .test_id("task-actions")
                .flex_shrink(0.0)
                .px(px(space::GUTTER))
                .pt_2()
                .pb_safe_area_plus(px(12.0))
                .child(actions)
                .child(super::toast::toast_view(|| 68.0)),
        );
    if let Some(host) = use_context::<TaskHost>() {
        host.close.replace(Some(Rc::new(close)));
        layout.into_element()
    } else {
        shell(open, move |_| close(), layout).into_element()
    }
}

/// Space kept between a sheet and the keyboard above it.
const KEYBOARD_GAP: f32 = 20.0;
/// Before the keyboard has ever shown, the share of the window it is
/// assumed to cover.
const KEYBOARD_GUESS: f32 = 0.38;

fn height_budget(planned: Option<f32>) -> impl Fn() -> f32 + Copy {
    let conversation = use_context::<ConversationKeyboard>().is_some();
    let budget = stored(use_context::<KeyboardBudget>());
    move || {
        if conversation || budget.with(|b| b.as_ref().is_some_and(|b| !(b.0)())) {
            (window().height.0 * 0.92 - keyboard_height().0).max(140.0)
        } else {
            sheet_height(planned)
        }
    }
}

/// The keyboard height a sheet plans for, read once when it opens so the
/// sheet keeps its size: the last height the keyboard reached, if it has
/// shown. Without one, [`sheet_height`] guesses from the current window.
fn planned_keyboard() -> Option<f32> {
    Some(crate::data::keyboard::last_height()).filter(|h| *h > 0.0)
}

/// A sheet's height limit. It already leaves room for the planned keyboard,
/// so the native sheet can lift its panel without resizing the scroll area and
/// actions on every frame of the keyboard's motion. Only a keyboard taller
/// than planned (a larger input method) still shrinks it.
fn sheet_height(planned: Option<f32>) -> f32 {
    let window = window().height.0;
    let top = window * 0.92;
    let planned = planned.unwrap_or(window * KEYBOARD_GUESS);
    let keyboard = keyboard_height().0;
    let live = if keyboard > 0.0 {
        top - keyboard - KEYBOARD_GAP
    } else {
        top
    };
    (top - planned - KEYBOARD_GAP).min(live).max(140.0)
}

/// Where a sheet's panel stands above the bottom of its dialog's root, given
/// the root's measured height. NSH presents every sheet in a dialog;
/// on Android that window lays its root out above the keyboard, yet
/// `nsh_base` still lifts the panel by the keyboard the activity reports,
/// so the sheet floated a keyboard's height above it. The intended place is
/// `nsh_base`'s own: the panel's bottom inset padding (kept for the
/// navigation bar) behind the keyboard, which covers that bar, so the
/// content ends just above it. Measured from a root that already ends
/// `shrunk` above the window's bottom, that is `nsh_base`'s lift less the
/// shrink; the shrink also stands in for a keyboard the activity does not
/// report. A host that does not shrink the root keeps `nsh_base`'s lift.
/// The panel moves; it never resizes with the keyboard.
fn panel_bottom(root_height: Option<f32>) -> f32 {
    let shrunk = root_height.map_or(0.0, |h| (window().height.0 - h).max(0.0));
    let keyboard = keyboard_height().0.max(shrunk);
    (keyboard - safe_area().bottom.0).max(0.0) - shrunk
}

fn shell(
    open: impl Fn() -> bool + 'static,
    close: impl Fn(OpenChangeReason) + 'static,
    content: impl IntoElement,
) -> impl IntoElement {
    let lifecycle = use_context::<Lifecycle>();
    let live_keyboard = use_context::<ConversationKeyboard>().is_some();
    let opened = lifecycle.as_ref().map(|l| l.opened);
    let planned = untracked(planned_keyboard);
    let height = height_budget(planned);
    // The dialog root's height, from an overlay that covers it.
    let root = signal(None::<f32>);
    sheet()
        .open(move || Some(open()))
        .on_open(move |_: &()| {
            if let Some(opened) = opened {
                opened.set(true);
            }
        })
        .on_close(move |_: &()| {
            if let Some(lifecycle) = &lifecycle {
                lifecycle.opened.set(false);
                (lifecycle.closed)();
            }
        })
        .on_open_change(move |event: &SheetEvent| {
            if let SheetEvent::OpenChange(false, reason) = event {
                if live_keyboard && *reason == OpenChangeReason::Cancel && keyboard_height().0 > 0.0
                {
                    dismiss_keyboard();
                } else {
                    close(*reason);
                }
            }
        })
        .close_on_swipe(true)
        .backdrop_style(|s| s.bg(color::SCRIM))
        .popup_style(|s| {
            material::glass(s, Glass::Sheet)
                .rounded_t(px(radius::SHEET))
                .border_curve(BorderCurve::Continuous)
                .border_t(px(0.75))
                .border_color(color::LINE)
                .dark(|d| d.border_color(color::GLASS_EDGE))
                .bottom(move || px(panel_bottom(root.get())))
        })
        .child(
            overlay()
                .absolute()
                .inset_0()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .on_layout(move |frame: &Bounds<Points>| root.set(Some(frame.size.height.0))),
        )
        .child(
            view()
                .test_id("task-sheet")
                .max_h(move || px(height()))
                .child(
                    view()
                        .w(px(34.0))
                        .h(px(4.0))
                        .mt_2()
                        .mb(px(2.0))
                        .self_center()
                        .rounded_full()
                        .bg(color::LINE_STRONG)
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
        .bg(color::SURFACE_2)
        .border(px(HAIRLINE))
        .border_color(color::LINE)
        .transition_colors()
        .duration(motion::INSTANT)
        .hover(|s| s.bg(color::SUNKEN))
        .active(|s| s.bg(color::SUNKEN))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(color::INK))
        .child(icon(Icon::Close, 15.0, color::MUTED))
}

/// Standard sheet header: Title + optional Caption subtitle + circular close button.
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
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    text(title)
                        .typo(Type::Title)
                        .text_color(color::INK)
                        .role(AccessibilityRole::Header),
                )
                .child(subtitle.map(|sub| {
                    text(sub)
                        .typo(Type::Caption)
                        .tabular_nums()
                        .text_color(color::MUTED)
                })),
        )
        .child(sheet_close(close_label, close))
}

/// Standard grouped action list inside an Action Menu sheet, with indented
/// 0.5 pt hairlines between consecutive rows.
pub fn action_menu_group(
    title: impl Fn() -> &'static str + 'static,
    rows: Vec<AnyElement>,
) -> View {
    view()
        .gap_1()
        .child(
            text(title)
                .typo(Type::Caption)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color::MUTED)
                .role(AccessibilityRole::Header),
        )
        .child(
            view().children(
                rows.into_iter()
                    .enumerate()
                    .map(|(idx, row)| view().child((idx > 0).then(|| hairline(42.0))).child(row)),
            ),
        )
}

/// Standard row inside an [`action_menu_group`]: 28 pt icon column, title,
/// optional subtitle note, optional count, and a quiet FAINT chevron.
pub fn action_menu_row(
    glyph: Icon,
    label: impl Fn() -> &'static str + 'static,
    note: Option<fn() -> &'static str>,
    count: Option<usize>,
    press: impl Fn() + 'static,
) -> AnyElement {
    row_button(press)
        .mx(px(-8.0))
        .px(px(8.0))
        .py_2()
        .rounded(px(radius::FIELD))
        .min_h(px(54.0))
        .gap(px(14.0))
        .child(
            view()
                .w(px(28.0))
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .child(icon(glyph, 20.0, color::MUTED)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(text(label).typo(Type::Headline).text_color(color::INK))
                .child(note.map(|n| text(n).typo(Type::Caption).text_color(color::MUTED))),
        )
        .child(count.map(|n| {
            text(n.to_string())
                .typo(Type::Subhead)
                .tabular_nums()
                .text_color(color::MUTED)
        }))
        .child(icon(Icon::ChevronRight, 15.0, color::FAINT))
        .into_element()
}
