//! A page requests an editable question, never a prompt containing account
//! figures. The normal conversation read tool resolves the submitted lens.
use super::*;
use crate::features::assistant::reports;
use crate::features::finance::{
    market::PriceSources,
    portfolio::{account as accounts, allocation::Allocation, current},
};
use navi_extensions::{AssetQuestion as Question, PortfolioDimension};
use navi_finance::{currency::Reporting, performance, plans};

impl Lens {
    pub(in crate::features::assistant) fn asset_question(&self) -> Option<Question> {
        if self.source != "assets" || self.currency.is_none() {
            return None;
        }
        let span = self.current?;
        if self.selection.is_empty() {
            (span.from < span.to).then_some(Question::Change {})
        } else {
            serde_json::from_str(&self.selection).ok()
        }
    }
}

fn account(id: &str) -> Result<Account, String> {
    finance::accounts_snapshot()
        .iter()
        .find(|a| a.is_cash() && a.as_str() == id)
        .cloned()
        .ok_or("account_unavailable".into())
}

pub(crate) fn asset_draft(
    question: &Question,
    from: &str,
    to: &str,
    currency: Currency,
) -> Result<(String, Lens), String> {
    let span = Span {
        from: from.parse().map_err(|_| "invalid_date")?,
        to: to.parse().map_err(|_| "invalid_date")?,
    };
    let (label, text) = match question {
        Question::Change {} => (
            copy("Net worth", "净资产"),
            copy(
                &format!("What drove my net worth change in {currency} from {from} to {to}?"),
                &format!("{from} 至 {to}，我的净资产（{currency}）为什么变了？"),
            ),
        ),
        Question::Holding { id } => {
            let book = finance::holdings_snapshot();
            let s = book
                .securities
                .iter()
                .find(|s| s.id == *id)
                .ok_or("holding_unavailable")?;
            let name = crate::features::finance::catalog::bindings()
                .into_iter()
                .find(|b| b.security == *id && b.market == "us_stock")
                .map_or_else(|| s.name.clone(), |b| b.symbol);
            let text = copy(
                &format!("Break down {name}’s total return in {currency} as of {to}."),
                &format!("截至 {to}，{name} 的累计收益（{currency}）是怎么算的？"),
            );
            (name, text)
        }
        Question::Reconcile { id } | Question::Repayment { id } => {
            let a = account(id)?;
            if a.currency() != currency {
                return Err("account_currency_changed".into());
            }
            let name = a.name();
            let text = if matches!(question, Question::Repayment { .. }) {
                if !finance::plans_snapshot().contains_key(&a)
                    || a.kind() != AccountKind::Liabilities
                {
                    return Err("repayment_plan_unavailable".into());
                }
                copy(
                    &format!(
                        "How much is due on {name}, when, and can my payment account cover it?"
                    ),
                    &format!("{name} 这期哪天还、还多少？还款账户够用吗？"),
                )
            } else {
                copy(
                    &format!("Reconcile the balance of {name} from {from} to {to}."),
                    &format!("帮我核对 {name} 从 {from} 到 {to} 的余额变化。"),
                )
            };
            (name.into(), text)
        }
        Question::Allocation { dimension } => {
            let label = match dimension {
                PortfolioDimension::Currency => copy("Currency", "币种"),
                PortfolioDimension::Type => copy("Type", "类型"),
                PortfolioDimension::Market => copy("Market", "市场"),
                PortfolioDimension::Member => return Err("invalid_dimension".into()),
            };
            let text = copy(
                &format!(
                    "Compare my {label} allocation to targets in percentage points and {currency}."
                ),
                &format!("按{label}看，配置离目标差几个百分点、折合多少 {currency}？"),
            );
            (label, text)
        }
        Question::Forecast { id, day, days } => {
            let bank = account(id)?;
            if !bank.is_settlement_cash(currency) || finance::archived_accounts().contains(&bank) {
                return Err("account_unavailable".into());
            }
            let name = bank.name();
            (
                name.into(),
                copy(
                    &format!(
                        "Explain {name}’s {day} balance and the first shortfall over {days} days."
                    ),
                    &format!("{name} {day} 的余额怎么算？{days} 天内哪天首次有缺口？"),
                ),
            )
        }
        Question::Liquidity {} => (
            copy("Available cash", "可用资金"),
            copy(
                &format!(
                    "How much cash in {currency} is available after reserves and payments due in 30 days?"
                ),
                &format!("扣除预留和 30 天内的还款，我还能动用多少 {currency}？"),
            ),
        ),
    };
    let lens = Lens {
        source: "assets".into(),
        label,
        current: Some(span),
        previous: None,
        currency: Some(currency),
        selection: serde_json::to_string(question).map_err(|e| e.to_string())?,
    };
    Ok((text, lens))
}

/// Only the submitted owner's lens is in scope, not an older turn or the next
/// unsent draft. Object IDs cannot be supplied by the tool caller.
pub(in crate::features::assistant) fn selected_assets(
    id: &str,
    args: &Value,
) -> Result<Option<Value>, String> {
    let explicit = args.get("use_selection").is_some();
    let scenario = args.get("expense_change");
    if (explicit || scenario.is_some())
        && (args["use_selection"] != true
            || args
                .as_object()
                .is_none_or(|o| o.len() != 1 + usize::from(scenario.is_some())))
    {
        return Err("invalid_tool_arguments".into());
    }
    if !explicit
        && !args.as_object().is_some_and(|o| {
            o.is_empty() || o.len() == 2 && o.contains_key("from") && o.contains_key("to")
        })
    {
        return Ok(None);
    }
    let session = running(id)?;
    let selected = session
        .messages
        .iter()
        .rev()
        .find(|m| m.role == Role::User)
        .and_then(|m| m.lens.as_ref())
        .and_then(|lens| Some((lens.asset_question()?, lens.current?, lens.currency?)));
    let Some((question, span, unit)) = selected else {
        return if explicit {
            Err("no_selected_assets".into())
        } else {
            Ok(None)
        };
    };
    if !explicit
        && args.get("from").is_some()
        && (args["from"] != json!(span.from) || args["to"] != json!(span.to))
    {
        return Ok(None);
    }
    if span.from > span.to || span.to > clock::today() {
        return Err("invalid_date".into());
    }
    if matches!(
        question,
        Question::Liquidity {} | Question::Repayment { .. } | Question::Allocation { .. }
    ) && span.to != clock::today()
    {
        return Err("reopen_current_asset_view".into());
    }
    if scenario.is_some() && !matches!(question, Question::Forecast { .. }) {
        return Err("select_a_cash_forecast_day".into());
    }
    let rates = finance::rates_snapshot();
    let report = Reporting {
        unit,
        rates: &rates,
    };
    let facts = match &question {
        Question::Change {} => {
            let facts = reports::net_worth(
                &finance::transactions_snapshot(),
                &finance::holdings_snapshot(),
                report,
                span,
                Some(&PriceSources::current()),
            )?;
            if span.days() <= crate::features::metrics::MAX_REPORT_DAYS {
                portfolio::portfolio(id, span, unit, span.from)?;
            }
            facts
        }
        Question::Holding { id } => holding(id, report, span)?,
        Question::Reconcile { id } => reconciliation(&account(id)?, span)?,
        Question::Repayment { id } => repayment(&account(id)?, span.to)?,
        Question::Allocation { dimension } => drift(*dimension, report, span.to)?,
        Question::Liquidity {} => liquidity(report, span.to)?,
        Question::Forecast { id, day, days } => {
            if span.from != span.to || span.to != clock::today() {
                return Err("reopen_current_asset_view".into());
            }
            let facts = forecast(&account(id)?, unit, *days, day, scenario)?;
            return Ok(Some(json!({
                "selection":question,"as_of":span.to,"currency":unit,
                "units":"Exact native minor units. Null means unknown, never zero. Projections, not postings or spendable cash.",
                "facts":facts
            })));
        }
    };
    Ok(Some(json!({
        "selection": question,
        "from_close": span.from,
        "through": span.to,
        "currency": unit,
        "units": "exact minor units; null means missing, never zero",
        "facts": facts
    })))
}

fn forecast(
    bank: &Account,
    unit: Currency,
    days: u8,
    day: &str,
    scenario: Option<&Value>,
) -> Result<Value, String> {
    use crate::extension_host::cash_flow;
    use jiff::civil::Date;
    use navi_finance::{
        forecast::{AccountFlow, Balance, Kind, Source},
        money,
    };
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Change {
        day: Date,
        name: String,
        delta: String,
    }

    let date = day.parse::<Date>().map_err(|_| "invalid_date")?;
    let (forecast, provider) = cash_flow::for_question(days)?;
    let row = forecast.accounts.get(bank).ok_or("account_unavailable")?;
    if bank.currency() != unit || !(forecast.today..=forecast.through).contains(&date) {
        return Err("invalid_cash_forecast_selection".into());
    }
    let point = |b: Balance| json!({"day":b.day,"minor":b.minor.to_string()});
    let balances = |flow: &AccountFlow| {
        let previous = if date == forecast.today {
            flow.opening
        } else {
            date.yesterday().ok().and_then(|d| flow.close_on(d))
        };
        json!({
            "before_selected_day":previous.map(|n|n.to_string()),
            "selected_day_close":flow.close_on(date).map(|n|n.to_string()),
            "first_gap":flow.first_gap.map(point),"low":flow.low.map(point),
            "period_close":flow.closing.map(|n|n.to_string())
        })
    };
    let simulation = if let Some(raw) = scenario {
        let change: Change =
            serde_json::from_value(raw.clone()).map_err(|_| "invalid_expense_change")?;
        if change.day > date || change.day < forecast.today {
            return Err("expense_outside_selection".into());
        }
        let delta = money::parse(&change.delta, true).ok_or("invalid_expense_change")?;
        let trial = forecast.change_expense(bank, change.day, &change.name, delta)?;
        Some(json!({
            "read_only":true,"day":change.day,"expense":change.name,
            "original_cost":trial.before.to_string(),"simulated_cost":trial.after.to_string(),
            "balances":balances(&trial.projection)
        }))
    } else {
        None
    };
    let mut incoming = 0i128;
    let mut outgoing = Some(0i128);
    let mut items = vec![];
    let mut expenses = vec![];
    let mut expense_count = 0;
    for event in row.events.iter().filter(|e| e.day <= date) {
        if let Source::Fixed {
            name,
            kind: Kind::Expense,
            ..
        } = &event.source
        {
            expense_count += 1;
            if expenses.len() < 24 {
                expenses.push(json!({"day":event.day,"name":name,"cost":event.amount.map(|v|v.unsigned_abs().to_string())}));
            }
        }
        if event.day.max(forecast.today) != date {
            continue;
        }
        match event.amount {
            Some(n) if n >= 0 => incoming += i128::from(n),
            Some(n) => outgoing = outgoing.map(|sum| sum - i128::from(n)),
            None => outgoing = None,
        }
        let item = cash_flow::event(event);
        items.push(
            json!({"name":item.name,"kind":item.kind,"due":item.day,"signed_minor":item.minor}),
        );
    }
    let count = items.len();
    items.truncate(32);
    Ok(json!({
        "account":bank.name(),"through":forecast.through,"selected_day":date,
        "checked_day":row.basis,"reserved_not_deducted":row.reserved.to_string(),
        "balances":balances(row),"income":incoming.to_string(),"outflow":outgoing.map(|v|v.to_string()),
        "selected_day_items":items,"selected_items_omitted":count-items.len(),
        "fixed_plan_status":provider,"unassigned_events_excluded":forecast.unassigned.len(),
        "fixed_expenses_through_selection":expenses,"expenses_omitted":expense_count-expenses.len(),
        "basis":"Only this account. Due debts and confirmed fixed schedules when provider is ready. Overdue amounts count today. No unscheduled purchases. First gap is the first negative close on a net outflow day. Never claim missing amounts are covered.",
        "simulation":simulation
    }))
}

fn holding(id: &str, report: Reporting<'_>, span: Span) -> Result<Value, String> {
    let book = finance::holdings_snapshot();
    let security = book
        .securities
        .iter()
        .find(|s| s.id == id)
        .ok_or("holding_unavailable")?;
    let position = book
        .position(security, span.to.0)
        .map_err(|_| "analysis_unavailable")?;
    let result = performance::position_return(&book, security, &position, span.to.0, report);
    let selected = if span.from < span.to {
        book.position(security, span.from.0)
            .ok()
            .and_then(|before| {
                performance::position_return(&book, security, &before, span.from.0, report).lifetime
            })
            .zip(result.lifetime)
            .map(|(a, b)| (i128::from(b) - i128::from(a)).to_string())
    } else {
        None
    };
    Ok(json!({
        "security": security.name,
        "quantity": navi_finance::holdings::format_units(position.quantity),
        "quote_day": position.quote.as_ref().map(|q| q.day),
        "share_adjusted": position.quote_quantity.is_some(),
        "at_cost": position.value.is_none(),
        "total_return": result.lifetime.map(|n| n.to_string()),
        "selected_period_return": selected,
        "fx_component": result.exchange.map(|n| n.to_string()),
        "native": {
            "currency": security.currency(),
            "cost": position.cost.to_string(),
            "realized": position.realized.to_string(),
            "unrealized": position.unrealized().map(|n| n.to_string()),
            "net_dividends": position.dividends.to_string(),
            "fees_already_included": result.fees_native.map(|n| n.to_string())
        },
        "basis": "Dated settlement FX. FX reconciles total return to native gains at closing FX. Fees are included."
    }))
}

fn reconciliation(own: &Account, span: Span) -> Result<Value, String> {
    let entries = finance::transactions_snapshot();
    let checks = finance::checks_snapshot();
    let end = accounts::observation(own, &entries, &checks, span.to.0)?;
    let opening = accounts::observation(own, &entries, &checks, span.from.0)?;
    let delta = opening
        .balance
        .zip(end.balance)
        .map(|(a, b)| (i128::from(b) - i128::from(a)).to_string());
    let latest = if let Some(check) = accounts::checks(own, &checks, span.to.0).first() {
        let actual = accounts::check_amount(check)?;
        let book = accounts::observation(own, &entries, &checks, check.day)?.balance;
        Some(json!({
            "day": check.day,
            "actual": actual.to_string(),
            "now_recomputed_difference": book.map(|n| (i128::from(n) - i128::from(actual)).to_string())
        }))
    } else {
        None
    };
    Ok(json!({
        "account": own,
        "currency": own.currency(),
        "ledger_at_close": end.balance.map(|n| n.to_string()),
        "confirmed_basis": end.checked_day,
        "movement_only": end.checked_day.is_none(),
        "period_change": delta,
        "latest_check": latest,
        "basis": "Debt is positive when owed. Difference is recomputed ledger minus checked balance on the same date."
    }))
}

fn repayment(own: &Account, day: Day) -> Result<Value, String> {
    let entries = finance::transactions_snapshot();
    let checks = finance::checks_snapshot();
    let plans = finance::plans_snapshot();
    let plan = plans.get(own).ok_or("repayment_plan_unavailable")?;
    let due = plan
        .due(own, &entries, &checks, day.0)
        .ok_or("repayment_plan_unavailable")?;
    let funding = plan
        .funding
        .as_ref()
        .filter(|a| !finance::archived_accounts().contains(a));
    let available = funding.and_then(|a| {
        let balance = accounts::observation(a, &entries, &checks, day.0).ok()?;
        balance.checked_day?;
        let reserve = match plans.get(a).map(|p| p.terms) {
            Some(plans::Terms::Reserve { minor }) => minor,
            _ => 0,
        };
        balance.balance?.checked_sub(reserve)
    });
    let payment = due.amounts.map(|p| {
        json!({
            "billed": p.billed.to_string(),
            "paid_or_credited": p.paid.to_string(),
            "remaining_principal": p.principal.to_string(),
            "remaining_interest": p.interest.to_string(),
            "due_within_30_days": p.upcoming.to_string()
        })
    });
    Ok(json!({
        "account": own,
        "currency": own.currency(),
        "estimated": true,
        "due": due.day,
        "statement": due.statement,
        "terms_left": due.installments,
        "payment": payment,
        "preferred_account": funding,
        "checked_funds_after_reserve": available.map(|v| v.to_string())
    }))
}

fn liquidity(report: Reporting<'_>, day: Day) -> Result<Value, String> {
    let entries = finance::transactions_snapshot();
    let checks = finance::checks_snapshot();
    let archived = finance::archived_accounts();
    let cash = plans::liquidity(
        &finance::plans_snapshot(),
        &entries,
        &checks,
        &archived,
        day.0,
        report,
    )
    .ok_or("plan_unavailable")?;
    let checked = navi_finance::assets::balance_dates(&entries, &checks, day.0);
    let missing = finance::active_accounts()
        .into_iter()
        .filter(|a| {
            a.is_settlement_cash(a.currency())
                && !checked.contains_key(a)
                && accounts::observed(a, &entries, &checks, day.0)
        })
        .take(12)
        .collect::<Vec<_>>();
    let commitments = cash
        .items
        .iter()
        .take(12)
        .map(|v| {
            json!({
                "account": v.account,
                "due": v.due,
                "currency": v.account.currency(),
                "native_minor": v.native.map(|n| n.to_string())
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "checked_cash": cash.cash.map(|v| v.to_string()),
        "reserved": cash.reserved.map(|v| v.to_string()),
        "due_within_30_days": cash.upcoming.map(|v| v.to_string()),
        "estimated_available": cash.available.map(|v| v.to_string()),
        "commitments": commitments,
        "unverified_cash_excluded": missing,
        "details_limit": 12
    }))
}

fn drift(dimension: PortfolioDimension, report: Reporting<'_>, day: Day) -> Result<Value, String> {
    use crate::features::metrics::Dimension;
    let d = match dimension {
        PortfolioDimension::Type => Dimension::Type,
        PortfolioDimension::Currency => Dimension::Currency,
        PortfolioDimension::Market => Dimension::Market,
        PortfolioDimension::Member => return Err("invalid_dimension".into()),
    };
    let targets = local(crate::extension_host::allocation_targets::read)?;
    let overview = current::compute_in(
        &finance::transactions_snapshot(),
        &finance::holdings_snapshot(),
        report,
        &finance::checks_snapshot(),
        day.0,
    )?;
    let sources = PriceSources::current();
    let allocation = Allocation::from_values(
        &overview.balances,
        &overview.positions.open,
        report,
        &finance::purposes_snapshot(),
        day.0,
        |id| sources.binding(id),
    )?;
    let slices = match d {
        Dimension::Type => &allocation.by_type,
        Dimension::Market => &allocation.by_market,
        Dimension::Currency => &allocation.by_currency,
    };
    let rows = targets
        .iter()
        .filter(|(bucket, _)| bucket.dimension == d)
        .map(|(bucket, n)| {
            let item = slices.iter().find(|s| s.key.id() == bucket.key);
            let value = item.map_or(0, |s| s.amount_minor);
            let goal = (i128::from(allocation.total_minor) * i128::from(*n) + 500) / 1000;
            json!({
                "key": bucket.key,
                "share_tenths": item.map_or(0, |s| s.share_tenths),
                "target_tenths": n,
                "actual_minor": value.to_string(),
                "delta_minor": (i128::from(value) - goal).to_string()
            })
        })
        .collect::<Vec<_>>();
    if rows.is_empty() {
        return Err("allocation_targets_unavailable".into());
    }
    Ok(json!({
        "positive_assets": allocation.total_minor.to_string(),
        "missing_currencies": allocation.excluded_currencies,
        "basis": "Converted positive assets only. Delta is actual minus target, not an order.",
        "targets": rows
    }))
}
