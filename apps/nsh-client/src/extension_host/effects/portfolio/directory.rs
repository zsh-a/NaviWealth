//! Paginate the objects behind a slice or warning, not just the first overview page.
use super::*;
use crate::features::finance::portfolio::allocation::{SliceKey, TypeBucket};
use navi_extensions::{
    AllocationGroup, AssetDirectoryResult, AssetDirectoryRow as Row, AssetFilter, AssetIssue,
    AssetKind, PortfolioDimension,
};

pub(in crate::extension_host::effects) async fn directory(
    currency: Currency,
    filter: &AssetFilter,
    request: &PageRequest,
) -> Result<AssetDirectoryResult, String> {
    let data = CurrentInputs::capture(currency);
    let prepared = resolve(&data).await?;
    project(&data, &prepared, filter, request)
}

fn project(
    data: &CurrentInputs,
    prepared: &PreparedPortfolio,
    filter: &AssetFilter,
    request: &PageRequest,
) -> Result<AssetDirectoryResult, String> {
    let sources = PriceSources::current();
    let (allocation, rows) = match filter {
        AssetFilter::Allocation { investments, group } => {
            let allocation = data.allocation(prepared, &sources, *investments)?;
            let rows = group
                .as_ref()
                .map(|g| members(&allocation, g, data.unit))
                .unwrap_or_default();
            (Some(project_allocation(&allocation)?), rows)
        }
        AssetFilter::Commitments {} => (
            None,
            prepared
                .liquidity
                .iter()
                .flat_map(|p| &p.items)
                .map(|row| Row {
                    kind: AssetKind::Account,
                    id: row.account.to_string(),
                    name: row.account.name().into(),
                    currency: row.account.currency().to_string(),
                    minor: row.native.map(|v| v.to_string()),
                    day: row.due.map(|d| d.to_string()),
                    issue: Some(if row.native.is_none() {
                        AssetIssue::Unknown
                    } else if row.due.is_none() {
                        AssetIssue::Reserve
                    } else {
                        AssetIssue::Repayment
                    }),
                })
                .collect(),
        ),
        AssetFilter::Checks {} => (None, accounts_and_holdings(data, prepared, &sources, None)),
        AssetFilter::Search { term } => (
            None,
            accounts_and_holdings(data, prepared, &sources, Some(&term.to_lowercase())),
        ),
    };
    Ok(AssetDirectoryResult {
        day: data.day.to_string(),
        currency: data.unit.to_string(),
        allocation,
        page: page(request, rows, |row| row)?,
    })
}

fn members(values: &Allocation, group: &AllocationGroup, unit: Currency) -> Vec<Row> {
    values
        .members
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let matches = match group.dimension {
                PortfolioDimension::Type => group.key == SliceKey::Type(m.bucket).id(),
                PortfolioDimension::Market => group.key == m.market,
                PortfolioDimension::Currency => group.key == m.currency.code(),
                PortfolioDimension::Member => values
                    .by_member
                    .get(i.min(values.by_member.len() - 1))
                    .is_some_and(|slice| slice.key.id() == group.key),
            };
            matches.then(|| Row {
                kind: if m.bucket == TypeBucket::Holdings {
                    AssetKind::Holding
                } else {
                    AssetKind::Account
                },
                id: m.id.clone(),
                name: m.name.clone(),
                currency: unit.to_string(),
                minor: Some(m.minor.to_string()),
                day: None,
                issue: None,
            })
        })
        .collect()
}

/// A search includes inactive accounts, closed positions and watchlist entries.
/// The checks view only includes facts affecting today's displayed portfolio.
fn accounts_and_holdings(
    data: &CurrentInputs,
    prepared: &PreparedPortfolio,
    sources: &PriceSources,
    search: Option<&str>,
) -> Vec<Row> {
    let checks = search.is_none();
    let matches = |text: &str| search.is_none_or(|term| text.to_lowercase().contains(term));
    let overview = &prepared.overview;
    let mut rows = vec![];
    if checks {
        for (code, date) in &prepared.stale_rates {
            rows.push(Row {
                kind: AssetKind::Rate,
                id: code.to_string(),
                name: code.to_string(),
                currency: code.to_string(),
                minor: None,
                day: Some(date.to_string()),
                issue: Some(AssetIssue::EarlierRate),
            });
        }
        for currency in overview.excluded.keys() {
            rows.push(Row {
                kind: AssetKind::Rate,
                id: currency.to_string(),
                name: currency.to_string(),
                currency: currency.to_string(),
                minor: None,
                day: None,
                issue: Some(AssetIssue::MissingRate),
            });
        }
    }
    for account in data.accounts.iter().filter(|a| a.is_cash()) {
        if !matches(account.as_str()) {
            continue;
        }
        let checked = prepared.checked.get(account);
        let amount = overview
            .balances
            .get(account)
            .copied()
            .or_else(|| checked.map(|_| 0));
        let movement = checked.is_none() && amount.is_some();
        if checks
            && (!movement
                || !current::displayed_account(account, &data.archived, &overview.balances))
        {
            continue;
        }
        rows.push(Row {
            kind: AssetKind::Account,
            id: account.to_string(),
            name: account.name().to_owned(),
            currency: account.currency().to_string(),
            minor: amount.map(|v| assets::displayed(account, v).to_string()),
            day: None,
            issue: if movement {
                Some(AssetIssue::Movement)
            } else if data.archived.contains(account) {
                Some(AssetIssue::Archived)
            } else if amount.is_none() {
                Some(AssetIssue::Unknown)
            } else {
                None
            },
        });
    }
    let watched = if checks {
        Vec::new()
    } else {
        catalog::watched()
    };
    let open: BTreeMap<_, _> = overview
        .positions
        .open
        .iter()
        .map(|(s, p)| (&s.id, p))
        .collect();
    for sec in &data.book.securities {
        let binding = sources.binding(&sec.id);
        if !matches(&sec.name) && !binding.is_some_and(|b| matches(&b.symbol)) {
            continue;
        }
        let (amount, day, issue) = if let Some(p) = open.get(&sec.id) {
            let issue = match &p.quote {
                None => Some(AssetIssue::Unpriced),
                Some(q) if sources.is_earlier(q, sec.currency()) => Some(AssetIssue::Earlier),
                _ if checks => continue,
                _ => None,
            };
            (
                Some(p.value.unwrap_or(p.cost).to_string()),
                p.quote.as_ref().map(|q| q.day.to_string()),
                issue,
            )
        } else if checks {
            continue;
        } else if watched.contains(&sec.id) {
            (None, None, Some(AssetIssue::Watch))
        } else if data
            .book
            .trades
            .iter()
            .any(|t| t.security == sec.id && t.at.date() <= data.day)
        {
            (None, None, Some(AssetIssue::Closed))
        } else {
            continue;
        };
        let name = binding
            .filter(|b| b.market == "us_stock")
            .map_or(&sec.name, |b| &b.symbol);
        rows.push(Row {
            kind: AssetKind::Holding,
            id: sec.id.clone(),
            name: name.clone(),
            currency: sec.currency().to_string(),
            minor: amount,
            day,
            issue,
        });
    }
    rows
}
