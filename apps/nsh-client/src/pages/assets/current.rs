//! The headline and FX drill-down consume the same reactive valuation. Labels
//! are recomputed with the underlying balances, positions, dated rates and day.
use super::*;
use navi_finance::currency::Currency;
use std::{collections::BTreeMap, rc::Rc};

#[derive(Default, PartialEq)]
pub(crate) struct Excluded {
    pub cash: Vec<String>,
    pub debt: Vec<String>,
    pub holdings: Vec<String>,
}

impl Excluded {
    pub fn count(&self) -> usize {
        self.cash.len() + self.debt.len() + self.holdings.len()
    }

    pub fn groups(&self) -> impl Iterator<Item = (&'static str, &[String])> {
        [
            (s().cash_accounts, self.cash.as_slice()),
            (s().debt_accounts, self.debt.as_slice()),
            (s().holdings, self.holdings.as_slice()),
        ]
        .into_iter()
        .filter(|(_, names)| !names.is_empty())
    }
}

#[derive(Default, PartialEq, Clone)]
pub(crate) struct GroupSubtotal {
    pub cny_total: i64,
    pub has_included: bool,
    pub excluded_currencies: Vec<Currency>,
}

impl GroupSubtotal {
    pub fn display(&self) -> Option<String> {
        if !self.has_included {
            return None;
        }
        let amount = crate::ui::currency::format(self.cny_total, Currency::CNY);
        if self.excluded_currencies.is_empty() {
            Some(amount)
        } else {
            let codes = self
                .excluded_currencies
                .iter()
                .map(|c| c.code())
                .collect::<Vec<_>>()
                .join("/");
            Some(format!(
                "{amount} · {} {codes}",
                crate::i18n::catalog::copy("excl.", "不含")
            ))
        }
    }
}

#[derive(PartialEq)]
pub(crate) struct Overview {
    pub net: assets::Snapshot,
    pub balances: BTreeMap<Account, i64>,
    pub excluded: BTreeMap<Currency, Excluded>,
    pub cash_subtotal: GroupSubtotal,
    pub holdings_subtotal: GroupSubtotal,
    pub debt_subtotal: GroupSubtotal,
    pub has_open_holdings: bool,
    pub has_included_holdings: bool,
    pub at_cost: Vec<(String, String)>,
}

fn summarize_group(
    by_currency: &BTreeMap<Currency, i128>,
    rates: &[navi_finance::currency::FxRate],
    day: jiff::civil::Date,
    has_entries: bool,
) -> Option<GroupSubtotal> {
    let mut cny_total = 0_i128;
    let mut has_included = false;
    let mut excluded_currencies = Vec::new();
    for (&currency, &native) in by_currency {
        if native == 0 {
            continue;
        }
        let Some(rate) = navi_finance::currency::rate_in(rates, currency, day) else {
            excluded_currencies.push(currency);
            continue;
        };
        let converted =
            navi_finance::currency::convert_to_cny(i64::try_from(native).ok()?, rate.rate).ok()?;
        cny_total += i128::from(converted);
        has_included = true;
    }
    if !has_included && has_entries && excluded_currencies.is_empty() {
        has_included = true;
    }
    Some(GroupSubtotal {
        cny_total: i64::try_from(cny_total).ok()?,
        has_included,
        excluded_currencies,
    })
}

pub(crate) fn provide() {
    provide_context(computed(|| {
        let entries = finance::transactions_snapshot();
        let book = finance::holdings_snapshot();
        let rates = finance::rates_snapshot();
        let checks = finance::checks_snapshot();
        let day = clock::today().0;
        let valued = book.overview_with_rates(&entries, day, &rates).ok()?;
        let balances = journal::balances(entries.iter().filter(|t| t.at.date() <= day));
        let mut excluded: BTreeMap<_, _> = valued
            .missing
            .into_iter()
            .map(|c| (c, Excluded::default()))
            .collect();
        let mut cash_by_currency: BTreeMap<Currency, i128> = BTreeMap::new();
        let mut debt_by_currency: BTreeMap<Currency, i128> = BTreeMap::new();
        let mut has_cash_entries = false;
        let mut has_debt_entries = false;
        for (account, &value) in &balances {
            if !account.is_cash() {
                continue;
            }
            match account.kind() {
                AccountKind::Assets => {
                    has_cash_entries = true;
                    *cash_by_currency.entry(account.currency()).or_default() += i128::from(value);
                }
                AccountKind::Liabilities => {
                    has_debt_entries = true;
                    *debt_by_currency.entry(account.currency()).or_default() -= i128::from(value);
                }
                _ => {}
            }
            if value != 0
                && let Some(group) = excluded.get_mut(&account.currency())
            {
                let names = if account.kind() == AccountKind::Liabilities {
                    &mut group.debt
                } else {
                    &mut group.cash
                };
                names.push(account.name().to_owned());
            }
        }
        for check in checks.iter() {
            if check.account.is_cash() {
                match check.account.kind() {
                    AccountKind::Assets => has_cash_entries = true,
                    AccountKind::Liabilities => has_debt_entries = true,
                    _ => {}
                }
            }
        }
        let mut holdings_by_currency: BTreeMap<Currency, i128> = BTreeMap::new();
        let mut overview = Overview {
            net: valued.snapshot,
            balances,
            excluded,
            cash_subtotal: GroupSubtotal::default(),
            holdings_subtotal: GroupSubtotal::default(),
            debt_subtotal: GroupSubtotal::default(),
            has_open_holdings: false,
            has_included_holdings: false,
            at_cost: Vec::new(),
        };
        for security in &book.securities {
            let position = book.position(security, day).ok()?;
            if position.quantity == 0 {
                continue;
            }
            overview.has_open_holdings = true;
            *holdings_by_currency.entry(security.currency()).or_default() +=
                i128::from(position.value.unwrap_or(position.cost));
            if let Some(group) = overview.excluded.get_mut(&security.currency()) {
                group.holdings.push(security.name.clone());
            } else {
                overview.has_included_holdings = true;
                if position.value.is_none() {
                    overview
                        .at_cost
                        .push((security.id.clone(), security.name.clone()));
                }
            }
        }
        overview.cash_subtotal = summarize_group(&cash_by_currency, &rates, day, has_cash_entries)?;
        overview.debt_subtotal = summarize_group(&debt_by_currency, &rates, day, has_debt_entries)?;
        overview.holdings_subtotal = summarize_group(
            &holdings_by_currency,
            &rates,
            day,
            overview.has_open_holdings,
        )?;
        Some(Rc::new(overview))
    }));
}

pub(crate) fn get() -> Option<Rc<Overview>> {
    use_context::<Memo<Option<Rc<Overview>>>>()
        .expect("app provides the current valuation")
        .get()
}
