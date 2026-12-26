//! Typed native effects for the extension kernel. Only the owning domain
//! calculates financial figures; scripted business actions prepare review cards.
use crate::{
    extension_host::queries::query_runtime::Cancellation,
    features::{
        assistant, extensions::extension_proposal::ExtensionReceipt, finance::ledger as finance,
    },
    infrastructure::clock,
    shell::{nav, nav::Route},
};
use jiff::civil::Date;
use navi_extensions::{
    AssetTool, Command, HealthResult, Inputs, PrivateDatabase, Query, RecordAction, RecordRef,
    RecordType, RecordUtility, ReviewBodyTarget, ReviewFinanceTarget, ReviewSelection, Scope,
    ServiceCall, SpendingCategory, SpendingResult, TodayAction,
};
use navi_finance::{account::Account, journal::Transaction, review};
use navi_health::{meal::Day, recognition::Lang};
use serde_json::Value;

mod account_detail;
pub(crate) mod cash_flow;
pub(crate) use account_detail::action as account_action;
pub(crate) use holding_detail::action as holding_action;
mod asset_archive;
mod asset_history;
mod holding_detail;
mod portfolio;
mod prices;
mod valuation;
pub(super) use portfolio::quote_refresh as portfolio_quote_refresh;
mod records;
pub(crate) use records::{calendar_marks, record_photos};
mod review_summary;
mod snapshots;
mod today;

pub(crate) fn selected_review_scope(selection: ReviewSelection) -> Scope {
    let days = review_summary::selected_days(selection);
    Scope::Review {
        from: days[0].to_string(),
        to: days[days.len() - 1].to_string(),
    }
}

fn spending_in(entries: &[Transaction], from: &str, to: &str, lang: Lang) -> Result<Value, String> {
    let first = from.parse::<Date>().map_err(|_| "invalid spending start")?;
    let last = to.parse::<Date>().map_err(|_| "invalid spending end")?;
    let rows = &entries[finance::transaction_range(entries, first, last)];
    let summary = review::spending(rows, first, last);
    let category_count = summary.categories.len();
    let categories = summary
        .categories
        .into_iter()
        .take(64)
        .map(|(name, minor)| {
            let label = Account::parse(&name).ok().map_or(name.clone(), |account| {
                crate::features::records::record_labels::category_label_for(&account, lang)
            });
            SpendingCategory {
                name: label,
                minor: minor.to_string(),
            }
        })
        .collect::<Vec<_>>();
    serde_json::to_value(SpendingResult {
        currency: "CNY".into(),
        from: from.into(),
        to: to.into(),
        total_minor: summary.total.to_string(),
        category_count,
        categories,
    })
    .map_err(|error| error.to_string())
}

fn project_health(
    from: &str,
    to: &str,
    spec: &navi_extensions::HealthSpec,
    projection: &crate::extension_host::inputs::HealthProjection,
) -> Result<Value, String> {
    let first = from.parse::<Date>().map_err(|_| "invalid health start")?;
    let last = to.parse::<Date>().map_err(|_| "invalid health end")?;
    let series = projection
        .series(spec, Some((Day(first), Day(last))))
        .ok_or("health series not available")?;
    serde_json::to_value(HealthResult {
        from: from.into(),
        to: to.into(),
        series,
    })
    .map_err(|error| error.to_string())
}

mod commands;
pub(super) use commands::{CommandOutcome, command};

#[cfg(test)]
pub(super) use portfolio::{current as test_portfolio, history as test_history};

/// Direct native UI requests have no scripted continuation. Construct the
/// relevant snapshot at most once, only for the requested domain projection.
pub(super) async fn query(
    request: &Query,
    extension: &super::Extension,
    inputs: &Inputs,
    private: Option<&PrivateDatabase>,
    cancellation: Cancellation,
) -> Result<Value, String> {
    cancellation.check()?;
    let manifest = extension.manifest();
    match request {
        Query::ServiceCall {
            provider,
            service,
            version,
            input,
        } => {
            if crate::extension_host::get(&manifest.id).as_ref() != Some(extension) {
                return Err("extension changed while the query was queued".into());
            }
            let providers = crate::extension_host::capabilities::services::snapshot(manifest)?;
            let granted = crate::extension_host::registry::pairs::decisions(manifest)
                .into_iter()
                .filter_map(|(dep, allowed)| allowed.then_some(dep.provider))
                .collect::<Vec<_>>();
            crate::extension_host::capabilities::services::run(
                ServiceCall {
                    provider: provider.clone(),
                    service: service.clone(),
                    version: version.clone(),
                    input: input.clone(),
                },
                manifest,
                &inputs.scope,
                &providers,
                &granted,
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
        Query::ValuationRates {
            currency,
            period,
            rates,
            affected,
        } => serde_json::to_value(valuation::rates(currency, *period, rates, affected)?)
            .map_err(|error| error.to_string()),
        Query::ValuationSeries {
            security,
            period,
            cursor,
            mode,
        } => {
            serde_json::to_value(prices::series(security, *period, cursor.as_deref(), *mode).await?)
                .map_err(|e| e.to_string())
        }
        Query::ValuationCloseVersions {
            security,
            group,
            page,
        } => serde_json::to_value(valuation::versions(security, group, page)?)
            .map_err(|error| error.to_string()),
        Query::ValuationChanges { security, page } => {
            serde_json::to_value(valuation::changes(security.as_deref(), page)?)
                .map_err(|error| error.to_string())
        }
        Query::HistoricalRates { page } => {
            serde_json::to_value(valuation::historical(&inputs.scope, page)?)
                .map_err(|error| error.to_string())
        }
        Query::CashRisk { days } => {
            serde_json::to_value(cash_flow::risk(*days).await?).map_err(|e| e.to_string())
        }
        Query::CashFlow {
            id,
            days,
            event_day,
            accounts,
            events,
            unassigned,
        } => serde_json::to_value(
            cash_flow::query(
                id,
                *days,
                event_day.as_deref(),
                accounts,
                events,
                unassigned,
            )
            .await?,
        )
        .map_err(|e| e.to_string()),
        Query::AssetDirectory {
            currency,
            filter,
            page,
        } => serde_json::to_value(
            portfolio::directory(review_summary::currency(*currency), filter, page).await?,
        )
        .map_err(|error| error.to_string()),
        Query::AssetArchive { kind, page } => {
            serde_json::to_value(asset_archive::query(*kind, page)?)
                .map_err(|error| error.to_string())
        }
        Query::IntegrationStatus {} => serde_json::to_value(
            crate::extension_host::capabilities::integrations::status(&manifest.id),
        )
        .map_err(|e| e.to_string()),
        Query::Spending { from, to } => {
            let entries = finance::transactions_snapshot();
            let lang = crate::i18n::s().lang;
            let (from, to) = (from.clone(), to.clone());
            nsh_core::prelude::blocking(move || {
                cancellation.check()?;
                let value = spending_in(&entries, &from, &to, lang)?;
                cancellation.check()?;
                Ok(value)
            })
            .await
            .map_err(|error| error.to_string())?
        }
        Query::Health { from, to } => {
            let spec = manifest
                .inputs
                .health
                .clone()
                .ok_or("health series not declared")?;
            let projection = crate::extension_host::inputs::HealthProjection::capture(
                &spec,
                crate::features::health::wearable::integration_source(manifest),
            );
            let (from, to) = (from.clone(), to.clone());
            nsh_core::prelude::blocking(move || {
                cancellation.check()?;
                let value = project_health(&from, &to, &spec, &projection)?;
                cancellation.check()?;
                Ok(value)
            })
            .await
            .map_err(|error| error.to_string())?
        }
        Query::TodaySummary {} => {
            let mut snapshot = today::TodaySnapshot::current();
            snapshot.prepare_native().await?;
            cancellation.check()?;
            nsh_core::prelude::blocking(move || {
                cancellation.check()?;
                let value =
                    serde_json::to_value(snapshot.project()).map_err(|error| error.to_string())?;
                cancellation.check()?;
                Ok(value)
            })
            .await
            .map_err(|error| error.to_string())?
        }
        Query::SnapshotDiff {
            before,
            after,
            page,
        } => serde_json::to_value(snapshots::diff(before, after, *page).await?)
            .map_err(|e| e.to_string()),
        Query::SnapshotHistory {
            period,
            page,
            gaps,
            range,
        } => serde_json::to_value(
            snapshots::native_history(*period, *page, *gaps, range.clone()).await?,
        )
        .map_err(|error| error.to_string()),
        Query::SnapshotDetail {
            id,
            balances,
            holdings,
        } => {
            serde_json::to_value(snapshots::native_detail(id.clone(), *balances, *holdings).await?)
                .map_err(|error| error.to_string())
        }
        Query::AccountDetail {
            id,
            period,
            transactions,
            checks,
        } => serde_json::to_value(
            account_detail::native_query(id, *period, transactions, checks).await?,
        )
        .map_err(|error| error.to_string()),
        Query::HoldingDetail {
            currency,
            id,
            period,
            trades,
            prices,
        } => serde_json::to_value(
            holding_detail::native_query(
                id,
                *period,
                trades,
                prices,
                review_summary::currency(*currency),
            )
            .await?,
        )
        .map_err(|error| error.to_string()),
        Query::PortfolioHistory { currency, from, to } => serde_json::to_value(
            portfolio::native_history(from, to, review_summary::currency(*currency), cancellation)
                .await?,
        )
        .map_err(|error| error.to_string()),
        Query::Portfolio {
            currency,
            order,
            accounts,
            holdings,
            debts,
        } => serde_json::to_value(
            portfolio::native_current(
                accounts,
                holdings,
                debts,
                *order,
                review_summary::currency(*currency),
            )
            .await?,
        )
        .map_err(|error| error.to_string()),
        Query::ReviewSummary { .. }
        | Query::ReviewFinanceDetail { .. }
        | Query::ReviewBodyDetail { .. }
        | Query::ReviewEventDetail { .. }
        | Query::ReviewReading { .. } => {
            let snapshot = review_summary::snapshot_for(manifest, request).await?;
            let request = request.clone();
            nsh_core::prelude::blocking(move || {
                cancellation.check()?;
                let result = match request {
                    Query::ReviewSummary { selection } => {
                        serde_json::to_value(snapshot.summary(selection))
                    }
                    Query::ReviewFinanceDetail {
                        selection,
                        kind,
                        category,
                        page,
                    } => serde_json::to_value(snapshot.finance_detail(
                        selection,
                        kind,
                        category.as_deref(),
                        &page,
                    )?),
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
            .map_err(|error| error.to_string())?
        }
        Query::Records { .. }
        | Query::Record { .. }
        | Query::RecordChoices { .. }
        | Query::RecordDays { .. }
        | Query::PendingDrafts { .. } => {
            let snapshot = records::snapshot_for(manifest, &inputs.scope, request)
                .ok_or("record snapshot not available")?;
            records::native_query(snapshot, request.clone(), cancellation).await
        }
        Query::AssetHistory {
            range,
            period,
            page,
            gaps,
            currency,
        } => serde_json::to_value(
            asset_history::native_history(
                &inputs.scope,
                asset_history::Selection::new(*currency, *period, range.as_ref()),
                page,
                gaps,
                cancellation,
            )
            .await?,
        )
        .map_err(|error| error.to_string()),
        Query::AssetHistoryBreakdown {
            range,
            source,
            period,
            end,
            page,
            currency,
        } => serde_json::to_value(
            asset_history::native_breakdown(
                &inputs.scope,
                asset_history::Selection::new(*currency, *period, range.as_ref()),
                end,
                *source,
                page,
                cancellation,
            )
            .await?,
        )
        .map_err(|error| error.to_string()),
    }
}
