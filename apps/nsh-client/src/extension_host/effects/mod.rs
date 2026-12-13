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
    AssetTool, Command, Inputs, Manifest, PrivateDatabase, Query, RecordAction, RecordRef,
    RecordType, RecordUtility, ReviewBodyTarget, ReviewFinanceTarget, ReviewSelection, Scope,
    ServiceCall, TodayAction, TodaySummary,
};
use navi_finance::{account::Account, journal::Transaction, review};
use navi_health::{meal::Day, recognition::Lang};
use serde_json::{Value, json};

mod account_detail;
mod asset_archive;
mod asset_history;
mod holding_detail;
mod portfolio;
mod prices;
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
                crate::features::records::record_labels::category_label_for(&account, lang)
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
    let projection = crate::extension_host::inputs::HealthProjection::capture(
        spec,
        crate::features::health::wearable::integration_source(manifest),
    );
    project_health(from, to, spec, &projection)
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
        .filter(spec, Some((first, last)))
        .ok_or("health series not available")?;
    Ok(json!({"from":from,"to":to,"series":series}))
}

mod commands;
pub(super) use commands::{CommandOutcome, command};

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
    providers: &[crate::extension_host::capabilities::services::ProviderSnapshot],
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
            crate::extension_host::capabilities::services::run(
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
        Query::ValuationSecurities { page } => {
            serde_json::to_value(prices::securities(*page).await?).map_err(|e| e.to_string())
        }
        Query::ValuationSeries {
            security,
            period,
            cursor,
            span,
            candles,
            mode,
        } => serde_json::to_value(
            prices::series(security, *period, cursor.as_deref(), *span, *candles, *mode).await?,
        )
        .map_err(|e| e.to_string()),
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
        Query::IntegrationStatus {} => serde_json::to_value(
            crate::extension_host::capabilities::integrations::status(&manifest.id),
        )
        .map_err(|e| e.to_string()),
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
            category,
            page,
        } => serde_json::to_value(
            review_data
                .ok_or("review snapshot not available")?
                .finance_detail(*selection, *kind, category.as_deref(), page)?,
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
        let projection = crate::extension_host::inputs::HealthProjection::capture(
            &spec,
            crate::features::health::wearable::integration_source(manifest),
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
