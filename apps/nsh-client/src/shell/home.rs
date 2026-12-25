//! The home, at the bottom of the navigation stack: the four tabs over one
//! canvas (each kept alive while hidden, so its scroll position stays), a
//! floating glass tab bar beside the one conversation button, and the sheets any
//! tab can open. Pages pushed over the home cover the bar.

use nsh_base::nav_page;
use nsh_core::{element::NavPage, prelude::*};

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
        .h(move || px(dock_top_inset() + 32.0))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg(AdaptiveColor::TRANSPARENT)
        .bg_linear_to_b()
        .gradient_from(|| crate::ui::color::canvas().opacity(0.0))
        .gradient_via(|| color::canvas().opacity(0.46))
        .gradient_via_position(percentage(0.44))
        .gradient_to(|| color::canvas().opacity(0.96))
        .gradient_to_position(percentage(0.97))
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

/// Shared navigation waits for an open native modal to close. Document reviews may
/// open above another page, but never replace an existing review. Capture drafts and notices wait
/// for Home, so unsaved input is never closed and every notice is seen.
fn open_shared(sheets: Sheets) {
    effect(move || {
        let Some(opened) = incoming::request() else {
            return;
        };
        let blocked = match &opened {
            Opened::Statement => false,
            Opened::Backup(_) => nav::open().contains(&nav::Route::BackupSettings),
            Opened::Extension(_) => nav::open().contains(&nav::Route::Extensions),
            _ => !nav::open().is_empty(),
        };
        if blocked || sheets.any_open() || crate::shell::record_actions::overlay_open() {
            return;
        }
        untracked(|| {
            incoming::clear();
            match opened {
                Opened::Statement => nav::push(Route::StatementImport),
                Opened::Backup(file) => crate::features::backup::ui::overview::open_backup(file),
                Opened::Extension(bytes) => {
                    crate::features::extensions::ui::manager::open_package(bytes)
                }
                Opened::ReceiptQueued => show_toast(
                    crate::i18n::statement_import::copy(
                        "Receipt received. Not saved yet.",
                        "已收到凭证，尚未记账",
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
                crate::platform::accessibility::Event::Recorded { saved, pending } => {
                    use crate::{
                        features::import::{statement_import::automatic, ui::undo_capture},
                        i18n::catalog::copy,
                    };
                    let receipt = automatic::last();
                    let amount = receipt
                        .as_ref()
                        .filter(|r| saved == 1 && r.entries().len() == 1)
                        .and_then(|r| crate::features::import::ui::totals(&r.summary()).next())
                        .map(|(_, value)| value);
                    let value = amount.unwrap_or_else(|| format!("{saved}{}", copy("", " 笔")));
                    let mut message = format!("{} {value}", copy("Auto-recorded", "已自动入账"));
                    if pending > 0 {
                        message.push_str(&format!(
                            " · {pending} {}",
                            copy("receipts to review", "张凭证待核对")
                        ));
                    }
                    let undo = receipt.map(|receipt| {
                        let action: std::rc::Rc<dyn Fn()> =
                            std::rc::Rc::new(move || undo_capture(&receipt));
                        (copy("Undo", "撤销").into(), action)
                    });
                    crate::ui::toast::show_success(message, undo);
                }
                crate::platform::accessibility::Event::Queued(count) => {
                    let message = if count == 1 {
                        crate::i18n::catalog::copy(
                            "Captured 1 payment receipt for review",
                            "已采集 1 张凭证，待核对",
                        )
                        .to_owned()
                    } else {
                        format!(
                            "{} {count} {}",
                            crate::i18n::catalog::copy("Captured", "已采集"),
                            crate::i18n::catalog::copy(
                                "payment receipts for review",
                                "张凭证，待核对"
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
                                "暂无待核对的支付凭证",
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
    let health = health_sheets();
    let sheets = Sheets {
        weight: health.weight,
        body: health.body,
        finance: crate::features::finance::ui::transactions::record_signal(),
        garmin: health.garmin,
    };
    provide_context(sheets);
    open_shared(sheets);
    effect(|| {
        if let Some(message) = crate::features::settings::preferences::take_save_failure() {
            show_toast(message, None);
        }
    });
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    crate::app::preview::home_opened(sheets.finance);
    nav_page()
        .title(|| SharedString::from(tab_name(nav::tab())))
        .header_visible(false)
        .status_bar(status_bar)
        .child(
            crate::ui::surface::viewport()
                .children(Tab::ALL.into_iter().map(pane))
                .child(dock_fade())
                .child(dock::dock())
                .child(super::activity::floating())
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
                                crate::features::health::ui::meal_detail::overlay_open()
                                    || sheets.finance.get().is_some()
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

#[derive(Clone, Copy)]
struct TodayScroll {
    list: nsh_core::element::ElementRef,
    offset: Stored<f32>,
}

/// Return the measured scroll offset, not the requested delta: the viewport
/// can clamp a drag at either end of the content.
pub(crate) fn scroll_today(delta: f32) -> f32 {
    let Some(TodayScroll { list, offset }) = global::<Option<TodayScroll>>().get_untracked() else {
        return 0.0;
    };
    let offset = offset.get();
    if delta != 0.0 {
        list.scroll_to(
            nsh_core::geometry::Point {
                x: px(0.),
                y: px((offset + delta.clamp(-16., 16.)).max(0.)),
            },
            false,
        );
    }
    offset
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
    let today_offset = (tab == Tab::Today).then(|| stored(0.0));
    if let Some(offset) = today_offset {
        let scroll = global::<Option<TodayScroll>>();
        scroll.set(Some(TodayScroll { list, offset }));
        cleanup(move || {
            if scroll
                .get_untracked()
                .is_some_and(|current| current.list == list)
            {
                scroll.set(None);
            }
        });
    }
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
    // provider chooses its own navigation, even under the default ID.
    let settings_id = id.clone();
    let settings_escape = move || {
        tab == Tab::Today
            && !recovery
            && settings_id
                .as_ref()
                .is_some_and(|id| !extensions::get(id).is_some_and(|ext| ext.bundled()))
    };
    nav::set_reading(tab, false);
    let scroll = crate::ui::surface::form_scroll();
    let scroll = if recovery {
        scroll
    } else {
        use extensions::bridge::native_pages;
        scroll
            .refreshing(move || native_pages::refreshing(page_tab))
            .on_refresh(move || native_pages::refresh(page_tab))
    };
    let content = scroll
        .on_scroll(move |event: &nsh_core::element::ScrollEvent| {
            let offset = event.offset.y.0;
            // Only drag autoscroll reads pixels. Don't publish a signal per frame.
            if let Some(position) = today_offset {
                position.replace(offset);
            }
            if let Some(scrolled) = crate::ui::toolbar::title_compaction(offset) {
                nav::set_reading(tab, scrolled);
            }
        })
        .flex_1()
        .element_ref(&list)
        .child(
            view()
                .shared_scope((tab == Tab::Assets).then(|| "assets".into()))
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
                                .filter(|grant| {
                                    ext.manifest().permissions.contains(grant)
                                        && !ext.granted.contains(grant)
                                })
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
    // Read the window inset directly: the native navigation frame can still
    // report zero CSS safe-area padding on the module's first layout.
    view()
        .flex_1()
        .pt(|| safe_area().top)
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(|| safe_area().top)
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .style_with(crate::ui::material::status_face)
                .transition_opacity()
                .duration(crate::ui::motion::FAST)
                .opacity(move || {
                    if nav::compact_heading(tab) {
                        1.0_f32
                    } else {
                        0.0
                    }
                }),
        )
        .child(content)
        .into_element()
}

/// A cold pane does not create its provider, scroll tree or resources. Once
/// visited, retain its component state (including extension-local signals
/// and the exact scroll offset) while it is warm. Only the active provider
/// can issue new visual queries; the SDK observes the shared navigation.
fn pane(tab: Tab) -> impl IntoElement {
    let active = computed(move || nav::tab() == tab);
    // Latch the first visit in this pane's lifetime, in the same graph pass
    // as selection. Once mounted, only visibility depends on the active tab.
    let visited = stored(false);
    let mounted = move || {
        visited.with(|seen| {
            *seen = *seen || active.get();
            *seen
        })
    };
    view()
        .test_id(pane_id(tab))
        .style_with(move |s| {
            if tab == Tab::Records {
                crate::ui::material::journal_face(s)
            } else {
                s
            }
        })
        .z_index(0)
        .absolute()
        .inset_0()
        // A mounted provider can change theme while off screen. Keep its
        // viewport measured so the first frame back has visible scroll cells.
        .style_when(move || !active.get(), |s| s.invisible())
        .pointer_events(move || {
            if active.get() {
                PointerEvents::Auto
            } else {
                PointerEvents::None
            }
        })
        .accessibility_elements_hidden(move || !active.get())
        .child(when(mounted, move || tab_content(tab)))
}

fn pane_id(tab: Tab) -> &'static str {
    match tab {
        Tab::Today => "pane-today",
        Tab::Records => "pane-records",
        Tab::Assets => "pane-assets",
        Tab::Review => "pane-review",
    }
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
