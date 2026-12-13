//! What the pages share: the bar at the top of a pushed page and the bar
//! pinned to the bottom of a page, over its scrolling content.

use nsh_core::{TransformOrigin, prelude::*};

use crate::{
    i18n::s,
    ui::{Icon, Type, Typo, color, space, toolbar::ToolbarIcon},
};

/// The height a [`bottom_bar`]'s controls take above the safe area.
pub const BOTTOM_BAR: f32 = 56.0 + 14.0;

/// The fade over the content just above a [`bottom_bar`]'s controls.
const FADE: f32 = 40.0;

/// A pushed page's top bar: Back, a leading-aligned title, and an optional
/// trailing control. The page's system header is hidden, so this is what
/// every platform shows; the system back gesture and button still pop the page.
pub fn top_bar(
    title: impl Fn() -> SharedString + 'static,
    back: impl Fn() + 'static,
    trailing: Option<AnyElement>,
) -> View {
    reading_bar(title, back, trailing, None)
}

/// A hub or detail title contracts in place. Action hit areas never move.
pub fn reading_bar(
    title: impl Fn() -> SharedString + 'static,
    back: impl Fn() + 'static,
    trailing: Option<AnyElement>,
    compact: Option<Signal<bool>>,
) -> View {
    let heading = text(title)
        .test_id("page-title")
        .number_of_lines(2)
        .shrink_to_fit(0.78)
        .text_color(color::ink())
        .flex_1()
        .min_w(px(0.0))
        .role(AccessibilityRole::Header);
    // Keep the measured line breaks and the scroll origin stable during
    // contraction. Only the title moves; Back retains its full hit target.
    let heading = if let Some(compact) = compact {
        let ratio = Type::PageTitle.metrics().0 / Type::LargeTitle.metrics().0;
        let scale = animated_value(if compact.get_untracked() { ratio } else { 1.0 });
        effect(move || {
            let target = if compact.get() { ratio } else { 1.0 };
            if reduce_motion() {
                scale.set(target);
            } else {
                scale.timing(target, crate::ui::motion::REFLOW, crate::ui::motion::SETTLE);
            }
        });
        heading
            .typo(Type::LargeTitle)
            .transform_origin(TransformOrigin {
                x: px(0.0).into(),
                ..TransformOrigin::CENTER
            })
            .bind_scale(&scale)
    } else {
        heading.typo(Type::PageTitle)
    };
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .pt_safe_area_plus(px(8.0))
        .pb(px(8.0))
        .pl(px(space::GUTTER - 4.0))
        .pr(px(space::GUTTER))
        .style_with(crate::ui::material::page_header_face)
        .z_index(1)
        .child(ToolbarIcon::new(Icon::ChevronLeft, || s().back.into()).on_press(back))
        .child(heading)
        .child(trailing)
}

/// A bar pinned to the bottom of a page, fading the content that scrolls
/// under it into the canvas.
pub fn bottom_bar(content: impl IntoElement) -> View {
    view()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .pointer_events(PointerEvents::BoxNone)
        .pt(px(FADE))
        .px(px(space::GUTTER))
        .pb_safe_area_plus(px(14.0))
        .bg_linear_to_t()
        .gradient_from(color::canvas())
        .gradient_via(color::canvas().opacity(0.92))
        .gradient_to(color::canvas().opacity(0.0))
        .child(content)
}

/// An in-flow, safe-area-aware footer for a full-page decision. The scroll
/// viewport ends above it: forms and permission rows cannot disappear under
/// the primary action, even with larger text.
pub(crate) fn task_footer(content: impl IntoElement) -> View {
    view()
        .flex_shrink_0()
        .border_t(px(crate::ui::surface::HAIRLINE))
        .border_color(color::surface())
        .px(px(space::GUTTER))
        .pt_3()
        .pb_safe_area_plus(px(12.0))
        .bg(color::surface().opacity(0.88))
        .child(content)
}

/// Explicit-save forms share the same Back path for their header and system.
/// The dialog is scoped to this page; repeated presses cannot queue dialogs.
pub(crate) fn guarded_back(
    dirty: impl Fn() -> bool + Copy + 'static,
    blocked: impl Fn() -> bool + Copy + 'static,
    exit: impl Fn() + Copy + 'static,
) -> impl Fn() + Copy {
    let asking = signal(false);
    move || {
        if blocked() || asking.get_untracked() {
            return;
        }
        if !untracked(dirty) {
            exit();
            return;
        }
        dismiss_keyboard();
        asking.set(true);
        spawn(async move {
            let discard = crate::ui::confirm::destructive(
                s().discard_title,
                crate::i18n::catalog::copy(
                    "Changes in this form have not been saved.",
                    "此表单中的修改尚未保存。",
                ),
                s().keep_editing,
                s().discard,
            )
            .await;
            asking.try_set(false);
            if discard {
                exit();
            }
        });
    }
}

/// The status bar's icons for the page under them: dark on the light canvas,
/// light on the dark one (the pages draw their own header under it).
pub fn status_bar() -> StatusBarSetting {
    StatusBarSetting::from(if dark() {
        StatusBarStyle::Light
    } else {
        StatusBarStyle::Dark
    })
}

/// The space a page's scrolling content leaves under its last item so it
/// clears the [`bottom_bar`].
pub fn bottom_clearance() -> f32 {
    BOTTOM_BAR + FADE + safe_area().bottom.0 + 4.0
}
