use super::*;
impl Query {
    pub const fn kind(&self) -> QueryKind {
        match self {
            Self::TodaySummary {} => QueryKind::TodaySummary,
            Self::SnapshotHistory { .. } => QueryKind::SnapshotHistory,
            Self::SnapshotDiff { .. } => QueryKind::SnapshotDiff,
            Self::SnapshotDetail { .. } => QueryKind::SnapshotDetail,
            Self::ValuationRates { .. } => QueryKind::ValuationRates,
            Self::HistoricalRates { .. } => QueryKind::HistoricalRates,
            Self::ValuationSeries { .. } => QueryKind::ValuationSeries,
            Self::ValuationCloseVersions { .. } => QueryKind::ValuationCloseVersions,
            Self::ValuationChanges { .. } => QueryKind::ValuationChanges,
            Self::AccountDetail { .. } => QueryKind::AccountDetail,
            Self::HoldingDetail { .. } => QueryKind::HoldingDetail,
            Self::Spending { .. } => QueryKind::Spending,
            Self::ReviewSummary { .. } => QueryKind::ReviewSummary,
            Self::ReviewFinanceDetail { .. } => QueryKind::ReviewFinanceDetail,
            Self::ReviewBodyDetail { .. } => QueryKind::ReviewBodyDetail,
            Self::ReviewEventDetail { .. } => QueryKind::ReviewEventDetail,
            Self::ReviewReading { .. } => QueryKind::ReviewReading,
            Self::Portfolio { .. } => QueryKind::Portfolio,
            Self::PortfolioHistory { .. } => QueryKind::PortfolioHistory,
            Self::AssetHistory { .. } => QueryKind::AssetHistory,
            Self::AssetHistoryBreakdown { .. } => QueryKind::AssetHistoryBreakdown,
            Self::CashRisk { .. } => QueryKind::CashRisk,
            Self::CashFlow { .. } => QueryKind::CashFlow,
            Self::AssetDirectory { .. } => QueryKind::AssetDirectory,
            Self::AssetArchive { .. } => QueryKind::AssetArchive,
            Self::Health { .. } => QueryKind::Health,
            Self::IntegrationStatus {} => QueryKind::IntegrationStatus,
            Self::Records { .. } => QueryKind::Records,
            Self::RecordChoices { .. } => QueryKind::RecordChoices,
            Self::RecordDays { .. } => QueryKind::RecordDays,
            Self::PendingDrafts { .. } => QueryKind::PendingDrafts,
            Self::Record { .. } => QueryKind::Record,
            Self::PrivateRows { .. } => QueryKind::PrivateRows,
            Self::ServiceCall { .. } => QueryKind::ServiceCall,
        }
    }

    pub(super) fn service_call(&self) -> Option<ServiceCall> {
        match self {
            Self::ServiceCall {
                provider,
                service,
                version,
                input,
            } => Some(ServiceCall {
                provider: provider.clone(),
                service: service.clone(),
                version: version.clone(),
                input: input.clone(),
            }),
            _ => None,
        }
    }

    pub(super) fn check_shape(&self, manifest: &Manifest) -> Result<(), String> {
        match self {
            Self::AssetHistory { page, gaps, .. } => {
                page.check()?;
                gaps.check()?;
            }
            Self::AssetHistoryBreakdown { end, page, .. } => {
                civil(end).ok_or("invalid history breakdown day")?;
                page.check()?;
            }
            Self::CashRisk { days } => {
                if !matches!(days, 7 | 30 | 90) {
                    return Err("invalid forecast period".into());
                }
            }
            Self::CashFlow {
                id,
                days,
                event_day,
                accounts,
                events,
                unassigned,
            } => {
                if !matches!(days, 7 | 30 | 90)
                    || event_day.as_ref().is_some_and(|day| civil(day).is_none())
                    || (!id.is_empty() && !crate::account_detail::valid_account_detail_id(id))
                {
                    return Err("invalid cash flow selection".into());
                }
                accounts.check()?;
                events.check()?;
                unassigned.check()?;
            }
            Self::AssetDirectory { filter, page, .. } => {
                filter.check()?;
                page.check()?;
            }
            Self::AssetArchive { page, .. } => page.check()?,
            Self::SnapshotDiff {
                before,
                after,
                page,
            } => {
                check_snapshot_id(before)?;
                check_snapshot_id(after)?;
                if before == after {
                    return Err("Choose two different snapshots".into());
                }
                page.check()?;
            }
            Self::SnapshotHistory { page, gaps, .. } => {
                page.check()?;
                gaps.check()?;
            }
            Self::SnapshotDetail {
                id,
                balances,
                holdings,
            } => {
                check_snapshot_id(id)?;
                balances.check()?;
                holdings.check()?;
            }
            Self::ValuationRates {
                currency,
                rates,
                affected,
                ..
            } => {
                if !valid_rate_currency(currency) {
                    return Err("invalid selected foreign currency".into());
                }
                rates.check()?;
                affected.check()?;
            }
            Self::HistoricalRates { page } => page.check()?,
            Self::ValuationSeries {
                security, cursor, ..
            } => {
                check_security(Some(security))?;
                if cursor.as_ref().is_some_and(|day| civil(day).is_none()) {
                    return Err("invalid price window".into());
                }
            }
            Self::ValuationChanges { security, page } => {
                check_security(security.as_deref())?;
                page.check()?;
            }
            Self::ValuationCloseVersions {
                security,
                group,
                page,
            } => {
                check_security(Some(security))?;
                group.check()?;
                page.check()?;
            }
            Self::HoldingDetail {
                id, trades, prices, ..
            } => {
                if !crate::holding_detail::valid_holding_detail_id(id) {
                    return Err("invalid native holding detail identity".into());
                }
                trades.check()?;
                prices.check()?;
            }
            Self::AccountDetail {
                id,
                transactions,
                checks,
                ..
            } => {
                if !crate::account_detail::valid_account_detail_id(id) {
                    return Err("invalid native account detail identity".into());
                }
                transactions.check()?;
                checks.check()?;
            }
            Self::ReviewReading { selection, page } => {
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("Review reading needs declared sections")?;
                spec.check_reading_details()?;
                spec.check_selection(selection)?;
                page.check()?;
            }
            Self::ReviewEventDetail { selection, detail } => {
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("Review event detail needs declared sections")?;
                spec.check_selection(selection)?;
                detail.check(spec)?;
            }
            Self::ReviewBodyDetail { selection, days } => {
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("review body detail needs declared sections")?;
                spec.check_health_details()?;
                spec.check_selection(selection)?;
                crate::review::check_body_days(*days)?;
            }
            Self::ReviewFinanceDetail {
                selection,
                kind,
                category,
                page,
            } => {
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("review detail needs declared sections")?;
                spec.check_finance_details()?;
                spec.check_selection(selection)?;
                kind.check_category(category.as_deref())?;
                page.check()?;
            }
            Self::ReviewSummary { selection } => {
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("review summary needs declared sections")?
                    .check_selection(selection)?;
            }
            Self::Portfolio {
                order: _,
                currency: _,
                accounts,
                holdings,
                debts,
            } => {
                accounts.check()?;
                holdings.check()?;
                debts.check()?;
            }
            Self::Records {
                from,
                to,
                kinds,
                search,
                weights_only,
                money,
                page,
            } => {
                page.check()?;
                if let Some(filter) = money {
                    filter.check(kinds)?;
                }
                check_record_filter(manifest, kinds, search.as_deref(), *weights_only)?;
                checked_interval(from, to).ok_or("invalid record query interval")?;
            }
            Self::RecordChoices {
                from,
                to,
                search,
                page,
                ..
            } => {
                page.check()?;
                check_record_filter(
                    manifest,
                    &[RecordType::Transaction],
                    search.as_deref(),
                    false,
                )?;
                checked_interval(from, to).ok_or("invalid record choice interval")?;
            }
            Self::RecordDays {
                from,
                to,
                kinds,
                search,
                weights_only,
                money,
            } => {
                manifest
                    .inputs
                    .records
                    .as_ref()
                    .ok_or("missing record read spec")?
                    .check_day_index()?;
                if let Some(filter) = money {
                    filter.check(kinds)?;
                }
                check_record_filter(manifest, kinds, search.as_deref(), *weights_only)?;
                if kinds.contains(&RecordType::Draft) {
                    return Err("record calendar only exposes confirmed kinds".into());
                }
                checked_day_interval(from, to, crate::MAX_CALENDAR_DAYS)
                    .ok_or("record calendar requires at most 366 inclusive days")?;
            }
            Self::PendingDrafts { page } => page.check()?,
            Self::Record { record } => {
                record.check()?;
                if !declared_record_kinds(manifest, &[record.kind]) {
                    return Err("record kind was not declared by this extension".into());
                }
            }
            Self::PrivateRows {
                table,
                index,
                equals,
                page,
                ..
            } => {
                manifest
                    .private_data
                    .as_ref()
                    .ok_or("private data not declared")?
                    .check_query(table, index.as_deref(), equals, page)?;
            }
            Self::ServiceCall { .. } => {
                self.service_call()
                    .expect("service variant")
                    .check_contract(manifest)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Validate a typed request against the declared native data contract.
    pub fn check_context(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
    ) -> Result<(), String> {
        self.kind().check_scope(manifest, granted, inputs)?;
        self.check_shape(manifest)?;
        match self {
            Self::SnapshotHistory {
                range: Some(range),
                period,
                ..
            } => {
                if *period != HoldingPeriod::All {
                    return Err("An exact snapshot interval cannot change a preset".into());
                }
                range.dates(civil(&inputs.today).ok_or("invalid snapshot day")?)?;
            }
            Self::SnapshotDetail { id, .. }
                if snapshot_detail_id(manifest, &inputs.scope)
                    .is_some_and(|target| target != id) =>
            {
                return Err("snapshot differs from selected identity".into());
            }
            Self::AssetHistory { range: Some(_), .. }
            | Self::AssetHistoryBreakdown { range: Some(_), .. }
                if !matches!(inputs.scope, Scope::Feature { .. }) =>
            {
                return Err("custom ranges require analysis".into());
            }
            Self::AssetHistoryBreakdown {
                source: Some(_), ..
            } if !matches!(inputs.scope, Scope::Feature { .. }) => {
                return Err("itemized contributions require the selected analysis".into());
            }
            // A cursor may shorten a preset on Assets; generic pages only read today.
            Self::AssetHistoryBreakdown { period, end, .. }
                if matches!(
                    inputs.scope,
                    Scope::Page
                        | Scope::Tab {
                            tab: crate::PageTab::Assets
                        }
                ) =>
            {
                let today = civil(&inputs.today).ok_or("invalid host day")?;
                if matches!(inputs.scope, Scope::Page)
                    && (*period != AssetHistoryPeriod::Day || end != &inputs.today)
                    || *period == AssetHistoryPeriod::Day && end != &inputs.today
                {
                    return Err("day change requires today's close".into());
                }
                period.check_day(today, None, civil(end).ok_or("invalid breakdown day")?)?;
            }
            // The overview's own chart reads windows of a year or less through
            // portfolio history; only the complete range needs this query.
            Self::AssetHistory { period, .. }
                if matches!(
                    inputs.scope,
                    Scope::Tab {
                        tab: crate::PageTab::Assets
                    }
                ) =>
            {
                if *period != AssetHistoryPeriod::All {
                    return Err("the overview reads only its complete history".into());
                }
            }
            Self::AssetHistory { period, range, .. }
            | Self::AssetHistoryBreakdown { period, range, .. } => {
                let today = civil(&inputs.today).ok_or("invalid history day")?;
                let comparison = asset_history_scope(manifest, &inputs.scope, today)
                    .ok_or("asset history needs exact feature scope")?;
                let comparison = if let Some(range) = range {
                    if *period != AssetHistoryPeriod::Comparison {
                        return Err("custom range cannot modify a preset".into());
                    }
                    Some(range.dates(today)?)
                } else {
                    comparison
                };
                if period.bounds(today, None, comparison).is_none() {
                    return Err("comparison requires exact history span".into());
                }
                if let Self::AssetHistoryBreakdown { end, .. } = self {
                    period.check_day(
                        today,
                        comparison,
                        civil(end).ok_or("invalid breakdown day")?,
                    )?;
                }
            }
            Self::ValuationSeries { security, .. }
            | Self::ValuationCloseVersions { security, .. } => {
                check_price_scope(manifest, inputs, Some(security))?
            }
            Self::ValuationRates { .. } => check_price_scope(manifest, inputs, None)?,
            Self::ValuationChanges { security, .. } => {
                check_price_scope(manifest, inputs, security.as_deref())?
            }
            _ => {}
        }
        if let Self::HoldingDetail { id, .. } = self
            && !crate::holding_detail::holding_read_scope(manifest, &inputs.scope, id)
        {
            return Err("holding detail query outside exact selected holding".into());
        }
        if let Self::AccountDetail { id, .. } = self
            && !crate::account_detail::account_read_scope(manifest, &inputs.scope, id)
        {
            return Err("account detail query is outside the exact selected account".into());
        }
        if let Self::ReviewEventDetail {
            selection,
            detail: ReviewEventQuery::Records { day: Some(day), .. },
        } = self
        {
            crate::review::check_review_day(*selection, day, &inputs.today)?;
        }
        if let Self::Spending { from, to } = self {
            let (first, last) = spending_range(manifest, inputs)?;
            let from = civil(from).ok_or("invalid spending query start")?;
            let to = civil(to).ok_or("invalid spending query end")?;
            if from < first || to > last || from > to {
                return Err("spending query exceeds granted date or Review scope".into());
            }
        }
        if let Self::Health { from, to } = self {
            check_health_interval(manifest, inputs, from, to)?;
        }
        if let Self::PortfolioHistory { from, to, .. } = self {
            let (first, last) = portfolio_history_range(manifest, inputs)?;
            let from = civil(from).ok_or("invalid portfolio history start")?;
            let to = civil(to).ok_or("invalid portfolio history end")?;
            if from < first
                || to > last
                || from > to
                || from
                    .checked_add(Span::new().days(365))
                    .is_ok_and(|cap| to > cap)
            {
                return Err(
                    "portfolio history exceeds authorized dates or 366 inclusive days".into(),
                );
            }
        }
        if let Self::Records { from, to, .. }
        | Self::RecordDays { from, to, .. }
        | Self::RecordChoices { from, to, .. } = self
        {
            let (first, last) = record_range(manifest, inputs)?;
            let (from, to) = checked_interval(from, to).ok_or("invalid record query interval")?;
            if from < first || to > last {
                return Err("record query exceeds authorized dates or Review scope".into());
            }
        }
        if let Self::Record { record } = self {
            check_record_ref(manifest, inputs, record)?;
        }
        if let Some(call) = self.service_call() {
            call.check(manifest, &inputs.scope)?;
        }
        Ok(())
    }
}

impl QueryKind {
    pub(crate) fn check_permission(
        self,
        manifest: &Manifest,
        granted: &[Permission],
    ) -> Result<(), String> {
        match self {
            Self::AssetHistory | Self::AssetHistoryBreakdown
                if has(manifest, granted, Permission::ReadAssetHistory) =>
            {
                Ok(())
            }
            Self::AssetHistory | Self::AssetHistoryBreakdown => {
                Err("asset history requires read-asset-history".into())
            }
            Self::CashRisk | Self::CashFlow
                if has(manifest, granted, Permission::ReadPortfolio)
                    && has(manifest, granted, Permission::ReadCashFlow) =>
            {
                Ok(())
            }
            Self::CashRisk | Self::CashFlow => {
                Err("cash flow requires both asset and forecast access".into())
            }
            Self::AssetDirectory | Self::AssetArchive
                if has(manifest, granted, Permission::ReadPortfolio) =>
            {
                Ok(())
            }
            Self::AssetDirectory | Self::AssetArchive => {
                Err("asset lists require read-portfolio".into())
            }
            Self::SnapshotDiff | Self::SnapshotHistory | Self::SnapshotDetail
                if has(manifest, granted, Permission::ReadValuationSnapshots) =>
            {
                Ok(())
            }
            Self::SnapshotDiff | Self::SnapshotHistory | Self::SnapshotDetail => {
                Err("recorded net-worth history requires read-valuation-snapshots".into())
            }
            Self::ValuationRates | Self::HistoricalRates
                if has(manifest, granted, Permission::ReadValuationRecords) =>
            {
                Ok(())
            }
            Self::ValuationRates | Self::HistoricalRates => {
                Err("exchange rates require read-valuation-records".into())
            }
            Self::ValuationSeries | Self::ValuationCloseVersions => {
                Self::HoldingDetail.check_permission(manifest, granted)
            }
            // The scope decides which of the two grants covers these changes.
            Self::ValuationChanges
                if has(manifest, granted, Permission::ReadValuationRecords)
                    || Self::HoldingDetail
                        .check_permission(manifest, granted)
                        .is_ok() =>
            {
                Ok(())
            }
            Self::ValuationChanges => {
                Err("price changes require read-valuation-records or holding details".into())
            }
            Self::HoldingDetail
                if has(manifest, granted, Permission::ReadPortfolio)
                    && has(manifest, granted, Permission::ReadHoldingDetails) =>
            {
                Ok(())
            }
            Self::HoldingDetail => {
                Err("holding detail requires read-portfolio and read-holding-details".into())
            }
            Self::AccountDetail
                if has(manifest, granted, Permission::ReadPortfolio)
                    && has(manifest, granted, Permission::ReadAccountDetails) =>
            {
                Ok(())
            }
            Self::AccountDetail => {
                Err("account detail requires read-portfolio and read-account-details".into())
            }
            Self::TodaySummary if has(manifest, granted, Permission::ReadToday) => Ok(()),
            Self::TodaySummary => Err("Today summary requires read-today".into()),
            Self::Spending
                if has(manifest, granted, Permission::ReadFinance)
                    && manifest.inputs.transactions_days.is_some() =>
            {
                Ok(())
            }
            Self::Portfolio if has(manifest, granted, Permission::ReadPortfolio) => Ok(()),
            Self::ReviewReading => {
                Self::ReviewSummary.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_reading_details()
            }
            Self::ReviewEventDetail => {
                Self::ReviewSummary.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_event_details()
            }
            Self::ReviewBodyDetail => {
                Self::ReviewSummary.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_health_details()
            }
            Self::ReviewFinanceDetail => {
                Self::ReviewSummary.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_finance_details()
            }
            Self::ReviewSummary
                if has(manifest, granted, Permission::ReadReview)
                    && manifest.inputs.review.is_some() =>
            {
                Ok(())
            }
            Self::ReviewSummary => {
                Err("review summary needs read-review and declared sections".into())
            }
            Self::PortfolioHistory
                if has(manifest, granted, Permission::ReadPortfolioHistory)
                    && manifest.inputs.portfolio_history_days.is_some() =>
            {
                Ok(())
            }
            Self::PrivateRows if manifest.private_data.is_some() => Ok(()),
            Self::ServiceCall
                if manifest
                    .dependencies
                    .iter()
                    .any(|dep| !dep.services.is_empty()) =>
            {
                Ok(())
            }
            Self::RecordDays | Self::PendingDrafts => {
                Self::Records.check_permission(manifest, granted)?;
                let spec = manifest
                    .inputs
                    .records
                    .as_ref()
                    .ok_or("missing record read spec")?;
                spec.check_day_index()?;
                if self == Self::PendingDrafts && !spec.kinds.contains(&RecordType::Draft) {
                    return Err("pending drafts require declared Draft records".into());
                }
                Ok(())
            }
            Self::Records | Self::RecordChoices | Self::Record
                if has(manifest, granted, Permission::ReadRecords)
                    && manifest.inputs.records.is_some() =>
            {
                Ok(())
            }
            Self::IntegrationStatus
                if has(manifest, granted, Permission::RunIntegration)
                    && manifest.integration.is_some() =>
            {
                Ok(())
            }
            Self::IntegrationStatus => {
                Err("integration status requires run-integration and a declared integration".into())
            }
            Self::Health
                if has(manifest, granted, Permission::ReadHealthSeries)
                    && manifest.inputs.health.is_some() =>
            {
                Ok(())
            }
            Self::Spending => {
                Err("spending query needs finance grant and transactions_days".into())
            }
            Self::Portfolio => Err("portfolio query needs the read-portfolio grant".into()),
            Self::PortfolioHistory => Err(
                "portfolio history needs read-portfolio-history and portfolio_history_days".into(),
            ),
            Self::Health => {
                Err("health query needs granted health series and a health spec".into())
            }
            Self::Records | Self::RecordChoices | Self::Record => {
                Err("record query needs read-records and a read spec".into())
            }
            Self::PrivateRows => Err("private data not declared".into()),
            Self::ServiceCall => Err("no service dependency declared".into()),
        }
    }

    pub(super) fn check_scope(
        self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
    ) -> Result<(), String> {
        self.check_permission(manifest, granted)?;
        match self {
            Self::AssetHistory | Self::AssetHistoryBreakdown if civil(&inputs.today)
                .is_some_and(|today|asset_history_scope(manifest,&inputs.scope,today).is_some()) => Ok(()),
            // The Assets overview's day change; the query narrows it to `day` ending today.
            Self::AssetHistoryBreakdown if matches!(inputs.scope, Scope::Page | Scope::Tab { tab: crate::PageTab::Assets }) => Ok(()),
            // Its complete range; the query narrows it to `all`.
            Self::AssetHistory if matches!(inputs.scope, Scope::Tab { tab: crate::PageTab::Assets }) => Ok(()),
            Self::AssetHistory | Self::AssetHistoryBreakdown => Err("asset history requires exact semantic scope".into()),
            Self::CashRisk if matches!(inputs.scope, Scope::Tab { tab: crate::PageTab::Assets }) => Ok(()),
            Self::CashRisk => Err("cash risk requires the Assets tab".into()),
            Self::CashFlow if civil(&inputs.today).is_some() && crate::cash_flow::feature(manifest,&inputs.scope) => Ok(()),
            Self::CashFlow => Err("cash flow requires the projected accounts page".into()),
            Self::AssetDirectory if civil(&inputs.today).is_some_and(|today|
                matches!(inputs.scope, Scope::Tab { tab: crate::PageTab::Assets })
                || asset_history_scope(manifest, &inputs.scope, today).is_some()) => Ok(()),
            Self::AssetDirectory => Err("asset directory requires an asset view".into()),
            Self::AssetArchive
                if civil(&inputs.today).is_some()
                    && matches!(inputs.scope, Scope::Tab { tab: crate::PageTab::Assets }) => Ok(()),
            Self::AssetArchive => Err("asset archive belongs to the Assets page".into()),
            Self::SnapshotDetail if civil(&inputs.today).is_some() && snapshot_detail_id(manifest, &inputs.scope).is_some() => Ok(()),
            Self::SnapshotDiff | Self::SnapshotHistory | Self::SnapshotDetail
                if civil(&inputs.today).is_some_and(|today| snapshot_scope(manifest, &inputs.scope, today)) => Ok(()),
            Self::SnapshotDiff | Self::SnapshotHistory | Self::SnapshotDetail => {
                Err("recorded net-worth history requires exact asset-history feature scope".into())
            }
            Self::ValuationRates
                if civil(&inputs.today).is_some()
                    && valuation_feature_scope(manifest, &inputs.scope).is_some() => Ok(()),
            Self::ValuationRates => Err("exchange rates require their exact feature scope".into()),
            Self::ValuationSeries | Self::ValuationCloseVersions
                if civil(&inputs.today).is_some()
                    && crate::holding_detail::holding_feature_id(manifest, &inputs.scope).is_some() => Ok(()),
            Self::ValuationSeries | Self::ValuationCloseVersions => {
                Err("a security's prices require its exact detail scope".into())
            }
            Self::ValuationChanges
                if civil(&inputs.today).is_some()
                    && (valuation_feature_scope(manifest, &inputs.scope).is_some()
                        && has(manifest, granted, Permission::ReadValuationRecords)
                        || crate::holding_detail::holding_feature_id(manifest, &inputs.scope).is_some()
                            && Self::HoldingDetail.check_permission(manifest, granted).is_ok()) => Ok(()),
            Self::ValuationChanges => Err("price changes require their exact feature scope".into()),
            Self::HistoricalRates if civil(&inputs.today).is_some_and(|today| historical_rate_scope(manifest, &inputs.scope, today).is_some()) => Ok(()),
            Self::HistoricalRates => Err("historical rates require exact semantic feature scope".into()),
            Self::HoldingDetail if civil(&inputs.today).is_some() && (
                crate::holding_detail::holding_feature_id(manifest,&inputs.scope).is_some()
                || matches!(&inputs.scope,Scope::Holding{id} if crate::holding_detail::valid_holding_detail_id(id))
            )=>Ok(()),
            Self::HoldingDetail=>Err("holding detail requires exact semantic feature or independent holding contribution".into()),
            Self::AccountDetail if civil(&inputs.today).is_some() && (
                crate::account_detail::account_feature_id(manifest,&inputs.scope).is_some()
                || matches!(&inputs.scope,Scope::Account{id} if crate::account_detail::valid_account_detail_id(id))
            )=>Ok(()),
            Self::AccountDetail=>Err("account detail requires its exact semantic feature or independent account contribution".into()),
            Self::TodaySummary if today_scope(&inputs.scope) && civil(&inputs.today).is_some() => {
                Ok(())
            }
            Self::TodaySummary => {
                Err("Today summary requires current Today or own extension page scope".into())
            }
            Self::ReviewSummary
            | Self::ReviewFinanceDetail
            | Self::ReviewBodyDetail
            | Self::ReviewEventDetail
            | Self::ReviewReading
                if review_scope(&inputs.scope) =>
            {
                Ok(())
            }
            Self::ReviewSummary
            | Self::ReviewFinanceDetail
            | Self::ReviewBodyDetail
            | Self::ReviewEventDetail
            | Self::ReviewReading => {
                Err("review summary requires Review tab or extension page scope".into())
            }
            Self::Spending => spending_range(manifest, inputs).map(|_| ()),
            Self::Health => health_range(manifest, inputs).map(|_| ()),
            Self::IntegrationStatus if inputs.scope.is_general() => Ok(()),
            Self::IntegrationStatus => Err("integration status needs general scope".into()),
            Self::Records | Self::RecordChoices | Self::Record | Self::RecordDays | Self::PendingDrafts => {
                record_range(manifest, inputs).map(|_| ())
            }
            // Own private data is safe to read from every matching view
            // mount; the host already validated Slot and Scope together.
            Self::PrivateRows | Self::ServiceCall => Ok(()),
            Self::PortfolioHistory => portfolio_history_range(manifest, inputs).map(|_| ()),
            Self::Portfolio
                if inputs.scope.is_general()
                    && !matches!(inputs.scope, Scope::Review { .. }) =>
            {
                Ok(())
            }
            Self::Portfolio => {
                Err("today's portfolio is unavailable in this scope".into())
            }
        }
    }
}
