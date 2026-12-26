//! Helpers shared by the flow tests: starting the app headless with a
//! stub network, reading what it kept, and the fixtures.
#![allow(dead_code, unused_imports)]

pub use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

pub use image::{ImageFormat, RgbImage};
pub use navi_health::{
    meal::{Day, Meal, MealSlot},
    nutrition::{ExtraNutrients, Food, FoodSource, Nutrients},
};
pub use nsh_core::{ImageData, picker::PickedFile, platform::HttpRequest};
pub use nsh_engine::EngineConfig;
pub use nsh_testing::{Headless, MemoryStorage, StubNetwork, StubResponse};
pub use serde_json::{Value, json};

pub mod provider;
pub mod review;
pub mod tab;

pub const MESSAGES: &str = "POST https://api.anthropic.com/v1/messages";
pub const GONE: Duration = Duration::from_secs(5);

/// Simulate the two ordinary picker steps for a signed extension and its public key.
pub fn pick_signed_extension(app: &mut Headless, name: &str, bytes: &[u8], root: &str) {
    let name = name.to_owned();
    let bytes = bytes.to_vec();
    let key = root.as_bytes().to_vec();
    app.on_pick(move |request| {
        let nsh_core::picker::Pick::Files(request) = request else {
            panic!("expected extension file picker");
        };
        if request
            .filters
            .iter()
            .any(|filter| filter.extensions.iter().any(|extension| extension == "pub"))
        {
            vec![PickedFile::new(
                "publisher.pub",
                "text/plain",
                ImageData::new(key.clone()),
            )]
        } else {
            assert!(request.filters.iter().any(|filter| {
                filter
                    .extensions
                    .iter()
                    .any(|extension| extension == "nshpkg")
            }));
            vec![PickedFile::new(
                name.clone(),
                "application/octet-stream",
                ImageData::new(bytes.clone()),
            )]
        }
    });
}

/// Test sources are compiled ES modules; package them through the same official
/// NSH signing path used by local authoring before handing bytes to the picker.
pub fn pick_extension_source(app: &mut Headless, name: &str, source: &[u8]) {
    let package = navi_extensions::Package::from_source_json(source).unwrap();
    pick_signed_extension(app, name, package.bytes(), package.root());
}

pub fn pick_bundled_extension(app: &mut Headless, name: &str, bytes: &[u8]) {
    let package = navi_extensions::Package::parse(bytes).unwrap();
    pick_signed_extension(app, name, package.bytes(), package.root());
}

/// Start the exact compiled TSX app, whose native page slots consume the
/// installed signed NSH modules. All Rust fixtures keep their existing storage,
/// clock, picker and network configuration.
pub fn mixed_config() -> EngineConfig {
    static BUNDLE: std::sync::OnceLock<nsh_engine::Bundle> = std::sync::OnceLock::new();
    let bundle = BUNDLE.get_or_init(|| {
        let fixture: Value =
            serde_json::from_str(include_str!("../fixtures/mixed-app.json")).unwrap();
        nsh_engine::Bundle::source(fixture["code"].as_str().unwrap().to_owned())
            .with_capabilities_json(Some(&fixture["capabilities"].to_string()))
            .unwrap()
    });
    let mut config = EngineConfig::new(bundle.clone());
    config.ui_sets = vec![
        nsh_base::registry(),
        naviwealth_app::__nsh_native_module(),
        nsh_extra::__nsh_native_module(),
    ];
    config
}

/// Extension actions execute on a worker; the outgoing frame can outlive the
/// press that started navigation or an editor. Wait for the next actual
/// control to exist and be enabled, rather than treating visible text as
/// acceptance of the new frame. The strict `press` remains available when a
/// test deliberately exercises a disabled or missing control.
pub trait FlowActions {
    fn press_ready(&mut self, selector: &str) -> Result<(), String>;
    fn type_ready(&mut self, selector: &str, value: &str) -> Result<(), String>;
    fn clear_ready(&mut self, selector: &str) -> Result<(), String>;
    fn open_extension_manager(&mut self) -> Result<(), String>;
    fn open_extension_section(&mut self, section: &str) -> Result<(), String>;
    fn press_records_utility(&mut self, id: &str) -> Result<(), String>;
    fn press_sheet_action(&mut self, selector: &str) -> Result<(), String>;
}

impl FlowActions for Headless {
    fn press_ready(&mut self, selector: &str) -> Result<(), String> {
        self.wait_until(selector, GONE, |screen| {
            screen
                .press_target(selector)
                .is_ok_and(|target| target.is_some())
        })?;
        self.press(selector)
    }

    fn type_ready(&mut self, selector: &str, value: &str) -> Result<(), String> {
        self.wait_until(selector, GONE, |screen| {
            screen
                .input_text(selector)
                .is_ok_and(|value| value.is_some())
        })?;
        self.type_text(selector, value)
    }

    fn clear_ready(&mut self, selector: &str) -> Result<(), String> {
        self.wait_until(selector, GONE, |screen| {
            screen
                .input_text(selector)
                .is_ok_and(|value| value.is_some())
        })?;
        self.clear(selector)
    }

    fn open_extension_manager(&mut self) -> Result<(), String> {
        if !self.shows("label:Settings") {
            self.press_ready("label:Today")?;
        }
        self.press_ready("label:Settings")?;
        self.wait_for("text:Personal Agent")?;
        self.scroll("text:Personal Agent", nsh_core::geometry::Points(500.0))?;
        self.press_ready("text:Extensions")
    }

    fn open_extension_section(&mut self, section: &str) -> Result<(), String> {
        let selector = format!("label:/^{section}, /");
        self.wait_for(&selector)?;
        match self
            .screen()
            .accessibility(Some(&selector))?
            .and_then(|node| node.expanded)
        {
            Some(false) => self.press_ready(&selector),
            Some(true) => Ok(()),
            None => Err(format!("{section} is not a disclosure")),
        }
    }

    /// Scroll a low-frequency sheet action into its body viewport when it
    /// is not already reachable; fixed actions must never move with it.
    fn press_sheet_action(&mut self, selector: &str) -> Result<(), String> {
        let body = "id:task-body-scroll";
        let target = format!("{body} >> {selector}");
        self.wait_until(&target, GONE, |screen| {
            screen.layout(&target).is_ok_and(|n| n.is_some())
        })?;
        let screen = self.screen();
        if let (Some(body), Some(control)) = (screen.layout(body)?, screen.layout(&target)?) {
            let center = control.bounds.origin.y.0 + control.bounds.size.height.0 / 2.0;
            let top = body.bounds.origin.y.0;
            let bottom = top + body.bounds.size.height.0;
            if center < top || center > bottom || control.clipped {
                self.scroll(
                    "id:task-body-scroll",
                    nsh_core::geometry::Points(center - (top + bottom) / 2.0),
                )?;
            }
        }
        self.press_ready(&target)
    }

    /// Empty timelines expose shortcuts directly. Avoid opening a second copy in the menu.
    fn press_records_utility(&mut self, id: &str) -> Result<(), String> {
        self.wait_for("id:extension-action-record-tools")?;
        let action = format!("id:extension-action-{id}");
        if !self.screen().matches(&action)? {
            self.press_ready("id:extension-action-record-tools")?;
            self.wait_for("id:extension-action-log-event")?;
        }
        self.press_ready(&action)
    }
}

pub fn start(
    entries: Vec<(String, String)>,
    network: Option<Arc<StubNetwork>>,
) -> (Headless, Arc<MemoryStorage>) {
    start_in(None, entries, network)
}

/// Starts the app keeping its files (the database) under `dir`; without
/// one the database lives in memory.
pub fn start_in(
    dir: Option<&Path>,
    entries: Vec<(String, String)>,
    network: Option<Arc<StubNetwork>>,
) -> (Headless, Arc<MemoryStorage>) {
    start_in_with_clock(dir, entries, network, nsh_core::time::Clock::system())
}

pub fn start_in_with_clock(
    dir: Option<&Path>,
    entries: Vec<(String, String)>,
    network: Option<Arc<StubNetwork>>,
    clock: nsh_core::time::Clock,
) -> (Headless, Arc<MemoryStorage>) {
    start_root(dir, entries, network, clock)
}

fn start_root(
    dir: Option<&Path>,
    entries: Vec<(String, String)>,
    network: Option<Arc<StubNetwork>>,
    clock: nsh_core::time::Clock,
) -> (Headless, Arc<MemoryStorage>) {
    // Tests never depend on reaching the public quote and FX providers.
    naviwealth_app::disable_live_market_data();
    naviwealth_app::use_host_model_transport();
    naviwealth_app::use_host_public_search_transport();
    let storage = MemoryStorage::new(entries);
    let mut config = mixed_config();
    config.clock = clock;
    config.storage = Some(storage.clone());
    config.data_dir = dir.map(Path::to_path_buf);
    if let Some(network) = network {
        config.network = Some(network);
    }
    let mut app = Headless::start(config).expect("the app starts");
    app.wait_for("label:Personal Agent")
        .expect("the home shows");
    // Default packages are contract-checked asynchronously at startup.
    // Test interactions must start from an accepted provider view (or its
    // actual recovery state), not the shell's transient preparation frame.
    app.wait_for_gone("text:Preparing extension…", GONE)
        .expect("the default provider is prepared");
    app.wait_for_gone("text:Loading extension…", GONE)
        .expect("the default page has settled");
    (app, storage)
}

pub const FIRST_PROFILE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub const FIRST_SLOT: &str =
    "nw.1.secret.model-key.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub fn model_settings(account: Value) -> Value {
    json!({"models":[{"id":FIRST_PROFILE,"account":account,"name":account["model"],"credential_revision":FIRST_PROFILE}],"active_model":FIRST_PROFILE})
}
pub fn account(reviews: bool) -> Vec<(String, String)> {
    let settings = model_settings(json!({
            "provider": "anthropic",
            "base_url": "https://api.anthropic.com/v1",
            "model": "claude-opus-5-5"
    }));
    let mut values = vec![
        ("fixture.settings".to_owned(), settings.to_string()),
        (FIRST_SLOT.to_owned(), "sk-test-key".to_owned()),
    ];
    if reviews {
        let service = json!(["anthropic", "https://api.anthropic.com/v1"]).to_string();
        values.push((
            "nw.1.assistant.access".into(),
            json!({(service):"reviews"}).to_string(),
        ));
    }
    values
}

pub fn response(status: u16, body: Value) -> StubResponse {
    let mut response = StubResponse::default();
    response.status = status;
    // Feed fixtures through the real pi provider SSE parser. The headless
    // network relay changes only the destination, never model wire content.
    if status == 200 && (body.get("stop_reason").is_some() || body["object"] == "response") {
        response
            .headers
            .push(("content-type".into(), "text/event-stream".into()));
        response.body = model_events(&body).into_bytes();
    } else {
        response.body = body.to_string().into_bytes();
    }
    response.delay = Duration::from_millis(40);
    response
}

fn model_events(body: &Value) -> String {
    let mut events = String::new();
    let mut emit = |kind: &str, mut value: Value| {
        value["type"] = kind.into();
        events.push_str(&format!("event: {kind}\ndata: {value}\n\n"));
    };
    if body["object"] == "response" {
        for (index, item) in body["output"].as_array().unwrap().iter().enumerate() {
            emit(
                "response.output_item.added",
                json!({"output_index":index,"item":item}),
            );
            emit(
                "response.output_item.done",
                json!({"output_index":index,"item":item}),
            );
        }
        emit("response.completed", json!({"response":body}));
        return events;
    }
    emit(
        "message_start",
        json!({"message":{"id":"msg-fixture","type":"message",
        "role":"assistant","model":body["model"],"content":[],"stop_reason":null,
        "usage":{"input_tokens":10,"output_tokens":0}}}),
    );
    for (index, block) in body["content"].as_array().unwrap().iter().enumerate() {
        let mut start = block.clone();
        let delta = match block["type"].as_str() {
            Some("text") => {
                start["text"] = "".into();
                Some(json!({"type":"text_delta","text":block["text"]}))
            }
            Some("tool_use") => {
                start["input"] = json!({});
                Some(json!({"type":"input_json_delta","partial_json":block["input"].to_string()}))
            }
            Some("thinking") => {
                start["thinking"] = "".into();
                start["signature"] = "".into();
                Some(json!({"type":"thinking_delta","thinking":block["thinking"]}))
            }
            _ => None,
        };
        emit(
            "content_block_start",
            json!({"index":index,"content_block":start}),
        );
        if let Some(delta) = delta {
            emit("content_block_delta", json!({"index":index,"delta":delta}));
        }
        if block["type"] == "thinking" {
            emit(
                "content_block_delta",
                json!({"index":index,"delta":{
                "type":"signature_delta","signature":block["signature"]}}),
            );
        }
        emit("content_block_stop", json!({"index":index}));
    }
    emit(
        "message_delta",
        json!({"delta":{"stop_reason":body["stop_reason"],"stop_sequence":null},
        "usage":{"output_tokens":20}}),
    );
    emit("message_stop", json!({}));
    events
}

pub fn estimate() -> Value {
    let answer = json!({
        "title": "Beef noodle soup",
        "foods": [
            { "name": "Beef noodle soup", "grams": 480, "catalog_id": null, "confidence": "medium",
              "per_100g": { "kcal": 92, "protein": 5.6, "carbs": 11.8, "fat": 2.6,
                            "fiber": 1.2, "sugars": 1.5, "sat_fat": 1.0, "sodium_mg": 480.0 } },
            { "name": "White rice", "grams": 150, "catalog_id": "168878", "confidence": "high",
              "per_100g": { "kcal": 1, "protein": 1, "carbs": 1, "fat": 1,
                            "fiber": null, "sugars": null, "sat_fat": null, "sodium_mg": null } }
        ]
    });
    json!({
        "model": "claude-opus-5-5",
        "stop_reason": "end_turn",
        "content": [{ "type": "text", "text": answer.to_string() }]
    })
}

pub fn network(status: u16, body: Value) -> Arc<StubNetwork> {
    Arc::new(StubNetwork::new([(
        MESSAGES.to_owned(),
        response(status, body),
    )]))
}

pub fn photo() -> Vec<u8> {
    let image = RgbImage::from_fn(96, 72, |x, y| {
        image::Rgb([(x * 2) as u8, (y * 3) as u8, 120])
    });
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png).expect("a PNG");
    bytes.into_inner()
}

pub fn picks_a_photo(app: &mut Headless) {
    let bytes = photo();
    app.on_pick(move |_| {
        vec![PickedFile::new(
            "meal.png",
            "image/png",
            ImageData::new(bytes.clone()),
        )]
    });
}

/// NSH uses the configured app data directory as supplied.
pub fn database_in(dir: &Path) -> PathBuf {
    let path = dir.join("naviwealth-v1.sqlite");
    assert!(path.is_file(), "the app keeps its database at {path:?}");
    path
}

pub fn saved_preferences(dir: &Path) -> Value {
    use rusqlite::OptionalExtension;
    let connection = rusqlite::Connection::open(database_in(dir)).unwrap();
    let raw: Option<String> = connection
        .query_row("SELECT body FROM app_preferences WHERE id=1", [], |row| {
            row.get(0)
        })
        .optional()
        .unwrap();
    raw.map(|raw| serde_json::from_str(&raw).unwrap())
        .unwrap_or_default()
}

pub fn stored_cover(dir: &Path, kind: &str, id: &str) -> Option<String> {
    use rusqlite::OptionalExtension;
    rusqlite::Connection::open(database_in(dir)).unwrap()
        .query_row(
            "SELECT storage_key FROM attachments a JOIN record_attachments r ON r.attachment_id=a.id
             WHERE r.kind=?1 AND r.record_id=?2 AND position=0",
            [kind,id], |r| r.get(0),
        ).optional().unwrap()
}

/// The stored meal bodies under `dir`, oldest first.
pub fn stored_meals(dir: &Path) -> Vec<Value> {
    let connection = rusqlite::Connection::open(database_in(dir)).expect("the database opens");
    let mut statement = connection
        .prepare("SELECT body FROM meals ORDER BY logged_at_ms")
        .unwrap();
    statement
        .query_map([], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|body| serde_json::from_str(&body.unwrap()).unwrap())
        .collect()
}

/// Open the exact-day empty state from a real Today entry, not a route fixture.
pub fn open_backfill(app: &mut Headless) -> Result<(), String> {
    app.press_ready("id:extension-action-all-today-records")?;
    app.wait_for("id:native-records-record-day")?;
    app.press_ready("id:extension-action-open-calendar")?;
    app.press_ready("task-body-scroll >> text:Yesterday")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("id:extension-action-new-entry >> text:/^Add for /")?;
    app.press_ready("id:extension-action-new-entry")?;
    app.wait_for("id:composer-date")?;
    app.wait_for("label:Message")
}

pub fn comparison_date(day: jiff::civil::Date, end: jiff::civil::Date) -> String {
    day.strftime(if day.year() == end.year() {
        "%b %-d"
    } else {
        "%b %-d, %Y"
    })
    .to_string()
}

pub fn history_interval(from: jiff::civil::Date, to: jiff::civil::Date) -> String {
    if from == to {
        return to.strftime("%b %-d, %Y").to_string();
    }
    let end = if from.year() == to.year() && from.month() == to.month() {
        "%-d, %Y"
    } else {
        "%b %-d, %Y"
    };
    format!("{} – {}", comparison_date(from, to), to.strftime(end))
}

pub fn today() -> Day {
    Day(jiff::Timestamp::now()
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .date())
}

pub fn encode_meals(meals: &[Meal]) -> String {
    json!({"meals":meals}).to_string()
}
pub fn decode_meals(raw: &str) -> Vec<Meal> {
    serde_json::from_value(serde_json::from_str::<Value>(raw).unwrap()["meals"].clone()).unwrap()
}

/// A saved 300 kcal pasta lunch today.
pub fn pasta_today() -> Vec<(String, String)> {
    let meal = Meal {
        id: "m1".to_owned(),
        day: today(),
        occurrence: Default::default(),
        logged_at_ms: jiff::Timestamp::now().as_millisecond(),
        slot: MealSlot::Lunch,
        title: Some("Tomato pasta".to_owned()),
        foods: vec![Food {
            id: 1,
            name: "Pasta".to_owned(),
            grams: 300.0,
            per_100g: Nutrients::new(100.0, 4.0, 20.0, 1.0).with_extra(ExtraNutrients {
                fiber: 2.5,
                sugars: 1.2,
                sodium: 0.004,
                sat_fat: 0.3,
            }),
            source: FoodSource::Catalog {
                fdc_id: "168927".to_owned(),
            },
            confidence: None,
            estimated_grams: None,
        }],
        model: None,
        prompt_version: None,
        extension_origin: None,
    };
    vec![("fixture.meals".to_owned(), encode_meals(&[meal]))]
}

/// A saved meal fixture for editing.
pub fn food_meal(name: &str, grams: f64, per_100g: Nutrients) -> Meal {
    Meal {
        id: format!("fixture-{name}"),
        day: today(),
        occurrence: Default::default(),
        logged_at_ms: jiff::Timestamp::now().as_millisecond(),
        slot: MealSlot::Breakfast,
        title: Some(name.into()),
        foods: vec![Food {
            id: 2,
            name: name.into(),
            grams,
            per_100g,
            source: FoodSource::Manual,
            confidence: None,
            estimated_grams: None,
        }],
        model: None,
        prompt_version: None,
        extension_origin: None,
    }
}

pub fn meal_entries(meals: &[Meal]) -> Vec<(String, String)> {
    vec![("fixture.meals".to_owned(), encode_meals(meals))]
}

pub fn open_meal_editor(app: &mut Headless, meal: &str) -> Result<(), String> {
    app.press_ready(meal)?;
    app.press_ready("id:record-edit")?;
    app.wait_for("Edit meal")?;
    Ok(())
}

/// Seed a saved weight for tests of its editor and presentation; new records in
/// the live app go through conversation proposals or the scale flow.
pub fn seed_weight(dir: &Path, kg: f64) {
    rusqlite::Connection::open(database_in(dir))
        .unwrap()
        .execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,0)",
            rusqlite::params![today().to_string(), kg],
        )
        .unwrap();
}

pub fn stored_weights(dir: &Path) -> Vec<(String, f64)> {
    let connection = rusqlite::Connection::open(database_in(dir)).expect("the database opens");
    let mut statement = connection
        .prepare("SELECT day, kg FROM weights ORDER BY day")
        .unwrap();
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

pub fn raw(status: u16, body: &str) -> StubResponse {
    let mut response = StubResponse::default();
    response.status = status;
    response.body = body.as_bytes().to_vec();
    response.delay = Duration::from_millis(20);
    response
}

pub const GARMIN_COM: &str = "https://personal.connectapi.garmin.com";
pub const GARMIN_CN: &str = "https://personal.connectapi.garmin.cn";

/// Garmin as a garmin.cn account sees it: the global host does not know
/// the key, the China host gives a token and today's numbers.
pub const GARMIN_CREDENTIAL: &str = "nw.1.secret.integration.garmin-health";
pub const GARMIN_STATE: &str = "nw.1.integration.state.garmin-health";

pub fn garmin_preferences(secret: &str, state: Value) -> Vec<(String, String)> {
    let metadata = json!({
        "state": state,
        "coverage": state.get("covered").cloned().unwrap_or_else(||json!([])),
        "last_success_ms": state.get("last_sync_ms"),
    });
    vec![
        (
            GARMIN_CREDENTIAL.into(),
            json!({"secret":secret,"origins":[GARMIN_COM,GARMIN_CN]}).to_string(),
        ),
        (GARMIN_STATE.into(), metadata.to_string()),
    ]
}

pub fn garmin_cn() -> Arc<StubNetwork> {
    garmin_cn_with_delay(Duration::from_millis(20))
}

pub fn garmin_cn_with_delay(delay: Duration) -> Arc<StubNetwork> {
    let day = today().to_string();
    let older_day = today().plus_days(-10).to_string();
    let not_here =
        r#"{"message":"Personal API Key with ID x does not exist.","error":"NotFoundException"}"#;
    let daily = json!({"data": [
        {"calendarDate": day, "heartRate": {"restingValue": 44},
         "bodyBattery": {"maxValue": 97}, "stress": {"avgLevel": 26},
         "movement": {"steps": {"value": 13794}},
         "calories": {"burnedTotal": 2314, "burnedActive": 546, "burnedResting": 1768}},
        {"calendarDate": older_day, "calories": {"burnedTotal": 2197}}
    ]});
    let sleep = json!([{"calendarDate": day, "sleepTimeSeconds": 27120,
        "sleepScores": {"overall": {"value": 89}}}]);
    let hrv =
        json!({"hrvSummaries": [{"calendarDate": day, "lastNightAvg": 75, "status": "BALANCED"}]});
    let data = |body: &str| {
        let mut response = raw(200, body);
        response.delay = delay;
        response
    };
    Arc::new(StubNetwork::new([
        (
            format!("POST {GARMIN_COM}/personalapitoken-service/*"),
            raw(404, not_here),
        ),
        (
            format!("POST {GARMIN_CN}/personalapitoken-service/*"),
            raw(200, "aaa.bbb.ccc"),
        ),
        (
            format!("GET {GARMIN_CN}/usersummary-service/v2/dailysummaries*"),
            data(&daily.to_string()),
        ),
        (
            format!("GET {GARMIN_CN}/sleep-service/*"),
            data(&sleep.to_string()),
        ),
        (
            format!("GET {GARMIN_CN}/hrv-service/*"),
            data(&hrv.to_string()),
        ),
    ]))
}

pub fn meal_record() -> Value {
    let meal: Value =
        serde_json::from_str(estimate()["content"][0]["text"].as_str().unwrap()).unwrap();
    json!({"kind":"meal","day":today().to_string(),"slot":"lunch","meal":meal,"money":null,"trade":null,"balance":null,"price":null,"note":null,"evidence":[],"weight_kg":null})
}

pub fn money_record(amount: &str) -> Value {
    json!({"kind":"money","day":today().to_string(),"slot":null,"meal":null,"trade":null,"balance":null,"price":null,"note":null,"evidence":[],"weight_kg":null,
        "money":{"kind":"expense","amount":amount,"currency":"CNY","account":"资产:Cash","other_account":null,
            "category":"支出:餐饮","time":null,"payee":"Lunch shop","note":""}})
}

/// The sample catalog shipped with the tests; a data dir seeded with it
/// installs the catalog offline so search and link flows work.
pub const CATALOG_SAMPLE: &str =
    include_str!("../../../../tool/asset_catalog/tests/fixtures/catalog-sample.ndjson");

/// Writes the sample catalog seed beside the database in the app data directory.
pub fn seed_catalog(dir: &Path) {
    std::fs::write(dir.join("catalog-seed.ndjson"), CATALOG_SAMPLE)
        .expect("the catalog seed is written");
}

/// Check the native failure dialog while allowing the editor to keep its state.
pub fn storage_dialogs(app: &mut Headless) -> Arc<std::sync::atomic::AtomicUsize> {
    let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let observed = count.clone();
    app.on_dialog(move |dialog| {
        assert_eq!(dialog.title.as_deref(), Some("Local data unavailable"));
        assert_eq!(
            dialog.message.as_deref(),
            Some("Could not save changes. Check device storage and try again.")
        );
        observed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        nsh_testing::DialogAnswer::Press("Close".into())
    });
    count
}

/// Tests that inspect home records explicitly leave a conversation after saving.
pub trait ConversationNavigation {
    fn conversation_home(&mut self) -> Result<(), String>;
}
impl ConversationNavigation for Headless {
    fn conversation_home(&mut self) -> Result<(), String> {
        if self.screen().enabled("label:Message").is_ok() {
            self.press_ready("label:Back")?;
            self.wait_for("label:Personal Agent")?;
        }
        Ok(())
    }
}

/// Start once to run all migrations, then open the database for fixture data.
pub fn prepared_db(dir: &Path) -> rusqlite::Connection {
    drop(start_in(Some(dir), Vec::new(), None));
    rusqlite::Connection::open(database_in(dir)).expect("the database opens")
}

/// An owner-reviewed optional Store extension for a feature-specific flow.
/// General app startup fixtures deliberately keep just the six core packages.
#[derive(Clone, Copy)]
pub enum OptionalFixture {
    Events,
    Subscriptions,
    GarminHealth,
    AfuWlScale,
}

pub fn install_optional_fixtures(dir: &Path, features: &[OptionalFixture]) {
    use navi_extensions::{Package, Permission::*, examples};
    let path = dir.join("naviwealth-v1.sqlite");
    let db = if path.is_file() {
        rusqlite::Connection::open(path).unwrap()
    } else {
        prepared_db(dir)
    };
    let tx = db.unchecked_transaction().unwrap();
    for feature in features {
        let (bytes, approved): (&[u8], &[_]) = match feature {
            OptionalFixture::Events => (examples::GENERAL_EVENTS, &[WriteEvents, PublishFacts]),
            OptionalFixture::Subscriptions => {
                (examples::SUBSCRIPTIONS, &[ReadFinance, PublishFacts])
            }
            OptionalFixture::AfuWlScale => {
                (examples::AFU_WL_SCALE, &[UseBle, WriteMeasurementDrafts])
            }
            OptionalFixture::GarminHealth => (
                examples::GARMIN_HEALTH,
                &[ReadHealthSeries, RunIntegration, WriteHealthObservations],
            ),
        };
        let package = Package::parse(bytes).unwrap();
        let id = &package.manifest.id;
        assert!(package.manifest.private_data.is_none());
        if tx
            .execute(
                "INSERT OR IGNORE INTO ext_packages VALUES(?1,?2)",
                rusqlite::params![id, package.encode().unwrap()],
            )
            .unwrap()
            > 0
        {
            for permission in &package.manifest.permissions {
                tx.execute(
                    "INSERT INTO ext_grants VALUES(?1,?2,?3)",
                    rusqlite::params![id, permission.key(), approved.contains(permission)],
                )
                .unwrap();
            }
            tx.execute("INSERT INTO ext_state VALUES(?1,1)", [id])
                .unwrap();
        }
    }
    tx.commit().unwrap();
}

/// Settings index lists only installed, enabled declarations. The actual
/// Garmin credential task is entered from the extension's Settings slot.
pub fn open_garmin_credentials(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Settings")?;
    app.press_ready("label:Garmin 健康")?;
    app.wait_for("id:extension-action-garmin-settings")?;
    app.press_ready("id:extension-action-garmin-settings")
}

pub fn close_garmin_credentials(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Back")?;
    app.wait_for("id:extension-action-garmin-settings")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Personal Agent")?;
    app.press_ready("label:Back")
}

/// Seeds own accounts as an accepted account card would: `type:name` with an optional purpose.
pub fn seed_accounts(
    dir: &Path,
    accounts: &[(&str, Option<navi_finance::account::AccountPurpose>)],
) {
    let db = prepared_db(dir);
    for (name, purpose) in accounts {
        let account = navi_finance::account::Account::parse(name).expect("a valid account");
        navi_finance::repository::create_account(&db, &account).expect("the account is created");
        if purpose.is_some() {
            navi_finance::repository::set_account_purpose(&db, &account, *purpose)
                .expect("the purpose is kept");
        }
    }
}

/// Opens Review's Body page for the week in progress (the tab opens on last week, as the
/// design does); its controls step to other weeks and months.
pub fn review_body(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Review")?;
    review::choose(app, "This week")?;
    review::press(app, "id:extension-action-open-body")?;
    app.wait_for("text:Body & nutrition")
}

/// Opens Review's Finance page for the week in progress.
pub fn review_finance(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Review")?;
    review::choose(app, "This week")?;
    review::press(app, "id:extension-action-open-finance")?;
    app.wait_for("text:Finances")
}

/// Today's meal count sits with the nutrition details.
pub fn meals_today(app: &mut Headless, count: usize) -> Result<(), String> {
    app.wait_for("id:extension-action-nutrition-details")?;
    if !app.shows("id:today-macros") {
        tab::press(app, "pane-today", "id:extension-action-nutrition-details")?;
    }
    app.wait_for(&format!("id:today-macros >> text:Meals: {count}"))
}
