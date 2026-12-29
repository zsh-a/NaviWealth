//! The app shell: the home at the bottom of the navigation stack and the
//! pages the routes open over it. No page logic here.

mod activity;
pub(crate) mod attention;
use nsh_base::nav_stack;
use nsh_core::prelude::*;

use crate::{
    features::{
        health::ui::meal_editor::edit_meal_page,
        settings::ui::{body::body_profile_page, model::model_page, overview::settings_page},
    },
    shell::{home::home_page, nav::Route},
};

pub fn shell(native_slots: crate::shell::native_slots::NativeSlots) -> impl IntoElement {
    crate::extension_host::capabilities::file_tasks::watch();
    let finance = crate::features::finance::ui::transactions::host();
    let meals = crate::features::health::ui::meal_detail::host();
    let health = crate::shell::home::health_record_host();
    let root = view()
        .flex_1()
        .child(
            nav_stack()
                .flex_1()
                .child(home_page().key("home"))
                .child(each(
                    || nav::open().into_iter().enumerate().collect::<Vec<_>>(),
                    |(index, route): &(usize, Route)| {
                        // Native feature slots belong to a navigation frame. Retargeting
                        // an account after rename must keep the same mounted slot; the
                        // TSX page observes the new scope and remounts its content.
                        let key = match route {
                            Route::ExtensionFeature {
                                extension, route, ..
                            } => {
                                format!("native-feature:{extension}:{route}")
                            }
                            _ => route.key(),
                        };
                        (*index, key)
                    },
                    move |route, depth| {
                        let (index, route) = route.get_untracked();
                        let page = match route {
                            Route::EditMeal(id) => edit_meal_page(&id),
                            Route::Assistant => crate::features::assistant::ui::page(),
                            Route::LocalAnalysis => crate::features::assistant::ui::studio::analysis_page(),
                            Route::Commands => crate::features::assistant::ui::studio::commands_page(),
                            Route::SavedMemories(revision) => crate::features::assistant::ui::memories_page(revision),
                            Route::SavedViews(layout) => crate::features::assistant::ui::studio::views::page(layout),
                            Route::Insights => crate::features::assistant::ui::studio::insights::page(),
                            Route::Goals(id) => crate::features::goals::ui::page(id),
                            Route::Settings => settings_page(),
                            Route::BodyProfile => body_profile_page(),
                            Route::ModelSettings => model_page(),
                            Route::ModelProfileEdit(id) => {
                                crate::features::settings::ui::model::model_editor(id)
                            }
                            Route::AppearanceSettings => crate::features::settings::ui::overview::appearance_page(),
                            Route::UpdateSettings => crate::features::settings::ui::updates::updates_page(),
                            Route::IntegrationCredentials(owner) => {
                                crate::features::extensions::ui::integration_credentials::credentials_page(owner)
                            }
                            Route::BackupSettings => crate::features::backup::ui::overview::backup_page(),
                            Route::BackupCloud => crate::features::backup::ui::cloud::page(),
                            Route::BackupHistory(selected) => crate::features::backup::ui::overview::history_page(selected),
                            Route::BackupEncryption => {
                                crate::features::backup::ui::overview::encryption_page()
                            }
                            Route::BackupWebDav => crate::features::backup::ui::overview::webdav_page(),
                            Route::ManageStorage => crate::features::storage::ui::page(),
                            Route::PhotoLibrary { archived } => crate::features::storage::ui::gallery::page(archived),
                            Route::AutoCaptureSettings => {
                                crate::features::settings::ui::auto_capture::auto_capture_page()
                            }
                            Route::PaymentRules { merchants } => crate::features::settings::ui::rules::page(merchants),
                            Route::PaymentRule { provider,name } => crate::features::settings::ui::rules::editor(provider,name),
                            Route::Diagnostics(module) => {
                                crate::features::settings::ui::diagnostics::page(module.as_deref())
                            }
                            Route::DiagnosticTrace(trace) => {
                                crate::features::settings::ui::diagnostics::trace_page(trace)
                            }
                            Route::Extensions => crate::features::extensions::ui::manager::extensions_page(None),
                            Route::ExtensionStore(id) => crate::features::extensions::ui::manager::extensions_page(Some(id.clone())),
                            Route::ExtensionDetail(id) => {
                                crate::features::extensions::ui::manager::extension_detail_page(id)
                            }
                            Route::ExtensionPage(id) => {
                                let slot = native_slots.for_feature(&id, index);
                                crate::features::extensions::ui::manager::extension_content_page(id, slot)
                            }
                            Route::ExtensionFeature {
                                extension,
                                route,
                                params,
                            } => {
                                let slot = native_slots.for_feature(&extension, index);
                                crate::features::extensions::ui::manager::extension_feature_page(
                                    extension, route, params, index, slot,
                                )
                            }
                            Route::ProviderUnavailable { kind, params } => {
                                crate::features::extensions::ui::manager::provider_recovery_page(kind, params)
                            }
                            Route::ExtensionProposal {
                                session_id,
                                proposal_id,
                            } => crate::features::extensions::ui::manager::extension_proposal_page(
                                session_id,
                                proposal_id,
                            ),
                            Route::RecordsDay { day, filter } => {
                                crate::features::records::ui::records::records_day_page(day, filter)
                            }
                            Route::ReviewNoteDay(day) => {
                                crate::features::review::ui::note::note_day_page(day)
                            }
                            Route::SavedBatch { id, records } => {
                                crate::features::capture::ui::receipt::batch_page(id, records)
                            }
                            Route::SavedObservation { record, .. } => {
                                crate::features::capture::ui::receipt::observation_page(record)
                            }
                            Route::StatementImport => {
                                crate::features::import::ui::statement_import_page(false, None)
                            }
                            Route::FocusedReceipt(index) => crate::features::import::ui::statement_import_page(true, Some(index)),
                            Route::ReceiptReview => {
                                crate::features::import::ui::statement_import_page(true, None)
                            }
                            Route::SecuritySearch => crate::features::finance::ui::investments::search_page(false),
                            Route::BuySecurity => crate::features::finance::ui::investments::search_page(true),
                            Route::Account(_)
                            | Route::Holding(_)
                            | Route::AssetHistory { .. }
                            | Route::ExchangeRates
                            | Route::HistoricalRate { .. } => unreachable!(
                                "semantic feature intents are resolved before mounting"
                            ),
                        };
                        // Back on iOS and Android is the system's: it pops the page
                        // natively, and the routes follow.
                        page.on_dismiss(move || nav::truncate(depth.get_untracked()))
                    },
                )),
        )
        .child(finance)
        .child(meals)
        .child(health)
        .child(crate::features::finance::ui::assets::create_account_host())
        .child(crate::features::finance::ui::assets::repay_account_host())
        .child(crate::features::reminders::ui::host())
        .child(crate::features::finance::ui::investments::host())
        .child(crate::features::finance::ui::holdings::add_trade_host())
        .child(crate::shell::presentation::host())
        .child(crate::shell::records_jump::host());
    root.child(crate::features::extensions::ui::extension_surfaces::event_host())
        .child(crate::ui::date_picker::field_host())
        .child(crate::features::extensions::ui::model_task_review::host())
        .child(crate::features::extensions::ui::source_task_review::host())
}

pub(crate) mod components;
pub(crate) mod dock;
pub(crate) mod home;
pub(crate) mod native_slots;
pub(crate) mod nav;
pub(crate) mod presentation;
pub(crate) mod record_actions;
pub(crate) mod records_jump;

pub(crate) mod actions;
pub(crate) mod notices;
