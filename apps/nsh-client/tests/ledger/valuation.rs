//! Recalculated history and immutable observed revisions remain separate.
use crate::common;
use common::*;
use jiff::civil::{Date, date};

fn noon(day: Date) -> jiff::Timestamp {
    day.at(12, 0, 0, 0)
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .unwrap()
        .timestamp()
}

fn start_on(dir: &Path, day: Date) -> Headless {
    let now = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(noon(day).as_second() as u64);
    start_in_with_clock(Some(dir), vec![], None, nsh_core::time::Clock::manual(now)).0
}

fn opening(
    db: &rusqlite::Connection,
    account: &navi_finance::account::Account,
    day: Date,
    amount: i64,
) {
    use navi_finance::{
        journal::{self, Entry, Source},
        repository,
    };
    let entry = Entry {
        id: day.to_string(),
        at: day.at(9, 0, 0, 0),
        payee: String::new(),
        note: String::new(),
        source: Source::Manual,
    };
    repository::save(db, &journal::opening(entry, account, amount).unwrap()).unwrap();
}

fn action(app: &mut Headless, id: &str) -> Result<(), String> {
    let selector = format!("id:extension-action-{id}");
    tab::press(app, "pane-assets", &selector)
}

fn period(app: &mut Headless, option: &str) -> Result<(), String> {
    let selector = format!("label:Period: {option}");
    app.wait_for(&selector)?;
    app.press_ready(&selector)
}

fn visible_chart(app: &mut Headless, root_id: &str) -> Result<nsh_testing::LayoutNode, String> {
    let nodes = app.screen().layout_nodes();
    let root = nodes
        .iter()
        .find(|node| !node.hidden && node.test_id.as_deref() == Some(root_id))
        .ok_or_else(|| format!("visible page {root_id} missing"))?;
    nodes
        .iter()
        .find(|node| {
            if node.hidden || node.test_id.as_deref() != Some("trend-inspector") {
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
        .ok_or_else(|| format!("visible trend inspector missing in {root_id}"))
}

#[test]
fn ytd_includes_january_first_with_the_previous_close_and_filters_real_snapshots()
-> Result<(), String> {
    use navi_finance::{account::Account, valuation};
    let january = date(2026, 1, 1);
    let march = date(2026, 3, 16);
    let prior = date(2024, 12, 15);
    let dir = tempfile::tempdir().unwrap();
    drop(start_on(dir.path(), january));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::parse("资产:Cash").unwrap();
    for (day, amount) in [
        (prior, 10_000),
        (date(2025, 12, 30), 1_000),
        (date(2025, 12, 31), 2_000),
        (january, 300),
        (march, 700),
    ] {
        opening(&db, &cash, day, amount);
        if day != date(2025, 12, 31) {
            valuation::record_current(&db, day, noon(day)).unwrap();
        }
    }
    // The estimate includes January 1's ¥3, even on the first day of the year.
    let mut app = start_on(dir.path(), january);
    app.press_ready("label:Assets")?;
    action(&mut app, "hero-full-history")?;
    period(&mut app, "Year to date")?;
    app.wait_for("text:vs Dec 31, 2025: +¥3.00")?;
    app.wait_for("label:2025-12-31 — 2026-01-01")?;
    drop(app);

    let mut app = start_on(dir.path(), march);
    app.press_ready("label:Assets")?;
    action(&mut app, "hero-full-history")?;
    period(&mut app, "Year to date")?;
    app.wait_for("text:vs Dec 31, 2025: +¥10.00")?;
    app.wait_for("label:2025-12-31 — 2026-03-16")?;
    app.press_ready("label:History basis: Saved snapshots")?;
    period(&mut app, "Year to date")?;
    // No snapshot was taken on December 31. Start the recorded change on
    // January 1; both the list and the chart exclude the actual Dec 30 capture.
    app.wait_for("text:vs Jan 1: +¥7.00")?;
    app.wait_for("label:/^Saved 2026-01-01/")?;
    assert!(!app.shows("label:/^Saved 2025-12-3/"));
    let snapshot_chart = visible_chart(&mut app, "native-snapshot-history")?;
    period(&mut app, "Last year")?;
    app.wait_for("label:/^Saved 2025-12-30/")?;
    assert!(!app.shows("label:/^Saved 2024/"));
    let year_chart = visible_chart(&mut app, "native-snapshot-history")?;
    assert_eq!(year_chart.id, snapshot_chart.id);
    assert_eq!(year_chart.bounds.size, snapshot_chart.bounds.size);
    period(&mut app, "All")?;
    app.wait_for("label:/^Saved 2024-12-15/")?;
    assert_eq!(
        visible_chart(&mut app, "native-snapshot-history")?.id,
        snapshot_chart.id
    );
    app.press_ready("label:History basis: Estimated history")?;
    app.wait_for("label:2025-12-31 — 2026-03-16")?;
    Ok(())
}

#[test]
fn first_year_uses_the_first_ledger_day_even_when_the_value_is_unchanged() -> Result<(), String> {
    let dir = tempfile::tempdir().unwrap();
    let march = date(2026, 3, 16);
    drop(start_on(dir.path(), march));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let wallet = navi_finance::account::Account::parse("资产:Wallet").unwrap();
    opening(&db, &wallet, date(2026, 3, 12), 10_000);
    let mut app = start_on(dir.path(), march);
    app.press_ready("label:Assets")?;
    action(&mut app, "hero-full-history")?;
    period(&mut app, "Year to date")?;
    app.wait_for("text:vs Mar 12: ¥0.00")?;
    action(&mut app, "history-breakdown")?;
    app.wait_for("text:Mar 12 – Mar 16, 2026")?;
    app.wait_for("text:¥100.00 → ¥100.00")?;
    app.wait_for("label:CNY 0.00")?;
    Ok(())
}

#[test]
fn ytd_uses_the_first_complete_date_and_keeps_earlier_fx_gaps_inspectable() -> Result<(), String> {
    use navi_finance::{
        account::Account,
        currency::{self, Currency, FxRate},
    };
    let dir = tempfile::tempdir().unwrap();
    let march = date(2026, 3, 16);
    drop(start_on(dir.path(), march));
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let usd = Account::parse("资产/USD:Broker cash").unwrap();
    let first_rate = date(2026, 3, 12);
    opening(&db, &usd, date(2025, 12, 20), 10_000);
    opening(&db, &usd, march, 200);
    currency::save_rate(
        &db,
        &FxRate {
            currency: Currency::USD,
            day: first_rate,
            rate: 7_000_000,
            source: "manual".into(),
        },
    )
    .unwrap();
    let mut app = start_on(dir.path(), march);
    app.press_ready("label:Assets")?;
    action(&mut app, "hero-full-history")?;
    period(&mut app, "Year to date")?;
    app.wait_for("text:vs Mar 12: +¥14.00")?;
    app.wait_for("label:2025-12-31 — 2026-03-16")?;
    app.wait_for("id:extension-action-history-gap-0 >> text:Missing USD rate")?;
    app.wait_for("id:extension-action-history-gap-0 >> text:Dec 31, 2025 – Mar 11, 2026")?;
    action(&mut app, "history-gap-0")?;
    app.wait_for("2025-12-31 — 2026-03-11")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:vs Mar 12: +¥14.00")?;
    // Missing days before the first complete valuation remain visible.
    // Neither the start itself nor an earlier gap can have a change from it.
    app.wait_for("id:history-points >> text:Mar 11, 2026")?;
    app.wait_for("id:history-points >> text:Missing rates: USD")?;
    assert!(!app.shows("id:extension-action-history-day-4"));
    assert!(!app.shows("id:extension-action-history-day-5"));
    action(&mut app, "history-breakdown")?;
    app.wait_for("text:Mar 12 – Mar 16, 2026")?;
    app.wait_for("text:¥700.00 → ¥714.00")?;
    app.wait_for("label:CNY +14.00")?;
    app.press_ready("label:Back")?;
    app.wait_for("text:vs Mar 12: +¥14.00")?;
    Ok(())
}

#[test]
fn first_balance_creates_one_daily_snapshot_and_history_pages_older_revisions() -> Result<(), String>
{
    let dir = tempfile::tempdir().unwrap();
    seed_accounts(dir.path(), &[("资产:Cash", None)]);
    let (mut app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    app.press_ready("label:Assets")?;
    app.wait_for("text:Cash")?;
    app.press_ready("text:Cash")?;
    action(&mut app, "account-check-balance")?;
    app.wait_for("label:Actual balance")?;
    app.type_ready("label:Actual balance", "100.00")?;
    app.press_ready("Review difference")?;
    app.press_ready("Confirm balance")?;
    app.wait_for("id:extension-action-account-check-balance")?;
    app.press_ready("label:Back")?;
    action(&mut app, "hero-full-history")?;
    action(&mut app, "history-basis")?;
    app.wait_for("text:/^Recalculated daily/")?;
    app.press_ready("label:History basis: Saved snapshots")?;
    app.wait_for("text:/^Saved /")?;
    assert!(!app.shows("id:extension-control-snapshot-period-month"));
    action(&mut app, "snapshot-0")?;
    app.wait_for("text:Snapshot details")?;
    app.press_ready("label:Back")?;
    assert!(!app.shows("Record current valuation"));
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    app.press_ready("label:History basis: Estimated history")?;
    app.press_ready("label:History basis: Saved snapshots")?;
    assert_eq!(navi_finance::valuation::load(&c).unwrap().len(), 1);
    drop(app);
    for _ in 0..30 {
        navi_finance::valuation::record_current(&c, today().0, jiff::Timestamp::now()).unwrap();
    }
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Assets")?;
    action(&mut app, "hero-full-history")?;
    app.press_ready("label:History basis: Saved snapshots")?;
    app.wait_for("id:snapshots")?;
    for _ in 0..16 {
        if app.screen().matches("id:extension-action-snapshot-30")? {
            break;
        }
        app.scroll("id:snapshots", nsh_core::geometry::Points(420.0))?;
    }
    app.wait_for("id:extension-action-snapshot-30")?;
    app.wait_for("id:extension-action-snapshot-0")?;
    action(&mut app, "snapshot-30")?;
    app.wait_for("text:Snapshot details")?;
    app.wait_for("text:¥100.00")?;
    app.wait_for("text:¥0.00")?;
    Ok(())
}

#[test]
fn price_history_exposes_daily_revisions_and_fx_audit() -> Result<(), String> {
    use navi_finance::{
        catalog::{self, SecurityBinding},
        currency::{self, Currency, FxRate},
        history::{self, DailyBar},
        holdings::{self, Kind, Security, Trade, store},
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let day = today().plus_days(-2).0;
    let now = jiff::Timestamp::now();
    let security = Security::new("index", "Index").unwrap();
    let trade = Trade {
        id: "open".into(),
        security: security.id.clone(),
        at: day.at(8, 0, 0, 0),
        kind: Kind::Opening,
        quantity: holdings::SCALE,
        price: 4 * holdings::SCALE,
        amount: 0,
        fee: 0,
        cash: None,
    };
    store::add_trade(&c, Some(&security), &trade, today().0).unwrap();
    let binding = SecurityBinding {
        security: security.id.clone(),
        market: "cn_a".into(),
        symbol: "510300".into(),
        currency: "CNY".into(),
    };
    catalog::bind(&c, &binding).unwrap();
    for (index, close) in [5_000_000, 6_000_000].into_iter().enumerate() {
        let fetched_at = now
            .checked_sub(jiff::Span::new().seconds(2 - index as i64))
            .unwrap();
        history::save_bars(
            &c,
            &binding,
            &[DailyBar {
                market: "cn_a".into(),
                symbol: "510300.SH".into(),
                currency: "CNY".into(),
                provider: "tencent:raw".into(),
                day,
                open: 4_000_000,
                high: close,
                low: 4_000_000,
                close,
                volume: Some(1000),
                fetched_at,
            }],
            now,
        )
        .unwrap();
    }
    currency::save_rate(
        &c,
        &FxRate {
            currency: Currency::USD,
            day,
            rate: 7_100_000,
            source: "manual".into(),
        },
    )
    .unwrap();
    let older = day.checked_sub(jiff::Span::new().days(12)).unwrap();
    currency::save_rates(
        &c,
        &[
            FxRate {
                currency: Currency::USD,
                day: older,
                rate: 7_200_015,
                source: "frankfurter:ecb".into(),
            },
            FxRate {
                currency: Currency::HKD,
                day,
                rate: 912_345,
                source: "frankfurter:ecb".into(),
            },
        ],
    )
    .unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Assets")?;
    app.wait_for("text:Index")?;
    tab::press(&mut app, "pane-assets", "text:Index")?;
    app.wait_for("text:¥6")?;
    action(&mut app, "holding-price-history")?;
    app.wait_for("id:price-explorer")?;
    app.wait_for("text:¥6")?;
    app.press_ready("label:Back")?;
    app.press_ready("label:Back")?;
    action(&mut app, "tool-prices-and-rates")?;
    app.wait_for("text:7.1")?;
    action(&mut app, "rate-history")?;
    app.wait_for("text:7.200015")?;
    let rate_chart = visible_chart(&mut app, "native-valuation-rates")?;
    period(&mut app, "Last 7 days")?;
    app.wait_for_gone("text:7.200015", GONE)?;
    app.wait_for("text:7.1")?;
    let sparse_chart = visible_chart(&mut app, "native-valuation-rates")?;
    assert_eq!(
        sparse_chart.id, rate_chart.id,
        "one-point window remounted chart"
    );
    assert_eq!(sparse_chart.bounds.size, rate_chart.bounds.size);
    period(&mut app, "All")?;
    app.wait_for("text:7.200015")?;
    assert_eq!(
        visible_chart(&mut app, "native-valuation-rates")?.id,
        rate_chart.id
    );
    action(&mut app, "pair-hkd")?;
    app.wait_until("id:extension-action-pair-hkd", GONE, |screen| {
        screen
            .accessibility(Some("id:extension-action-pair-hkd"))
            .ok()
            .flatten()
            .is_some_and(|node| node.selected)
    })?;
    app.wait_for("text:0.912345")?;
    assert_eq!(
        visible_chart(&mut app, "native-valuation-rates")?.id,
        rate_chart.id
    );
    action(&mut app, "open-records")?;
    app.wait_for(&format!("label:/^510300[.]SH · {day} /"))?;
    action(&mut app, "close-group-0")?;
    app.wait_for("text:Closing price versions")?;
    for amount in ["¥4", "¥5", "¥6"] {
        app.wait_for(&format!("text:{amount}"))?;
    }
    app.wait_for("text:Tencent quote")?;
    app.press_ready("label:Back")?;
    app.wait_for("label:Valuation records: Valuation changes")?;
    app.press_ready("label:Valuation records: Valuation changes")?;
    app.press_ready("label:/^USD → CNY .*Manual 7[.]1$/")?;
    app.wait_for("text:CNY 7.1 / USD")?;
    app.wait_for("text:/^Received: /")?;
    app.wait_for(&format!("text:{day}"))?;
    Ok(())
}

#[test]
fn missing_historical_fx_keeps_known_values_and_cost_details_accessible() -> Result<(), String> {
    use navi_finance::{
        currency::{self, Currency, FxRate},
        holdings::{self, Kind, Security, Trade, store},
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let c = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let security = Security::new_in("fund", "USD fund", Currency::USD).unwrap();
    let trade = Trade {
        id: "opening".into(),
        security: security.id.clone(),
        at: today().plus_days(-9).0.at(8, 0, 0, 0),
        kind: Kind::Opening,
        quantity: holdings::SCALE,
        price: holdings::SCALE,
        amount: 0,
        fee: 0,
        cash: None,
    };
    store::add_trade(&c, Some(&security), &trade, today().0).unwrap();
    let missing_day = trade.at.date();
    let observed_at = trade
        .at
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .unwrap()
        .timestamp();
    navi_finance::valuation::record_current(&c, missing_day, observed_at).unwrap();
    currency::save_rate(
        &c,
        &FxRate {
            currency: Currency::USD,
            day: today().plus_days(-7).0,
            rate: 7 * holdings::SCALE,
            source: "manual".into(),
        },
    )
    .unwrap();
    let (mut app, _) = start_in(
        Some(dir.path()),
        storage.entries().into_iter().collect(),
        None,
    );
    app.press_ready("label:Assets")?;
    app.wait_for("text:USD fund")?;
    action(&mut app, "holding-0")?;
    app.wait_for("text:Valued at cost")?;
    app.wait_for("id:extension-action-holding-record")?;
    app.press_ready("label:Back")?;
    action(&mut app, "hero-full-history")?;
    let warning = "id:extension-action-history-gap-0 >> text:Missing USD rate";
    let range = format!(
        "id:extension-action-history-gap-0 >> text:{}",
        history_interval(missing_day, today().plus_days(-8).0)
    );
    app.wait_for(warning)?;
    app.wait_for(&range)?;
    app.wait_for("id:native-asset-history >> label:CNY 7.00")?;
    action(&mut app, "history-gap-0")?;
    app.wait_for("text:USD → CNY")?;
    app.wait_for(&format!("text:{missing_day} — {}", today().plus_days(-8).0))?;
    app.press_ready("label:Back")?;
    app.wait_for(warning)?;
    app.wait_for(&range)?;
    period(&mut app, "Last 7 days")?;
    app.wait_for_gone(warning, GONE)?;
    app.wait_for_gone(&range, GONE)?;
    app.wait_for("id:native-asset-history >> label:CNY 7.00")?;
    app.press_ready("label:History basis: Saved snapshots")?;
    app.wait_for("text:Missing rates: USD")?;
    app.wait_for("text:/.*Known amount.*/")?;
    period(&mut app, "Last 7 days")?;
    app.wait_for_gone("text:Missing rates: USD", GONE)?;
    Ok(())
}

#[test]
fn overview_opens_the_exact_comparison_and_calendar_windows_remain_available() -> Result<(), String>
{
    use navi_finance::{
        account::Account,
        journal::{self, Entry, Source},
        repository,
    };
    let dir = tempfile::tempdir().unwrap();
    let (app, storage) = start_in(Some(dir.path()), Vec::new(), None);
    drop(app);
    let db = rusqlite::Connection::open(database_in(dir.path())).unwrap();
    let cash = Account::parse("资产:Cash").unwrap();
    repository::create_account(&db, &cash).unwrap();
    let opening = |id: &str, days: i32, amount: i64| {
        let entry = Entry {
            id: id.into(),
            at: today().plus_days(days).0.at(12, 0, 0, 0),
            payee: String::new(),
            note: String::new(),
            source: Source::Manual,
        };
        repository::save(&db, &journal::opening(entry, &cash, amount).unwrap()).unwrap();
    };
    opening("recent", -29, 9500);
    let restart = || {
        start_in(
            Some(dir.path()),
            storage.entries().into_iter().collect(),
            None,
        )
        .0
    };
    let mut app = restart();
    app.press_ready("label:Assets")?;
    app.wait_for("label:CNY 95.00")?;
    assert!(!app.shows("text:/^较 /"));
    drop(app);
    opening("baseline", -30, 10000);
    let mut app = restart();
    app.press_ready("label:Assets")?;
    let baseline = today().plus_days(-30);
    let comparison = format!(
        "text:vs {}: +¥95.00",
        comparison_date(baseline.0, today().0)
    );
    let overview_comparison = format!("label:vs {baseline}: CNY +95.00");
    app.wait_for(&overview_comparison)?;
    action(&mut app, "hero-full-history")?;
    app.wait_for(&comparison)?;
    app.wait_for("id:native-asset-history >> label:CNY 195.00")?;
    action(&mut app, "history-breakdown")?;
    app.wait_for("text:¥100.00 → ¥195.00")?;
    app.press_ready("label:Back")?;
    period(&mut app, "Last 30 days")?;
    app.wait_for_gone(&comparison, GONE)?;
    period(&mut app, "All")?;
    app.wait_for(&comparison)?;

    drop(app);
    opening("older", -50, 500);
    let mut app = restart();
    app.press_ready("label:Assets")?;
    app.wait_for(&overview_comparison)?;
    action(&mut app, "hero-full-history")?;
    app.wait_for(&comparison)?;
    action(&mut app, "history-breakdown")?;
    app.wait_for("text:¥105.00 → ¥200.00")?;
    app.press_ready("label:Back")?;
    period(&mut app, "Last 7 days")?;
    app.wait_for_gone(&comparison, GONE)?;
    period(&mut app, "This comparison")?;
    app.wait_for(&comparison)?;
    app.press_ready("label:History basis: Saved snapshots")?;
    app.wait_for("id:native-snapshot-history")?;
    app.press_ready("label:History basis: Estimated history")?;
    app.wait_for(&comparison)?;
    Ok(())
}
