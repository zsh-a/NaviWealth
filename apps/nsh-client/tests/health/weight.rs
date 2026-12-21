//! Body weight on Today: logging, checking, keeping and deleting.

use crate::common;

use common::*;

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.press_ready(selector)
}

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    ready(app, &format!("id:extension-action-{id}"))
}

#[test]
fn first_weight_opens_conversation_and_saved_weight_can_be_corrected() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("id:extension-action-log-weight")?;
    assert!(!app.shows("text:Connect"));
    assert!(!app.shows("text:Sleep"));
    assert!(!app.shows("text:Body Battery"));
    app.press_ready("id:extension-action-log-weight")?;
    app.wait_for("Save weight")?;
    assert!(stored_weights(dir.path()).is_empty());
    drop(app);

    seed_weight(dir.path(), 70.0);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("id:extension-action-body")?;
    app.wait_for("id:extension-action-all-today-records >> text:Day details (1)")?;
    assert!(!app.shows("id:extension-action-all-today-records >> text:Recent"));
    assert!(!app.shows("id:extension-action-latest-record"));
    app.press_ready("id:extension-action-body")?;
    app.press_ready("Edit weight")?;
    app.wait_for("Save weight")?;
    app.clear_ready("label:Weight")?;
    app.type_ready("label:Weight", "5")?;
    app.press_ready("Save weight")?;
    app.wait_for("text:Enter a weight between 20 and 400 kg.")?;
    assert_eq!(
        stored_weights(dir.path()),
        [(today().to_string(), 70.0)],
        "nothing out of range is kept"
    );

    // Typing appends: the field now reads 52.44, kept to one decimal.
    app.type_ready("label:Weight", "2.44")?;
    app.press_ready("Save weight")?;
    app.press_ready("label:Close")?;
    app.wait_for("text:52.4 kg")?;
    assert_eq!(stored_weights(dir.path()), [(today().to_string(), 52.4)]);
    drop(app);

    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:52.4 kg")?;
    Ok(())
}

#[test]
fn deleting_a_weight_can_be_undone() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    seed_weight(dir.path(), 70.0);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("id:extension-action-body")?;
    app.press_ready("id:extension-action-body")?;
    app.press_ready("id:record-more")?;
    app.press_ready("Delete weight")?;
    app.wait_for("Weight deleted")?;
    assert!(stored_weights(dir.path()).is_empty());
    app.press_ready("Undo")?;
    app.wait_for("text:70.0 kg")?;
    assert_eq!(stored_weights(dir.path()).len(), 1);
    Ok(())
}

#[test]
fn today_and_review_use_the_shared_average_at_large_text() -> Result<(), String> {
    use nsh_core::{ApproxTextEngine, Points, Size, TextEngine};
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    for back in 0..45 {
        db.execute(
            "INSERT INTO weights (day, kg, logged_at_ms) VALUES (?1, ?2, 0)",
            rusqlite::params![
                today().plus_days(-back).to_string(),
                70.0 + f64::from(back) * 0.1
            ],
        )
        .unwrap();
    }
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(garmin_cn()));
    app.set_viewport(Size::new(Points(360.0), Points(800.0)))?;
    app.set_environment("larger text", |e| e.font_scale = 1.3)?;
    app.wait_for("text:7d −0.7 kg")?;
    let nodes = app.screen().layout_nodes();
    let caption = nodes
        .iter()
        .find(|node| {
            node.text
                .as_ref()
                .is_some_and(|t| t.text.text.as_str() == "7d −0.7 kg")
        })
        .expect("the caption is laid out");
    assert!(caption.bounds.origin.x.0 >= 0.0);
    assert!(caption.bounds.origin.x.0 + caption.bounds.size.width.0 <= 360.0);
    assert!(
        caption.bounds.size.width.0 >= 50.0,
        "the trend remains readable"
    );
    let content = caption.text.as_ref().unwrap();
    let measured = ApproxTextEngine.measure(&ApproxTextEngine.prepare(&content.text), None);
    assert!(
        measured.width.0 <= content.content.size.width.0,
        "the full caption fits"
    );
    assert!(caption.bounds.size.height.0 > 0.0);

    // Recorded sleep and expenditure cannot shrink the body summary.
    open_garmin_credentials(&mut app)?;
    app.type_ready("text:粘贴 Garmin 密钥", "GCDC-test-key")?;
    app.press_ready("Connect")?;
    app.wait_for("text:Connected")?;
    close_garmin_credentials(&mut app)?;
    app.wait_for("text:7h 32m")?;
    let nodes = app.screen().layout_nodes();
    let content = nodes
        .iter()
        .filter_map(|n| n.text.as_ref())
        .find(|t| t.text.text == "7d −0.7 kg")
        .unwrap();
    let mut full_text = (*content.text).clone();
    full_text.max_lines = 0;
    let measured = ApproxTextEngine.measure(
        &ApproxTextEngine.prepare(&full_text),
        Some(content.content.size.width),
    );
    // The headless layout snaps the line box to whole pixels (18 × 1.3 → 23).
    assert!(
        measured.width.0 <= content.content.size.width.0
            && measured.height.0.round() <= content.content.size.height.0,
        "caption fits on a single untruncated line with Garmin too: {measured:?} in {:?}",
        content.content
    );

    review_body(&mut app)?;
    // A previous full week and the current week keep their exact recorded spans.
    action(&mut app, "older")?;
    app.wait_for("text:Weight and body composition")?;
    app.wait_for("id:review-presented-period >> text:Last week")?;
    action(&mut app, "newer")?;
    app.wait_for("text:Week to date")?;
    assert!(!app.screen().enabled("id:extension-action-newer")?);
    common::review::choose(&mut app, "Last month")?;
    app.wait_for("id:review-presented-period >> text:Last month")?;
    app.wait_for("text:Weight and body composition")?;
    Ok(())
}

/// The scale context a seeded estimate carries: the Today caption, the
/// editor's read-only estimate and BMI, the Review charts and the Records
/// row.
#[test]
fn scale_context_shows_on_today_in_the_editor_in_review_and_records() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let profile =
        json!({"height_cm": 175, "birth_date": "1993-01-01", "sex": "male", "goal_kg": 72.0});
    let profile = vec![("fixture.settings".to_owned(), profile.to_string())];
    let (app, _) = start_in(Some(dir.path()), profile.clone(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    for back in 0..10 {
        db.execute(
            "INSERT INTO weights (day, kg, logged_at_ms) VALUES (?1, ?2, 0)",
            rusqlite::params![
                today().plus_days(-back).to_string(),
                70.0 + f64::from(back) * 0.1
            ],
        )
        .unwrap();
    }
    for back in 0..3 {
        db.execute(
            "INSERT INTO body_metrics (day, body, fetched_at_ms) VALUES (?1, ?2, 0)",
            rusqlite::params![
                today().plus_days(-back).to_string(),
                json!({
                    "body_fat_percent": 18.3,
                    "muscle_percent": 76.9,
                    "water_percent": 56.9,
                    "resistance_ohm": 506.0,
                    "model": "segal_3a_male_lt20"
                })
                .to_string()
            ],
        )
        .unwrap();
    }
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), profile, None);

    // Today keeps three facts; goal context is disclosed in the overview.
    app.wait_for("text:7d −0.5 kg")?;
    app.wait_for("text:18.3%")?;
    app.wait_for("text:22.9")?;

    // The overview exposes composition and the goal before manual editing.
    app.wait_for("id:extension-action-body")?;
    app.press_ready("id:extension-action-body")?;
    app.wait_for("text:/\u{2212}2\\.0 kg to goal/")?;
    app.press_ready("Edit weight")?;
    app.wait_for("Save weight")?;
    app.wait_for(
        "text:/Scale estimate \u{b7} Body fat 18\\.3% \u{b7} Muscle 76\\.9% \u{b7} Water 56\\.9%/",
    )?;
    app.wait_for("text:BMI 22.9")?;
    app.press_ready("Save weight")?;

    app.press_ready("label:Close")?;

    // Review: extend the exact trend window, inspect the raw chart and the fat line.
    review_body(&mut app)?;
    action(&mut app, "open-body-trends")?;
    ready(&mut app, "label:Trend window: Last 90 days")?;
    let (start, end) = (today().plus_days(-89).0, today().0);
    let start = start.strftime(if start.year() == end.year() {
        "%b %-d"
    } else {
        "%b %-d, %Y"
    });
    app.wait_for(&format!("text:{start} – {}", end.strftime("%b %-d, %Y")))?;
    app.wait_for("id:extension-sparkline")?;
    ready(&mut app, "label:Curve: Body fat estimate")?;
    app.wait_for("text:18.3 %")?;
    app.wait_for("text:Body fat trend by algorithm")?;

    // Records: the exact record opens its native evidence and composition.
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Records")?;
    ready(&mut app, "label:Record type: Body")?;
    action(&mut app, "record-0")?;
    app.wait_for("text:18.3%")?;
    Ok(())
}

/// A new manual weight cannot acquire yesterday's body composition.
#[test]
fn body_summary_joins_by_day_and_dates_old_measurements() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let yesterday = today().plus_days(-1).to_string();
    db.execute(
        "INSERT INTO weights (day,kg,logged_at_ms) VALUES (?1,70,0)",
        [&yesterday],
    )
    .unwrap();
    db.execute("INSERT INTO body_metrics (day,body,fetched_at_ms) VALUES (?1,?2,0)",
        rusqlite::params![yesterday, json!({"body_fat_percent":18.3,"muscle_percent":76.9,"water_percent":56.9,"resistance_ohm":506.0,"model":"segal_3a_male_lt20"}).to_string()]).unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:70.0 kg")?;
    app.wait_for("text:18.3%")?;
    app.wait_for("id:extension-action-body")?;
    app.press_ready("id:extension-action-body")?;
    app.wait_for("id:record-more")?;
    let dates: Vec<_> = app
        .screen()
        .layout_nodes()
        .into_iter()
        .filter_map(|n| n.text)
        .filter(|t| {
            t.text
                .text
                .contains(&today().plus_days(-1).0.strftime("%b %-d").to_string())
        })
        .collect();
    assert!(
        !dates.is_empty(),
        "the kept measurement is explicitly dated"
    );
    // A new weight opens the native weight editor directly without writing until saved.
    app.press_ready("id:record-more")?;
    app.press_ready("task-sheet >> Log weight")?;
    app.wait_for("Save weight")?;
    app.press_ready("label:Close")?;
    app.wait_for("text:70.0 kg")?;
    assert_eq!(stored_weights(dir.path()).len(), 1);
    Ok(())
}

#[test]
fn longest_weight_never_squeezes_health_summary_at_narrow_width_or_large_text() -> Result<(), String>
{
    use nsh_core::{Points, Size};
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::GarminHealth]);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT INTO weights (day,kg,logged_at_ms) VALUES (?1,400,0)",
        [today().to_string()],
    )
    .unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), Some(garmin_cn()));
    open_garmin_credentials(&mut app)?;
    app.type_ready("text:粘贴 Garmin 密钥", "GCDC-test-key")?;
    app.press_ready("Connect")?;
    app.wait_for("text:Connected")?;
    close_garmin_credentials(&mut app)?;
    app.wait_for("text:7h 32m")?;
    for scale in [1.0, 1.3, 1.8] {
        app.set_viewport(Size::new(Points(320.0), Points(1000.0)))?;
        app.set_environment("font scale", |e| e.font_scale = scale)?;
        app.wait_for("id:extension-action-body >> text:400.0 kg")?;
        for selector in [
            "id:extension-action-body >> text:400.0 kg",
            "text:7h 32m",
            "text:2,314 kcal",
            "id:extension-action-log-weight",
        ] {
            let layout = app.screen().layout(selector)?.unwrap();
            assert!(!layout.hidden, "{selector} at {scale}");
            assert!(
                layout.bounds.origin.x.0 >= 0.0
                    && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 320.5,
                "{selector} at {scale}: {:?}",
                layout.bounds
            );
        }
    }
    Ok(())
}

#[test]
fn body_overview_uses_the_confirmed_measurements_frozen_profile_and_mass() -> Result<(), String> {
    use navi_health::{
        bodycomp::Sex,
        measurement::{Measurement, UserProfile},
    };
    let dir = tempfile::tempdir().unwrap();
    // The current profile is different from the one used by this measurement.
    let settings = vec![(
        "fixture.settings".into(),
        json!({"height_cm":180,"birth_date":"1981-01-01","sex":"female"}).to_string(),
    )];
    let (app, _) = start_in(Some(dir.path()), settings.clone(), None);
    drop(app);
    let measurement = Measurement::from_evidence(
        58_050,
        Some(517.0),
        &UserProfile {
            height_cm: 170,
            age_years: 23,
            sex: Sex::Male,
        },
        navi_health::bodycomp::Algorithm::Segal,
    )
    .unwrap();
    assert!(measurement.valid());
    let expected = measurement.summary();
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let day = today().to_string();
    let session = "a".repeat(32);
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,58.1,1)",
        [&day],
    )
    .unwrap();
    db.execute(
        "INSERT INTO body_metrics(day,body,fetched_at_ms) VALUES(?1,?2,1)",
        rusqlite::params![
            day,
            serde_json::to_string(measurement.metrics.as_ref().unwrap()).unwrap()
        ],
    )
    .unwrap();
    let saved = json!({"preview":{"source":{"extension":"afu-wl-scale","version":"1.0.0"},
        "session_id":session,"token":"b".repeat(32),"day":day,"measured_at_ms":1,
        "device":{"id":"fixture-device","name":"AFU-WL-TZ-A1"},"measurement":measurement,"existing_kg":null},"confirmed_at_ms":2});
    db.execute(
        "INSERT INTO scale_measurements(day,session_id,body) VALUES(?1,?2,?3)",
        rusqlite::params![day, session, saved.to_string()],
    )
    .unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), settings, None);
    app.wait_for(&format!("text:{:.1}", expected.bmi.unwrap()))?;
    app.wait_for("id:extension-action-body")?;
    app.press_ready("id:extension-action-body")?;
    app.press_ready("Measurement details")?;
    app.wait_for("text:170 cm · Age 23")?;
    app.wait_for(&format!("text:{:.2} kg", expected.fat_mass_kg.unwrap()))?;
    app.wait_for(&format!("text:{:.2} kg", expected.water_mass_kg.unwrap()))?;
    app.press_ready("Edit weight")?;
    app.wait_for("Save weight")?;
    app.wait_for(&format!("text:BMI {:.1}", expected.bmi.unwrap()))?;
    app.set_viewport(nsh_core::Size::new(
        nsh_core::Points(320.0),
        nsh_core::Points(640.0),
    ))?;
    app.set_environment("large text and keyboard", |e| {
        e.font_scale = 1.8;
        e.keyboard_height = nsh_core::Points(240.0);
    })?;
    let actions = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|n| n.test_id.as_deref() == Some("task-actions"))
        .unwrap();
    assert!(actions.bounds.origin.y.0 >= 0.0);
    assert!(actions.bounds.origin.y.0 + actions.bounds.size.height.0 <= 400.5);
    let node = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|n| {
            n.text
                .as_ref()
                .is_some_and(|t| t.text.text == "Save weight")
        })
        .unwrap();
    assert!(
        node.bounds.origin.x.0 >= 19.5
            && node.bounds.origin.x.0 + node.bounds.size.width.0 <= 300.5
    );
    app.set_environment("keyboard hidden", |e| {
        e.keyboard_height = nsh_core::Points(0.0);
        e.font_scale = 1.0;
    })?;
    app.press_ready("label:Back")?;
    app.wait_for("Measurement details")?;
    app.press_ready("label:Close")?;
    app.wait_for("text:58.1 kg")?;
    assert_eq!(stored_weights(dir.path()), [(day, 58.1)]);
    drop(app);
    // Corrupt or stale same-day provenance is different from legacy data:
    // it must not be presented as this weight's composition.
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute("UPDATE weights SET kg=70", []).unwrap();
    drop(db);
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("text:70.0 kg")?;
    app.wait_for("id:extension-action-body")?;
    app.press_ready("id:extension-action-body")?;
    app.wait_for("text:Measure with your scale to add body composition.")?;
    assert!(!app.shows("Measurement details"));
    Ok(())
}

#[test]
fn saved_weight_keeps_failed_edits_until_discard_or_save() -> Result<(), String> {
    use nsh_testing::DialogAnswer;
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), vec![], None);
    drop(app);
    seed_weight(dir.path(), 69.0);
    let (mut app, _) = start_in(Some(dir.path()), vec![], None);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    app.wait_for("id:extension-action-body")?;
    app.press_ready("id:extension-action-body")?;
    app.press_ready("Edit weight")?;
    app.wait_for("label:Weight")?;
    app.clear_ready("label:Weight")?;
    app.type_ready("label:Weight", "70")?;
    db.execute_batch("CREATE TRIGGER reject_weight BEFORE INSERT ON weights BEGIN SELECT RAISE(ABORT,'fixture refuses writes'); END;").unwrap();
    app.press_ready("Save weight")?;
    app.wait_for("Could not save changes. Check device storage and try again.")?;
    app.on_dialog(|dialog| {
        assert_eq!(dialog.title.as_deref(), Some("Discard unsaved changes?"));
        DialogAnswer::Press("Keep editing".into())
    });
    app.press_ready("label:Back")?;
    app.wait_for("Save weight")?;
    db.execute("DROP TRIGGER reject_weight", []).unwrap();
    app.press_ready("Save weight")?;
    app.wait_for("Edit weight")?;
    assert_eq!(stored_weights(dir.path()), [(today().to_string(), 70.)]);
    app.press_ready("Edit weight")?;
    app.type_ready("label:Weight", ".1")?;
    app.on_dialog(|_| DialogAnswer::Press("Discard".into()));
    app.press_ready("label:Back")?;
    app.wait_for("Edit weight")?;
    assert_eq!(stored_weights(dir.path())[0].1, 70.);
    Ok(())
}

#[test]
fn today_opens_the_displayed_earlier_weight_instead_of_creating_a_new_one() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let previous = today().plus_days(-1);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,0)",
        rusqlite::params![previous.to_string(), 69.0],
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.wait_for("id:extension-action-body")?;
    app.press_ready("id:extension-action-body")?;
    app.wait_for("task-sheet >> text:69.0")?;
    app.wait_for("task-sheet >> text:Recorded weight")?;
    assert!(!app.shows("task-sheet >> text:Details"));
    assert!(!app.shows("task-sheet >> text:—"));
    app.press_ready("Edit weight")?;
    app.wait_for("label:Weight")?;
    app.clear_ready("label:Weight")?;
    app.type_ready("label:Weight", "70")?;
    app.press_ready("Save weight")?;
    app.wait_for("Edit weight")?;
    assert_eq!(stored_weights(dir.path()), [(previous.to_string(), 70.)]);
    Ok(())
}
