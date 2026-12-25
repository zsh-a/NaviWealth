//! The AI-native Review: a reading is explicit and consented, its figures are app facts that open
//! their calculation, a reply that writes a number is rejected, and without a model the page names
//! the fix instead of inventing a rule-written summary.
use crate::common;
use common::*;
use navi_finance::{
    account::{Account, AccountKind, defaults},
    journal::{self, Entry, Source},
    repository,
};

fn reading_reply(text: &str) -> Value {
    json!({"model":"test-model","stop_reason":"tool_use","content":[{
        "type":"tool_use","id":"reading-1","name":"emit_result",
        "input":{
            "reading":[{"text":text,"fact":null},{"text":null,"fact":"spend"},{"text":".","fact":null}],
            "highlights":[{"claim":[{"text":"Largest: ","fact":null},{"text":null,"fact":"top_category"}],
                "note":"Most of it was dining","ask":"Where did the money go?"}],
            "questions":["How does this compare?"]
        }
    }]})
}

fn seeded(dir: &Path) {
    let db = prepared_db(dir);
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    // Last week's dinner, so the last complete week has a reading to generate.
    let entry = Entry {
        id: "dinner".into(),
        at: today().plus_days(-7).0.at(19, 0, 0, 0),
        payee: "Dinner".into(),
        note: String::new(),
        source: Source::Manual,
    };
    repository::save(
        &db,
        &journal::spend(entry, &cash, &defaults::expense("餐饮"), 12_000).unwrap(),
    )
    .unwrap();
}

fn extension_action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    common::review::press(app, &selector)
}

fn extension_dialog(app: &mut Headless, selector: &str) -> Result<(), String> {
    app.answer_dialogs_myself();
    let dialogs = app.screen().dialogs().len();
    common::review::press(app, selector)?;
    app.wait_until("native Review confirmation", GONE, |screen| {
        screen.dialogs().len() > dialogs
    })
}

fn generate(app: &mut Headless) -> Result<(), String> {
    extension_dialog(app, "id:extension-action-generate-reading")?;
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Send".into()))
}

fn open_reading(app: &mut Headless) -> Result<(), String> {
    extension_action(app, "open-reading")?;
    app.wait_for("text:AI reading")
}

fn type_question(app: &mut Headless, question: &str) -> Result<(), String> {
    app.wait_for("label:Ask about this period")?;
    app.clear_ready("label:Ask about this period")?;
    app.type_ready("label:Ask about this period", question)
}

#[test]
fn generated_review_reading_uses_scoped_facts_and_explicit_native_consent() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    for (offset, grams) in [(-7, 300.5), (-14, 175.0)] {
        let mut meal = decode_meals(&pasta_today()[0].1).remove(0);
        meal.id = format!("review-meal{offset}");
        meal.day = today().plus_days(offset);
        meal.foods[0].grams = grams;
        navi_health::store::save_meal(&db, &meal).unwrap();
        for (suffix, slot) in [
            ("morning", navi_health::meal::MealSlot::Breakfast),
            ("evening", navi_health::meal::MealSlot::Dinner),
        ] {
            meal.id = format!("review-meal{offset}-{suffix}");
            meal.slot = slot;
            meal.foods[0].grams = 100.;
            navi_health::store::save_meal(&db, &meal).unwrap();
        }
    }
    db.execute_batch(
        "INSERT INTO dining_bills VALUES('dinner',2,0);
                      INSERT INTO meal_payments VALUES('review-meal-7','dinner');",
    )
    .unwrap();
    let fact_provider = json!({
        "manifest":{"id":"reading-fact-fixture","name":"Reading fact fixture","version":"1.0.0","api":"4","slots":["today-cards","review-sections"],"permissions":["publish-facts"]},
        "script":"export function readFacts(data) { return data.scope.type === 'today' ? [{id:'today-only',label:'Current-day fixture',value:99,unit:'count'}] : [{id:'period-value',label:'Selected-period fixture',value:77,unit:'count'}]; } export function Contribution(){return null;}"
    });
    let package =
        navi_extensions::Package::from_source_json(fact_provider.to_string().as_bytes()).unwrap();
    db.execute(
        "INSERT INTO ext_packages(ext,body) VALUES(?1,?2)",
        rusqlite::params![package.manifest.id, package.encode().unwrap()],
    )
    .unwrap();
    db.execute_batch("INSERT INTO ext_state VALUES('reading-fact-fixture',1); INSERT INTO ext_grants VALUES('reading-fact-fixture','publish-facts',1);").unwrap();
    db.execute(
        "INSERT INTO review_notes(day,text,updated_at_ms) VALUES(?1,'Private note fixture',0)",
        [today().plus_days(-7).to_string()],
    )
    .unwrap();

    let model = network(200, reading_reply("Last week you spent "));
    let (mut app, storage) = start_in(Some(dir.path()), account(false), Some(model.clone()));
    app.press_ready("label:Review")?;
    app.wait_for("id:extension-action-open-reading")?;
    assert!(
        model.requests().is_empty(),
        "review summary is entirely local"
    );
    extension_action(&mut app, "open-reading")?;
    app.wait_for("text:AI reading")?;
    assert!(model.requests().is_empty(), "opening a reading never sends");
    extension_dialog(&mut app, "id:extension-action-generate-reading")?;
    assert!(
        model.requests().is_empty(),
        "the first request needs authorization"
    );
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Cancel".into()))?;
    assert!(model.requests().is_empty(), "cancelled reading never sends");
    extension_dialog(&mut app, "id:extension-action-generate-reading")?;
    assert!(model.requests().is_empty());
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Send".into()))?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    assert_eq!(model.requests().len(), 1);
    let nsh_core::platform::HttpBody::Bytes(body) = &model.requests()[0].body else {
        panic!("JSON request");
    };
    let sent = String::from_utf8_lossy(body);
    assert!(sent.contains("top_category"));
    assert!(sent.contains("Intake per three-meal day (1/7)") && sent.contains("501 kcal"));
    assert!(sent.contains("Previous intake per three-meal day (1/7)") && sent.contains("375 kcal"));
    assert!(sent.contains("Linked meal cost") && sent.contains("¥60.00"));
    assert!(sent.contains("Three meals / partial / unlogged days"));
    assert!(!sent.contains("Tomato pasta") && !sent.contains("review-meal-7"));
    assert!(sent.contains("ext:reading-fact-fixture.period-value") && sent.contains("77"));
    assert!(!sent.contains("Dinner") && !sent.contains("Private note fixture"));
    assert!(
        !sent.contains("today-only"),
        "a historical reading cannot include today's facts"
    );
    use nsh_core::geometry::{Points, Size};
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large reading text", |e| e.font_scale = 1.3)?;
    for selector in [
        "text:Last week you spent ¥120.00.",
        "id:extension-action-reading-fact-1",
    ] {
        let layout = app.screen().layout(selector)?.expect("reading content");
        assert!(
            !layout.hidden
                && layout.bounds.origin.x.0 >= 0.0
                && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1,
            "{layout:?}"
        );
    }
    app.set_environment("normal reading text", |e| e.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    extension_dialog(&mut app, "id:extension-action-reading-fact-1")?;
    let fact_dialog = app.pending_dialog().unwrap();
    assert!(
        fact_dialog
            .message
            .as_deref()
            .unwrap_or_default()
            .contains("Confirmed spending ¥120.00")
    );
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Done".into()))?;
    app.press_ready("label:Back")?;
    app.wait_for("id:extension-action-open-reading")?;
    // Overview shows the same persisted reading and usable citation, not a teaser.
    app.wait_for("text:Last week you spent ¥120.00.")?;
    app.wait_for("id:extension-action-reading-fact-1")?;
    extension_action(&mut app, "open-reading")?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    assert_eq!(
        model.requests().len(),
        1,
        "Back and reopening do not replay the reading"
    );
    app.wait_for("text:Follow-up questions")?;
    app.press_ready("text:How does this compare?")?;
    app.wait_for("label:Message")?;
    let follow_up = app
        .screen()
        .input_text("label:Message")?
        .unwrap_or_default();
    assert!(follow_up.starts_with("How does this compare?\n\nReview period:"));
    assert_eq!(model.requests().len(), 1, "opening a follow-up never sends");
    let kept = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), kept, Some(model.clone()));
    app.press_ready("label:Review")?;
    extension_action(&mut app, "open-reading")?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    assert_eq!(
        model.requests().len(),
        1,
        "restart loads the saved reading without sending"
    );
    Ok(())
}

#[test]
fn stale_reading_preserves_original_citations_until_explicit_update() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let purchase = |id: &str, offset, amount| {
        let entry = Entry {
            id: id.into(),
            at: today().plus_days(offset).0.at(12, 0, 0, 0),
            payee: "Lunch".into(),
            note: String::new(),
            source: Source::Manual,
        };
        let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
        repository::save(
            &db,
            &journal::spend(entry, &cash, &defaults::expense("餐饮"), amount).unwrap(),
        )
        .unwrap();
    };
    purchase("comparison", -14, 7_200);
    let model = network(200, reading_reply("Last week you spent "));
    let (mut app, storage) = start_in(Some(dir.path()), account(true), Some(model.clone()));
    app.press_ready("label:Review")?;
    app.wait_for("id:review-metric-spending >> text:66.7% more vs. prior week")?;
    extension_action(&mut app, "generate-reading")?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    let nsh_core::platform::HttpBody::Bytes(body) = &model.requests()[0].body else {
        panic!("expected JSON request");
    };
    assert!(String::from_utf8_lossy(body).contains("66.7% more"));
    open_reading(&mut app)?;
    app.press_ready("label:Currency: USD")?;
    app.wait_for("text:Generate reading")?;
    assert!(!app.shows("text:Last week you spent ¥120.00."));
    app.press_ready("label:Currency: CNY")?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    let kept = storage.entries().into_iter().collect();
    drop(app);

    purchase("late", -7, 3000);
    let (mut app, _) = start_in(Some(dir.path()), kept, Some(model.clone()));
    app.press_ready("label:Review")?;
    app.wait_for("text:Update reading")?;
    app.wait_for("id:review-metric-spending >> text:¥150.00")?;
    assert!(!app.shows("text:Last week you spent ¥120.00."));
    open_reading(&mut app)?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    app.wait_for("text:Update reading")?;
    extension_dialog(&mut app, "id:extension-action-reading-fact-1")?;
    assert!(
        app.pending_dialog()
            .unwrap()
            .message
            .as_deref()
            .unwrap()
            .contains("Confirmed spending ¥120.00")
    );
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Done".into()))?;
    assert_eq!(
        model.requests().len(),
        1,
        "a data change must not contact the model"
    );
    extension_action(&mut app, "generate-reading")?;
    app.wait_for("text:Last week you spent ¥150.00.")?;
    assert_eq!(model.requests().len(), 2);
    assert!(!app.shows("text:Update reading"));
    Ok(())
}

#[test]
fn generated_reading_stops_and_rejects_model_written_numbers() -> Result<(), String> {
    use nsh_testing::StubRoute;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let (send_held, held) = std::sync::mpsc::channel();
    let request_count = AtomicUsize::new(0);
    let mut complete = reading_reply("Last week you spent ");
    complete["content"][0]["input"]["highlights"] = json!([
        {"claim":[{"text":"Dining matters.","fact":null}],"note":"a".repeat(320),"ask":"Why dining?"},
        {"claim":[{"text":"A second observation.","fact":null}],"note":"b".repeat(320),"ask":"What about habits?"},
        {"claim":[{"text":"Another observation.","fact":null}],"note":"c".repeat(320),"ask":"What about next week?"}
    ]);
    complete["content"][0]["input"]["questions"] =
        json!(["How does this compare?", "How was dining?", "What changed?"]);
    let model = Arc::new(StubNetwork::new([(
        MESSAGES.to_owned(),
        StubRoute::Handler(Arc::new(move |_, reply| {
            match request_count.fetch_add(1, Ordering::Relaxed) {
                0 => send_held.send(reply).unwrap(),
                1 => reply.send(response(200, reading_reply("You spent 120 yuan "))),
                _ => reply.send(response(200, complete.clone())),
            }
        })),
    )]));
    let (mut app, _) = start_in(Some(dir.path()), account(false), Some(model.clone()));
    app.press_ready("label:Review")?;
    extension_action(&mut app, "open-reading")?;
    app.wait_for("text:AI reading")?;
    extension_dialog(&mut app, "id:extension-action-generate-reading")?;
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Send".into()))?;
    app.wait_for("id:extension-action-stop-reading")?;
    let late_reply = held
        .recv_timeout(GONE)
        .map_err(|_| "Reading request not sent")?;
    extension_action(&mut app, "stop-reading")?;
    app.wait_for("id:extension-action-generate-reading")?;
    late_reply.send(response(200, reading_reply("This stopped reading spent ")));
    app.wait(Duration::from_millis(100))?;
    assert!(
        !app.screen()
            .matches("text:This stopped reading spent ¥120.00.")?
    );
    assert_eq!(model.requests().len(), 1);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let table_present: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='review_readings')",
        [],
        |row| row.get(0),
    ).unwrap();
    if table_present {
        assert_eq!(
            db.query_row("SELECT count(*) FROM review_readings", [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
    extension_action(&mut app, "generate-reading")?;
    app.wait_for("text:/.*READING-NUMBER.*/")?;
    assert!(!app.screen().matches("text:You spent 120 yuan ¥120.00.")?);
    extension_action(&mut app, "generate-reading")?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    use nsh_core::geometry::Points;
    app.wait_for("id:reading-list")?;
    for _ in 0..20 {
        if app.screen().matches("text:What changed?")? {
            break;
        }
        if app.scroll("id:reading-list", Points(320.0)).is_err() {
            break;
        }
    }
    app.wait_for("text:What changed?")?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    assert!(!app.screen().matches("id:extension-action-reading-next")?);
    assert_eq!(model.requests().len(), 3);
    Ok(())
}

#[test]
fn generated_reading_no_model_and_scoped_question_remain_native_workflows() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    use nsh_core::platform::{Locale, LocaleSettings};
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("Monday-first Review", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
    })?;
    app.press_ready("label:Review")?;
    open_reading(&mut app)?;
    app.wait_for("id:review-presented-period")?;
    for active in ["This week", "This month"] {
        common::review::choose(&mut app, active)?;
        app.wait_for("text:Readings are available once this period ends.")?;
        assert!(!app.shows("id:extension-action-generate-reading"));
    }
    common::review::choose(&mut app, "Last week")?;
    extension_action(&mut app, "generate-reading")?;
    app.wait_for("text:No AI model configured")?;
    app.wait_for("text:/.*MODEL-NONE.*/")?;
    extension_action(&mut app, "reading-model-settings")?;
    app.wait_for("text:Add model")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:AI reading")?;
    app.wait_for("label:Ask about this period")?;
    let last = *navi_health::review::period_days(navi_health::review::Period::Week, today(), 1)
        .last()
        .unwrap();
    let line = "x".repeat(190);
    let typed = format!("Note: {line}");
    app.type_ready("label:Ask about this period", &typed)?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let kept_note = || {
        db.query_row(
            "SELECT text FROM review_notes WHERE day=?1",
            [last.to_string()],
            |row| row.get::<_, String>(0),
        )
        .ok()
    };
    extension_dialog(&mut app, "id:extension-action-reading-ask")?;
    assert_eq!(kept_note(), None);
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Cancel".into()))?;
    assert_eq!(kept_note(), None);
    extension_dialog(&mut app, "id:extension-action-reading-ask")?;
    let message = app
        .pending_dialog()
        .unwrap()
        .message
        .as_deref()
        .unwrap_or_default();
    assert!(
        message.contains(&line) && message.contains(&last.to_string()),
        "{message}"
    );
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Save note".into()))?;
    app.wait_until("the confirmed Review note is saved", GONE, |_| {
        kept_note().as_deref() == Some(line.as_str())
    })?;
    app.clear_ready("label:Ask about this period")?;
    app.type_ready("label:Ask about this period", "Why did dining drop?")?;
    extension_action(&mut app, "reading-ask")?;
    app.wait_for("label:Message")?;
    let draft = app
        .screen()
        .input_text("label:Message")?
        .unwrap_or_default();
    assert!(draft.starts_with("Why did dining drop?\n\nReview period:"));
    assert!(draft.contains("spending currency: CNY."));
    Ok(())
}

#[test]
fn a_gateway_failure_returns_only_the_safe_status_without_retry() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let model = network(
        401,
        json!({"error":{"message":"private fixture credential contents"}}),
    );
    let (mut app, _) = start_in(Some(dir.path()), account(false), Some(model.clone()));
    app.press_ready("label:Review")?;
    open_reading(&mut app)?;
    generate(&mut app)?;
    app.wait_for("text:Code HTTP 401")?;
    assert_eq!(model.requests().len(), 1);
    assert!(!app.shows("private fixture credential contents"));
    Ok(())
}

#[test]
fn the_ask_bar_keeps_a_note_or_opens_the_question_in_the_conversation() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Review")?;
    app.wait_for("id:native-review-overview")?;
    // The ask bar lives with the full reading; the overview offers one entry.
    open_reading(&mut app)?;
    type_question(&mut app, "Note: cooked at home more")?;
    extension_dialog(&mut app, "id:extension-action-reading-ask")?;
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Save note".into()))?;
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    app.wait_until("the exact note is saved", GONE, |_| {
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM review_notes WHERE text='cooked at home more')",
            [],
            |row| row.get::<_, bool>(0),
        )
        .unwrap()
    })?;
    type_question(&mut app, "Why did dining drop?")?;
    extension_action(&mut app, "reading-ask")?;
    app.wait_for("label:Message")?;
    let draft = app
        .screen()
        .input_text("label:Message")?
        .unwrap_or_default();
    assert!(draft.starts_with("Why did dining drop?\n\nReview period:"));
    assert!(draft.contains("spending currency: CNY."));
    Ok(())
}

fn month(back: i32) -> (Day, Day) {
    let days = navi_health::review::period_days(navi_health::review::Period::Month, today(), back);
    (*days.first().unwrap(), *days.last().unwrap())
}

fn choose_previous_month(app: &mut Headless) -> Result<(), String> {
    app.wait_for("id:review-presented-period")?;
    common::review::choose(app, "Last month")?;
    common::review::selected(app, "month-1")
}

#[test]
fn overview_ask_entry_opens_an_unsent_scoped_question() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let network = network(200, reading_reply("Last week you spent "));
    let (mut app, _) = start_in(Some(dir.path()), account(false), Some(network.clone()));
    app.press_ready("label:Review")?;
    choose_previous_month(&mut app)?;
    // One quiet entry replaces the overview's composer and suggestion chips.
    assert!(!app.shows("label:Ask about this period"));
    assert!(!app.shows("id:extension-action-reading-suggestion-0"));
    extension_action(&mut app, "ask-period")?;
    app.wait_for("label:Message")?;
    let (from, to) = month(1);
    let (pf, pt) = month(2);
    let expected = format!(
        "Anything notable this period?\n\nReview period: {from} to {to} (inclusive); previous comparison: {pf} to {pt}; spending currency: CNY."
    );
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some(expected.as_str())
    );
    assert!(
        network.requests().is_empty(),
        "the overview question stays unsent"
    );
    Ok(())
}

fn weight_reply() -> Value {
    json!({"model":"test-model","stop_reason":"tool_use","content":[{
        "type":"tool_use","id":"reading-weight","name":"emit_result","input":{
            "reading":[{"text":"Weight trend: ","fact":null},{"text":null,"fact":"weight_change"}],
            "highlights":[],"questions":[]
        }
    }]})
}

#[test]
fn historical_weight_strip_and_reading_use_the_same_seven_day_means() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let (from, to) = month(1);
    // Endpoint means differ materially from first/last raw measurements.
    let length = to.days_since(from);
    for offset in -6..=length {
        let kg = if offset < 0 {
            80.0
        } else if offset == 0 {
            70.0
        } else if offset == length {
            60.0
        } else {
            72.0
        };
        db.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,0)",
            rusqlite::params![from.plus_days(offset).to_string(), kg],
        )
        .unwrap();
    }
    let model = network(200, weight_reply());
    let (mut app, _) = start_in(Some(dir.path()), account(false), Some(model.clone()));
    app.press_ready("label:Review")?;
    choose_previous_month(&mut app)?;
    app.wait_for("id:review-metric-weight >> text:/^−8.3 kg/")?;
    assert!(!app.shows("text:−10.0 kg"));
    extension_action(&mut app, "open-body")?;
    app.wait_for("text:Weight trend change in this period")?;
    app.wait_for("text:−8.3 kg")?;
    app.press_ready("label:Back")?;
    open_reading(&mut app)?;
    generate(&mut app)?;
    app.wait_for("text:Weight trend: −8.3 kg")?;
    let nsh_core::platform::HttpBody::Bytes(bytes) = &model.requests()[0].body else {
        panic!("JSON request")
    };
    let sent = String::from_utf8_lossy(bytes);
    assert!(
        sent.contains("weight_change") && sent.contains("−8.3 kg"),
        "{sent}"
    );
    extension_dialog(&mut app, "id:extension-action-reading-fact-1")?;
    let body = app
        .pending_dialog()
        .unwrap()
        .message
        .as_deref()
        .unwrap_or_default();
    assert!(body.contains("Trailing seven-calendar-day means"));
    assert!(body.contains(&from.to_string()) && body.contains(&to.to_string()));
    assert!(body.contains("78.57 kg") && body.contains("70.29 kg"));
    app.answer_dialog(nsh_testing::DialogAnswer::Press("Done".into()))?;
    drop(app);

    // The same records reach the general assistant through its actual
    // bounded summary tool, not a second UI approximation.
    let provider = common::provider::Provider::new(vec![
        common::provider::Reply::Tool(
            "weight-period",
            "summarize_health",
            json!({"from":from.to_string(),"to":to.to_string()}),
        ),
        common::provider::Reply::Text("The recorded trend fell."),
    ]);
    let (mut app, _) = start_in(Some(dir.path()), provider.account(), None);
    app.press_ready("label:Review")?;
    choose_previous_month(&mut app)?;
    open_reading(&mut app)?;
    type_question(&mut app, "How is my weight trending?")?;
    extension_action(&mut app, "reading-ask")?;
    app.wait_for("label:Message")?;
    assert!(provider.requests().is_empty());
    app.press_ready("label:Send message")?;
    app.wait_for("The recorded trend fell.")?;
    let requests = provider.requests();
    let message = requests[1]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "tool" && m["tool_call_id"] == "weight-period")
        .unwrap();
    let result: Value = serde_json::from_str(message["content"].as_str().unwrap()).unwrap();
    assert_eq!(result["current"]["weight"]["trend_change_kg"], -8.3);
    assert_eq!(result["current"]["range"]["from"], from.to_string());
    assert_eq!(result["current"]["range"]["to"], to.to_string());
    Ok(())
}

#[test]
fn sparse_weight_does_not_become_a_first_last_change() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let (from, to) = month(1);
    for (day, kg) in [(from, 70.0), (to, 65.0)] {
        db.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,0)",
            rusqlite::params![day.to_string(), kg],
        )
        .unwrap();
    }
    let (mut app, _) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Review")?;
    choose_previous_month(&mut app)?;
    extension_action(&mut app, "open-body")?;
    app.wait_for("text:Weight trend change in this period")?;
    app.wait_for("text:—")?;
    assert!(!app.shows("text:−5.0 kg"));
    Ok(())
}

#[test]
fn a_historical_question_opens_a_new_unsent_draft_with_dates_and_currency() -> Result<(), String> {
    use common::provider::{Provider, Reply, attach_photo, records};
    use navi_finance::currency::Currency;
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let (from, to) = month(1);
    let (pf, pt) = month(2);
    let usd = Account::new_in(AccountKind::Assets, "Dollar bank", Currency::USD).unwrap();
    repository::create_account(&db, &usd).unwrap();
    repository::save(
        &db,
        &journal::spend(
            Entry {
                id: "historical-dollar".into(),
                at: from.0.at(12, 0, 0, 0),
                payee: "Foreign meal".into(),
                note: String::new(),
                source: Source::Manual,
            },
            &usd,
            &defaults::expense("餐饮").in_currency(Currency::USD),
            4250,
        )
        .unwrap(),
    )
    .unwrap();
    let model = Provider::new(vec![Reply::Text("That historical period is clear.")]);
    let (mut app, storage) = start_in(Some(dir.path()), model.account(), None);
    app.press_ready("label:Personal Agent")?;
    app.type_ready("label:Message", "Unsent lunch draft")?;
    attach_photo(&mut app)?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Review")?;
    choose_previous_month(&mut app)?;
    open_reading(&mut app)?;
    app.press_ready("label:Currency: USD")?;
    type_question(&mut app, "What changed in spending?")?;
    extension_action(&mut app, "reading-ask")?;
    app.wait_for("label:Message")?;
    let expected = format!(
        "What changed in spending?\n\nReview period: {from} to {to} (inclusive); previous comparison: {pf} to {pt}; spending currency: USD."
    );
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some(expected.as_str())
    );
    assert!(!app.shows("label:Remove photo"));
    assert!(
        model.requests().is_empty(),
        "opening a question never sends it"
    );
    let drafts = records(dir.path(), "assistant_sessions");
    assert_eq!(drafts.len(), 2);
    let old = drafts
        .iter()
        .find(|s| s["composer"] == "Unsent lunch draft")
        .unwrap();
    assert_eq!(old["attachments"].as_array().unwrap().len(), 1);
    assert!(
        drafts
            .iter()
            .any(|s| s["composer"] == expected && s["attachments"].as_array().unwrap().is_empty())
    );

    let kept = storage.entries().into_iter().collect();
    drop(app);
    let (mut app, _) = start_in(Some(dir.path()), kept, None);
    app.press_ready("label:Personal Agent")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some(expected.as_str())
    );
    assert!(model.requests().is_empty(), "restart never sends the draft");
    app.press_ready("label:Send message")?;
    app.wait_for("That historical period is clear.")?;
    assert_eq!(model.requests().len(), 1);
    assert!(model.requests()[0].to_string().contains(&from.to_string()));
    assert!(model.requests()[0].to_string().contains(&to.to_string()));
    app.wait_for_gone("text:Stop", GONE)?;
    app.press_ready("label:Threads")?;
    app.press_ready("id:thread-drawer >> text:Drafts & approvals")?;
    app.press_ready("text:Unsent lunch draft")?;
    assert_eq!(
        app.screen().input_text("label:Message")?,
        Some("Unsent lunch draft")
    );
    app.wait_for("label:Remove photo")?;
    Ok(())
}

#[test]
fn current_week_questions_stop_at_today_and_reading_questions_keep_historical_dates()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    seeded(dir.path());
    let model = network(200, reading_reply("Last week you spent "));
    let (mut app, _) = start_in(Some(dir.path()), account(false), Some(model.clone()));
    app.press_ready("label:Review")?;
    open_reading(&mut app)?;
    app.wait_for("id:review-presented-period")?;
    common::review::choose(&mut app, "This week")?;
    app.wait_for("text:Readings are available once this period ends.")?;
    type_question(&mut app, "How is my weight trending?")?;
    extension_action(&mut app, "reading-ask")?;
    app.wait_for("label:Message")?;
    let draft = app
        .screen()
        .input_text("label:Message")?
        .unwrap_or_default()
        .to_owned();
    assert!(draft.starts_with("How is my weight trending?"));
    assert!(draft.contains(&format!("to {} (inclusive)", today())));
    assert!(draft.contains(&format!(
        "to {}; spending currency: CNY.",
        today().plus_days(-7)
    )));
    assert!(model.requests().is_empty());
    app.press_ready("label:Back")?;
    app.wait_for("id:review-presented-period")?;
    common::review::choose(&mut app, "Last week")?;
    generate(&mut app)?;
    app.wait_for("text:Last week you spent ¥120.00.")?;
    app.press_ready("text:How does this compare?")?;
    app.wait_for("label:Message")?;
    let current = app
        .screen()
        .input_text("label:Message")?
        .unwrap_or_default()
        .to_owned();
    assert!(current.starts_with("How does this compare?"));
    assert!(!current.contains(&format!("to {} (inclusive)", today())));
    assert_eq!(
        model.requests().len(),
        1,
        "reading follow-up is still unsent"
    );
    let drafts = common::provider::records(dir.path(), "assistant_sessions");
    assert!(drafts.iter().any(|s| s["composer"] == draft));
    assert!(drafts.iter().any(|s| s["composer"] == current));
    Ok(())
}
