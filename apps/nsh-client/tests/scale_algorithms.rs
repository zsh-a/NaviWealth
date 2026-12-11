//! Algorithm preferences must not reinterpret recorded body composition.
use crate::common;
use common::*;

#[test]
fn review_labels_each_algorithm_instead_of_joining_different_models() -> Result<(), String> {
    use navi_health::{
        bodycomp::{Algorithm, Sex},
        measurement::{Measurement, UserProfile},
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    for (index, algorithm) in Algorithm::ALL.into_iter().enumerate() {
        let measurement = Measurement::from_evidence(
            58_050,
            Some(517.0),
            &UserProfile {
                height_cm: 170,
                age_years: 23,
                sex: Sex::Male,
            },
            algorithm,
        )
        .unwrap();
        let metrics = serde_json::to_string(measurement.metrics.as_ref().unwrap()).unwrap();
        for back in [index as i32, index as i32 + 7] {
            let day = today().plus_days(-back).to_string();
            c.execute(
                "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,58.1,1)",
                [&day],
            )
            .unwrap();
            c.execute(
                "INSERT INTO body_metrics(day,body,fetched_at_ms) VALUES(?1,?2,1)",
                rusqlite::params![day, metrics],
            )
            .unwrap();
        }
    }
    drop(c);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    review_body(&mut app)?;
    for selector in [
        "id:extension-action-open-body-trends",
        "label:Curve: Body fat estimate",
    ] {
        app.wait_until(selector, GONE, |screen| {
            screen.enabled(selector).unwrap_or(false)
        })?;
        app.press_ready(selector)?;
    }
    app.wait_for("text:Algorithms are shown separately, never joined into one trend.")?;
    for (index, algorithm) in ["Segal BIA", "Sun 2003", "Wu 2015"].into_iter().enumerate() {
        app.wait_for(&format!("text:{algorithm}"))?;
        app.wait_for(&format!("text:Algorithm {} / 3", index + 1))?;
        app.wait_for("text:Body fat trend by algorithm")?;
        if index < 2 {
            let selector = "id:extension-action-fat-next";
            app.wait_until(selector, GONE, |screen| {
                screen.enabled(selector).unwrap_or(false)
            })?;
            app.press_ready(selector)?;
        }
    }
    Ok(())
}
