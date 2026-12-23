//! Reviewed scale measurements. A draft waits for the owner's decision; a
//! confirmed one keeps its provenance beside the exact weight and composition.

use std::collections::BTreeMap;

use navi_storage::sqlite::{self, Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::{body, valid_source};
use crate::{
    bodycomp::Algorithm,
    meal::{Day, Occurrence},
    measurement::Measurement,
    weight::records as weight,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
}
impl Device {
    pub fn valid(&self) -> bool {
        !self.id.is_empty()
            && self.id.len() <= 128
            && self.name.len() <= 128
            && !self.id.chars().any(char::is_control)
            && !self.name.chars().any(char::is_control)
    }
}

/// Persistent provenance is distinct from the current runtime authorization lease.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub extension: String,
    pub version: String,
}

impl Source {
    pub fn valid(&self) -> bool {
        valid_source(&self.extension)
            && !self.version.is_empty()
            && self.version.len() <= 128
            && !self.version.chars().any(char::is_control)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preview {
    pub source: Source,
    pub session_id: String,
    pub token: String,
    pub day: Day,
    pub measured_at_ms: i64,
    pub device: Device,
    pub measurement: Measurement,
    pub existing_kg: Option<f64>,
}
impl Preview {
    pub fn valid(&self) -> bool {
        self.session_id.len() == 32
            && self.token.len() == 32
            && self.measured_at_ms > 0
            && self.source.valid()
            && self.device.valid()
            && self.measurement.valid()
            && weight::valid_kg(self.measurement.weight_kg())
            && self.existing_kg.is_none_or(weight::valid_kg)
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Confirmed {
    pub day: Day,
    pub weight_kg: f64,
    pub already_saved: bool,
}

/// An unconfirmed review, tied to the day's revision when measuring began.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub preview: Preview,
    pub revision: i64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub preview: Preview,
    pub confirmed_at_ms: i64,
}

/// Distinguishes absent scale provenance from evidence that cannot be trusted.
#[derive(Clone, Debug, PartialEq)]
pub enum MeasurementEvidence {
    Unattributed,
    Confirmed(Measurement),
    Rejected,
}

/// What a review would do. Confirmation rereads all of these invariants.
pub enum ConfirmationReview {
    AlreadySaved(Confirmed),
    Pending(Box<Preview>),
}

pub fn sql_error(_: sqlite::Error) -> String {
    "Could not save the measurement. Check device storage and try again.".into()
}

/// The day's revision and kept weight, before a measurement begins.
pub fn baseline(connection: &Connection, day: Day) -> sqlite::Result<(i64, Option<f64>)> {
    Ok((body::revision(connection, day)?, body::kg(connection, day)?))
}

pub fn save_draft(connection: &Connection, draft: &Draft) -> Result<(), String> {
    let text = serde_json::to_string(draft).map_err(|_| "Invalid measurement draft")?;
    connection
        .execute(
            "INSERT INTO scale_drafts(session_id,body) VALUES(?1,?2)
             ON CONFLICT(session_id) DO UPDATE SET body=excluded.body",
            params![draft.preview.session_id, text],
        )
        .map_err(sql_error)?;
    Ok(())
}

pub fn discard_draft(connection: &Connection, session_id: &str) -> Result<(), String> {
    connection
        .execute("DELETE FROM scale_drafts WHERE session_id=?1", [session_id])
        .map_err(sql_error)?;
    Ok(())
}

// Keep the original storage schema for backups, but source identity belongs to
// the persisted preview rather than a singleton draft.
pub fn discard_source_drafts(connection: &Connection, source: &str) -> sqlite::Result<()> {
    connection.execute(
        "DELETE FROM scale_drafts WHERE json_extract(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.preview.source.extension')=?1",
        [source],
    )?;
    Ok(())
}

pub fn pending(connection: &Connection, source: &Source) -> Result<Option<Preview>, String> {
    let body: Option<String> = connection
        .query_row(
            "SELECT body FROM scale_drafts
             WHERE json_extract(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.preview.source.extension')=?1
               AND json_extract(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.preview.source.version')=?2",
            [&source.extension, &source.version],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql_error)?;
    body.map(|body| {
        let draft: Draft = serde_json::from_str(&body).map_err(|_| "Invalid measurement draft")?;
        if !draft.preview.valid() || draft.preview.source != *source {
            return Err("Invalid measurement draft".into());
        }
        Ok(draft.preview)
    })
    .transpose()
}

fn draft_body(connection: &Connection, session_id: &str) -> sqlite::Result<Option<String>> {
    connection
        .query_row(
            "SELECT body FROM scale_drafts WHERE session_id=?1",
            [session_id],
            |r| r.get(0),
        )
        .optional()
}

/// Recalculates a draft under `next_token`, invalidating the old token in the
/// same transaction. `live` also requires the reading still on the device.
pub fn reestimate(
    connection: &Connection,
    source: &Source,
    (session_id, token, next_token): (&str, &str, &str),
    algorithm: Algorithm,
    live: Option<Option<&Measurement>>,
) -> Result<Preview, String> {
    let tx = connection
        .unchecked_transaction()
        .map_err(|_| "storage_unavailable")?;
    let body = draft_body(&tx, session_id)
        .map_err(|_| "storage_unavailable")?
        .ok_or("stale_measurement")?;
    let mut draft: Draft = serde_json::from_str(&body).map_err(|_| "stale_measurement")?;
    if !draft.preview.valid()
        || draft.preview.source != *source
        || draft.preview.session_id != session_id
        || draft.preview.token != token
        || live.is_some_and(|latest| latest != Some(&draft.preview.measurement))
        || body::revision(&tx, draft.preview.day).map_err(|_| "storage_unavailable")?
            != draft.revision
    {
        return Err("stale_measurement".into());
    }
    if draft.preview.measurement.algorithm() == Some(algorithm) {
        return Ok(draft.preview);
    }
    draft.preview.measurement = draft
        .preview
        .measurement
        .reestimate(algorithm)
        .ok_or("invalid_algorithm_input")?;
    draft.preview.token = next_token.into();
    let body = serde_json::to_string(&draft).map_err(|_| "invalid_algorithm_input")?;
    tx.execute(
        "UPDATE scale_drafts SET body=?1 WHERE session_id=?2",
        params![body, session_id],
    )
    .map_err(|_| "storage_unavailable")?;
    tx.commit().map_err(|_| "storage_unavailable")?;
    Ok(draft.preview)
}

/// Checks what confirming this review would do, without writing anything.
pub fn review(
    connection: &Connection,
    source: &Source,
    (session_id, token): (&str, &str),
    replace_existing: bool,
) -> Result<ConfirmationReview, String> {
    let kept: Option<String> = connection
        .query_row(
            "SELECT body FROM scale_measurements WHERE session_id=?1",
            [session_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql_error)?;
    if let Some(body) = kept {
        let parsed: Saved = serde_json::from_str(&body).map_err(|_| "Invalid saved measurement")?;
        let saved = saved(
            connection,
            &parsed.preview.day.to_string(),
            session_id,
            &body,
        )?;
        if saved.preview.source != *source || saved.preview.token != token {
            return Err("The review has changed. Review the latest measurement.".into());
        }
        return Ok(ConfirmationReview::AlreadySaved(Confirmed {
            day: saved.preview.day,
            weight_kg: weight::rounded(saved.preview.measurement.weight_kg()),
            already_saved: true,
        }));
    }
    let body = draft_body(connection, session_id)
        .map_err(sql_error)?
        .ok_or("The scale draft is no longer available")?;
    let draft: Draft = serde_json::from_str(&body).map_err(|_| "Invalid scale draft")?;
    let p = &draft.preview;
    if !p.valid() || p.source != *source || p.session_id != session_id || p.token != token {
        return Err("The review has changed. Review the latest measurement.".into());
    }
    let (revision, old) = baseline(connection, p.day).map_err(sql_error)?;
    if revision != draft.revision {
        return Err("Today's weight changed. Start a new measurement before replacing it.".into());
    }
    if old != p.existing_kg {
        return Err("The review no longer matches the kept weight".into());
    }
    if old.is_some() && !replace_existing {
        return Err("Confirm replacement of today's existing weight first".into());
    }
    Ok(ConfirmationReview::Pending(Box::new(draft.preview)))
}

/// Saves the reviewed weight, composition and provenance, and consumes the
/// draft, in one transaction. Repeating a saved confirmation changes nothing.
pub fn confirm(
    connection: &Connection,
    source: &Source,
    review_id: (&str, &str),
    replace_existing: bool,
    now: i64,
) -> Result<Confirmed, String> {
    let tx = connection.unchecked_transaction().map_err(sql_error)?;
    let p = match review(&tx, source, review_id, replace_existing)? {
        ConfirmationReview::AlreadySaved(result) => return Ok(result),
        ConfirmationReview::Pending(preview) => *preview,
    };
    let confirmed = Confirmed {
        day: p.day,
        weight_kg: weight::rounded(p.measurement.weight_kg()),
        already_saved: false,
    };
    body::drop_estimates(&tx, p.day).map_err(sql_error)?;
    body::save_weight(
        &tx,
        &weight::Weight {
            day: p.day,
            kg: confirmed.weight_kg,
            logged_at_ms: p.measured_at_ms,
            occurrence: Occurrence::Logged,
        },
    )
    .map_err(sql_error)?;
    if let Some(metrics) = &p.measurement.metrics {
        body::write_metric(
            &tx,
            &body::Metric {
                day: p.day,
                metrics: metrics.clone(),
                fetched_at_ms: p.measured_at_ms,
            },
        )
        .map_err(sql_error)?;
    }
    let saved = Saved {
        confirmed_at_ms: now.max(p.measured_at_ms),
        preview: p,
    };
    let body = serde_json::to_string(&saved).map_err(|_| "Invalid scale provenance")?;
    tx.execute(
        "INSERT INTO scale_measurements(day,session_id,body) VALUES(?1,?2,?3)",
        params![confirmed.day.to_string(), review_id.0, body],
    )
    .map_err(sql_error)?;
    discard_draft(&tx, review_id.0)?;
    tx.commit().map_err(sql_error)?;
    Ok(confirmed)
}

/// The latest confirmed measurement of one extension, across its versions.
pub fn latest_confirmed(connection: &Connection, extension: &str) -> Option<Preview> {
    let (day, id, body): (String, String, String) = connection
        .query_row(
            "SELECT day,session_id,body FROM scale_measurements WHERE json_extract(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.preview.source.extension')=?1 ORDER BY day DESC LIMIT 1",
            [extension],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok()?;
    Some(saved(connection, &day, &id, &body).ok()?.preview)
}

const EVIDENCE: &str = "SELECT m.day,m.session_id,m.body,w.kg,b.body
     FROM scale_measurements m
     LEFT JOIN weights w ON w.day=m.day
     LEFT JOIN body_metrics b ON b.day=m.day";

type EvidenceRow = (String, String, String, Option<f64>, Option<String>);

fn evidence_row(row: &sqlite::Row<'_>) -> sqlite::Result<EvidenceRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
    ))
}

fn judged((day, id, body, kg, metrics): &EvidenceRow) -> MeasurementEvidence {
    match checked(day, id, body, *kg, metrics.as_deref()) {
        Ok(saved) => MeasurementEvidence::Confirmed(saved.preview.measurement),
        Err(_) => MeasurementEvidence::Rejected,
    }
}

/// Every measured day, with evidence that no longer matches its weight or
/// composition marked as rejected. A day left out has no scale provenance.
pub fn evidence(connection: &Connection) -> sqlite::Result<BTreeMap<Day, MeasurementEvidence>> {
    let mut query = connection.prepare(&format!("{EVIDENCE} ORDER BY m.day"))?;
    let rows = query.query_map([], evidence_row)?;
    let mut days = BTreeMap::new();
    for row in rows {
        let row = row?;
        if let Ok(day) = row.0.parse() {
            days.insert(day, judged(&row));
        }
    }
    Ok(days)
}

pub fn evidence_on(connection: &Connection, day: Day) -> sqlite::Result<MeasurementEvidence> {
    let row = connection
        .query_row(
            &format!("{EVIDENCE} WHERE m.day=?1"),
            [day.to_string()],
            evidence_row,
        )
        .optional()?;
    Ok(row
        .as_ref()
        .map_or(MeasurementEvidence::Unattributed, judged))
}

/// Backup validation ties scale provenance to the exact kept weight and composition.
pub fn validate(connection: &Connection) -> Result<(), String> {
    let mut query = connection.prepare(EVIDENCE).map_err(sql_error)?;
    let rows = query.query_map([], evidence_row).map_err(sql_error)?;
    for row in rows {
        let (day, id, body, kg, metrics) = row.map_err(sql_error)?;
        checked(&day, &id, &body, kg, metrics.as_deref())?;
    }
    Ok(())
}

fn saved(connection: &Connection, day: &str, id: &str, body: &str) -> Result<Saved, String> {
    let (_, _, _, kg, metrics) = connection
        .query_row(&format!("{EVIDENCE} WHERE m.day=?1"), [day], evidence_row)
        .optional()
        .map_err(sql_error)?
        .ok_or("Scale provenance does not match the kept weight")?;
    checked(day, id, body, kg, metrics.as_deref())
}

fn checked(
    day: &str,
    id: &str,
    body: &str,
    kg: Option<f64>,
    metrics: Option<&str>,
) -> Result<Saved, String> {
    let saved: Saved = serde_json::from_str(body).map_err(|_| "Invalid scale provenance")?;
    let p = &saved.preview;
    if !p.valid()
        || p.day.to_string() != day
        || p.session_id != id
        || saved.confirmed_at_ms < p.measured_at_ms
        || kg != Some(weight::rounded(p.measurement.weight_kg()))
    {
        return Err("Scale provenance does not match the kept weight".into());
    }
    let metrics = metrics
        .map(serde_json::from_str)
        .transpose()
        .map_err(|_| "Invalid composition")?;
    if metrics != p.measurement.metrics {
        return Err("Scale provenance does not match the composition".into());
    }
    Ok(saved)
}
