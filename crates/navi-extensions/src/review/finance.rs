use super::*;
impl ReviewFinanceDetailKind {
    fn is_category(self) -> bool {
        matches!(self, Self::SpendingCategories | Self::IncomeCategories)
    }

    fn is_native_flow_records(self) -> bool {
        matches!(
            self,
            Self::IncomeRecords | Self::SpendingRecords | Self::SelectedSpendingRecords
        )
    }

    pub(crate) fn check_category(self, category: Option<&str>) -> Result<(), String> {
        if category.is_some_and(|value| {
            self != Self::SelectedSpendingRecords || !valid_review_category(value)
        }) {
            return Err("invalid selected spending category".into());
        }
        Ok(())
    }

    fn is_transaction(self) -> bool {
        self.is_native_flow_records() || matches!(self, Self::Openings | Self::Adjustments)
    }

    fn check_transaction(
        self,
        id: &str,
        day: &str,
        currency: ReviewCurrency,
    ) -> Result<(), String> {
        if !self.is_transaction()
            || !valid_portfolio_id(id)
            || civil(day).is_none()
            || (!self.is_native_flow_records() && currency != ReviewCurrency::Cny)
        {
            return Err("invalid native Review transaction identity, kind or currency".into());
        }
        Ok(())
    }
}

impl ReviewFinanceDetail {
    pub fn check(&self, manifest: &Manifest, today: &str) -> Result<(), String> {
        let spec = manifest
            .inputs
            .review
            .as_ref()
            .ok_or("missing Review input spec")?;
        spec.check_finance_details()?;
        spec.check_selection(&self.selection)?;
        let (from, to, _) = check_spans(
            self.selection,
            &self.current,
            &self.previous,
            &self.previous_full,
            civil(today).ok_or("invalid Review origin day")?,
        )?;
        self.page.check()?;
        match &self.selected_spending {
            Some(spending) if self.kind == ReviewFinanceDetailKind::SelectedSpendingRecords => {
                self.kind.check_category(spending.category.as_deref())?;
                if spending.name.is_some() != spending.category.is_some()
                    || spending
                        .name
                        .as_ref()
                        .is_some_and(|name| !bounded_text(name, 160, false))
                {
                    return Err("invalid selected spending name".into());
                }
                flow_amount(&spending.total_minor)?;
            }
            None if self.kind != ReviewFinanceDetailKind::SelectedSpendingRecords => {}
            _ => return Err("selected spending metadata disagrees with detail kind".into()),
        }
        if self.status != ReviewFinanceDetailStatus::Complete {
            if self.kind.is_category() || self.kind.is_native_flow_records() || self.page.total != 0
            {
                return Err("Review finance detail status disagrees with its kind or page".into());
            }
            return Ok(());
        }
        let mut category_ids = BTreeSet::new();
        let mut holding_ids = BTreeSet::new();
        let mut transaction_ids = Vec::new();
        let mut selected_total: i128 = 0;
        for row in &self.page.items {
            match row {
                ReviewFinanceRow::Category {
                    account,
                    name,
                    current_minor,
                    previous_minor,
                    current_present,
                    previous_present,
                } if self.kind.is_category() => {
                    let current = flow_amount(current_minor)?;
                    let previous = flow_amount(previous_minor)?;
                    if !valid_review_category(account)
                        || !bounded_text(name, 160, false)
                        || !category_ids.insert(account)
                        || (!current_present && !previous_present)
                        || (!current_present && current != 0)
                        || (!previous_present && previous != 0)
                    {
                        return Err("invalid or duplicate Review finance category".into());
                    }
                }
                ReviewFinanceRow::Holding { id, name, minor }
                    if self.kind == ReviewFinanceDetailKind::Investment =>
                {
                    if !bounded_text(name, 160, false)
                        || id
                            .as_ref()
                            .is_some_and(|id| !valid_portfolio_id(id) || !holding_ids.insert(id))
                    {
                        return Err("invalid or duplicate Review finance holding".into());
                    }
                    if amount(minor)? == 0 {
                        return Err("Review finance holding contribution must be nonzero".into());
                    }
                }
                ReviewFinanceRow::Transaction {
                    id,
                    day,
                    title,
                    minor,
                    currency,
                    spending_type,
                    new_merchant,
                } if self.kind.is_transaction() => {
                    if (spending_type.is_some() || *new_merchant)
                        && self.kind != ReviewFinanceDetailKind::SelectedSpendingRecords
                    {
                        return Err("spending labels require selected spending rows".into());
                    }
                    self.kind.check_transaction(id, day, *currency)?;
                    if !bounded_text(title, 160, false)
                        || !civil(day).is_some_and(|day| (from..=to).contains(&day))
                        || transaction_ids.contains(&(id, *currency))
                    {
                        return Err("invalid or duplicate Review finance transaction".into());
                    }
                    transaction_ids.push((id, *currency));
                    let minor = if self.kind.is_native_flow_records() {
                        flow_amount(minor)?
                    } else {
                        amount(minor)?
                    };
                    if self.kind == ReviewFinanceDetailKind::SelectedSpendingRecords {
                        if *currency != self.selection.currency {
                            return Err("selected spending must use the selected currency".into());
                        }
                        selected_total = selected_total
                            .checked_add(minor)
                            .ok_or("selected spending total overflow")?;
                    } else if minor == 0 {
                        return Err("Review finance transaction amount must be nonzero".into());
                    }
                }
                _ => return Err("Review finance row does not match its declared kind".into()),
            }
        }
        // A complete page must agree exactly with the declared list total.
        if let Some(spending) = &self.selected_spending
            && self.page.offset == 0
            && self.page.items.len() == self.page.total as usize
            && flow_amount(&spending.total_minor)? != selected_total
        {
            return Err("selected spending total disagrees with its rows".into());
        }
        Ok(())
    }
}

impl ReviewFinanceTarget {
    pub(crate) fn check(&self, selection: ReviewSelection) -> Result<(), String> {
        match self {
            Self::SpendingDay { day } if civil(day).is_none() => Err("invalid spending day".into()),
            Self::Budget
                if selection.period != ReviewPeriod::Month
                    || selection.currency != ReviewCurrency::Cny =>
            {
                Err("Review budget needs monthly CNY selection".into())
            }
            Self::ExchangeRate {
                currency: ReviewCurrency::Cny,
            } => Err("CNY has no foreign exchange rate".into()),
            Self::Holding { id } if !valid_portfolio_id(id) => {
                Err("invalid native holding identity".into())
            }
            Self::Transaction {
                kind,
                id,
                day,
                currency,
            } => {
                kind.check_transaction(id, day, *currency)?;
                if *kind == ReviewFinanceDetailKind::SelectedSpendingRecords
                    && *currency != selection.currency
                {
                    return Err("selected spending transaction currency mismatch".into());
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

fn check_change_label(label: Option<&str>, comparable: bool) -> Result<(), String> {
    if label.is_some() != comparable || label.is_some_and(|text| !bounded_text(text, 80, false)) {
        return Err("invalid Review relative change label".into());
    }
    Ok(())
}

impl ReviewFlow {
    pub(super) fn check(&self) -> Result<(), String> {
        flow_amount(&self.current_minor)?;
        let previous = flow_amount(&self.previous_minor)?;
        check_change_label(
            self.change_label.as_deref(),
            self.current_records > 0 && self.previous_records > 0 && previous > 0,
        )?;
        if self.categories.len() != self.category_count.min(12) as usize {
            return Err(
                "Review categories must contain the bounded projection of their count".into(),
            );
        }
        for (index, category) in self
            .categories
            .iter()
            .chain(&self.largest_increase)
            .enumerate()
        {
            if !bounded_text(&category.name, 160, false)
                || !valid_review_category(&category.account)
                || self.categories[..index].iter().any(|old| {
                    old.account == category.account
                        && (index < self.categories.len() || old != category)
                })
            {
                return Err("invalid Review category label".into());
            }
            let current = flow_amount(&category.current_minor)?;
            let previous = flow_amount(&category.previous_minor)?;
            if !(category.current_present || category.previous_present)
                || (!category.current_present && current != 0)
                || (!category.previous_present && previous != 0)
                || (index == self.categories.len()
                    && (!category.current_present
                        || !category.previous_present
                        || current <= previous))
            {
                return Err("invalid Review category comparison".into());
            }
        }
        Ok(())
    }
}

impl ReviewNetWorth {
    pub(super) fn check(&self) -> Result<(), String> {
        match self {
            Self::NoRecords | Self::Unavailable => {}
            Self::MissingRates { currencies } => {
                if currencies.is_empty()
                    || currencies.contains(&ReviewCurrency::Cny)
                    || currencies
                        .iter()
                        .enumerate()
                        .any(|(i, currency)| currencies[..i].contains(currency))
                {
                    return Err("missing Review rates require distinct currencies".into());
                }
            }
            Self::Complete {
                start_minor,
                end_minor,
                change_minor,
                change_label,
                contributions,
            } => {
                let change = amount(change_minor)?;
                let start = amount(start_minor)?;
                check_change_label(change_label.as_deref(), start > 0)?;
                if amount(end_minor)? - start != change {
                    return Err("Review net worth change does not equal end minus start".into());
                }
                let parts = [
                    &contributions.income_minor,
                    &contributions.spending_minor,
                    &contributions.investment_minor,
                    &contributions.openings_minor,
                    &contributions.adjustments_minor,
                    &contributions.exchange_minor,
                ];
                let sum = parts
                    .into_iter()
                    .map(|part| amount(part))
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter()
                    .sum::<i128>();
                if sum != change {
                    return Err("Review net worth contributions do not sum to change".into());
                }
            }
        }
        Ok(())
    }
}

impl ReviewCashFlow {
    pub(super) fn check(&self) -> Result<(), String> {
        let Self::Complete {
            total_minor,
            source_minor,
            buys_minor,
            kept_minor,
            drawn_minor,
            source_count,
            use_count,
            sources,
            uses,
        } = self
        else {
            return Ok(());
        };
        let [total, source, buys, kept, drawn] = [
            amount(total_minor)?,
            amount(source_minor)?,
            amount(buys_minor)?,
            amount(kept_minor)?,
            amount(drawn_minor)?,
        ];
        fn buckets(items: &[ReviewCashBucket], max: usize, count: u32) -> Result<i128, String> {
            if items.len() > max {
                return Err("too many Review cash flow buckets".into());
            }
            let mut subtotal = 0i128;
            let mut counted = 0u64;
            for item in items {
                let minor = amount(&item.minor)?;
                if !bounded_text(&item.label, 160, false) || item.count == 0 || minor <= 0 {
                    return Err("invalid Review cash flow bucket".into());
                }
                subtotal += minor;
                counted += u64::from(item.count);
            }
            if counted != u64::from(count) {
                return Err("Review cash flow category counts disagree".into());
            }
            Ok(subtotal)
        }
        let sources_sum = buckets(sources, 5, *source_count)?;
        let uses_sum = buckets(uses, 4, *use_count)?;
        if total <= 0
            || [source, buys, kept, drawn].into_iter().any(|v| v < 0)
            || (kept > 0 && drawn > 0)
            || sources_sum != source
            || source + drawn != total
            || uses_sum + buys + kept != total
        {
            return Err("Review cash flow must conserve positive exact totals".into());
        }
        Ok(())
    }
}

impl ReviewMix {
    fn net(&self) -> Result<i128, String> {
        let a = flow_amount(&self.routine_minor)?;
        let b = flow_amount(&self.fixed_minor)?;
        let c = flow_amount(&self.one_off_minor)?;
        let r = flow_amount(&self.refunds_minor)?;
        if [a, b, c, r].iter().any(|&v| v < 0)
            || (a == 0 && b == 0 && c == 0) != (self.purchases == 0)
        {
            return Err("invalid spending mix".into());
        }
        a.checked_add(b)
            .and_then(|v| v.checked_add(c))
            .and_then(|v| v.checked_sub(r))
            .ok_or("spending mix overflow".into())
    }
}

impl ReviewFinance {
    pub(super) fn check(&self, selection: ReviewSelection) -> Result<(), String> {
        self.spending.check()?;
        let d = &self.drivers;
        let new_total = flow_amount(&d.new_merchant_minor)?;
        if d.current.net()? != flow_amount(&self.spending.current_minor)?
            || d.previous.net()? != flow_amount(&self.spending.previous_minor)?
            || d.current.purchases > self.spending.current_records
            || d.previous.purchases > self.spending.previous_records
            || d.new_merchants > d.current.purchases
            || new_total < 0
            || (new_total == 0) != (d.new_merchants == 0)
            || new_total > d.current.net()? + flow_amount(&d.current.refunds_minor)?
        {
            return Err("spending drivers disagree with posted totals".into());
        }
        if let Some(c) = &d.leading
            && (!valid_review_category(&c.account)
                || !bounded_text(&c.name, 160, false)
                || c.current.net()? == c.previous.net()?
                || c.current.purchases > self.spending.current_records
                || c.previous.purchases > self.spending.previous_records)
        {
            return Err("invalid change driver".into());
        }
        self.income.check()?;
        let mut previous: Option<&str> = None;
        let mut daily_total = 0i128;
        let mut recorded_days = 0;
        for day in &self.spending_daily {
            if day.day.len() != 10
                || day.day.parse::<jiff::civil::Date>().is_err()
                || previous.is_some_and(|before| before >= day.day.as_str())
            {
                return Err("Review daily spending days must be ordered ISO dates".into());
            }
            if let Some(minor) = &day.minor {
                daily_total = daily_total
                    .checked_add(flow_amount(minor)?)
                    .ok_or("Review daily spending overflow")?;
                recorded_days += 1;
            }
            previous = Some(&day.day);
        }
        if !self.spending_daily.is_empty()
            && (daily_total != flow_amount(&self.spending.current_minor)?
                || recorded_days > self.spending.current_records
                || (recorded_days == 0) != (self.spending.current_records == 0))
        {
            return Err("Review daily spending must match the period records and total".into());
        }
        if let Some(budget) = &self.budget_minor
            && (amount(budget)? <= 0
                || selection.period != ReviewPeriod::Month
                || selection.currency != ReviewCurrency::Cny)
        {
            return Err("Review budget requires positive monthly CNY amount".into());
        }
        if self.cash_flow.is_some() != (selection.period == ReviewPeriod::Month) {
            return Err("Review cash flow is present only for monthly selections".into());
        }
        if let Some(cash_flow) = &self.cash_flow {
            cash_flow.check()?;
        }
        self.net_worth.check()
    }
}
