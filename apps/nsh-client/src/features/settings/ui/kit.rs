//! Shared layouts for settings navigation and explicit decisions.

use nsh_base::{button, nav_page};
use nsh_core::{element::NavPage, prelude::*};

use crate::{
    shell::{
        components::parts::{status_bar, top_bar},
        nav,
    },
    ui::{
        Icon, color, compact, icon, space,
        surface::{hairline, inset_hairline, viewport},
        theme::motion,
    },
};

fn content(body: impl IntoElement, footer: bool) -> impl IntoElement {
    scrolling(body, footer, None)
}

fn scrolling(
    body: impl IntoElement,
    footer: bool,
    compact: Option<Signal<bool>>,
) -> impl IntoElement {
    crate::ui::surface::form_scroll()
        .on_scroll(move |event: &nsh_core::element::ScrollEvent| {
            if let Some(compact) = compact {
                // Resist jitter as a drag settles around the collapse point.
                let was = compact.get_untracked();
                let next = event.offset.y.0 > if was { 12.0 } else { 24.0 };
                if was != next {
                    compact.set(next);
                }
            }
        })
        .test_id("settings-scroll")
        .flex_1()
        .min_h(px(0.0))
        .child(
            view()
                .px(px(space::GUTTER))
                .pt_5()
                .pb(move || {
                    px(if footer {
                        16.0
                    } else {
                        safe_area().bottom.0 + 24.0
                    })
                })
                .gap(px(space::SECTION))
                .child(body),
        )
}

pub(crate) fn hub(
    title: impl Fn() -> &'static str + Copy + 'static,
    body: impl IntoElement,
) -> NavPage {
    let compact = signal(false);
    nav_page()
        .title(move || SharedString::from(title()))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            viewport()
                .child(crate::shell::components::parts::reading_bar(
                    move || title().into(),
                    nav::pop,
                    None,
                    Some(compact),
                    None,
                ))
                .child(scrolling(body, false, Some(compact))),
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
                .child(top_bar(move || title().into(), nav::pop, None))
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
                .child(top_bar(move || title().into(), back, None))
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
                .child(top_bar(move || title().into(), back, None))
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
    trailing: Option<AnyElement>,
) -> NavPage {
    nav_page()
        .title(title.clone())
        .header_visible(false)
        .status_bar(status_bar)
        .pop_on_back(false)
        .on_back_press(back)
        .child(
            viewport()
                .child(top_bar(title, back, trailing))
                .child(content(body, false))
                .child(footer)
                .child(overlay),
        )
}

/// A page of independent groups. The smaller spacing inside each group keeps
/// labels and explanatory text next to the controls they describe.
pub(crate) fn groups() -> View {
    view().gap(px(space::SECTION))
}

/// The label belongs to the page; the related controls share one surface.
pub(crate) fn section(
    title: impl Fn() -> &'static str + 'static,
    body: impl IntoElement,
) -> impl IntoElement {
    view()
        .gap_2()
        .child(crate::ui::surface::group_label(title))
        .child(crate::ui::surface::group().child(body))
}

/// Inputs need breathing room above the first label and below validation.
/// Unlike a clipped list, a form may host a calendar or an input overlay.
pub(crate) fn form_group() -> View {
    crate::ui::surface::card()
        .mx(px(-8.0))
        .px_3()
        .py_4()
        .gap_3()
}

pub(crate) fn form_section(
    title: impl Fn() -> &'static str + 'static,
    body: impl IntoElement,
) -> impl IntoElement {
    view()
        .gap_2()
        .child(crate::ui::surface::group_label(title))
        .child(form_group().child(body))
}

/// Row separators align with the title, after the shared glyph slot.
const ROW_DIVIDER_INSET: f32 = compact::GLYPH_SLOT + compact::GAP;

pub(crate) fn row_divider() -> impl IntoElement {
    inset_hairline(ROW_DIVIDER_INSET, 0.0)
}

/// Settings navigate through a single row with a trailing, adaptive state.
pub(crate) fn entry_list_row(
    glyph: Icon,
    title: impl Fn() -> &'static str + Copy + 'static,
    summary: impl Fn() -> String + Copy + 'static,
    tint: impl Fn() -> AdaptiveColor + Copy + 'static,
    press: impl Fn() + 'static,
) -> nsh_base::ButtonElement {
    let summary = computed(summary);
    let tint = computed(tint);
    compact::row(press)
        .accessibility_label(move || {
            let state = summary.get();
            Some(if state.is_empty() {
                title().into()
            } else {
                format!("{}, {state}", title()).into()
            })
        })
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
    crate::ui::surface::reveal(
        open,
        view()
            .child(hairline(0.0))
            .child(view().py_4().child(content)),
        button()
            .on_press(move || {
                dismiss_keyboard();
                haptic(Haptic::Selection);
                open.update(|v| *v = !*v);
            })
            .accessibility_label(move || Some(format!("{}, {}", label(), summary.get()).into()))
            .expanded(move || Some(open.get()))
            .flex_row()
            .items_center()
            .gap(px(compact::GAP))
            .min_h(px(compact::ROW))
            .py(px(8.0))
            .transition_colors()
            .duration(motion::INSTANT)
            .hover(|s| s.bg(color::surface_2()))
            .active(|s| s.bg(color::sunken()))
            .focus_visible(|s| s.bg(color::surface_2()))
            .child(compact::glyph(glyph))
            .child(compact::title_status(
                move || label().to_owned(),
                move || {
                    if open.get() {
                        String::new()
                    } else {
                        summary.get()
                    }
                },
                move || tint.get(),
            ))
            .child(crate::ui::surface::disclosure_chevron(open)),
    )
}
