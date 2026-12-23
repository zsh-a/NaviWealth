//! One weight a day, with the composition and scale evidence measured with it.
//! A changed or removed weight takes both with it. Every function accepts a
//! host-owned transaction.

use navi_storage::sqlite::{self, Connection, OptionalExtension, Row, params};

use crate::{
    bodycomp::BodyMetrics,
    meal::{Day, Occurrence},
    weight::records::{Weight, valid_kg},
};

/// One day's estimated composition with when it was kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Metric {
    pub day: Day,
    pub metrics: BodyMetrics,
    pub fetched_at_ms: i64,
}

/// Everything kept for one day, exactly as stored, so Undo can put it back.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub weight: Weight,
    composition: Option<(String, i64)>,
    evidence: Option<(String, String)>,
}

impl Reading {
    /// Whether a composition or a scale measurement depends on this weight.
    pub fn measured(&self) -> bool {
        self.composition.is_some() || self.evidence.is_some()
    }
}

fn occurrence(row: &Row<'_>, index: usize) -> sqlite::Result<Occurrence> {
    row.get::<_, Option<String>>(index)?
        .map(|v| serde_json::from_str(&v).map_err(|_| sqlite::Error::InvalidQuery))
        .transpose()
        .map(Option::unwrap_or_default)
}

/// Every readable weight in day order; an unreadable one is logged and left out.
pub fn weights(connection: &Connection) -> sqlite::Result<Vec<Weight>> {
    let mut statement =
        connection.prepare("SELECT day, kg, logged_at_ms, occurrence FROM weights ORDER BY day")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get(1)?,
            row.get(2)?,
            occurrence(row, 3)?,
        ))
    })?;
    let mut list = Vec::new();
    for row in rows {
        let (day, kg, logged_at_ms, occurrence) = row?;
        match day.parse() {
            Ok(day) if valid_kg(kg) => list.push(Weight {
                day,
                kg,
                logged_at_ms,
                occurrence,
            }),
            _ => log::warn!("weights: dropped unreadable entry for {day}"),
        }
    }
    Ok(list)
}

pub fn weight(connection: &Connection, day: Day) -> sqlite::Result<Option<Weight>> {
    connection
        .query_row(
            "SELECT kg, logged_at_ms, occurrence FROM weights WHERE day=?1",
            [day.to_string()],
            |row| {
                Ok(Weight {
                    day,
                    kg: row.get(0)?,
                    logged_at_ms: row.get(1)?,
                    occurrence: occurrence(row, 2)?,
                })
            },
        )
        .optional()
}

pub(super) fn kg(connection: &Connection, day: Day) -> sqlite::Result<Option<f64>> {
    connection
        .query_row(
            "SELECT kg FROM weights WHERE day=?1",
            [day.to_string()],
            |r| r.get(0),
        )
        .optional()
}

/// Counts every change to the day's weight and composition, including removals.
pub fn revision(connection: &Connection, day: Day) -> sqlite::Result<i64> {
    Ok(connection
        .query_row(
            "SELECT revision FROM weight_revisions WHERE day=?1",
            [day.to_string()],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

/// Keeps `weight` as its day's entry. Only the same weight keeps the
/// composition and scale evidence measured with the previous entry.
pub fn save_weight(connection: &Connection, weight: &Weight) -> sqlite::Result<()> {
    if kg(connection, weight.day)? != Some(weight.kg) {
        drop_estimates(connection, weight.day)?;
    }
    connection.execute(
        "INSERT INTO weights(day,kg,logged_at_ms,occurrence) VALUES(?1,?2,?3,?4)
         ON CONFLICT(day) DO UPDATE SET kg=excluded.kg,
         logged_at_ms=excluded.logged_at_ms,occurrence=excluded.occurrence",
        params![
            weight.day.to_string(),
            weight.kg,
            weight.logged_at_ms,
            occurrence_text(weight.occurrence)?
        ],
    )?;
    Ok(())
}

fn occurrence_text(occurrence: Occurrence) -> sqlite::Result<Option<String>> {
    (occurrence != Occurrence::Logged)
        .then(|| serde_json::to_string(&occurrence))
        .transpose()
        .map_err(|e| sqlite::Error::ToSqlConversionFailure(Box::new(e)))
}

/// Removes everything kept for the day; `false` when it had no weight.
pub fn remove_weight(connection: &Connection, day: Day) -> sqlite::Result<bool> {
    drop_estimates(connection, day)?;
    Ok(connection.execute("DELETE FROM weights WHERE day=?1", [day.to_string()])? == 1)
}

/// The weight row stays, and with it the photos attached to that day.
pub(super) fn drop_estimates(connection: &Connection, day: Day) -> sqlite::Result<()> {
    let day = day.to_string();
    connection.execute("DELETE FROM body_metrics WHERE day=?1", [&day])?;
    connection.execute("DELETE FROM scale_measurements WHERE day=?1", [&day])?;
    Ok(())
}

/// Every readable composition in day order.
pub fn metrics(connection: &Connection) -> sqlite::Result<Vec<Metric>> {
    let mut statement =
        connection.prepare("SELECT day, body, fetched_at_ms FROM body_metrics ORDER BY day")?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get(2)?,
        ))
    })?;
    let mut list = Vec::new();
    for row in rows {
        let (day, body, fetched_at_ms) = row?;
        match (day.parse(), readable(&body)) {
            (Ok(day), Some(metrics)) => list.push(Metric {
                day,
                metrics,
                fetched_at_ms,
            }),
            _ => log::warn!("body_metrics: dropped unreadable entry for {day}"),
        }
    }
    Ok(list)
}

pub fn metric(connection: &Connection, day: Day) -> sqlite::Result<Option<Metric>> {
    let raw: Option<(String, i64)> = connection
        .query_row(
            "SELECT body, fetched_at_ms FROM body_metrics WHERE day=?1",
            [day.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(raw.and_then(|(body, fetched_at_ms)| {
        Some(Metric {
            day,
            metrics: readable(&body)?,
            fetched_at_ms,
        })
    }))
}

fn readable(body: &str) -> Option<BodyMetrics> {
    serde_json::from_str(body).ok().filter(BodyMetrics::valid)
}

/// Keeps a composition that no scale measured, dropping evidence for another.
pub fn save_metric(connection: &Connection, metric: &Metric) -> sqlite::Result<()> {
    connection.execute(
        "DELETE FROM scale_measurements WHERE day=?1",
        [metric.day.to_string()],
    )?;
    write_metric(connection, metric)
}

pub(super) fn write_metric(connection: &Connection, metric: &Metric) -> sqlite::Result<()> {
    let body = serde_json::to_string(&metric.metrics)
        .map_err(|e| sqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    connection.execute(
        "INSERT INTO body_metrics(day,body,fetched_at_ms) VALUES(?1,?2,?3)
         ON CONFLICT(day) DO UPDATE SET body=excluded.body,fetched_at_ms=excluded.fetched_at_ms",
        params![metric.day.to_string(), body, metric.fetched_at_ms],
    )?;
    Ok(())
}

pub fn reading(connection: &Connection, day: Day) -> sqlite::Result<Option<Reading>> {
    let Some(weight) = weight(connection, day)? else {
        return Ok(None);
    };
    let day = day.to_string();
    Ok(Some(Reading {
        weight,
        composition: connection
            .query_row(
                "SELECT body, fetched_at_ms FROM body_metrics WHERE day=?1",
                [&day],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?,
        evidence: connection
            .query_row(
                "SELECT session_id, body FROM scale_measurements WHERE day=?1",
                [&day],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?,
    }))
}

/// Whether the day holds any weight, composition or measurement.
pub fn occupied(connection: &Connection, day: Day) -> sqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM weights WHERE day=?1
          UNION ALL SELECT 1 FROM body_metrics WHERE day=?1
          UNION ALL SELECT 1 FROM scale_measurements WHERE day=?1)",
        [day.to_string()],
        |row| row.get(0),
    )
}

/// Puts a removed reading back on a free day; never replaces another one.
pub fn insert_reading(connection: &Connection, reading: &Reading) -> sqlite::Result<()> {
    let day = reading.weight.day.to_string();
    connection.execute(
        "INSERT INTO weights(day,kg,logged_at_ms,occurrence) VALUES(?1,?2,?3,?4)",
        params![
            day,
            reading.weight.kg,
            reading.weight.logged_at_ms,
            occurrence_text(reading.weight.occurrence)?
        ],
    )?;
    if let Some((body, at)) = &reading.composition {
        connection.execute(
            "INSERT INTO body_metrics(day,body,fetched_at_ms) VALUES(?1,?2,?3)",
            params![day, body, at],
        )?;
    }
    if let Some((session, body)) = &reading.evidence {
        connection.execute(
            "INSERT INTO scale_measurements(day,session_id,body) VALUES(?1,?2,?3)",
            params![day, session, body],
        )?;
    }
    Ok(())
}

/// Unlike normal reads, a backup with one unreadable row is refused.
pub(super) fn validate(connection: &Connection) -> sqlite::Result<()> {
    let count = |table: &str| -> sqlite::Result<i64> {
        connection.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
    };
    if weights(connection)?.len() as i64 != count("weights")?
        || metrics(connection)?.len() as i64 != count("body_metrics")?
    {
        return Err(sqlite::Error::InvalidQuery);
    }
    Ok(())
}
