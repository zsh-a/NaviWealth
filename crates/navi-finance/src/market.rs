//! Dated public marks; these never mutate trades, costs or the cash journal.
use crate::{
    catalog,
    holdings::{Book, Quote},
};
use jiff::{
    Timestamp,
    civil::{Date, Weekday},
};
use navi_storage::sqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid or mismatched market quote")]
    Invalid,
    #[error(transparent)]
    Sql(#[from] navi_storage::sqlite::Error),
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketQuote {
    pub security: String,
    pub symbol: String,
    pub currency: String,
    pub provider: String,
    /// Millionths of the binding currency per share, without floating point conversion.
    pub price: i64,
    pub observed_at: Timestamp,
    pub fetched_at: Timestamp,
    pub previous_close_only: bool,
}
impl MarketQuote {
    pub fn day(&self) -> Date {
        trading_date(self.observed_at, &self.currency)
    }
    pub fn validate(
        &self,
        binding: &catalog::SecurityBinding,
        now: Timestamp,
    ) -> Result<(), Error> {
        let expected = canonical_binding(binding).ok_or(Error::Invalid)?;
        if binding.validate().is_err()
            || self.security != binding.security
            || self.symbol != expected
            || self.currency != binding.currency
            || self.provider != "tencent"
            || self.price <= 0
            || self.observed_at
                > now
                    .checked_add(jiff::Span::new().minutes(5))
                    .map_err(|_| Error::Invalid)?
            || self.fetched_at
                > now
                    .checked_add(jiff::Span::new().minutes(5))
                    .map_err(|_| Error::Invalid)?
            || self.observed_at
                > self
                    .fetched_at
                    .checked_add(jiff::Span::new().minutes(5))
                    .map_err(|_| Error::Invalid)?
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }
}
/// Civil date in the same market timezone used to date stored quotes.
pub fn trading_date(at: Timestamp, currency: &str) -> Date {
    at.to_zoned_datetime(if currency == "USD" {
        jiff::tz::TimeZone::get("America/New_York").expect("bundled US timezone")
    } else {
        jiff::tz::TimeZone::fixed(jiff::tz::Offset::from_hours(8).expect("fixed offset"))
    })
    .date()
}

/// Whether `next` can be the first session after `previous`. No exchange holiday
/// calendar is bundled, so any skipped weekday counts as a missing session.
pub fn adjacent_sessions(previous: Date, next: Date) -> bool {
    previous <= next
        && previous
            .series(jiff::Span::new().days(1))
            .skip(1)
            .take_while(|day| *day < next)
            .all(|day| matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday))
}

/// Same exchange inference as the A-share SDK; unsupported prefixes stay unsupported.
pub fn canonical_symbol(code: &str) -> Option<String> {
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let exchange = match code.as_bytes()[0] {
        b'5' | b'6' => "SH",
        b'0' | b'1' | b'3' => "SZ",
        b'4' | b'8' => "BJ",
        b'9' if code.starts_with("920") => "BJ",
        _ => return None,
    };
    Some(format!("{code}.{exchange}"))
}
/// The catalog uses Yahoo-style 0700.HK; Tencent requests require 00700.
pub fn hong_kong_code(symbol: &str) -> Option<String> {
    let code = symbol.strip_suffix(".HK").unwrap_or(symbol);
    if !(4..=5).contains(&code.len())
        || !code.bytes().all(|b| b.is_ascii_digit())
        || code.bytes().all(|b| b == b'0')
    {
        return None;
    }
    Some(format!("{code:0>5}"))
}
/// Market-qualified provider identity; numeric HK symbols never use A-share inference.
pub fn canonical_binding(binding: &catalog::SecurityBinding) -> Option<String> {
    binding.validate().ok()?;
    match binding.market.as_str() {
        "cn_a" => canonical_symbol(&binding.symbol),
        "hk_stock" => Some(format!("{}.HK", hong_kong_code(&binding.symbol)?)),
        "us_stock" => Some(format!("{}.US", binding.symbol)),
        _ => None,
    }
}

/// Tencent's US codes may append an exchange suffix to the full catalog symbol.
pub(crate) fn tencent_us_id_matches(symbol: &str, id: &str) -> bool {
    matches!(
        id.strip_prefix(symbol),
        Some("" | ".OQ" | ".N" | ".A" | ".P" | ".AM")
    )
}

/// Regular trading sessions in exchange-local time.
pub struct Session {
    pub zone: jiff::tz::TimeZone,
    /// Local trading windows, including the provider's publication delay.
    pub windows: &'static [(i8, i8, i8, i8)],
}

impl Session {
    pub fn for_market(market: &str) -> Option<Self> {
        let (zone, windows): (_, &'static [_]) = match market {
            "cn_a" => ("Asia/Shanghai", &[(9, 30, 11, 35), (13, 0, 15, 5)]),
            "hk_stock" => ("Asia/Hong_Kong", &[(9, 30, 12, 5), (13, 0, 16, 15)]),
            "us_stock" => ("America/New_York", &[(9, 30, 16, 5)]),
            _ => return None,
        };
        Some(Self {
            zone: jiff::tz::TimeZone::get(zone).ok()?,
            windows,
        })
    }

    pub fn close(&self, day: Date) -> Timestamp {
        let (_, _, h, m) = self.windows.last().unwrap();
        day.at(*h, *m, 0, 0)
            .to_zoned_datetime(self.zone.clone())
            .expect("regular market close")
            .timestamp()
    }

    /// Calendar upper bound only: never synthesize a bar on a holiday.
    pub fn through(&self, at: Timestamp) -> Date {
        let day = at.to_zoned_datetime(self.zone.clone()).date();
        if at >= self.close(day) && !matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday) {
            day
        } else {
            day.saturating_sub(jiff::Span::new().days(1))
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    pub quote: MarketQuote,
    pub live: Option<crate::history::DailyBar>,
}

pub fn parse_tencent(
    binding: &catalog::SecurityBinding,
    raw: &str,
    fetched_at: Timestamp,
) -> Result<MarketQuote, Error> {
    Ok(observation(binding, raw, fetched_at)?.quote)
}

pub fn observation(
    binding: &catalog::SecurityBinding,
    raw: &str,
    fetched_at: Timestamp,
) -> Result<Observation, Error> {
    let request = crate::history_provider::request_symbol(binding).map_err(|_| Error::Invalid)?;
    let prefix = format!("v_{request}=\"");
    let data = raw
        .trim()
        .strip_prefix(&prefix)
        .and_then(|s| s.strip_suffix("\";"))
        .ok_or(Error::Invalid)?;
    let fields: Vec<_> = data.split('~').collect();
    let field = |i| fields.get(i).copied().ok_or(Error::Invalid);
    let china = binding.market == "cn_a";
    let currency = if china {
        if field(2)? != binding.symbol {
            return Err(Error::Invalid);
        }
        "CNY"
    } else if binding.market == "hk_stock" {
        if field(0)? != "100"
            || field(2)? != hong_kong_code(&binding.symbol).ok_or(Error::Invalid)?
        {
            return Err(Error::Invalid);
        }
        field(75)?
    } else {
        if field(0)? != "200" || !tencent_us_id_matches(&binding.symbol, field(2)?) {
            return Err(Error::Invalid);
        }
        field(35)?
    };
    if currency != binding.currency {
        return Err(Error::Invalid);
    }
    let local: jiff::civil::DateTime = if china {
        jiff::civil::DateTime::strptime("%Y%m%d%H%M%S", field(30)?).map_err(|_| Error::Invalid)?
    } else {
        field(30)?
            .replace('/', "-")
            .replace(' ', "T")
            .parse()
            .map_err(|_| Error::Invalid)?
    };
    let session = Session::for_market(&binding.market).ok_or(Error::Invalid)?;
    let observed_at = local
        .to_zoned_datetime(session.zone)
        .map_err(|_| Error::Invalid)?
        .timestamp();
    let price = crate::holdings::parse_units(field(3)?).ok_or(Error::Invalid)?;
    let previous_close_only = china
        && (price == 0
            || (field(5).ok().and_then(crate::holdings::parse_units) == Some(0)
                && field(4).ok().and_then(crate::holdings::parse_units) == Some(price)));
    let price = if previous_close_only {
        crate::holdings::parse_units(field(4)?).ok_or(Error::Invalid)?
    } else {
        price
    };
    let quote = MarketQuote {
        security: binding.security.clone(),
        symbol: canonical_binding(binding).ok_or(Error::Invalid)?,
        currency: currency.into(),
        provider: "tencent".into(),
        price,
        observed_at,
        fetched_at,
        previous_close_only,
    };
    quote.validate(binding, fetched_at)?;
    // Keep a valid price even if a halted instrument has no intraday range.
    let live = (|| {
        let units = |i: usize| crate::holdings::parse_units(fields.get(i)?);
        let (open, high, low) = (units(5)?, units(33)?, units(34)?);
        if previous_close_only
            || low <= 0
            || low > open.min(price)
            || high < open.max(price)
            || matches!(local.date().weekday(), Weekday::Saturday | Weekday::Sunday)
        {
            return None;
        }
        Some(crate::history::DailyBar {
            market: binding.market.clone(),
            symbol: quote.symbol.clone(),
            provider: "tencent:live".into(),
            currency: quote.currency.clone(),
            day: quote.day(),
            open,
            high,
            low,
            close: price,
            volume: fields
                .get(6)
                .and_then(|v| crate::holdings::parse_units(v))
                .filter(|v| *v >= 0 && *v % 1_000_000 == 0)
                .map(|v| v / 1_000_000),
            fetched_at,
        })
    })();
    Ok(Observation { quote, live })
}
/// ECB daily reference rates supplied through Frankfurter; never invent a parity rate.
pub fn parse_fx(
    raw: &str,
    currency: crate::currency::Currency,
    today: Date,
) -> Result<crate::currency::FxRate, Error> {
    use crate::currency::{Currency, FxRate};
    if currency == Currency::CNY || raw.len() > 16384 {
        return Err(Error::Invalid);
    }
    let rows: serde_json::Value = serde_json::from_str(raw).map_err(|_| Error::Invalid)?;
    let rows = rows
        .as_array()
        .filter(|r| r.len() == 1)
        .ok_or(Error::Invalid)?;
    let row = &rows[0];
    if row["base"].as_str() != Some(currency.code()) || row["quote"].as_str() != Some("CNY") {
        return Err(Error::Invalid);
    }
    let day: Date = row["date"]
        .as_str()
        .ok_or(Error::Invalid)?
        .parse()
        .map_err(|_| Error::Invalid)?;
    if day > today {
        return Err(Error::Invalid);
    }
    let text = row["rate"].as_number().ok_or(Error::Invalid)?.to_string();
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    if whole.is_empty()
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(Error::Invalid);
    }
    let mut decimals = fraction.chars().take(6).collect::<String>();
    while decimals.len() < 6 {
        decimals.push('0');
    }
    let rate = whole
        .parse::<i64>()
        .ok()
        .and_then(|v| v.checked_mul(1_000_000))
        .and_then(|v| v.checked_add(decimals.parse::<i64>().ok()?))
        .and_then(|v| {
            v.checked_add(i64::from(
                fraction.as_bytes().get(6).is_some_and(|b| *b >= b'5'),
            ))
        })
        .filter(|v| *v > 0)
        .ok_or(Error::Invalid)?;
    Ok(FxRate {
        currency,
        day,
        rate,
        source: "frankfurter:ecb".into(),
    })
}

pub struct Observations {
    pub(crate) bindings: Vec<catalog::SecurityBinding>,
    pub quotes: Vec<MarketQuote>,
}

pub fn load(c: &Connection) -> Result<Vec<MarketQuote>, Error> {
    Ok(observations(c)?.quotes)
}

pub fn observations(c: &Connection) -> Result<Observations, Error> {
    let mut stmt=c.prepare("SELECT security,symbol,currency,provider,price,observed_at,fetched_at,previous_close_only,day FROM finance_market_quotes ORDER BY day,security")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, i64>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
            r.get::<_, i64>(7)?,
            r.get::<_, String>(8)?,
        ))
    })?;
    let bindings = catalog::bindings(c).map_err(|_| Error::Invalid)?;
    let mut out = Vec::new();
    for row in rows {
        let (
            security,
            symbol,
            currency,
            provider,
            price,
            observed,
            fetched,
            previous_close_only,
            day,
        ) = row?;
        if !matches!(previous_close_only, 0 | 1) {
            return Err(Error::Invalid);
        }
        let q = MarketQuote {
            security,
            symbol,
            currency,
            provider,
            price,
            observed_at: observed.parse().map_err(|_| Error::Invalid)?,
            fetched_at: fetched.parse().map_err(|_| Error::Invalid)?,
            previous_close_only: previous_close_only == 1,
        };
        let binding = bindings
            .iter()
            .find(|b| b.security == q.security)
            .ok_or(Error::Invalid)?;
        q.validate(binding, Timestamp::now())?;
        if q.day().to_string() != day {
            return Err(Error::Invalid);
        }
        out.push(q);
    }
    Ok(Observations {
        bindings,
        quotes: out,
    })
}
/// False means an older asynchronous result was ignored, preserving the newer mark.
pub fn save(c: &Connection, q: &MarketQuote, now: Timestamp) -> Result<bool, Error> {
    save_together(c, std::slice::from_ref(q), now)?
        .pop()
        .ok_or(Error::Invalid)?
}

/// Commit one refresh and check its valuations once. Each quote keeps its own result.
pub fn save_all(
    c: &Connection,
    quotes: &[MarketQuote],
    now: Timestamp,
) -> Vec<Result<bool, Error>> {
    // One price outside the supported range must not reject the others.
    save_together(c, quotes, now)
        .unwrap_or_else(|_| quotes.iter().map(|q| save(c, q, now)).collect())
}

fn save_together(
    c: &Connection,
    quotes: &[MarketQuote],
    now: Timestamp,
) -> Result<Vec<Result<bool, Error>>, Error> {
    let tx = c.unchecked_transaction()?;
    let bindings = catalog::bindings(&tx).map_err(|_| Error::Invalid)?;
    let mut saved = load(&tx)?;
    let mut results = Vec::with_capacity(quotes.len());
    for q in quotes {
        let checked = bindings
            .iter()
            .find(|b| b.security == q.security)
            .ok_or(Error::Invalid)
            .and_then(|binding| q.validate(binding, now));
        if let Err(error) = checked {
            results.push(Err(error));
            continue;
        }
        let stale = saved.iter().any(|old| {
            old.security == q.security
                && (old.observed_at, old.fetched_at) >= (q.observed_at, q.fetched_at)
        });
        if !stale {
            insert(&tx, q)?;
            saved.push(q.clone());
        }
        results.push(Ok(!stale));
    }
    if results.iter().any(|result| matches!(result, Ok(true))) {
        validate(&tx)?;
        tx.commit()?;
    }
    Ok(results)
}

fn insert(tx: &Connection, q: &MarketQuote) -> Result<(), Error> {
    tx.execute("INSERT INTO finance_market_quotes(security,symbol,currency,provider,price,observed_at,fetched_at,previous_close_only,day) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(security,day) DO UPDATE SET symbol=excluded.symbol,currency=excluded.currency,provider=excluded.provider,price=excluded.price,observed_at=excluded.observed_at,fetched_at=excluded.fetched_at,previous_close_only=excluded.previous_close_only", params![q.security,q.symbol,q.currency,q.provider,q.price,q.observed_at.to_string(),q.fetched_at.to_string(),q.previous_close_only,q.day().to_string()])?;
    crate::history::record(
        tx,
        "market_quote",
        &q.security,
        &q.day().to_string(),
        &serde_json::to_value(q).map_err(|_| Error::Invalid)?,
    )?;
    Ok(())
}
/// Keep all dated marks. Manual marks win a date tie; historical valuations
/// can only see quotes whose trading day has already occurred.
pub fn valued_book(c: &Connection, book: Book) -> Result<Book, Error> {
    observations(c)?.valued_book(c, book)
}

impl Observations {
    pub fn valued_book(&self, c: &Connection, mut book: Book) -> Result<Book, Error> {
        // Final raw daily closes supersede a sampled intraday mark on the same date.
        let mut closed = HashMap::<String, HashSet<Date>>::new();
        let mut closes = Vec::new();
        for binding in &self.bindings {
            let days = closed.entry(binding.security.clone()).or_default();
            for bar in crate::history::bars(c, binding, Date::MIN, Date::MAX)
                .map_err(|_| Error::Invalid)?
            {
                days.insert(bar.day);
                closes.push(Quote {
                    security: binding.security.clone(),
                    day: bar.day,
                    price: bar.close,
                });
            }
        }
        let mut quotes = self
            .quotes
            .iter()
            .map(|q| Quote {
                security: q.security.clone(),
                day: q.day(),
                price: q.price,
            })
            .filter(|q| {
                closed
                    .get(&q.security)
                    .is_none_or(|days| !days.contains(&q.day))
            })
            .collect::<Vec<_>>();
        quotes.append(&mut closes);
        quotes.extend(book.quotes);
        book.quotes = quotes;
        Ok(book)
    }
}

pub enum PriceSource {
    Manual,
    Close(String),
    Sampled {
        observed_at: jiff::Timestamp,
        previous_close: bool,
    },
}

impl PriceSource {
    pub fn provider(&self) -> String {
        match self {
            Self::Manual => "manual".into(),
            Self::Close(provider) => provider.clone(),
            Self::Sampled { .. } => "tencent".into(),
        }
    }
}

pub fn price_source(
    c: &Connection,
    quote: &Quote,
    bindings: &[catalog::SecurityBinding],
    samples: &[MarketQuote],
) -> Result<Option<PriceSource>, crate::history::Error> {
    if crate::history::has_manual_price(c, quote)? {
        return Ok(Some(PriceSource::Manual));
    }
    let Some(binding) = bindings.iter().find(|b| b.security == quote.security) else {
        return Ok(None);
    };
    if let Some(bar) = crate::history::bars(c, binding, quote.day, quote.day)?
        .into_iter()
        .find(|bar| bar.close == quote.price)
    {
        return Ok(Some(PriceSource::Close(bar.provider)));
    }
    let Some(symbol) = canonical_binding(binding) else {
        return Ok(None);
    };
    Ok(samples
        .iter()
        .find(|mark| {
            mark.security == quote.security
                && mark.symbol == symbol
                && mark.currency == binding.currency
                && mark.price == quote.price
                && mark.day() == quote.day
        })
        .map(|mark| PriceSource::Sampled {
            observed_at: mark.observed_at,
            previous_close: mark.previous_close_only,
        }))
}

/// Validate backup/restore rows without rewriting them.
pub fn validate(c: &Connection) -> Result<(), Error> {
    let book = crate::holdings::store::load(c).map_err(|_| Error::Invalid)?;
    valued_book(c, book)?
        .validate_values()
        .map_err(|_| Error::Invalid)
}
