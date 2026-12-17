//! Recorded net-worth snapshots are immutable observations, not reconstructed
//! daily valuations. The native domain owns the stored observation and all
//! arithmetic; these contracts bound the exact read-only wire projection.
use std::collections::{BTreeMap, BTreeSet};

use jiff::{Span, Timestamp, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};

use crate::{
    EntryPointKind, HoldingPeriod, Manifest, Page, Scope,
    holding_detail::valid_holding_detail_id,
    io::{civil, exact_integer, required_nullable},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotPoint {
    pub day: String,
    pub net_minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotSummary {
    pub id: String,
    pub day: String,
    pub captured_at: String,
    /// Known CNY minor units, even when foreign currencies were excluded.
    pub net_minor: String,
    pub missing_currencies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotGap {
    pub day: String,
    pub missing_currencies: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotHistoryResult {
    pub day: String,
    pub period: HoldingPeriod,
    pub from: String,
    pub to: String,
    /// All distinct recorded days, including latest observations with missing FX.
    pub days: u32,
    /// At most 90 complete, actual recorded dates; excludes partial observations.
    pub trend: Vec<SnapshotPoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub baseline: Option<SnapshotPoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub latest: Option<SnapshotPoint>,
    #[serde(deserialize_with = "required_nullable")]
    pub change_minor: Option<String>,
    /// Full immutable revisions, newest capture instant then newest ID first.
    pub page: Page<SnapshotSummary>,
    /// Days whose latest recorded revision is partial, newest day first.
    pub gaps: Page<SnapshotGap>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotBalance {
    pub name: String,
    pub currency: String,
    pub kind: String,
    pub native_minor: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotHolding {
    pub id: String,
    pub name: String,
    pub currency: String,
    pub quantity_scaled: String,
    pub cost_minor: String,
    pub value_minor: String,
    #[serde(deserialize_with = "required_nullable")]
    pub price_scaled: Option<String>,
    #[serde(deserialize_with = "required_nullable")]
    pub price_day: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotRate {
    pub currency: String,
    pub day: String,
    pub rate_scaled: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotDetailResult {
    pub summary: SnapshotSummary,
    pub assets_minor: String,
    pub debt_minor: String,
    pub balances: Page<SnapshotBalance>,
    pub holdings: Page<SnapshotHolding>,
    pub rates: Vec<SnapshotRate>,
}

pub(crate) fn snapshot_scope(manifest: &Manifest, scope: &Scope, today: Date) -> bool {
    // History and snapshots share one mode switch, never each other's grants.
    crate::asset_history::asset_history_scope(manifest, scope, today).is_some()
}

pub(crate) fn snapshot_detail_id<'a>(manifest: &Manifest, scope: &'a Scope) -> Option<&'a str> {
    let Scope::Feature { route, params } = scope else {
        return None;
    };
    if manifest.entry_point(EntryPointKind::SnapshotDetail) != Some(route.as_str())
        || params.len() != 1
    {
        return None;
    }
    let crate::RouteParam::Text(id) = params.get("id")? else {
        return None;
    };
    check_snapshot_id(id).ok()?;
    Some(id)
}

pub(crate) fn check_snapshot_id(id: &str) -> Result<(), String> {
    if amount(id)? <= 0 {
        return Err("invalid positive snapshot identity".into());
    }
    Ok(())
}

fn amount(value: &str) -> Result<i64, String> {
    if !exact_integer(value) {
        return Err("invalid exact snapshot amount".into());
    }
    value.parse().map_err(|_| "invalid snapshot amount".into())
}

fn bounded_text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control)
}

fn currencies(missing: &[String]) -> bool {
    let mut seen = BTreeSet::new();
    missing
        .iter()
        .all(|currency| matches!(currency.as_str(), "HKD" | "USD") && seen.insert(currency))
}

fn currency(value: &str) -> bool {
    matches!(value, "CNY" | "HKD" | "USD")
}

fn in_period(day: &str, from: Date, to: Date) -> Result<Date, String> {
    civil(day)
        .filter(|day| *day >= from && *day <= to)
        .ok_or_else(|| "snapshot date outside selected interval".into())
}

impl SnapshotPoint {
    fn check(&self, from: Date, to: Date) -> Result<Date, String> {
        amount(&self.net_minor)?;
        in_period(&self.day, from, to)
    }
}

impl SnapshotSummary {
    fn check(&self, from: Date, to: Date) -> Result<(Date, Timestamp, i64), String> {
        check_snapshot_id(&self.id)?;
        amount(&self.net_minor)?;
        let day = in_period(&self.day, from, to)?;
        let at = self
            .captured_at
            .parse::<Timestamp>()
            .map_err(|_| "invalid snapshot capture instant")?;
        // Native snapshots store local civil dates independent of the current
        // device time zone. Preserve the domain's ±14h tolerance in UTC.
        let utc = at.to_zoned_datetime(TimeZone::UTC);
        let earliest = utc
            .checked_sub(Span::new().hours(14))
            .map_err(|_| "invalid snapshot capture instant")?
            .date();
        let latest = utc
            .checked_add(Span::new().hours(14))
            .map_err(|_| "invalid snapshot capture instant")?
            .date();
        if at.to_string() != self.captured_at
            || day < earliest
            || day > latest
            || !currencies(&self.missing_currencies)
        {
            return Err("invalid snapshot capture provenance or missing currency".into());
        }
        Ok((day, at, amount(&self.id)?))
    }
}

impl SnapshotHistoryResult {
    pub fn check(&self, today: &str) -> Result<(), String> {
        let today = civil(today).ok_or("invalid host day")?;
        let from = civil(&self.from).ok_or("invalid snapshot period start")?;
        let to = civil(&self.to).ok_or("invalid snapshot period end")?;
        if civil(&self.day) != Some(today)
            || to != today
            || from > to
            || self
                .period
                .expected_start(today)
                .is_some_and(|expected| expected != from)
        {
            return Err("invalid snapshot period".into());
        }
        self.page.check()?;
        self.gaps.check()?;
        let complete = self
            .days
            .checked_sub(self.gaps.total)
            .ok_or("too many partial days")?;
        let available_days = to
            .since(from)
            .map_err(|_| "invalid snapshot interval")?
            .get_days()
            + 1;
        if self.days > available_days as u32
            || self.page.total < self.days
            || (self.days == 0) != (self.page.total == 0)
            || self.trend.len() != complete.min(90) as usize
        {
            return Err("invalid recorded day counts or bounded trend".into());
        }

        let mut last = None;
        for point in &self.trend {
            let day = point.check(from, to)?;
            if last.is_some_and(|last| last >= day) {
                return Err("snapshot trend days must ascend".into());
            }
            last = Some(day);
        }
        let mut last = None;
        for gap in &self.gaps.items {
            let day = in_period(&gap.day, from, to)?;
            if gap.missing_currencies.is_empty()
                || !currencies(&gap.missing_currencies)
                || last.is_some_and(|last| last <= day)
                || self.trend.iter().any(|point| point.day == gap.day)
            {
                return Err("invalid or non-descending partial snapshot day".into());
            }
            last = Some(day);
        }
        if self.latest.as_ref() != self.trend.last()
            || self
                .baseline
                .as_ref()
                .is_some_and(|point| Some(point) != self.trend.first())
            || ((self.period == HoldingPeriod::YearToDate || self.gaps.total == 0)
                && self.baseline.as_ref() != self.trend.first())
            || (self.period != HoldingPeriod::YearToDate
                && self.baseline.as_ref().is_some_and(|baseline| {
                    self.gaps.items.iter().any(|gap| gap.day < baseline.day)
                }))
        {
            return Err("invalid complete snapshot baseline or latest point".into());
        }
        // The oldest paged gap determines whether an ordinary window begins
        // with a partial day. For All, it also determines the actual start.
        let oldest_gap_known = self.gaps.total == 0
            || (!self.gaps.items.is_empty()
                && self.gaps.offset + self.gaps.items.len() as u32 == self.gaps.total);
        if oldest_gap_known {
            let first = self.trend.first().map(|p| p.day.as_str());
            let gap = self.gaps.items.last().map(|g| g.day.as_str());
            if self.period != HoldingPeriod::YearToDate
                && self.baseline.as_ref()
                    != self
                        .trend
                        .first()
                        .filter(|p| gap.is_none_or(|g| p.day.as_str() < g))
            {
                return Err("baseline does not match the first recorded day".into());
            }
            if self.period == HoldingPeriod::All
                && first.into_iter().chain(gap).min().unwrap_or(&self.day) != self.from
            {
                return Err("all history must begin at the earliest recorded day".into());
            }
        }
        let expected_change = self
            .baseline
            .as_ref()
            .zip(self.latest.as_ref())
            .map(|(base, latest)| {
                Ok::<_, String>(amount(&latest.net_minor)?.checked_sub(amount(&base.net_minor)?))
            })
            .transpose()?
            .flatten()
            .map(|amount| amount.to_string());
        if self.change_minor != expected_change {
            return Err("snapshot change must use exact native minor units".into());
        }

        let mut previous = None;
        let mut identities = BTreeSet::new();
        let mut daily = BTreeMap::<Date, (i64, &SnapshotSummary)>::new();
        for summary in &self.page.items {
            let (day, at, id) = summary.check(from, to)?;
            if !identities.insert(id) || previous.is_some_and(|last| last <= (at, id)) {
                return Err(
                    "snapshot revisions must descend by capture instant and identity".into(),
                );
            }
            let entry = daily.entry(day).or_insert((id, summary));
            if id > entry.0 {
                *entry = (id, summary);
            }
            previous = Some((at, id));
        }
        if daily.len() > self.days as usize {
            return Err("too many recorded dates on snapshot page".into());
        }
        // When the complete revision history fits this page, cross-check the
        // independently projected latest-per-day trend and gap page. Latest
        // revision uses identity, even after a device clock moves backwards.
        if self.page.offset == 0 && self.page.items.len() as u32 == self.page.total {
            let trend = daily
                .values()
                .filter(|(_, row)| row.missing_currencies.is_empty())
                .map(|(_, row)| SnapshotPoint {
                    day: row.day.clone(),
                    net_minor: row.net_minor.clone(),
                });
            let gaps = daily
                .values()
                .rev()
                .filter(|(_, row)| !row.missing_currencies.is_empty());
            if daily.len() != self.days as usize
                || !self.trend.iter().cloned().eq(trend)
                || self.gaps.total != gaps.clone().count() as u32
                || !self.gaps.items.iter().eq(gaps
                    .skip(self.gaps.offset as usize)
                    .take(self.gaps.limit as usize)
                    .map(|(_, row)| SnapshotGap {
                        day: row.day.clone(),
                        missing_currencies: row.missing_currencies.clone(),
                    })
                    .collect::<Vec<_>>()
                    .iter())
            {
                return Err("snapshot trend or gap page disagrees with recorded revisions".into());
            }
        }
        Ok(())
    }
}

impl SnapshotDetailResult {
    pub fn check(&self, today: &str) -> Result<(), String> {
        let today = civil(today).ok_or("invalid host day")?;
        let (day, _, _) = self.summary.check(Date::MIN, today)?;
        if amount(&self.assets_minor)?.checked_sub(amount(&self.debt_minor)?)
            != Some(amount(&self.summary.net_minor)?)
        {
            return Err("snapshot assets, debt and known net disagree".into());
        }
        self.balances.check()?;
        let mut accounts = BTreeSet::new();
        for balance in &self.balances.items {
            amount(&balance.native_minor)?;
            if !matches!(balance.kind.as_str(), "cash" | "debt")
                || !currency(&balance.currency)
                || !bounded_text(&balance.name, 40)
                || !accounts.insert((&balance.kind, &balance.currency, &balance.name))
            {
                return Err("invalid or duplicate recorded account".into());
            }
        }
        self.holdings.check()?;
        let mut identities = BTreeSet::new();
        for row in &self.holdings.items {
            let quantity = amount(&row.quantity_scaled)?;
            let cost = amount(&row.cost_minor)?;
            let value = amount(&row.value_minor)?;
            if quantity < 0
                || cost < 0
                || value < 0
                || (quantity == 0 && (cost != 0 || value != 0))
                || !valid_holding_detail_id(&row.id)
                || !identities.insert(&row.id)
                || !bounded_text(&row.name, 40)
                || !currency(&row.currency)
                || !bounded_text(&row.source, 160)
            {
                return Err("invalid recorded holding".into());
            }
            match (row.price_scaled.as_deref(), row.price_day.as_deref()) {
                (None, None) if row.source == "cost" && value == cost => {}
                (Some(price), Some(price_day)) => {
                    let price = amount(price)?;
                    // Native gross: scaled millionths quantity and price,
                    // rounded to minor units without using binary floats.
                    const DIVISOR: i128 = 10_000_000_000;
                    let expected =
                        (i128::from(quantity) * i128::from(price) + DIVISOR / 2) / DIVISOR;
                    if price < 0
                        || civil(price_day).is_none_or(|date| date > day)
                        || i128::from(value) != expected
                    {
                        return Err("invalid recorded holding price or value".into());
                    }
                }
                _ => return Err("recorded holding price needs dated provenance".into()),
            }
        }
        let mut rates = BTreeSet::new();
        for rate in &self.rates {
            let scaled = amount(&rate.rate_scaled)?;
            if scaled <= 0
                || (rate.currency == "CNY" && scaled != 1_000_000)
                || !currency(&rate.currency)
                || civil(&rate.day).is_none_or(|date| date > day)
                || !bounded_text(&rate.source, 160)
                || self.summary.missing_currencies.contains(&rate.currency)
                || !rates.insert(&rate.currency)
            {
                return Err("invalid recorded exchange rate".into());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        Effect, Inputs, Interaction, PageRequest, Permission, Query, QueryKind, RouteParam,
        RouteParamKind, Slot,
    };
    use serde_json::json;

    const TODAY: &str = "2026-12-06";

    pub(crate) fn manifest() -> Manifest {
        Manifest::parse(r#"{"id":"recorded","name":"Recorded","version":"1.0.0","api":"4","slots":["extension-page"],"permissions":["read-valuation-snapshots"],"routes":[{"id":"snapshots","title":"Snapshots","params":{}},{"id":"snapshot","title":"Snapshot","params":{"id":"text"}}],"entry_points":[{"kind":"net-worth-snapshots","route":"snapshots"},{"kind":"snapshot-detail","route":"snapshot"}]}"#).unwrap()
    }

    pub(crate) fn feature() -> Scope {
        Scope::Feature {
            route: "snapshots".into(),
            params: BTreeMap::new(),
        }
    }

    fn history() -> SnapshotHistoryResult {
        serde_json::from_value(json!({
            "day":TODAY,"period":"all","from":"2026-12-01","to":TODAY,"days":4,
            "trend":[{"day":"2026-12-03","net_minor":"123"},{"day":TODAY,"net_minor":"-45"}],
            "baseline":null,"latest":{"day":TODAY,"net_minor":"-45"},"change_minor":null,
            "page":{"offset":0,"limit":16,"total":5,"items":[
                {"id":"5","day":TODAY,"captured_at":"2026-12-06T00:00:00Z","net_minor":"-45","missing_currencies":[]},
                {"id":"4","day":"2026-12-03","captured_at":"2026-12-03T00:00:00Z","net_minor":"123","missing_currencies":[]},
                {"id":"2","day":"2026-12-02","captured_at":"2026-12-02T00:00:00.1Z","net_minor":"100","missing_currencies":[]},
                {"id":"3","day":"2026-12-02","captured_at":"2026-12-02T00:00:00Z","net_minor":"50","missing_currencies":["HKD"]},
                {"id":"1","day":"2026-12-01","captured_at":"2026-12-01T00:00:00Z","net_minor":"20","missing_currencies":["USD"]}
            ]},
            "gaps":{"offset":0,"limit":16,"total":2,"items":[{"day":"2026-12-02","missing_currencies":["HKD"]},{"day":"2026-12-01","missing_currencies":["USD"]}]}
        })).unwrap()
    }

    fn detail() -> SnapshotDetailResult {
        serde_json::from_value(json!({
            "summary":{"id":"1","day":"2026-12-03","captured_at":"2026-12-02T13:00:00Z","net_minor":"600","missing_currencies":["USD"]},
            "assets_minor":"500","debt_minor":"-100",
            "balances":{"offset":0,"limit":16,"total":2,"items":[
                {"name":"Checking","currency":"CNY","kind":"cash","native_minor":"500"},
                {"name":"Card","currency":"HKD","kind":"debt","native_minor":"-100"}
            ]},
            "holdings":{"offset":0,"limit":16,"total":3,"items":[
                {"id":"active","name":"Active","currency":"CNY","quantity_scaled":"1500000","cost_minor":"100","value_minor":"1068","price_scaled":"7120000","price_day":"2026-12-01","source":"manual"},
                {"id":"closed","name":"Closed","currency":"USD","quantity_scaled":"0","cost_minor":"0","value_minor":"0","price_scaled":"7120000","price_day":"2026-12-01","source":"manual"},
                {"id":"unpriced","name":"Unpriced","currency":"USD","quantity_scaled":"1","cost_minor":"500","value_minor":"500","price_scaled":null,"price_day":null,"source":"cost"}
            ]},
            "rates":[{"currency":"CNY","day":"2026-12-03","rate_scaled":"1000000","source":"base"},{"currency":"HKD","day":"2026-12-01","rate_scaled":"910000","source":"manual"}]
        })).unwrap()
    }

    #[test]
    fn snapshot_manifest_requires_independent_read_grant_and_exact_route() {
        let manifest = manifest();
        assert_eq!(
            manifest.entry_point(EntryPointKind::NetWorthSnapshots),
            Some("snapshots")
        );
        assert_eq!(
            Permission::ReadValuationSnapshots.key(),
            "read-valuation-snapshots"
        );
        assert!(manifest.route("snapshots", &BTreeMap::new()).is_ok());
        assert!(
            manifest
                .route(
                    "snapshots",
                    &BTreeMap::from([("day".into(), RouteParam::Text(TODAY.into()))])
                )
                .is_err()
        );
        let mut changed = manifest.clone();
        changed.permissions.clear();
        assert!(changed.check().is_err());
        let mut changed = manifest.clone();
        changed.entry_points.clear();
        assert!(changed.check().is_err());
        let mut changed = manifest.clone();
        changed.routes[0]
            .params
            .insert("id".into(), RouteParamKind::Text);
        assert!(changed.check().is_err());
        let mut changed = manifest.clone();
        changed.slots = vec![Slot::Settings];
        assert!(changed.check().is_err());
    }

    #[test]
    fn snapshot_queries_and_results_require_exact_scope_and_grant() {
        let manifest = manifest();
        let page = PageRequest {
            offset: 0,
            limit: 16,
        };
        let queries = [
            Effect::Query {
                id: "history".into(),
                query: Query::SnapshotHistory {
                    period: HoldingPeriod::All,
                    page,
                    gaps: page,
                },
            },
            Effect::Query {
                id: "detail".into(),
                query: Query::SnapshotDetail {
                    id: "1".into(),
                    balances: page,
                    holdings: page,
                },
            },
        ];
        let replies = [
            Interaction::QueryResult {
                id: "history".into(),
                query: QueryKind::SnapshotHistory,
                value: serde_json::to_value(history()).unwrap(),
            },
            Interaction::QueryResult {
                id: "detail".into(),
                query: QueryKind::SnapshotDetail,
                value: serde_json::to_value(detail()).unwrap(),
            },
        ];
        for id in ["1", "2", "0", "-1", "01"] {
            let selected = Inputs {
                today: TODAY.into(),
                scope: Scope::Feature {
                    route: "snapshot".into(),
                    params: BTreeMap::from([("id".into(), RouteParam::Text(id.into()))]),
                },
                ..Default::default()
            };
            let grant = [Permission::ReadValuationSnapshots];
            assert!(
                queries[0]
                    .check_context(&manifest, &grant, &selected, None)
                    .is_err()
            );
            assert!(
                queries[1]
                    .check_context(&manifest, &[], &selected, None)
                    .is_err()
            );
            assert_eq!(
                queries[1]
                    .check_context(&manifest, &grant, &selected, None)
                    .is_ok(),
                id == "1"
            );
        }
        for (scope, valid) in [
            (feature(), true),
            (Scope::Page, false),
            (
                Scope::Feature {
                    route: "other".into(),
                    params: BTreeMap::new(),
                },
                false,
            ),
            (
                Scope::Feature {
                    route: "snapshots".into(),
                    params: BTreeMap::from([("id".into(), RouteParam::Text("1".into()))]),
                },
                false,
            ),
        ] {
            let inputs = Inputs {
                today: TODAY.into(),
                scope,
                ..Default::default()
            };
            let grant = [Permission::ReadValuationSnapshots];
            for query in &queries {
                assert_eq!(
                    query
                        .check_context(&manifest, &grant, &inputs, None)
                        .is_ok(),
                    valid
                );
                assert!(query.check_context(&manifest, &[], &inputs, None).is_err());
                assert!(
                    query
                        .check_context(
                            &manifest,
                            &[Permission::ReadValuationRecords],
                            &inputs,
                            None
                        )
                        .is_err()
                );
            }
            for reply in &replies {
                assert_eq!(
                    reply
                        .check(&manifest, &grant, &inputs, Slot::ExtensionPage)
                        .is_ok(),
                    valid
                );
                assert!(
                    reply
                        .check(&manifest, &[], &inputs, Slot::ExtensionPage)
                        .is_err()
                );
            }
        }
        let inputs = Inputs {
            today: TODAY.into(),
            scope: feature(),
            ..Default::default()
        };
        for id in ["-1", "0", "01", "1.0", "9223372036854775808"] {
            let query = Effect::Query {
                id: "detail".into(),
                query: Query::SnapshotDetail {
                    id: id.into(),
                    balances: page,
                    holdings: page,
                },
            };
            assert!(
                query
                    .check_context(&manifest, &manifest.permissions, &inputs, None)
                    .is_err()
            );
        }
        let oversized = PageRequest {
            offset: 0,
            limit: 17,
        };
        let query = Effect::Query {
            id: "history".into(),
            query: Query::SnapshotHistory {
                period: HoldingPeriod::All,
                page,
                gaps: oversized,
            },
        };
        assert!(
            query
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
    }

    #[test]
    fn latest_revision_is_by_recorded_id_not_capture_time_and_partial_is_not_a_complete_point() {
        let mut history = history();
        history.check(TODAY).unwrap();
        // Same-day later insertion can have an earlier capture timestamp.
        // Newest ID is partial even though another revision is complete.
        let mut changed = history.clone();
        changed.gaps.items[0].missing_currencies = vec!["USD".into()];
        assert!(changed.check(TODAY).is_err());
        let mut changed = history.clone();
        changed.page.items.swap(2, 3);
        assert!(changed.check(TODAY).is_err());
        let mut changed = history.clone();
        changed.page.items[3].captured_at = "2026-12-02T00:00:00+00:00".into();
        assert!(changed.check(TODAY).is_err());
        let mut changed = history.clone();
        changed.days += 1;
        assert!(changed.check(TODAY).is_err());
        let mut changed = history.clone();
        changed.baseline = changed.trend.first().cloned();
        changed.change_minor = Some("-168".into());
        assert!(changed.check(TODAY).is_err());
        // Year to date begins from the first complete recorded day, even if
        // the previous December or the first recorded day was incomplete.
        history.period = HoldingPeriod::YearToDate;
        history.from = "2025-12-31".into();
        history.baseline = history.trend.first().cloned();
        history.change_minor = Some("-168".into());
        history.check(TODAY).unwrap();
        history.change_minor = Some("-169".into());
        assert!(history.check(TODAY).is_err());
        // A page after the current total may legitimately be empty while the
        // independent trend and gap page describe the complete window.
        history.change_minor = Some("-168".into());
        history.page.offset = 12;
        history.page.items.clear();
        history.gaps.offset = 10;
        history.gaps.items.clear();
        history.check(TODAY).unwrap();
    }

    #[test]
    fn snapshot_detail_checks_signed_totals_exact_holding_values_and_copied_rates() {
        let detail = detail();
        detail.check(TODAY).unwrap();
        assert!(detail.check("2026-12-01").is_err());
        for (path, invalid) in [
            ("/summary/captured_at", json!("2026-12-01T00:00:00Z")),
            ("/summary/missing_currencies", json!(["CNY"])),
            ("/summary/net_minor", json!("601")),
            ("/balances/items/1/native_minor", json!("+1")),
            ("/holdings/items/0/value_minor", json!("1069")),
            ("/holdings/items/0/price_day", json!("2026-12-04")),
            ("/holdings/items/0/price_scaled", json!(null)),
            ("/holdings/items/2/source", json!("manual")),
            ("/rates/0/rate_scaled", json!("999999")),
            ("/rates/1/currency", json!("USD")),
        ] {
            let mut wire = serde_json::to_value(&detail).unwrap();
            *wire.pointer_mut(path).unwrap() = invalid;
            let changed: SnapshotDetailResult = serde_json::from_value(wire).unwrap();
            assert!(changed.check(TODAY).is_err(), "accepted bad field {path}");
        }
        let mut wire = serde_json::to_value(&detail).unwrap();
        wire["holdings"]["items"][0]
            .as_object_mut()
            .unwrap()
            .remove("price_day");
        assert!(serde_json::from_value::<SnapshotDetailResult>(wire).is_err());
    }

    pub(crate) fn large_detail() -> SnapshotDetailResult {
        let mut detail = detail();
        detail.summary.missing_currencies.clear();
        detail.balances.items = (0..16)
            .map(|i| SnapshotBalance {
                name: format!("{}{i:02}", "🌿".repeat(38)),
                currency: "USD".into(),
                kind: "cash".into(),
                native_minor: i64::MIN.to_string(),
            })
            .collect();
        detail.balances.total = 16;
        detail.holdings.items = (0..16)
            .map(|i| SnapshotHolding {
                id: format!("{i:030}"),
                name: "🌿".repeat(40),
                currency: "USD".into(),
                quantity_scaled: "1000000".into(),
                cost_minor: i64::MAX.to_string(),
                value_minor: "922337203685478".into(),
                price_scaled: Some(i64::MAX.to_string()),
                price_day: Some("2026-12-03".into()),
                source: "🌿".repeat(160),
            })
            .collect();
        detail.holdings.total = 16;
        detail.rates = ["CNY", "HKD", "USD"]
            .map(|currency| SnapshotRate {
                currency: currency.into(),
                day: "2026-12-03".into(),
                rate_scaled: if currency == "CNY" {
                    "1000000".into()
                } else {
                    i64::MAX.to_string()
                },
                source: "🌿".repeat(160),
            })
            .into();
        detail
    }

    #[test]
    fn maximal_snapshot_detail_projection_fits_existing_result_bound() {
        let manifest = manifest();
        let value = serde_json::to_value(large_detail()).unwrap();
        assert!(serde_json::to_vec(&value).unwrap().len() < 64 * 1024);
        let reply = Interaction::QueryResult {
            id: "detail".into(),
            query: QueryKind::SnapshotDetail,
            value,
        };
        let inputs = Inputs {
            today: TODAY.into(),
            scope: feature(),
            ..Default::default()
        };
        reply
            .check(
                &manifest,
                &manifest.permissions,
                &inputs,
                Slot::ExtensionPage,
            )
            .unwrap();
    }
}
