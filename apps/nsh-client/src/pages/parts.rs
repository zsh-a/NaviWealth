//! What the pages share: the bar at the top of a pushed page and the bar
//! pinned to the bottom of a page, over its scrolling content.

use nsh_core::prelude::*;

use crate::{
    i18n::s,
    ui::{
        Icon, Type, Typo, color, space,
        toolbar::{BAR_CONTROL, ToolbarIcon},
    },
};

/// The height a [`bottom_bar`]'s controls take above the safe area.
pub const BOTTOM_BAR: f32 = 56.0 + 14.0;

/// The fade over the content just above a [`bottom_bar`]'s controls.
const FADE: f32 = 40.0;

/// A pushed page's top bar: a circular light-surface Back button, the title
/// centered, and an optional trailing control (or a matching spacer so the
/// title stays balanced). The page's system header is hidden, so this is what
/// every platform shows; the system back gesture and button still pop the page.
pub fn top_bar(
    title: impl Fn() -> SharedString + 'static,
    back: impl Fn() + 'static,
    trailing: Option<AnyElement>,
) -> View {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .pt_safe_area_plus(px(10.0))
        .pb(px(10.0))
        .px(px(space::GUTTER))
        .style_with(crate::ui::material::page_header_face)
        .z_index(1)
        .child(ToolbarIcon::new(Icon::ChevronLeft, || s().back.into()).on_press(back))
        .child(
            text(title)
                .test_id("page-title")
                .typo(Type::Headline)
                .text_color(color::INK)
                .number_of_lines(1)
                .text_center()
                .flex_1()
                .role(AccessibilityRole::Header),
        )
        .child(trailing.unwrap_or_else(|| view().size(px(BAR_CONTROL)).into_element()))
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
        .gradient_from(color::CANVAS)
        .gradient_via(color::CANVAS.opacity(0.92))
        .gradient_to(color::CANVAS.opacity(0.0))
        .child(content)
}

/// An in-flow, safe-area-aware footer for a full-page decision. The scroll
/// viewport ends above it: forms and permission rows cannot disappear under
/// the primary action, even with larger text.
pub(crate) fn task_footer(content: impl IntoElement) -> View {
    view()
        .flex_shrink_0()
        .px(px(space::GUTTER))
        .pt_2()
        .pb_safe_area_plus(px(12.0))
        .child(
            crate::ui::material::glass_float_face(
                view().rounded(px(crate::ui::radius::CARD)).p_3().gap_2(),
            )
            .child(content),
        )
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
