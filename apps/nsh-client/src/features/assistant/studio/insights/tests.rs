use super::*;
use navi_finance::{
    account::defaults,
    journal::{self, Entry, Source},
};
use navi_health::wearable::WearableDay;

fn three_meals() -> DaySummary {
    use navi_health::meal::{MealSlot, Occurrence};
    let mut summary = DaySummary {
        meals: 3,
        ..Default::default()
    };
    for slot in [MealSlot::Breakfast, MealSlot::Lunch, MealSlot::Dinner] {
        summary.coverage.record(slot, Occurrence::Unknown);
    }
    summary
}

#[test]
fn partial_logs_cannot_trigger_a_low_intake_or_missing_log_alert() {
    let mut data = snapshot();
    for offset in 1..=35 {
        let mut summary = three_meals();
        summary.total.kcal = 1800.;
        if offset <= 7 {
            summary.coverage = Default::default();
            summary.meals = 1;
            summary.total.kcal = 300.;
        }
        Arc::make_mut(&mut data.meals).insert(data.today.plus_days(-offset), summary);
    }
    assert!(data.analyze().findings.is_empty());
}

fn snapshot() -> Snapshot {
    Snapshot {
        today: "2026-12-28".parse().unwrap(),
        zh: false,
        entries: Default::default(),
        meals: Default::default(),
        dining: None,
        wearable: Default::default(),
        weights: Default::default(),
        budget: None,
        kcal_goal: None,
        kg_goal: None,
    }
}
fn spend(day: Day, name: &str, amount: i64) -> Transaction {
    let entry = Entry {
        id: format!("{name}-{day}"),
        at: day.0.at(10, 0, 0, 0),
        payee: name.into(),
        note: String::new(),
        source: Source::Manual,
    };
    journal::spend(
        entry,
        &Account::new(AccountKind::Assets, "Cash").unwrap(),
        &defaults::expense("餐饮"),
        amount,
    )
    .unwrap()
}

#[test]
fn spending_signals_keep_exact_minor_units_and_respect_feedback() {
    let mut data = snapshot();
    let today = data.today;
    let mut txs = (7..=15)
        .rev()
        .map(|i| spend(today.plus_days(-i), "Cafe", 1001))
        .collect::<Vec<_>>();
    txs.extend([0, 7, 14].map(|i| spend(today.plus_days(-i), "Bus", 800)));
    txs.push(spend(today, "Lunch", 12000));
    let mut refund = spend(today, "Refund", 1500);
    for p in &mut refund.postings {
        p.amount = -p.amount;
    }
    txs.push(refund);
    txs.sort_by_key(|t| t.at);
    data.entries = Arc::new(txs);
    data.budget = Some(20000);
    let report = data.analyze();
    let mut prefs = Options::default();
    let ranked = prefs.ranked(&report.findings, today, true);
    assert_eq!(
        ranked.iter().map(|f| f.kind).collect::<Vec<_>>(),
        [Kind::Budget, Kind::Large, Kind::Regular]
    );
    assert!(ranked[0].title.ends_with(&money(1909)));
    assert!(ranked[1].basis.contains(&money(1001)));
    assert_eq!(ranked[2].evidence.len(), 3);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.kind == Kind::Category && f.title.ends_with(&money(3493)))
    );
    prefs.dismissed = Some(today);
    prefs.respond(Kind::Regular, Feedback::Prefer, today);
    assert!(prefs.ranked(&report.findings, today, true).is_empty());
    assert_eq!(
        prefs.ranked(&report.findings, today, false)[0].kind,
        Kind::Regular
    );
    prefs.respond(Kind::Budget, Feedback::Pause, today);
    assert_eq!(
        prefs.ranked(&report.findings, today.plus_days(1), true)[0].kind,
        Kind::Regular
    );
    prefs.respond(Kind::Regular, Feedback::Hide, today);
    let restored: Options = serde_json::from_value(json!(prefs)).unwrap();
    assert_eq!(
        restored.ranked(&report.findings, today.plus_days(6), true)[0].kind,
        Kind::Large
    );
    assert_eq!(
        restored.ranked(&report.findings, today.plus_days(7), true)[0].kind,
        Kind::Budget
    );
    prefs.respond(Kind::Budget, Feedback::Reset, today);
    prefs.dismissed = None;
    assert_eq!(
        prefs.ranked(&report.findings, today, true)[0].kind,
        Kind::Budget
    );
    prefs.disabled = true;
    assert!(prefs.ranked(&report.findings, today, false).is_empty());
}

#[test]
fn incomplete_days_do_not_create_alerts_and_pairs_require_matching_evidence() {
    let mut data = snapshot();
    assert!(snapshot().analyze().findings.is_empty());
    let mut entries = Vec::new();
    for i in (0..=35).rev() {
        let day = data.today.plus_days(-i);
        let mut meal = three_meals();
        meal.total.kcal = if i == 0 {
            9000.
        } else if i <= 7 {
            2200.
        } else {
            1600.
        };
        Arc::make_mut(&mut data.meals).insert(day, meal);
        entries.push(spend(
            day,
            if i <= 7 { "food delivery" } else { "Cafe" },
            500,
        ));
        Arc::make_mut(&mut data.wearable).insert(
            day,
            WearableDay {
                day: day.to_string(),
                steps: Some(if i % 2 == 0 { 9000 } else { 4000 }),
                sleep_seconds: Some(if i % 2 == 1 { 8 * 3600 } else { 7 * 3600 }),
                ..Default::default()
            },
        );
    }
    data.entries = Arc::new(entries);
    let today = data.today;
    let result = data.analyze();
    let get = |kind| result.findings.iter().find(|f| f.kind == kind).unwrap();
    assert_eq!(
        get(Kind::Energy).title,
        "Energy intake · 1600 kcal → 2200 kcal"
    );
    assert!(
        !result.findings.iter().any(|f| f.kind == Kind::Delivery),
        "merchant words are not a delivery flag"
    );
    assert_eq!(get(Kind::Weekend).evidence.len(), 35);
    assert!(
        !Options::default()
            .ranked(&result.findings, today, true)
            .iter()
            .any(|f| f.kind == Kind::Weekend)
    );

    let activity = get(Kind::ActivitySleep);
    assert_eq!(activity.evidence.len(), 34);
    assert!(activity.detail.contains("420 min / 480 min"));
    assert!(
        !get(Kind::Sleep).notice,
        "alternating nights are within the usual variation"
    );
    assert!(
        !result
            .findings
            .iter()
            .any(|f| matches!(f.kind, Kind::Gap | Kind::Weight))
    );
    let mut sparse = snapshot();
    let last = sparse.today.plus_days(-1);
    Arc::make_mut(&mut sparse.wearable).insert(
        last,
        WearableDay {
            day: last.to_string(),
            steps: Some(20),
            ..Default::default()
        },
    );
    assert!(sparse.analyze().findings.is_empty());
}

#[test]
fn a_single_spike_stays_in_the_report_and_follow_up_respects_its_window() {
    let mut data = snapshot();
    let today = data.today;
    for i in 1..=35 {
        let day = today.plus_days(-i);
        let mut meal = three_meals();
        meal.total.kcal = if i == 1 { 6000. } else { 1600. };
        Arc::make_mut(&mut data.meals).insert(day, meal);
    }
    let report = data.analyze();
    let mut options = Options::default();
    assert_eq!(
        options.ranked(&report.findings, today, false)[0].kind,
        Kind::Energy
    );
    assert!(options.ranked(&report.findings, today, true).is_empty());
    let mut findings = report.findings;
    findings[0].notice = true;
    options.respond(Kind::Energy, Feedback::FollowUp, today);
    assert!(
        options
            .ranked(&findings, today.plus_days(6), true)
            .is_empty()
    );
    assert!(options.rules[&Kind::Energy].due(today.plus_days(7)));
    assert!(!options.rules[&Kind::Energy].due(today.plus_days(14)));
    options.respond(Kind::Energy, Feedback::Rate(Rating::Handled), today);
    assert!(
        options
            .ranked(&findings, today.plus_days(2), true)
            .is_empty()
    );
    assert_eq!(options.ranked(&findings, today.plus_days(3), true).len(), 1);
    options.respond(Kind::Energy, Feedback::Reset, today);
    assert!(options.rules.is_empty());
}

#[test]
fn changed_recurring_amount_requires_a_contiguous_pattern() {
    let mut data = snapshot();
    let day = data.today;
    data.entries = Arc::new(vec![
        spend(day.plus_days(-60), "Service", 1990),
        spend(day.plus_days(-30), "Service", 1990),
        spend(day, "Service", 2290),
    ]);
    let result = data.analyze();
    let item = result
        .findings
        .iter()
        .find(|f| f.kind == Kind::ChargeChange)
        .unwrap();
    assert_eq!(item.evidence.len(), 3);
    let mut data = snapshot();
    data.entries = Arc::new(vec![
        spend(day.plus_days(-60), "Service", 1990),
        spend(day.plus_days(-3), "Service", 1990),
        spend(day, "Service", 2290),
    ]);
    assert!(
        data.analyze()
            .findings
            .iter()
            .all(|f| f.kind != Kind::ChargeChange)
    );
}

#[test]
fn a_single_wallet_decline_gets_one_explanation_and_no_zero_components() {
    let day = snapshot().today;
    let cash = Account::new(AccountKind::Assets, "Cash").unwrap();
    let opening = journal::opening(
        Entry {
            id: "opening".into(),
            at: day.plus_days(-10).0.at(7, 0, 0, 0),
            payee: "Opening".into(),
            note: String::new(),
            source: Source::Manual,
        },
        &cash,
        100000,
    )
    .unwrap();
    let result = AssetSnapshot {
        today: day,
        zh: false,
        book: Default::default(),
        rates: Default::default(),
        entries: Arc::new(vec![opening, spend(day, "Lunch", 2400)]),
    }
    .analyze();
    assert!(!result.findings.iter().any(|f| f.kind == Kind::Balance));
    let net = result
        .findings
        .iter()
        .find(|f| f.kind == Kind::Worth)
        .unwrap();
    assert!(net.basis.contains("Net savings"));
    assert!(!net.basis.contains("FX"));
}

#[test]
fn ignoring_a_closed_day_suppresses_that_revision_on_the_day_it_is_shown() {
    let mut opts = Options::default();
    let day = snapshot().today;
    let yesterday = day.plus_days(-1);
    let item = Finding {
        kind: Kind::Goal,
        notice: true,
        title: "Protein".into(),
        detail: String::new(),
        basis: String::new(),
        evidence: vec![],
        target: Target::Goal {
            id: "goal-protein".into(),
            revision: 1,
            from: yesterday,
            through: yesterday,
        },
    };
    opts.defer(&item, day, 10, true);
    assert!(opts.quiet[&item.key()].active(day, 11));
    assert!(!opts.quiet[&item.key()].active(day.plus_days(1), 11));
}
