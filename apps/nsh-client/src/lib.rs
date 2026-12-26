//! NaviWealth's local-first NSH client for finance and health. Domain crates
//! own record models, calculations and validated repositories; this app owns
//! device adapters, reactive UI and explicitly confirmed cross-domain writes.

mod app;
mod appearance;
mod extension_host;
pub mod features;
mod i18n;
pub mod infrastructure;
mod platform;
mod shell;
mod ui;

use nsh_core::prelude::*;

use crate::{
    app::{ready_content, start_data},
    i18n::s,
    infrastructure::tasks,
    platform::updates,
    ui::{Type, Typo, color, space},
};
/// The app's UI set (`nsh.json` `"rust"`).
#[native_module("naviwealth/native")]
fn native(registry: &mut Registry) {
    registry
        .assets(assets!())
        .register::<App>()
        .register::<crate::features::extensions::ui::extension_surfaces::NativeToday>()
        .register::<crate::features::extensions::ui::extension_surfaces::RecordPhoto>()
        .register::<crate::features::extensions::ui::extension_surfaces::EventAction>()
        .register::<ui::design::DesignTitle>()
        .register::<ui::design::DesignPending>()
        .register::<ui::design::DesignSurface>()
        .register::<ui::segmented::DesignSegments>()
        .register::<ui::design::DesignGlyph>()
        .register::<shell::notices::DesignNotices>()
        .register::<shell::notices::DesignTodayView>()
        .register::<shell::notices::DesignReviewTools>()
        .register::<features::goals::ui::entry::DesignGoalAction>()
        .register::<features::goals::ui::entry::DesignAllocationGoals>()
        .register::<ui::date_picker::DesignCalendar>()
        .register::<ui::design::DesignDateField>()
        .module::<ui::design::Design>()
        .module::<crate::extension_host::bridge::hardware::Hardware>()
        .module::<crate::extension_host::bridge::measurements::Measurements>()
        .module::<updates::Updates>()
        .setup(crate::extension_host::bridge::native_pages::register_module_source)
        .module::<crate::extension_host::bridge::native_pages::NativePages>();
}

/// For headless tests: no quotes or exchange rates from the public
/// providers, whose transport the engine's stub network cannot intercept.
#[doc(hidden)]
pub fn disable_live_market_data() {
    crate::features::finance::market::disable_live();
}

/// Route bounded model requests through the supplied NSH network (headless fixtures).
#[doc(hidden)]
pub fn use_host_model_transport() {
    crate::features::models::calls::use_host_model_transport();
}

/// Route fixed public-search requests through the supplied NSH test network.
#[doc(hidden)]
pub fn use_host_public_search_transport() {
    crate::features::assistant::use_host_public_search_transport();
}

/// The optional capabilities supplied by the mixed TSX entry.
#[derive(Clone, PartialEq, Props)]
pub struct AppProps {
    /// Disable live optional refreshes for local headless development hosts.
    #[prop(default)]
    pub test_mode: Prop<bool>,
    /// Native TSX content for the today tab.
    pub today_page: Prop<Option<Slot>>,
    /// Native TSX content for the records tab.
    pub records_page: Prop<Option<Slot>>,
    /// Native TSX content for the assets tab.
    pub assets_page: Prop<Option<Slot>>,
    /// Native TSX content for the review tab.
    pub review_page: Prop<Option<Slot>>,
    /// Native extension settings component.
    pub extension_settings: Prop<Option<Slot>>,
    /// Native scoped component in a host detail sheet.
    pub extension_contextual: Prop<Option<Slot>>,
    /// Retained native TSX content for extension navigation frame 1.
    pub extension_page_first: Prop<Option<Slot>>,
    /// Retained native TSX content for extension navigation frame 2.
    pub extension_page_second: Prop<Option<Slot>>,
    /// Retained native TSX content for extension navigation frame 3.
    pub extension_page_third: Prop<Option<Slot>>,
    /// Retained native TSX content for extension navigation frame 4.
    pub extension_page_fourth: Prop<Option<Slot>>,
    /// Retained native TSX content for extension navigation frame 5.
    pub extension_page_fifth: Prop<Option<Slot>>,
    /// Retained native TSX content for extension navigation frame 6.
    pub extension_page_sixth: Prop<Option<Slot>>,
    /// Retained native TSX content for extension navigation frame 7.
    pub extension_page_seventh: Prop<Option<Slot>>,
    /// Retained native TSX content for extension navigation frame 8.
    pub extension_page_eighth: Prop<Option<Slot>>,
}

/// The root: loads what the device keeps, keeps "today" current, and shows
/// the navigation stack on the canvas.
#[component]
pub fn App(props: AppProps) -> impl IntoElement {
    let native_slots = crate::shell::native_slots::NativeSlots {
        today: props.today_page.get(),
        records: props.records_page.get(),
        assets: props.assets_page.get(),
        review: props.review_page.get(),
        settings: props.extension_settings.get(),
        contextual: props.extension_contextual.get(),
        features: [
            props.extension_page_first.get(),
            props.extension_page_second.get(),
            props.extension_page_third.get(),
            props.extension_page_fourth.get(),
            props.extension_page_fifth.get(),
            props.extension_page_sixth.get(),
            props.extension_page_seventh.get(),
            props.extension_page_eighth.get(),
        ],
    };
    provide_context(native_slots);
    let test_mode = cfg!(debug_assertions) && props.test_mode.get();
    if test_mode {
        disable_live_market_data();
        use_host_model_transport();
        use_host_public_search_transport();
    }
    tasks::mark_root();
    let mode = computed(|| crate::appearance::look().mode);
    effect(move || set_color_scheme(mode.get().scheme()));
    let reading = signal(false);
    let loaded = signal(None::<Result<(), String>>);
    spawn(async move {
        let result = start_data(test_mode, reading).await;
        if let Err(error) = &result {
            log::error!("startup: local data unavailable: {error}");
        }
        loaded.set(Some(result));
    });
    dynamic(move || {
        match loaded.get() {
        None => ui::feedback::startup(reading).into_element(),
        Some(Err(_)) => view()
            .flex_1()
            .bg(color::canvas())
            .p(px(space::GUTTER))
            .pt_safe_area_plus(px(40.0))
            .gap_4()
            .child(
                text(|| s().storage_unavailable)
                    .typo(Type::Title)
                    .text_color(color::ink()),
            )
            .child(
                text(|| s().storage_unavailable_body)
                    .typo(Type::Body)
                    .text_color(color::body()),
            )
            .children(cfg!(target_os = "android").then(|| {
                let busy = signal(false);
                let error = signal(false);
                view()
                    .gap_2()
                    .child(
                        crate::ui::Btn::secondary()
                            .icon(crate::ui::Icon::Send)
                            .label(|| {
                                crate::i18n::catalog::copy("Export diagnostics", "导出诊断报告")
                                    .into()
                            })
                            .busy(move || busy.get())
                            .on_press(move || {
                                busy.set(true);
                                error.set(false);
                                spawn(async move {
                                    error.set(
                                        crate::infrastructure::diagnostics::export().await.is_err(),
                                    );
                                    busy.set(false);
                                });
                            }),
                    )
                    .child(when(
                        move || error.get(),
                        || {
                            text(|| {
                                crate::i18n::catalog::copy(
                                    "Could not export report",
                                    "导出诊断报告失败",
                                )
                            })
                            .typo(Type::Subhead)
                            .text_color(color::danger())
                        },
                    ))
            }))
            .into_element(),
        Some(Ok(())) if features::backup::workflow::reopen_required() => view()
            .flex_1()
            .bg(color::canvas())
            .p(px(space::GUTTER))
            .pt_safe_area_plus(px(40.0))
            .gap_4()
            .child(text(|| s().restored).typo(Type::Title).text_color(color::ink()))
            .child(text(|| crate::i18n::catalog::copy(
                "Close and reopen the app to load the restored records. No need to restore again.",
                "请完全关闭并重新打开应用，以加载已恢复的记录。无需再次恢复。"
            )).typo(Type::Body).text_color(color::body()))
            .into_element(),
        Some(Ok(())) => untracked(|| ready_content(native_slots)),
    }
    })
    .into_element()
}
