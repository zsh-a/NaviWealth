//! Saved period readings and their fact snapshots are portable together.
use super::{Fact, Reading, Status, context};
use crate::infrastructure::database::{self as db, Store};
use jiff::{Timestamp, tz::TimeZone};
use navi_health::meal::Day;
use navi_storage::TableSpec;
use rusqlite::{Connection, OptionalExtension, Row};

pub(crate) const STORE: Store = Store {
    validate,
    ..Store::new(&[TableSpec::portable(
        "review_readings",
        "period, body, facts, by, created_at_ms",
    )])
};

fn decode(row: &Row<'_>, zone: TimeZone) -> rusqlite::Result<Status> {
    use rusqlite::types::Type;
    let invalid = |index, message: &'static str| {
        rusqlite::Error::FromSqlConversionFailure(index, Type::Text, message.into())
    };
    let reading: Reading = serde_json::from_str(&row.get::<_, String>(0)?)
        .map_err(|_| invalid(0, "Invalid saved reading"))?;
    let facts: Vec<Fact> = serde_json::from_str(&row.get::<_, String>(1)?)
        .map_err(|_| invalid(1, "Invalid reading facts"))?;
    let by: String = row.get(2)?;
    if by.chars().count() > 200 {
        return Err(invalid(2, "Invalid reading model"));
    }
    let ms = row.get(3)?;
    let created = Timestamp::from_millisecond(ms)
        .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(3, ms))?;
    let mut ids = Vec::with_capacity(facts.len());
    for fact in &facts {
        if fact.id.is_empty()
            || fact.id.chars().any(char::is_control)
            || ids.contains(&fact.id.as_str())
        {
            return Err(invalid(1, "Invalid reading fact ID"));
        }
        ids.push(fact.id.as_str());
    }
    reading
        .check(&ids)
        .map_err(|reason| invalid(0, reason.code()))?;
    Ok(Status::Done {
        reading,
        facts,
        by,
        generated_on: Day(created.to_zoned_datetime(zone).date()),
    })
}

fn validate(c: &Connection) -> Result<(), String> {
    let mut statement = c
        .prepare("SELECT body, facts, by, created_at_ms, period FROM review_readings")
        .map_err(|e| e.to_string())?;
    let mut rows = statement.query([]).map_err(|e| e.to_string())?;
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let period: String = row.get(4).map_err(|e| e.to_string())?;
        if !context::valid_key(&period) {
            return Err("Invalid reading period".into());
        }
        decode(row, TimeZone::UTC).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(super) fn read(c: &Connection, key: &str, zone: TimeZone) -> Result<Status, String> {
    c.query_row(
        "SELECT body, facts, by, created_at_ms FROM review_readings WHERE period=?1",
        [key],
        |row| decode(row, zone),
    )
    .optional()
    .map(|reading| reading.unwrap_or(Status::Idle))
    .map_err(|e| e.to_string())
}

pub(super) fn save(
    key: &str,
    reading: &Reading,
    facts: &[Fact],
    by: &str,
    created_at_ms: i64,
) -> Result<(), String> {
    let body = serde_json::to_string(reading).map_err(|e| e.to_string())?;
    let facts = serde_json::to_string(facts).map_err(|e| e.to_string())?;
    db::with(|c| c.execute(
        "INSERT INTO review_readings(period,body,facts,by,created_at_ms) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(period) DO UPDATE SET body=excluded.body,facts=excluded.facts,by=excluded.by,created_at_ms=excluded.created_at_ms",
        rusqlite::params![key, body, facts, by, created_at_ms],
    )).ok_or("database unavailable")?.map(drop).map_err(|e| e.to_string())
}
