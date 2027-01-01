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

fn contributions(
    a: navi_finance::attribution::Attribution,
) -> navi_extensions::ReviewContributions {
    navi_extensions::ReviewContributions {
        income_minor: a.income.to_string(),
        spending_minor: a.spending.to_string(),
        investment_minor: a.investment.to_string(),
        openings_minor: a.openings.to_string(),
        adjustments_minor: a.adjustments.to_string(),
        exchange_minor: a.exchange.to_string(),
    }
}

fn wire(value: impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|error| error.to_string())
}

async fn project(
    cancellation: Cancellation,
    compute: impl FnOnce() -> Result<Value, String> + Send + 'static,
) -> Result<Value, String> {
    nsh_core::prelude::blocking(move || {
        cancellation.check()?;
        let value = compute()?;
        cancellation.check()?;
        Ok(value)
    })
    .await
    .map_err(|error| error.to_string())?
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
    wire(SpendingResult {
        currency: "CNY".into(),
        from: from.into(),
        to: to.into(),
        total_minor: summary.total.to_string(),
        category_count,
        categories,
    })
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
    wire(HealthResult {
        from: from.into(),
        to: to.into(),
        series,
    })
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
            wire(database.query(table, index.as_deref(), equals, page, *descending)?)
        }
        Query::ValuationRates {
            currency,
            period,
            rates,
            affected,
        } => wire(valuation::rates(currency, *period, rates, affected)?),
        Query::ValuationSeries {
            security,
            period,
            cursor,
            mode,
        } => wire(prices::series(security, *period, cursor.as_deref(), *mode).await?),
        Query::ValuationCloseVersions {
            security,
            group,
            page,
        } => wire(valuation::versions(security, group, page)?),
        Query::ValuationChanges { security, page } => {
            wire(valuation::changes(security.as_deref(), page)?)
        }
        Query::HistoricalRates { page } => wire(valuation::historical(&inputs.scope, page)?),
        Query::CashRisk { days } => wire(cash_flow::risk(*days).await?),
        Query::CashFlow {
            id,
            days,
            event_day,
            accounts,
            events,
            unassigned,
        } => wire(
            cash_flow::query(
                id,
                *days,
                event_day.as_deref(),
                accounts,
                events,
                unassigned,
            )
            .await?,
        ),
        Query::AssetDirectory {
            currency,
            filter,
            page,
        } => wire(portfolio::directory(review_summary::currency(*currency), filter, page).await?),
        Query::AssetArchive { kind, page } => wire(asset_archive::query(*kind, page)?),
        Query::IntegrationStatus {} => wire(
            crate::extension_host::capabilities::integrations::status(&manifest.id),
        ),
        Query::Spending { from, to } => {
            let entries = finance::transactions_snapshot();
            let lang = crate::i18n::s().lang;
            let (from, to) = (from.clone(), to.clone());
            project(cancellation, move || {
                spending_in(&entries, &from, &to, lang)
            })
            .await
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
            project(cancellation, move || {
                project_health(&from, &to, &spec, &projection)
            })
            .await
        }
        Query::TodaySummary {} => {
            let mut snapshot = today::TodaySnapshot::current();
            snapshot.prepare_native().await?;
            cancellation.check()?;
            project(cancellation, move || wire(snapshot.project())).await
        }
        Query::SnapshotDiff {
            before,
            after,
            page,
        } => wire(snapshots::diff(before, after, *page).await?),
        Query::SnapshotHistory {
            period,
            page,
            gaps,
            range,
        } => wire(snapshots::native_history(*period, *page, *gaps, range.clone()).await?),
        Query::SnapshotDetail {
            id,
            balances,
            holdings,
        } => wire(snapshots::native_detail(id.clone(), *balances, *holdings).await?),
        Query::AccountDetail {
            id,
            period,
            transactions,
            checks,
        } => wire(account_detail::native_query(id, *period, transactions, checks).await?),
        Query::HoldingDetail {
            currency,
            id,
            period,
            trades,
            prices,
        } => wire(
            holding_detail::native_query(
                id,
                *period,
                trades,
                prices,
                review_summary::currency(*currency),
            )
            .await?,
        ),
        Query::PortfolioHistory { currency, from, to } => wire(
            portfolio::native_history(from, to, review_summary::currency(*currency), cancellation)
                .await?,
        ),
        Query::Portfolio {
            currency,
            order,
            accounts,
            holdings,
            debts,
        } => wire(
            portfolio::native_current(
                accounts,
                holdings,
                debts,
                *order,
                review_summary::currency(*currency),
            )
            .await?,
        ),
        Query::ReviewSummary { .. }
        | Query::ReviewFinanceDetail { .. }
        | Query::ReviewBodyDetail { .. }
        | Query::ReviewEventDetail { .. }
        | Query::ReviewReading { .. } => {
            let snapshot = review_summary::snapshot_for(manifest, request).await?;
            let request = request.clone();
            project(cancellation, move || match request {
                Query::ReviewSummary { selection } => wire(snapshot.summary(selection)),
                Query::ReviewFinanceDetail {
                    selection,
                    kind,
                    category,
                    page,
                } => wire(snapshot.finance_detail(selection, kind, category.as_deref(), &page)?),
                Query::ReviewBodyDetail { selection, days } => {
                    wire(snapshot.body_detail(selection, days)?)
                }
                Query::ReviewEventDetail { selection, detail } => {
                    wire(snapshot.event_detail(selection, &detail)?)
                }
                Query::ReviewReading { selection, page } => {
                    wire(snapshot.reading_detail(selection, &page)?)
                }
                _ => unreachable!("guarded review query"),
            })
            .await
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
        } => wire(
            asset_history::native_history(
                &inputs.scope,
                asset_history::Selection::new(*currency, *period, range.as_ref()),
                page,
                gaps,
                cancellation,
            )
            .await?,
        ),
        Query::AssetHistoryBreakdown {
            range,
            source,
            period,
            end,
            page,
            currency,
        } => wire(
            asset_history::native_breakdown(
                &inputs.scope,
                asset_history::Selection::new(*currency, *period, range.as_ref()),
                end,
                *source,
                page,
                cancellation,
            )
            .await?,
        ),
    }
}
