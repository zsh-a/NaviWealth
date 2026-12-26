//! Currency identities and exact dated exchange rates. One foreign unit is quoted in CNY millionths.
use crate::money::Minor;
use jiff::civil::Date;
use navi_storage::sqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::fmt;
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Currency {
    #[default]
    CNY,
    HKD,
    USD,
}
impl Currency {
    pub const ALL: [Self; 3] = [Self::CNY, Self::HKD, Self::USD];
    pub fn code(self) -> &'static str {
        match self {
            Self::CNY => "CNY",
            Self::HKD => "HKD",
            Self::USD => "USD",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.code() == s)
    }
}
impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}
pub const RATE_SCALE: i64 = 1_000_000;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FxRate {
    pub currency: Currency,
    pub day: Date,
    pub rate: i64,
    pub source: String,
}
impl FxRate {
    fn validate(&self) -> Result<(), FxError> {
        if self.rate <= 0
            || self.source.trim().is_empty()
            || (self.currency == Currency::CNY && self.rate != RATE_SCALE)
        {
            return Err(FxError::Invalid);
        }
        Ok(())
    }
}
#[derive(Debug, thiserror::Error)]
pub enum FxError {
    #[error("invalid exchange rate")]
    Invalid,
    #[error("converted amount overflows")]
    Overflow,
    #[error(transparent)]
    Sql(#[from] navi_storage::sqlite::Error),
}
/// A reporting unit and its dated CNY observations. Source and target are
/// resolved independently as of the requested day. Never round via a CNY
/// intermediate, or require a conversion for money already in the target unit.
#[derive(Debug, Clone, Copy)]
pub struct Reporting<'a> {
    pub unit: Currency,
    pub rates: &'a [FxRate],
}

impl<'a> Reporting<'a> {
    pub fn cny(rates: &'a [FxRate]) -> Self {
        Self {
            unit: Currency::CNY,
            rates,
        }
    }

    /// The error identifies the missing quote to request, not the excluded
    /// balance (a CNY balance reported in USD can lack the USD quote).
    pub fn rate(self, source: Currency, day: Date) -> Result<CrossRate, Currency> {
        if source == self.unit {
            return Ok(CrossRate {
                numerator: 1,
                denominator: 1,
            });
        }
        let dated = |currency| {
            if currency == Currency::CNY {
                return Ok(RATE_SCALE);
            }
            self.rates
                .iter()
                .filter(|r| r.currency == currency && r.day <= day && r.rate > 0)
                .max_by_key(|r| r.day)
                .map(|r| r.rate)
                .ok_or(currency)
        };
        Ok(CrossRate {
            numerator: dated(source)?,
            denominator: dated(self.unit)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossRate {
    numerator: i64,
    denominator: i64,
}

impl CrossRate {
    /// Round once, to nearest minor unit, halves away from zero.
    pub fn convert(self, amount: Minor) -> Result<Minor, FxError> {
        let n = i128::from(amount) * i128::from(self.numerator);
        let d = i128::from(self.denominator);
        let rounded = (n.abs() + d / 2) / d * n.signum();
        i64::try_from(rounded).map_err(|_| FxError::Overflow)
    }
}

pub fn convert_to_cny(amount: Minor, rate: i64) -> Result<Minor, FxError> {
    if rate <= 0 {
        return Err(FxError::Invalid);
    }
    CrossRate {
        numerator: rate,
        denominator: RATE_SCALE,
    }
    .convert(amount)
}
pub fn save_rate(conn: &Connection, r: &FxRate) -> Result<(), FxError> {
    save_rates(conn, std::slice::from_ref(r)).map(|_| ())
}
/// Atomically store dated observations and their changes. Manual rates win same-day ties.
pub fn save_rates(conn: &Connection, rows: &[FxRate]) -> Result<usize, FxError> {
    let tx = conn.unchecked_transaction()?;
    let updated = save_rates_in(&tx, rows)?;
    tx.commit()?;
    Ok(updated)
}
pub fn save_rates_in(
    tx: &navi_storage::sqlite::Transaction<'_>,
    rows: &[FxRate],
) -> Result<usize, FxError> {
    let mut updated = 0;
    for r in rows {
        r.validate()?;
        let changed = tx.execute(
            "INSERT INTO finance_fx_rates(currency,day,rate,source) VALUES(?1,?2,?3,?4)
             ON CONFLICT(currency,day) DO UPDATE SET rate=excluded.rate,source=excluded.source
             WHERE (finance_fx_rates.source != 'manual' OR excluded.source = 'manual')
               AND (finance_fx_rates.rate != excluded.rate OR finance_fx_rates.source != excluded.source)",
            params![r.currency.code(), r.day.to_string(), r.rate, r.source],
        )?;
        updated += changed;
        if changed > 0 {
            crate::history::record(
                tx,
                "fx_rate",
                r.currency.code(),
                &r.day.to_string(),
                &serde_json::json!({"currency":r.currency.code(),"day":r.day.to_string(),"rate":r.rate,"source":r.source}),
            )?;
        }
    }
    Ok(updated)
}
pub fn rate_on(
    conn: &Connection,
    currency: Currency,
    day: Date,
) -> Result<Option<FxRate>, FxError> {
    if currency == Currency::CNY {
        return Ok(Some(FxRate {
            currency,
            day,
            rate: RATE_SCALE,
            source: "base".into(),
        }));
    }
    let mut q = conn.prepare(
        "SELECT currency,day,rate,source FROM finance_fx_rates
         WHERE currency=?1 AND day<=?2 ORDER BY day DESC LIMIT 1",
    )?;
    let mut rows = q.query(params![currency.code(), day.to_string()])?;
    rows.next()?.map(read_rate).transpose()
}
fn read_rate(row: &navi_storage::sqlite::Row<'_>) -> Result<FxRate, FxError> {
    let code: String = row.get(0)?;
    let currency = Currency::parse(&code).ok_or(FxError::Invalid)?;
    let date: String = row.get(1)?;
    let day: Date = date.parse().map_err(|_| FxError::Invalid)?;
    if day.to_string() != date {
        return Err(FxError::Invalid);
    }
    let rate = FxRate {
        currency,
        day,
        rate: row.get(2)?,
        source: row.get(3)?,
    };
    rate.validate()?;
    Ok(rate)
}

pub fn validate(conn: &Connection) -> Result<(), FxError> {
    let mut q = conn.prepare("SELECT currency,day,rate,source FROM finance_fx_rates")?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        read_rate(row)?;
    }
    Ok(())
}

pub fn rates(conn: &Connection) -> Result<Vec<FxRate>, FxError> {
    let mut q = conn
        .prepare("SELECT currency,day,rate,source FROM finance_fx_rates ORDER BY day,currency")?;
    let mut rows = q.query([])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        out.push(read_rate(row)?);
    }
    Ok(out)
}

pub fn rate_in(rates: &[FxRate], currency: Currency, day: Date) -> Option<FxRate> {
    if currency == Currency::CNY {
        return Some(FxRate {
            currency,
            day,
            rate: RATE_SCALE,
            source: "base".into(),
        });
    }
    rates
        .iter()
        .filter(|r| r.currency == currency && r.day <= day && r.rate > 0)
        .max_by_key(|r| r.day)
        .cloned()
}

/// Dated evidence for a selected foreign-currency interval. A rate effective
/// at the opening may precede it; a subsequent observation outside the
/// interval is shown only if the entire interval has no effective rate.
pub struct HistoricalRates<'a> {
    pub opening: Option<&'a FxRate>,
    pub missing: Option<(Date, Date)>,
    /// Actual observations within the interval, newest first.
    pub rates: Vec<&'a FxRate>,
    pub next: Option<&'a FxRate>,
}

pub fn historical_rates(
    saved: &[FxRate],
    currency: Currency,
    from: Date,
    to: Date,
    today: Date,
) -> Result<HistoricalRates<'_>, FxError> {
    if currency == Currency::CNY || from > to || to > today {
        return Err(FxError::Invalid);
    }
    let mut opening = None::<&FxRate>;
    let mut next = None::<&FxRate>;
    let mut rates = Vec::new();
    for rate in saved.iter().filter(|rate| rate.currency == currency) {
        if rate.day < from {
            if opening.is_none_or(|previous| previous.day < rate.day) {
                opening = Some(rate);
            }
        } else if rate.day <= to {
            rates.push(rate);
        } else if rate.day <= today && next.is_none_or(|later| rate.day < later.day) {
            next = Some(rate);
        }
    }
    rates.sort_unstable_by_key(|rate| std::cmp::Reverse(rate.day));
    let earliest = rates.last().map(|rate| rate.day);
    if earliest == Some(from) {
        opening = None;
    }
    let missing = if opening.is_some() {
        None
    } else if let Some(first) = earliest {
        // A rate at the opening covers the entire leading interval.
        (from < first).then(|| (from, first.yesterday().expect("earlier opening exists")))
    } else {
        Some((from, to))
    };
    if opening.is_some() || !rates.is_empty() {
        next = None;
    }
    Ok(HistoricalRates {
        opening,
        missing,
        rates,
        next,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn historical_rates_keep_actual_observations_and_exact_leading_gaps() {
        let d = |day| date(2026, 12, day);
        let row = |currency, day, rate| FxRate {
            currency,
            day: d(day),
            rate,
            source: "manual".into(),
        };
        let usd = Currency::USD;
        let saved = [
            row(usd, 5, 7_200_000),
            row(Currency::HKD, 1, 900_000),
            row(usd, 10, 7_300_000),
            row(usd, 3, 7_100_000),
            row(usd, 20, 7_400_000),
        ];

        let empty = historical_rates(&saved, usd, d(1), d(2), d(15)).unwrap();
        assert_eq!(empty.missing, Some((d(1), d(2))));
        assert!(empty.opening.is_none() && empty.rates.is_empty());
        assert_eq!(empty.next.unwrap().day, d(3));

        let leading = historical_rates(&saved, usd, d(1), d(7), d(15)).unwrap();
        assert_eq!(leading.missing, Some((d(1), d(2))));
        assert_eq!(
            leading.rates.iter().map(|row| row.day).collect::<Vec<_>>(),
            [d(5), d(3)]
        );
        assert!(leading.opening.is_none() && leading.next.is_none());

        let opening = historical_rates(&saved, usd, d(4), d(7), d(15)).unwrap();
        assert_eq!(opening.opening.unwrap().day, d(3));
        assert_eq!(opening.rates[0].day, d(5));
        assert!(opening.missing.is_none() && opening.next.is_none());

        let exact = historical_rates(&saved, usd, d(5), d(7), d(15)).unwrap();
        assert_eq!(exact.rates[0].day, d(5));
        assert!(exact.opening.is_none() && exact.missing.is_none());

        let carried = historical_rates(&saved, usd, d(11), d(15), d(15)).unwrap();
        assert_eq!(carried.opening.unwrap().day, d(10));
        assert!(carried.rates.is_empty() && carried.next.is_none());

        let future = historical_rates(&saved, usd, d(1), d(2), d(2)).unwrap();
        assert!(future.next.is_none());
        assert!(historical_rates(&saved, usd, d(2), d(1), d(15)).is_err());
        assert!(historical_rates(&saved, usd, d(1), d(16), d(15)).is_err());
        assert!(historical_rates(&saved, Currency::CNY, d(1), d(2), d(15)).is_err());
    }

    #[test]
    fn dated_rates_missing_future_and_rounding_are_explicit() {
        let db = navi_storage::memory(&[crate::SCHEMA]).unwrap();
        let day = date(2026, 7, 1);
        assert!(rate_on(&db, Currency::USD, day).unwrap().is_none());
        save_rate(
            &db,
            &FxRate {
                currency: Currency::USD,
                day: day.tomorrow().unwrap(),
                rate: 7_123_456,
                source: "manual".into(),
            },
        )
        .unwrap();
        assert!(rate_on(&db, Currency::USD, day).unwrap().is_none());
        assert_eq!(
            rate_on(&db, Currency::USD, day.tomorrow().unwrap())
                .unwrap()
                .unwrap()
                .rate,
            7_123_456
        );
        assert_eq!(convert_to_cny(1, 1_500_000).unwrap(), 2);
        assert_eq!(convert_to_cny(-1, 1_500_000).unwrap(), -2);
        assert!(convert_to_cny(i64::MAX, i64::MAX).is_err());
        assert_eq!(
            rate_on(&db, Currency::CNY, day).unwrap().unwrap().rate,
            RATE_SCALE
        );
    }
    #[test]
    fn account_identity_and_ledger_balance_are_currency_specific() {
        use crate::{
            account::{Account, AccountKind, defaults},
            journal::{self, Entry, Posting, Source},
        };
        let usd = Account::new_in(AccountKind::Assets, "Bank", Currency::USD).unwrap();
        assert_eq!(usd.as_str(), "资产/USD:Bank");
        assert_eq!(usd.name(), "Bank");
        assert_eq!(Account::parse(usd.as_str()).unwrap(), usd);
        let cny = Account::new(AccountKind::Assets, "Bank").unwrap();
        let entry = || Entry {
            id: "fx".into(),
            at: date(2026, 7, 1).at(0, 0, 0, 0),
            payee: "".into(),
            note: "".into(),
            source: Source::Manual,
        };
        assert!(journal::transfer(entry(), &usd, &cny, 100).is_err());
        let fx = journal::exchange(entry(), &usd, &cny, 100, 700).unwrap();
        assert!(fx.validate().is_ok());
        let mut bad = fx;
        bad.postings = vec![
            Posting {
                account: usd.clone(),
                amount: -100,
            },
            Posting {
                account: cny,
                amount: 100,
            },
        ];
        assert!(bad.validate().is_err());
        assert!(
            journal::opening(entry(), &usd, 100)
                .unwrap()
                .validate()
                .is_ok()
        );
        assert!(journal::spend(entry(), &usd, &defaults::other_expense(), 100).is_err());
    }
}
