//! The app shell: the home at the bottom of the navigation stack and the
//! pages the routes open over it. No page logic here.

use nsh_base::nav_stack;
use nsh_core::prelude::*;

use crate::{
    nav::{self, Route},
    pages::{body_profile_page, edit_meal_page, home_page, model_page, settings_page},
};

pub fn shell() -> impl IntoElement {
    crate::pages::assets::current::provide();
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
                    nav::open,
                    |route: &Route| route.key(),
                    |route, depth| {
                        let page = match route.get_untracked() {
                            Route::EditMeal(id) => edit_meal_page(&id),
                            Route::Assistant => crate::pages::assistant::page(),
                            Route::SavedMemories => crate::pages::assistant::memories_page(),
                            Route::Settings => settings_page(),
                            Route::BodyProfile => body_profile_page(),
                            Route::ModelSettings => model_page(),
                            Route::SearchSettings => {
                                crate::pages::settings_connections::search_page()
                            }
                            Route::GarminSettings => crate::pages::settings_garmin::garmin_page(),
                            Route::ScaleSettings => {
                                crate::pages::settings_connections::scale_page()
                            }
                            Route::BackupSettings => crate::pages::settings_backup::backup_page(),
                            Route::DataFlow => crate::pages::settings_status::data_flow_page(),
                            Route::EditGoal => crate::pages::quick_edit::goal_page(),
                            Route::EditBudget => crate::pages::quick_edit::budget_page(),
                            #[cfg(feature = "extensions")]
                            Route::Extensions => crate::pages::extensions_page::extensions_page(),
                            #[cfg(feature = "extensions")]
                            Route::ExtensionDetail(id) => {
                                crate::pages::extensions_page::extension_detail_page(id)
                            }
                            #[cfg(feature = "extensions")]
                            Route::ExtensionPage(id) => {
                                crate::pages::extensions_page::extension_content_page(id)
                            }
                            #[cfg(feature = "extensions")]
                            Route::ExtensionFeature {
                                extension,
                                route,
                                params,
                            } => crate::pages::extensions_page::extension_feature_page(
                                extension, route, params,
                            ),
                            #[cfg(feature = "extensions")]
                            Route::ExtensionProposal {
                                session_id,
                                proposal_id,
                            } => crate::pages::extensions_page::extension_proposal_page(
                                session_id,
                                proposal_id,
                            ),
                            Route::ReviewFinance => crate::pages::review_v5::finance_page(),
                            Route::ReviewBody => crate::pages::review_v5::body_page(),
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
                            Route::Account(name) => {
                                crate::pages::assets::account_page(&name, false)
                            }
                            Route::AccountCheck(name) => {
                                crate::pages::assets::account_page(&name, true)
                            }
                            #[cfg(feature = "extensions")]
                            Route::AccountTask { id, task } => {
                                crate::pages::assets::account_task_page(&id, task)
                            }
                            Route::ArchivedAccounts => {
                                crate::pages::assets::archived_accounts_page()
                            }
                            Route::Holding(id) => crate::pages::holdings::holding_page(&id),
                            #[cfg(feature = "extensions")]
                            Route::HoldingTask { id, task } => {
                                crate::pages::holdings::holding_task_page(&id, &task)
                            }
                            Route::SavedBatch { id, records } => {
                                crate::pages::receipt::batch_page(id, records)
                            }
                            Route::SavedObservation { record, .. } => {
                                crate::pages::receipt::observation_page(record)
                            }
                            Route::SavedTrade { security, trade } => {
                                crate::pages::holdings::holding_page_with_receipt(
                                    &security,
                                    Some(trade),
                                )
                            }
                            #[cfg(feature = "extensions")]
                            Route::NativeAssetHistory { comparison, window } => {
                                crate::pages::assets::history_page_with_window(
                                    comparison,
                                    Some(window),
                                )
                            }
                            Route::AssetHistory { comparison } => {
                                crate::pages::assets::history_page(comparison)
                            }
                            Route::AssetSnapshots => crate::pages::assets::snapshots_page(),
                            Route::AssetAllocation => crate::pages::assets::allocation_page(),
                            Route::ClosedHoldings => crate::pages::holdings::closed_page(),
                            Route::Spending {
                                from,
                                to,
                                category,
                                currency,
                            } => crate::pages::finance_review::spending_page(
                                from, to, category, currency,
                            ),
                            Route::StatementImport => {
                                crate::pages::statement_import::statement_import_page()
                            }
                            Route::PricesAndRates(id) => {
                                crate::pages::prices_and_rates::page(id, None)
                            }
                            Route::ExchangeRate(currency) => {
                                crate::pages::prices_and_rates::page(None, Some(currency))
                            }
                            #[cfg(feature = "extensions")]
                            Route::FxRateTask {
                                currency,
                                day,
                                range,
                            } => {
                                crate::pages::prices_and_rates::rate_task_page(currency, day, range)
                            }
                            Route::HistoricalRate { currency, from, to } => {
                                crate::pages::prices_and_rates::historical_rate(currency, from, to)
                            }
                        };
                        // Back on iOS and Android is the system's: it pops the page
                        // natively, and the routes follow.
                        page.on_dismiss(move || nav::truncate(depth.get_untracked()))
                    },
                )),
        )
        .child(finance)
        .child(meals)
        .child(health);
    #[cfg(feature = "extensions")]
    let root = root.child(when(
        || {
            matches!(
                nav::open().last(),
                Some(
                    Route::ExtensionPage(_)
                        | Route::ExtensionFeature { .. }
                        | Route::ExtensionDetail(_)
                )
            ) && !crate::pages::record_actions::overlay_open()
        },
        || crate::ui::toast::toast_view(|| safe_area().bottom.0 + 12.0),
    ));
    #[cfg(feature = "extensions")]
    let root = root
        .child(crate::ui::ext_view::event_host())
        .child(crate::pages::model_task_review::host())
        .child(crate::pages::file_task_review::host())
        .child(crate::pages::source_task_review::host());
    root
}
