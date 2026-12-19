use super::*;
impl Command {
    pub(super) fn check_permission(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
    ) -> Result<(), String> {
        match self {
            Self::AssetHistoryAction { target } => {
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
            Self::OpenAccount { id } | Self::OpenHolding { id } => {
                if !has(manifest, granted, Permission::ReadPortfolio) {
                    return Err("opening portfolio objects needs the read-portfolio grant".into());
                }
                // Account IDs are canonical account/currency names and may
                // contain Unicode. The native domain validates actual identity.
                if !valid_portfolio_id(id) {
                    return Err("invalid portfolio object identity".into());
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
    /// Validate an owner-initiated native command without a scripted interaction envelope.
    pub fn check_context(
        &self,
        manifest: &Manifest,
        granted: &[Permission],
        inputs: &Inputs,
    ) -> Result<(), String> {
        self.check_permission(manifest, granted)?;
        if !general_scope(&inputs.scope) {
            return Err("native command requires a page scope".into());
        }
        match self {
            Command::RetryPortfolioQuotes {} | Command::OpenMissingPortfolioRate { .. } => {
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
            Command::AssetHistoryAction { target } => {
                let today = civil(&inputs.today).ok_or("invalid history day")?;
                let comparison = if let Some(range) = changes_scope(manifest, &inputs.scope, today)
                {
                    match target {
                        AssetHistoryAction::OpenHolding {
                            period: AssetHistoryPeriod::Comparison,
                            end,
                            ..
                        }
                        | AssetHistoryAction::OpenTransaction {
                            period: AssetHistoryPeriod::Comparison,
                            end,
                            ..
                        } if civil(end) == Some(range.1) => Some(range),
                        _ => return Err("action outside selected breakdown".into()),
                    }
                } else {
                    asset_history_scope(manifest, &inputs.scope, today)
                        .ok_or("asset history action requires exact feature scope")?
                };
                target.check_scope(today, comparison)?;
            }
            Command::OpenAccount { .. }
                if AssetArchiveKind::ClosedHoldings.scope(manifest, &inputs.scope) =>
            {
                return Err("cannot open account from closed holdings archive".into());
            }
            Command::OpenHolding { .. }
                if AssetArchiveKind::ArchivedAccounts.scope(manifest, &inputs.scope) =>
            {
                return Err("cannot open holding from archived account scope".into());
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
                    let security = valuation_feature_scope(manifest, &inputs.scope)
                        .ok_or("valuation action requires exact semantic feature owner scope")?;
                    if matches!(
                        target,
                        ValuationAction::EditHistoricalRate { .. }
                            | ValuationAction::RetryHistoricalRate {}
                    ) {
                        return Err("historical rate action requires exact historical scope".into());
                    }
                    if matches!(
                        target,
                        ValuationAction::EditPrice { .. }
                            | ValuationAction::BindListing {}
                            | ValuationAction::RefreshPrices {}
                            | ValuationAction::ChartMode { .. }
                    ) == security.is_empty()
                    {
                        return Err(
                            "price actions require a security; rate actions require global scope"
                                .into(),
                        );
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
                if crate::account_detail::account_feature_id(manifest, &inputs.scope)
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
            Command::OpenReviewDay { selection, day } => {
                QueryKind::ReviewSummary.check_scope(manifest, granted, inputs)?;
                crate::review::check_review_day(*selection, day, &inputs.today)?;
            }
            Command::RecordUtility { target } => {
                let (first, last) = record_range(manifest, inputs)?;
                if matches!(target, RecordUtility::ChooseTimelineDay { .. })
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
                | RecordUtility::QuickExpense { day }
                | RecordUtility::ChooseDay { day, .. }
                | RecordUtility::ChooseTimelineDay { day, .. } = target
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
