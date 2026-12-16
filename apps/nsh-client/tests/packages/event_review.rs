use crate::common;
use common::{provider::records, *};
use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};

fn reply(text: &str) -> Value {
    json!({"model":"review-fixture","stop_reason":"tool_use","content":[{
    "type":"tool_use","id":"review-event","name":"emit_result","input":{
        "reading":[{"text":text,"fact":null},{"text":null,"fact":"event"},{"text":". Coffee logged before the event: ","fact":null},{"text":null,"fact":"companion-coffee"},{"text":". Sleep: ","fact":null},{"text":null,"fact":"sleep"},{"text":".","fact":null}],
        "highlights":[],"questions":["What else should I record?"]
    }}]})
}

fn seeded(dir: &Path) -> rusqlite::Connection {
    install_optional_fixtures(dir, &[OptionalFixture::Events]);
    let db = prepared_db(dir);
    let day = today();
    let at = |hour| {
        jiff::tz::TimeZone::UTC
            .to_timestamp(day.0.at(hour, 0, 0, 0))
            .unwrap()
            .as_millisecond()
    };
    let coffee = RecordKind {
        id: "coffee".into(),
        name: "咖啡".into(),
        value: ValueSpec::Quantity {
            unit: "杯".into(),
            step: 1,
        },
        pinned: true,
    };
    let headache = RecordKind {
        id: "headache".into(),
        name: "头疼".into(),
        value: ValueSpec::Scale,
        pinned: true,
    };
    let haircut = RecordKind {
        id: "haircut".into(),
        name: "理发".into(),
        value: ValueSpec::Occurrence,
        pinned: false,
    };
    for (i, (hour, kind, value)) in [
        (9, coffee.clone(), EventValue::Quantity(2)),
        (14, headache, EventValue::Scale(3)),
        (16, coffee, EventValue::Quantity(5)),
        (10, haircut, EventValue::Occurrence),
    ]
    .into_iter()
    .enumerate()
    {
        let event = StoredEvent {
            id: format!("{i:032x}"),
            extension_id: "events".into(),
            extension_name: "日常追踪".into(),
            kind,
            day: day.to_string(),
            at_ms: at(hour),
            value,
        };
        db.execute(
            "INSERT INTO ext_events(id,ext,body) VALUES(?1,'events',?2)",
            rusqlite::params![event.id, serde_json::to_string(&event).unwrap()],
        )
        .unwrap();
    }
    for (offset, seconds) in [(0, 25_500), (-1, 25_200), (-2, 28_800), (-31, 36_000)] {
        let day = day.plus_days(offset).to_string();
        db.execute(
            "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,0)",
            rusqlite::params![day, json!({"day":day,"sleep_seconds":seconds}).to_string()],
        )
        .unwrap();
    }
    db
}

fn open_event(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Records")?;
    let ready = |app: &mut Headless, selector: &str| -> Result<(), String> {
        app.wait_until(selector, GONE, |screen| {
            screen.enabled(selector).unwrap_or(false)
        })?;
        app.press_ready(selector)
    };
    ready(app, "label:Record type: Event")?;
    ready(app, "text:头疼")?;
    app.wait_for("task-sheet >> text:3/5")?;
    Ok(())
}

#[test]
fn event_review_works_without_sleep_access_and_adds_it_only_when_granted() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seeded(dir.path());
    let model = network(200, reply("Logged severity: "));
    let (mut app, _) = start_in(Some(dir.path()), account(false), Some(model.clone()));
    open_event(&mut app)?;
    assert!(!app.shows("text:AI review"));
    drop(app);
    db.execute(
        "UPDATE ext_grants SET granted=1 WHERE ext='events' AND permission='model-calls'",
        [],
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), account(false), Some(model.clone()));
    open_event(&mut app)?;
    app.on_dialog(|dialog| {
        let text = dialog.message.as_deref().unwrap_or_default();
        assert!(
            text.contains("2 杯") && !text.contains("7 h 05 min") && !text.contains("7 h 30 min")
        );
        nsh_testing::DialogAnswer::Press("Cancel".into())
    });
    app.press_ready("text:AI review")?;
    app.wait_for_gone("text:Reviewing the event…", GONE)?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("text:理发")?;
    app.on_dialog(|dialog| {
        let text = dialog.message.as_deref().unwrap_or_default();
        assert!(text.contains("Logs over 7 days through this entry: 1"));
        assert!(!text.contains("Sleep") && !text.contains("咖啡"));
        nsh_testing::DialogAnswer::Press("Cancel".into())
    });
    app.press_ready("text:AI review")?;
    app.wait_for_gone("text:Reviewing the event…", GONE)?;
    assert!(model.requests().is_empty());
    drop(app);
    db.execute(
        "UPDATE ext_grants SET granted=1 WHERE ext='events' AND permission='read-health'",
        [],
    )
    .unwrap();
    let (mut app, storage) = start_in(Some(dir.path()), account(false), Some(model.clone()));
    open_event(&mut app)?;
    app.wait_for("text:AI review")?;
    app.on_dialog(|dialog| {
        assert_eq!(dialog.title.as_deref(), Some("Send event review?"));
        let text = dialog.message.as_deref().unwrap_or_default();
        assert!(
            text.contains("2 杯") && text.contains("7 h 05 min") && text.contains("7 h 30 min")
        );
        assert!(text.contains("https://api.anthropic.com/v1"));
        nsh_testing::DialogAnswer::Press("Cancel".into())
    });
    app.press_ready("text:AI review")?;
    app.wait_for_gone("text:Reviewing the event…", GONE)?;
    assert!(model.requests().is_empty());
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Send review".into()));
    app.press_ready("text:AI review")?;
    app.wait_for(
        "text:Logged severity: 3/5. Coffee logged before the event: 2 杯. Sleep: 7 h 05 min.",
    )?;
    app.wait_for("text:Show recorded figures")?;
    app.wait_for_gone("task-sheet", GONE)?;
    assert_eq!(model.requests().len(), 1);
    let nsh_core::platform::HttpBody::Bytes(bytes) = &model.requests()[0].body else {
        panic!("request body")
    };
    let sent = String::from_utf8_lossy(bytes);
    assert!(sent.contains("companion-coffee") && sent.contains("2 杯"));
    assert!(
        !sent.contains("5 杯") && !sent.contains("理发"),
        "no later or unrelated event data"
    );
    assert!(sent.contains("7 h 30 min") && sent.contains("0 h 25 min"));
    app.press_ready("text:Show recorded figures")?;
    app.wait_for("text:7 h 30 min")?;
    let kept = records(dir.path(), "assistant_sessions").remove(0);
    let receipt = kept["messages"][1]["event_review_receipt"].clone();
    assert_eq!(
        receipt["snapshot"]["source"]["version"],
        navi_extensions::Package::parse(navi_extensions::examples::GENERAL_EVENTS)
            .unwrap()
            .manifest
            .version
    );
    assert!(
        kept["history"].as_array().unwrap().is_empty(),
        "host receipt is not fabricated provider history"
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_audit WHERE ext='events' AND event='model-review-requested'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    let entries = storage.entries().into_iter().collect();
    drop(app);
    db.execute(
        "UPDATE ext_grants SET granted=0 WHERE ext='events' AND permission='model-calls'",
        [],
    )
    .unwrap();
    let (mut app, _) = start_in(Some(dir.path()), entries, Some(model.clone()));
    app.press_ready("label:Personal Agent")?;
    app.wait_for(
        "text:Logged severity: 3/5. Coffee logged before the event: 2 杯. Sleep: 7 h 05 min.",
    )?;
    assert_eq!(
        model.requests().len(),
        1,
        "restart and revoke keep historical receipt without replay"
    );
    app.press_ready("label:Back")?;
    open_event(&mut app)?;
    assert!(!app.shows("text:AI review"));
    Ok(())
}

#[test]
fn stopped_or_unusable_reply_never_creates_a_conversation() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seeded(dir.path());
    db.execute("UPDATE ext_grants SET granted=1 WHERE ext='events' AND permission IN ('read-health','model-calls')",[]).unwrap();
    let mut delayed = response(200, reply("Logged severity: "));
    delayed.delay = Duration::from_millis(600);
    let model = Arc::new(StubNetwork::new([(MESSAGES.to_owned(), delayed)]));
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(model.clone()));
    open_event(&mut app)?;
    app.on_dialog(|d| panic!("unexpected prompt: {d:?}"));
    app.press_ready("text:AI review")?;
    app.wait_for("text:Stop review")?;
    app.wait(Duration::from_millis(80))?;
    assert_eq!(
        model.requests().len(),
        1,
        "Stop cancels a started model request"
    );
    app.press_ready("text:Stop review")?;
    app.wait(Duration::from_millis(750))?;
    assert!(records(dir.path(), "assistant_sessions").is_empty());
    drop(app);
    let liar = network(200, reply("I invented severity 8: "));
    let (mut app, _) = start_in(Some(dir.path()), account(true), Some(liar.clone()));
    open_event(&mut app)?;
    app.on_dialog(|d| panic!("unexpected prompt: {d:?}"));
    app.press_ready("text:AI review")?;
    app.wait_for("text:The reading did not cite the supplied event facts.")?;
    assert_eq!(liar.requests().len(), 1);
    assert!(records(dir.path(), "assistant_sessions").is_empty());
    Ok(())
}
