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
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

#[cfg(test)]
use crate::features::health::body_metrics;
use crate::{
    features::{health::weights, settings::preferences as settings},
    infrastructure::{clock, database as db},
};
use navi_health::{meal::Day, store::scale};

pub use navi_health::store::scale::{
    ConfirmationReview, Confirmed, Device, MeasurementEvidence, Preview, Source,
};

#[cfg(test)]
pub(crate) fn test_source() -> Source {
    Source {
        extension: "local-measurement".into(),
        version: "1.0.0".into(),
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
    Ok(EvidenceSnapshot(Some(scale::evidence(c)?.into())))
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
    Ok(EvidenceUpdate::Day(day, scale::evidence_on(c, day)?))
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
        let preview = scale::latest_confirmed(&tx, &source.extension)?;
        tx.commit().ok()?;
        Some(preview)
    })
    .flatten()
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
        let result = scale::baseline(&tx, day)?;
        scale::discard_source_drafts(&tx, &source.extension)?;
        tx.commit()?;
        Ok(result)
    })
    .ok_or("Local data unavailable")?
    .map_err(scale::sql_error)?;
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
    let draft = scale::Draft {
        preview: preview.clone(),
        revision: active.revision,
    };
    db::with(|c| scale::save_draft(c, &draft)).ok_or("Local data unavailable")??;
    active.latest.replace(Some(preview.measurement.clone()));
    Ok(Some(preview))
}

/// A completed review survives app restart; no live session is restored.
pub fn pending(source: &Source) -> Result<Option<Preview>, String> {
    if drafts_quarantined(source) {
        return Ok(None);
    }
    db::with(|c| scale::pending(c, source)).ok_or("Local data unavailable")?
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
    let next = random_id()?;
    let preview = db::with(|c| {
        scale::reestimate(
            c,
            source,
            (session_id, token, &next),
            algorithm,
            active.is_some().then_some(expected.as_ref()),
        )
    })
    .ok_or("storage_unavailable")??;
    if let Some(active) = active {
        active.algorithm.set(algorithm);
        active.latest.replace(Some(preview.measurement.clone()));
    }
    Ok(preview)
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
    db::with(|c| scale::discard_draft(c, session_id)).ok_or("Local data unavailable")?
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
        scale::confirm(
            c,
            source,
            (session_id, token),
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
        // One transaction keeps every invariant on the same revision.
        let tx = c.unchecked_transaction().map_err(scale::sql_error)?;
        scale::review(&tx, source, (session_id, token), replace_existing)
    })
    .ok_or("Local data unavailable")?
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
        let first = pending(&test_source()).unwrap();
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
                            &test_source(),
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
                            &test_source(),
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
                            &test_source(),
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
                            publish(&test_source(), &id.get_untracked(), None)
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
                            &test_source(),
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
                            &test_source(),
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
                        pause(&test_source(), &id.get_untracked());
                        status.set("Paused".into());
                    }),
            )
            .child(
                nsh_base::button()
                    .min_h(px(44.0))
                    .child(text("Check retained review"))
                    .on_press(move || {
                        status.set(if pending(&test_source()).unwrap().is_some() {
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
                        cancel(&test_source(), &id.get_untracked()).unwrap();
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
                            match confirm(&test_source(), &p.session_id, &p.token, true) {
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
}
