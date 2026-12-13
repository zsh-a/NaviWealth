#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) mod preview;
use crate::{
    features::{
        backup::workflow as backup,
        capture::workflow as capture,
        finance::ledger as finance,
        health::{body_metrics, favorites, meals, wearable, weights},
        review::notes,
        settings::preferences as settings,
    },
    infrastructure::{clock, database as db, photos, tasks},
    platform::updates,
    shell,
    ui::color,
};
use nsh_core::prelude::*;

/// Open and validate the local snapshot before exposing actionable UI. Heavy
/// reads execute off the engine; only committed mirrors are published here.
pub(crate) async fn start_data(_test_mode: bool) -> Result<(), String> {
    let seed = data_dir().map(|dir| dir.join("catalog-seed.ndjson"));
    let (ledger, catalog, extensions) = db::initialize(move |c| {
        let ledger = finance::read_ledger(c)?;
        let seed = seed.and_then(|path| std::fs::read_to_string(path).ok());
        let catalog = crate::features::finance::catalog::read_catalog(c, seed)?;
        Ok((ledger, catalog, crate::extension_host::read_startup(c)))
    })
    .await?;
    finance::publish_loaded(ledger);
    crate::features::finance::catalog::publish_loaded(catalog);
    crate::features::assistant::migrate_pending_meals()?;
    // Capture must be published before conversation migration adopts old
    // drafts. The other stores in each group are independent, with at most
    // three WAL readers running together and no actionable UI yet.
    futures::try_join!(
        capture::load_async(),
        crate::features::import::statement_import::load_async(),
        crate::features::finance::market::load_async(),
    )?;
    futures::try_join!(
        meals::load_async(),
        favorites::load_async(),
        crate::features::assistant::load_async(),
    )?;
    futures::try_join!(
        notes::load_async(),
        weights::load_async(),
        body_metrics::load_async(),
    )?;
    wearable::load_async().await?;
    updates::load();
    backup::load();
    crate::extension_host::load_startup(extensions);
    #[cfg(all(debug_assertions, target_os = "linux"))]
    if _test_mode {
        crate::app::preview::install_dev_package().await?;
    }
    Ok(())
}

pub(crate) fn ready_content(native_slots: crate::shell::native_slots::NativeSlots) -> AnyElement {
    // One foreground trigger per service. Linking a device or configuring
    // backup no longer competes with a duplicate initial lifecycle request.
    crate::extension_host::capabilities::integrations::observe_lifecycle();
    crate::extension_host::bridge::measurements::watch();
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
    crate::platform::incoming::listen();
    crate::platform::accessibility::listen();
    crate::platform::sms_capture::listen();
    crate::platform::payment_notices::listen();
    crate::infrastructure::diagnostics::watch_mode();
    crate::platform::keyboard::track();
    photos::sweep_orphans();
    #[cfg(target_os = "android")]
    spawn(crate::features::backup::backup_file::sweep_exports());
    crate::features::finance::market::start(shell::nav::market_view);
    effect(|| {
        if lifecycle() == nsh_core::platform::Lifecycle::Active && network().online() {
            updates::check(false);
        }
    });
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    crate::app::preview::apply();
    // Screens capture theme colors while they are built; a new theme
    // rebuilds the shell. Navigation lives in globals, so the open route stays.
    let theme = computed(settings::theme);
    let tint = animated_value(1.0);
    let previous = stored(untracked(|| (settings::theme(), settings::appearance())));
    effect(move || {
        let current = (theme.get(), settings::appearance());
        let changed = previous.replace(current) != current;
        if changed && !reduce_motion() {
            tint.set(0.88);
            tint.timing(1.0, crate::ui::motion::FAST, crate::ui::motion::SETTLE);
        }
    });
    dynamic(move || {
        let _ = theme.get();
        untracked(|| {
            view()
                .flex_1()
                .bg(color::canvas())
                .text_color(color::body())
                .child(
                    view()
                        .flex_1()
                        .bind_opacity(&tint)
                        .child(shell::shell(native_slots)),
                )
                .into_element()
        })
    })
    .into_element()
}

/// The home's tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Today,
    Records,
    Assets,
    Review,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Today, Tab::Records, Tab::Assets, Tab::Review];
}
