//! The home, at the bottom of the navigation stack: the four tabs over one
//! canvas (each kept alive while hidden, so its scroll position stays), a
//! floating glass tab bar beside the one conversation button, and the sheets any
//! tab can open. Pages pushed over the home cover the bar.

use nsh_base::nav_page;
use nsh_core::{
    element::{Easing, NavPage},
    prelude::*,
};

use super::{
    dock::{self, tab_index, tab_name},
    parts::status_bar,
    records::records_tab,
    records_jump::jump_sheet,
    today::{body_overview, garmin_sheet, today_tab, weight_editor},
    week_review::review_tab,
};
use crate::{
    data::incoming::{self, Opened},
    domain::meal::Day,
    i18n::s,
    nav::{self, Route, Tab},
    ui::{
        color, motion,
        sheet::{bottom_sheet, retained, task_host_with_keyboard},
        toast::{show_toast, toast_host},
    },
};

/// The bar's gap above the safe area.
pub(super) const DOCK_GAP: f32 = 14.0;

#[derive(Clone, PartialEq)]
enum BodyPanel {
    Overview(Day),
    Edit(Day),
}

/// Top edge of the dock, measured from the bottom of the home surface.
pub(crate) fn dock_top_inset() -> f32 {
    dock::BAR + DOCK_GAP + safe_area().bottom.0
}

/// The sheets the home owns, for its tabs to open (context).
#[derive(Clone, Copy)]
pub struct Sheets {
    /// The day whose weight the editor shows.
    pub weight: Signal<Option<Day>>,
    /// Today opens an overview before editing an individual day's weight.
    pub body: Signal<Option<Day>>,
    /// Empty id creates a transaction; an existing id opens its editor.
    pub finance: Signal<Option<String>>,
    /// The day whose Garmin summary the sheet shows.
    pub garmin: Signal<Option<Day>>,
    /// The Records calendar for going to a day.
    pub jump: Signal<bool>,
    /// The day Records should scroll to, set by the calendar.
    pub jump_to: Signal<Option<Day>>,
    /// The day Records should focus filtered to transactions (e.g., from Today's spending).
    pub jump_transactions: Signal<Option<Day>>,
}

impl Sheets {
    /// Whether a home sheet is showing (tracked); it may hold unsaved input.
    pub(super) fn any_open(&self) -> bool {
        self.weight.with(Option::is_some)
            || self.body.with(Option::is_some)
            || self.finance.with(Option::is_some)
            || self.garmin.with(Option::is_some)
            || self.jump.get()
    }
}

impl Sheets {
    /// The home's sheets; only the home's tabs call it.
    pub fn get() -> Self {
        use_context::<Sheets>().expect("the home provides its sheets")
    }
}

/// Shows what another app shared. A statement opens its review at once;
/// pushing a page closes nothing. The capture draft (unsent) and notices
/// show on the home, so they wait until no page or home sheet covers it:
/// nothing unsaved is closed and every notice is seen.
fn open_shared(sheets: Sheets) {
    effect(move || {
        let Some(opened) = incoming::request() else {
            return;
        };
        if opened != Opened::Statement && (!nav::open().is_empty() || sheets.any_open()) {
            return;
        }
        untracked(|| {
            incoming::clear();
            match opened {
                Opened::Statement => nav::push(Route::StatementImport),
                Opened::Capture(id) => {
                    if let Err(problem) = crate::data::assistant::open_capture_session(&id) {
                        show_toast(problem, None);
                    }
                }
                Opened::StatementBusy => show_toast(s().incoming_statement_busy(), None),
                Opened::Unsupported => show_toast(s().incoming_unsupported(), None),
            }
        });
    });
}

pub fn home_page() -> NavPage {
    let sheets = Sheets {
        weight: signal(None),
        body: signal(None),
        finance: crate::pages::finance::record_signal(),
        garmin: signal(None),
        jump: signal(false),
        jump_to: signal(None),
        jump_transactions: signal(None),
    };
    provide_context(sheets);
    open_shared(sheets);
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    crate::preview::home_opened(sheets.jump, sheets.jump_to, sheets.finance);
    nav_page()
        .title(|| SharedString::from(tab_name(nav::tab())))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            view()
                .flex_1()
                .bg(color::CANVAS)
                .child(crate::ui::surface::light_field())
                .child(pane(Tab::Today, tab_content(Tab::Today, today_tab)))
                .child(pane(Tab::Records, tab_content(Tab::Records, records_tab)))
                .child(pane(
                    Tab::Assets,
                    tab_content(Tab::Assets, super::assets::assets_tab),
                ))
                .child(pane(Tab::Review, tab_content(Tab::Review, review_tab)))
                .child(dock::dock(sheets))
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .pointer_events(PointerEvents::BoxNone)
                        .style_when(
                            move || {
                                #[cfg(feature = "extensions")]
                                if crate::ui::ext_view::event_sheet_open() {
                                    return true;
                                }
                                sheets.finance.get().is_some()
                                    || sheets.body.get().is_some()
                                    || sheets.weight.get().is_some()
                            },
                            |s| s.hidden(),
                        )
                        .child(toast_host(|| dock_top_inset() + 12.0)),
                )
                .child(body_sheet(sheets.body, sheets.weight))
                .child(bottom_sheet(
                    move || sheets.garmin.with(Option::is_some),
                    move || sheets.garmin.set(None),
                    garmin_sheet(sheets.garmin),
                ))
                .child(bottom_sheet(
                    move || sheets.jump.get(),
                    move || sheets.jump.set(false),
                    jump_sheet(sheets),
                )),
        )
}

/// Read-first exact-day body details and their explicit edit share one native host.
pub(in crate::pages) fn body_sheet(
    body: Signal<Option<Day>>,
    weight: Signal<Option<Day>>,
) -> impl IntoElement {
    // Keep the departing editor's keyboard budget until the native exit completes.
    let editing = signal(false);
    task_host_with_keyboard(
        move || weight.get().is_some() || body.get().is_some(),
        move || {
            weight.set(None);
            body.set(None);
        },
        move || editing.get(),
        move || {
            retained(
                move || {
                    weight
                        .get()
                        .map(BodyPanel::Edit)
                        .or_else(|| body.get().map(BodyPanel::Overview))
                },
                move |panel| match panel {
                    BodyPanel::Edit(_) => {
                        editing.set(true);
                        weight_editor(weight, body).into_element()
                    }
                    BodyPanel::Overview(day) => {
                        editing.set(false);
                        body_overview(day, body, weight).into_element()
                    }
                },
            )
            .into_element()
        },
    )
}

/// The shell owns the four questions and navigation. An owner-selected
/// extension may implement the entire content of one tab.
fn tab_content<E: IntoElement + 'static>(tab: Tab, native: impl Fn() -> E + 'static) -> AnyElement {
    #[cfg(not(feature = "extensions"))]
    {
        let _ = tab;
        native().into_element()
    }
    #[cfg(feature = "extensions")]
    {
        let page_tab = crate::data::extensions::tab_provider::from_tab(tab);
        let selected = computed(move || crate::data::extensions::tab_provider::available(page_tab));
        dynamic(move || match selected.get() {
            Some(id) => extension_tab(tab, page_tab, id),
            None => native().into_element(),
        })
        .into_element()
    }
}

#[cfg(feature = "extensions")]
fn extension_tab(tab: Tab, page_tab: navi_extensions::PageTab, id: String) -> AnyElement {
    use crate::{
        data::extensions::{self, tab_provider},
        i18n::catalog::copy,
        ui::{Btn, Icon, Type, Typo, space, toolbar::ToolbarIcon},
    };
    let provider = extensions::get(&id)
        .map(|ext| ext.manifest().name.clone())
        .unwrap_or_default();
    let list = element_ref();
    let seen = stored(untracked(|| nav::retap_count(tab)));
    effect(move || {
        let count = nav::retap_count(tab);
        if count != seen.replace(count) {
            list.scroll_to(
                nsh_core::geometry::Point {
                    x: px(0.0),
                    y: px(0.0),
                },
                !untracked(reduce_motion),
            );
        }
    });
    scroll()
        .flex_1()
        .element_ref(&list)
        .on_scroll(dock::follow_scroll())
        .child(
            view()
                .px(px(space::GUTTER))
                .pt_safe_area_plus(px(12.0))
                .pb(move || px(dock_top_inset() + 28.0))
                .gap_4()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            view()
                                .flex_1()
                                .gap_1()
                                .child(
                                    text(move || tab_name(tab))
                                        .typo(Type::LargeTitle)
                                        .text_color(color::INK)
                                        .role(AccessibilityRole::Header),
                                )
                                .child(text(provider).typo(Type::Subhead).text_color(color::MUTED)),
                        )
                        .child(
                            ToolbarIcon::new(Icon::Sliders, || s().settings.into())
                                .on_press(|| nav::push(Route::Settings)),
                        ),
                )
                .child(
                    Btn::ghost()
                        .label(|| copy("Use default page", "恢复默认页面").into())
                        .on_press(move || {
                            if let Err(error) = tab_provider::choose(page_tab, None) {
                                show_toast(error, None);
                            }
                        }),
                )
                .child(crate::ui::ext_view::mounted_slot(
                    navi_extensions::Slot::ExtensionPage,
                    move || navi_extensions::Scope::Tab { tab: page_tab },
                    Some(id),
                )),
        )
        .into_element()
}

/// A tab's content, laid out only while it is chosen. Content scrolls
/// beneath the glass dock; the tab's tail keeps its own clearance. A chosen
/// tab fades in over the previous one, quick enough to read as a state
/// change rather than a wait.
fn pane(tab: Tab, content: impl IntoElement) -> impl IntoElement {
    let shown = animated_value(1.0);
    let mounted = stored(false);
    let was_index = stored(untracked(|| tab_index(nav::tab())));
    // The incoming pane arrives from where the user went: right for a step
    // right, left for a step left, so the tabs read as places on one line.
    let slide = animated_value(0.0);
    effect(move || {
        let now = nav::tab();
        let prev = was_index.replace(tab_index(now));
        if now != tab {
            return;
        }
        if !mounted.replace(true) {
            return; // The first tab is already on screen; it does not arrive.
        }
        if reduce_motion() {
            shown.set(1.0);
            slide.set(0.0);
            return;
        }
        shown.set(0.0);
        slide.set(if tab_index(now) >= prev { 12.0 } else { -12.0 });
        shown.timing(1.0, motion::FAST, Easing::EaseOut);
        slide.timing(0.0, motion::FAST, motion::SETTLE);
    });
    view()
        .absolute()
        .inset_0()
        .bind_opacity(&shown)
        .bind_translate_x(&slide)
        .style_when(move || nav::tab() != tab, |s| s.hidden())
        .accessibility_elements_hidden(move || nav::tab() != tab)
        .child(content)
}
