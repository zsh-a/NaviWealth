use super::*;
pub(super) fn validate_restored(connection: &Connection) -> Result<(), String> {
    use navi_health::weight::records::valid_kg;
    for (table, columns) in restore_tables() {
        let kind: String = connection
            .query_row(
                "SELECT type FROM sqlite_schema WHERE name = ?1",
                [table],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if kind != "table" {
            return Err("expected a table".into());
        }
        connection
            .prepare(&format!("SELECT {columns} FROM {table} LIMIT 0"))
            .map_err(|e| e.to_string())?;
    }
    let invalid: bool = connection
        .query_row(
            "SELECT EXISTS(
            SELECT 1 FROM investment_notes WHERE date(day) IS NOT day OR price<=0
        )",
            [],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if invalid {
        return Err("Invalid investment note".into());
    }
    crate::features::reminders::validate(connection)?;
    validate_extensions(connection)?;
    crate::features::records::attachments::validate(connection)?;
    let read = || -> rusqlite::Result<()> {
        let mut statement =
            connection.prepare("SELECT day, kg, logged_at_ms, occurrence FROM weights")?;
        let rows = statement.query_map([], |row| {
            crate::features::health::weights::read_occurrence(row, 3)?;
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, f64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        for row in rows {
            let (day, kg, _) = row?;
            if day.parse::<navi_health::meal::Day>().is_err() || !valid_kg(kg) {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut statement =
            connection.prepare("SELECT source, day, body, fetched_at_ms FROM wearable_days")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?;
        for row in rows {
            let (source, day, body, _) = row?;
            let value: navi_health::wearable::WearableDay =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            if !crate::features::health::wearable::valid_source(&source)
                || !day
                    .parse::<navi_health::meal::Day>()
                    .is_ok_and(|parsed| parsed.to_string() == day)
                || value.day != day
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut statement = connection.prepare("SELECT day, body FROM body_metrics")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (day, body) = row?;
            let value: navi_health::bodycomp::BodyMetrics =
                serde_json::from_str(&body).map_err(|_| rusqlite::Error::InvalidQuery)?;
            if day.parse::<navi_health::meal::Day>().is_err() || !value.valid() {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        let mut statement = connection.prepare("SELECT day, text FROM review_notes")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows {
            let (day, text) = row?;
            if day.parse::<navi_health::meal::Day>().is_err()
                || !crate::features::review::notes::valid(&text)
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
        }
        Ok(())
    };
    read().map_err(|e| e.to_string())?;
    navi_health::store::validate(connection).map_err(|e| e.to_string())?;
    crate::features::health::measurements::validate_saved(connection)?;
    crate::features::dining::validate(connection)?;
    crate::features::assistant::persistence::validate(connection)?;
    crate::features::assistant::persistence::validate_conversation_drafts(connection)?;
    navi_finance::repository::validate(connection).map_err(|e| e.to_string())
}
