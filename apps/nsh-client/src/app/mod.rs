pub(crate) mod actions;
pub(crate) mod changes;
#[cfg(any(debug_assertions, not(any(target_os = "android", target_os = "ios"))))]
mod fixtures;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(crate) mod preview;
pub(crate) mod projections;
pub(crate) mod stores;
use crate::{
    appearance::look,
    features::{
        backup::workflow as backup, capture::workflow as capture, finance::ledger as finance,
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
pub(crate) async fn start_data(_test_mode: bool, reading: Signal<bool>) -> Result<(), String> {
    #[cfg(target_os = "android")]
    if !_test_mode {
        spawn(crate::ui::haptics::detect_motor());
    }
    let seed = data_dir().map(|dir| dir.join("catalog-seed.ndjson"));
    // Verify immutable installers alongside SQLite preparation. The registry
    // still consumes the same OnceLock result and checks every stored revision.
    let bundles =
        blocking(|| crate::extension_host::registry::registry_snapshot::bundled().map(|_| ()));
    let now = clock::now_ms();
    #[cfg(debug_assertions)]
    let fixture = if _test_mode {
        use nsh_core::storage::Storage;
        let value = Storage::get_item("fixture.finance");
        if value.is_some() {
            Storage::remove_item("fixture.finance");
        }
        value
    } else {
        None
    };
    #[cfg(debug_assertions)]
    let plans = matches!(fixture.as_deref(), Some("plans" | "cash-flow"));
    #[cfg(debug_assertions)]
    let forecast_day = (fixture.as_deref() == Some("cash-flow")).then(|| clock::day_of(now).0);
    let snapshot = db::initialize(move |c| {
        #[cfg(debug_assertions)]
        if plans
            && !c
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM finance_transactions)",
                    [],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(|e| e.to_string())?
        {
            use navi_extensions::Permission::*;
            fixtures::install(
                c,
                include_bytes!("../../../../crates/navi-extensions/examples/subs.nshpkg"),
                if forecast_day.is_some() {
                    &[
                        ReadFinance,
                        PublishFacts,
                        ReadPortfolio,
                        ReadAccountDetails,
                        PublishCashPlans,
                    ]
                } else {
                    &[ReadFinance, PublishFacts, ReadPortfolio, ReadAccountDetails]
                },
            )
            .map_err(|e| e.to_string())?;
            if let Some(day) = forecast_day {
                fixtures::seed_forecast(c, day)?;
            }
        }
        let ledger = finance::read_ledger(c)?;
        let seed = seed.and_then(|path| std::fs::read_to_string(path).ok());
        let catalog = crate::features::finance::catalog::read_catalog(c, seed)?;
        crate::features::assistant::persistence::recover_running(c, now)?;
        Ok((ledger, catalog, crate::extension_host::read_startup(c)))
    });
    let (snapshot, warm) = futures::join!(snapshot, bundles);
    if let Err(error) = warm {
        log::warn!("installer preparation worker: {error}");
    }
    let (publish_ledger, catalog, extensions) = snapshot?;
    settings::load()?;
    reading.set(true);
    publish_ledger();
    crate::features::finance::catalog::publish_loaded(catalog);
    #[cfg(debug_assertions)]
    seed_test_meals()?;
    // One WAL snapshot per reader, rather than reopening SQLite for each table.
    // The returned closures only publish on the engine, after all reads succeed.
    let (journal, body, conversations) = futures::try_join!(
        db::read(projections::journal),
        db::read(projections::body),
        crate::features::assistant::read_snapshot(),
    )?;
    batch(|| {
        journal();
        body();
        conversations();
    });
    updates::load();
    backup::load();
    crate::extension_host::load_startup(extensions);
    #[cfg(debug_assertions)]
    match fixture.as_deref() {
        Some("personal") => fixtures::seed_personal()?,
        Some("lunch-draft") => fixtures::seed_lunch_draft()?,
        Some("meal-payment") => fixtures::seed_meal_payment(),
        Some("plans") => fixtures::seed_subscription_scopes(),
        Some("rules") => fixtures::seed_rules(),
        Some("investments") => fixtures::seed_investments(false),
        Some("investment-bars") => fixtures::seed_investments(true),
        _ => {}
    }
    #[cfg(all(debug_assertions, target_os = "linux"))]
    if _test_mode {
        crate::app::preview::install_dev_package().await?;
    }
    Ok(())
}

/// Losing focus to a system dialog is not a reason to discard a warm screen.
pub(crate) fn watch_display_caches() {
    let hidden = computed(|| lifecycle() == nsh_core::platform::Lifecycle::Background);
    effect(move || {
        let background = hidden.get();
        photos::set_background(background);
        crate::extension_host::queries::query_runtime::set_background(background);
    });
}

pub(crate) fn ready_content(native_slots: crate::shell::native_slots::NativeSlots) -> AnyElement {
    // One foreground trigger per service. Linking a device or configuring
    // backup no longer competes with a duplicate initial lifecycle request.
    crate::extension_host::capabilities::integrations::observe_lifecycle();
    crate::extension_host::bridge::measurements::watch();
    clock::start();
    watch_display_caches();
    let online =
        computed(|| lifecycle() == nsh_core::platform::Lifecycle::Active && network().online());
    // Reuse the local midnight tick. If another file operation spans midnight,
    // check the schedule after it releases the lease.
    let backup_day = computed(move || {
        (online.get() && backup::automatic_enabled() && !backup::busy()).then(clock::today)
    });
    effect(move || {
        if backup_day.get().is_some() {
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
    photos::sweep_orphans(capture::photo_names());
    #[cfg(target_os = "android")]
    spawn(crate::features::backup::backup_file::sweep_exports());
    crate::features::finance::market::start(shell::nav::market_view);
    effect(move || {
        if online.get() {
            updates::check(false);
        }
    });
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    crate::app::preview::apply();
    // Screens capture theme colors while they are built; a new theme
    // rebuilds the shell. Navigation lives in globals, so the open route stays.
    let theme = computed(|| look().theme);
    let tint = animated_value(1.0);
    let drawn = || {
        let look = look();
        (look.theme, look.mode)
    };
    let previous = stored(untracked(drawn));
    effect(move || {
        let current = drawn();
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

/// Debug-only synthetic input for mixed and headless renderer tests.
#[cfg(debug_assertions)]
fn seed_test_meals() -> Result<(), String> {
    use nsh_core::storage::Storage;
    #[derive(serde::Deserialize)]
    struct Fixture {
        meals: Vec<navi_health::meal::Meal>,
        #[serde(default)]
        files: std::collections::HashMap<String, Vec<String>>,
        #[serde(default)]
        photos: std::collections::HashMap<String, Vec<[u8; 3]>>,
    }
    let Some(raw) = Storage::get_item("fixture.meals") else {
        return Ok(());
    };
    let mut fixture: Fixture = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    db::with(|c| -> Result<(), String> {
        let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
        for meal in fixture.meals {
            let mut files = fixture.files.remove(&meal.id).unwrap_or_default();
            for (index, color) in fixture
                .photos
                .get(&meal.id)
                .into_iter()
                .flatten()
                .enumerate()
            {
                let name = format!("fixture-{}-{index}.png", meal.id);
                let mut bytes = std::io::Cursor::new(Vec::new());
                image::RgbImage::from_pixel(120, 90, image::Rgb(*color))
                    .write_to(&mut bytes, image::ImageFormat::Png)
                    .map_err(|e| e.to_string())?;
                crate::infrastructure::photos::keep(&name, bytes.get_ref())?;
                files.push(name);
            }
            navi_health::store::insert_meal(&tx, &meal).map_err(|e| e.to_string())?;
            crate::features::records::attachments::replace(&tx, "meal", &meal.id, &files)
                .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())
    })
    .ok_or("database unavailable")??;
    Storage::remove_item("fixture.meals");
    Ok(())
}
