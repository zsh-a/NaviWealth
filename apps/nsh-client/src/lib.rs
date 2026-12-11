//! NaviWealth's local-first NSH client for finance and health. Domain crates
//! own record models, calculations and validated repositories; this app owns
//! device adapters, reactive UI and explicitly confirmed cross-domain writes.

mod data;
pub mod domain;
mod i18n;
mod native_slots;
mod nav;
mod pages;
mod presentation;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod preview;
mod shell;
mod ui;

use nsh_core::prelude::*;

use crate::{
    data::{
        backup, body_metrics, capture, clock, db, favorites, finance, meals, notes, photos,
        settings, tasks, updates, wearable, weights,
    },
    i18n::s,
    ui::{Type, Typo, color, space},
};

/// The app's UI set (`nsh.json` `"rust"`).
#[native_module("naviwealth/native")]
fn native(registry: &mut Registry) {
    registry
        .assets(assets!())
        .register::<App>()
        .register::<ui::extension_surfaces::NativeContribution>()
        .register::<ui::extension_surfaces::RecordPhoto>()
        .register::<ui::design::DesignSurface>()
        .register::<ui::design::DesignGlyph>()
        .register::<ui::design::DesignNotices>()
        .register::<ui::design::DesignDateField>()
        .module::<ui::design::Design>()
        .module::<data::extensions::hardware::Hardware>()
        .module::<data::extensions::measurements::Measurements>()
        .module::<updates::Updates>()
        .setup(data::extensions::native_pages::register_module_source)
        .module::<data::extensions::native_pages::NativePages>();
}

/// For headless tests: no quotes or exchange rates from the public
/// providers, whose transport the engine's stub network cannot intercept.
#[doc(hidden)]
pub fn disable_live_market_data() {
    data::market::disable_live();
}

/// Route bounded model requests through the supplied NSH network (headless fixtures).
#[doc(hidden)]
pub fn use_host_model_transport() {
    data::vision::use_host_model_transport();
}

/// Route fixed public-search requests through the supplied NSH test network.
#[doc(hidden)]
pub fn use_host_public_search_transport() {
    data::assistant::use_host_public_search_transport();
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
    let native_slots = native_slots::NativeSlots {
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
    settings::load();
    set_color_scheme(settings::appearance().scheme());
    effect(move || set_color_scheme(settings::appearance().scheme()));
    let loaded = signal(None::<Result<(), String>>);
    spawn(async move {
        let result = start_data(test_mode).await;
        if let Err(error) = &result {
            log::error!("startup: local data unavailable: {error}");
        }
        loaded.set(Some(result));
    });
    dynamic(move || match loaded.get() {
        None => view()
            .flex_1()
            .bg(color::canvas())
            .items_center()
            .justify_center()
            .child(ui::feedback::spinner(28.0, color::muted()))
            .into_element(),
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
                                    error.set(data::diagnostics::export().await.is_err());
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
        Some(Ok(())) => untracked(|| ready_content(native_slots)),
    })
    .into_element()
}

/// Open and validate the local snapshot before exposing actionable UI. Heavy
/// reads execute off the engine; only committed mirrors are published here.
async fn start_data(_test_mode: bool) -> Result<(), String> {
    let seed = data_dir().map(|dir| dir.join("catalog-seed.ndjson"));
    let (ledger, catalog, extensions) = db::initialize(move |c| {
        let ledger = finance::read_ledger(c)?;
        let seed = seed.and_then(|path| std::fs::read_to_string(path).ok());
        let catalog = data::catalog::read_catalog(c, seed)?;
        Ok((ledger, catalog, data::extensions::read_startup(c)))
    })
    .await?;
    finance::publish_loaded(ledger);
    data::catalog::publish_loaded(catalog);
    data::assistant::migrate_pending_meals()?;
    // Capture must be published before conversation migration adopts old
    // drafts. The other stores in each group are independent, with at most
    // three WAL readers running together and no actionable UI yet.
    futures::try_join!(
        capture::load_async(),
        data::statement_import::load_async(),
        data::market::load_async(),
    )?;
    futures::try_join!(
        meals::load_async(),
        favorites::load_async(),
        data::assistant::load_async(),
    )?;
    futures::try_join!(
        notes::load_async(),
        weights::load_async(),
        body_metrics::load_async(),
    )?;
    wearable::load_async().await?;
    updates::load();
    backup::load();
    data::extensions::load_startup(extensions);
    #[cfg(all(debug_assertions, target_os = "linux"))]
    if _test_mode {
        preview::install_dev_package().await?;
    }
    Ok(())
}

fn ready_content(native_slots: native_slots::NativeSlots) -> AnyElement {
    // One foreground trigger per service. Linking a device or configuring
    // backup no longer competes with a duplicate initial lifecycle request.
    data::extensions::integrations::observe_lifecycle();
    data::extensions::measurements::watch();
    clock::start();
    let backing_up = computed(backup::automatic_enabled);
    effect(move || {
        if backing_up.get()
            && lifecycle() == nsh_core::platform::Lifecycle::Active
            && network().online()
        {
            tasks::spawn_app(async {
                let _ = backup::backup_now(false).await;
            });
        }
    });
    data::incoming::listen();
    data::accessibility::listen();
    data::sms_capture::listen();
    data::payment_notices::listen();
    data::diagnostics::watch_mode();
    data::keyboard::track();
    photos::sweep_orphans();
    #[cfg(target_os = "android")]
    spawn(data::backup_file::sweep_exports());
    data::market::start();
    effect(|| {
        if lifecycle() == nsh_core::platform::Lifecycle::Active && network().online() {
            updates::check(false);
        }
    });
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    preview::apply();
    // Screens capture theme colors while they are built; a new theme
    // rebuilds the shell. Navigation lives in globals, so the open route stays.
    let theme = computed(settings::theme);
    dynamic(move || {
        let _ = theme.get();
        untracked(|| {
            view()
                .flex_1()
                .bg(color::canvas())
                .text_color(color::body())
                .child(shell::shell(native_slots))
                .into_element()
        })
    })
    .into_element()
}
