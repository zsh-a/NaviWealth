//! Daily observations of each source. Sources never share or overwrite a day.

use std::collections::BTreeMap;

use navi_storage::sqlite::{Connection, OptionalExtension, params};

use super::{Error, valid_source};
use crate::{meal::Day, wearable::WearableDay};

pub type Observations = BTreeMap<String, BTreeMap<Day, WearableDay>>;

fn rows(
    connection: &Connection,
    mut accept: impl FnMut(String, Option<(Day, WearableDay)>, String) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut statement = connection.prepare("SELECT source, day, body FROM wearable_days")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let (source, day, body): (String, String, String) = (row.get(0)?, row.get(1)?, row.get(2)?);
        let read = || {
            let date: Day = day.parse().ok()?;
            let value: WearableDay = serde_json::from_str(&body).ok()?;
            (valid_source(&source) && value.day == day && date.to_string() == day)
                .then_some((date, value))
        };
        let value = read();
        accept(source, value, day)?;
    }
    Ok(())
}

/// Every readable day by source; an unreadable one is logged and left out.
pub fn observations(connection: &Connection) -> Result<Observations, Error> {
    let mut result = Observations::new();
    rows(connection, |source, value, day| {
        match value {
            Some((day, value)) => {
                result.entry(source).or_default().insert(day, value);
            }
            None => log::warn!("wearable: unreadable observation at {day}"),
        }
        Ok(())
    })?;
    Ok(result)
}

/// Merges fields into the source's days in one transaction and returns the
/// days that changed. A field missing from `incoming` keeps its value.
pub fn merge(
    connection: &Connection,
    source: &str,
    incoming: BTreeMap<Day, WearableDay>,
    now: i64,
) -> Result<BTreeMap<Day, WearableDay>, Error> {
    if !valid_source(source) {
        return Err(Error::Invalid("observation source"));
    }
    let tx = connection.unchecked_transaction()?;
    let mut changed = BTreeMap::new();
    for (day, row) in incoming {
        let kept: Option<String> = tx
            .query_row(
                "SELECT body FROM wearable_days WHERE source=?1 AND day=?2",
                params![source, row.day],
                |result| result.get(0),
            )
            .optional()?;
        let mut merged = match kept {
            Some(body) => serde_json::from_str(&body)?,
            None => WearableDay {
                day: row.day.clone(),
                ..WearableDay::default()
            },
        };
        if merged.day != row.day {
            return Err(Error::Invalid("observation disagrees with its row"));
        }
        merged.merge_from(&row);
        let updated = tx.execute(
            "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES(?1,?2,?3,?4)
             ON CONFLICT(source,day) DO UPDATE SET body=excluded.body,fetched_at_ms=excluded.fetched_at_ms
             WHERE wearable_days.body <> excluded.body",
            params![source, merged.day, serde_json::to_string(&merged)?, now],
        )?;
        if updated != 0 {
            changed.insert(day, merged);
        }
    }
    tx.commit()?;
    Ok(changed)
}

pub(super) fn validate(connection: &Connection) -> Result<(), Error> {
    let undated: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM wearable_days WHERE typeof(fetched_at_ms)<>'integer')",
        [],
        |r| r.get(0),
    )?;
    if undated {
        return Err(Error::Invalid("wearable observation"));
    }
    rows(connection, |_, value, _| {
        value
            .map(drop)
            .ok_or(Error::Invalid("wearable observation"))
    })
}
