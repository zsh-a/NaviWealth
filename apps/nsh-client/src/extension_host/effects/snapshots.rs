//! Read-only projections of captured valuation inputs. Later ledger, price
//! and FX changes are deliberately absent from this capability.
use super::portfolio::{page, period_window, sample_indices};
#[cfg(test)]
use crate::features::finance::valuation as observations;
use crate::infrastructure::clock;
use jiff::civil::Date;
use navi_extensions::{
    AssetRange, HoldingPeriod, Page, PageRequest, SnapshotBalance, SnapshotDelta,
    SnapshotDetailResult, SnapshotDiffResult, SnapshotField, SnapshotGap, SnapshotHistoryResult,
    SnapshotHolding, SnapshotPoint, SnapshotRate, SnapshotSummary,
};
use navi_finance::{account::AccountKind, currency::Currency, history::ArchivePage, valuation};
use std::collections::BTreeMap;

fn currencies(missing: &[Currency]) -> Vec<String> {
    missing.iter().map(ToString::to_string).collect()
}

fn summary(row: valuation::Summary) -> SnapshotSummary {
    SnapshotSummary {
        id: row.id.to_string(),
        day: row.day.to_string(),
        captured_at: row.captured_at.to_string(),
        net_minor: row.net.to_string(),
        missing_currencies: currencies(&row.missing),
    }
}

fn point((day, net): (Date, i64)) -> SnapshotPoint {
    SnapshotPoint {
        day: day.to_string(),
        net_minor: net.to_string(),
    }
}

fn archive_page<T, U>(
    request: &PageRequest,
    data: ArchivePage<T>,
    project: impl FnMut(T) -> U,
) -> Page<U> {
    Page {
        offset: request.offset,
        limit: request.limit,
        total: data.total,
        items: data.items.into_iter().map(project).collect(),
    }
}

#[cfg(test)]
pub(super) fn history(
    period: HoldingPeriod,
    request: &PageRequest,
    gaps_request: &PageRequest,
) -> Result<SnapshotHistoryResult, String> {
    crate::infrastructure::database::with(|c| {
        history_for(c, clock::today().0, period, None, request, gaps_request)
    })
    .ok_or("database unavailable")?
}

pub(super) async fn native_history(
    period: HoldingPeriod,
    request: PageRequest,
    gaps: PageRequest,
    range: Option<AssetRange>,
) -> Result<SnapshotHistoryResult, String> {
    let day = clock::today().0;
    crate::infrastructure::database::read(move |c| {
        history_for(c, day, period, range, &request, &gaps)
    })
    .await
}

fn history_for(
    c: &rusqlite::Connection,
    day: Date,
    period: HoldingPeriod,
    range: Option<AssetRange>,
    request: &PageRequest,
    gaps_request: &PageRequest,
) -> Result<SnapshotHistoryResult, String> {
    request.check()?;
    gaps_request.check()?;
    let window = period_window(period);
    let dates = range.as_ref().map(|r| r.dates(day)).transpose()?;
    let to = dates.map_or(day, |(_, end)| end);
    let (from, daily, records, gaps) = (|| -> Result<_, valuation::Error> {
        let first = valuation::earliest_recorded_day(c, day)?.unwrap_or(day);
        let from = dates.map_or_else(|| window.start(day, first), |(start, _)| start);
        Ok((
            from,
            valuation::recorded_trend_between(c, from, to)?,
            valuation::summary_page(c, from, to, request.offset, u32::from(request.limit))?,
            valuation::missing_day_page(
                c,
                from,
                to,
                gaps_request.offset,
                u32::from(gaps_request.limit),
            )?,
        ))
    })()
    .map_err(|error| error.to_string())?;
    let complete: Vec<_> = daily
        .iter()
        .filter_map(|&(day, value)| value.map(|value| (day, value)))
        .collect();
    let baseline = window
        .baseline(&daily)
        .and_then(|(day, value)| value.map(|value| (day, value)));
    let latest = complete.last().copied();
    let change_minor = baseline
        .zip(latest)
        .and_then(|((_, start), (_, end))| end.checked_sub(start))
        .map(|value| value.to_string());
    Ok(SnapshotHistoryResult {
        range,
        day: day.to_string(),
        period,
        from: from.to_string(),
        to: to.to_string(),
        days: u32::try_from(daily.len()).map_err(|_| "snapshot day count is too large")?,
        trend: sample_indices(complete.len())
            .into_iter()
            .map(|index| point(complete[index]))
            .collect(),
        baseline: baseline.map(point),
        latest: latest.map(point),
        change_minor,
        page: archive_page(request, records, summary),
        gaps: archive_page(gaps_request, gaps, |gap| SnapshotGap {
            day: gap.day.to_string(),
            missing_currencies: currencies(&gap.missing),
        }),
    })
}

// Compare exact captured IDs. A correction or a renamed security cannot
// change the two sides after the owner has selected them.
pub(super) async fn diff(
    before: &str,
    after: &str,
    request: PageRequest,
) -> Result<SnapshotDiffResult, String> {
    let first = before.parse::<i64>().map_err(|_| "Invalid snapshot")?;
    let last = after.parse::<i64>().map_err(|_| "Invalid snapshot")?;
    let today = clock::today().0;
    crate::infrastructure::database::read(move |c| diff_for(c, first, last, today, &request)).await
}

fn diff_for(
    c: &rusqlite::Connection,
    first: i64,
    last: i64,
    today: Date,
    request: &PageRequest,
) -> Result<SnapshotDiffResult, String> {
    let load = |id| valuation::detail(c, id).map_err(|err| err.to_string());
    let before = load(first)?;
    let after = load(last)?;
    if (before.body.day, before.body.captured_at, first)
        >= (after.body.day, after.body.captured_at, last)
        || after.body.day > today
        || first == last
    {
        return Err("Select two snapshots in date order".into());
    }
    // Account paths identify transactions and carry their side and unit.
    // Use the security ID, not its current or former display name.
    let mut changes = BTreeMap::new();
    for (i, body) in [&before.body, &after.body].into_iter().enumerate() {
        let mut insert =
            |id: &str, field: SnapshotField, name: &str, currency: Currency, minor: Option<i64>| {
                let row = changes
                    .entry((id.to_owned(), field))
                    .or_insert_with(|| SnapshotDelta {
                        field,
                        name: name.to_owned(),
                        currency: currency.to_string(),
                        before: None,
                        after: None,
                    });
                if i == 0 {
                    row.before = minor.map(|v| v.to_string());
                } else {
                    row.after = minor.map(|v| v.to_string());
                    row.name = name.to_owned();
                }
            };
        for b in body.balances.iter().filter(|b| b.account.is_cash()) {
            let a = &b.account;
            let (field, amount) = if a.kind() == AccountKind::Liabilities {
                (
                    SnapshotField::Debt,
                    b.native
                        .checked_neg()
                        .ok_or("debt exceeds native amount range")?,
                )
            } else {
                (SnapshotField::Balance, b.native)
            };
            insert(a.as_str(), field, a.name(), a.currency(), Some(amount));
        }
        let securities: BTreeMap<_, _> = body.securities.iter().map(|s| (&s.id, s)).collect();
        for h in &body.holdings {
            let sec = securities[&h.security];
            for (field, value) in [
                (SnapshotField::Quantity, Some(h.quantity)),
                (SnapshotField::Price, h.price),
                (SnapshotField::Value, Some(h.value)),
                (SnapshotField::Cost, Some(h.cost)),
            ] {
                insert(&sec.id, field, &sec.name, sec.currency(), value);
            }
        }
        for fx in &body.rates {
            insert(
                fx.currency.code(),
                SnapshotField::Rate,
                fx.currency.code(),
                fx.currency,
                Some(fx.rate),
            );
        }
    }
    let changed = changes
        .into_values()
        .filter(|row| row.before != row.after)
        .collect();
    Ok(SnapshotDiffResult {
        before: summary(before.summary()),
        after: summary(after.summary()),
        page: page(request, changed, |row| row)?,
    })
}

#[cfg(test)]
pub(super) fn detail(
    id: &str,
    balances: &PageRequest,
    holdings: &PageRequest,
) -> Result<SnapshotDetailResult, String> {
    crate::infrastructure::database::with(|c| {
        detail_for(c, clock::today().0, id, balances, holdings)
    })
    .ok_or("database unavailable")?
}

pub(super) async fn native_detail(
    id: String,
    balances: PageRequest,
    holdings: PageRequest,
) -> Result<SnapshotDetailResult, String> {
    let day = clock::today().0;
    crate::infrastructure::database::read(move |c| detail_for(c, day, &id, &balances, &holdings))
        .await
}

fn detail_for(
    c: &rusqlite::Connection,
    today: Date,
    id: &str,
    balances: &PageRequest,
    holdings: &PageRequest,
) -> Result<SnapshotDetailResult, String> {
    balances.check()?;
    holdings.check()?;
    let key = id.parse::<i64>().map_err(|_| "Invalid snapshot id.")?;
    if key <= 0 || key.to_string() != id {
        return Err("Invalid snapshot id.".into());
    }
    let record = valuation::detail(c, key).map_err(|error| error.to_string())?;
    if record.body.day > today {
        return Err("This snapshot is outside the current date.".into());
    }
    let summary = summary(record.summary());
    let body = record.body;
    let securities: BTreeMap<_, _> = body
        .securities
        .iter()
        .map(|security| (security.id.as_str(), security))
        .collect();
    Ok(SnapshotDetailResult {
        summary,
        assets_minor: body.assets.to_string(),
        debt_minor: body.debt.to_string(),
        balances: page(
            balances,
            body.balances
                .iter()
                .filter(|balance| balance.account.is_cash())
                .collect(),
            |balance| SnapshotBalance {
                name: balance.account.name().to_owned(),
                currency: balance.account.currency().to_string(),
                kind: if balance.account.kind() == AccountKind::Liabilities {
                    "debt"
                } else {
                    "cash"
                }
                .into(),
                native_minor: balance.native.to_string(),
            },
        )?,
        holdings: page(holdings, body.holdings.iter().collect(), |holding| {
            // valuation::detail validates the body by deriving its holdings
            // from these very securities, not the mutable live catalog.
            let security = securities[holding.security.as_str()];
            SnapshotHolding {
                id: holding.security.clone(),
                name: security.name.clone(),
                currency: security.currency().to_string(),
                quantity_scaled: holding.quantity.to_string(),
                cost_minor: holding.cost.to_string(),
                value_minor: holding.value.to_string(),
                price_scaled: holding.price.map(|price| price.to_string()),
                price_day: holding.price_day.map(|day| day.to_string()),
                source: holding.source.clone(),
            }
        })?,
        rates: body
            .rates
            .into_iter()
            .map(|rate| SnapshotRate {
                currency: rate.currency.to_string(),
                day: rate.day.to_string(),
                rate_scaled: rate.rate.to_string(),
                source: rate.source,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::{Span, Timestamp, tz::TimeZone};
    use navi_finance::{
        account::Account,
        currency::{self, FxRate},
        holdings::{self, Kind, Quote, Security, Trade, store},
        journal::{self, Entry, Source},
        repository,
    };
    use nsh_core::prelude::*;
    use nsh_engine::{EngineConfig, Root};
    use nsh_testing::Headless;

    fn noon(day: Date) -> Timestamp {
        day.at(12, 0, 0, 0)
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap()
            .timestamp()
    }

    fn opening(c: &rusqlite::Connection, id: &str, account: &Account, day: Date, amount: i64) {
        repository::save(
            c,
            &journal::opening(
                Entry {
                    id: id.into(),
                    at: day.at(9, 0, 0, 0),
                    payee: String::new(),
                    note: String::new(),
                    source: Source::Manual,
                },
                account,
                amount,
            )
            .unwrap(),
        )
        .unwrap();
    }

    #[component]
    fn Probe() -> impl IntoElement {
        crate::infrastructure::database::open().unwrap();
        let today = clock::today().0;
        let first_day = today.checked_sub(Span::new().days(101)).unwrap();
        let first_complete = first_day.tomorrow().unwrap();
        let bank = Account::parse("资产:Original bank").unwrap();
        let foreign = Account::parse("资产/USD:Dollar cash").unwrap();
        let debt = Account::parse("负债/USD:Dollar debt").unwrap();
        let fund = Security::new_in("fund", "Original fund", Currency::USD).unwrap();
        let (partial_id, complete_id) = observations::read(|c| {
            opening(c, "base", &bank, first_day, 10_000);
            opening(c, "foreign", &foreign, first_day, 1_000);
            opening(c, "debt", &debt, first_day, -200);
            store::add_trade(
                c,
                Some(&fund),
                &Trade {
                    id: "buy-fund".into(),
                    security: fund.id.clone(),
                    at: first_day.at(10, 0, 0, 0),
                    kind: Kind::Opening,
                    quantity: 2 * holdings::SCALE,
                    price: 2 * holdings::SCALE,
                    amount: 0,
                    fee: 0,
                    cash: None,
                },
                first_day,
            )
            .unwrap();
            let partial = valuation::record_current(c, first_day, noon(first_day))?;
            currency::save_rate(
                c,
                &FxRate {
                    currency: Currency::USD,
                    day: first_complete,
                    rate: 7_000_000,
                    source: "manual".into(),
                },
            )
            .unwrap();
            store::set_quote(
                c,
                &Quote {
                    security: fund.id.clone(),
                    day: first_complete,
                    price: 3 * holdings::SCALE,
                },
                first_complete,
            )
            .unwrap();
            let complete = valuation::record_current(c, first_complete, noon(first_complete))?;
            for ago in (1..100).rev() {
                let day = today.checked_sub(Span::new().days(ago)).unwrap();
                valuation::record_current(c, day, noon(day))?;
            }
            Ok((partial.id.to_string(), complete.id.to_string()))
        })
        .unwrap();
        // Capturing today changes the observed revision once, whereas
        // recalculation/read and another foreground capture do not.
        let old_revision = observations::revision();
        observations::capture().unwrap();
        assert_ne!(old_revision, observations::revision());
        let revision = observations::revision();
        observations::capture().unwrap();
        assert_eq!(revision, observations::revision());
        let first_page = PageRequest {
            offset: 0,
            limit: 2,
        };
        let all = history(HoldingPeriod::All, &first_page, &first_page).unwrap();
        all.check(&today.to_string()).unwrap();
        assert_eq!(all.from, first_day.to_string());
        assert_eq!(all.days, 102);
        assert_eq!(all.page.total, 102);
        assert_eq!(all.gaps.total, 1);
        assert_eq!(all.gaps.items[0].day, first_day.to_string());
        assert_eq!(all.gaps.items[0].missing_currencies, ["USD"]);
        assert_eq!(all.trend.len(), 90);
        assert_eq!(all.trend[0].day, first_complete.to_string());
        assert_eq!(all.trend.last().unwrap().day, today.to_string());
        assert!(all.baseline.is_none() && all.change_minor.is_none());
        let ytd = history(HoldingPeriod::YearToDate, &first_page, &first_page).unwrap();
        ytd.check(&today.to_string()).unwrap();
        assert_eq!(
            ytd.baseline.as_ref().unwrap().day,
            first_complete.to_string()
        );
        assert_eq!(ytd.change_minor.as_deref(), Some("0"));
        let older = history(
            HoldingPeriod::All,
            &PageRequest {
                offset: 100,
                limit: 2,
            },
            &PageRequest {
                offset: 1,
                limit: 2,
            },
        )
        .unwrap();
        assert_eq!(older.page.items[0].id, complete_id);
        assert_eq!(older.page.items[1].id, partial_id);
        assert_eq!(older.page.items[1].net_minor, "10000");
        assert!(older.gaps.items.is_empty());
        observations::read(|c| {
            let range = AssetRange {
                from: first_complete.to_string(),
                to: first_complete.to_string(),
            };
            let one = history_for(
                c,
                today,
                HoldingPeriod::All,
                Some(range),
                &first_page,
                &first_page,
            )
            .unwrap();
            one.check(&today.to_string()).unwrap();
            assert_eq!(one.page.total, 1);
            assert_eq!(one.page.items[0].id, complete_id);
            let a = partial_id.parse().unwrap();
            let b = complete_id.parse().unwrap();
            let diff = diff_for(
                c,
                a,
                b,
                today,
                &PageRequest {
                    offset: 0,
                    limit: 8,
                },
            )
            .unwrap();
            assert!(
                diff.page
                    .items
                    .iter()
                    .any(|v| v.field == SnapshotField::Rate
                        && v.before.is_none()
                        && v.after.as_deref() == Some("7000000"))
            );
            assert!(
                diff.page
                    .items
                    .iter()
                    .any(|v| v.field == SnapshotField::Price
                        && v.after.as_deref() == Some("3000000"))
            );
            assert!(
                diff.page
                    .items
                    .iter()
                    .any(|v| v.field == SnapshotField::Value
                        && v.before.as_deref() == Some("400")
                        && v.after.as_deref() == Some("600"))
            );
            assert!(diff_for(c, b, a, today, &first_page).is_err());
            assert!(diff_for(c, b, b, today, &first_page).is_err());
            Ok(())
        })
        .unwrap();
        let week = history(HoldingPeriod::Week, &first_page, &first_page).unwrap();
        assert_eq!(week.days, 8);
        assert_eq!(week.gaps.total, 0);

        observations::read(|c| {
            // Later renames, rates and prices must not change a saved view.
            let tx = c.unchecked_transaction().unwrap();
            repository::rename_account(&tx, &bank, &Account::parse("资产:Renamed bank").unwrap())
                .unwrap();
            tx.commit().unwrap();
            store::rename_security(c, &fund.id, "Renamed fund").unwrap();
            currency::save_rate(
                c,
                &FxRate {
                    currency: Currency::USD,
                    day: today,
                    rate: 8_000_000,
                    source: "manual".into(),
                },
            )
            .unwrap();
            let tomorrow = today.tomorrow().unwrap();
            let future = valuation::record_current(c, tomorrow, noon(tomorrow))?;
            Ok(future.id.to_string())
        })
        .map(|future| assert!(detail(&future, &first_page, &first_page).is_err()))
        .unwrap();
        let saved = detail(&complete_id, &first_page, &first_page).unwrap();
        saved.check(&today.to_string()).unwrap();
        assert_eq!(saved.summary.net_minor, "19800");
        assert_eq!(saved.assets_minor, "21200");
        assert_eq!(saved.debt_minor, "1400");
        assert_eq!(saved.balances.total, 3);
        assert_eq!(saved.holdings.total, 1);
        let hold = &saved.holdings.items[0];
        assert_eq!(hold.name, "Original fund");
        assert_eq!(hold.quantity_scaled, "2000000");
        assert_eq!(hold.price_scaled.as_deref(), Some("3000000"));
        assert_eq!(hold.value_minor, "600");
        assert_eq!(hold.source, "manual");
        assert_eq!(
            saved
                .rates
                .iter()
                .find(|r| r.currency == "USD")
                .unwrap()
                .rate_scaled,
            "7000000"
        );
        let tail = detail(
            &complete_id,
            &PageRequest {
                offset: 2,
                limit: 2,
            },
            &first_page,
        )
        .unwrap();
        let accounts: Vec<_> = saved
            .balances
            .items
            .iter()
            .chain(&tail.balances.items)
            .collect();
        assert!(accounts.iter().any(|row| row.name == "Original bank"));
        let debt = accounts.iter().find(|row| row.kind == "debt").unwrap();
        assert_eq!(debt.native_minor, "-200");
        assert!(detail("01", &first_page, &first_page).is_err());
        assert_eq!(
            history(HoldingPeriod::All, &first_page, &first_page).unwrap(),
            all
        );
        text("Snapshot projection checked")
    }

    #[test]
    fn snapshot_projection_preserves_captured_details_and_latest_day_ranges() {
        use std::time::{Duration, SystemTime};
        let at = noon(jiff::civil::date(2026, 12, 15));
        let mut config = EngineConfig::new(Root::of::<Probe>());
        config.clock = nsh_core::time::Clock::manual(
            SystemTime::UNIX_EPOCH + Duration::from_secs(at.as_second() as u64),
        );
        let mut app = Headless::start(config).unwrap();
        app.wait_for("Snapshot projection checked").unwrap();
    }
}
