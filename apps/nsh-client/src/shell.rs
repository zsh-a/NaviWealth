//! The app shell: the home at the bottom of the navigation stack and the
//! pages the routes open over it. No page logic here.

use nsh_base::nav_stack;
use nsh_core::prelude::*;

use crate::{
    nav::{self, Route},
    pages::{body_profile_page, edit_meal_page, home_page, model_page, settings_page},
};

pub fn shell(native_slots: crate::native_slots::NativeSlots) -> impl IntoElement {
    let finance = crate::pages::finance::host();
    let meals = crate::pages::meal_detail::host();
    let health = crate::pages::home::health_record_host();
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
                            #[cfg(feature = "extensions")]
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
                            Route::Assistant => crate::pages::assistant::page(),
                            Route::SavedMemories => crate::pages::assistant::memories_page(),
                            Route::Settings => settings_page(),
                            Route::BodyProfile => body_profile_page(),
                            Route::ModelSettings => model_page(),
                            Route::SearchSettings => {
                                crate::pages::settings_connections::search_page()
                            }
                            #[cfg(feature = "extensions")]
                            Route::IntegrationCredentials(owner) => {
                                crate::pages::integration_credentials::credentials_page(owner)
                            }
                            Route::BackupSettings => crate::pages::settings_backup::backup_page(),
                            Route::AutoCaptureSettings => {
                                crate::pages::settings_auto_capture::auto_capture_page()
                            }
                            Route::Diagnostics(module) => {
                                crate::pages::settings_diagnostics::page(module.as_deref())
                            }
                            Route::DiagnosticTrace(trace) => {
                                crate::pages::settings_diagnostics::trace_page(trace)
                            }
                            Route::DataFlow => crate::pages::settings_status::data_flow_page(),
                            #[cfg(feature = "extensions")]
                            Route::Extensions => crate::pages::extensions_page::extensions_page(),
                            #[cfg(feature = "extensions")]
                            Route::ExtensionDetail(id) => {
                                crate::pages::extensions_page::extension_detail_page(id)
                            }
                            #[cfg(feature = "extensions")]
                            Route::ExtensionPage(id) => {
                                let slot = native_slots.for_feature(&id, index);
                                crate::pages::extensions_page::extension_content_page(id, slot)
                            }
                            #[cfg(feature = "extensions")]
                            Route::ExtensionFeature {
                                extension,
                                route,
                                params,
                            } => {
                                let slot = native_slots.for_feature(&extension, index);
                                crate::pages::extensions_page::extension_feature_page(
                                    extension, route, params, index, slot,
                                )
                            }
                            #[cfg(feature = "extensions")]
                            Route::ProviderUnavailable { kind, params } => {
                                crate::pages::extensions_page::provider_recovery_page(kind, params)
                            }
                            #[cfg(feature = "extensions")]
                            Route::ExtensionProposal {
                                session_id,
                                proposal_id,
                            } => crate::pages::extensions_page::extension_proposal_page(
                                session_id,
                                proposal_id,
                            ),
                            #[cfg(feature = "extensions")]
                            Route::ExtensionReview { selection, area } => {
                                crate::pages::review_v5::extension_review_page(selection, area)
                            }
                            #[cfg(feature = "extensions")]
                            Route::RecordsDay { day, filter } => {
                                crate::pages::records::records_day_page(day, filter)
                            }
                            #[cfg(feature = "extensions")]
                            Route::ReviewNoteDay(day) => {
                                crate::pages::review_note::note_day_page(day)
                            }
                            Route::SavedBatch { id, records } => {
                                crate::pages::receipt::batch_page(id, records)
                            }
                            Route::SavedObservation { record, .. } => {
                                crate::pages::receipt::observation_page(record)
                            }
                            Route::Spending {
                                from,
                                to,
                                category,
                                currency,
                            } => crate::pages::finance_review::spending_page(
                                from, to, category, currency,
                            ),
                            Route::StatementImport => {
                                crate::pages::statement_import::statement_import_page(false)
                            }
                            Route::ReceiptReview => {
                                crate::pages::statement_import::statement_import_page(true)
                            }
                            Route::Account(_)
                            | Route::Holding(_)
                            | Route::ArchivedAccounts
                            | Route::ClosedHoldings
                            | Route::AssetHistory { .. }
                            | Route::AssetSnapshots
                            | Route::PricesAndRates(_)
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
        .child(crate::pages::assets::create_account_host())
        .child(crate::pages::assets::repay_account_host())
        .child(crate::pages::holdings::add_trade_host())
        .child(crate::presentation::host())
        .child(crate::pages::records_jump::host());
    #[cfg(feature = "extensions")]
    let root = root
        .child(crate::ui::extension_surfaces::event_host())
        .child(crate::pages::model_task_review::host())
        .child(crate::pages::file_task_review::host())
        .child(crate::pages::source_task_review::host());
    root
}
