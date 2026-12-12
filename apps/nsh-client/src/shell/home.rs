//! The home, at the bottom of the navigation stack: the four tabs over one
//! canvas (each kept alive while hidden, so its scroll position stays), a
//! floating glass tab bar beside the one conversation button, and the sheets any
//! tab can open. Pages pushed over the home cover the bar.

use nsh_base::nav_page;
use nsh_core::{
    element::{AnimatedValue, Easing, NavPage},
    prelude::*,
};

use crate::{
    features::health::ui::today::{body_overview, wearable_sheet, weight_editor},
    i18n::s,
    platform::{incoming, incoming::Opened},
    shell::{
        components::parts::status_bar,
        dock,
        dock::tab_name,
        nav,
        nav::{Route, Tab},
    },
    ui::{
        color,
        sheet::{retained, task_host},
        toast::{show_toast, toast_host},
    },
};
use navi_health::meal::Day;

/// The bar's gap above the safe area.
pub(crate) const DOCK_GAP: f32 = 14.0;

#[derive(Clone, PartialEq)]
enum BodyPanel {
    Overview(Day),
    Edit(Day),
}

/// Top edge of the dock, measured from the bottom of the home surface.
pub(crate) fn dock_top_inset() -> f32 {
    dock::bar_height() + DOCK_GAP + safe_area().bottom.0
}

/// Fade the last partial line near the cutouts and gesture inset. Keep the
/// middle translucent so both silhouettes still sample the moving page.
fn dock_fade() -> View {
    view()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(move || px(dock_top_inset() + 24.0))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg(AdaptiveColor::TRANSPARENT)
        .bg_linear_to_b()
        .gradient_from(|| crate::ui::color::canvas().opacity(0.0))
        .gradient_via(|| color::canvas().opacity(0.46))
        .gradient_via_position(percentage(0.38))
        .gradient_to(|| color::canvas().opacity(0.98))
        .gradient_to_position(percentage(0.86))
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
        .child(wearable_sheet(sheets.garmin))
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
}

impl Sheets {
    /// Whether a home sheet is showing (tracked); it may hold unsaved input.
    pub(crate) fn any_open(&self) -> bool {
        self.weight.with(Option::is_some)
            || self.body.with(Option::is_some)
            || self.finance.with(Option::is_some)
            || self.garmin.with(Option::is_some)
            || crate::shell::records_jump::is_open()
            || crate::shell::presentation::task_open()
    }
}

/// Shared navigation waits for an open native modal to close. A statement may
/// then open its review above a pushed page. Capture drafts and notices wait
/// for Home, so unsaved input is never closed and every notice is seen.
fn open_shared(sheets: Sheets) {
    effect(move || {
        let Some(opened) = incoming::request() else {
            return;
        };
        if sheets.any_open()
            || crate::shell::record_actions::overlay_open()
            || (opened != Opened::Statement && !nav::open().is_empty())
        {
            return;
        }
        untracked(|| {
            incoming::clear();
            match opened {
                Opened::Statement => nav::push(Route::StatementImport),
                Opened::ReceiptQueued => show_toast(
                    crate::i18n::statement_import::copy(
                        "Receipt added for review. Not saved yet.",
                        "支付凭证已加入待确认，尚未记账",
                    ),
                    None,
                ),
                Opened::ReceiptDuplicate => show_toast(
                    crate::i18n::statement_import::copy(
                        "Duplicate receipt. Nothing added.",
                        "凭证重复，未新增记录",
                    ),
                    None,
                ),
                Opened::Capture(id) => {
                    if let Err(problem) = crate::features::assistant::ui::open_capture_session(&id)
                    {
                        show_toast(problem, None);
                    }
                }
                Opened::StatementBusy => show_toast(s().incoming_statement_busy(), None),
                Opened::Unsupported => show_toast(s().incoming_unsupported(), None),
            }
        });
    });
    effect(move || {
        let Some(event) = crate::platform::accessibility::event() else {
            return;
        };
        if sheets.any_open() || crate::shell::record_actions::overlay_open() {
            return;
        }
        untracked(|| {
            crate::platform::accessibility::clear_event();
            match event {
                crate::platform::accessibility::Event::Queued(count) => {
                    let message = if count == 1 {
                        crate::i18n::catalog::copy(
                            "Captured 1 payment receipt for review",
                            "已自动采集 1 笔支付，可在记录中确认入账",
                        )
                        .to_owned()
                    } else {
                        format!(
                            "{} {count} {}",
                            crate::i18n::catalog::copy("Captured", "已自动采集"),
                            crate::i18n::catalog::copy(
                                "payment receipts for review",
                                "笔支付，可在记录中确认入账"
                            )
                        )
                    };
                    show_toast(message, None);
                }
                crate::platform::accessibility::Event::OpenReceipts => {
                    if crate::features::import::statement_import::receipt_count() > 0 {
                        nav::push(Route::ReceiptReview);
                    } else {
                        nav::select(Tab::Records);
                        show_toast(
                            crate::i18n::catalog::copy(
                                "No new pending payments",
                                "暂无新的待确认支付凭证",
                            ),
                            None,
                        );
                    }
                }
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
        finance: crate::features::finance::ui::transactions::record_signal(),
        garmin: health.garmin,
    };
    provide_context(sheets);
    open_shared(sheets);
    // A tab's content and its light field use the same animated handle. A
    // switch schedules one transition/timer per tab, not a second set of
    // frame updates for the backdrop.
    let fades = Tab::ALL.map(|tab| fade_tab(tab, TAB_FADE_MS));
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    crate::app::preview::home_opened(sheets.finance);
    nav_page()
        .title(|| SharedString::from(tab_name(nav::tab())))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            crate::ui::surface::viewport_with_field(home_field(sheets, fades))
                .children(
                    Tab::ALL
                        .into_iter()
                        .zip(fades)
                        .map(|(tab, fade)| pane(tab, fade)),
                )
                .child(dock_fade())
                .child(dock::dock())
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .z_index(20)
                        .pointer_events(PointerEvents::BoxNone)
                        .style_when(
                            move || {
                                if crate::features::extensions::ui::extension_surfaces::event_sheet_open() {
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
                .child(crate::features::extensions::ui::extension_surfaces::foreground_host()),
        )
}

/// Read-first exact-day body details and their explicit edit share one native host.
pub(crate) fn body_sheet(
    body: Signal<Option<Day>>,
    weight: Signal<Option<Day>>,
) -> impl IntoElement {
    task_host(
        move || weight.get().is_some() || body.get().is_some(),
        move || {
            weight.set(None);
            body.set(None);
        },
        move || {
            retained(
                move || {
                    weight
                        .get()
                        .map(BodyPanel::Edit)
                        .or_else(|| body.get().map(BodyPanel::Overview))
                },
                move |panel| match panel {
                    BodyPanel::Edit(_) => weight_editor(weight, body).into_element(),
                    BodyPanel::Overview(day) => body_overview(day, body, weight).into_element(),
                },
            )
            .into_element()
        },
    )
}

/// The shell owns the viewport, navigation and recovery. A selected extension
/// owns the complete tab composition, including its header and page gutters.
fn tab_content(tab: Tab) -> AnyElement {
    use crate::extension_host::registry::{providers, providers::ProviderKey};
    let page_tab = providers::from_tab(tab);
    let key = ProviderKey::tab(page_tab);
    let selected = computed(move || providers::available(key));
    dynamic(move || extension_tab(tab, page_tab, selected.get())).into_element()
}

fn extension_tab(tab: Tab, page_tab: navi_extensions::PageTab, id: Option<String>) -> AnyElement {
    use crate::{
        extension_host as extensions,
        extension_host::registry::providers,
        ui::{Icon, Type, Typo, space, toolbar::ToolbarIcon},
    };
    let key = providers::ProviderKey::tab(page_tab);
    let native_slot = id
        .as_deref()
        .and_then(|id| crate::shell::native_slots::NativeSlots::for_tab(tab, id));
    let manage_id = id.clone();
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
    let recovery = native_slot.is_none();
    // System settings must also remain reachable when an independent Today
    // provider chooses its own navigation or the default read grant is revoked.
    let settings_id = id.clone();
    let settings_escape = move || {
        tab == Tab::Today
            && !recovery
            && settings_id.as_ref().is_some_and(|id| {
                id != key.default_id()
                    || !extensions::get(id).is_some_and(|ext| {
                        ext.granted
                            .contains(&navi_extensions::Permission::ReadToday)
                    })
            })
    };
    let content = crate::ui::surface::form_scroll()
        .flex_1()
        .element_ref(&list)
        .on_scroll(dock::follow_scroll(tab))
        .child(
            view()
                // Reserve clearance at the end of the scroll content, not at
                // the edge of the viewport. The dock samples the moving page.
                .pb(move || px(dock_top_inset() + dock::CONTENT_CLEARANCE))
                .child(recovery.then(|| {
                    view()
                        .px(px(space::GUTTER))
                        .pt_3()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .child(
                            text(move || tab_name(tab))
                                .flex_1()
                                .min_w(px(0.0))
                                .typo(Type::LargeTitle)
                                .text_color(color::ink())
                                .role(AccessibilityRole::Header),
                        )
                        .child(
                            ToolbarIcon::new(Icon::Gear, || s().settings.into())
                                .on_press(|| nav::push(Route::Settings)),
                        )
                }))
                .child(when(settings_escape, || {
                    view().px(px(space::GUTTER)).pt_3().items_end().child(
                        ToolbarIcon::new(Icon::Gear, || s().settings.into())
                            .on_press(|| nav::push(Route::Settings)),
                    )
                }))
                .child(dynamic(move || {
                    let Some(id) = &manage_id else {
                        return None;
                    };
                    if id != key.default_id() {
                        return None;
                    }
                    let missing: Vec<_> = extensions::get(id)
                        .map(|ext| {
                            key.default_grants()
                                .iter()
                                .copied()
                                .filter(|grant| !ext.granted.contains(grant))
                                .collect()
                        })
                        .unwrap_or_default();
                    if missing.is_empty() {
                        return None;
                    }
                    let id = id.clone();
                    Some(
                        view()
                            .px(px(space::GUTTER))
                            .pt_2()
                            .child(provider_review_notice(missing, move || {
                                nav::push(Route::ExtensionDetail(id.clone()))
                            }))
                            .into_element(),
                    )
                }))
                .child(match (native_slot, id) {
                    (Some(slot), _) => slot.element().into_element(),
                    (None, _) => view()
                        .p(px(space::GUTTER))
                        .gap_3()
                        .child(crate::ui::feedback::offline_notice())
                        .child(crate::features::extensions::ui::manager::provider_recovery(
                            key,
                        ))
                        .into_element(),
                }),
        );
    // The status bar is a fixed inset. The floating dock overlays the
    // scroll view; the content padding above reserves the last interactive row.
    view()
        .flex_1()
        .pt_safe_area_plus(px(0.0))
        .child(content)
        .into_element()
}

const TAB_FADE_MS: f32 = crate::ui::motion::FAST;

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
            shown.timing(1.0, duration, crate::ui::motion::SETTLE);
        } else if visible.get_untracked() {
            shown.timing(0.0, crate::ui::motion::INSTANT, Easing::EaseOut);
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

/// A cold pane does not create its provider, scroll tree or resources. Once
/// visited, retain its component state (including extension-local signals
/// and the exact scroll offset) while it is warm. Only the active provider
/// can issue new visual queries; the SDK observes the shared navigation.
fn pane(tab: Tab, (visible, shown): (Signal<bool>, AnimatedValue)) -> impl IntoElement {
    let visited = signal(untracked(|| nav::tab() == tab));
    effect(move || {
        if nav::tab() == tab && !visited.get_untracked() {
            visited.set(true);
        }
    });
    view()
        .test_id(pane_id(tab))
        .z_index(0)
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
        .child(when(move || visited.get(), move || tab_content(tab)))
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

// The diffuse field has no sub-point features. Half-point transform steps
// bound the resampling rate without changing the live glass or its motion.
fn field_sample_offset(scroll: f32, height: f32) -> f32 {
    ((field_offset(scroll, height) * 2.0).round() * 0.5).max(-height.max(0.0) * 0.06)
}

/// Static radial canvases are composited rather than repainted during motion.
/// The overhang keeps all four edges behind the viewport even on long lists.
fn home_field(sheets: Sheets, fades: [(Signal<bool>, AnimatedValue); 4]) -> impl IntoElement {
    let height = signal(0.0_f32);
    let field_y = computed(move || {
        if reduce_motion() {
            0.0
        } else {
            field_sample_offset(dock::scroll_offset(nav::tab()), height.get())
        }
    });
    // A 48-second drift moves at most 0.27 pt between these quarter-second
    // samples. That is imperceptible on the broad radial light, and avoids
    // invalidating Android's backdrop layers at display refresh while idle.
    const DRIFT_STEPS: u32 = 192;
    let phase = signal(0_u32);
    let drift = move || (std::f32::consts::TAU * phase.get() as f32 / DRIFT_STEPS as f32).sin();
    effect(move || {
        let active = crate::features::settings::preferences::theme()
            != crate::features::settings::preferences::Theme::Iris
            && nav::open().is_empty()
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
                .translate_y(move || px(field_y.get()))
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .translate_x(move || px(6.0 * drift()))
                        .translate_y(move || px(8.0 * drift()))
                        .children(Tab::ALL.into_iter().zip(fades).map(
                            |(tab, (visible, shown))| {
                                crate::ui::surface::light_field_for(tab)
                                    .bind_opacity(&shown)
                                    .style_when(move || !visible.get(), |s| s.hidden())
                            },
                        )),
                ),
        )
}

/// A held core-provider update: the bundled revision asks to read more than
/// the owner has granted, so the tab names what is waiting instead of a bare
/// button. Granting stays an explicit owner decision on the extension page.
fn provider_review_notice(
    missing: Vec<navi_extensions::Permission>,
    open: impl Fn() + 'static,
) -> impl IntoElement {
    use crate::{
        i18n::catalog::copy,
        ui::{Icon, Type, Typo, surface::row_button},
    };
    let detail = missing
        .iter()
        .map(|grant| crate::features::extensions::ui::manager::permission_label(*grant))
        .collect::<Vec<_>>()
        .join(copy(", ", "、"));
    crate::ui::surface::card().child(
        row_button(open)
            .accessibility_label(|| {
                Some(copy("Review provider permissions", "检查提供者权限").into())
            })
            .child(crate::ui::icon(Icon::Alert, 18.0, color::caution()))
            .child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .gap(px(2.0))
                    .child(
                        text(copy(
                            "This page's update needs your approval",
                            "此页面的更新需要你确认",
                        ))
                        .typo(Type::Headline)
                        .text_color(color::ink()),
                    )
                    .child(
                        text(format!("{}{detail}", copy("Waiting to read: ", "待授权：")))
                            .typo(Type::Subhead)
                            .text_color(color::muted())
                            .number_of_lines(3),
                    ),
            )
            .child(crate::ui::icon(Icon::ChevronRight, 16.0, color::muted())),
    )
}

#[cfg(test)]
mod tests {
    use super::{field_offset, field_sample_offset};
    #[test]
    fn parallax_is_proportional_and_stays_inside_the_overhang() {
        assert_eq!(field_offset(-40.0, 640.0), 0.0);
        assert_eq!(field_offset(100.0, 640.0), -22.0);
        assert!((field_offset(1600.0, 640.0) + 38.4).abs() < 0.001);
        assert_eq!(field_offset(1600.0, 0.0), 0.0);
    }
    #[test]
    fn diffuse_field_samples_only_visible_changes_and_never_exceeds_overhang() {
        assert_eq!(
            field_sample_offset(100.0, 640.0),
            field_sample_offset(100.5, 640.0)
        );
        assert_eq!(
            field_sample_offset(1000.0, 640.0),
            field_sample_offset(1600.0, 640.0)
        );
        for scroll in 0..400 {
            let y = scroll as f32;
            assert!((field_sample_offset(y, 640.0) - field_offset(y, 640.0)).abs() <= 0.251);
        }
    }
}
