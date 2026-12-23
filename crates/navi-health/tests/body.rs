//! Weights, compositions and wearable days against the complete health schema.
use std::collections::BTreeMap;

use navi_health::{
    bodycomp::{Algorithm, BodyMetrics, Sex, estimate},
    meal::{Day, Occurrence},
    store::{self, body, wearable},
    wearable::WearableDay,
    weight::records::Weight,
};
use navi_storage::sqlite::Connection;

fn database() -> Connection {
    navi_storage::memory(&[navi_health::SCHEMA]).unwrap()
}
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn weight(day: Day, kg: f64) -> Weight {
    Weight {
        day,
        kg,
        logged_at_ms: 1,
        occurrence: Occurrence::At(jiff::civil::time(7, 30, 0, 0)),
    }
}
fn metrics() -> BodyMetrics {
    estimate(58.05, 170.0, 23, Sex::Male, Some(506.0), Algorithm::Segal).unwrap()
}
fn measured(c: &Connection, day: Day) -> Weight {
    let weight = weight(day, 58.1);
    body::save_weight(c, &weight).unwrap();
    body::save_metric(
        c,
        &body::Metric {
            day,
            metrics: metrics(),
            fetched_at_ms: 2,
        },
    )
    .unwrap();
    weight
}

#[test]
fn only_the_same_weight_keeps_its_composition() {
    let c = database();
    let day = day("2026-11-18");
    let kept = measured(&c, day);
    assert_eq!(body::weights(&c).unwrap(), [kept]);
    assert_eq!(body::weight(&c, day).unwrap(), Some(kept));
    body::save_weight(&c, &kept).unwrap();
    assert_eq!(body::metric(&c, day).unwrap().unwrap().metrics, metrics());
    body::save_weight(&c, &weight(day, 60.0)).unwrap();
    assert!(body::metrics(&c).unwrap().is_empty());
    assert_eq!(body::weight(&c, day).unwrap().unwrap().kg, 60.0);
}

#[test]
fn a_removed_reading_returns_whole_and_every_change_is_counted() {
    let c = database();
    let day = day("2026-11-18");
    measured(&c, day);
    let reading = body::reading(&c, day).unwrap().unwrap();
    assert!(reading.measured() && body::occupied(&c, day).unwrap());
    let before = body::revision(&c, day).unwrap();
    assert!(body::remove_weight(&c, day).unwrap());
    assert!(!body::remove_weight(&c, day).unwrap());
    assert!(!body::occupied(&c, day).unwrap());
    assert!(body::revision(&c, day).unwrap() > before);
    body::insert_reading(&c, &reading).unwrap();
    assert_eq!(body::reading(&c, day).unwrap().unwrap(), reading);
    assert!(body::insert_reading(&c, &reading).is_err());
}

#[test]
fn a_partial_sync_keeps_other_fields_and_rolls_back_as_a_whole() {
    let c = database();
    let (first, second) = (day("2026-11-17"), day("2026-11-18"));
    let row = |day: Day, steps, sleep_seconds| {
        (
            day,
            WearableDay {
                day: day.to_string(),
                steps,
                sleep_seconds,
                ..Default::default()
            },
        )
    };
    let merge = |rows: Vec<_>| wearable::merge(&c, "watch", rows.into_iter().collect(), 1);
    merge(vec![row(second, None, Some(24_000))]).unwrap();
    let changed = merge(vec![row(second, Some(8400), None)]).unwrap();
    assert_eq!(changed[&second].sleep_seconds, Some(24_000));
    assert!(
        merge(vec![row(second, Some(8400), None)])
            .unwrap()
            .is_empty()
    );
    assert!(wearable::merge(&c, "Not a source", BTreeMap::new(), 1).is_err());
    c.execute_batch(
        "CREATE TRIGGER full BEFORE UPDATE ON wearable_days BEGIN SELECT RAISE(ABORT,'full'); END;",
    )
    .unwrap();
    assert!(merge(vec![row(first, Some(1), None), row(second, Some(2), None)]).is_err());
    let kept = wearable::observations(&c).unwrap();
    assert_eq!(kept["watch"], changed);
}

#[test]
fn a_backup_with_one_unreadable_row_is_refused() {
    for change in [
        "UPDATE weights SET kg=1",
        "UPDATE weights SET occurrence='later'",
        "UPDATE weights SET day='yesterday'",
        "UPDATE body_metrics SET body='{}'",
        "UPDATE wearable_days SET source='Not a source'",
        "UPDATE wearable_days SET body='{\"day\":\"2026-11-17\"}'",
        "UPDATE wearable_days SET fetched_at_ms='late'",
    ] {
        let c = database();
        let day = day("2026-11-18");
        measured(&c, day);
        let row = WearableDay {
            day: day.to_string(),
            ..Default::default()
        };
        wearable::merge(&c, "watch", BTreeMap::from([(day, row)]), 1).unwrap();
        store::validate(&c).unwrap();
        c.execute_batch(change).unwrap();
        assert!(store::validate(&c).is_err(), "{change}");
    }
}
