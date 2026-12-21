//! Source-scoped measurement sessions and reviewed, atomic health records.
//! The UI carries opaque identifiers; it cannot supply a replacement estimate.
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashSet},
    rc::Rc,
    sync::Arc,
};

use navi_health::{
    bodycomp::Algorithm,
    measurement::{Measurement, UserProfile},
};
use nsh_core::{prelude::*, storage::Storage};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

#[cfg(test)]
use crate::features::health::body_metrics;
use crate::{
    features::{health::weights, settings::preferences as settings},
    infrastructure::{clock, database as db},
};
use navi_health::{meal::Day, weight::records as weight};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
}
impl Device {
    fn valid(&self) -> bool {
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
    fn valid(&self) -> bool {
        navi_extensions::valid_extension_id(&self.extension)
            && !self.version.is_empty()
            && self.version.len() <= 128
            && !self.version.chars().any(char::is_control)
    }
}

#[cfg(test)]
impl Default for Source {
    fn default() -> Self {
        Self {
            extension: "local-measurement".into(),
            version: "1.0.0".into(),
        }
    }
}

/// Measured evidence supplied by an authorized extension. Derived values are
/// deliberately absent; host owns the estimating profile and calculation.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub weight_grams: u32,
    pub resistance_ohm: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Start {
    pub session_id: String,
    pub profile: UserProfile,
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
    fn valid(&self) -> bool {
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
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Draft {
    preview: Preview,
    revision: i64,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Saved {
    preview: Preview,
    confirmed_at_ms: i64,
}
struct Active {
    start: Start,
    device: Device,
    source: Source,
    day: Day,
    revision: i64,
    existing_kg: Option<f64>,
    latest: RefCell<Option<Measurement>>,
    algorithm: Cell<Algorithm>,
}
#[derive(Clone, Default)]
struct Live(Option<Rc<Active>>);
impl PartialEq for Live {
    fn eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}
fn live() -> Signal<Live> {
    global::<Live>()
}

// A failed deletion can leave a stale draft in SQLite. Quarantine it even
// when SQLite is read-only, using the app's separate preferences store.
#[derive(Clone, Default, PartialEq)]
struct DraftQuarantine(HashSet<String>);

fn quarantine_key(source: &Source) -> String {
    format!(
        crate::infrastructure::kv_key!("measurement.draft-quarantine.{}"),
        source.extension
    )
}

fn drafts_quarantined(source: &Source) -> bool {
    global::<DraftQuarantine>().with_untracked(|value| value.0.contains(&source.extension))
        || Storage::get_item(&quarantine_key(source)).is_some()
}

fn quarantine_drafts(source: &Source) {
    global::<DraftQuarantine>().update(|value| {
        value.0.insert(source.extension.clone());
    });
    if Storage::set_item(quarantine_key(source), "1").is_err() {
        log::error!("measurement: could not persist draft quarantine");
    }
}

fn clear_quarantine(source: &Source) {
    Storage::remove_item(&quarantine_key(source));
    global::<DraftQuarantine>().update(|value| {
        value.0.remove(&source.extension);
    });
}

pub(crate) fn random_id() -> Result<String, String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Could not create a measurement session".to_owned())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
fn sql_error(_: rusqlite::Error) -> String {
    "Could not save the measurement. Check device storage and try again.".into()
}
fn revision(c: &Connection, day: Day) -> rusqlite::Result<i64> {
    Ok(c.query_row(
        "SELECT revision FROM weight_revisions WHERE day=?1",
        [day.to_string()],
        |r| r.get(0),
    )
    .optional()?
    .unwrap_or(0))
}
fn weight_on(c: &Connection, day: Day) -> rusqlite::Result<Option<f64>> {
    c.query_row(
        "SELECT kg FROM weights WHERE day=?1",
        [day.to_string()],
        |r| r.get(0),
    )
    .optional()
}

/// Distinguishes absent scale provenance from evidence that cannot be trusted.
#[derive(Clone, PartialEq)]
pub enum MeasurementEvidence {
    Unattributed,
    Confirmed(Measurement),
    Rejected,
}

/// All persisted provenance is decoded and validated once per committed
/// revision. Distinguish an absent source from an unreadable one.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct EvidenceSnapshot(Option<Arc<BTreeMap<Day, MeasurementEvidence>>>);

impl EvidenceSnapshot {
    pub(crate) fn evidence(&self, day: Day) -> MeasurementEvidence {
        self.0
            .as_ref()
            .map_or(MeasurementEvidence::Rejected, |rows| {
                rows.get(&day)
                    .cloned()
                    .unwrap_or(MeasurementEvidence::Unattributed)
            })
    }

    pub(crate) fn composition(
        &self,
        day: Day,
        saved: Option<navi_health::bodycomp::BodyMetrics>,
    ) -> Option<navi_health::bodycomp::BodyMetrics> {
        match self.0.as_ref()?.get(&day) {
            None | Some(MeasurementEvidence::Unattributed) => saved,
            Some(MeasurementEvidence::Confirmed(measurement)) => measurement.metrics.clone(),
            Some(MeasurementEvidence::Rejected) => None,
        }
    }
}

pub(crate) fn observe_changes() {
    global::<EvidenceSnapshot>().with(|_| ());
}

pub(crate) fn evidence_snapshot() -> EvidenceSnapshot {
    global::<EvidenceSnapshot>().get()
}

pub(crate) fn read_snapshot(c: &Connection) -> rusqlite::Result<EvidenceSnapshot> {
    let mut query = c.prepare(
        "SELECT m.day,m.session_id,m.body,w.kg,b.body
         FROM scale_measurements m
         LEFT JOIN weights w ON w.day=m.day
         LEFT JOIN body_metrics b ON b.day=m.day ORDER BY m.day",
    )?;
    let mut rows = query.query([])?;
    let mut evidence = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let day: String = row.get(0)?;
        let Ok(key) = day.parse::<Day>() else {
            continue;
        };
        let id: String = row.get(1)?;
        let body: String = row.get(2)?;
        let kg: Option<f64> = row.get(3)?;
        let metrics: Option<String> = row.get(4)?;
        let observation = validate_evidence(&day, &id, &body, kg, metrics.as_deref())
            .map_or(MeasurementEvidence::Rejected, |saved| {
                MeasurementEvidence::Confirmed(saved.preview.measurement)
            });
        evidence.insert(key, observation);
    }
    Ok(EvidenceSnapshot(Some(evidence.into())))
}

pub(crate) fn publish_snapshot(snapshot: EvidenceSnapshot) {
    global::<EvidenceSnapshot>().set(snapshot);
}

/// Read only the day affected by a committed transaction. Publishing inside
/// the owning signal avoids cloning the whole index unless a worker still
/// retains its previous immutable revision.
pub(crate) enum EvidenceUpdate {
    Replace(EvidenceSnapshot),
    Day(Day, MeasurementEvidence),
}

pub(crate) fn read_day_update(c: &Connection, day: Day) -> rusqlite::Result<EvidenceUpdate> {
    if global::<EvidenceSnapshot>().with_untracked(|snapshot| snapshot.0.is_none()) {
        return Ok(EvidenceUpdate::Replace(read_snapshot(c)?));
    }
    Ok(EvidenceUpdate::Day(day, read_day_evidence(c, day)?))
}

pub(crate) fn publish_update(update: EvidenceUpdate) {
    match update {
        EvidenceUpdate::Replace(snapshot) => publish_snapshot(snapshot),
        EvidenceUpdate::Day(day, evidence) => {
            let signal = global::<EvidenceSnapshot>();
            if signal.with_untracked(|snapshot| snapshot.evidence(day) == evidence) {
                return;
            }
            signal.update(|snapshot| {
                if let Some(rows) = snapshot.0.as_mut() {
                    if evidence == MeasurementEvidence::Unattributed {
                        Arc::make_mut(rows).remove(&day);
                    } else {
                        Arc::make_mut(rows).insert(day, evidence);
                    }
                }
            });
        }
    }
}

/// Read-only projection over the exact committed evidence, without a SQLite
/// statement on render or on a worker's per-day series calculation.
pub fn evidence_on(day: Day) -> MeasurementEvidence {
    evidence_snapshot().evidence(day)
}

/// Returns only confirmed evidence, retaining its original precision and profile.
pub fn measurement_on(day: Day) -> Option<navi_health::measurement::Measurement> {
    match evidence_on(day) {
        MeasurementEvidence::Confirmed(measurement) => Some(measurement),
        MeasurementEvidence::Unattributed | MeasurementEvidence::Rejected => None,
    }
}

/// Latest confirmed observation from this extension, including earlier package
/// revisions. A different source can never read the measured profile here.
pub(crate) fn latest_confirmed(source: &Source) -> Option<Preview> {
    let _ = weights::latest_until(clock::today());
    db::with(|c| {
        let tx = c.unchecked_transaction().ok()?;
        let (day, id, body): (String, String, String) = tx
            .query_row(
                "SELECT day,session_id,body FROM scale_measurements WHERE json_extract(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.preview.source.extension')=?1 ORDER BY day DESC LIMIT 1",
                [&source.extension],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .ok()?;
        let preview = validate_record(&tx, &day, &id, &body).ok()?.preview;
        tx.commit().ok()?;
        Some(preview)
    })
    .flatten()
}

fn read_day_evidence(c: &Connection, day: Day) -> rusqlite::Result<MeasurementEvidence> {
    let key = day.to_string();
    let row: Option<(String, String, Option<f64>, Option<String>)> = c
        .query_row(
            "SELECT m.session_id,m.body,w.kg,b.body FROM scale_measurements m
         LEFT JOIN weights w ON w.day=m.day LEFT JOIN body_metrics b ON b.day=m.day
         WHERE m.day=?1",
            [&key],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    Ok(match row {
        None => MeasurementEvidence::Unattributed,
        Some((id, body, kg, metrics)) => {
            validate_evidence(&key, &id, &body, kg, metrics.as_deref())
                .map_or(MeasurementEvidence::Rejected, |saved| {
                    MeasurementEvidence::Confirmed(saved.preview.measurement)
                })
        }
    })
}

#[cfg(test)]
fn evidence_on_in(c: &Connection, day: Day) -> MeasurementEvidence {
    read_day_evidence(c, day).unwrap_or(MeasurementEvidence::Rejected)
}

/// Starts a fresh foreground session, snapshotting the owner profile and today's entry.
/// Starting a new session retires old pending decisions and callback identifiers.
pub fn begin(source: &Source, device: Device) -> Result<Start, String> {
    if !source.valid() || !device.valid() {
        return Err("Invalid scale identity".into());
    }
    let profile = UserProfile {
        height_cm: settings::height_cm()
            .ok_or("Set height in Body profile before connecting the scale")?,
        age_years: settings::age_years()
            .ok_or("Set date of birth in Body profile before connecting the scale")?,
        sex: settings::sex().ok_or("Set sex in Body profile before connecting the scale")?,
    };
    let algorithm = settings::scale_algorithm();
    if !profile.valid() {
        return Err("Check the body profile".into());
    }
    let start = Start {
        session_id: random_id()?,
        profile,
    };
    let day = clock::today();
    let (baseline, existing_kg) = db::with(|c| -> rusqlite::Result<_> {
        let tx = c.unchecked_transaction()?;
        let result = (revision(&tx, day)?, weight_on(&tx, day)?);
        discard_source_drafts(&tx, &source.extension)?;
        tx.commit()?;
        Ok(result)
    })
    .ok_or("Local data unavailable")?
    .map_err(sql_error)?;
    // Only this source's old drafts and obsolete revisions were retired.
    clear_quarantine(source);
    live().set(Live(Some(Rc::new(Active {
        start: start.clone(),
        device,
        source: source.clone(),
        day,
        revision: baseline,
        existing_kg,
        latest: RefCell::new(None),
        algorithm: Cell::new(algorithm),
    }))));
    Ok(start)
}

/// Publishes normalized evidence for the exact current session. Null retires a
/// moving/unstable candidate without closing the session.
pub fn publish(
    source: &Source,
    session_id: &str,
    evidence: Option<Evidence>,
) -> Result<Option<Preview>, String> {
    let active = live()
        .get_untracked()
        .0
        .filter(|active| active.start.session_id == session_id && active.source == *source)
        .ok_or("The measurement session has ended")?;
    if clock::today() != active.day {
        invalidate(source, session_id)?;
        return Err("The day changed. Start a new measurement.".into());
    }
    let clear = || {
        active.latest.replace(None);
        delete_draft(session_id).inspect_err(|_| {
            quarantine_drafts(source);
            stop_session(session_id);
        })
    };
    let Some(evidence) = evidence else {
        clear()?;
        return Ok(None);
    };
    let Some(measurement) = Measurement::from_evidence(
        evidence.weight_grams,
        evidence.resistance_ohm,
        &active.start.profile,
        active.algorithm.get(),
    ) else {
        invalidate(source, session_id)?;
        return Err("The device sent an invalid measurement".into());
    };
    if let Some(preview) =
        pending(source)?.filter(|p| p.session_id == session_id && p.measurement == measurement)
    {
        return Ok(Some(preview));
    }
    // Retire the previous review token before writing changed evidence.
    clear()?;
    let preview = Preview {
        source: source.clone(),
        session_id: session_id.into(),
        token: random_id()?,
        day: active.day,
        measured_at_ms: clock::now_ms(),
        device: active.device.clone(),
        measurement,
        existing_kg: active.existing_kg,
    };
    let draft = Draft {
        preview: preview.clone(),
        revision: active.revision,
    };
    let body = serde_json::to_string(&draft).map_err(|_| "Invalid measurement draft")?;
    db::with(|c| c.execute("INSERT INTO scale_drafts(session_id,body) VALUES(?1,?2) ON CONFLICT(session_id) DO UPDATE SET body=excluded.body", params![session_id,body])).ok_or("Local data unavailable")?.map_err(sql_error)?;
    active.latest.replace(Some(preview.measurement.clone()));
    Ok(Some(preview))
}

// Keep the original storage schema for backups, but source identity belongs to
// the persisted preview rather than a singleton draft.
pub(crate) fn discard_source_drafts(c: &Connection, source: &str) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM scale_drafts WHERE json_extract(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.preview.source.extension')=?1",
        [source],
    )?;
    Ok(())
}

fn pending_in(c: &Connection, source: &Source) -> Result<Option<Preview>, String> {
    let body: Option<String> = c.query_row(
        "SELECT body FROM scale_drafts
         WHERE json_extract(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.preview.source.extension')=?1
           AND json_extract(CASE WHEN json_valid(body) THEN body ELSE '{}' END,'$.preview.source.version')=?2",
        [&source.extension, &source.version],
        |r| r.get(0),
    ).optional().map_err(sql_error)?;
    body.map(|body| {
        let draft: Draft = serde_json::from_str(&body).map_err(|_| "Invalid measurement draft")?;
        if !draft.preview.valid() || draft.preview.source != *source {
            return Err("Invalid measurement draft".into());
        }
        Ok(draft.preview)
    })
    .transpose()
}

/// A completed review survives app restart; no live session is restored.
pub fn pending(source: &Source) -> Result<Option<Preview>, String> {
    if drafts_quarantined(source) {
        return Ok(None);
    }
    db::with(|c| pending_in(c, source)).ok_or("Local data unavailable")?
}

/// Re-estimation only replaces a draft. The old token is invalidated in the
/// same transaction; saved weight, composition, time and profile stay intact.
pub fn reestimate(
    source: &Source,
    session_id: &str,
    token: &str,
    algorithm: Algorithm,
) -> Result<Preview, String> {
    if drafts_quarantined(source) {
        return Err("stale_measurement".into());
    }
    let active = live()
        .get_untracked()
        .0
        .filter(|a| a.start.session_id == session_id && a.source == *source);
    let expected = active.as_ref().and_then(|a| a.latest.borrow().clone());
    let preview = db::with(|c| {
        reestimate_for(
            c,
            source,
            session_id,
            token,
            algorithm,
            expected.as_ref(),
            active.is_some(),
        )
    })
    .ok_or("storage_unavailable")??;
    if let Some(active) = active {
        active.algorithm.set(algorithm);
        active.latest.replace(Some(preview.measurement.clone()));
    }
    Ok(preview)
}

fn reestimate_for(
    c: &Connection,
    source: &Source,
    session_id: &str,
    token: &str,
    algorithm: Algorithm,
    expected: Option<&Measurement>,
    live: bool,
) -> Result<Preview, String> {
    let tx = c
        .unchecked_transaction()
        .map_err(|_| "storage_unavailable")?;
    let body: String = tx
        .query_row(
            "SELECT body FROM scale_drafts WHERE session_id=?1",
            [session_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|_| "storage_unavailable")?
        .ok_or("stale_measurement")?;
    let mut draft: Draft = serde_json::from_str(&body).map_err(|_| "stale_measurement")?;
    if !draft.preview.valid()
        || draft.preview.source != *source
        || draft.preview.session_id != session_id
        || draft.preview.token != token
        || (live && expected != Some(&draft.preview.measurement))
        || revision(&tx, draft.preview.day).map_err(|_| "storage_unavailable")? != draft.revision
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
    draft.preview.token = random_id()?;
    let body = serde_json::to_string(&draft).map_err(|_| "invalid_algorithm_input")?;
    tx.execute(
        "UPDATE scale_drafts SET body=?1 WHERE session_id=?2",
        params![body, session_id],
    )
    .map_err(|_| "storage_unavailable")?;
    tx.commit().map_err(|_| "storage_unavailable")?;
    Ok(draft.preview)
}

fn owns_session(source: &Source, session_id: &str) -> Result<bool, String> {
    if live()
        .get_untracked()
        .0
        .is_some_and(|active| active.source == *source && active.start.session_id == session_id)
    {
        return Ok(true);
    }
    Ok(pending(source)?.is_some_and(|p| p.session_id == session_id))
}

/// Cancels exactly this source's session and its pending review.
pub fn cancel(source: &Source, session_id: &str) -> Result<(), String> {
    if owns_session(source, session_id)? {
        delete_draft(session_id)?;
        stop_session(session_id);
    }
    Ok(())
}

/// Quarantine a failed deletion so invalid evidence cannot become confirmable.
pub fn invalidate(source: &Source, session_id: &str) -> Result<(), String> {
    if owns_session(source, session_id)? {
        stop_session(session_id);
        delete_draft(session_id).inspect_err(|_| quarantine_drafts(source))?;
    }
    Ok(())
}

fn delete_draft(session_id: &str) -> Result<(), String> {
    db::with(|c| c.execute("DELETE FROM scale_drafts WHERE session_id=?1", [session_id]))
        .ok_or("Local data unavailable")?
        .map_err(sql_error)?;
    Ok(())
}

/// Stop live publications while retaining an already prepared local review.
pub fn pause(source: &Source, session_id: &str) {
    if live()
        .get_untracked()
        .0
        .is_some_and(|active| active.source == *source && active.start.session_id == session_id)
    {
        stop_session(session_id);
    }
}

/// The page lease was replaced or the database restored. No previous
/// publisher retains a live session, but a valid draft may be reviewed again.
pub(crate) fn clear_live() {
    live().set(Live::default());
}

fn stop_session(session_id: &str) {
    if live()
        .get_untracked()
        .0
        .is_some_and(|a| a.start.session_id == session_id)
    {
        live().set(Live::default());
    }
}

/// Confirms the Rust-owned review. Same-day replacement is an explicit UI decision.
pub fn confirm(
    source: &Source,
    session_id: &str,
    token: &str,
    replace_existing: bool,
) -> Result<Confirmed, String> {
    if drafts_quarantined(source) {
        return Err("The measurement is no longer stable".into());
    }
    if let Some(active) = live()
        .get_untracked()
        .0
        .filter(|a| a.start.session_id == session_id && a.source == *source)
    {
        let pending = pending(source)?.ok_or("The measurement is no longer stable")?;
        let latest = active.latest.borrow();
        if latest.as_ref() != Some(&pending.measurement) {
            return Err("The measurement has changed. Wait for a stable reading.".into());
        }
    }
    let result = db::with(|c| {
        confirm_for(
            c,
            source,
            session_id,
            token,
            replace_existing,
            clock::now_ms(),
        )
    })
    .ok_or("Local data unavailable")??;
    if live()
        .get_untracked()
        .0
        .is_some_and(|a| a.start.session_id == session_id)
    {
        live().set(Live::default());
    }
    weights::reflect_day(result.day);
    if !result.already_saved
        && let Some(entry) = weights::on(result.day)
    {
        crate::extension_host::runtime::emissions::record(
            navi_extensions::ConfirmedRecordKind::Weight,
            move || weights::on(entry.day) == Some(entry),
        );
    }
    Ok(result)
}
/// Host confirmation uses a native-owned snapshot; the final transaction
/// rereads all of these invariants after the owner's decision.
pub(crate) enum ConfirmationReview {
    AlreadySaved(Confirmed),
    Pending(Box<Preview>),
}

fn confirmation_review_in(
    c: &Connection,
    source: &Source,
    session_id: &str,
    token: &str,
    replace_existing: bool,
) -> Result<ConfirmationReview, String> {
    let kept: Option<String> = c
        .query_row(
            "SELECT body FROM scale_measurements WHERE session_id=?1",
            [session_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql_error)?;
    if let Some(body) = kept {
        let parsed: Saved = serde_json::from_str(&body).map_err(|_| "Invalid saved measurement")?;
        let saved = validate_record(c, &parsed.preview.day.to_string(), session_id, &body)?;
        if !saved.preview.valid()
            || saved.preview.source != *source
            || saved.preview.session_id != session_id
            || saved.preview.token != token
        {
            return Err("The review has changed. Review the latest measurement.".into());
        }
        return Ok(ConfirmationReview::AlreadySaved(Confirmed {
            day: saved.preview.day,
            weight_kg: weight::rounded(saved.preview.measurement.weight_kg()),
            already_saved: true,
        }));
    }
    let body: String = c
        .query_row(
            "SELECT body FROM scale_drafts WHERE session_id=?1",
            [session_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(sql_error)?
        .ok_or("The scale draft is no longer available")?;
    let draft: Draft = serde_json::from_str(&body).map_err(|_| "Invalid scale draft")?;
    let p = &draft.preview;
    if !p.valid() || p.source != *source || p.session_id != session_id || p.token != token {
        return Err("The review has changed. Review the latest measurement.".into());
    }
    if revision(c, p.day).map_err(sql_error)? != draft.revision {
        return Err("Today's weight changed. Start a new measurement before replacing it.".into());
    }
    let old = weight_on(c, p.day).map_err(sql_error)?;
    if old != p.existing_kg {
        return Err("The review no longer matches the kept weight".into());
    }
    if old.is_some() && !replace_existing {
        return Err("Confirm replacement of today's existing weight first".into());
    }
    Ok(ConfirmationReview::Pending(Box::new(draft.preview)))
}

pub(crate) fn confirmation_review(
    source: &Source,
    session_id: &str,
    token: &str,
    replace_existing: bool,
) -> Result<ConfirmationReview, String> {
    if drafts_quarantined(source) {
        return Err("The measurement is no longer stable".into());
    }
    db::with(|c| {
        let tx = c.unchecked_transaction().map_err(sql_error)?;
        let result = confirmation_review_in(&tx, source, session_id, token, replace_existing)?;
        tx.commit().map_err(sql_error)?;
        Ok(result)
    })
    .ok_or("Local data unavailable")?
}

fn confirm_for(
    c: &Connection,
    source: &Source,
    session_id: &str,
    token: &str,
    replace_existing: bool,
    now: i64,
) -> Result<Confirmed, String> {
    let tx = c.unchecked_transaction().map_err(sql_error)?;
    let preview = match confirmation_review_in(&tx, source, session_id, token, replace_existing)? {
        ConfirmationReview::AlreadySaved(result) => return Ok(result),
        ConfirmationReview::Pending(preview) => preview,
    };
    let p = preview.as_ref();
    let kg = weight::rounded(p.measurement.weight_kg());
    tx.execute("INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,?3) ON CONFLICT(day) DO UPDATE SET kg=excluded.kg,logged_at_ms=excluded.logged_at_ms,occurrence=NULL", params![p.day.to_string(),kg,p.measured_at_ms]).map_err(sql_error)?;
    tx.execute("DELETE FROM body_metrics WHERE day=?1", [p.day.to_string()])
        .map_err(sql_error)?;
    if let Some(metrics) = &p.measurement.metrics {
        let body = serde_json::to_string(metrics).map_err(|_| "Invalid composition")?;
        tx.execute(
            "INSERT INTO body_metrics(day,body,fetched_at_ms) VALUES(?1,?2,?3)",
            params![p.day.to_string(), body, p.measured_at_ms],
        )
        .map_err(sql_error)?;
    }
    let saved = Saved {
        preview: p.clone(),
        confirmed_at_ms: now.max(p.measured_at_ms),
    };
    let body = serde_json::to_string(&saved).map_err(|_| "Invalid scale provenance")?;
    tx.execute("INSERT INTO scale_measurements(day,session_id,body) VALUES(?1,?2,?3) ON CONFLICT(day) DO UPDATE SET session_id=excluded.session_id,body=excluded.body", params![p.day.to_string(),session_id,body]).map_err(sql_error)?;
    tx.execute("DELETE FROM scale_drafts WHERE session_id=?1", [session_id])
        .map_err(sql_error)?;
    tx.commit().map_err(sql_error)?;
    Ok(Confirmed {
        day: p.day,
        weight_kg: kg,
        already_saved: false,
    })
}

/// Called inside the same transaction as a manual/capture weight change.
/// Compare before updating the weight row. The same displayed weight preserves its evidence.
pub fn reconcile_weight_in_transaction(
    c: &Connection,
    day: &str,
    new_kg: Option<f64>,
) -> rusqlite::Result<()> {
    let old: Option<f64> = c
        .query_row("SELECT kg FROM weights WHERE day=?1", [day], |r| r.get(0))
        .optional()?;
    if old != new_kg {
        c.execute("DELETE FROM body_metrics WHERE day=?1", [day])?;
        c.execute("DELETE FROM scale_measurements WHERE day=?1", [day])?;
    }
    Ok(())
}

/// Backup validation ties scale provenance to the exact kept weight and composition.
pub(crate) fn validate_saved(c: &Connection) -> Result<(), String> {
    let mut query = c
        .prepare("SELECT day,session_id,body FROM scale_measurements")
        .map_err(sql_error)?;
    let rows = query
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(sql_error)?;
    for row in rows {
        let (day, id, body) = row.map_err(sql_error)?;
        validate_record(c, &day, &id, &body)?;
    }
    Ok(())
}

fn validate_record(c: &Connection, day: &str, id: &str, body: &str) -> Result<Saved, String> {
    let kg: Option<f64> = c
        .query_row("SELECT kg FROM weights WHERE day=?1", [day], |row| {
            row.get(0)
        })
        .optional()
        .map_err(sql_error)?;
    let metrics: Option<String> = c
        .query_row("SELECT body FROM body_metrics WHERE day=?1", [day], |row| {
            row.get(0)
        })
        .optional()
        .map_err(sql_error)?;
    validate_evidence(day, id, body, kg, metrics.as_deref())
}

fn validate_evidence(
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

pub(crate) fn algorithm_name(algorithm: Algorithm) -> &'static str {
    match algorithm {
        Algorithm::Segal => "Segal BIA",
        Algorithm::Wu2015 => "Wu 2015",
        Algorithm::Sun2003 => "Sun 2003",
    }
}

pub(crate) fn algorithm_description(algorithm: Algorithm) -> &'static str {
    match algorithm {
        Algorithm::Segal => crate::i18n::s().algorithm_segal_note,
        Algorithm::Wu2015 => crate::i18n::s().algorithm_wu_note,
        Algorithm::Sun2003 => crate::i18n::s().algorithm_sun_note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use navi_health::bodycomp::Sex;
    fn reestimate_in(
        c: &Connection,
        id: &str,
        token: &str,
        algorithm: Algorithm,
        expected: Option<&Measurement>,
        live: bool,
    ) -> Result<Preview, String> {
        reestimate_for(c, &Source::default(), id, token, algorithm, expected, live)
    }
    fn confirm_in(
        c: &Connection,
        id: &str,
        token: &str,
        replace: bool,
        now: i64,
    ) -> Result<Confirmed, String> {
        confirm_for(c, &Source::default(), id, token, replace, now)
    }

    #[component]
    fn UnavailableDatabaseProbe() -> impl IntoElement {
        let day = "2026-11-18".parse().unwrap();
        assert!(db::with(|_| ()).is_none());
        assert!(matches!(evidence_on(day), MeasurementEvidence::Rejected));
        assert!(measurement_on(day).is_none());
        text("Unavailable database rejected")
    }

    #[test]
    fn unavailable_database_is_rejected_rather_than_unattributed() {
        let config =
            nsh_engine::EngineConfig::new(nsh_engine::Root::of::<UnavailableDatabaseProbe>());
        let mut app = nsh_testing::Headless::start(config).unwrap();
        app.wait_for("Unavailable database rejected").unwrap();
    }

    #[component]
    fn SessionProbe() -> impl IntoElement {
        db::open().unwrap();
        settings::load().unwrap();
        weights::load().unwrap();
        body_metrics::load().unwrap();
        let first = pending(&Source::default()).unwrap();
        let id = signal(
            first
                .as_ref()
                .map(|p| p.session_id.clone())
                .unwrap_or_default(),
        );
        let reviewed = signal(first);
        let status = signal("Ready".to_owned());
        view()
            .gap_2()
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Begin"))
                    .on_press(move || {
                        match begin(
                            &Source::default(),
                            Device {
                                id: "device".into(),
                                name: "AFU-WL".into(),
                            },
                        ) {
                            Ok(start) => {
                                id.set(start.session_id);
                                reviewed.set(None);
                                status.set("Started".into());
                            }
                            Err(e) => status.set(e),
                        }
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Stable"))
                    .on_press(move || {
                        match publish(
                            &Source::default(),
                            &id.get_untracked(),
                            Some(Evidence {
                                weight_grams: 58_050,
                                resistance_ohm: None,
                            }),
                        ) {
                            Ok(Some(p)) => {
                                reviewed.set(Some(p));
                                status.set("Review".into());
                            }
                            Ok(None) => status.set("No reading".into()),
                            Err(e) => status.set(e),
                        }
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Duplicate stable"))
                    .on_press(move || {
                        let old = reviewed.get_untracked().unwrap();
                        let same = publish(
                            &Source::default(),
                            &id.get_untracked(),
                            Some(Evidence {
                                weight_grams: old.measurement.weight_grams,
                                resistance_ohm: old.measurement.resistance_ohm,
                            }),
                        )
                        .unwrap()
                        .unwrap();
                        status.set(
                            if same.token == old.token {
                                "Same review token"
                            } else {
                                "Different token"
                            }
                            .into(),
                        );
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Moving"))
                    .on_press(move || {
                        assert!(
                            publish(&Source::default(), &id.get_untracked(), None)
                                .unwrap()
                                .is_none()
                        );
                        status.set("Review retired".into());
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Composition"))
                    .on_press(move || {
                        let p = publish(
                            &Source::default(),
                            &id.get_untracked(),
                            Some(Evidence {
                                weight_grams: 58_050,
                                resistance_ohm: Some(517.0),
                            }),
                        )
                        .unwrap()
                        .unwrap();
                        reviewed.set(Some(p));
                        status.set("Composition review".into());
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Change profile"))
                    .on_press(move || {
                        let year = crate::infrastructure::clock::today().0.year() - 45;
                        settings::edit(|s| {
                            s.height_cm = Some(180);
                            s.birth_date = Some(Day(jiff::civil::date(year, 1, 1)));
                            s.sex = Some(Sex::Female);
                        })
                        .unwrap();
                        status.set("Profile changed".into());
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Check frozen measurement"))
                    .on_press(move || {
                        let p = reviewed.get_untracked().unwrap();
                        let kept = measurement_on(p.day);
                        status.set(
                            if kept == Some(p.measurement) {
                                "Original measurement retained"
                            } else {
                                "No matching measurement"
                            }
                            .into(),
                        );
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Bad packet"))
                    .on_press(move || {
                        let result = publish(
                            &Source::default(),
                            &id.get_untracked(),
                            Some(Evidence {
                                weight_grams: 0,
                                resistance_ohm: None,
                            }),
                        );
                        status.set(
                            if result.is_err() {
                                "Packet rejected"
                            } else {
                                "Unexpected"
                            }
                            .into(),
                        );
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Pause"))
                    .on_press(move || {
                        pause(&Source::default(), &id.get_untracked());
                        status.set("Paused".into());
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Check retained review"))
                    .on_press(move || {
                        status.set(if pending(&Source::default()).unwrap().is_some() {
                            "Retained review".into()
                        } else {
                            "No retained review".into()
                        });
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Cancel"))
                    .on_press(move || {
                        cancel(&Source::default(), &id.get_untracked()).unwrap();
                        status.set("Cancelled".into());
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Confirm"))
                    .on_press(move || {
                        let p = reviewed.get_untracked().unwrap();
                        status.set(
                            match confirm(&Source::default(), &p.session_id, &p.token, true) {
                                Ok(r) => format!("Saved:{}:{}", r.already_saved, r.weight_kg),
                                Err(_) => "Confirmation rejected".into(),
                            },
                        );
                    }),
            )
            .child(text(move || status.get()))
    }
    fn probe(dir: &std::path::Path) -> nsh_testing::Headless {
        probe_with_storage(dir, profile_storage())
    }
    fn profile_storage() -> std::sync::Arc<nsh_testing::MemoryStorage> {
        nsh_testing::MemoryStorage::new(vec![(
            "fixture.settings".into(),
            serde_json::json!({"height_cm":170,"birth_date":"2003-01-01","sex":"male"}).to_string(),
        )])
    }
    fn probe_with_storage(
        dir: &std::path::Path,
        storage: std::sync::Arc<nsh_testing::MemoryStorage>,
    ) -> nsh_testing::Headless {
        let mut config = nsh_engine::EngineConfig::new(nsh_engine::Root::of::<SessionProbe>());
        config.data_dir = Some(dir.to_path_buf());
        config.storage = Some(storage);
        let mut app = nsh_testing::Headless::start(config).unwrap();
        app.wait_for("Ready").unwrap();
        app
    }
    #[test]
    fn native_session_rejects_bad_packets_and_late_callbacks_without_saving() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = probe(dir.path());
        app.press("Begin").unwrap();
        app.press("Stable").unwrap();
        app.wait_for("Review").unwrap();
        app.press("Bad packet").unwrap();
        app.wait_for("Packet rejected").unwrap();
        app.press("Confirm").unwrap();
        app.wait_for("Confirmation rejected").unwrap();
        app.press("Begin").unwrap();
        app.press("Stable").unwrap();
        app.press("Cancel").unwrap();
        app.press("Stable").unwrap();
        app.wait_for("The measurement session has ended").unwrap();
        app.press("Confirm").unwrap();
        app.wait_for("Confirmation rejected").unwrap();
    }
    #[test]
    fn duplicate_evidence_reuses_token_and_moving_evidence_retires_review() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = probe(dir.path());
        app.press("Begin").unwrap();
        app.press("Stable").unwrap();
        app.wait_for("Review").unwrap();
        app.press("Duplicate stable").unwrap();
        app.wait_for("Same review token").unwrap();
        app.press("Moving").unwrap();
        app.wait_for("Review retired").unwrap();
        app.press("Confirm").unwrap();
        app.wait_for("Confirmation rejected").unwrap();
        app.press("Stable").unwrap();
        app.wait_for("Review").unwrap();
        app.press("Confirm").unwrap();
        app.wait_for("Saved:false:58.1").unwrap();
    }

    #[component]
    fn AlgorithmPreferenceProbe() -> impl IntoElement {
        db::open().unwrap();
        settings::load().unwrap();
        assert_eq!(settings::scale_algorithm(), Algorithm::Segal);
        let original = (
            settings::height_cm(),
            settings::age_years(),
            settings::sex(),
        );
        settings::edit(|s| s.scale_algorithm = Algorithm::Wu2015).unwrap();
        settings::load().unwrap();
        assert_eq!(settings::scale_algorithm(), Algorithm::Wu2015);
        assert_eq!(
            (
                settings::height_cm(),
                settings::age_years(),
                settings::sex()
            ),
            original
        );
        text("Preference preserved")
    }

    #[component]
    fn ReopenedPreferenceProbe() -> impl IntoElement {
        db::open().unwrap();
        settings::load().unwrap();
        assert_eq!(settings::scale_algorithm(), Algorithm::Wu2015);
        assert_eq!(settings::height_cm(), Some(170));
        text("Reopened")
    }

    #[test]
    fn algorithm_preference_defaults_unknown_without_replacing_body_profile() {
        for value in [
            serde_json::json!(null),
            serde_json::json!("unknown"),
            serde_json::json!(42),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let mut config =
                nsh_engine::EngineConfig::new(nsh_engine::Root::of::<AlgorithmPreferenceProbe>());
            config.data_dir = Some(dir.path().into());
            config.storage = Some(nsh_testing::MemoryStorage::new(vec![(
                "fixture.settings".into(), serde_json::json!({"height_cm":170,"birth_date":"2000-01-01","sex":"male","scale_algorithm":value}).to_string()
            )]));
            let mut app = nsh_testing::Headless::start(config).unwrap();
            app.wait_for("Preference preserved").unwrap();
            drop(app);
            let mut config =
                nsh_engine::EngineConfig::new(nsh_engine::Root::of::<ReopenedPreferenceProbe>());
            config.data_dir = Some(dir.path().into());
            let mut reopened = nsh_testing::Headless::start(config).unwrap();
            reopened.wait_for("Reopened").unwrap();
        }
    }

    #[test]
    fn a_failed_invalidation_deletion_cannot_restore_the_old_draft() {
        let dir = tempfile::tempdir().unwrap();
        let storage = profile_storage();
        let mut app = probe_with_storage(dir.path(), storage.clone());
        app.press("Begin").unwrap();
        app.press("Stable").unwrap();
        app.wait_for("Review").unwrap();
        let db = Connection::open_with_flags(
            dir.path().join("naviwealth-v1.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE,
        )
        .unwrap();
        db.execute_batch(
            "CREATE TRIGGER fail_delete BEFORE DELETE ON scale_drafts
             BEGIN SELECT RAISE(ABORT, 'temporary write failure'); END;",
        )
        .unwrap();
        app.press("Bad packet").unwrap();
        app.wait_for("Packet rejected").unwrap();
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM scale_drafts", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        app.press("Check retained review").unwrap();
        app.wait_for("No retained review").unwrap();
        app.press("Confirm").unwrap();
        app.wait_for("Confirmation rejected").unwrap();
        drop(app);

        db.execute_batch("DROP TRIGGER fail_delete").unwrap();
        let mut app = probe_with_storage(dir.path(), storage);
        app.press("Check retained review").unwrap();
        app.wait_for("No retained review").unwrap();
        app.press("Begin").unwrap();
        app.press("Stable").unwrap();
        app.wait_for("Review").unwrap();
        app.press("Confirm").unwrap();
        app.wait_for("Saved:false:58.1").unwrap();
    }
    #[test]
    fn completed_review_survives_restart_and_pause_blocks_notifications() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = probe(dir.path());
        app.press("Begin").unwrap();
        app.press("Stable").unwrap();
        app.press("Pause").unwrap();
        app.press("Stable").unwrap();
        app.wait_for("The measurement session has ended").unwrap();
        drop(app);
        let mut app = probe(dir.path());
        app.press("Confirm").unwrap();
        app.wait_for("Saved:false:58.1").unwrap();
        app.press("Confirm").unwrap();
        app.wait_for("Saved:true:58.1").unwrap();
    }
    #[test]
    fn confirmed_measurement_keeps_frozen_profile_and_metrics_after_settings_change() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = probe(dir.path());
        app.press("Begin").unwrap();
        app.press("Stable").unwrap();
        app.press("Composition").unwrap();
        app.wait_for("Composition review").unwrap();
        app.press("Check frozen measurement").unwrap();
        app.wait_for("No matching measurement").unwrap();
        app.press("Confirm").unwrap();
        app.wait_for("Saved:false:58.1").unwrap();
        app.press("Change profile").unwrap();
        app.wait_for("Profile changed").unwrap();
        app.press("Check frozen measurement").unwrap();
        app.wait_for("Original measurement retained").unwrap();
    }
    fn database() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        c
    }
    fn measurement_on_in(c: &Connection, day: Day) -> Option<Measurement> {
        match evidence_on_in(c, day) {
            MeasurementEvidence::Confirmed(measurement) => Some(measurement),
            MeasurementEvidence::Unattributed | MeasurementEvidence::Rejected => None,
        }
    }
    fn draft(c: &Connection, with_impedance: bool) -> Draft {
        let profile = UserProfile {
            height_cm: 170,
            age_years: 23,
            sex: Sex::Male,
        };
        let resistance = with_impedance.then_some(506.0);
        let measurement =
            Measurement::from_evidence(58_050, resistance, &profile, Algorithm::Segal).unwrap();
        let day: Day = "2026-11-18".parse().unwrap();
        Draft {
            preview: Preview {
                source: Source::default(),
                session_id: "1".repeat(32),
                token: "2".repeat(32),
                day,
                measured_at_ms: 1_795_000_000_000,
                device: Device {
                    id: "local-device".into(),
                    name: "AFU-WL".into(),
                },
                measurement,
                existing_kg: weight_on(c, day).unwrap(),
            },
            revision: revision(c, day).unwrap(),
        }
    }
    fn keep(c: &Connection, draft: &Draft) {
        assert!(draft.preview.valid());
        c.execute(
            "INSERT INTO scale_drafts VALUES(?1,?2)",
            params![
                draft.preview.session_id,
                serde_json::to_string(draft).unwrap()
            ],
        )
        .unwrap();
    }
    fn confirm_draft(c: &Connection, d: &Draft, replace: bool) -> Result<Confirmed, String> {
        confirm_in(
            c,
            &d.preview.session_id,
            &d.preview.token,
            replace,
            d.preview.measured_at_ms + 1,
        )
    }

    #[test]
    fn retained_drafts_are_source_scoped_and_old_revisions_retire_only_with_their_source() {
        let c = database();
        let first = draft(&c, true);
        keep(&c, &first);
        let mut second = draft(&c, false);
        second.preview.source = Source {
            extension: "other-measurement".into(),
            version: "1.0.0".into(),
        };
        second.preview.session_id = "3".repeat(32);
        second.preview.token = "4".repeat(32);
        keep(&c, &second);
        let a = &first.preview;
        let b = &second.preview;
        assert_eq!(pending_in(&c, &a.source).unwrap(), Some(a.clone()));
        assert_eq!(pending_in(&c, &b.source).unwrap(), Some(b.clone()));
        assert!(
            confirm_for(
                &c,
                &b.source,
                &a.session_id,
                &a.token,
                false,
                a.measured_at_ms + 1
            )
            .is_err()
        );
        assert!(
            reestimate_for(
                &c,
                &b.source,
                &a.session_id,
                &a.token,
                Algorithm::Wu2015,
                None,
                false
            )
            .is_err()
        );
        let upgraded = Source {
            version: "2.0.0".into(),
            ..a.source.clone()
        };
        assert!(pending_in(&c, &upgraded).unwrap().is_none());
        discard_source_drafts(&c, &upgraded.extension).unwrap();
        assert!(pending_in(&c, &a.source).unwrap().is_none());
        assert_eq!(pending_in(&c, &b.source).unwrap(), Some(b.clone()));
        assert!(
            !confirm_for(
                &c,
                &b.source,
                &b.session_id,
                &b.token,
                false,
                b.measured_at_ms + 1
            )
            .unwrap()
            .already_saved
        );
    }

    #[test]
    fn selecting_an_algorithm_rotates_only_the_unsaved_review_and_survives_confirmation() {
        let c = database();
        let d = draft(&c, true);
        keep(&c, &d);
        let p = &d.preview;
        let recalculated =
            reestimate_in(&c, &p.session_id, &p.token, Algorithm::Wu2015, None, false).unwrap();
        assert_ne!(recalculated.token, p.token);
        assert_eq!(
            recalculated.measurement.weight_grams,
            p.measurement.weight_grams
        );
        assert_eq!(
            recalculated.measurement.resistance_ohm,
            p.measurement.resistance_ohm
        );
        assert_eq!(recalculated.measurement.profile, p.measurement.profile);
        assert_eq!(recalculated.measured_at_ms, p.measured_at_ms);
        assert_eq!(recalculated.day, p.day);
        assert_eq!(
            recalculated.measurement.algorithm(),
            Some(Algorithm::Wu2015)
        );
        assert_ne!(recalculated.measurement.metrics, p.measurement.metrics);
        assert!(weight_on(&c, p.day).unwrap().is_none());
        assert!(confirm_draft(&c, &d, false).is_err());
        confirm_in(
            &c,
            &p.session_id,
            &recalculated.token,
            false,
            p.measured_at_ms + 1,
        )
        .unwrap();
        let kept = measurement_on_in(&c, p.day).unwrap();
        assert_eq!(kept.algorithm(), Some(Algorithm::Wu2015));
        assert_eq!(kept, recalculated.measurement);
        assert!(
            reestimate_in(
                &c,
                &p.session_id,
                &recalculated.token,
                Algorithm::Segal,
                None,
                false
            )
            .is_err()
        );
        assert_eq!(measurement_on_in(&c, p.day).unwrap(), kept);
    }

    #[test]
    fn reestimation_rejects_stale_tokens_live_evidence_and_record_changes() {
        let c = database();
        let d = draft(&c, true);
        keep(&c, &d);
        let p = &d.preview;
        for (token, live, latest) in [("bad", false, None), (p.token.as_str(), true, None)] {
            assert!(
                reestimate_in(&c, &p.session_id, token, Algorithm::Sun2003, latest, live).is_err()
            );
        }
        let same = reestimate_in(
            &c,
            &p.session_id,
            &p.token,
            Algorithm::Segal,
            Some(&p.measurement),
            true,
        )
        .unwrap();
        assert_eq!(&same, p);
        c.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,70,1)",
            [p.day.to_string()],
        )
        .unwrap();
        assert!(
            reestimate_in(&c, &p.session_id, &p.token, Algorithm::Wu2015, None, false).is_err()
        );
        assert_eq!(weight_on(&c, p.day).unwrap(), Some(70.0));
    }

    #[test]
    fn failed_reestimation_keeps_the_previous_token_and_draft_atomically() {
        let c = database();
        let d = draft(&c, true);
        keep(&c, &d);
        c.execute_batch("CREATE TRIGGER reject_model BEFORE UPDATE ON scale_drafts BEGIN SELECT RAISE(ABORT,'full'); END;").unwrap();
        let p = &d.preview;
        assert!(
            reestimate_in(&c, &p.session_id, &p.token, Algorithm::Wu2015, None, false).is_err()
        );
        let body: String = c
            .query_row("SELECT body FROM scale_drafts", [], |r| r.get(0))
            .unwrap();
        let still: Draft = serde_json::from_str(&body).unwrap();
        assert!(still == d);
        confirm_draft(&c, &d, false).unwrap();
        assert_eq!(measurement_on_in(&c, p.day).unwrap(), p.measurement);
    }

    #[test]
    fn backup_validation_accepts_confirmed_models_and_rejects_mixed_provenance() {
        for algorithm in Algorithm::ALL {
            let c = database();
            let mut d = draft(&c, true);
            d.preview.measurement = d.preview.measurement.reestimate(algorithm).unwrap();
            keep(&c, &d);
            confirm_draft(&c, &d, false).unwrap();
            assert!(validate_saved(&c).is_ok());
            c.execute(
                "UPDATE body_metrics SET body=json_set(body,'$.model','foreign_model')",
                [],
            )
            .unwrap();
            assert!(validate_saved(&c).is_err());
            assert_eq!(weight_on(&c, d.preview.day).unwrap(), Some(58.1));
        }
    }
    #[test]
    fn validated_evidence_snapshots_reject_changed_rows_without_mutating_previous_readers() {
        let c = database();
        let d = draft(&c, true);
        keep(&c, &d);
        confirm_draft(&c, &d, false).unwrap();
        let day = d.preview.day;
        let original = read_snapshot(&c).unwrap();
        assert!(
            original.evidence(day) == MeasurementEvidence::Confirmed(d.preview.measurement.clone())
        );
        c.execute(
            "UPDATE body_metrics SET body='{}' WHERE day=?1",
            [day.to_string()],
        )
        .unwrap();
        let rejected = read_snapshot(&c).unwrap();
        assert!(rejected.evidence(day) == MeasurementEvidence::Rejected);
        assert!(
            original.evidence(day) == MeasurementEvidence::Confirmed(d.preview.measurement.clone())
        );
        reconcile_weight_in_transaction(&c, &day.to_string(), Some(70.0)).unwrap();
        assert!(read_snapshot(&c).unwrap().evidence(day) == MeasurementEvidence::Unattributed);
        // An unreadable source cannot validate the independent body metrics.
        assert!(EvidenceSnapshot::default().evidence(day) == MeasurementEvidence::Rejected);
    }

    #[test]
    fn measurement_lookup_is_read_only_and_retains_original_precision() {
        for with_impedance in [false, true] {
            let c = database();
            let d = draft(&c, with_impedance);
            keep(&c, &d);
            confirm_draft(&c, &d, false).unwrap();
            let changes = c.total_changes();
            c.pragma_update(None, "query_only", true).unwrap();
            assert!(
                evidence_on_in(&c, d.preview.day)
                    == MeasurementEvidence::Confirmed(d.preview.measurement.clone())
            );
            assert_eq!(
                measurement_on_in(&c, d.preview.day),
                Some(d.preview.measurement.clone())
            );
            assert_eq!(weight_on(&c, d.preview.day).unwrap(), Some(58.1));
            assert_eq!(c.total_changes(), changes);
        }
    }
    #[test]
    fn measurement_lookup_ignores_missing_manual_and_unconfirmed_measurements() {
        let c = database();
        let d = draft(&c, true);
        let day = d.preview.day;
        assert_eq!(measurement_on_in(&c, day), None);
        assert!(matches!(
            evidence_on_in(&c, day),
            MeasurementEvidence::Unattributed
        ));
        keep(&c, &d);
        assert_eq!(measurement_on_in(&c, day), None);
        assert!(matches!(
            evidence_on_in(&c, day),
            MeasurementEvidence::Unattributed
        ));
        c.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,58.1,1)",
            [day.to_string()],
        )
        .unwrap();
        assert_eq!(measurement_on_in(&c, day), None);
        assert!(matches!(
            evidence_on_in(&c, day),
            MeasurementEvidence::Unattributed
        ));
        c.execute(
            "INSERT INTO body_metrics VALUES(?1,?2,1)",
            params![
                day.to_string(),
                serde_json::to_string(d.preview.measurement.metrics.as_ref().unwrap()).unwrap()
            ],
        )
        .unwrap();
        assert_eq!(measurement_on_in(&c, day), None);
        assert!(matches!(
            evidence_on_in(&c, day),
            MeasurementEvidence::Unattributed
        ));
        c.execute("DELETE FROM scale_drafts", []).unwrap();
        let d = draft(&c, true);
        keep(&c, &d);
        confirm_draft(&c, &d, true).unwrap();
        assert_eq!(measurement_on_in(&c, day.plus_days(1)), None);
        assert!(matches!(
            evidence_on_in(&c, day.plus_days(1)),
            MeasurementEvidence::Unattributed
        ));
    }
    #[test]
    fn measurement_lookup_rejects_invalid_or_mismatched_provenance_without_writes() {
        for sql in [
            "DELETE FROM weights",
            "UPDATE weights SET kg=80.0",
            "DELETE FROM body_metrics",
            "UPDATE body_metrics SET body='unreadable'",
            "UPDATE body_metrics SET body=json_set(body,'$.body_fat_percent',99)",
            "UPDATE scale_measurements SET body='unreadable'",
            "UPDATE scale_measurements SET body=json_set(body,'$.preview.day','2026-11-17')",
            "UPDATE scale_measurements SET session_id='foreign-session'",
            "UPDATE scale_measurements SET body=json_set(body,'$.confirmed_at_ms',0)",
            "UPDATE scale_measurements SET body=json_set(body,'$.preview.token','invalid')",
            "UPDATE scale_measurements SET body=json_set(body,'$.preview.measured_at_ms',0)",
            "UPDATE scale_measurements SET body=json_set(body,'$.preview.measurement.profile.height_cm',0)",
            "UPDATE scale_measurements SET body=json_set(body,'$.preview.measurement.profile.age_years',0)",
            "UPDATE scale_measurements SET body=json_set(body,'$.preview.measurement.algorithm_version','unknown')",
            "UPDATE scale_measurements SET body=json_set(body,'$.preview.measurement.metrics',null)",
            "ALTER TABLE scale_measurements RENAME TO unavailable_scale_measurements",
        ] {
            let c = database();
            let d = draft(&c, true);
            keep(&c, &d);
            confirm_draft(&c, &d, false).unwrap();
            c.execute_batch(sql).unwrap();
            let changes = c.total_changes();
            c.pragma_update(None, "query_only", true).unwrap();
            assert_eq!(measurement_on_in(&c, d.preview.day), None, "{sql}");
            assert!(
                matches!(
                    evidence_on_in(&c, d.preview.day),
                    MeasurementEvidence::Rejected
                ),
                "{sql}"
            );
            assert_eq!(c.total_changes(), changes);
        }
    }
    #[test]
    fn confirmation_is_atomic_repeatable_and_keeps_original_precision() {
        let c = database();
        let d = draft(&c, true);
        keep(&c, &d);
        c.execute_batch("CREATE TRIGGER fail_metrics BEFORE INSERT ON body_metrics BEGIN SELECT RAISE(ABORT,'full disk'); END;").unwrap();
        assert!(confirm_draft(&c, &d, false).is_err());
        assert_eq!(weight_on(&c, d.preview.day).unwrap(), None);
        assert_eq!(
            c.query_row("SELECT count(*) FROM scale_measurements", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            c.query_row("SELECT count(*) FROM scale_drafts", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        c.execute_batch("DROP TRIGGER fail_metrics").unwrap();
        assert!(!confirm_draft(&c, &d, false).unwrap().already_saved);
        assert!(confirm_draft(&c, &d, false).unwrap().already_saved);
        assert_eq!(weight_on(&c, d.preview.day).unwrap(), Some(58.1));
        let raw: String = c
            .query_row("SELECT body FROM scale_measurements", [], |r| r.get(0))
            .unwrap();
        let saved: Saved = serde_json::from_str(&raw).unwrap();
        assert_eq!(saved.preview.measurement.weight_grams, 58_050);
        assert_eq!(saved.preview.measurement.profile.height_cm, 170);
        assert!(validate_saved(&c).is_ok());
        assert!(
            confirm_in(
                &c,
                &d.preview.session_id,
                &"3".repeat(32),
                false,
                d.preview.measured_at_ms + 1
            )
            .is_err()
        );
    }
    #[test]
    fn temporarily_unavailable_draft_storage_is_retryable_and_preserves_review() {
        let c = database();
        let d = draft(&c, true);
        keep(&c, &d);
        c.execute_batch("ALTER TABLE scale_drafts RENAME TO unavailable_scale_drafts")
            .unwrap();
        let failure = confirm_draft(&c, &d, false).unwrap_err();
        assert_eq!(
            failure,
            "Could not save the measurement. Check device storage and try again."
        );
        assert_eq!(weight_on(&c, d.preview.day).unwrap(), None);
        c.execute_batch("ALTER TABLE unavailable_scale_drafts RENAME TO scale_drafts")
            .unwrap();
        assert!(!confirm_draft(&c, &d, false).unwrap().already_saved);
        assert_eq!(weight_on(&c, d.preview.day).unwrap(), Some(58.1));
    }

    #[test]
    fn stale_or_changed_review_never_overwrites_intervening_weight() {
        let c = database();
        let d = draft(&c, true);
        keep(&c, &d);
        c.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,80.0,1)",
            [d.preview.day.to_string()],
        )
        .unwrap();
        assert!(confirm_draft(&c, &d, true).is_err());
        assert_eq!(weight_on(&c, d.preview.day).unwrap(), Some(80.0));
        c.execute("DELETE FROM scale_drafts", []).unwrap();
        let d = draft(&c, false);
        keep(&c, &d);
        assert!(
            confirm_draft(&c, &d, false).is_err(),
            "replacement needs explicit confirmation"
        );
        assert!(confirm_draft(&c, &d, true).is_ok());
        assert_eq!(
            c.query_row("SELECT count(*) FROM body_metrics", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
    #[test]
    fn old_tokens_and_same_value_manual_edits_invalidate_review() {
        let c = database();
        let d = draft(&c, true);
        keep(&c, &d);
        assert!(
            confirm_in(
                &c,
                &d.preview.session_id,
                &"3".repeat(32),
                false,
                d.preview.measured_at_ms + 1
            )
            .is_err()
        );
        c.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,58.1,1)",
            [d.preview.day.to_string()],
        )
        .unwrap();
        c.execute("DELETE FROM scale_drafts", []).unwrap();
        let d = draft(&c, true);
        keep(&c, &d);
        c.execute(
            "UPDATE weights SET kg=58.1 WHERE day=?1",
            [d.preview.day.to_string()],
        )
        .unwrap();
        assert!(
            confirm_draft(&c, &d, true).is_err(),
            "revision catches even same-value edits"
        );
    }
    #[test]
    fn backup_validation_rejects_stale_or_tampered_provenance() {
        let c = database();
        let d = draft(&c, true);
        keep(&c, &d);
        confirm_draft(&c, &d, false).unwrap();
        c.execute("UPDATE weights SET kg=80.0", []).unwrap();
        assert!(validate_saved(&c).is_err());
        reconcile_weight_in_transaction(&c, &d.preview.day.to_string(), Some(81.0)).unwrap();
        assert_eq!(
            c.query_row("SELECT count(*) FROM body_metrics", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert!(validate_saved(&c).is_ok());
    }
}
