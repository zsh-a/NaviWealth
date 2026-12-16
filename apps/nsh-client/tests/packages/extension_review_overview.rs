//! The bundled Review page uses the exact same native period
//! calculations and keeps selected dates/currency when drilling into workflows.

use crate::common;
use common::*;
use jiff::{civil::date, tz::TimeZone};
use navi_extensions::{EventValue, RecordKind, StoredEvent, ValueSpec};
use navi_finance::{
    account::{Account, AccountKind, defaults},
    currency::Currency,
    journal::{self, Entry, Source},
    repository,
};
use nsh_core::platform::{Locale, LocaleSettings};

const DEFAULT_WEEK: &str = "text:Nov 23 – 29";
const MONTH: &str = "text:Nov 2026";
const DEFAULT_WEEK_TAB: &str = "text:Nov 23 – 29";
const MONTH_TAB: &str = "text:Nov 2026";
const GRANT: &str = "text:/^Read selected period summaries/";
const NOTE: &str = "Walked after dinner.";

fn ready(app: &mut Headless, selector: &str) -> Result<(), String> {
    common::review::press(app, selector)
}

/// Search the native viewport, which may recycle offscreen rows even when
/// their data is already in the retained prefix.
fn scroll_for_visible(
    app: &mut Headless,
    list: &str,
    target: &str,
    distance: f32,
) -> Result<bool, String> {
    use nsh_core::geometry::Points;
    app.wait_for(list)?;
    for _ in 0..40 {
        if app
            .screen()
            .layout(target)?
            .is_some_and(|row| !row.hidden && !row.clipped)
        {
            return Ok(true);
        }
        match app.scroll(list, Points(distance)) {
            Ok(()) => {}
            Err(error) if error.contains("cannot scroll by") => break,
            Err(error) => return Err(error),
        }
    }
    Ok(app
        .screen()
        .layout(target)?
        .is_some_and(|row| !row.hidden && !row.clipped))
}

fn scroll_to_loaded(app: &mut Headless, list: &str, target: &str) -> Result<(), String> {
    if scroll_for_visible(app, list, target, 320.0)?
        || scroll_for_visible(app, list, target, -320.0)?
    {
        Ok(())
    } else {
        Err(format!("{target} was not reachable by scrolling {list}"))
    }
}

fn visible_node(app: &Headless, root: &str, id: &str) -> Result<nsh_testing::LayoutNode, String> {
    let nodes = app.screen().layout_nodes();
    let root = nodes
        .iter()
        .find(|node| !node.hidden && node.test_id.as_deref() == Some(root))
        .ok_or_else(|| format!("missing visible root {root}"))?;
    nodes
        .iter()
        .find(|node| {
            if node.hidden || node.test_id.as_deref() != Some(id) {
                return false;
            }
            let mut parent = node.parent;
            while let Some(ancestor) = nodes.iter().find(|ancestor| ancestor.id == parent) {
                if ancestor.id == root.id {
                    return true;
                }
                parent = ancestor.parent;
            }
            false
        })
        .cloned()
        .ok_or_else(|| format!("missing visible node {id}"))
}

fn day(y: i16, m: i8, d: i8) -> Day {
    Day(date(y, m, d))
}

fn seed(dir: &Path) -> rusqlite::Connection {
    install_optional_fixtures(dir, &[OptionalFixture::Events]);
    let db = prepared_db(dir);
    let entry = |id: &str, day: Day| Entry {
        id: id.into(),
        at: day.0.at(12, 0, 0, 0),
        payee: "Fixture dining".into(),
        note: String::new(),
        source: Source::Manual,
    };
    let cny = Account::new(AccountKind::Assets, "Yuan cash").unwrap();
    let usd = Account::new_in(AccountKind::Assets, "Dollar cash", Currency::USD).unwrap();
    repository::create_account(&db, &cny).unwrap();
    repository::create_account(&db, &usd).unwrap();
    for (id, when, cash, amount) in [
        ("current-cny", day(2026, 11, 24), &cny, 12_055),
        ("previous-cny", day(2026, 11, 17), &cny, 8_000),
        ("current-usd", day(2026, 11, 24), &usd, 4_321),
    ] {
        repository::save(
            &db,
            &journal::spend(
                entry(id, when),
                cash,
                &defaults::expense("餐饮").in_currency(cash.currency()),
                amount,
            )
            .unwrap(),
        )
        .unwrap();
    }
    repository::save(
        &db,
        &journal::receive(
            entry("usd-pay", day(2026, 11, 24)),
            &usd,
            &defaults::income("工资").in_currency(Currency::USD),
            10_000,
        )
        .unwrap(),
    )
    .unwrap();
    for (name, when, kcal) in [
        ("Current lunch", day(2026, 11, 24), 400.0),
        ("Current dinner", day(2026, 11, 27), 600.0),
        ("Prior lunch", day(2026, 11, 17), 200.0),
    ] {
        let mut meal = food_meal(name, 100.0, Nutrients::new(kcal, 20.0, 30.0, 10.0));
        meal.day = when;
        navi_health::store::save_meal(&db, &meal).unwrap();
    }
    // Dense historical readings support real 30/90-day trailing trends;
    // stop before the existing selected week's independent baseline.
    let first_weight = day(2026, 8, 27);
    for offset in (0..=80).step_by(2) {
        let date = first_weight.plus_days(offset).to_string();
        db.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,72.0,0)",
            [&date],
        )
        .unwrap();
    }
    for (d, kg) in [
        (19, 71.0),
        (21, 71.0),
        (23, 71.0),
        (25, 70.0),
        (27, 70.0),
        (29, 70.0),
    ] {
        db.execute(
            "INSERT INTO weights(day,kg,logged_at_ms) VALUES(?1,?2,0)",
            rusqlite::params![day(2026, 11, d).to_string(), kg],
        )
        .unwrap();
    }
    for (d, algorithm, fat) in [
        (23, "segal_3a_male_lt20", 25.5),
        (25, "segal_3a_male_lt20", 24.0),
        (27, "wu2015_foot_to_foot_ffm", 26.0),
    ] {
        db.execute("INSERT INTO body_metrics(day,body,fetched_at_ms) VALUES(?1,?2,0)",rusqlite::params![day(2026,11,d).to_string(),json!({"body_fat_percent":fat,"muscle_percent":40.0,"water_percent":50.0,"resistance_ohm":null,"model":algorithm}).to_string()]).unwrap();
    }
    let when = day(2026, 11, 24);
    db.execute(
        "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,0)",
        rusqlite::params![
            when.to_string(),
            json!({"day":when.to_string(),"sleep_seconds":25200,"resting_hr":60}).to_string()
        ],
    )
    .unwrap();
    let event = StoredEvent {
        id: "00000000000000000000000000000001".into(),
        extension_id: "events".into(),
        extension_name: "日常追踪".into(),
        kind: RecordKind {
            id: "coffee".into(),
            name: "咖啡".into(),
            pinned: true,
            value: ValueSpec::Quantity {
                unit: "杯".into(),
                step: 1,
            },
        },
        day: when.to_string(),
        at_ms: TimeZone::UTC
            .to_timestamp(when.0.at(9, 0, 0, 0))
            .unwrap()
            .as_millisecond(),
        value: EventValue::Quantity(2),
    };
    db.execute(
        "INSERT INTO ext_events VALUES(?1,'events',?2)",
        rusqlite::params![event.id, serde_json::to_string(&event).unwrap()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO review_notes VALUES (?1, ?2, 0)",
        rusqlite::params![when.to_string(), NOTE],
    )
    .unwrap();
    // Six other days in November exercise the complete month notes page,
    // without changing the initial selected week's overview.
    for d in 1..=6 {
        db.execute(
            "INSERT INTO review_notes VALUES (?1, ?2, 0)",
            rusqlite::params![day(2026, 11, d).to_string(), format!("Earlier note {d}")],
        )
        .unwrap();
    }
    db
}

fn manager(app: &mut Headless) -> Result<(), String> {
    app.press_ready("label:Today")?;
    app.open_extension_manager()
}

#[test]
fn bundled_today_and_review_use_the_default_records_day_entry_and_recover() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    let selected_day = day(2026, 12, 5);
    let cash = Account::new(AccountKind::Assets, "Semantic cash").unwrap();
    for (id, payee, when) in [
        ("semantic-today", "Today coffee", selected_day),
        (
            "semantic-earlier",
            "Earlier coffee",
            selected_day.plus_days(-2),
        ),
    ] {
        repository::save(
            &db,
            &journal::spend(
                Entry {
                    id: id.into(),
                    at: when.0.at(9, 0, 0, 0),
                    payee: payee.into(),
                    note: String::new(),
                    source: Source::Manual,
                },
                &cash,
                &defaults::expense("餐饮"),
                3500,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let mut meal = food_meal(
        "Semantic lunch",
        100.0,
        Nutrients::new(400.0, 20.0, 30.0, 10.0),
    );
    meal.day = selected_day;
    navi_health::store::save_meal(&db, &meal).unwrap();
    let fixed = TimeZone::UTC
        .to_timestamp(selected_day.0.at(12, 0, 0, 0))
        .unwrap();
    let clock = nsh_core::time::Clock::manual(
        std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64),
    );
    let (mut app, storage) = start_in_with_clock(Some(dir.path()), Vec::new(), None, clock);
    ready(&mut app, "id:extension-action-spending")?;
    app.wait_for("id:native-records-record-day")?;
    app.wait_for("text:Today coffee")?;
    assert!(!app.screen().matches("text:Semantic lunch")?);
    assert!(!app.screen().matches("text:Earlier coffee")?);
    assert!(!app.screen().matches("id:native-records-day")?);
    ready(&mut app, "id:extension-action-focus-prev")?;
    app.wait_for("text:Earlier coffee")?;
    assert!(!app.screen().matches("text:Today coffee")?);
    ready(&mut app, "id:extension-action-open-calendar")?;
    ready(&mut app, "id:extension-action-all-days")?;
    app.wait_for_gone("id:native-records-record-day", GONE)?;
    app.wait_for("id:extension-action-open-calendar")?;
    app.wait_for("id:extension-action-toggle-filters")?;

    // Review's measured-day link goes to the same bundled provider,
    // but with the unfiltered exact day rather than the spending view.
    app.press_ready("label:Review")?;
    common::review::choose(&mut app, "This week")?;
    ready(&mut app, "id:extension-action-open-body")?;
    app.wait_for(&format!("id:review-intake-week >> label:{selected_day}"))?;
    ready(&mut app, "id:extension-action-open-intake-day")?;
    app.wait_for("id:native-records-record-day")?;
    app.wait_for("text:Semantic lunch")?;
    app.wait_for("text:Today coffee")?;
    assert!(!app.screen().matches("text:Earlier coffee")?);
    ready(&mut app, "id:extension-action-open-calendar")?;
    ready(&mut app, "id:extension-action-all-days")?;
    app.wait_for_gone("id:native-records-record-day", GONE)?;
    app.wait_for("id:extension-action-open-calendar")?;
    app.wait_for("id:extension-action-toggle-filters")?;

    // Revoking the Records capability must not open the old native view.
    manager(&mut app)?;
    app.open_installed_extension("text:记录总览")?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Read saved records and draft summaries/")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Today")?;
    ready(&mut app, "id:extension-action-spending")?;
    app.wait_for("id:provider-unavailable")?;
    assert!(!app.screen().matches("text:Today coffee")?);
    app.press_ready("label:Back")?;
    app.press_ready("label:Records")?;
    app.wait_for("text:/^Allow reading records/")?;
    assert!(!storage.entries().contains_key("extension.providers.v3"));
    Ok(())
}

#[test]
fn generated_review_provider_keeps_periods_currency_and_native_workflows() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = seed(dir.path());
    let fixed = TimeZone::UTC
        .to_timestamp(day(2026, 12, 5).0.at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        vec![(
            "settings.v1".into(),
            json!({"goal_kg":68.0,"goal_kcal":1800.0}).to_string(),
        )],
        None,
        nsh_core::time::Clock::manual(now),
    );
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("Monday-first locale", |environment| {
        environment.locale = locale;
        environment.locale_settings = LocaleSettings::of(locale);
    })?;
    manager(&mut app)?;
    app.open_installed_extension("text:回顾总览")?;
    app.wait_for("Open extension page")?;
    assert!(db.query_row("SELECT granted FROM ext_grants WHERE ext='review-overview' AND permission='read-review'", [], |row| row.get::<_, bool>(0)).unwrap());
    app.open_extension_section("Permissions")?;
    app.press_ready(GRANT)?;
    app.press_ready("Open extension page")?;
    app.wait_for("text:Allow reading the review summary in extension permissions to see this period's records.")?;
    assert!(!app.shows("id:review-metric-spending"));
    app.press_ready("label:Back")?;
    app.wait_for(
        "text:/holding contributions, income, spending and bookkeeping transaction details/",
    )?;
    app.wait_for("text:/dated weight and body-fat estimates by algorithm/")?;
    app.wait_for("text:/dated individual records .*selected-period sleep averages/")?;
    app.wait_for("text:/Saved AI period readings, exact cited figures and follow-up questions/")?;
    app.open_extension_section("Permissions")?;
    app.press_ready(GRANT)?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    app.press_ready("label:Review")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;
    app.wait_for("id:review-metric-spending >> text:¥120.55")?;
    app.wait_for("id:review-metric-intake >> text:500 kcal")?;
    let metrics = ["spending", "net-worth", "intake", "weight"].map(|id| {
        app.screen()
            .layout(&format!("id:review-metric-{id}"))
            .unwrap()
            .unwrap()
    });
    for pair in metrics.windows(2) {
        assert_eq!(pair[0].bounds.origin.x, pair[1].bounds.origin.x);
        assert!(
            pair[0].bounds.origin.y.0 + pair[0].bounds.size.height.0 <= pair[1].bounds.origin.y.0
        );
    }
    let plot = "id:review-day-inspector";
    let before = app.screen().layout(plot)?.unwrap();
    ready(&mut app, "id:extension-action-show-intake")?;
    app.wait_for("id:review-metric-intake >> text:500 kcal")?;
    assert_eq!(
        before.bounds.origin,
        app.screen().layout(plot)?.unwrap().bounds.origin
    );
    ready(&mut app, "id:extension-action-show-weight")?;
    app.wait_for("id:review-daily-plot >> text:/kg$/")?;
    // The 27th and the 29th have the same weight. Check the date itself
    // and the other record on that day, not just the number.
    for d in [28, 27] {
        ready(&mut app, "id:extension-action-previous-day")?;
        app.wait_for(&format!("id:review-daily-plot >> label:2026-11-{d}"))?;
    }
    ready(&mut app, "id:extension-action-open-body")?;
    let weight_day = "id:extension-action-open-weight-day >> label:2026-11-27";
    app.wait_for(weight_day)?;
    ready(&mut app, "id:extension-action-open-weight-day")?;
    app.wait_for("id:native-records-record-day")?;
    app.wait_for("text:Current dinner")?;
    app.press_ready("label:Back")?;
    app.wait_for(weight_day)?;
    app.press_ready("label:Back")?;
    app.wait_for("id:review-daily-plot >> label:2026-11-27")?;

    ready(&mut app, "id:extension-action-show-spending")?;
    for d in [26, 25, 24] {
        ready(&mut app, "id:extension-action-previous-day")?;
        app.wait_for(&format!("id:review-daily-plot >> label:2026-11-{d}"))?;
    }
    app.wait_for("id:review-metric-spending >> text:¥120.55")?;
    ready(&mut app, "id:extension-action-open-finance")?;
    app.wait_for("text:Previous ¥80.00 · records: 1 / 1")?;
    app.wait_for("id:extension-action-open-spending-day >> label:2026-11-24")?;
    ready(&mut app, "id:extension-action-open-spending-day")?;
    app.wait_for("id:native-records-record-day")?;
    app.wait_for("text:Fixture dining")?;
    assert!(!app.screen().matches("text:Current lunch")?);
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;
    app.press_ready("label:Back")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;
    app.wait_for("id:review-metric-weight >> text:70.0 kg")?;
    app.wait_for("id:review-metric-weight >> label:/−0.8 kg trend this period/")?;
    app.wait_for("id:review-metric-intake >> text:500 kcal")?;
    app.wait_for("text:/^咖啡 2 杯/")?;
    app.wait_for(&format!("text:{NOTE}"))?;

    // Exercise the real native page at a narrow phone width and larger
    // font scale, rather than accepting the declarative tree alone.
    use nsh_core::geometry::{Points, Size};
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large text", |environment| environment.font_scale = 1.3)?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;
    let metrics = ["spending", "net-worth", "intake", "weight"].map(|id| {
        app.screen()
            .layout(&format!("id:review-metric-{id}"))
            .unwrap()
            .unwrap()
    });
    for pair in metrics.windows(2) {
        assert!(pair[0].bounds.origin.y.0 < pair[1].bounds.origin.y.0);
    }
    for selector in [
        DEFAULT_WEEK_TAB,
        "id:extension-action-period-week",
        "id:extension-action-older",
    ] {
        let mut layout = app.screen().layout(selector)?.unwrap();
        if layout.clipped {
            app.scroll(selector, Points(layout.bounds.origin.y.0 - 180.0))?;
            layout = app.screen().layout(selector)?.unwrap();
        }
        assert!(
            !layout.hidden && !layout.clipped,
            "{selector} at narrow width: {layout:?}"
        );
        assert!(
            layout.bounds.origin.x.0 >= 0.0
                && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1
        );
    }
    let before = visible_node(&app, "native-review-overview", "review-metric-spending")?;
    ready(&mut app, "id:extension-action-older")?;
    common::review::selected(&mut app, "week-2")?;
    app.wait_for("id:review-metric-spending >> text:¥80.00")?;
    let after = visible_node(&app, "native-review-overview", "review-metric-spending")?;
    assert_eq!(
        before.id, after.id,
        "period change remounted the overview metrics"
    );
    common::review::choose(&mut app, "This week")?;
    common::review::selected(&mut app, "week-0")?;
    app.wait_for("text:Nov 30 – Dec 5")?;
    app.wait_for("id:extension-action-toggle-unrecorded")?;
    assert!(!app.shows("id:review-metric-spending"));
    ready(&mut app, "id:extension-action-open-finance")?;
    app.wait_for("text:Compared with: Nov 23 – 28, 2026")?;
    app.press_ready("label:Back")?;
    common::review::selected(&mut app, "week-0")?;
    app.wait_for("text:Nov 30 – Dec 5")?;
    assert!(!app.shows(&format!("text:{NOTE}")));
    app.set_environment("normal text", |environment| environment.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    // A week several weeks back belongs to November, not the month at the
    // same numerical offset. The detail route starts from that exact week.
    common::review::choose(&mut app, "Last week")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;
    for _ in 0..3 {
        ready(&mut app, "id:extension-action-older")?;
    }
    common::review::selected(&mut app, "week-4")?;
    app.wait_for("text:Nov 2 – 8")?;
    ready(&mut app, "id:extension-action-open-finance")?;
    app.wait_for("text:Finances")?;
    app.wait_for("text:Nov 2 – 8")?;
    ready(&mut app, "id:extension-action-show-month-flow")?;
    app.wait_for(MONTH)?;
    app.wait_for("id:extension-sankey")?;
    app.wait_for("text:Income ¥0.00 · from savings ¥200.55")?;
    ready(&mut app, "id:allocation-node-source-0")?;
    app.wait_for("id:extension-action-flow-reset >> text:¥200.55")?;
    ready(&mut app, "id:extension-action-flow-reset")?;
    app.press_ready("label:Back")?;
    common::review::selected(&mut app, "week-4")?;
    app.wait_for("text:Nov 2 – 8")?;

    common::review::choose(&mut app, "Last month")?;
    common::review::selected(&mut app, "month-1")?;
    app.wait_for(MONTH_TAB)?;
    app.wait_for("id:review-metric-spending >> text:¥200.55")?;
    ready(&mut app, "id:extension-action-older")?;
    common::review::selected(&mut app, "month-2")?;
    app.wait_for("text:Oct 2026")?;
    ready(&mut app, "id:extension-action-newer")?;
    common::review::selected(&mut app, "month-1")?;
    app.wait_for(MONTH_TAB)?;
    // Currency belongs to Finance; the overview totals stay in CNY.
    ready(&mut app, "id:extension-action-open-finance")?;
    app.wait_for("text:Finances")?;
    app.press_ready("label:Currency: USD")?;
    app.wait_for("text:US$43.21")?;
    app.wait_for(MONTH)?;
    app.wait_for("id:extension-sankey")?;
    app.wait_for("label:Kept · USD 56.79")?;
    assert!(!app.shows("id:extension-action-open-native"));
    assert!(!app.shows("id:extension-action-open-trend"));
    ready(&mut app, "id:extension-action-open-spending-categories")?;
    app.wait_for("text:Breakdown")?;
    app.wait_for("text:Spending categories")?;
    app.wait_for("text:Items: 1")?;
    ready(&mut app, "id:extension-action-category-spend-0")?;
    app.wait_for("text:Dining")?;
    app.wait_for("id:native-review-finance-breakdown")?;
    app.wait_for("text:US$43.21")?;
    app.wait_for("text:−US$43.21")?;
    ready(&mut app, "id:extension-action-open-transaction-0")?;
    app.wait_for("task-sheet")?;
    app.press_ready("text:Edit")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "44.21")?;
    app.press_ready("Save transaction")?;
    app.wait_for_gone("Save transaction", GONE)?;
    app.wait_for("text:−US$44.21")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Breakdown")?;
    app.wait_for("text:US$44.21")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;
    app.wait_for(MONTH)?;
    app.wait_for("text:US$44.21")?;
    app.wait_for("label:Kept · USD 55.79")?;
    ready(&mut app, "id:extension-action-open-spending")?;
    app.wait_for("id:native-review-finance-breakdown")?;
    app.wait_for("text:Recorded spending")?;
    app.wait_for("text:US$44.21")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;
    ready(&mut app, "id:extension-action-open-income-records")?;
    app.wait_for("text:Ordinary income in each original currency (investments excluded); not a CNY net worth contribution.")?;
    app.wait_for("text:+US$100.00")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;
    ready(&mut app, "id:extension-action-open-fx-usd")?;
    app.wait_for("text:USD → CNY")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;
    app.press_ready("label:Back")?;
    common::review::selected(&mut app, "month-1")?;
    app.wait_for(MONTH_TAB)?;
    app.wait_for("id:review-metric-spending >> text:¥200.55")?;

    ready(&mut app, "id:extension-action-open-body")?;
    app.wait_for("text:Body & nutrition")?;
    app.wait_for(MONTH)?;
    app.wait_for("text:400 kcal/day")?;
    app.wait_for("id:extension-heatmap")?;
    assert!(!app.shows("id:extension-action-day-2026-11-18"));
    ready(&mut app, "id:extension-action-day-2026-11-24")?;
    app.wait_for("id:native-records-record-day")?;
    app.wait_for("Current lunch")?;
    assert!(!app.screen().matches("text:Prior lunch")?);
    assert!(!app.screen().matches("id:native-records-day")?);
    app.press_ready("label:Back")?;
    app.wait_for("text:Body & nutrition")?;
    app.wait_for(MONTH)?;
    app.wait_for("id:extension-heatmap")?;
    assert!(!app.shows("id:extension-action-open-native"));
    app.wait_for("text:7h 0m")?;
    assert!(!app.shows("id:extension-action-open-garmin-settings"));
    assert!(!app.shows("id:extension-action-sync-garmin"));
    ready(&mut app, "id:extension-action-open-body-trends")?;
    app.wait_for("text:Weight & body fat")?;
    app.wait_for("text:Nov 1 – 30, 2026")?;
    app.wait_for("text:7-day rolling weight trend")?;
    app.wait_for("id:trend-value")?;
    app.wait_for("text:−2.0 kg")?;
    app.wait_for("text:+2.0 kg")?;
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large trend text", |e| e.font_scale = 1.3)?;
    app.wait_for("text:Nov 1 – 30, 2026")?;
    for selector in ["text:Nov 1 – 30, 2026", "label:Trend window: Last 30 days"] {
        let layout = app.screen().layout(selector)?.unwrap();
        assert!(!layout.hidden && !layout.clipped, "{selector}: {layout:?}");
        assert!(
            layout.bounds.origin.x.0 >= 0.0
                && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1
        );
    }
    let before = visible_node(&app, "native-review-body-trends", "trend-inspector")?;
    ready(&mut app, "label:Trend window: Last 90 days")?;
    app.wait_for("text:Sep 2 – Nov 30, 2026")?;
    let after = visible_node(&app, "native-review-body-trends", "trend-inspector")?;
    assert_eq!(
        before.id, after.id,
        "window change remounted the weight chart"
    );
    assert_eq!(before.bounds.size, after.bounds.size);
    app.set_environment("normal trend text", |e| e.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    app.wait_for("text:7-day rolling weight trend")?;
    let before = visible_node(&app, "native-review-body-trends", "trend-inspector")?;
    ready(&mut app, "label:Curve: Raw weight")?;
    app.wait_for("text:Weigh-ins")?;
    let after = visible_node(&app, "native-review-body-trends", "trend-inspector")?;
    assert_eq!(before.id, after.id, "weight curve mode remounted the chart");
    ready(&mut app, "label:Curve: Body fat estimate")?;
    app.wait_for("text:Segal BIA")?;
    app.wait_for("text:Body fat trend by algorithm")?;
    app.wait_for("text:24.0 %")?;
    let before = visible_node(&app, "native-review-body-trends", "trend-inspector")?;
    ready(&mut app, "id:extension-action-fat-next")?;
    app.wait_for("text:Wu 2015")?;
    app.wait_for("text:26.0 %")?;
    app.wait_for("text:This algorithm has only one estimate, so no curve is drawn.")?;
    let after = visible_node(&app, "native-review-body-trends", "trend-inspector")?;
    assert_eq!(
        before.id, after.id,
        "missing fat observations collapsed the chart"
    );
    assert_eq!(before.bounds.size, after.bounds.size);
    ready(&mut app, "id:extension-action-open-latest-weight")?;
    app.wait_for("text:Body metrics")?;
    app.wait_for("Edit weight")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Weight & body fat")?;
    app.wait_for("text:Sep 2 – Nov 30, 2026")?;
    // The oldest observed day of the 90-day window is directly available,
    // even though the preceding implementation required several pages.
    scroll_to_loaded(
        &mut app,
        "id:weight-list",
        "id:extension-action-weight-day-2026-09-02",
    )?;
    assert!(!app.screen().matches("id:extension-action-weight-next")?);
    ready(&mut app, "id:extension-action-weight-day-2026-09-02")?;
    app.wait_for("text:Body metrics")?;
    app.wait_for("text:/^72([.]0)? kg$/")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Body & nutrition")?;
    app.wait_for(MONTH)?;
    common::review::choose(&mut app, "Last week")?;
    app.wait_for(DEFAULT_WEEK)?;
    app.wait_for("text:500 kcal/day")?;
    app.wait_for("id:review-intake-week")?;
    ready(&mut app, "id:extension-action-open-calorie-goal")?;
    app.wait_for("task-sheet >> text:Daily calorie goal")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Body & nutrition")?;
    ready(&mut app, "id:extension-action-open-body-profile")?;
    app.wait_for("text:Body profile & goals")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Body & nutrition")?;
    assert!(!app.shows("id:extension-action-open-garmin-settings"));
    assert!(!app.shows("id:extension-action-sync-garmin"));
    app.wait_for(DEFAULT_WEEK)?;
    app.press_ready("label:Back")?;
    common::review::selected(&mut app, "month-1")?;
    app.wait_for(MONTH_TAB)?;

    common::review::choose(&mut app, "Last week")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;
    ready(&mut app, "id:extension-action-open-events")?;
    app.wait_for("text:Events")?;
    app.wait_for(DEFAULT_WEEK)?;
    ready(&mut app, "label:/^(Selected · )?咖啡 · 日常追踪$/")?;
    app.wait_for("text:/^日常追踪 ·/")?;
    app.wait_for("text:Nov 24, 2026")?;
    app.wait_for("id:extension-sparkline")?;
    assert!(!app.shows("id:extension-action-open-native"));
    ready(&mut app, "id:extension-action-event-day-2026-11-24")?;
    app.wait_for("text:Event log")?;
    app.wait_for("text:Records: 1")?;
    app.wait_for("text:2 杯")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Events")?;
    ready(&mut app, "id:extension-action-open-event-association")?;
    app.wait_for("text:Events & sleep")?;
    app.wait_for(
        "text:Each group needs at least 2 days with sleep records; not enough to compare yet.",
    )?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Events")?;
    app.press_ready("label:Back")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;
    ready(&mut app, "id:extension-action-open-notes")?;
    app.wait_for("text:Notes")?;
    app.wait_for(DEFAULT_WEEK)?;
    app.wait_for("text:Notes: 1")?;
    app.wait_for("id:extension-control-note-day >> text:/(11月24日|Nov 24)/")?;
    ready(&mut app, "id:extension-action-edit-note-0")?;
    app.wait_for("id:review-note-day")?;
    assert_eq!(app.screen().input_text("label:One sentence")?, Some(NOTE));
    let first = "Walked and slept well. ".repeat(7);
    let long = format!(
        "{first}The original ending remains visible: {}",
        "观察".repeat(30)
    );
    assert!(long.chars().count() <= 280 && long.chars().count() > 160);
    app.clear_ready("label:One sentence")?;
    app.type_ready("label:One sentence", &long)?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Notes")?;
    // The native Text keeps the whole note instead of splitting it at the
    // legacy View protocol's text limit.
    app.wait_for(&format!("text:{long}"))?;
    let saved = || {
        db.query_row::<String, _, _>(
            "SELECT text FROM review_notes WHERE day='2026-11-24'",
            [],
            |row| row.get(0),
        )
        .unwrap()
    };
    assert_eq!(saved(), long);
    app.press_ready("label:Note date")?;
    app.press_ready("label:2026-11-29")?;
    app.wait_for("id:extension-control-note-day >> text:/(11月29日|Nov 29)/")?;
    ready(&mut app, "id:extension-action-edit-note")?;
    app.wait_for("id:review-note-day")?;
    assert_eq!(app.screen().input_text("label:One sentence")?, Some(""));
    app.type_ready("label:One sentence", "New note on the selected day.")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Notes: 2")?;
    app.wait_for("text:New note on the selected day.")?;
    assert_eq!(
        db.query_row::<String, _, _>(
            "SELECT text FROM review_notes WHERE day='2026-11-29'",
            [],
            |row| row.get(0),
        )
        .unwrap(),
        "New note on the selected day."
    );
    ready(&mut app, "id:extension-action-edit-note-0")?;
    app.wait_for("id:review-note-day")?;
    app.clear_ready("label:One sentence")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Notes: 1")?;
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM review_notes WHERE day='2026-11-29'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    assert_eq!(saved(), long);
    common::review::choose(&mut app, "Last month")?;
    app.wait_for(MONTH)?;
    app.wait_for("text:Notes: 7")?;
    scroll_to_loaded(&mut app, "id:notes-list", "text:Earlier note 1")?;
    assert!(!app.screen().matches("id:extension-action-notes-next")?);
    ready(&mut app, "id:extension-action-edit-note-6")?;
    app.wait_for("id:review-note-day")?;
    assert_eq!(
        app.screen().input_text("label:One sentence")?,
        Some("Earlier note 1")
    );
    app.press_ready("label:Back")?;
    app.wait_for("text:Notes: 7")?;
    app.press_ready("label:Back")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;
    app.wait_for("id:extension-action-open-notes")?;

    // The focused semantic day did not change the selected Records provider.
    app.press_ready("label:Records")?;
    app.wait_for("id:extension-action-open-calendar")?;
    manager(&mut app)?;
    app.open_installed_extension("text:回顾总览")?;
    app.press_ready("Disable")?;
    for _ in 0..3 {
        app.press_ready("label:Back")?;
    }
    app.press_ready("label:Review")?;
    app.wait_for("id:provider-unavailable")?;
    assert!(!app.shows(DEFAULT_WEEK_TAB));
    Ok(())
}

fn advanced_seed(dir: &Path) -> rusqlite::Connection {
    use navi_finance::{
        currency::{self, FxRate},
        holdings::{self, Kind, Quote, Security, Trade, store},
    };
    let db = prepared_db(dir);
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    let other = Account::new(AccountKind::Assets, "New cash").unwrap();
    let usd = Account::new_in(AccountKind::Assets, "USD cash", Currency::USD).unwrap();
    for account in [&cash, &other, &usd] {
        repository::create_account(&db, account).unwrap();
    }
    let entry = |id: &str, when: Day, source: Source| Entry {
        id: id.into(),
        at: when.0.at(12, 0, 0, 0),
        payee: id.into(),
        note: String::new(),
        source,
    };
    let baseline = day(2026, 10, 1);
    let current = day(2026, 11, 24);
    for transaction in [
        journal::opening(entry("Baseline", baseline, Source::Manual), &cash, 100_000),
        journal::opening(
            entry("USD baseline", baseline, Source::Manual),
            &usd,
            10_000,
        ),
        journal::spend(
            entry("Prior purchase", day(2026, 11, 17), Source::Manual),
            &cash,
            &Account::new(AccountKind::Expenses, "Prior only").unwrap(),
            1000,
        ),
        journal::receive(
            entry("CNY Salary", current, Source::Manual),
            &cash,
            &defaults::income("工资"),
            500_000,
        ),
        journal::receive(
            entry("USD Salary", day(2026, 11, 28), Source::Manual),
            &usd,
            &defaults::income("工资").in_currency(Currency::USD),
            1000,
        ),
        journal::spend(
            entry("USD purchase", day(2026, 11, 28), Source::Manual),
            &usd,
            &defaults::expense("餐饮").in_currency(Currency::USD),
            500,
        ),
        journal::opening(
            entry("Period opening", current, Source::Manual),
            &other,
            20_000,
        ),
        journal::adjustment(
            entry("Period correction", day(2026, 11, 25), Source::BalanceCheck),
            &cash,
            -2000,
        ),
        journal::spend(
            entry("December purchase", day(2026, 12, 2), Source::Manual),
            &cash,
            &defaults::expense("餐饮"),
            10_000,
        ),
    ] {
        repository::save(&db, &transaction.unwrap()).unwrap();
    }
    for i in 1..=9 {
        let category = Account::new(AccountKind::Expenses, &format!("Category {i}")).unwrap();
        repository::save(
            &db,
            &journal::spend(
                entry(&format!("Purchase {i}"), current, Source::Manual),
                &cash,
                &category,
                (10 - i) * 100,
            )
            .unwrap(),
        )
        .unwrap();
    }
    let zero = Account::new(AccountKind::Expenses, "Zero net").unwrap();
    repository::save(
        &db,
        &journal::spend(
            entry("Zero spend", current, Source::Manual),
            &cash,
            &zero,
            1000,
        )
        .unwrap(),
    )
    .unwrap();
    let mut refund = journal::spend(
        entry("Zero refund", current, Source::Manual),
        &cash,
        &zero,
        1000,
    )
    .unwrap();
    for posting in &mut refund.postings {
        posting.amount = -posting.amount;
    }
    repository::save(&db, &refund).unwrap();
    currency::save_rates(
        &db,
        &[FxRate {
            currency: Currency::USD,
            day: baseline.0,
            rate: 7_000_000,
            source: "manual".into(),
        }],
    )
    .unwrap();
    let security = Security::new("fixture-etf", "Fixture ETF").unwrap();
    store::add_trade(
        &db,
        Some(&security),
        &Trade {
            id: "holding-open".into(),
            security: security.id.clone(),
            at: baseline.0.at(10, 0, 0, 0),
            kind: Kind::Opening,
            quantity: 100 * holdings::SCALE,
            price: 10 * holdings::SCALE,
            amount: 0,
            fee: 0,
            cash: None,
        },
        day(2026, 12, 5).0,
    )
    .unwrap();
    for (when, price) in [(baseline, 10), (day(2026, 11, 29), 12)] {
        store::set_quote(
            &db,
            &Quote {
                security: security.id.clone(),
                day: when.0,
                price: price * holdings::SCALE,
            },
            day(2026, 12, 5).0,
        )
        .unwrap();
    }
    db
}

#[test]
fn generated_advanced_finance_scrolls_exact_details_and_opens_native_objects() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    let db = advanced_seed(dir.path());
    let fixed = TimeZone::UTC
        .to_timestamp(day(2026, 12, 5).0.at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let settings = vec![(
        "settings.v1".into(),
        json!({"monthly_budget_minor":5000}).to_string(),
    )];
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        settings,
        None,
        nsh_core::time::Clock::manual(now),
    );
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("Monday-first locale", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
    })?;
    app.press_ready("label:Review")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;
    ready(&mut app, "id:extension-action-open-finance")?;
    app.wait_for("text:Finances")?;
    app.wait_for("text:Net worth change (CNY)")?;
    app.wait_for("text:+¥5,370.00")?;
    app.wait_for("text:Economic change +¥5,190.00")?;
    app.wait_for("text:Bookkeeping adjustments +¥180.00")?;
    assert!(!app.shows("id:extension-action-open-native"));
    ready(&mut app, "id:extension-action-open-spending-categories")?;
    app.wait_for("text:Items: 11")?;
    app.wait_for("text:Category 1")?;
    use nsh_core::geometry::{Points, Size};
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large breakdown text", |e| e.font_scale = 1.3)?;
    app.wait_for("text:Items: 11")?;
    for selector in ["text:Items: 11", "text:Category 1", "text:¥9.00"] {
        let mut layout = app.screen().layout(selector)?.unwrap();
        if layout.clipped {
            app.scroll(selector, Points(layout.bounds.origin.y.0 - 180.0))?;
            layout = app.screen().layout(selector)?.unwrap();
        }
        assert!(!layout.hidden && !layout.clipped, "{selector}: {layout:?}");
        assert!(
            layout.bounds.origin.x.0 >= 0.0
                && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1
        );
    }
    app.set_environment("normal breakdown text", |e| e.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    scroll_to_loaded(&mut app, "id:finance-list", "text:Prior only")?;
    assert!(!app.screen().matches("id:extension-action-finance-next")?);
    scroll_to_loaded(&mut app, "id:finance-list", "text:Category 1")?;
    scroll_to_loaded(&mut app, "id:finance-list", "text:Zero net")?;
    app.wait_for("text:¥0.00")?;
    app.wait_for("text:Prior only")?;
    assert!(!app.screen().matches("label:Category · Prior only")?);
    ready(&mut app, "label:Category · Zero net")?;
    app.wait_for("text:Zero net")?;
    app.wait_for("label:Record · Zero spend")?;
    app.wait_for("label:Record · Zero refund")?;
    app.wait_for("text:−¥10.00")?;
    app.wait_for("text:+¥10.00")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Items: 11")?;
    scroll_to_loaded(&mut app, "id:finance-list", "text:Prior only")?;
    scroll_to_loaded(&mut app, "id:finance-list", "text:Category 1")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;

    ready(&mut app, "id:extension-action-open-investment")?;
    app.wait_for("text:Investment return details")?;
    app.wait_for("text:Fixture ETF")?;
    app.wait_for("text:+¥200.00")?;
    ready(&mut app, "id:extension-action-open-holding-0")?;
    app.wait_for_gone("text:Investment return details", GONE)?;
    app.wait_for("text:Fixture ETF")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Investment return details")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;
    ready(&mut app, "id:extension-action-open-openings")?;
    app.wait_for("text:Opening entry details")?;
    app.wait_for("text:Period opening")?;
    app.wait_for("text:+¥200.00")?;
    ready(&mut app, "id:extension-action-open-transaction-0")?;
    app.wait_for("text:Opening balance")?;
    app.press_ready("Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;
    ready(&mut app, "id:extension-action-open-adjustments")?;
    app.wait_for("text:Balance adjustment details")?;
    app.wait_for("text:Period correction")?;
    app.wait_for("text:−¥20.00")?;
    ready(&mut app, "id:extension-action-open-transaction-0")?;
    app.wait_for("text:Balance adjustment")?;
    app.press_ready("Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;

    ready(&mut app, "id:extension-action-open-spending-records")?;
    app.wait_for("text:Ordinary spending in each original currency (investments excluded); not a CNY net worth contribution.")?;
    app.wait_for("text:USD purchase")?;
    app.wait_for("text:+US$5.00")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;
    ready(&mut app, "id:extension-action-net-income-records")?;
    app.wait_for("text:Ordinary income in each original currency (investments excluded); not a CNY net worth contribution.")?;
    app.wait_for("text:+US$10.00")?;
    app.wait_for("text:+¥5,000.00")?;
    ready(&mut app, "label:Record · CNY Salary")?;
    app.wait_for("task-sheet")?;
    app.press_ready("text:Edit")?;
    app.clear_ready("label:Amount")?;
    app.type_ready("label:Amount", "5100")?;
    app.press_ready("Save transaction")?;
    app.wait_for_gone("Save transaction", GONE)?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:+¥5,100.00")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;
    app.wait_for("text:+¥5,470.00")?;
    ready(&mut app, "id:extension-action-open-trend")?;
    app.wait_for("text:Net worth history")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Finances")?;
    app.press_ready("label:Back")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;

    common::review::choose(&mut app, "Last month")?;
    common::review::selected(&mut app, "month-1")?;
    app.wait_for(MONTH_TAB)?;
    ready(&mut app, "id:extension-action-newer")?;
    common::review::selected(&mut app, "month-0")?;
    app.wait_for("text:Dec 2026")?;
    ready(&mut app, "id:extension-action-open-finance")?;
    app.wait_for("text:Finances")?;
    app.wait_for("text:Over budget ¥50.00")?;
    app.wait_for("text:Budget used · 200%")?;
    app.wait_for("text:Day 5/31 · calendar pace ¥8.06")?;
    ready(&mut app, "id:extension-action-open-budget")?;
    app.wait_for("text:Monthly budget")?;
    app.clear_ready("label:Monthly budget")?;
    app.type_ready("label:Monthly budget", "120")?;
    app.press_ready("Save")?;
    app.wait_for("text:Finances")?;
    app.wait_for("text:Budget left ¥20.00")?;
    app.wait_for("text:Budget used · 83%")?;
    app.wait_for("text:Day 5/31 · calendar pace ¥19.35")?;
    app.press_ready("label:Back")?;
    manager(&mut app)?;
    app.open_installed_extension("text:回顾总览")?;
    app.open_extension_section("Permissions")?;
    app.press_ready(GRANT)?;
    assert!(!db.query_row("SELECT granted FROM ext_grants WHERE ext='review-overview' AND permission='read-review'", [], |row| row.get::<_,bool>(0)).unwrap());
    app.press_ready("Open extension page")?;
    app.wait_for("text:Allow reading the review summary in extension permissions to see this period's records.")?;
    Ok(())
}

#[test]
fn generated_body_detail_keeps_saved_recovery_and_sparse_latest_without_device_extension()
-> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let db = prepared_db(dir.path());
    db.execute(
        "INSERT INTO weights(day,kg,logged_at_ms) VALUES('2026-10-01',70.5,0)",
        [],
    )
    .unwrap();
    let fixed = TimeZone::UTC
        .to_timestamp(day(2026, 12, 5).0.at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let entries = vec![
        ("secret.garmin-key.v1".into(),"GCDC-fixture-key".into()),
        ("garmin.v1".into(),json!({"region":"china","last_sync_ms":fixed.as_millisecond(),"energy_history_synced":true}).to_string()),
    ];
    for (day, seconds, burned, steps) in [
        ("2026-11-24", 25200, 2100, 8000),
        ("2026-11-17", 21600, 2000, 6000),
    ] {
        db.execute(
            "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,0)",
            rusqlite::params![
                day,
                json!({"day":day,"sleep_seconds":seconds,"steps":steps,"burned_kcal":burned})
                    .to_string()
            ],
        )
        .unwrap();
    }
    let network = garmin_cn();
    let (mut app, _) = start_in_with_clock(
        Some(dir.path()),
        entries,
        Some(network.clone()),
        nsh_core::time::Clock::manual(now),
    );
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("Monday-first locale", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
    })?;
    app.press_ready("label:Review")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;
    ready(&mut app, "id:extension-action-open-body")?;
    app.wait_for("text:Body & nutrition")?;
    app.wait_for("text:7h 0m")?;
    app.wait_for("text:This period: 1 d · previous 6h 0m (1 d)")?;
    app.wait_for("text:2100 kcal")?;
    assert!(!app.shows("id:extension-action-open-garmin-settings"));
    assert!(!app.shows("id:extension-action-sync-garmin"));
    assert!(!app.shows("text:8000 steps"));
    assert!(
        network.requests().is_empty(),
        "read-only Review must not start Garmin transport"
    );
    ready(&mut app, "id:extension-action-open-body-trends")?;
    app.wait_for("text:Oct 31 – Nov 29, 2026")?;
    app.wait_for("text:The latest weigh-in is older than this trend window.")?;
    app.wait_for("text:70.5 kg")?;
    app.wait_for("text:No weigh-ins to plot in this trend window.")?;
    assert!(!app.shows("id:extension-sparkline"));
    ready(&mut app, "id:extension-action-open-latest-weight")?;
    app.wait_for("text:Body metrics")?;
    app.wait_for("Edit weight")?;
    app.press_ready("task-sheet >> label:Close")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:The latest weigh-in is older than this trend window.")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Body & nutrition")?;
    assert!(network.requests().is_empty());

    app.wait_for("text:7h 0m")?;
    app.wait_for("text:This period: 1 d · previous 6h 0m (1 d)")?;
    assert!(!app.shows("id:extension-action-sync-garmin"));
    assert!(network.requests().is_empty());
    assert_eq!(
        db.query_row("SELECT count(*) FROM wearable_days", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        2
    );
    Ok(())
}

fn event_provider(owner: &str, name: &str, prefix: &str, contributes: bool) -> Vec<u8> {
    let kinds:Vec<_>=(1..=12).map(|i|json!({"id":format!("habit-{i:02}"),"name":format!("{prefix}{i:02}"),"value":{"type":"quantity","unit":"ml","step":1},"pinned":true})).collect();
    let mut manifest = json!({"id":owner,"name":name,"version":"1.0.0","api":"3","slots":[],"permissions":["write-events"],"record_kinds":kinds});
    let mut package = json!({"manifest":manifest.clone(),"script":""});
    if contributes {
        manifest["slots"] = json!(["review-sections"]);
        manifest["permissions"] = json!(["write-events", "read-finance"]);
        manifest["inputs"] = json!({"transactions_days":30});
        package = json!({"manifest":manifest,
          "script":r#"import {element,text,append,insert,component,prop,bindProp} from "nsh:rt";
import {signal,effect} from "nsh";
import {Button} from "nsh/base";
import {NativePages} from "naviwealth/native";
function label(value){const node=element("text");append(node,text(value));return node;}
function button(title,onPress,accessibilityLabel=title){return component(Button,{onPress,accessibilityLabel,get children(){return label(title)}});}
function view(render){const root=element("view");insert(root,render);return root;}
function data(props){const source=signal(null);NativePages.data(props.extension,props.scope).then(value=>source.set(value));return ()=>source()?.().data;}
export function Contribution(props){const value=data(props);return view(()=>{const d=value();return d?label("Foreign period "+props.scope.from+" — "+props.scope.to+" · own "+(d.permissions.includes("read-finance")?"allowed":"denied")):null;});}"#});
    }
    package.to_string().into_bytes()
}

fn install_event_package(
    app: &mut Headless,
    owner: &str,
    name: &str,
    bytes: Vec<u8>,
) -> Result<(), String> {
    pick_extension_source(app, "events.nshpkg", &bytes);
    app.press_ready("Import from file")?;
    app.wait_for("text:Review extension")?;
    app.press_ready("Install and enable")?;
    app.wait_for(&format!("id:extension-{owner}"))?;
    app.press_ready(&format!("text:{name}"))?;
    app.open_extension_section("Permissions")?;
    app.press_ready("text:/^Add own event records/")?;
    app.press_ready("label:Back")
}

fn choose_event(app: &mut Headless, name: &str, owner: &str) -> Result<(), String> {
    let selector = format!("label:/^(Selected · )?{name} · {owner}$/");
    let list = "id:event-kind-list";
    app.wait_for("text:Types: 26")?;
    // Find a visible row in the already-loaded prefix, in either direction.
    // The selector is stable even when its native cell is recycled.
    for next in [8, 16, 24, 26] {
        if scroll_for_visible(app, list, &selector, -320.0)?
            || scroll_for_visible(app, list, &selector, 320.0)?
        {
            ready(app, &selector)?;
            return app.wait_for(&format!("label:Selected · {name} · {owner}"));
        }
        if next == 26
            || !app
                .screen()
                .matches("id:extension-action-event-kind-list-more")?
        {
            break;
        }
        ready(app, "id:extension-action-event-kind-list-more")?;
        scroll_to_loaded(
            app,
            list,
            &format!("id:extension-action-event-select-{next}"),
        )?;
    }
    Err(format!(
        "event kind {name} from {owner} was not in the complete prefix"
    ))
}

#[test]
fn generated_events_review_scrolls_real_kinds_records_and_observed_sleep() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    install_optional_fixtures(dir.path(), &[OptionalFixture::Events]);
    let fixed = TimeZone::UTC
        .to_timestamp(day(2026, 12, 5).0.at(12, 0, 0, 0))
        .unwrap();
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(fixed.as_second() as u64);
    let clock = || nsh_core::time::Clock::manual(now);
    let (mut app, storage) = start_in_with_clock(Some(dir.path()), Vec::new(), None, clock());
    manager(&mut app)?;
    install_event_package(
        &mut app,
        "event-provider-a",
        "A Events",
        event_provider("event-provider-a", "A Events", "A", false),
    )?;
    install_event_package(
        &mut app,
        "event-provider-b",
        "B Events",
        event_provider("event-provider-b", "B Events", "B", true),
    )?;
    // Legacy scoped data grants may be preselected in the install review;
    // explicitly revoke this foreign provider's grant before mounting.
    app.press_ready("text:B Events")?;
    let grants = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let read_finance = || -> bool {
        grants.query_row("SELECT granted FROM ext_grants WHERE ext='event-provider-b' AND permission='read-finance'",[],|row|row.get(0)).unwrap()
    };
    if read_finance() {
        app.open_extension_section("Permissions")?;
        app.press_ready("text:/^Read CNY transactions/")?;
    }
    assert!(!read_finance());
    app.press_ready("label:Back")?;
    drop(grants);
    let stored = storage.entries().into_iter().collect();
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    // The mounted kind is B12, but the historical record keeps the name
    // and owner that were saved at the time.
    for i in 0..11 {
        let (d, hour) = if i < 5 {
            (24, 8 + i)
        } else if i < 10 {
            (27, 8 + i - 5)
        } else {
            (26, 9)
        };
        let when = day(2026, 11, d);
        let row = StoredEvent {
            id: format!("{:032x}", i + 1),
            extension_id: "event-provider-b".into(),
            extension_name: "Original B".into(),
            kind: RecordKind {
                id: "habit-12".into(),
                name: "Original B12".into(),
                value: ValueSpec::Quantity {
                    unit: "ml".into(),
                    step: 1,
                },
                pinned: true,
            },
            day: when.to_string(),
            at_ms: TimeZone::UTC
                .to_timestamp(when.0.at(hour, 0, 0, 0))
                .unwrap()
                .as_millisecond(),
            value: EventValue::Quantity((i + 1) as u32),
        };
        db.execute(
            "INSERT INTO ext_events VALUES(?1,'event-provider-b',?2)",
            rusqlite::params![row.id, serde_json::to_string(&row).unwrap()],
        )
        .unwrap();
    }
    for (d, seconds) in [(24, 25200), (27, 28800), (25, 21600), (28, 25200)] {
        let when = day(2026, 11, d).to_string();
        db.execute(
            "INSERT INTO wearable_days(source,day,body,fetched_at_ms) VALUES('garmin-health',?1,?2,0)",
            rusqlite::params![
                when,
                json!({"day":when,"sleep_seconds":seconds}).to_string()
            ],
        )
        .unwrap();
    }
    let (mut app, _) = start_in_with_clock(Some(dir.path()), stored, None, clock());
    let locale = Locale::parse("en-GB").unwrap();
    app.set_environment("Monday-first locale", |e| {
        e.locale = locale;
        e.locale_settings = LocaleSettings::of(locale);
        e.locale_settings.time_zone = nsh_core::platform::TimeZone::parse("UTC").unwrap();
    })?;
    app.press_ready("label:Review")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;
    app.wait_for("text:Foreign period 2026-11-23 — 2026-11-29 · own denied")?;
    ready(&mut app, "id:extension-action-open-events")?;
    app.wait_for("text:Events")?;
    app.wait_for("text:Types: 26")?;
    assert!(!app.shows("text:/^Foreign period /"));
    assert!(!app.screen().matches("id:extension-action-open-native")?);
    use nsh_core::geometry::{Points, Size};
    app.set_viewport(Size::new(Points(360.0), Points(640.0)))?;
    app.set_environment("large event text", |e| e.font_scale = 1.3)?;
    let layout = app.screen().layout("text:Types: 26")?.unwrap();
    assert!(
        !layout.hidden
            && layout.bounds.origin.x.0 >= 0.0
            && layout.bounds.origin.x.0 + layout.bounds.size.width.0 <= 360.1,
        "{layout:?}"
    );
    app.set_environment("normal events text", |e| e.font_scale = 1.0)?;
    app.set_viewport(Size::new(Points(390.0), Points(844.0)))?;
    for next in [8, 16, 24] {
        ready(&mut app, "id:extension-action-event-kind-list-more")?;
        scroll_to_loaded(
            &mut app,
            "id:event-kind-list",
            &format!("id:extension-action-event-select-{next}"),
        )?;
    }
    scroll_to_loaded(
        &mut app,
        "id:event-kind-list",
        "id:extension-action-event-select-0",
    )?;
    choose_event(&mut app, "B12", "B Events")?;
    app.wait_for("text:66 ml")?;
    app.wait_for("id:extension-sparkline")?;
    ready(&mut app, "id:extension-action-open-event-records")?;
    app.wait_for("text:Event log")?;
    app.wait_for("text:Records: 11")?;
    app.wait_for("text:Original B · Original B12")?;
    app.wait_for("text:Nov 27, 2026 · 12:00:00")?;
    scroll_to_loaded(
        &mut app,
        "id:event-record-list",
        "id:extension-action-open-event-record-8",
    )?;
    scroll_to_loaded(
        &mut app,
        "id:event-record-list",
        "id:extension-action-open-event-record-0",
    )?;
    scroll_to_loaded(
        &mut app,
        "id:event-record-list",
        "id:extension-action-open-event-record-8",
    )?;
    ready(&mut app, "id:extension-action-open-event-record-8")?;
    app.wait_for("text:Event")?;
    app.wait_for("text:Original B12")?;
    app.on_dialog(|_| nsh_testing::DialogAnswer::Press("Delete record".into()));
    app.press_ready("text:Delete record")?;
    app.wait_for_gone("task-sheet", GONE)?;
    app.wait_for("text:Records: 10")?;
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_events WHERE ext='event-provider-b'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        10
    );
    app.press_ready("Undo")?;
    app.wait_for("text:Records: 11")?;
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM ext_events WHERE ext='event-provider-b'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        11
    );
    app.press_ready("label:Back")?;
    app.wait_for("text:Events")?;
    app.wait_for("text:66 ml")?;
    ready(&mut app, "id:extension-action-event-day-2026-11-24")?;
    app.wait_for("text:Records: 5")?;
    app.wait_for("text:Nov 24, 2026 · 08:00:00")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Events")?;
    ready(&mut app, "id:extension-action-open-event-association")?;
    app.wait_for("text:Events & sleep")?;
    app.wait_for("text:7h 30m")?;
    app.wait_for("text:6h 30m")?;
    app.wait_for("text:These are the two groups' average sleep. It's an observed association, not evidence that the event changes sleep.")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Events")?;
    common::review::choose(&mut app, "Last month")?;
    app.wait_for(MONTH)?;
    assert!(!app.shows("text:/^Foreign period /"));
    app.wait_for("text:Types: 26")?;
    choose_event(&mut app, "B12", "B Events")?;
    app.wait_for("id:extension-heatmap")?;
    assert!(
        !app.screen()
            .matches("id:extension-action-event-day-2026-11-01")?
    );
    ready(&mut app, "id:extension-action-event-day-2026-11-27")?;
    app.wait_for("text:Records: 5")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Events")?;
    choose_event(&mut app, "A01", "A Events")?;
    ready(&mut app, "id:extension-action-open-event-association")?;
    app.wait_for(
        "text:Each group needs at least 2 days with sleep records; not enough to compare yet.",
    )?;
    app.press_ready("label:Back")?;
    app.wait_for("text:Events")?;
    app.press_ready("label:Back")?;
    common::review::selected(&mut app, "week-1")?;
    app.wait_for(DEFAULT_WEEK_TAB)?;
    app.wait_for("text:Foreign period 2026-11-23 — 2026-11-29 · own denied")?;
    common::review::choose(&mut app, "Last month")?;
    app.wait_for(MONTH_TAB)?;
    app.wait_for("text:Foreign period 2026-11-01 — 2026-11-30 · own denied")?;
    assert!(!app.shows("text:Foreign period 2026-11-23 — 2026-11-29 · own denied"));
    Ok(())
}
