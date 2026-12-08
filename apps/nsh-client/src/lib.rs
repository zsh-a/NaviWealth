//! NaviWealth's local-first NSH client for finance and health. Domain crates
//! own record models, calculations and validated repositories; this app owns
//! device adapters, reactive UI and explicitly confirmed cross-domain writes.

#[cfg(not(feature = "extensions"))]
compile_error!("NaviWealth requires the extension runtime");

mod data;
pub mod domain;
mod i18n;
mod native_slots;
mod nav;
mod pages;
mod presentation;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod preview;
mod scale;
mod shell;
mod ui;

use std::time::Duration;

use nsh_core::prelude::*;

use crate::{
    data::{
        backup, body_metrics, capture, clock, db, favorites, finance, garmin, meals, notes, photos,
        settings, tasks, updates, weights,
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
        .module::<ui::design::Design>()
        .module::<scale::Scale>()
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
#[cfg(feature = "extensions")]
#[doc(hidden)]
pub fn use_host_public_search_transport() {
    data::assistant::use_host_public_search_transport();
}

/// The optional capabilities supplied by the mixed TSX entry.
#[derive(Clone, PartialEq, Props)]
pub struct AppProps {
    /// The TSX entry can present the scale flow through the Android host.
    #[prop(default)]
    pub scale_enabled: Prop<bool>,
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

/// Requests handled by the mixed TSX entry, outside the existing Rust pages.
#[derive(Clone, PartialEq, Event)]
pub enum AppEvent {
    /// Open the scale connection and measurement flow.
    OpenScale,
}

/// The root: loads what the device keeps, keeps "today" current, and shows
/// the navigation stack on the canvas.
#[component]
pub fn App(props: AppProps, cx: Scope<AppEvent>) -> impl IntoElement {
    app_content(props, cx)
}

fn app_content(props: AppProps, cx: Scope<AppEvent>) -> impl IntoElement {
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
        #[cfg(feature = "extensions")]
        use_host_public_search_transport();
    }
    scale::provide_launcher(props.scale_enabled.get(), move || {
        cx.emit(AppEvent::OpenScale)
    });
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
            .bg(color::CANVAS)
            .items_center()
            .justify_center()
            .child(ui::feedback::spinner(28.0, color::MUTED))
            .into_element(),
        Some(Err(_)) => view()
            .flex_1()
            .bg(color::CANVAS)
            .p(px(space::GUTTER))
            .pt_safe_area_plus(px(40.0))
            .gap_4()
            .child(
                text(|| s().storage_unavailable)
                    .typo(Type::Title)
                    .text_color(color::INK),
            )
            .child(
                text(|| s().storage_unavailable_body)
                    .typo(Type::Body)
                    .text_color(color::BODY),
            )
            .into_element(),
        Some(Ok(())) => untracked(|| ready_content(native_slots)),
    })
    .into_element()
}

/// Open and validate the local snapshot before exposing actionable UI. Heavy
/// reads execute off the engine; only committed mirrors are published here.
async fn start_data(_test_mode: bool) -> Result<(), String> {
    let seed = data_dir().map(|dir| dir.join("catalog-seed.ndjson"));
    let (ledger, catalog) = db::initialize(move |c| {
        let ledger = finance::read_ledger(c)?;
        let seed = seed.and_then(|path| std::fs::read_to_string(path).ok());
        let catalog = data::catalog::read_catalog(c, seed)?;
        Ok((ledger, catalog))
    })
    .await?;
    finance::publish_loaded(ledger);
    data::catalog::publish_loaded(catalog);
    data::assistant::migrate_pending_meals()?;
    capture::load_async().await?;
    data::statement_import::load_async().await?;
    data::market::load_async().await?;
    meals::load_async().await?;
    favorites::load_async().await?;
    data::assistant::load_async().await?;
    notes::load_async().await?;
    weights::load_async().await?;
    body_metrics::load_async().await?;
    garmin::load_async().await?;
    updates::load();
    backup::load();
    #[cfg(feature = "extensions")]
    data::extensions::load();
    #[cfg(all(debug_assertions, target_os = "linux"))]
    if _test_mode {
        preview::install_dev_package().await?;
    }
    Ok(())
}

fn ready_content(native_slots: native_slots::NativeSlots) -> AnyElement {
    // One foreground trigger per service. Linking a device or configuring
    // backup no longer competes with a duplicate initial lifecycle request.
    let linked = computed(garmin::connected);
    effect(move || {
        if linked.get() && lifecycle() == nsh_core::platform::Lifecycle::Active {
            garmin::resume();
            tasks::spawn_app(garmin::refresh(false));
        }
    });
    let backing_up = computed(backup::configured);
    effect(move || {
        if backing_up.get() && lifecycle() == nsh_core::platform::Lifecycle::Active {
            tasks::spawn_app(async {
                let _ = backup::backup_now(false).await;
            });
        }
    });
    data::incoming::listen();
    data::keyboard::track();
    photos::sweep_orphans();
    #[cfg(target_os = "android")]
    spawn(data::backup_file::sweep_exports());
    data::market::start();
    // Midnight, and coming back to the app, move "today" on.
    set_interval(Duration::from_secs(30), clock::tick);
    effect(move || {
        if lifecycle() == nsh_core::platform::Lifecycle::Active {
            untracked(clock::tick);
        }
    });
    effect(|| {
        if lifecycle() == nsh_core::platform::Lifecycle::Active {
            updates::check(false);
        }
    });
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    preview::apply();
    view()
        .flex_1()
        .bg(color::CANVAS)
        .text_color(color::BODY)
        .child(shell::shell(native_slots))
        .into_element()
}
