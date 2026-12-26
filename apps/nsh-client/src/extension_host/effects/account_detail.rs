//! One selected, exact native cash or liability identity. Archived accounts
//! are readable even with a zero balance; activity is never taken from a
//! different account or reconstructed from a model result.
use std::{collections::BTreeMap, sync::Arc};

use crate::{
    features::{
        finance::{ledger as finance, portfolio::account as account_data},
        records::record_labels::transaction_title_for,
    },
    infrastructure::clock,
    shell::{nav::AccountTask, record_actions},
};
use jiff::civil::Date;
use navi_extensions::{
    AccountAction, AccountActivity, AccountBalancePoint, AccountCheck, AccountCheckCorrection,
    AccountDetailResult, AccountOpening, HoldingPeriod, Page, PageRequest, RecordAction, RecordRef,
    RecordType,
};
use navi_finance::{
    account::{Account, AccountPurpose},
    currency::FxRate,
    holdings::Book,
    journal::Transaction,
    repository::{BalanceCheck, opening},
};

fn resolve(id: &str) -> Result<Account, String> {
    Account::parse(id)
        .ok()
        .filter(|account| account.as_str() == id && account.is_cash())
        .filter(|account| finance::accounts_snapshot().contains(account))
        .ok_or_else(|| "This account is no longer available.".into())
}

/// Bound display copies, preserving native Unicode and explicit continuation
/// markers. Opening the native record reveals the complete original receipt.
fn excerpt(text: &str, limit: usize) -> String {
    let mut clean = text.chars().map(|c| {
        if c.is_control() && !matches!(c, '\r' | '\n' | '\t') {
            '\u{fffd}'
        } else {
            c
        }
    });
    let mut value = clean.by_ref().take(limit).collect::<String>();
    if clean.next().is_some() {
        value.pop();
        value.push('…');
    }
    value
}

fn project_page<T, U>(
    request: &PageRequest,
    rows: Vec<T>,
    project: impl FnMut(T) -> Result<U, String>,
) -> Result<Page<U>, String> {
    let page = super::portfolio::page(request, rows, project)?;
    Ok(Page {
        offset: page.offset,
        limit: page.limit,
        total: page.total,
        items: page.items.into_iter().collect::<Result<Vec<_>, _>>()?,
    })
}

fn can_backfill(
    account: &Account,
    archived: bool,
    entries: &[Transaction],
    checks: &[BalanceCheck],
    day: Date,
) -> bool {
    !archived && opening::latest_day(account, entries, checks, day).is_some()
}

struct AccountInputs {
    account: Account,
    plan: Option<navi_finance::plans::Plan>,
    day: Date,
    entries: Arc<Vec<Transaction>>,
    checks: Arc<Vec<BalanceCheck>>,
    rates: Arc<Vec<FxRate>>,
    book: Arc<Book>,
    lang: navi_health::recognition::Lang,
    archived: bool,
    purpose: Option<AccountPurpose>,
}

impl AccountInputs {
    fn capture(id: &str) -> Result<Self, String> {
        let account = resolve(id)?;
        Ok(Self {
            day: clock::today().0,
            entries: finance::transactions_snapshot(),
            checks: finance::checks_snapshot(),
            rates: finance::rates_snapshot(),
            book: finance::holdings_snapshot(),
            lang: crate::i18n::s().lang,
            archived: finance::archived_accounts().contains(&account),
            purpose: finance::account_purpose(&account),
            plan: finance::plans_snapshot()
                .get(&account)
                .cloned()
                .map(|mut p| {
                    p.funding = p
                        .funding
                        .filter(|a| !finance::archived_accounts().contains(a));
                    p
                }),
            account,
        })
    }
}

#[cfg(test)]
pub(super) fn query(
    id: &str,
    period: HoldingPeriod,
    tx_page: &PageRequest,
    check_page: &PageRequest,
) -> Result<AccountDetailResult, String> {
    project(AccountInputs::capture(id)?, period, tx_page, check_page)
}

pub(super) async fn native_query(
    id: &str,
    period: HoldingPeriod,
    tx_page: &PageRequest,
    check_page: &PageRequest,
) -> Result<AccountDetailResult, String> {
    let data = AccountInputs::capture(id)?;
    let (tx_page, check_page) = (*tx_page, *check_page);
    nsh_core::prelude::blocking(move || project(data, period, &tx_page, &check_page))
        .await
        .map_err(|error| error.to_string())?
}

fn project(
    data: AccountInputs,
    period: HoldingPeriod,
    tx_page: &PageRequest,
    check_page: &PageRequest,
) -> Result<AccountDetailResult, String> {
    let AccountInputs {
        account,
        plan,
        day,
        entries,
        checks,
        rates,
        book,
        lang,
        archived,
        purpose: account_purpose,
    } = data;
    let strings = crate::i18n::strings(lang);
    let observation = account_data::observation(&account, &entries, &checks, day)?;
    let trend = if period == HoldingPeriod::Month {
        observation.trend
    } else {
        let series = account_data::balances(&account, &entries, &checks, day, |first| {
            super::portfolio::period_window(period).start(day, first.unwrap_or(day))
        })?;
        super::portfolio::sample_indices(series.len())
            .into_iter()
            .map(|index| series[index])
            .collect()
    };
    let transactions = project_page(
        tx_page,
        account_data::activity(&account, &entries, day),
        |entry| {
            Ok(AccountActivity {
                id: entry.id.clone(),
                day: entry.at.date().to_string(),
                time: format!(
                    "{:02}:{:02}:{:02}",
                    entry.at.hour(),
                    entry.at.minute(),
                    entry.at.second()
                ),
                title: excerpt(&transaction_title_for(entry, &book, strings), 160),
                note: excerpt(&entry.note, 280),
                minor: account_data::amount(entry, &account)?.to_string(),
            })
        },
    )?;
    let linked = entries
        .iter()
        .map(|entry| (entry.id.as_str(), entry))
        .collect::<BTreeMap<_, _>>();
    let check_page = project_page(
        check_page,
        account_data::checks(&account, &checks, day),
        |check| {
            let (status, correction) = match account_data::check_outcome(
                check,
                linked.get(check.id.as_str()).copied(),
                day,
            )? {
                account_data::CheckOutcome::Matched => ("matched", None),
                account_data::CheckOutcome::Unavailable => ("unavailable", None),
                account_data::CheckOutcome::Adjusted { entry, minor } => (
                    "adjusted",
                    Some(AccountCheckCorrection {
                        id: entry.id.clone(),
                        day: entry.at.date().to_string(),
                        minor: minor.to_string(),
                    }),
                ),
            };
            Ok(AccountCheck {
                id: check.id.clone(),
                day: check.day.to_string(),
                checked_at: check.checked_at.to_string(),
                actual_minor: account_data::check_amount(check)?.to_string(),
                status: status.into(),
                correction,
            })
        },
    )?;
    let plan = plan.and_then(|p| match p.terms {
        navi_finance::plans::Terms::Reserve { minor } => {
            Some(navi_extensions::AccountPlan::Reserve {
                minor: minor.to_string(),
            })
        }
        _ => {
            let due = p.due(&account, &entries, &checks, day)?;
            Some(navi_extensions::AccountPlan::Repayment {
                due: due.day.to_string(),
                statement: due.statement.map(|d| d.to_string()),
                installments: due.installments,
                funding: p.funding.map(|a| a.name().to_owned()),
                payment: due.amounts.map(|p| navi_extensions::AccountPayment {
                    billed: p.billed.to_string(),
                    paid: p.paid.to_string(),
                    principal: p.principal.to_string(),
                    interest: p.interest.to_string(),
                }),
            })
        }
    });
    Ok(AccountDetailResult {
        plan,
        day: day.to_string(),
        account: super::portfolio::account_row(
            &account,
            archived,
            account_purpose,
            observation.balance,
            observation.checked_day,
            &rates,
            day,
        ),
        opening: observation.opening.map(|(day, minor)| AccountOpening {
            day: day.to_string(),
            minor: minor.to_string(),
        }),
        change_30d_minor: observation.change_30d.map(|minor| minor.to_string()),
        period,
        trend: trend
            .into_iter()
            .map(|(day, minor)| AccountBalancePoint {
                day: day.to_string(),
                minor: minor.map(|minor| minor.to_string()),
            })
            .collect(),
        can_backfill: can_backfill(&account, archived, &entries, &checks, day),
        transactions,
        checks: check_page,
    })
}

pub(crate) fn action(id: &str, action: &AccountAction) -> Result<(), String> {
    let account = resolve(id)?;
    let day = clock::today().0;
    let archived = finance::archived_accounts().contains(&account);
    let active = || {
        if archived {
            Err("Reactivate this account first.".to_owned())
        } else {
            Ok(())
        }
    };
    let task = |task| {
        crate::shell::presentation::present(crate::shell::presentation::Task::Account {
            id: id.to_owned(),
            task,
        })
    };
    match action {
        AccountAction::CheckBalance {} => {
            active()?;
            task(AccountTask::CheckBalance);
        }
        AccountAction::BackfillOpening {} => {
            if !can_backfill(
                &account,
                archived,
                &finance::transactions_snapshot(),
                &finance::checks_snapshot(),
                day,
            ) {
                return Err("Opening balance is no longer available.".into());
            }
            task(AccountTask::BackfillOpening);
        }
        AccountAction::EditAccount {} => task(AccountTask::EditAccount {
            proposed_name: None,
        }),
        AccountAction::ManagePlan {} => {
            active()?;
            task(AccountTask::ManagePlan);
        }
        AccountAction::PlanReminder {} => {
            active()?;
            if !finance::plans_snapshot().get(&account).is_some_and(|p| {
                matches!(
                    p.terms,
                    navi_finance::plans::Terms::Card { .. }
                        | navi_finance::plans::Terms::Loan { .. }
                )
            }) {
                return Err("No repayment plan for this account".into());
            }
            crate::features::reminders::ui::repayment(account);
        }
        AccountAction::Transfer {} => {
            active()?;
            crate::shell::actions::transfer(Some(account));
        }
        AccountAction::Record {} => {
            active()?;
            crate::shell::actions::record_for_account(account)?;
        }
        AccountAction::OpenTransaction {
            id,
            day: expected_day,
        } => {
            let entries = finance::transactions_snapshot();
            if !entries.iter().any(|entry| {
                entry.id == *id
                    && entry.at.date() <= day
                    && entry.at.date().to_string() == *expected_day
                    && account_data::touches(entry, &account)
            }) {
                return Err("This transaction is no longer part of the account.".into());
            }
            record_actions::perform(
                &RecordRef {
                    kind: RecordType::Transaction,
                    id: id.clone(),
                    day: expected_day.clone(),
                },
                RecordAction::Open,
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_finance::{
        account::defaults,
        journal::{self, Entry, Source},
    };
    use nsh_core::prelude::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    fn entry(id: &str, day: Date, note: String) -> Entry {
        Entry {
            id: id.into(),
            at: day.at(9, 30, 15, 0),
            payee: String::new(),
            note,
            source: Source::Manual,
        }
    }

    #[component]
    fn Probe() -> impl IntoElement {
        crate::infrastructure::database::open().unwrap();
        finance::load().unwrap();
        let today = clock::today().0;
        let first = today.checked_sub(jiff::Span::new().days(31)).unwrap();
        let yesterday = today.yesterday().unwrap();
        let card = Account::parse("负债/USD:Card").unwrap();
        let unused = Account::parse("资产:Inactive empty").unwrap();
        let pending = Account::parse("资产:Pending opening").unwrap();
        for account in [&card, &unused, &pending] {
            finance::create_account(account.clone()).unwrap();
        }
        finance::edit_account(&card, &card, Some(AccountPurpose::Credit)).unwrap();
        finance::set_account_archived(&unused, true).unwrap();
        finance::save(
            journal::opening(entry("initial", first, String::new()), &card, -2000).unwrap(),
        )
        .unwrap();
        let category = defaults::expense("Other").in_currency(card.currency());
        finance::save(
            journal::spend(
                entry("purchase", yesterday, "长".repeat(300)),
                &card,
                &category,
                500,
            )
            .unwrap(),
        )
        .unwrap();
        let adjusted = BalanceCheck {
            id: "adjusted".into(),
            account: card.clone(),
            day: today,
            actual: -2700,
            checked_at: today.at(13, 0, 0, 42),
        };
        finance::confirm_balance(adjusted, -2500).unwrap();
        let matched = BalanceCheck {
            id: "matched".into(),
            account: card.clone(),
            day: today,
            actual: -2700,
            checked_at: today.at(14, 0, 0, 0),
        };
        finance::confirm_balance(matched, -2700).unwrap();
        let page = PageRequest {
            offset: 0,
            limit: 1,
        };
        let detail = query(card.as_str(), HoldingPeriod::Month, &page, &page).unwrap();
        detail.check(&today.to_string()).unwrap();
        assert_eq!(detail.account.balance_minor.as_deref(), Some("2700"));
        assert_eq!(detail.account.purpose.as_deref(), Some("credit"));
        assert_eq!(detail.opening.unwrap().minor, "2000");
        assert_eq!(detail.change_30d_minor.as_deref(), Some("700"));
        assert_eq!(detail.trend[0].minor.as_deref(), Some("2000"));
        assert_eq!(detail.trend[30].minor.as_deref(), Some("2700"));
        for period in [HoldingPeriod::Week, HoldingPeriod::Year, HoldingPeriod::All] {
            let detail = query(card.as_str(), period, &page, &page).unwrap();
            detail.check(&today.to_string()).unwrap();
            assert_eq!(detail.change_30d_minor.as_deref(), Some("700"));
            let first = detail.trend.iter().find_map(|point| point.minor.as_deref());
            assert!(first.is_some());
            if period == HoldingPeriod::All {
                assert_eq!(detail.trend.len(), 32);
                assert_eq!(first, Some("2000"));
            }
        }
        assert!(!detail.can_backfill);
        assert_eq!(detail.transactions.total, 3);
        assert_eq!(detail.transactions.items[0].id, "adjusted");
        assert_eq!(detail.transactions.items[0].minor, "200");
        assert_eq!(detail.checks.total, 2);
        assert_eq!(detail.checks.items[0].status, "matched");
        assert!(detail.checks.items[0].correction.is_none());
        let next = PageRequest {
            offset: 1,
            limit: 1,
        };
        let detail = query(card.as_str(), HoldingPeriod::Month, &next, &next).unwrap();
        detail.check(&today.to_string()).unwrap();
        assert_eq!(detail.transactions.items[0].id, "purchase");
        assert_eq!(detail.transactions.items[0].note.chars().count(), 280);
        assert!(detail.transactions.items[0].note.ends_with('…'));
        assert_eq!(detail.checks.items[0].status, "adjusted");
        assert_eq!(
            detail.checks.items[0].correction.as_ref().unwrap().minor,
            "200"
        );
        assert!(resolve(unused.as_str()).is_ok());
        let empty = query(unused.as_str(), HoldingPeriod::Month, &page, &page).unwrap();
        empty.check(&today.to_string()).unwrap();
        assert!(empty.account.archived);
        assert!(empty.account.balance_minor.is_none());
        assert!(empty.trend.iter().all(|point| point.minor.is_none()));
        assert!(!empty.can_backfill);
        assert!(
            query(pending.as_str(), HoldingPeriod::Month, &page, &page)
                .unwrap()
                .can_backfill
        );
        assert!(action(unused.as_str(), &AccountAction::CheckBalance {}).is_err());
        assert!(action(card.as_str(), &AccountAction::BackfillOpening {}).is_err());
        assert!(
            action(
                pending.as_str(),
                &AccountAction::OpenTransaction {
                    id: "purchase".into(),
                    day: yesterday.to_string()
                }
            )
            .is_err()
        );
        text("Account projection checked")
    }

    #[test]
    fn native_account_projection_preserves_paginated_observations_and_receipts() {
        let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
        app.wait_for("Account projection checked").unwrap();
    }

    #[test]
    fn exact_changes_keep_leading_unknown_days_and_ignore_future_observations() {
        use jiff::civil::date;
        let today = date(2026, 12, 6);
        let a = Account::parse("资产:Cash").unwrap();
        let first = today.checked_sub(jiff::Span::new().days(30)).unwrap();
        let entries = [journal::opening(
            entry("future", today.tomorrow().unwrap(), String::new()),
            &a,
            100,
        )
        .unwrap()];
        let unknown = account_data::observation(&a, &entries, &[], today).unwrap();
        assert_eq!(unknown.balance, None);
        assert_eq!(unknown.opening, None);
        let checked = BalanceCheck {
            id: "zero".into(),
            account: a.clone(),
            day: today.yesterday().unwrap(),
            actual: 0,
            checked_at: today.at(12, 0, 0, 0),
        };
        let zero = account_data::observation(&a, &entries, &[checked], today).unwrap();
        assert_eq!(zero.trend[28].1, None);
        assert_eq!(zero.trend[29].1, Some(0));
        assert_eq!(zero.balance, Some(0));
        assert_eq!(zero.change_30d, None);
        let start = journal::opening(entry("start", first, String::new()), &a, -i64::MAX).unwrap();
        let large = journal::opening(entry("large", today, String::new()), &a, i64::MAX).unwrap();
        let ending = journal::opening(entry("ending", today, String::new()), &a, i64::MAX).unwrap();
        let observed = account_data::observation(&a, &[start, large, ending], &[], today).unwrap();
        assert_eq!(observed.balance, Some(i64::MAX));
        assert_eq!(observed.change_30d, Some(i128::from(i64::MAX) * 2));
    }
}
