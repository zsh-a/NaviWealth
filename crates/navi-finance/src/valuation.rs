//! Append-only observations, independent of subsequent ledger and market edits.
use crate::{
    account::Account,
    currency::{self, Currency, FxRate},
    history::ArchivePage,
    holdings::{self, Book, Quote, Security, Trade},
    journal::{self, Transaction},
};
use jiff::{Timestamp, civil::Date};
use navi_storage::sqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid valuation snapshot")]
    Invalid,
    #[error(transparent)]
    Sql(#[from] navi_storage::sqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Balance {
    pub account: Account,
    pub native: i64,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holding {
    pub security: String,
    pub quantity: i64,
    pub cost: i64,
    pub value: i64,
    pub price: Option<i64>,
    pub price_day: Option<Date>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Body<Entries = Vec<Transaction>> {
    pub day: Date,
    pub captured_at: Timestamp,
    pub assets: i64,
    pub debt: i64,
    pub net: i64,
    pub missing: Vec<Currency>,
    pub balances: Vec<Balance>,
    pub holdings: Vec<Holding>,
    pub rates: Vec<FxRate>,
    /// Full immutable calculation inputs, including the journal, permit restore validation.
    pub entries: Entries,
    pub securities: Vec<Security>,
    pub trades: Vec<Trade>,
    pub quotes: Vec<Quote>,
    pub ledger_fingerprint: String,
    /// Checksum covers provenance and all copied inputs as well as calculated totals.
    pub integrity: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub id: i64,
    pub body: Body,
}
fn checksum(value: &impl Serialize) -> Result<String, Error> {
    Ok(crate::sha256_hex(&serde_json::to_vec(value)?))
}

// Both checksums cover the journal as captured. Deserializing Transaction
// first would add today's defaults (e.g. spending labels) to older entries.
fn verify_checksums(json: &str) -> Result<(), Error> {
    let mut stored: Body<&RawValue> = serde_json::from_str(json)?;
    let integrity = std::mem::take(&mut stored.integrity);
    if crate::sha256_hex(stored.entries.get().as_bytes()) != stored.ledger_fingerprint
        || checksum(&stored)? != integrity
    {
        return Err(Error::Invalid);
    }
    Ok(())
}

struct Derived {
    totals: holdings::NativeTotals,
    overview: holdings::ValuedOverview,
    balances: Vec<Balance>,
    holdings: Vec<Holding>,
}

fn derive(body: &Body) -> Result<Derived, Error> {
    let book = Book {
        securities: body.securities.clone(),
        trades: body.trades.clone(),
        quotes: body.quotes.clone(),
    };
    let native = journal::balances(body.entries.iter());
    let balances = native
        .iter()
        .map(|(account, &native)| Balance {
            account: account.clone(),
            native,
        })
        .collect();
    let mut marks = Vec::with_capacity(book.securities.len());
    let mut positions = Vec::new();
    for security in &book.securities {
        let p = book
            .position(security, body.day)
            .map_err(|_| Error::Invalid)?;
        marks.push((security, (p.value, p.cost)));
        positions.push(Holding {
            security: security.id.clone(),
            quantity: p.quantity,
            cost: p.cost,
            value: p.value.unwrap_or(p.cost),
            price: p.valuation_price(),
            price_day: p.quote.as_ref().map(|q| q.day),
            source: if p.quote_quantity.is_some() {
                "share-adjusted".into()
            } else if p.quote.is_none() {
                "cost".into()
            } else {
                body.holdings
                    .iter()
                    .find(|h| h.security == security.id)
                    .map(|h| h.source.clone())
                    .unwrap_or_default()
            },
        });
    }
    let totals = holdings::native_totals(native, marks).map_err(|_| Error::Invalid)?;
    let overview = totals
        .convert(body.day, currency::Reporting::cny(&body.rates))
        .map_err(|_| Error::Invalid)?;
    Ok(Derived {
        totals,
        overview,
        balances,
        holdings: positions,
    })
}
fn validate_body(b: &Body) -> Result<(), Error> {
    let utc = b.captured_at.to_zoned_datetime(jiff::tz::TimeZone::UTC);
    let earliest = utc
        .checked_sub(jiff::Span::new().hours(14))
        .map_err(|_| Error::Invalid)?
        .date();
    let latest = utc
        .checked_add(jiff::Span::new().hours(14))
        .map_err(|_| Error::Invalid)?
        .date();
    if b.day < earliest || b.day > latest {
        return Err(Error::Invalid);
    }
    if b.entries
        .iter()
        .any(|t| t.at.date() > b.day || t.validate().is_err())
        || b.quotes.iter().any(|q| q.day > b.day || q.price < 0)
        || b.trades.iter().any(|t| t.at.date() > b.day)
        || b.rates.iter().any(|r| {
            r.day > b.day
                || r.rate <= 0
                || r.source.trim().is_empty()
                || (r.currency == Currency::CNY && r.rate != currency::RATE_SCALE)
        })
        || b.holdings.iter().any(|h| h.source.trim().is_empty())
    {
        return Err(Error::Invalid);
    }
    let derived = derive(b)?;
    let snapshot = derived.overview.snapshot;
    if (snapshot.assets, snapshot.debt, snapshot.net) != (b.assets, b.debt, b.net)
        || derived.overview.missing != b.missing
        || derived.balances != b.balances
        || derived.holdings != b.holdings
    {
        return Err(Error::Invalid);
    }
    Ok(())
}
/// `day` is the caller's actual local current day, never a historical target.
/// `captured_at` is an absolute observation instant, not an end-of-day assertion.
pub fn record_current(
    c: &Connection,
    day: Date,
    captured_at: Timestamp,
) -> Result<Snapshot, Error> {
    let tx = c.unchecked_transaction()?;
    let snapshot = record_in(&tx, day, captured_at)?;
    tx.commit()?;
    Ok(snapshot)
}

/// Serializes the daily check with insertion. Manual captures can still append
/// further revisions on the same day.
pub fn record_if_absent(c: &Connection, day: Date, captured_at: Timestamp) -> Result<bool, Error> {
    use navi_storage::sqlite::{Transaction as SqlTransaction, TransactionBehavior};
    let tx = SqlTransaction::new_unchecked(c, TransactionBehavior::Immediate)?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM finance_valuation_snapshots WHERE day=?1)",
        [day.to_string()],
        |r| r.get(0),
    )?;
    if !exists {
        record_in(&tx, day, captured_at)?;
    }
    tx.commit()?;
    Ok(!exists)
}

fn record_in(tx: &Connection, day: Date, captured_at: Timestamp) -> Result<Snapshot, Error> {
    let entries = crate::repository::transactions(tx)
        .map_err(|_| Error::Invalid)?
        .into_iter()
        .filter(|t| t.at.date() <= day)
        .collect::<Vec<_>>();
    let manual = holdings::store::load(tx).map_err(|_| Error::Invalid)?;
    let manual_quotes = manual.quotes.clone();
    let market = crate::market::observations(tx).map_err(|_| Error::Invalid)?;
    let mut book = market.valued_book(tx, manual).map_err(|_| Error::Invalid)?;
    book.trades.retain(|t| t.at.date() <= day);
    book.quotes.retain(|q| q.day <= day);
    let all_rates = currency::rates(tx).map_err(|_| Error::Invalid)?;
    let mut body = Body {
        day,
        captured_at,
        assets: 0,
        debt: 0,
        net: 0,
        missing: vec![],
        balances: vec![],
        holdings: vec![],
        rates: Currency::ALL
            .into_iter()
            .filter_map(|currency| currency::rate_in(&all_rates, currency, day))
            .collect(),
        integrity: String::new(),
        ledger_fingerprint: checksum(&entries)?,
        entries,
        securities: book.securities,
        trades: book.trades,
        quotes: book.quotes,
    };
    let derived = derive(&body)?;
    body.assets = derived.overview.snapshot.assets;
    body.debt = derived.overview.snapshot.debt;
    body.net = derived.overview.snapshot.net;
    body.missing = derived.overview.missing;
    body.balances = derived.balances;
    body.holdings = derived.holdings;
    body.rates.retain(|rate| derived.totals.uses(rate.currency));
    for h in &mut body.holdings {
        if h.source == "share-adjusted" {
            continue;
        }
        if let (Some(price), Some(d)) = (h.price, h.price_day) {
            let quote = Quote {
                security: h.security.clone(),
                day: d,
                price,
            };
            let source = crate::market::price_source(tx, &quote, &market.bindings, &market.quotes)
                .map_err(|_| Error::Invalid)?;
            h.source = match source {
                Some(crate::market::PriceSource::Close(provider)) => provider,
                _ if manual_quotes.contains(&quote) => "manual".into(),
                Some(source) => source.provider(),
                None => "dated".into(),
            };
        }
    }
    validate_body(&body)?;
    body.integrity = checksum(&body)?;
    tx.execute(
        "INSERT INTO finance_valuation_snapshots(day,captured_at,body) VALUES(?1,?2,?3)",
        params![
            day.to_string(),
            captured_at.to_string(),
            serde_json::to_string(&body)?
        ],
    )?;
    let id = tx.last_insert_rowid();
    Ok(Snapshot { id, body })
}
pub fn load(c: &Connection) -> Result<Vec<Snapshot>, Error> {
    let mut q =
        c.prepare("SELECT id,day,captured_at,body FROM finance_valuation_snapshots ORDER BY id")?;
    let mut rows = q.query([])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        out.push(decode_snapshot(r)?);
    }
    Ok(out)
}
fn decode_snapshot(r: &navi_storage::sqlite::Row<'_>) -> Result<Snapshot, Error> {
    let id: i64 = r.get(0)?;
    let day: String = r.get(1)?;
    let at: String = r.get(2)?;
    let b: String = r.get(3)?;
    verify_checksums(&b)?;
    let body: Body = serde_json::from_str(&b)?;
    validate_body(&body)?;
    if id <= 0 || body.day.to_string() != day || body.captured_at.to_string() != at {
        return Err(Error::Invalid);
    }
    Ok(Snapshot { id, body })
}
pub fn detail(c: &Connection, id: i64) -> Result<Snapshot, Error> {
    let mut q =
        c.prepare("SELECT id,day,captured_at,body FROM finance_valuation_snapshots WHERE id=?1")?;
    let mut rows = q.query([id])?;
    decode_snapshot(rows.next()?.ok_or(Error::Invalid)?)
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub id: i64,
    pub day: Date,
    pub captured_at: Timestamp,
    pub net: i64,
    pub missing: Vec<Currency>,
}
impl Snapshot {
    pub fn summary(&self) -> Summary {
        Summary {
            id: self.id,
            day: self.body.day,
            captured_at: self.body.captured_at,
            net: self.body.net,
            missing: self.body.missing.clone(),
        }
    }
}
#[derive(Clone, Debug)]
pub struct Cursor {
    time: String,
    id: i64,
}
impl Summary {
    pub fn cursor(&self) -> Cursor {
        Cursor {
            // Timestamps are stored in canonical UTC. Removing Z makes a whole second
            // sort before a fractional instant in the same second.
            time: self.captured_at.to_string().trim_end_matches('Z').into(),
            id: self.id,
        }
    }
}

const SUMMARY_SELECT: &str = "SELECT id,day,captured_at,json_extract(body,'$.net'),json_extract(body,'$.missing') FROM finance_valuation_snapshots WHERE day BETWEEN ?1 AND ?2";
const SUMMARY_ORDER: &str = " ORDER BY rtrim(captured_at,'Z') DESC,id DESC";

fn read_summary(row: &navi_storage::sqlite::Row<'_>) -> Result<Summary, Error> {
    let day: String = row.get(1)?;
    let at: String = row.get(2)?;
    Ok(Summary {
        id: row.get(0)?,
        day: day.parse().map_err(|_| Error::Invalid)?,
        captured_at: at.parse().map_err(|_| Error::Invalid)?,
        net: row.get(3)?,
        missing: serde_json::from_str(&row.get::<_, String>(4)?)?,
    })
}

/// Keyset pagination uses the same timestamp/id ordering for ties on every page.
pub fn summaries(
    c: &Connection,
    from: Date,
    to: Date,
    before: Option<&Cursor>,
    limit: u32,
) -> Result<Vec<Summary>, Error> {
    let filter = if before.is_some() {
        " AND rtrim(captured_at,'Z') <= ?4 AND (rtrim(captured_at,'Z'),id) < (?4,?5)"
    } else {
        ""
    };
    let mut q = c.prepare(&format!("{SUMMARY_SELECT}{filter}{SUMMARY_ORDER} LIMIT ?3"))?;
    let (from, to) = (from.to_string(), to.to_string());
    let mut rows = match before {
        Some(cursor) => q.query(params![from, to, limit, cursor.time, cursor.id])?,
        None => q.query(params![from, to, limit])?,
    };
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        result.push(read_summary(row)?);
    }
    Ok(result)
}

/// Complete observation-time ordered revisions in the selected local-day
/// range. List queries project the summary fields, not the captured ledger.
pub fn summary_page(
    c: &Connection,
    from: Date,
    to: Date,
    offset: u32,
    limit: u32,
) -> Result<ArchivePage<Summary>, Error> {
    if from > to || limit == 0 {
        return Err(Error::Invalid);
    }
    let (from, to) = (from.to_string(), to.to_string());
    let total: i64 = c.query_row(
        "SELECT count(*) FROM finance_valuation_snapshots WHERE day BETWEEN ?1 AND ?2",
        params![from, to],
        |row| row.get(0),
    )?;
    let mut query = c.prepare(&format!(
        "{SUMMARY_SELECT}{SUMMARY_ORDER} LIMIT ?3 OFFSET ?4"
    ))?;
    let mut rows = query.query(params![from, to, limit, offset])?;
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        items.push(read_summary(row)?);
    }
    Ok(ArchivePage {
        total: u32::try_from(total).map_err(|_| Error::Invalid)?,
        items,
    })
}

pub fn earliest_recorded_day(c: &Connection, to: Date) -> Result<Option<Date>, Error> {
    let day: Option<String> = c.query_row(
        "SELECT min(day) FROM finance_valuation_snapshots WHERE day <= ?1",
        [to.to_string()],
        |row| row.get(0),
    )?;
    day.map(|day| day.parse().map_err(|_| Error::Invalid))
        .transpose()
}

// Daily selection is by insertion id, not observation time. A clock rewind
// changes where a revision appears in the archive but not which one is latest.
const DAILY_LATEST: &str = "WITH latest AS (SELECT max(id) AS id FROM finance_valuation_snapshots WHERE day BETWEEN ?1 AND ?2 GROUP BY day)";
const JOIN_LATEST: &str = "FROM latest JOIN finance_valuation_snapshots AS s ON s.id=latest.id";

/// A later revision supersedes an earlier one even when the clock moved back.
pub fn recorded_trend(c: &Connection) -> Result<Vec<(Date, Option<i64>)>, Error> {
    recorded_trend_between(c, Date::MIN, Date::MAX)
}

/// Only the selected days' latest net amounts, with an explicit missing-FX
/// gap rather than the known partial value. No captured inputs are decoded.
pub fn recorded_trend_between(
    c: &Connection,
    from: Date,
    to: Date,
) -> Result<Vec<(Date, Option<i64>)>, Error> {
    let mut q = c.prepare(&format!("{DAILY_LATEST} SELECT s.day,CASE WHEN json_array_length(s.body,'$.missing')=0 THEN json_extract(s.body,'$.net') END {JOIN_LATEST} ORDER BY s.day"))?;
    let mut rows = q.query(params![from.to_string(), to.to_string()])?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        result.push((
            row.get::<_, String>(0)?
                .parse()
                .map_err(|_| Error::Invalid)?,
            row.get(1)?,
        ));
    }
    Ok(result)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingDay {
    pub day: Date,
    pub missing: Vec<Currency>,
}

/// Latest incomplete revision per date. Earlier complete/partial revisions
/// remain independently inspectable through the summary page.
pub fn missing_day_page(
    c: &Connection,
    from: Date,
    to: Date,
    offset: u32,
    limit: u32,
) -> Result<ArchivePage<MissingDay>, Error> {
    if from > to || limit == 0 {
        return Err(Error::Invalid);
    }
    const MISSING: &str = "WHERE json_array_length(s.body,'$.missing') > 0";
    let (from, to) = (from.to_string(), to.to_string());
    let total: i64 = c.query_row(
        &format!("{DAILY_LATEST} SELECT count(*) {JOIN_LATEST} {MISSING}"),
        params![from, to],
        |row| row.get(0),
    )?;
    let mut q = c.prepare(&format!("{DAILY_LATEST} SELECT s.day,json_extract(s.body,'$.missing') {JOIN_LATEST} {MISSING} ORDER BY s.day DESC LIMIT ?3 OFFSET ?4"))?;
    let mut rows = q.query(params![from, to, limit, offset])?;
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        let day: String = row.get(0)?;
        items.push(MissingDay {
            day: day.parse().map_err(|_| Error::Invalid)?,
            missing: serde_json::from_str(&row.get::<_, String>(1)?)?,
        });
    }
    Ok(ArchivePage {
        total: u32::try_from(total).map_err(|_| Error::Invalid)?,
        items,
    })
}
pub fn validate(c: &Connection) -> Result<(), Error> {
    let mut stmt = c.prepare("SELECT id,day,captured_at,body FROM finance_valuation_snapshots")?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        decode_snapshot(row)?;
    }
    Ok(())
}
