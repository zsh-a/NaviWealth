use super::*;
impl Command {
    pub(super) fn check_permission(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
    ) -> Result<(), String> {
        match self {
            Self::AssetHistoryAction { target, .. } => {
                QueryKind::AssetHistory.check_permission(manifest, granted)?;
                target.check()?;
            }
            Self::ValuationAction { target } => {
                QueryKind::ValuationRates.check_permission(manifest, granted)?;
                target.check(None)?;
            }
            Self::HoldingAction { id, target } => {
                QueryKind::HoldingDetail.check_permission(manifest, granted)?;
                if !crate::holding_detail::valid_holding_detail_id(id) {
                    return Err("invalid native holding action identity".into());
                }
                target.check(None)?;
            }
            Self::AccountAction { id, target } => {
                QueryKind::AccountDetail.check_permission(manifest, granted)?;
                if !crate::account_detail::valid_account_detail_id(id) {
                    return Err("invalid native account action identity".into());
                }
                target.check(None)?;
            }
            Self::TodayAction { .. } => {
                QueryKind::TodaySummary.check_permission(manifest, granted)?
            }
            // Opening the shell's own Settings reads and writes nothing.
            Self::OpenSettings {} => {}
            Self::OpenIntegrationCredentials {}
            | Self::RunIntegration { .. }
            | Self::StopIntegration {} => {
                QueryKind::IntegrationStatus.check_permission(manifest, granted)?;
                if let Self::RunIntegration { task, input } = self {
                    let spec = manifest
                        .integration
                        .as_ref()
                        .ok_or("integration not declared")?;
                    if !spec.allows_task(task) {
                        return Err("unknown or reserved integration task".into());
                    }
                    crate::integration::check_input(input)?;
                }
            }

            Self::ProposeRecords { records } => {
                if !has(manifest, granted, Permission::ProposeRecords) {
                    return Err("record proposal needs the propose-records grant".into());
                }
                if !(1..=10).contains(&records.len())
                    || !serde_json::to_vec(records).is_ok_and(|json| json.len() <= 64 * 1024)
                {
                    return Err("record proposal must have 1–10 records within 64 KiB".into());
                }
                for record in records {
                    let kind: DraftKind = record
                        .get("kind")
                        .and_then(|kind| serde_json::from_value(kind.clone()).ok())
                        .ok_or("record proposal needs a recognized draft kind")?;
                    if !manifest.draft_kinds.contains(&kind) {
                        return Err(
                            "record proposal kind was not declared by this extension".into()
                        );
                    }
                }
            }
            Self::OpenReviewNote { selection, day } => {
                QueryKind::ReviewSummary.check_permission(manifest, granted)?;
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?;
                spec.check_selection(selection)?;
                spec.check_section(ReviewSection::Notes)?;
                if civil(day).is_none() {
                    return Err("invalid Review note day".into());
                }
            }
            Self::ReviewReading { selection, target } => {
                QueryKind::ReviewReading.check_permission(manifest, granted)?;
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?;
                spec.check_selection(selection)?;
                target.check(spec, *selection)?;
            }
            Self::OpenReviewEvent {
                selection,
                event,
                id,
                day,
            } => {
                QueryKind::ReviewEventDetail.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_selection(selection)?;
                event.check()?;
                if !crate::review::valid_review_event_id(id) || civil(day).is_none() {
                    return Err("invalid native Review event identity or day".into());
                }
            }
            Self::OpenReviewBody { selection, target } => {
                QueryKind::ReviewBodyDetail.check_permission(manifest, granted)?;
                manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?
                    .check_selection(selection)?;
                if let ReviewBodyTarget::WeightDay { day } = target
                    && civil(day).is_none()
                {
                    return Err("invalid weight day".into());
                }
            }
            Self::OpenReviewFinance { selection, target } => {
                QueryKind::ReviewFinanceDetail.check_permission(manifest, granted)?;
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?;
                spec.check_selection(selection)?;
                target.check(*selection)?;
            }
            Self::OpenReviewDining { selection } => {
                QueryKind::ReviewSummary.check_permission(manifest, granted)?;
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("missing Review input spec")?;
                spec.check_selection(selection)?;
                spec.check_section(ReviewSection::Finance)?;
                spec.check_section(ReviewSection::Health)?;
                if !spec.health_details || !spec.finance_details {
                    return Err("Review dining requires both detail grants".into());
                }
            }
            Self::OpenReviewDay { selection, day } => {
                QueryKind::ReviewSummary.check_permission(manifest, granted)?;
                let spec = manifest
                    .inputs
                    .review
                    .as_ref()
                    .ok_or("review days need declared sections")?;
                spec.check_selection(selection)?;
                spec.check_section(ReviewSection::Health)?;
                if civil(day).is_none() {
                    return Err("invalid Review day".into());
                }
            }
            Self::OpenPage { route, params } => {
                manifest.route(route, params)?;
            }
            Self::OpenAccount { id } | Self::OpenHolding { id } | Self::WatchAction { id, .. } => {
                if !has(manifest, granted, Permission::ReadPortfolio) {
                    return Err("opening portfolio objects needs the read-portfolio grant".into());
                }
                // Account IDs are canonical account/currency names and may
                // contain Unicode. The native domain validates actual identity.
                if !valid_portfolio_id(id) {
                    return Err("invalid portfolio object identity".into());
                }
            }
            Self::AskAsset {
                question, from, to, ..
            } => {
                QueryKind::Portfolio.check_permission(manifest, granted)?;
                match question {
                    AssetQuestion::Forecast { id, day, days } => {
                        QueryKind::CashFlow.check_permission(manifest, granted)?;
                        if !crate::account_detail::valid_account_detail_id(id)
                            || !matches!(days, 7 | 30 | 90)
                            || civil(day).is_none()
                        {
                            return Err("invalid cash forecast selection".into());
                        }
                    }
                    AssetQuestion::Change {} => {
                        QueryKind::AssetHistoryBreakdown.check_permission(manifest, granted)?
                    }
                    AssetQuestion::Holding { id } => {
                        QueryKind::HoldingDetail.check_permission(manifest, granted)?;
                        if !crate::holding_detail::valid_holding_detail_id(id) {
                            return Err("invalid holding".into());
                        }
                    }
                    AssetQuestion::Reconcile { id } | AssetQuestion::Repayment { id } => {
                        QueryKind::AccountDetail.check_permission(manifest, granted)?;
                        if !crate::account_detail::valid_account_detail_id(id) {
                            return Err("invalid account".into());
                        }
                    }
                    AssetQuestion::Allocation {
                        dimension: crate::PortfolioDimension::Member,
                    } => return Err("individual positions have no allocation targets".into()),
                    _ => {}
                }
                if civil(from).zip(civil(to)).is_none_or(|(a, b)| {
                    a > b || (a == b && matches!(question, AssetQuestion::Change {}))
                }) {
                    return Err("asset question requires a valid range".into());
                }
            }
            Self::OpenCashPlan { key } => {
                QueryKind::CashFlow.check_permission(manifest, granted)?;
                if key.is_empty() || key.len() > 120 || key.chars().any(char::is_control) {
                    return Err("invalid scheduled payment identity".into());
                }
            }
            Self::FundAccount { id, days } => {
                QueryKind::CashFlow.check_permission(manifest, granted)?;
                if !matches!(days, 7 | 30 | 90)
                    || !crate::account_detail::valid_account_detail_id(id)
                {
                    return Err("invalid funding target".into());
                }
            }
            Self::OpenAssetTool { .. } => {
                if !has(manifest, granted, Permission::ReadPortfolio) {
                    return Err("opening an asset utility needs the read-portfolio grant".into());
                }
            }
            Self::RetryPortfolioQuotes {} => {
                QueryKind::Portfolio.check_permission(manifest, granted)?;
            }
            Self::OpenMissingPortfolioRate { currency } => {
                QueryKind::Portfolio.check_permission(manifest, granted)?;
                if !valid_rate_currency(currency) {
                    return Err("invalid selected foreign currency".into());
                }
            }
            Self::RecordUtility { target } => {
                QueryKind::Records.check_permission(manifest, granted)?;
                if let RecordUtility::ChooseDay(request)
                | RecordUtility::ChooseTimelineDay(request) = target
                {
                    let kinds = request.filter.kinds();
                    check_record_filter(
                        manifest,
                        kinds,
                        request.search.as_deref(),
                        request.weights_only,
                    )?;
                    if let Some(money) = &request.money {
                        money.check(kinds)?;
                    }
                }
                target.check(
                    manifest
                        .inputs
                        .records
                        .as_ref()
                        .ok_or("missing record read spec")?,
                )?;
            }
            Self::RecordAction { record, action } => {
                QueryKind::Record.check_permission(manifest, granted)?;
                record.check()?;
                if !declared_record_kinds(manifest, &[record.kind])
                    || !record.kind.allows_action(*action)
                {
                    return Err(
                        "record action does not match its declared kind or native operation".into(),
                    );
                }
            }
            Self::PrivateTransaction { operations } => {
                manifest
                    .private_data
                    .as_ref()
                    .ok_or("private data not declared")?
                    .check_operations(operations)?;
            }
        }
        Ok(())
    }
}

impl Command {
    /// Validate a native page command against the current grants and scope.
    pub fn check_context(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
    ) -> Result<(), String> {
        self.check_permission(manifest, granted)?;
        if !inputs.scope.is_general() {
            return Err("native command requires a page scope".into());
        }
        match self {
            Command::AskAsset {
                question, from, to, ..
            } => {
                let today = civil(&inputs.today).ok_or("invalid host day")?;
                let overview = matches!(
                    inputs.scope,
                    Scope::Tab {
                        tab: crate::PageTab::Assets
                    }
                );
                let analysis = asset_history_scope(manifest, &inputs.scope, today).is_some();
                let current = to == &inputs.today && from == to;
                let allowed = match question {
                    AssetQuestion::Change {} => overview || analysis,
                    AssetQuestion::Allocation { .. } => analysis && current,
                    AssetQuestion::Liquidity {} => overview && current,
                    AssetQuestion::Forecast { day, days, .. } => {
                        QueryKind::CashFlow.check_scope(manifest, granted, inputs)?;
                        current
                            && civil(day).is_some_and(|d| {
                                d >= today
                                    && today
                                        .checked_add(jiff::Span::new().days(*days))
                                        .is_ok_and(|end| d <= end)
                            })
                    }
                    AssetQuestion::Holding { id } => {
                        crate::holding_detail::holding_feature_id(manifest, &inputs.scope)
                            == Some(id.as_str())
                    }
                    AssetQuestion::Reconcile { id } | AssetQuestion::Repayment { id } => {
                        crate::account_detail::account_feature_id(manifest, &inputs.scope)
                            == Some(id.as_str())
                            && (!matches!(question, AssetQuestion::Repayment { .. }) || current)
                    }
                };
                if !allowed || civil(to).is_none_or(|end| end > today) {
                    return Err(
                        "asset question requires the selected asset view and non-future dates"
                            .into(),
                    );
                }
            }
            Command::OpenCashPlan { .. } | Command::FundAccount { .. } => {
                QueryKind::CashFlow.check_scope(manifest, granted, inputs)?;
            }
            Command::OpenAssetTool {
                tool: AssetTool::RefreshQuotes,
            }
            | Command::RetryPortfolioQuotes {}
            | Command::OpenMissingPortfolioRate { .. }
            | Command::WatchAction { .. } => {
                if !matches!(
                    inputs.scope,
                    Scope::Page
                        | Scope::Tab {
                            tab: crate::PageTab::Assets
                        }
                ) {
                    return Err("portfolio action requires the current portfolio page".into());
                }
            }
            Command::AssetHistoryAction { range, target, .. } => {
                let today = civil(&inputs.today).ok_or("invalid history day")?;
                let comparison = asset_history_scope(manifest, &inputs.scope, today)
                    .ok_or("asset history action requires exact feature scope")?;
                let comparison = if let Some(range) = range {
                    if target.period() != AssetHistoryPeriod::Comparison {
                        return Err("custom range cannot modify a preset".into());
                    }
                    Some(range.dates(today)?)
                } else {
                    comparison
                };
                target.check_scope(today, comparison)?;
            }
            Command::ValuationAction { target } => {
                let today = civil(&inputs.today).ok_or("invalid valuation action date")?;
                target.check(Some(today))?;
                if let Some((_, from, to)) = historical_rate_scope(manifest, &inputs.scope, today) {
                    match target {
                        ValuationAction::RetryHistoricalRate {} => {}
                        ValuationAction::EditHistoricalRate { day }
                            if civil(day).is_some_and(|day| day >= from && day <= to) => {}
                        _ => {
                            return Err("rate action exceeds exact historical scope".into());
                        }
                    }
                } else {
                    valuation_feature_scope(manifest, &inputs.scope)
                        .ok_or("valuation action requires exact semantic feature owner scope")?;
                    if matches!(
                        target,
                        ValuationAction::EditHistoricalRate { .. }
                            | ValuationAction::RetryHistoricalRate {}
                    ) {
                        return Err("historical rate action requires exact historical scope".into());
                    }
                }
            }
            Command::HoldingAction { id, target } => {
                if crate::holding_detail::holding_feature_id(manifest, &inputs.scope)
                    != Some(id.as_str())
                {
                    return Err("holding action requires exact semantic feature owner scope".into());
                }
                target.check(Some(
                    civil(&inputs.today).ok_or("invalid holding action date")?,
                ))?;
            }
            Command::AccountAction { id, target } => {
                let plan = matches!(target, AccountAction::ManagePlan {})
                    && has(manifest, granted, Permission::ReadCashFlow)
                    && (matches!(
                        inputs.scope,
                        Scope::Tab {
                            tab: crate::PageTab::Assets
                        }
                    ) || crate::cash_flow::feature(manifest, &inputs.scope));
                let check_balance = matches!(target, AccountAction::CheckBalance {})
                    && has(manifest, granted, Permission::ReadCashFlow)
                    && crate::cash_flow::feature(manifest, &inputs.scope);
                if !plan
                    && !check_balance
                    && crate::account_detail::account_feature_id(manifest, &inputs.scope)
                        != Some(id.as_str())
                {
                    return Err("account action requires exact semantic feature owner scope".into());
                }
                target.check(Some(
                    civil(&inputs.today).ok_or("invalid account action date")?,
                ))?;
            }
            Command::TodayAction { .. } => {
                QueryKind::TodaySummary.check_scope(manifest, granted, inputs)?;
            }
            Command::OpenSettings {} => {
                if !matches!(inputs.scope, Scope::Tab { .. }) {
                    return Err("settings opens only from a tab provider".into());
                }
            }
            Command::OpenIntegrationCredentials {}
            | Command::RunIntegration { .. }
            | Command::StopIntegration {} => {
                QueryKind::IntegrationStatus.check_scope(manifest, granted, inputs)?;
            }

            Command::OpenReviewNote { selection, day } => {
                QueryKind::ReviewSummary.check_scope(manifest, granted, inputs)?;
                crate::review::check_review_day(*selection, day, &inputs.today)?;
            }
            Command::ReviewReading { .. } => {
                QueryKind::ReviewReading.check_scope(manifest, granted, inputs)?;
            }
            Command::OpenReviewEvent { selection, day, .. } => {
                QueryKind::ReviewEventDetail.check_scope(manifest, granted, inputs)?;
                crate::review::check_review_day(*selection, day, &inputs.today)?;
            }
            Command::OpenReviewBody { selection, target } => {
                QueryKind::ReviewBodyDetail.check_scope(manifest, granted, inputs)?;
                if let ReviewBodyTarget::WeightDay { day } = target {
                    crate::review::check_body_weight_day(*selection, day, &inputs.today)?;
                }
            }
            Command::OpenReviewFinance { selection, target } => {
                QueryKind::ReviewFinanceDetail.check_scope(manifest, granted, inputs)?;
                if let ReviewFinanceTarget::Transaction { day, .. }
                | ReviewFinanceTarget::SpendingDay { day } = target
                {
                    crate::review::check_review_day(*selection, day, &inputs.today)?;
                }
            }
            Command::OpenReviewDining { .. } => {
                QueryKind::ReviewSummary.check_scope(manifest, granted, inputs)?;
            }
            Command::OpenReviewDay { selection, day } => {
                QueryKind::ReviewSummary.check_scope(manifest, granted, inputs)?;
                crate::review::check_review_day(*selection, day, &inputs.today)?;
            }
            Command::RecordUtility { target } => {
                let (first, last) = record_range(manifest, inputs)?;
                if let RecordUtility::ChooseDay(request) | RecordUtility::ChooseTimelineDay(request) =
                    target
                    && let Some(span) = &request.within
                {
                    let (from, to) =
                        checked_interval(&span.from, &span.to).ok_or("invalid calendar span")?;
                    if from < first || to > last || request.day < span.from || request.day > span.to
                    {
                        return Err("calendar span is outside the active record window".into());
                    }
                }
                if matches!(target, RecordUtility::ChooseTimelineDay(_))
                    && !matches!(
                        inputs.scope,
                        Scope::Tab {
                            tab: crate::PageTab::Records
                        }
                    )
                    && !matches!(&inputs.scope, Scope::Feature { route, .. }
                        if manifest.entry_point(crate::EntryPointKind::RecordsDay) == Some(route.as_str()))
                {
                    return Err(
                        "timeline date selection requires the Records tab or day view".into(),
                    );
                }
                if let RecordUtility::NewEntryOn { day }
                | RecordUtility::LogWeight { day }
                | RecordUtility::LogMeal { day }
                | RecordUtility::LogEvent { day }
                | RecordUtility::QuickExpense { day }
                | RecordUtility::ChooseDay(crate::RecordCalendar { day, .. })
                | RecordUtility::ChooseTimelineDay(crate::RecordCalendar { day, .. }) = target
                {
                    let date = civil(day).ok_or("invalid record date")?;
                    if date < first || date > last {
                        return Err("date exceeds granted records dates".into());
                    }
                }
            }
            Command::RecordAction { record, .. } => {
                check_record_ref(manifest, inputs, record)?;
            }
            _ => {}
        }
        Ok(())
    }
}
