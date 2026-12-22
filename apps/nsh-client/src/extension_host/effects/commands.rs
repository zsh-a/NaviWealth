//! Resolve owner-approved commands against the current extension and scope.
use super::*;
use crate::shell::actions::{Open, today_action};
/// Only a current owner action with the declared record kinds may reach this
/// adapter. The generic structured draft parser and existing conversation
/// confirmation are shared with the assistant; nothing is committed here.
fn propose_records(extension: &str, records: &[Value]) -> Result<(), String> {
    let provider =
        crate::extension_host::get(extension).ok_or("extension is no longer installed")?;
    let manifest = provider.manifest();
    assistant::conversation::open_extension_records(
        ExtensionReceipt {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
        },
        records,
    )?;
    nav::push(Route::Assistant);
    Ok(())
}

pub(in crate::extension_host) enum CommandOutcome {
    Native,
    PrivateChanged,
}

pub(in crate::extension_host) fn command(
    extension: &str,
    command: &Command,
    private: Option<&PrivateDatabase>,
    scope: &Scope,
    active: impl Fn() -> bool + 'static,
) -> Result<CommandOutcome, String> {
    let result = match command {
        Command::PrivateTransaction { operations } => {
            let database = private.ok_or("private database is not declared")?;
            let next = database.transact(operations)?;
            crate::extension_host::storage::private_data::commit(extension, database, &next)?;
            return Ok(CommandOutcome::PrivateChanged);
        }
        Command::ProposeRecords { records } => propose_records(extension, records),
        Command::RecordAction { record, action } => {
            crate::shell::record_actions::perform(record, *action)
        }
        Command::TodayAction { target } => today_action(*target),
        Command::OpenSettings {} => {
            nav::push(Route::Settings);
            Ok(())
        }
        Command::OpenIntegrationCredentials {} => {
            let owner = crate::extension_host::capabilities::integrations::owner(extension)?;
            nav::push(Route::IntegrationCredentials(owner));
            Ok(())
        }
        Command::RunIntegration { task, input } => {
            crate::extension_host::capabilities::integrations::start(extension, task, input.clone())
        }
        Command::StopIntegration {} => {
            crate::extension_host::capabilities::integrations::stop(extension)
        }
        Command::RecordUtility { target } => {
            match target {
                RecordUtility::NewEntry => today_action(TodayAction::NewEntry)?,
                RecordUtility::NewEntryOn { day } => {
                    crate::features::assistant::begin_record_day(day.parse()?)?;
                    if crate::features::assistant::ready() {
                        today_action(TodayAction::NewEntry)?;
                    } else {
                        nav::push(Route::Assistant);
                    }
                }
                RecordUtility::QuickExpense { day } => crate::shell::presentation::present(
                    crate::shell::presentation::Task::QuickExpense(day.parse()?),
                ),
                RecordUtility::StatementImport => nav::push(Route::StatementImport),
                RecordUtility::ReviewReceipts => nav::push(Route::ReceiptReview),
                RecordUtility::Tracking => {
                    crate::features::extensions::ui::extension_surfaces::open_library()
                }
                RecordUtility::AllDays => nav::all_records(),
                RecordUtility::ChooseDay { day, filter } => {
                    crate::shell::records_jump::open(
                        extension, scope, day, *filter, false, active,
                    )?;
                }
                RecordUtility::ChooseTimelineDay { day, filter } => {
                    crate::shell::records_jump::open(extension, scope, day, *filter, true, active)?;
                }
            }
            Ok(())
        }
        Command::OpenReviewDay { selection, day } => {
            let parsed = day
                .parse::<navi_health::meal::Day>()
                .map_err(|_| "invalid review day")?;
            if parsed.to_string() != *day
                || !review_summary::selected_days(*selection).contains(&parsed)
                || (crate::features::health::meals::summary(parsed).meals == 0
                    && crate::features::health::weights::on(parsed).is_none())
            {
                return Err("no measured records on that day in the selected period".into());
            }
            nav::open_records_day(parsed, nav::RecordsFocus::All);
            Ok(())
        }
        Command::OpenReviewFinance { selection, target } => {
            let owner = crate::extension_host::get(extension)
                .ok_or("review extension no longer available")?;
            review_summary::finance_target(owner.manifest(), *selection, target)?;
            match target {
                ReviewFinanceTarget::SpendingDay { day } => {
                    nav::open_records_day(
                        day.parse().map_err(|_| "invalid spending day")?,
                        nav::RecordsFocus::Transactions,
                    );
                }
                ReviewFinanceTarget::Budget => {
                    crate::shell::presentation::present(crate::shell::presentation::Task::Budget)
                }
                ReviewFinanceTarget::Trend => {
                    let days = review_summary::selected_days(*selection);
                    nav::push(Route::AssetHistory {
                        comparison: Some((days[0].plus_days(-1), days[days.len() - 1])),
                    });
                }
                ReviewFinanceTarget::ExchangeRate { currency } => {
                    let days = review_summary::selected_days(*selection);
                    nav::push(Route::HistoricalRate {
                        currency: review_summary::currency(*currency),
                        from: days[0].plus_days(-1),
                        to: days[days.len() - 1].min(clock::today()),
                    });
                }
                ReviewFinanceTarget::Holding { id } => nav::push(Route::Holding(id.clone())),
                ReviewFinanceTarget::Transaction { id, day, .. } => {
                    crate::shell::record_actions::perform(
                        &RecordRef {
                            kind: RecordType::Transaction,
                            id: id.clone(),
                            day: day.clone(),
                        },
                        RecordAction::Open,
                    )?;
                }
            }
            Ok(())
        }
        Command::OpenReviewBody { selection, target } => {
            let owner = crate::extension_host::get(extension)
                .ok_or("review extension no longer available")?;
            review_summary::body_target(owner.manifest(), *selection, target)?;
            match target {
                ReviewBodyTarget::CalorieGoal => {
                    crate::shell::presentation::present(crate::shell::presentation::Task::Goal)
                }
                ReviewBodyTarget::BodyProfile => nav::push(Route::BodyProfile),
                ReviewBodyTarget::WeightDay { day } => {
                    crate::shell::record_actions::perform(
                        &RecordRef {
                            kind: RecordType::Weight,
                            id: day.clone(),
                            day: day.clone(),
                        },
                        RecordAction::Open,
                    )?;
                }
            }
            Ok(())
        }
        Command::OpenReviewEvent {
            selection,
            event,
            id,
            day,
        } => {
            if crate::shell::record_actions::overlay_open() {
                return Err("another record workflow is open".into());
            }
            let owner = crate::extension_host::get(extension)
                .ok_or("review extension no longer available")?;
            let record =
                review_summary::event_target(owner.manifest(), *selection, event, id, day)?;
            Open::Event(Box::new(record)).present();
            Ok(())
        }
        Command::OpenReviewNote { selection, day } => {
            let owner = crate::extension_host::get(extension)
                .ok_or("review extension no longer available")?;
            let spec = owner
                .manifest()
                .inputs
                .review
                .as_ref()
                .ok_or("review notes are not declared")?;
            spec.check_selection(selection)?;
            spec.check_section(navi_extensions::ReviewSection::Notes)?;
            let parsed = day
                .parse::<navi_health::meal::Day>()
                .map_err(|_| "invalid Review note day")?;
            if parsed.to_string() != *day
                || !review_summary::selected_days(*selection).contains(&parsed)
            {
                return Err("Review note day outside selected period".into());
            }
            nav::push(Route::ReviewNoteDay(parsed));
            Ok(())
        }
        Command::ReviewReading { selection, target } => {
            let owner = crate::extension_host::get(extension)
                .ok_or("review extension no longer available")?;
            review_summary::reading_target(owner.manifest(), *selection, target, active)
        }
        Command::OpenPage { route, params } => nav::open_extension_page(extension, route, params),
        Command::AccountAction { id, target } => account_detail::action(id, target),
        Command::HoldingAction { id, target } => holding_detail::action(id, target),
        Command::ValuationAction { target } => valuation::action(scope, target),
        Command::AssetHistoryAction { target } => asset_history::action(scope, target),
        Command::OpenAccount { id } => {
            let account = Account::parse(id).map_err(|_| "invalid account identity")?;
            let archived = crate::extension_host::get(extension).is_some_and(|ext| {
                crate::extension_host::registry::providers::granted_scope(
                    &ext,
                    scope,
                    navi_extensions::EntryPointKind::ArchivedAccounts,
                )
            });
            let available = if archived {
                asset_archive::account_available(&account)
            } else {
                portfolio::account_available(&account)
            };
            if account.as_str() != id || !available {
                return Err("account is no longer available".into());
            }
            nav::push(Route::Account(id.clone()));
            Ok(())
        }
        Command::OpenAssetTool { tool } => {
            nav::push(match tool {
                AssetTool::NewEntry => {
                    Open::NewAsset.present();
                    return Ok(CommandOutcome::Native);
                }
                AssetTool::CreateAccount => {
                    Open::NewAccount.present();
                    return Ok(CommandOutcome::Native);
                }
                AssetTool::Watchlist => {
                    crate::features::finance::ui::investments::watchlist();
                    return Ok(CommandOutcome::Native);
                }
                AssetTool::StatementImport => Route::StatementImport,
                AssetTool::ArchivedAccounts => Route::ArchivedAccounts,
                AssetTool::ClosedHoldings => Route::ClosedHoldings,
                AssetTool::PricesAndRates => Route::PricesAndRates(None),
                AssetTool::AssetHistory => Route::AssetHistory {
                    comparison: portfolio::comparison_days(),
                },
                AssetTool::AssetHistoryAll => Route::AssetHistory { comparison: None },
                AssetTool::AssetSnapshots => Route::AssetSnapshots,
            });
            Ok(())
        }
        Command::RetryPortfolioQuotes {} => {
            if portfolio::quote_refresh() != navi_extensions::PortfolioQuoteRefresh::Failed {
                return Err("No failed quote request to retry.".into());
            }
            crate::features::finance::market::retry_quotes();
            Ok(())
        }
        Command::OpenMissingPortfolioRate { currency } => {
            let pair = navi_finance::currency::Currency::parse(currency)
                .ok_or("Invalid foreign currency.")?;
            if !portfolio::missing_rate(pair) {
                return Err(
                    "This currency is no longer missing from the current valuation.".into(),
                );
            }
            nav::open_semantic_or_recovery(
                navi_extensions::EntryPointKind::ValuationMaintenance,
                std::collections::BTreeMap::from([
                    (
                        "security".into(),
                        navi_extensions::RouteParam::Text(String::new()),
                    ),
                    (
                        "currency".into(),
                        navi_extensions::RouteParam::Text(currency.clone()),
                    ),
                    (
                        "section".into(),
                        navi_extensions::RouteParam::Text("rates".into()),
                    ),
                ]),
            );
            Ok(())
        }
        Command::OpenHolding { id } => {
            let book = finance::holdings_snapshot();
            let closed = crate::extension_host::get(extension).is_some_and(|ext| {
                crate::extension_host::registry::providers::granted_scope(
                    &ext,
                    scope,
                    navi_extensions::EntryPointKind::ClosedHoldings,
                )
            });
            let available = if closed {
                asset_archive::holding_available(id)
            } else {
                book.securities.iter().any(|security| {
                    security.id == *id
                        && book
                            .position(security, clock::today().0)
                            .is_ok_and(|position| position.quantity != 0)
                }) || crate::features::finance::catalog::watched().contains(id)
            };
            if !available {
                return Err("holding is no longer available".into());
            }
            nav::push(Route::Holding(id.clone()));
            Ok(())
        }
    };
    result.map(|()| CommandOutcome::Native)
}
