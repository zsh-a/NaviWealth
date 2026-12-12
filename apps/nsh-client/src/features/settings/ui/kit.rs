//! Shared layouts for settings navigation and explicit decisions.

use nsh_base::{button, collapsible, nav_page};
use nsh_core::{element::NavPage, prelude::*};

use crate::{
    i18n::s,
    shell::{components::parts::status_bar, nav},
    ui::{
        Icon, Type, Typo, color, compact, icon, space,
        surface::{group_label, hairline, inset_hairline, viewport},
        theme::motion,
        toolbar::ToolbarIcon,
    },
};

pub(crate) fn header(
    title: impl Fn() -> SharedString + 'static,
    back: impl Fn() + 'static,
) -> View {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .pt_safe_area_plus(px(6.0))
        .pb(px(6.0))
        .px(px(space::GUTTER))
        .style_with(crate::ui::material::page_header_face)
        .z_index(1)
        .child(ToolbarIcon::new(Icon::ChevronLeft, || s().back.into()).on_press(back))
        .child(
            text(title)
                .test_id("page-title")
                .typo(Type::Title)
                .text_color(color::ink())
                .flex_1()
                .min_w(px(0.0))
                .role(AccessibilityRole::Header),
        )
}

fn content(body: impl IntoElement, footer: bool) -> impl IntoElement {
    crate::ui::surface::form_scroll()
        .test_id("settings-scroll")
        .flex_1()
        .min_h(px(0.0))
        .child(
            view()
                .px(px(space::GUTTER))
                .pt_3()
                .pb(move || {
                    px(if footer {
                        16.0
                    } else {
                        safe_area().bottom.0 + 24.0
                    })
                })
                .gap(px(20.0))
                .child(body),
        )
}

/// A read-only or immediately applied settings page with one scroll body.
pub(crate) fn page(
    title: impl Fn() -> &'static str + Copy + 'static,
    body: impl IntoElement,
) -> NavPage {
    page_with_tabs(title, None::<View>, body)
}

pub(crate) fn page_with_tabs(
    title: impl Fn() -> &'static str + Copy + 'static,
    tabs: Option<impl IntoElement>,
    body: impl IntoElement,
) -> NavPage {
    nav_page()
        .title(move || SharedString::from(title()))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            viewport()
                .child(header(move || title().into(), nav::pop))
                .child(tabs)
                .child(content(body, false)),
        )
}

/// A settings page with a local task sheet mounted beside the scroll body.
pub(crate) fn page_with_overlay(
    title: impl Fn() -> &'static str + Copy + 'static,
    back: impl Fn() + Copy + 'static,
    body: impl IntoElement,
    overlay: impl IntoElement,
) -> NavPage {
    nav_page()
        .title(move || SharedString::from(title()))
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(false)
        .on_back_press(back)
        .child(
            viewport()
                .child(header(move || title().into(), back))
                .child(content(body, false))
                .child(overlay),
        )
}

/// An explicit-save editor. Header and Android Back use the same guard; the
/// caller supplies the safe-area-aware footer to keep the primary action visible.
pub(crate) fn form_page(
    title: impl Fn() -> &'static str + Copy + 'static,
    back: impl Fn() + Copy + 'static,
    body: impl IntoElement,
    footer: impl IntoElement,
) -> NavPage {
    nav_page()
        .title(move || SharedString::from(title()))
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(false)
        .on_back_press(back)
        .child(
            viewport()
                .child(header(move || title().into(), back))
                .child(content(body, true))
                .child(footer),
        )
}

/// Managed extension settings and signed reviews retain their dynamic title,
/// review footer, and overlay while sharing the settings reading plane.
pub(crate) fn managed_page(
    title: impl Fn() -> SharedString + Clone + 'static,
    back: impl Fn() + Copy + 'static,
    body: impl IntoElement,
    footer: impl IntoElement,
    overlay: impl IntoElement,
) -> NavPage {
    nav_page()
        .title(title.clone())
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(false)
        .on_back_press(back)
        .child(
            viewport()
                .child(header(title, back))
                .child(content(body, false))
                .child(footer)
                .child(overlay),
        )
}

/// One related group, with the heading outside its single surface.
pub(crate) fn section(
    title: impl Fn() -> &'static str + 'static,
    body: impl IntoElement,
) -> impl IntoElement {
    view().gap_2().child(group_label(title)).child(body)
}

/// Row separators align with the title, after the shared glyph slot.
const ROW_DIVIDER_INSET: f32 = compact::INSET + compact::GLYPH_SLOT + compact::GAP;

pub(crate) fn row_divider() -> impl IntoElement {
    inset_hairline(ROW_DIVIDER_INSET, compact::INSET)
}

/// Settings navigate through a single row with a trailing, adaptive state.
pub(crate) fn entry_list_row(
    glyph: Icon,
    title: impl Fn() -> &'static str + Copy + 'static,
    summary: impl Fn() -> String + Copy + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
    press: impl Fn() + 'static,
) -> impl IntoElement {
    let summary = computed(summary);
    let tint = computed(tint);
    compact::row(press)
        .accessibility_label(move || Some(format!("{}, {}", title(), summary.get()).into()))
        .child(compact::glyph(glyph))
        .child(compact::title_status(
            move || title().to_owned(),
            move || summary.get(),
            move || tint.get(),
        ))
        .child(icon(Icon::ChevronRight, 15.0, color::faint()))
}

/// A disclosure inside a shared settings surface.
pub(crate) fn setting_details_row(
    glyph: Icon,
    label: impl Fn() -> &'static str + Copy + 'static,
    summary: impl Fn() -> String + Copy + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
    open: Signal<bool>,
    content: impl IntoElement,
) -> impl IntoElement {
    let summary = computed(summary);
    let tint = computed(tint);
    collapsible()
        .open(move || open.get())
        .reveal(true)
        .content(
            view()
                .child(hairline(space::CARD))
                .child(view().px(px(space::CARD)).py_4().child(content)),
        )
        .child(
            button()
                .on_press(move || {
                    dismiss_keyboard();
                    open.update(|v| *v = !*v);
                })
                .accessibility_label(move || Some(format!("{}, {}", label(), summary.get()).into()))
                .expanded(move || Some(open.get()))
                .flex_row()
                .items_center()
                .gap(px(compact::GAP))
                .min_h(px(compact::ROW))
                .px(px(compact::INSET))
                .py(px(8.0))
                .transition_colors()
                .duration(motion::INSTANT)
                .hover(|s| s.bg(color::surface_2()))
                .active(|s| s.bg(color::sunken()))
                .focus_visible(|s| s.bg(color::surface_2()))
                .child(compact::glyph(glyph))
                .child(compact::title_status(
                    move || label().to_owned(),
                    move || summary.get(),
                    move || tint.get(),
                ))
                .child(crate::ui::surface::disclosure_chevron(open)),
        )
}
