//! Immutable raw daily OHLCV revisions and transactional price-change audit.
pub mod chart;

use crate::{
    catalog::{self, SecurityBinding},
    market,
};
use jiff::{Timestamp, civil::Date};
use navi_storage::sqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub const SCHEMA: &str = r#"
CREATE TABLE finance_daily_bars(revision INTEGER PRIMARY KEY,market TEXT NOT NULL,symbol TEXT NOT NULL,currency TEXT NOT NULL,provider TEXT NOT NULL,day TEXT NOT NULL,open INTEGER NOT NULL CHECK(open>0),high INTEGER NOT NULL CHECK(high>=open AND high>=close),low INTEGER NOT NULL CHECK(low>0 AND low<=open AND low<=close),close INTEGER NOT NULL CHECK(close>0),volume INTEGER CHECK(volume>=0),fetched_at TEXT NOT NULL,received_at TEXT NOT NULL);
CREATE INDEX finance_daily_bars_identity ON finance_daily_bars(market,symbol,currency,provider,day,fetched_at,revision);
CREATE TABLE finance_price_audit(id INTEGER PRIMARY KEY,kind TEXT NOT NULL,item_key TEXT NOT NULL,day TEXT NOT NULL,body TEXT NOT NULL,received_at TEXT NOT NULL);
INSERT INTO finance_price_audit(kind,item_key,day,body,received_at) SELECT 'manual_quote',security,day,json_object('security',security,'day',day,'price',price,'baseline',json('true')),strftime('%Y-%m-%dT%H:%M:%fZ','now') FROM finance_quotes;
INSERT INTO finance_price_audit(kind,item_key,day,body,received_at) SELECT 'fx_rate',currency,day,json_object('currency',currency,'day',day,'rate',rate,'source',source,'baseline',json('true')),strftime('%Y-%m-%dT%H:%M:%fZ','now') FROM finance_fx_rates;
INSERT INTO finance_price_audit(kind,item_key,day,body,received_at) SELECT 'market_quote',security,day,json_object('security',security,'symbol',symbol,'currency',currency,'provider',provider,'price',price,'observed_at',observed_at,'fetched_at',fetched_at,'previous_close_only',json(CASE previous_close_only WHEN 1 THEN 'true' ELSE 'false' END),'baseline',json('true')),strftime('%Y-%m-%dT%H:%M:%fZ','now') FROM finance_market_quotes;
"#;
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid daily price history or stale binding")]
    Invalid,
    #[error(transparent)]
    Sql(#[from] navi_storage::sqlite::Error),
    #[error(transparent)]
    Market(#[from] market::Error),
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyBar {
    pub market: String,
    pub symbol: String,
    pub currency: String,
    pub provider: String,
    pub day: Date,
    /// Raw, unadjusted prices in millionths of the listing currency.
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: Option<i64>,
    pub fetched_at: Timestamp,
}
impl DailyBar {
    pub fn validate(&self, b: &SecurityBinding, now: Timestamp) -> Result<(), Error> {
        let zone = if b.market == "us_stock" {
            "America/New_York"
        } else {
            "Asia/Shanghai"
        };
        let today = now
            .to_zoned_datetime(jiff::tz::TimeZone::get(zone).map_err(|_| Error::Invalid)?)
            .date();
        if b.validate().is_err()
            || market::canonical_binding(b).as_ref() != Some(&self.symbol)
            || self.market != b.market
            || self.currency != b.currency
            || self.provider.is_empty()
            || self.provider.len() > 80
            || !self
                .provider
                .bytes()
                .all(|v| v.is_ascii_alphanumeric() || b":_-".contains(&v))
            || self.day >= today
            || self.day
                >= self
                    .fetched_at
                    .to_zoned_datetime(jiff::tz::TimeZone::get(zone).map_err(|_| Error::Invalid)?)
                    .date()
            || self.open <= 0
            || self.close <= 0
            || self.low <= 0
            || self.high < self.open.max(self.close)
            || self.low > self.open.min(self.close)
            || self.volume.is_some_and(|v| v < 0)
            || self.fetched_at > now
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }
}
fn exists(c: &Connection) -> Result<bool, Error> {
    Ok(c.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='finance_daily_bars')", [], |r|r.get(0))?)
}
/// All immutable revisions, ordered by fetch time. Equal payload retries add no revision.
pub fn revisions(
    c: &Connection,
    b: &SecurityBinding,
    from: Date,
    to: Date,
) -> Result<Vec<DailyBar>, Error> {
    let symbol = market::canonical_binding(b).ok_or(Error::Invalid)?;
    if from > to {
        return Err(Error::Invalid);
    }
    if !exists(c)? {
        return Ok(vec![]);
    }
    let mut q=c.prepare("SELECT market,symbol,currency,provider,day,open,high,low,close,volume,fetched_at FROM finance_daily_bars WHERE market=?1 AND symbol=?2 AND currency=?3 AND day>=?4 AND day<=?5 ORDER BY day,revision")?;
    let mut rows = q.query(params![
        b.market,
        symbol,
        b.currency,
        from.to_string(),
        to.to_string()
    ])?;
    let mut out = vec![];
    while let Some(row) = rows.next()? {
        out.push(read_bar(row)?);
    }
    out.sort_by_key(|row| (row.day, row.fetched_at));
    Ok(out)
}
fn read_bar(row: &navi_storage::sqlite::Row<'_>) -> Result<DailyBar, Error> {
    Ok(DailyBar {
        market: row.get(0)?,
        symbol: row.get(1)?,
        currency: row.get(2)?,
        provider: row.get(3)?,
        day: row
            .get::<_, String>(4)?
            .parse()
            .map_err(|_| Error::Invalid)?,
        open: row.get(5)?,
        high: row.get(6)?,
        low: row.get(7)?,
        close: row.get(8)?,
        volume: row.get(9)?,
        fetched_at: row
            .get::<_, String>(10)?
            .parse()
            .map_err(|_| Error::Invalid)?,
    })
}
/// Latest received revision at the newest fetch time for each trading date.
pub fn bars(
    c: &Connection,
    b: &SecurityBinding,
    from: Date,
    to: Date,
) -> Result<Vec<DailyBar>, Error> {
    let mut latest = std::collections::BTreeMap::new();
    for bar in revisions(c, b, from, to)? {
        latest.insert(bar.day, bar);
    }
    Ok(latest.into_values().collect())
}
pub fn save_bars(
    c: &Connection,
    b: &SecurityBinding,
    rows: &[DailyBar],
    now: Timestamp,
) -> Result<usize, Error> {
    let tx = c.unchecked_transaction()?;
    if !catalog::bindings(&tx)
        .map_err(|_| Error::Invalid)?
        .contains(b)
    {
        return Err(Error::Invalid);
    }
    let mut changed = 0;
    for row in rows {
        row.validate(b, now)?;
        let old = revisions(&tx, b, row.day, row.day)?
            .into_iter()
            .rfind(|v| v.provider == row.provider);
        if old.as_ref().is_some_and(|v| v.fetched_at > row.fetched_at) {
            continue;
        }
        if let Some(old) = old {
            let mut comparable = row.clone();
            comparable.fetched_at = old.fetched_at;
            if comparable == old {
                continue;
            }
            if old.fetched_at == row.fetched_at {
                return Err(Error::Invalid);
            }
        }
        tx.execute("INSERT INTO finance_daily_bars(market,symbol,currency,provider,day,open,high,low,close,volume,fetched_at,received_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",params![row.market,row.symbol,row.currency,row.provider,row.day.to_string(),row.open,row.high,row.low,row.close,row.volume,row.fetched_at.to_string(),now.to_string()])?;
        changed += 1;
    }
    market::valued_book(
        &tx,
        crate::holdings::store::load(&tx).map_err(|_| Error::Invalid)?,
    )
    .map_err(|_| Error::Invalid)?
    .validate_values()
    .map_err(|_| Error::Invalid)?;
    tx.commit()?;
    Ok(changed)
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRevision {
    pub id: i64,
    pub kind: String,
    pub item_key: String,
    pub day: String,
    pub body: String,
    pub received_at: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Instrument {
    Security {
        name: String,
        currency: Option<crate::currency::Currency>,
    },
    ExchangeRate(crate::currency::Currency),
}

/// A change as it was recorded, independent of the current market binding.
#[derive(Debug)]
pub struct PriceChange {
    pub id: i64,
    pub security: Option<String>,
    pub instrument: Instrument,
    pub day: Date,
    pub received_at: Timestamp,
    pub value: i64,
    pub source: Option<String>,
    pub symbol: Option<String>,
    pub previous_binding: bool,
    pub baseline: bool,
}

impl AuditRevision {
    pub fn price_change(
        self,
        securities: &[crate::holdings::Security],
    ) -> Result<PriceChange, Error> {
        use crate::currency::Currency;
        let body: serde_json::Value =
            serde_json::from_str(&self.body).map_err(|_| Error::Invalid)?;
        let previous_binding = self.kind == "market_quote_unbound";
        let (instrument, value, source, symbol) = match self.kind.as_str() {
            "fx_rate" => (
                Instrument::ExchangeRate(Currency::parse(&self.item_key).ok_or(Error::Invalid)?),
                body["rate"].as_i64().ok_or(Error::Invalid)?,
                body["source"].as_str(),
                None,
            ),
            "manual_quote" | "market_quote" | "market_quote_unbound" => {
                let quote = if previous_binding {
                    &body["quote"]
                } else {
                    &body
                };
                let security = securities.iter().find(|s| s.id == self.item_key);
                let manual = self.kind == "manual_quote";
                // Manual rows, including migrated baselines, carry their source in
                // the row kind. Their unit is the immutable security currency.
                let currency = if manual {
                    security.map(crate::holdings::Security::currency)
                } else {
                    quote["currency"].as_str().and_then(Currency::parse)
                };
                (
                    Instrument::Security {
                        name: security
                            .map(|s| s.name.clone())
                            .unwrap_or_else(|| self.item_key.clone()),
                        currency,
                    },
                    quote["price"].as_i64().ok_or(Error::Invalid)?,
                    if manual {
                        if body["retracted"].as_bool() == Some(true) {
                            Some("manual_retracted")
                        } else {
                            Some("manual")
                        }
                    } else {
                        quote["provider"].as_str()
                    },
                    quote["symbol"].as_str(),
                )
            }
            _ => return Err(Error::Invalid),
        };
        Ok(PriceChange {
            id: self.id,
            security: (self.kind != "fx_rate").then_some(self.item_key),
            instrument,
            day: self.day.parse().map_err(|_| Error::Invalid)?,
            received_at: self.received_at.parse().map_err(|_| Error::Invalid)?,
            value,
            source: source.filter(|s| !s.trim().is_empty()).map(str::to_owned),
            symbol: symbol.map(str::to_owned),
            previous_binding,
            baseline: body["baseline"].as_bool().unwrap_or(false),
        })
    }
}

pub fn audit(c: &Connection) -> Result<Vec<AuditRevision>, Error> {
    audit_rows(c, None, -1)
}

/// Most recent changes globally or for one holding, including its previous bindings.
pub fn audit_rows(
    c: &Connection,
    security: Option<&str>,
    limit: i64,
) -> Result<Vec<AuditRevision>, Error> {
    audit_rows_at(c, security, limit, 0)
}

fn audit_rows_at(
    c: &Connection,
    security: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<AuditRevision>, Error> {
    let mut q = c.prepare(
        "SELECT id,kind,item_key,day,body,received_at FROM finance_price_audit
         WHERE ?1 IS NULL OR (kind != 'fx_rate' AND item_key = ?1)
         ORDER BY id DESC LIMIT ?2 OFFSET ?3",
    )?;
    Ok(q.query_map(params![security, limit, offset], |r| {
        Ok(AuditRevision {
            id: r.get(0)?,
            kind: r.get(1)?,
            item_key: r.get(2)?,
            day: r.get(3)?,
            body: r.get(4)?,
            received_at: r.get(5)?,
        })
    })?
    .collect::<Result<Vec<_>, _>>()?)
}
/// An archive page always reports the full count independent of its slice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivePage<T> {
    pub total: u32,
    pub items: Vec<T>,
}
impl<T> ArchivePage<T> {
    fn empty() -> Self {
        Self {
            total: 0,
            items: Vec::new(),
        }
    }
}
fn count(total: i64) -> Result<u32, Error> {
    u32::try_from(total).map_err(|_| Error::Invalid)
}

pub fn audit_page(
    c: &Connection,
    security: Option<&str>,
    offset: u32,
    limit: u32,
) -> Result<ArchivePage<AuditRevision>, Error> {
    if limit == 0 {
        return Err(Error::Invalid);
    }
    let total = count(c.query_row("SELECT count(*) FROM finance_price_audit WHERE ?1 IS NULL OR (kind != 'fx_rate' AND item_key=?1)",[security],|r|r.get(0))?)?;
    Ok(ArchivePage {
        total,
        items: audit_rows_at(c, security, i64::from(limit), i64::from(offset))?,
    })
}

pub fn validate(c: &Connection) -> Result<(), Error> {
    if !exists(c)? {
        return Ok(());
    }
    let mut q = c.prepare("SELECT DISTINCT market,symbol,currency FROM finance_daily_bars")?;
    let ids = q
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (market, symbol, currency) in ids {
        let raw = match market.as_str() {
            "cn_a" => symbol.split('.').next().unwrap_or("").to_string(),
            "hk_stock" => symbol.trim_end_matches(".HK").to_string(),
            "us_stock" => symbol.trim_end_matches(".US").to_string(),
            _ => return Err(Error::Invalid),
        };
        let b = SecurityBinding {
            security: "history".into(),
            market,
            symbol: raw,
            currency,
        };
        if b.validate().is_err() || market::canonical_binding(&b).as_ref() != Some(&symbol) {
            return Err(Error::Invalid);
        }
        for bar in revisions(c, &b, Date::MIN, Date::MAX)? {
            bar.validate(&b, Timestamp::now())?;
        }
    }
    let mut q = c.prepare("SELECT received_at,fetched_at FROM finance_daily_bars")?;
    for row in q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (received, fetched) = row?;
        let received: Timestamp = received.parse().map_err(|_| Error::Invalid)?;
        let fetched: Timestamp = fetched.parse().map_err(|_| Error::Invalid)?;
        if received < fetched || received > Timestamp::now() {
            return Err(Error::Invalid);
        }
    }
    for row in audit(c)? {
        let received: Timestamp = row.received_at.parse().map_err(|_| Error::Invalid)?;
        let day: Date = row.day.parse().map_err(|_| Error::Invalid)?;
        let body: serde_json::Value =
            serde_json::from_str(&row.body).map_err(|_| Error::Invalid)?;
        if row.id <= 0 || day.to_string() != row.day || received > Timestamp::now() {
            return Err(Error::Invalid);
        }
        match row.kind.as_str() {
            "manual_quote" => {
                if body["security"].as_str() != Some(&row.item_key)
                    || body["day"].as_str() != Some(&row.day)
                    || body["price"].as_i64().is_none_or(|v| v < 0)
                {
                    return Err(Error::Invalid);
                }
            }
            "fx_rate" => {
                let currency =
                    crate::currency::Currency::parse(&row.item_key).ok_or(Error::Invalid)?;
                let rate = body["rate"].as_i64().ok_or(Error::Invalid)?;
                if body["currency"].as_str() != Some(&row.item_key)
                    || body["day"].as_str() != Some(&row.day)
                    || rate <= 0
                    || body["source"].as_str().is_none_or(|v| v.trim().is_empty())
                    || (currency == crate::currency::Currency::CNY
                        && rate != crate::currency::RATE_SCALE)
                {
                    return Err(Error::Invalid);
                }
            }
            "market_quote" | "market_quote_unbound" => {
                let quote: market::MarketQuote =
                    serde_json::from_value(if row.kind == "market_quote" {
                        body.clone()
                    } else {
                        body["quote"].clone()
                    })
                    .map_err(|_| Error::Invalid)?;
                let binding = if row.kind == "market_quote_unbound" {
                    serde_json::from_value(body["binding"].clone()).map_err(|_| Error::Invalid)?
                } else {
                    let (market, symbol) = if let Some(s) = quote.symbol.strip_suffix(".US") {
                        ("us_stock", s.to_string())
                    } else if let Some(s) = quote.symbol.strip_suffix(".HK") {
                        ("hk_stock", s.to_string())
                    } else {
                        (
                            "cn_a",
                            quote.symbol.split('.').next().unwrap_or("").to_string(),
                        )
                    };
                    SecurityBinding {
                        security: quote.security.clone(),
                        market: market.into(),
                        symbol,
                        currency: quote.currency.clone(),
                    }
                };
                quote
                    .validate(&binding, received)
                    .map_err(|_| Error::Invalid)?;
                if quote.security != row.item_key || quote.day() != day {
                    return Err(Error::Invalid);
                }
            }
            _ => return Err(Error::Invalid),
        }
    }
    Ok(())
}

/// Called inside the mutation transaction, so rejected writes leave no audit row.
pub(crate) fn record(
    c: &Connection,
    kind: &str,
    key: &str,
    day: &str,
    body: &serde_json::Value,
) -> Result<(), navi_storage::sqlite::Error> {
    let has:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='finance_price_audit')",[],|r|r.get(0))?;
    if has {
        let previous:Option<String>=c.query_row("SELECT body FROM finance_price_audit WHERE kind=?1 AND item_key=?2 AND day=?3 ORDER BY id DESC LIMIT 1",params![kind,key,day],|r|r.get(0)).optional()?;
        if let Some(previous) = previous
            && let Ok(mut previous) = serde_json::from_str::<serde_json::Value>(&previous)
        {
            if let Some(object) = previous.as_object_mut() {
                object.remove("baseline");
            }
            if previous == *body {
                return Ok(());
            }
        }
        c.execute("INSERT INTO finance_price_audit(kind,item_key,day,body,received_at) VALUES(?1,?2,?3,?4,?5)",params![kind,key,day,body.to_string(),Timestamp::now().to_string()])?;
    }
    Ok(())
}

/// Identify a final daily close used by the valued book. Manual ties remain explicit.
pub fn effective_bar(
    c: &Connection,
    q: &crate::holdings::Quote,
) -> Result<Option<DailyBar>, Error> {
    if has_manual_price(c, q)? {
        return Ok(None);
    }
    let binding = catalog::bindings(c)
        .map_err(|_| Error::Invalid)?
        .into_iter()
        .find(|b| b.security == q.security);
    let Some(binding) = binding else {
        return Ok(None);
    };
    Ok(bars(c, &binding, q.day, q.day)?
        .into_iter()
        .find(|b| b.close == q.price))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseKey {
    pub market: String,
    pub symbol: String,
    pub currency: String,
    pub day: Date,
}
impl DailyBar {
    pub fn key(&self) -> CloseKey {
        CloseKey {
            market: self.market.clone(),
            symbol: self.symbol.clone(),
            currency: self.currency.clone(),
            day: self.day,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloseGroup {
    pub latest: DailyBar,
    pub version_count: u32,
}

type Listing = (String, String, String);
fn current_listing(c: &Connection, security: Option<&str>) -> Result<Option<Listing>, Error> {
    let Some(id) = security else {
        return Ok(None);
    };
    catalog::bindings(c)
        .map_err(|_| Error::Invalid)?
        .into_iter()
        .find(|binding| binding.security == id)
        .map(|binding| {
            let symbol = market::canonical_binding(&binding).ok_or(Error::Invalid)?;
            Ok((binding.market, symbol, binding.currency))
        })
        .transpose()
}

/// Sort on the actual instant rather than the stored ISO spelling: a bare
/// second ending in Z sorts after its fractional successor lexically, and
/// restored timestamps may have equivalent offset forms. SQLite performs
/// the bounded page selection using the same Jiff order as native revisions.
fn timestamp_order(c: &Connection) -> Result<(), Error> {
    c.create_collation("navi_history_timestamp", |a, b| {
        match (a.parse::<Timestamp>(), b.parse::<Timestamp>()) {
            (Ok(a), Ok(b)) => a.cmp(&b),
            (Ok(_), Err(_)) => std::cmp::Ordering::Greater,
            (Err(_), Ok(_)) => std::cmp::Ordering::Less,
            (Err(_), Err(_)) => a.cmp(b),
        }
    })?;
    Ok(())
}

/// One real raw bar per civil day for the selected listing. Do not materialize
/// old revisions when opening a long-range price chart.
pub fn chart_closes(
    c: &Connection,
    binding: &SecurityBinding,
    from: Date,
    to: Date,
) -> Result<Vec<CloseGroup>, Error> {
    let symbol = market::canonical_binding(binding).ok_or(Error::Invalid)?;
    if !exists(c)? {
        return Ok(Vec::new());
    }
    timestamp_order(c)?;
    let mut stmt=c.prepare("WITH ranked AS (
        SELECT market,symbol,currency,provider,day,open,high,low,close,volume,fetched_at,
               count(*) OVER (PARTITION BY day) AS versions,
               row_number() OVER (PARTITION BY day ORDER BY fetched_at COLLATE navi_history_timestamp DESC,revision DESC) AS rank
        FROM finance_daily_bars WHERE market=?1 AND symbol=?2 AND currency=?3 AND day BETWEEN ?4 AND ?5
    ) SELECT market,symbol,currency,provider,day,open,high,low,close,volume,fetched_at,versions
      FROM ranked WHERE rank=1 ORDER BY day")?;
    let mut rows = stmt.query(params![
        binding.market,
        symbol,
        binding.currency,
        from.to_string(),
        to.to_string()
    ])?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        result.push(CloseGroup {
            latest: read_bar(row)?,
            version_count: count(row.get(11)?)?,
        });
    }
    Ok(result)
}

/// Newest listing/date groups without fetching their entire revision history.
/// The outer SQL page owns group order and count. Only one full bar per
/// selected group comes back to the client.
pub fn close_groups_page(
    c: &Connection,
    security: Option<&str>,
    offset: u32,
    limit: u32,
) -> Result<ArchivePage<CloseGroup>, Error> {
    if limit == 0 {
        return Err(Error::Invalid);
    }
    if !exists(c)? {
        return Ok(ArchivePage::empty());
    }
    let binding = current_listing(c, security)?;
    if security.is_some() && binding.is_none() {
        return Ok(ArchivePage::empty());
    }
    let market = binding.as_ref().map(|b| &b.0);
    let symbol = binding.as_ref().map(|b| &b.1);
    let currency = binding.as_ref().map(|b| &b.2);
    timestamp_order(c)?;
    let total=count(c.query_row("SELECT count(*) FROM (SELECT 1 FROM finance_daily_bars WHERE ?1 IS NULL OR (market=?1 AND symbol=?2 AND currency=?3) GROUP BY day,market,symbol,currency)",params![market,symbol,currency],|r|r.get(0))?)?;
    let mut stmt=c.prepare("WITH dates AS (
        SELECT day,market,symbol,currency,count(*) AS version_count FROM finance_daily_bars
        WHERE ?1 IS NULL OR (market=?1 AND symbol=?2 AND currency=?3)
        GROUP BY day,market,symbol,currency ORDER BY day DESC,market,symbol,currency LIMIT ?4 OFFSET ?5
    ) SELECT b.market,b.symbol,b.currency,b.provider,b.day,b.open,b.high,b.low,b.close,b.volume,b.fetched_at,dates.version_count
      FROM dates JOIN finance_daily_bars b ON b.revision=(
          SELECT r.revision FROM finance_daily_bars r WHERE r.day=dates.day AND r.market=dates.market AND r.symbol=dates.symbol AND r.currency=dates.currency
          ORDER BY r.fetched_at COLLATE navi_history_timestamp DESC,r.revision DESC LIMIT 1
      ) ORDER BY dates.day DESC,dates.market,dates.symbol,dates.currency")?;
    let mut rows = stmt.query(params![market, symbol, currency, limit, offset])?;
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        items.push(CloseGroup {
            latest: read_bar(row)?,
            version_count: count(row.get(11)?)?,
        });
    }
    Ok(ArchivePage { total, items })
}

/// Exact revisions of one group. A per-security query remains constrained to
/// that holding's current canonical listing even if it previously had another
/// binding; the general archive keeps the historical groups available.
pub fn close_versions_page(
    c: &Connection,
    security: Option<&str>,
    key: &CloseKey,
    offset: u32,
    limit: u32,
) -> Result<ArchivePage<DailyBar>, Error> {
    if limit == 0 {
        return Err(Error::Invalid);
    }
    if !exists(c)? {
        return Ok(ArchivePage::empty());
    }
    if security.is_some()
        && current_listing(c, security)?
            .as_ref()
            .is_none_or(|binding| {
                binding != &(key.market.clone(), key.symbol.clone(), key.currency.clone())
            })
    {
        return Err(Error::Invalid);
    }
    timestamp_order(c)?;
    let day = key.day.to_string();
    let total=count(c.query_row("SELECT count(*) FROM finance_daily_bars WHERE market=?1 AND symbol=?2 AND currency=?3 AND day=?4",params![key.market,key.symbol,key.currency,day],|r|r.get(0))?)?;
    let mut stmt=c.prepare("SELECT market,symbol,currency,provider,day,open,high,low,close,volume,fetched_at FROM finance_daily_bars WHERE market=?1 AND symbol=?2 AND currency=?3 AND day=?4 ORDER BY fetched_at COLLATE navi_history_timestamp DESC,revision DESC LIMIT ?5 OFFSET ?6")?;
    let mut rows = stmt.query(params![
        key.market,
        key.symbol,
        key.currency,
        day,
        limit,
        offset
    ])?;
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        items.push(read_bar(row)?);
    }
    Ok(ArchivePage { total, items })
}

/// The newest listing/dates and all their revisions, oldest revision first within a date.
pub fn daily_history(
    c: &Connection,
    security: Option<&str>,
    limit: i64,
) -> Result<Vec<Vec<DailyBar>>, Error> {
    if !exists(c)? {
        return Ok(vec![]);
    }
    let binding = current_listing(c, security)?;
    if security.is_some() && binding.is_none() {
        return Ok(vec![]);
    }
    let mut q = c.prepare(
        "WITH dates AS (
             SELECT DISTINCT day,market,symbol,currency FROM finance_daily_bars
             WHERE ?1 IS NULL OR (market=?1 AND symbol=?2 AND currency=?3)
             ORDER BY day DESC,market,symbol,currency LIMIT ?4
         )
         SELECT b.market,b.symbol,b.currency,b.provider,b.day,b.open,b.high,b.low,b.close,b.volume,b.fetched_at
         FROM dates JOIN finance_daily_bars b USING(day,market,symbol,currency)
         ORDER BY b.day DESC,b.market,b.symbol,b.currency,b.revision"
    )?;
    let mut rows = q.query(params![
        binding.as_ref().map(|b| &b.0),
        binding.as_ref().map(|b| &b.1),
        binding.as_ref().map(|b| &b.2),
        limit
    ])?;
    let mut groups: Vec<Vec<DailyBar>> = Vec::new();
    while let Some(row) = rows.next()? {
        let bar = read_bar(row)?;
        if let Some(group) = groups.last_mut()
            && group.first().is_some_and(|r| {
                r.day == bar.day
                    && r.market == bar.market
                    && r.symbol == bar.symbol
                    && r.currency == bar.currency
            })
        {
            group.push(bar);
        } else {
            groups.push(vec![bar]);
        }
    }
    for group in &mut groups {
        group.sort_by_key(|r| r.fetched_at);
    }
    Ok(groups)
}

/// Read provenance only for the sampled points. Never attribute an observation
/// to another listing, currency or value, even on the same day.
pub fn sample_sources(
    c: &Connection,
    security: &str,
    binding: Option<&SecurityBinding>,
    samples: &[(Date, i64)],
) -> Result<std::collections::BTreeMap<String, String>, Error> {
    if binding.is_some_and(|b| b.security != security) {
        return Err(Error::Invalid);
    }
    let symbol = binding
        .map(|b| market::canonical_binding(b).ok_or(Error::Invalid))
        .transpose()?;
    let currency = binding.map(|b| &b.currency);
    let points = samples
        .iter()
        .map(|(d, p)| (d.to_string(), *p))
        .collect::<Vec<_>>();
    let body = serde_json::to_string(&points).map_err(|_| Error::Invalid)?;
    let mut stmt = c.prepare("WITH points AS (
        SELECT json_extract(value,'$[0]') AS day, json_extract(value,'$[1]') AS price FROM json_each(?1)
    )
    SELECT p.day, CASE WHEN q.day IS NOT NULL THEN 'manual' ELSE m.provider END
    FROM points p
    LEFT JOIN finance_quotes q ON q.security=?2 AND q.day=p.day
    LEFT JOIN finance_market_quotes m ON m.security=?2 AND m.symbol=?3
        AND m.currency=?4 AND m.day=p.day AND m.price=p.price
    WHERE q.day IS NOT NULL OR m.provider IS NOT NULL")?;
    Ok(stmt
        .query_map(params![body, security, symbol, currency], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect::<Result<_, _>>()?)
}

/// Manual observations win ties with market marks and daily closes.
pub fn has_manual_price(c: &Connection, q: &crate::holdings::Quote) -> Result<bool, Error> {
    Ok(c.query_row(
        "SELECT EXISTS(SELECT 1 FROM finance_quotes WHERE security=?1 AND day=?2)",
        params![q.security, q.day.to_string()],
        |r| r.get(0),
    )?)
}
