//! Reviewed scale measurements against the complete health schema.
use navi_health::{
    bodycomp::{Algorithm, Sex},
    meal::{Day, Occurrence},
    measurement::{Measurement, UserProfile},
    store::{body, scale::*},
    weight::records::Weight,
};
use navi_storage::sqlite::{Connection, params};

fn source() -> Source {
    Source {
        extension: "local-measurement".into(),
        version: "1.0.0".into(),
    }
}
fn weight_on(c: &Connection, day: Day) -> Option<f64> {
    body::weight(c, day).unwrap().map(|w| w.kg)
}
fn found(c: &Connection, day: Day) -> MeasurementEvidence {
    evidence_on(c, day).unwrap_or(MeasurementEvidence::Rejected)
}
fn save(c: &Connection, day: Day, kg: f64) {
    let weight = Weight {
        day,
        kg,
        logged_at_ms: 1,
        occurrence: Occurrence::Logged,
    };
    body::save_weight(c, &weight).unwrap();
}
fn reestimate_in(
    c: &Connection,
    id: &str,
    token: &str,
    algorithm: Algorithm,
    expected: Option<&Measurement>,
    live: bool,
) -> Result<Preview, String> {
    reestimate(
        c,
        &source(),
        (id, token, &"5".repeat(32)),
        algorithm,
        live.then_some(expected),
    )
}
fn confirm_in(
    c: &Connection,
    id: &str,
    token: &str,
    replace: bool,
    now: i64,
) -> Result<Confirmed, String> {
    confirm(c, &source(), (id, token), replace, now)
}

fn database() -> Connection {
    navi_storage::memory(&[navi_health::SCHEMA]).unwrap()
}
fn measurement_on_in(c: &Connection, day: Day) -> Option<Measurement> {
    match found(c, day) {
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
            source: source(),
            session_id: "1".repeat(32),
            token: "2".repeat(32),
            day,
            measured_at_ms: 1_795_000_000_000,
            device: Device {
                id: "local-device".into(),
                name: "AFU-WL".into(),
            },
            measurement,
            existing_kg: baseline(c, day).unwrap().1,
        },
        revision: baseline(c, day).unwrap().0,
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
    assert_eq!(pending(&c, &a.source).unwrap(), Some(a.clone()));
    assert_eq!(pending(&c, &b.source).unwrap(), Some(b.clone()));
    assert!(
        confirm(
            &c,
            &b.source,
            (&a.session_id, &a.token),
            false,
            a.measured_at_ms + 1
        )
        .is_err()
    );
    assert!(
        reestimate(
            &c,
            &b.source,
            (&a.session_id, &a.token, &"5".repeat(32)),
            Algorithm::Wu2015,
            None,
        )
        .is_err()
    );
    let upgraded = Source {
        version: "2.0.0".into(),
        ..a.source.clone()
    };
    assert!(pending(&c, &upgraded).unwrap().is_none());
    discard_source_drafts(&c, &upgraded.extension).unwrap();
    assert!(pending(&c, &a.source).unwrap().is_none());
    assert_eq!(pending(&c, &b.source).unwrap(), Some(b.clone()));
    assert!(
        !confirm(
            &c,
            &b.source,
            (&b.session_id, &b.token),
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
    assert!(weight_on(&c, p.day).is_none());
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
        assert!(reestimate_in(&c, &p.session_id, token, Algorithm::Sun2003, latest, live).is_err());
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
    assert!(reestimate_in(&c, &p.session_id, &p.token, Algorithm::Wu2015, None, false).is_err());
    assert_eq!(weight_on(&c, p.day), Some(70.0));
}

#[test]
fn failed_reestimation_keeps_the_previous_token_and_draft_atomically() {
    let c = database();
    let d = draft(&c, true);
    keep(&c, &d);
    c.execute_batch("CREATE TRIGGER reject_model BEFORE UPDATE ON scale_drafts BEGIN SELECT RAISE(ABORT,'full'); END;").unwrap();
    let p = &d.preview;
    assert!(reestimate_in(&c, &p.session_id, &p.token, Algorithm::Wu2015, None, false).is_err());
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
        assert!(validate(&c).is_ok());
        c.execute(
            "UPDATE body_metrics SET body=json_set(body,'$.model','foreign_model')",
            [],
        )
        .unwrap();
        assert!(validate(&c).is_err());
        assert_eq!(weight_on(&c, d.preview.day), Some(58.1));
    }
}
#[test]
fn validated_evidence_snapshots_reject_changed_rows_without_mutating_previous_readers() {
    let c = database();
    let d = draft(&c, true);
    keep(&c, &d);
    confirm_draft(&c, &d, false).unwrap();
    let day = d.preview.day;
    let original = evidence(&c).unwrap();
    assert!(original[&day] == MeasurementEvidence::Confirmed(d.preview.measurement.clone()));
    c.execute(
        "UPDATE body_metrics SET body='{}' WHERE day=?1",
        [day.to_string()],
    )
    .unwrap();
    let rejected = evidence(&c).unwrap();
    assert!(rejected[&day] == MeasurementEvidence::Rejected);
    assert!(original[&day] == MeasurementEvidence::Confirmed(d.preview.measurement.clone()));
    save(&c, day, 70.0);
    assert!(!evidence(&c).unwrap().contains_key(&day));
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
            found(&c, d.preview.day)
                == MeasurementEvidence::Confirmed(d.preview.measurement.clone())
        );
        assert_eq!(
            measurement_on_in(&c, d.preview.day),
            Some(d.preview.measurement.clone())
        );
        assert_eq!(weight_on(&c, d.preview.day), Some(58.1));
        assert_eq!(c.total_changes(), changes);
    }
}
#[test]
fn measurement_lookup_ignores_missing_manual_and_unconfirmed_measurements() {
    let c = database();
    let d = draft(&c, true);
    let day = d.preview.day;
    assert_eq!(measurement_on_in(&c, day), None);
    assert!(matches!(found(&c, day), MeasurementEvidence::Unattributed));
    keep(&c, &d);
    assert_eq!(measurement_on_in(&c, day), None);
    assert!(matches!(found(&c, day), MeasurementEvidence::Unattributed));
    c.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,58.1,1)",
        [day.to_string()],
    )
    .unwrap();
    assert_eq!(measurement_on_in(&c, day), None);
    assert!(matches!(found(&c, day), MeasurementEvidence::Unattributed));
    c.execute(
        "INSERT INTO body_metrics VALUES(?1,?2,1)",
        params![
            day.to_string(),
            serde_json::to_string(d.preview.measurement.metrics.as_ref().unwrap()).unwrap()
        ],
    )
    .unwrap();
    assert_eq!(measurement_on_in(&c, day), None);
    assert!(matches!(found(&c, day), MeasurementEvidence::Unattributed));
    c.execute("DELETE FROM scale_drafts", []).unwrap();
    let d = draft(&c, true);
    keep(&c, &d);
    confirm_draft(&c, &d, true).unwrap();
    assert_eq!(measurement_on_in(&c, day.plus_days(1)), None);
    assert!(matches!(
        found(&c, day.plus_days(1)),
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
            matches!(found(&c, d.preview.day), MeasurementEvidence::Rejected),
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
    assert_eq!(weight_on(&c, d.preview.day), None);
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
    assert_eq!(weight_on(&c, d.preview.day), Some(58.1));
    let raw: String = c
        .query_row("SELECT body FROM scale_measurements", [], |r| r.get(0))
        .unwrap();
    let saved: Saved = serde_json::from_str(&raw).unwrap();
    assert_eq!(saved.preview.measurement.weight_grams, 58_050);
    assert_eq!(saved.preview.measurement.profile.height_cm, 170);
    assert!(validate(&c).is_ok());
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
    assert_eq!(weight_on(&c, d.preview.day), None);
    c.execute_batch("ALTER TABLE unavailable_scale_drafts RENAME TO scale_drafts")
        .unwrap();
    assert!(!confirm_draft(&c, &d, false).unwrap().already_saved);
    assert_eq!(weight_on(&c, d.preview.day), Some(58.1));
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
    assert_eq!(weight_on(&c, d.preview.day), Some(80.0));
    c.execute("DELETE FROM scale_drafts", []).unwrap();
    let d = draft(&c, false);
    keep(&c, &d);
    assert!(
        confirm_draft(&c, &d, false).is_err(),
        "replacement needs explicit confirmation"
    );
    // Deleting the row would also detach the photos kept with that weight.
    c.execute_batch(
        "CREATE TRIGGER detached BEFORE DELETE ON weights BEGIN SELECT RAISE(ABORT,'photos'); END;",
    )
    .unwrap();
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
    assert!(validate(&c).is_err());
    save(&c, d.preview.day, 81.0);
    assert_eq!(
        c.query_row("SELECT count(*) FROM body_metrics", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert!(validate(&c).is_ok());
}
