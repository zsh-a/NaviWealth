//! The home, at the bottom of the navigation stack: the four tabs over one
//! canvas (each kept alive while hidden, so its scroll position stays), a
//! floating glass tab bar beside the one conversation button, and the sheets any
//! tab can open. Pages pushed over the home cover the bar.

use nsh_base::nav_page;
use nsh_core::{
    element::{AnimatedValue, Easing, NavPage},
    prelude::*,
};

use super::{
    dock::{self, tab_name},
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
        color,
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

/// Root-owned record sheets are also available above pushed pages.
#[derive(Clone, Copy)]
pub(crate) struct HealthSheets {
    pub weight: Signal<Option<Day>>,
    pub body: Signal<Option<Day>>,
    pub garmin: Signal<Option<Day>>,
}

#[derive(Clone, Default)]
struct HealthHost(Option<HealthSheets>);

pub(crate) fn health_sheets() -> HealthSheets {
    global::<HealthHost>()
        .get_untracked()
        .0
        .expect("health record host is mounted by the shell")
}

pub(crate) fn health_record_host() -> impl IntoElement {
    let sheets = HealthSheets {
        weight: signal(None),
        body: signal(None),
        garmin: signal(None),
    };
    global::<HealthHost>().set(HealthHost(Some(sheets)));
    view()
        .child(body_sheet(sheets.body, sheets.weight))
        .child(bottom_sheet(
            move || sheets.garmin.with(Option::is_some),
            move || sheets.garmin.set(None),
            garmin_sheet(sheets.garmin),
        ))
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
    // NSH gives the newest modal and pushed stack their native Back behavior.
    // Once those are clear, a tab-specific listener (Records' filters or
    // focus) gets the first chance; the home then returns to Today.
    on_back_press(|| {
        if nav::open().is_empty() && nav::tab() != Tab::Today {
            nav::select(Tab::Today);
            true
        } else {
            false
        }
    });
    let health = health_sheets();
    let sheets = Sheets {
        weight: health.weight,
        body: health.body,
        finance: crate::pages::finance::record_signal(),
        garmin: health.garmin,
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
                .child(home_field(sheets))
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
                .child(jump_sheet(sheets)),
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
        let page_tab = crate::data::extensions::providers::from_tab(tab);
        let selected = computed(move || {
            crate::data::extensions::providers::available(
                crate::data::extensions::providers::ProviderKey::tab(page_tab),
            )
        });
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
        data::extensions::{self, providers},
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
    let content = scroll()
        .flex_1()
        .element_ref(&list)
        .on_scroll(dock::follow_scroll(tab))
        .child(
            view()
                .px(px(space::GUTTER))
                .pt_3()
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
                            if let Err(error) =
                                providers::choose(providers::ProviderKey::tab(page_tab), None)
                            {
                                show_toast(error, None);
                            }
                        }),
                )
                .children((tab == Tab::Today).then(crate::ui::feedback::offline_notice))
                .children((tab == Tab::Today).then(crate::ui::ext_view::foreground_cards))
                .child(crate::ui::ext_view::mounted_slot(
                    navi_extensions::Slot::ExtensionPage,
                    move || navi_extensions::Scope::Tab { tab: page_tab },
                    Some(id),
                )),
        );
    // The system status icons occupy a fixed inset, not part of the
    // scrollable extension content.
    view()
        .flex_1()
        .pt_safe_area_plus(px(0.0))
        .child(content)
        .into_element()
}

const TAB_FADE_MS: f32 = 220.0;
const FIELD_FADE_MS: f32 = 900.0;

/// Each layer remains visible through its departure, but only the selected
/// pane is interactive. A retap or a quick switch never resets its scroll.
fn fade_tab(tab: Tab, duration: f32) -> (Signal<bool>, AnimatedValue) {
    let selected = computed(move || nav::tab() == tab);
    let visible = signal(selected.get_untracked());
    let shown = animated_value(if selected.get_untracked() { 1.0 } else { 0.0 });
    let generation = signal(0_u64);
    effect(move || {
        let selected = selected.get();
        let transition = generation.get_untracked() + 1;
        generation.set(transition);
        if reduce_motion() {
            shown.set(if selected { 1.0 } else { 0.0 });
            visible.set(selected);
        } else if selected {
            visible.set(true);
            shown.timing(1.0, duration, Easing::EaseOut);
        } else if visible.get_untracked() {
            shown.timing(0.0, duration, Easing::EaseOut);
            spawn(async move {
                timer(std::time::Duration::from_millis(duration as u64)).await;
                if untracked(|| generation.try_get()) == Some(transition) {
                    visible.try_set(false);
                }
            });
        }
    });
    (visible, shown)
}

/// Crossfade only: tab navigation is a change of the reading plane, unlike
/// pushing a detail page. Keep the departing pane mounted and inert.
fn pane(tab: Tab, content: impl IntoElement) -> impl IntoElement {
    let (visible, shown) = fade_tab(tab, TAB_FADE_MS);
    view()
        .test_id(pane_id(tab))
        .absolute()
        .inset_0()
        .bind_opacity(&shown)
        .style_when(move || !visible.get(), |s| s.hidden())
        .pointer_events(move || {
            if nav::tab() == tab {
                PointerEvents::Auto
            } else {
                PointerEvents::None
            }
        })
        .accessibility_elements_hidden(move || nav::tab() != tab)
        .child(content)
}

fn pane_id(tab: Tab) -> &'static str {
    match tab {
        Tab::Today => "pane-today",
        Tab::Records => "pane-records",
        Tab::Assets => "pane-assets",
        Tab::Review => "pane-review",
    }
}

fn field_offset(scroll: f32, height: f32) -> f32 {
    -(scroll.max(0.0) * 0.22).min(height.max(0.0) * 0.06)
}

/// Static radial canvases are composited rather than repainted during motion.
/// The overhang keeps all four edges behind the viewport even on long lists.
fn home_field(sheets: Sheets) -> impl IntoElement {
    let height = signal(0.0_f32);
    // A 48-second drift moves at most 0.27 pt between these quarter-second
    // samples. That is imperceptible on the broad radial light, and avoids
    // invalidating Android's backdrop layers at display refresh while idle.
    const DRIFT_STEPS: u32 = 192;
    let phase = signal(0_u32);
    let drift = move || (std::f32::consts::TAU * phase.get() as f32 / DRIFT_STEPS as f32).sin();
    effect(move || {
        let active = nav::open().is_empty()
            && !sheets.any_open()
            && lifecycle() == nsh_core::platform::Lifecycle::Active
            && !reduce_motion()
            && os() != nsh_core::platform::Os::Android;
        if active {
            let interval = set_interval(std::time::Duration::from_millis(250), move || {
                phase.update(|step| *step = (*step + 1) % DRIFT_STEPS);
            });
            cleanup(move || interval.cancel());
        } else if reduce_motion() {
            phase.set(0);
        }
    });
    view()
        .test_id("home-light-field")
        .absolute()
        .inset_0()
        .overflow_hidden()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .on_layout(move |bounds: &Bounds<Points>| {
            let h = bounds.size.height.0;
            if height.get_untracked() != h {
                height.set(h);
            }
        })
        .child(
            view()
                .absolute()
                .top(relative(-0.08))
                .bottom(relative(-0.08))
                .left(relative(-0.04))
                .right(relative(-0.04))
                .translate_y(move || {
                    px(if reduce_motion() {
                        0.0
                    } else {
                        field_offset(dock::scroll_offset(nav::tab()), height.get())
                    })
                })
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .translate_x(move || px(6.0 * drift()))
                        .translate_y(move || px(8.0 * drift()))
                        .children(Tab::ALL.into_iter().map(|tab| {
                            let (visible, shown) = fade_tab(tab, FIELD_FADE_MS);
                            crate::ui::surface::light_field_for(tab)
                                .bind_opacity(&shown)
                                .style_when(move || !visible.get(), |s| s.hidden())
                        })),
                ),
        )
}

fn scroll_progress(tab: Tab) -> f32 {
    if reduce_motion() {
        0.0
    } else {
        (dock::scroll_offset(tab) / 260.0).clamp(0.0, 1.0)
    }
}

/// The page header softens as it leaves, without shifting its controls.
pub(crate) fn receding_header(tab: Tab, content: impl IntoElement) -> impl IntoElement {
    view()
        .opacity(move || 1.0 - 0.35 * scroll_progress(tab))
        .child(content)
}

/// The upper reading plane recedes under the scroll, while its layout and
/// activation remain part of the original scroll content.
pub(crate) fn receding_hero(tab: Tab, content: impl IntoElement) -> impl IntoElement {
    view()
        .origin_top()
        .opacity(move || 1.0 - 0.6 * scroll_progress(tab))
        .translate_y(move || px(22.0 * scroll_progress(tab)))
        .scale(move || 1.0 - 0.025 * scroll_progress(tab))
        .child(content)
}

#[cfg(test)]
mod tests {
    use super::field_offset;
    #[test]
    fn parallax_is_proportional_and_stays_inside_the_overhang() {
        assert_eq!(field_offset(-40.0, 640.0), 0.0);
        assert_eq!(field_offset(100.0, 640.0), -22.0);
        assert!((field_offset(1600.0, 640.0) + 38.4).abs() < 0.001);
        assert_eq!(field_offset(1600.0, 0.0), 0.0);
    }
}
