//! Typed native effects for the extension kernel. Only the owning domain
//! calculates financial figures; scripted business actions prepare review cards.
use super::query_runtime::Cancellation;
use crate::{
    data::{assistant, clock, finance},
    domain::extension_proposal::ExtensionReceipt,
    domain::{meal::Day, recognition::Lang},
    nav::{self, Route},
};
use jiff::civil::Date;
use navi_extensions::{
    AssetTool, Command, Inputs, Manifest, PrivateDatabase, Query, RecordAction, RecordRef,
    RecordType, RecordUtility, ReviewBodyTarget, ReviewFinanceTarget, ReviewSelection, Scope,
    ServiceCall, TodayAction, TodaySummary,
};
use navi_finance::{account::Account, journal::Transaction, review};
use serde_json::{Value, json};

mod account_detail;
mod asset_archive;
mod asset_history;
mod holding_detail;
mod portfolio;
mod valuation;
pub(super) use portfolio::quote_refresh as portfolio_quote_refresh;
mod records;
pub(crate) use records::record_photo;
mod review_summary;
mod snapshots;
mod today;
pub(super) use records::RecordSnapshot;
pub(super) use review_summary::ReviewSnapshot;
#[cfg(test)]
pub(super) use review_summary::snapshot as review_snapshot;

pub(crate) fn selected_review_scope(selection: ReviewSelection) -> Scope {
    let days = review_summary::selected_days(selection);
    Scope::Review {
        from: days[0].to_string(),
        to: days[days.len() - 1].to_string(),
    }
}

/// The kernel has already validated the requested capability and exact date
/// range. Read the complete journal, not a filtered transaction projection.
fn spending(from: &str, to: &str) -> Result<Value, String> {
    spending_in(
        &finance::transactions_snapshot(),
        from,
        to,
        crate::i18n::s().lang,
    )
}

fn spending_in(entries: &[Transaction], from: &str, to: &str, lang: Lang) -> Result<Value, String> {
    let first = from.parse::<Date>().map_err(|_| "invalid spending start")?;
    let last = to.parse::<Date>().map_err(|_| "invalid spending end")?;
    let start = entries.partition_point(|entry| entry.at.date() < first);
    let end = entries
        .partition_point(|entry| entry.at.date() <= last)
        .max(start);
    let summary = review::spending(&entries[start..end], first, last);
    let category_count = summary.categories.len();
    let categories = summary
        .categories
        .into_iter()
        .take(64)
        .map(|(name, minor)| {
            let label = Account::parse(&name).ok().map_or(name.clone(), |account| {
                crate::pages::finance::rows::category_label_for(&account, lang)
            });
            json!({"name": label, "minor": minor.to_string()})
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "currency": "CNY", "from": from, "to": to,
        "total_minor": summary.total.to_string(), "category_count": category_count, "categories": categories,
    }))
}

/// A health query projects the same validated series as the scoped snapshot,
/// restricted to the exact requested dates. Missing days remain absent.
fn health(from: &str, to: &str, manifest: &Manifest) -> Result<Value, String> {
    let spec = manifest
        .inputs
        .health
        .as_ref()
        .ok_or("health series not declared")?;
    let projection = crate::data::ext_inputs::HealthProjection::capture(
        spec,
        crate::data::wearable::integration_source(manifest),
    );
    project_health(from, to, spec, &projection)
}

fn project_health(
    from: &str,
    to: &str,
    spec: &navi_extensions::HealthSpec,
    projection: &crate::data::ext_inputs::HealthProjection,
) -> Result<Value, String> {
    let first = from.parse::<Date>().map_err(|_| "invalid health start")?;
    let last = to.parse::<Date>().map_err(|_| "invalid health end")?;
    let series = projection
        .series(spec, Some((Day(first), Day(last))))
        .filter(spec, Some((first, last)))
        .ok_or("health series not available")?;
    Ok(json!({"from":from,"to":to,"series":series}))
}

/// Only a current owner action with the declared record kinds may reach this
/// adapter. The generic structured draft parser and existing conversation
/// confirmation are shared with the assistant; nothing is committed here.
fn propose_records(extension: &str, records: &[Value]) -> Result<(), String> {
    let provider = super::get(extension).ok_or("extension is no longer installed")?;
    let manifest = provider.manifest();
    assistant::conversation::open_extension_records(
        ExtensionReceipt {
            id: manifest.id.clone(),
            name: manifest.name.clone(),
            version: manifest.version.clone(),
        },
        records,
    )
}

/// Fixed-purpose Today actions reuse the native workflow owners. No script
/// supplies dates, credentials, amounts or commits a record.
fn today_action(target: TodayAction) -> Result<(), String> {
    let day = clock::today();
    match target {
        TodayAction::NewEntry => nav::push(Route::Assistant),
        TodayAction::StatementImport => nav::push(Route::ReceiptReview),
        TodayAction::Records => {
            nav::truncate(0);
            nav::select(nav::Tab::Records);
        }
        TodayAction::DayRecords => nav::open_records_day(day, nav::RecordsFocus::All),
        TodayAction::Spending => {
            nav::open_records_day(day, nav::RecordsFocus::Transactions);
        }
        TodayAction::CalorieGoal => crate::presentation::present(crate::presentation::Task::Goal),
        TodayAction::Body => {
            let day = crate::pages::today::latest_body_day(day)
                .ok_or("No recorded weight to open")?
                .to_string();
            crate::pages::record_actions::perform(
                &RecordRef {
                    kind: RecordType::Weight,
                    id: day.clone(),
                    day,
                },
                RecordAction::Open,
            )?;
        }
        TodayAction::LogWeight => crate::pages::today::log_weight(),
        TodayAction::Review => {
            nav::truncate(0);
            nav::select(nav::Tab::Review);
        }
        TodayAction::Settings => nav::push(Route::Settings),
    }
    Ok(())
}

/// Domain-neutral dispatch boundary for the interaction loop. Adding a
/// capability does not add a new scheduling, lifetime or UI action path.
pub(super) struct QuerySnapshots<'a> {
    pub review: Option<&'a ReviewSnapshot>,
    pub records: Option<&'a RecordSnapshot>,
    pub today: Option<&'a TodaySummary>,
}

pub(super) async fn query(
    query: &Query,
    manifest: &Manifest,
    inputs: &Inputs,
    private: Option<&PrivateDatabase>,
    providers: &[super::services::ProviderSnapshot],
    shared_grants: &[String],
    snapshots: QuerySnapshots<'_>,
) -> Result<Value, String> {
    let review_data = snapshots.review;
    match query {
        Query::ServiceCall {
            provider,
            service,
            version,
            input,
        } => {
            super::services::run(
                ServiceCall {
                    provider: provider.clone(),
                    service: service.clone(),
                    version: version.clone(),
                    input: input.clone(),
                },
                manifest,
                &inputs.scope,
                providers,
                shared_grants,
            )
            .await
        }
        Query::PrivateRows {
            table,
            index,
            equals,
            page,
            descending,
        } => {
            let database = private.ok_or("private database is not declared")?;
            serde_json::to_value(database.query(
                table,
                index.as_deref(),
                equals,
                page,
                *descending,
            )?)
            .map_err(|error| error.to_string())
        }
        Query::Spending { from, to } => spending(from, to),
        Query::AccountDetail {
            id,
            transactions,
            checks,
        } => serde_json::to_value(account_detail::query(id, transactions, checks)?)
            .map_err(|error| error.to_string()),
        Query::HoldingDetail {
            id,
            period,
            trades,
            prices,
        } => serde_json::to_value(holding_detail::query(id, *period, trades, prices)?)
            .map_err(|error| error.to_string()),
        Query::ValuationRates {
            currency,
            period,
            rates,
            affected,
        } => serde_json::to_value(valuation::rates(currency, *period, rates, affected)?)
            .map_err(|error| error.to_string()),
        Query::ValuationCloses { security, page } => {
            serde_json::to_value(valuation::closes(security.as_deref(), page)?)
                .map_err(|error| error.to_string())
        }
        Query::ValuationCloseVersions {
            security,
            group,
            page,
        } => serde_json::to_value(valuation::versions(security.as_deref(), group, page)?)
            .map_err(|error| error.to_string()),
        Query::ValuationChanges { security, page } => {
            serde_json::to_value(valuation::changes(security.as_deref(), page)?)
                .map_err(|error| error.to_string())
        }
        Query::HistoricalRates { page } => {
            serde_json::to_value(valuation::historical(&inputs.scope, page)?)
                .map_err(|error| error.to_string())
        }
        Query::SnapshotHistory { period, page, gaps } => {
            serde_json::to_value(snapshots::history(*period, page, gaps)?)
                .map_err(|error| error.to_string())
        }
        Query::SnapshotDetail {
            id,
            balances,
            holdings,
        } => serde_json::to_value(snapshots::detail(id, balances, holdings)?)
            .map_err(|error| error.to_string()),
        Query::Portfolio {
            accounts,
            holdings,
            debts,
        } => serde_json::to_value(portfolio::current(accounts, holdings, debts)?)
            .map_err(|error| error.to_string()),
        Query::PortfolioAllocation {
            dimension,
            key,
            page,
        } => serde_json::to_value(portfolio::allocation(*dimension, key.as_deref(), page)?)
            .map_err(|error| error.to_string()),
        Query::PortfolioHistory { from, to } => {
            serde_json::to_value(portfolio::history(from, to)?).map_err(|error| error.to_string())
        }
        Query::AssetHistory { period, page, gaps } => {
            serde_json::to_value(asset_history::history(&inputs.scope, *period, page, gaps)?)
                .map_err(|error| error.to_string())
        }
        Query::AssetHistoryBreakdown { period, end, page } => {
            serde_json::to_value(asset_history::breakdown(&inputs.scope, *period, end, page)?)
                .map_err(|error| error.to_string())
        }
        Query::AssetArchive { kind, page } => {
            serde_json::to_value(asset_archive::query(*kind, page)?)
                .map_err(|error| error.to_string())
        }
        Query::Health { from, to } => health(from, to, manifest),
        Query::IntegrationStatus {} => {
            serde_json::to_value(super::integrations::status(&manifest.id))
                .map_err(|e| e.to_string())
        }
        Query::TodaySummary {} => {
            serde_json::to_value(snapshots.today.ok_or("Today snapshot not available")?)
                .map_err(|error| error.to_string())
        }
        Query::ReviewSummary { selection } => serde_json::to_value(
            review_data
                .ok_or("review snapshot not available")?
                .summary(*selection),
        )
        .map_err(|error| error.to_string()),
        Query::ReviewBodyDetail { selection, days } => serde_json::to_value(
            review_data
                .ok_or("review snapshot not available")?
                .body_detail(*selection, *days)?,
        )
        .map_err(|error| error.to_string()),
        Query::ReviewFinanceDetail {
            selection,
            kind,
            page,
        } => serde_json::to_value(
            review_data
                .ok_or("review snapshot not available")?
                .finance_detail(*selection, *kind, page)?,
        )
        .map_err(|error| error.to_string()),
        Query::ReviewEventDetail { selection, detail } => serde_json::to_value(
            review_data
                .ok_or("review snapshot not available")?
                .event_detail(*selection, detail)?,
        )
        .map_err(|error| error.to_string()),
        Query::ReviewReading { selection, page } => serde_json::to_value(
            review_data
                .ok_or("review snapshot not available")?
                .reading_detail(*selection, page)?,
        )
        .map_err(|error| error.to_string()),
        Query::Records {
            from,
            to,
            kinds,
            search,
            weights_only,
            page,
        } => serde_json::to_value(
            snapshots
                .records
                .ok_or("record snapshot not available")?
                .query(from, to, kinds, search.as_deref(), *weights_only, page)?,
        )
        .map_err(|error| error.to_string()),
        Query::Record { record } => serde_json::to_value(
            snapshots
                .records
                .ok_or("record snapshot not available")?
                .detail(record)?,
        )
        .map_err(|error| error.to_string()),
        Query::RecordDays {
            from,
            to,
            kinds,
            search,
            weights_only,
        } => serde_json::to_value(
            snapshots
                .records
                .ok_or("record snapshot not available")?
                .days(from, to, kinds, search.as_deref(), *weights_only)?,
        )
        .map_err(|error| error.to_string()),
        Query::PendingDrafts { page } => serde_json::to_value(
            snapshots
                .records
                .ok_or("record snapshot not available")?
                .pending_drafts(page)?,
        )
        .map_err(|error| error.to_string()),
    }
}

/// Direct native UI requests have no scripted continuation. Construct the
/// relevant snapshot at most once, only for the requested domain projection.
pub(super) async fn native_query(
    request: &Query,
    manifest: &Manifest,
    inputs: &Inputs,
    private: Option<&PrivateDatabase>,
    cancellation: Cancellation,
) -> Result<Value, String> {
    cancellation.check()?;
    if let Query::Spending { from, to } = request {
        let entries = finance::transactions_snapshot();
        let lang = crate::i18n::s().lang;
        let (from, to) = (from.clone(), to.clone());
        return nsh_core::prelude::blocking(move || {
            cancellation.check()?;
            let value = spending_in(&entries, &from, &to, lang)?;
            cancellation.check()?;
            Ok(value)
        })
        .await
        .map_err(|error| error.to_string())?;
    }
    if let Query::Health { from, to } = request {
        let spec = manifest
            .inputs
            .health
            .clone()
            .ok_or("health series not declared")?;
        let projection = crate::data::ext_inputs::HealthProjection::capture(
            &spec,
            crate::data::wearable::integration_source(manifest),
        );
        let (from, to) = (from.clone(), to.clone());
        return nsh_core::prelude::blocking(move || {
            cancellation.check()?;
            let value = project_health(&from, &to, &spec, &projection)?;
            cancellation.check()?;
            Ok(value)
        })
        .await
        .map_err(|error| error.to_string())?;
    }
    if matches!(request, Query::TodaySummary {}) {
        let mut snapshot = today::TodaySnapshot::current();
        snapshot.prepare_native().await?;
        cancellation.check()?;
        return nsh_core::prelude::blocking(move || {
            cancellation.check()?;
            let value =
                serde_json::to_value(snapshot.project()).map_err(|error| error.to_string())?;
            cancellation.check()?;
            Ok(value)
        })
        .await
        .map_err(|error| error.to_string())?;
    }
    if let Query::SnapshotHistory { period, page, gaps } = request {
        return serde_json::to_value(snapshots::native_history(*period, *page, *gaps).await?)
            .map_err(|error| error.to_string());
    }
    if let Query::SnapshotDetail {
        id,
        balances,
        holdings,
    } = request
    {
        return serde_json::to_value(
            snapshots::native_detail(id.clone(), *balances, *holdings).await?,
        )
        .map_err(|error| error.to_string());
    }
    if let Query::AccountDetail {
        id,
        transactions,
        checks,
    } = request
    {
        return serde_json::to_value(account_detail::native_query(id, transactions, checks).await?)
            .map_err(|error| error.to_string());
    }
    if let Query::HoldingDetail {
        id,
        period,
        trades,
        prices,
    } = request
    {
        return serde_json::to_value(
            holding_detail::native_query(id, *period, trades, prices).await?,
        )
        .map_err(|error| error.to_string());
    }
    if let Query::PortfolioHistory { from, to } = request {
        return serde_json::to_value(portfolio::native_history(from, to, cancellation).await?)
            .map_err(|error| error.to_string());
    }
    if let Query::Portfolio {
        accounts,
        holdings,
        debts,
    } = request
    {
        return serde_json::to_value(portfolio::native_current(accounts, holdings, debts).await?)
            .map_err(|error| error.to_string());
    }
    if matches!(
        request,
        Query::ReviewSummary { .. }
            | Query::ReviewFinanceDetail { .. }
            | Query::ReviewBodyDetail { .. }
            | Query::ReviewEventDetail { .. }
            | Query::ReviewReading { .. }
    ) {
        let mut snapshot = review_summary::snapshot_for(manifest, Some(request))
            .ok_or("review snapshot not available")?;
        if matches!(request, Query::ReviewReading { .. }) {
            snapshot.prepare_native_reading().await?;
        }
        let request = request.clone();
        return nsh_core::prelude::blocking(move || {
            cancellation.check()?;
            let result = match request {
                Query::ReviewSummary { selection } => {
                    serde_json::to_value(snapshot.summary(selection))
                }
                Query::ReviewFinanceDetail {
                    selection,
                    kind,
                    page,
                } => serde_json::to_value(snapshot.finance_detail(selection, kind, &page)?),
                Query::ReviewBodyDetail { selection, days } => {
                    serde_json::to_value(snapshot.body_detail(selection, days)?)
                }
                Query::ReviewEventDetail { selection, detail } => {
                    serde_json::to_value(snapshot.event_detail(selection, &detail)?)
                }
                Query::ReviewReading { selection, page } => {
                    serde_json::to_value(snapshot.reading_detail(selection, &page)?)
                }
                _ => unreachable!("guarded review query"),
            }
            .map_err(|error| error.to_string())?;
            cancellation.check()?;
            Ok(result)
        })
        .await
        .map_err(|error| error.to_string())?;
    }
    if matches!(
        request,
        Query::Records { .. }
            | Query::Record { .. }
            | Query::RecordDays { .. }
            | Query::PendingDrafts { .. }
    ) {
        let snapshot = records::snapshot_for(manifest, &inputs.scope, Some(request))
            .ok_or("record snapshot not available")?;
        return records::native_query(snapshot, request.clone(), cancellation).await;
    }
    if let Query::PortfolioAllocation {
        dimension,
        key,
        page,
    } = request
    {
        return serde_json::to_value(
            portfolio::native_allocation(*dimension, key.as_deref(), page).await?,
        )
        .map_err(|error| error.to_string());
    }
    if let Query::AssetHistory { period, page, gaps } = request {
        return serde_json::to_value(
            asset_history::native_history(&inputs.scope, *period, page, gaps, cancellation).await?,
        )
        .map_err(|error| error.to_string());
    }
    if let Query::AssetHistoryBreakdown { period, end, page } = request {
        return serde_json::to_value(
            asset_history::native_breakdown(&inputs.scope, *period, end, page, cancellation)
                .await?,
        )
        .map_err(|error| error.to_string());
    }
    cancellation.check()?;
    let result = query(
        request,
        manifest,
        inputs,
        private,
        &[],
        &[],
        QuerySnapshots {
            review: None,
            records: None,
            today: None,
        },
    )
    .await;
    cancellation.check()?;
    result
}

pub(super) enum CommandOutcome {
    Native,
    PrivateChanged,
}

pub(super) fn command(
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
            super::private_data::commit(extension, database, &next)?;
            return Ok(CommandOutcome::PrivateChanged);
        }
        Command::ProposeRecords { records } => propose_records(extension, records),
        Command::RecordAction { record, action } => {
            crate::pages::record_actions::perform(record, *action)
        }
        Command::TodayAction { target } => today_action(*target),
        Command::OpenIntegrationCredentials {} => {
            let owner = super::integrations::owner(extension)?;
            nav::push(Route::IntegrationCredentials(owner));
            Ok(())
        }
        Command::RunIntegration { task, input } => {
            super::integrations::start(extension, task, input.clone())
        }
        Command::StopIntegration {} => super::integrations::stop(extension),
        Command::RecordUtility { target } => {
            match target {
                RecordUtility::NewEntry => nav::push(Route::Assistant),
                RecordUtility::StatementImport => nav::push(Route::StatementImport),
                RecordUtility::AllDays => {
                    nav::truncate(0);
                    nav::select(nav::Tab::Records);
                }
                RecordUtility::ChooseDay { day, filter } => {
                    crate::pages::records_jump::open(extension, scope, day, *filter, active)?;
                }
            }
            Ok(())
        }
        Command::OpenReview { selection, area } => {
            nav::push(Route::ExtensionReview {
                selection: *selection,
                area: *area,
            });
            Ok(())
        }
        Command::OpenReviewCategory {
            selection,
            category,
        } => {
            use navi_finance::account::AccountKind;
            let account = Account::parse(category).map_err(|_| "invalid spending category")?;
            let currency = review_summary::currency(selection.currency);
            if account.kind() != AccountKind::Expenses
                || account.currency() != currency
                || account.as_str() != category
            {
                return Err("invalid spending category".into());
            }
            let days = review_summary::selected_days(*selection);
            let (from, to) = (days[0], days[days.len() - 1]);
            if review::transactions_in(
                &finance::transactions_snapshot(),
                from.0,
                to.0,
                Some(category),
                currency,
            )
            .is_empty()
            {
                return Err(
                    "spending category has no confirmed records in the selected period".into(),
                );
            }
            nav::push(Route::Spending {
                from,
                to,
                category: Some(category.clone()),
                currency,
            });
            Ok(())
        }
        Command::OpenReviewDay { selection, day } => {
            let parsed = day
                .parse::<crate::domain::meal::Day>()
                .map_err(|_| "invalid review day")?;
            if parsed.to_string() != *day
                || !review_summary::selected_days(*selection).contains(&parsed)
                || (crate::data::meals::summary(parsed).meals == 0
                    && crate::data::weights::on(parsed).is_none())
            {
                return Err("no measured records on that day in the selected period".into());
            }
            nav::open_records_day(parsed, nav::RecordsFocus::All);
            Ok(())
        }
        Command::OpenReviewFinance { selection, target } => {
            let owner = super::get(extension).ok_or("review extension no longer available")?;
            review_summary::finance_target(owner.manifest(), *selection, target)?;
            match target {
                ReviewFinanceTarget::Budget => {
                    crate::presentation::present(crate::presentation::Task::Budget)
                }
                ReviewFinanceTarget::Spending => {
                    let days = review_summary::selected_days(*selection);
                    nav::push(Route::Spending {
                        from: days[0],
                        to: days[days.len() - 1],
                        category: None,
                        currency: review_summary::currency(selection.currency),
                    });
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
                    crate::pages::record_actions::perform(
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
            let owner = super::get(extension).ok_or("review extension no longer available")?;
            review_summary::body_target(owner.manifest(), *selection, target)?;
            match target {
                ReviewBodyTarget::CalorieGoal => {
                    crate::presentation::present(crate::presentation::Task::Goal)
                }
                ReviewBodyTarget::BodyProfile => nav::push(Route::BodyProfile),
                ReviewBodyTarget::WeightDay { day } => {
                    crate::pages::record_actions::perform(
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
            if crate::pages::record_actions::overlay_open() {
                return Err("another record workflow is open".into());
            }
            let owner = super::get(extension).ok_or("review extension no longer available")?;
            let record =
                review_summary::event_target(owner.manifest(), *selection, event, id, day)?;
            crate::ui::extension_surfaces::event_detail(record);
            Ok(())
        }
        Command::OpenReviewNote { selection, day } => {
            let owner = super::get(extension).ok_or("review extension no longer available")?;
            let spec = owner
                .manifest()
                .inputs
                .review
                .as_ref()
                .ok_or("review notes are not declared")?;
            spec.check_selection(selection)?;
            spec.check_area(navi_extensions::ReviewArea::Notes)?;
            let parsed = day
                .parse::<crate::domain::meal::Day>()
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
            let owner = super::get(extension).ok_or("review extension no longer available")?;
            review_summary::reading_target(owner.manifest(), *selection, target, active)
        }
        Command::OpenPage { route, params } => nav::open_extension_page(extension, route, params),
        Command::AccountAction { id, target } => account_detail::action(id, target),
        Command::HoldingAction { id, target } => holding_detail::action(id, target),
        Command::ValuationAction { target } => valuation::action(scope, target),
        Command::AssetHistoryAction { target } => asset_history::action(scope, target),
        Command::OpenAccount { id } => {
            let account = Account::parse(id).map_err(|_| "invalid account identity")?;
            let archived = super::get(extension).is_some_and(|ext| {
                super::providers::granted_scope(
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
                    crate::pages::assets::ask_to_add();
                    return Ok(CommandOutcome::Native);
                }
                AssetTool::CreateAccount => {
                    crate::pages::assets::open_create_account();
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
            crate::data::market::retry_quotes();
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
            let closed = super::get(extension).is_some_and(|ext| {
                super::providers::granted_scope(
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
                })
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
