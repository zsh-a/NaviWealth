use super::*;
use crate::{Command, Effect, Inputs, Interaction, Permission, Query, QueryKind, Slot};
use serde_json::{Value, json};

pub(crate) fn manifest() -> Manifest {
    Manifest::parse(r#"{"id":"review-test","name":"Review","version":"1.0.0","api":"4","slots":["extension-page"],"page_tab":"review","permissions":["read-review"],"inputs":{"review":{"max_back":120,"sections":["finance","health","events","notes"]}}}"#).unwrap()
}

fn summary() -> ReviewSummary {
    let recovery = json!({"measured_days":0,"sleep_seconds":null,"sleep_score":null,"resting_hr":null,"hrv_ms":null,"body_battery_high":null,"steps":null,"stress_avg":null,"burned_kcal":null,"burned_days":0});
    let previous = json!({"three_meal_days":0,"logged_average":null,"logged_days":0,"three_meal_average":null,"weight_days":0,"weight_change_kg":null,"recovery":recovery});
    let current = json!({"three_meal_days":1,"logged_average":{"kcal":340.0,"protein_g":15.0,"carbs_g":30.0,"fat_g":17.0},"logged_days":1,"three_meal_average":{"kcal":340.0,"protein_g":15.0,"carbs_g":30.0,"fat_g":17.0},"weight_days":1,"weight_change_kg":-0.2,"recovery":recovery});
    let daily: Vec<_> = (1..=5).map(|day| json!({"day":format!("2026-12-{day:02}"),"three_meals":day==5,"kcal":if day==5 {json!(340)} else {Value::Null},"weight_kg": if day==5 {json!(65.0)} else {Value::Null}})).collect();
    let spending = json!({"current_minor":"100","current_records":1,"previous_minor":"0","previous_records":0,"change_label":null,"category_count":1,"categories":[{"current_present":true,"previous_present":false,"name":"Meals","account":"支出:餐饮","current_minor":"100","previous_minor":"0"}]});
    let income = json!({"current_minor":"1000","current_records":1,"previous_minor":"0","previous_records":0,"change_label":null,"category_count":0,"categories":[]});
    serde_json::from_value(json!({
        "dining":null,
        "selection":{"period":"month","back":0,"currency":"CNY"},
        "current":{"from":"2026-12-01","to":"2026-12-05"},
        "previous":{"from":"2026-11-01","to":"2026-11-05"},
        "previous_full":{"from":"2026-11-01","to":"2026-11-30"},
        "finance":{"spending":spending,"drivers":{"current":{"purchases":1,"routine_minor":"100","fixed_minor":"0","one_off_minor":"0","refunds_minor":"0"},"previous":{"purchases":0,"routine_minor":"0","fixed_minor":"0","one_off_minor":"0","refunds_minor":"0"},"new_merchants":0,"new_merchant_minor":"0","leading":null},"spending_daily":[],"income":income,"budget_minor":"300000","cash_flow":{"status":"empty"},"net_worth":{"status":"complete","start_minor":"9007199254740993","end_minor":"9007199254741893","change_minor":"900","change_label":"<0.1% more","contributions":{"income_minor":"1000","spending_minor":"-100","investment_minor":"0","openings_minor":"0","adjustments_minor":"0","exchange_minor":"0"}}},
        "health":{"current":current,"previous":previous,"daily":daily,"garmin_connected":false,"garmin_covered":false,"goal_kcal":null},
        "events":{"total":1,"items":[{"owner":"tracker","owner_name":"Tracker","name":"Walk","kind":"walk","unit":"times","current":"1","previous":"0","daily":["0","0","0","0","1"]}]},
        "notes":{"items":[{"day":"2026-12-05","text":"Good day"}]}
    })).unwrap()
}

/// Maximal cardinalities and text sizes, including notes whose permitted
/// native controls expand to six bytes in JSON. Large event values remain
/// individually and collectively representable.
pub(crate) fn large_summary() -> ReviewSummary {
    let mut summary = summary();
    summary.current.to = "2026-12-31".into();
    summary.previous.to = "2026-11-30".into();
    let finance = summary.finance.as_mut().unwrap();
    for flow in [&mut finance.spending, &mut finance.income] {
        flow.current_minor = i128::MIN.to_string();
        flow.previous_minor = i128::MIN.to_string();
        flow.category_count = 12;
        flow.categories = (0..12)
            .map(|index| ReviewCategory {
                current_present: true,
                previous_present: true,
                name: "🌿".repeat(160),
                account: format!("{}{:02}", "🌿".repeat(254), index),
                current_minor: i128::MIN.to_string(),
                previous_minor: i128::MIN.to_string(),
            })
            .collect();
    }
    // Widen the spending projection together with its exact signed decomposition.
    finance.spending.current_minor = i128::MAX.to_string();
    finance.spending.previous_minor = i128::MAX.to_string();
    finance.drivers.current.routine_minor = i128::MAX.to_string();
    finance.spending.previous_records = 1;
    finance.spending.change_label = Some("🌿".repeat(80));
    finance.income.previous_records = 1;
    finance.income.previous_minor = i128::MAX.to_string();
    finance.income.change_label = Some("🌿".repeat(80));
    if let ReviewNetWorth::Complete { change_label, .. } = &mut finance.net_worth {
        *change_label = Some("🌿".repeat(80));
    }
    finance.drivers.previous = finance.drivers.current.clone();
    let bucket = ReviewCashBucket {
        label: "🌿".repeat(160),
        minor: "1".into(),
        count: 1,
    };
    finance.cash_flow = Some(ReviewCashFlow::Complete {
        total_minor: "5".into(),
        source_minor: "5".into(),
        buys_minor: "1".into(),
        kept_minor: "0".into(),
        drawn_minor: "0".into(),
        source_count: 5,
        use_count: 4,
        sources: vec![bucket.clone(); 5],
        uses: vec![bucket; 4],
    });
    let health = summary.health.as_mut().unwrap();
    health.daily.extend((6..=31).map(|day| ReviewDay {
        three_meals: false,
        day: format!("2026-12-{day:02}"),
        kcal: None,
        weight_kg: None,
    }));
    summary.events = Some(ReviewEvents {
        total: 24,
        items: (0..24)
            .map(|index| ReviewEvent {
                owner: "a".repeat(40),
                owner_name: "🌿".repeat(80),
                name: "🌿".repeat(40),
                kind: format!("{}{:02}", "a".repeat(30), index),
                unit: "🌿".repeat(160),
                current: "3100000000000000000".into(),
                previous: i64::MAX.to_string(),
                daily: vec!["100000000000000000".into(); 31],
            })
            .collect(),
    });
    // The final visible character ensures trim() does not erase the note.
    // The control itself is permitted by the existing native note contract.
    summary.notes = Some(ReviewNotes {
        items: (1..=31)
            .map(|day| ReviewNote {
                day: format!("2026-12-{day:02}"),
                text: format!("{}a", "\u{1}".repeat(279)),
            })
            .collect(),
    });
    summary
}

#[test]
fn full_review_projection_fits_only_its_dedicated_result_bound() {
    let manifest = manifest();
    let summary = large_summary();
    let value = serde_json::to_value(&summary).unwrap();
    let bytes = serde_json::to_vec(&value).unwrap().len();
    assert!(
        bytes > 128 * 1024 && bytes <= MAX_REVIEW_RESULT_BYTES,
        "{bytes}"
    );
    summary.check(&manifest, "2026-12-31").unwrap();
    let event = Interaction::QueryResult {
        id: "review".into(),
        query: QueryKind::ReviewSummary,
        value: value.clone(),
    };
    let inputs = Inputs {
        today: "2026-12-31".into(),
        scope: Scope::Page,
        ..Default::default()
    };
    event
        .check(
            &manifest,
            &[Permission::ReadReview],
            &inputs,
            Slot::ExtensionPage,
        )
        .unwrap();
    let mut finance_manifest = manifest;
    finance_manifest.permissions.push(Permission::ReadFinance);
    finance_manifest.inputs.transactions_days = Some(10);
    let other = Interaction::QueryResult {
        id: "spend".into(),
        query: QueryKind::Spending,
        value,
    };
    assert!(
        other
            .check(
                &finance_manifest,
                &[Permission::ReadFinance],
                &inputs,
                Slot::ExtensionPage
            )
            .is_err()
    );
}

fn reading_manifest() -> Manifest {
    let mut manifest = manifest();
    manifest.inputs.review.as_mut().unwrap().reading_details = true;
    manifest
}

fn reading_detail(status: ReviewReadingStatus) -> ReviewReadingDetail {
    let mut summary = summary();
    if !matches!(status, ReviewReadingStatus::InProgress) {
        summary.selection.back = 1;
        summary.current = summary.previous_full;
        summary.previous = ReviewSpan {
            from: "2026-10-01".into(),
            to: "2026-10-31".into(),
        };
        summary.previous_full = summary.previous.clone();
    }
    ReviewReadingDetail {
        selection: summary.selection,
        current: summary.current,
        previous: summary.previous,
        previous_full: summary.previous_full,
        status,
    }
}

#[test]
fn reading_status_and_rows_are_bounded_and_exact() {
    let manifest = reading_manifest();
    let detail = reading_detail(ReviewReadingStatus::Done {
        stale: false,
        generated_on: "2026-12-01".into(),
        by: "Model".into(),
        page: Page {
            offset: 0,
            limit: 16,
            total: 4,
            items: vec![
                ReviewReadingRow::Text {
                    role: ReviewReadingTextRole::Body,
                    text: "A review\n".into(),
                },
                ReviewReadingRow::Fact {
                    id: "ext:tracker.event-count".into(),
                    label: "A count".into(),
                    value: "2 days".into(),
                },
                ReviewReadingRow::Text {
                    role: ReviewReadingTextRole::Note,
                    text: " ".into(),
                },
                ReviewReadingRow::FollowUp {
                    kind: ReviewReadingFollowUp::Question,
                    index: 2,
                    question: "What changed?".into(),
                },
            ],
        },
    });
    assert!(detail.check(&manifest, "2026-12-05").is_ok());
    let wire = serde_json::to_value(&detail).unwrap();
    for (pointer, bad) in [
        ("/status/by", json!("界".repeat(201))),
        ("/status/generated_on", json!("2026-11-31")),
        ("/status/page/total", json!(5)),
        ("/status/page/items/0/text", json!("")),
        ("/status/page/items/0/text", json!("界".repeat(161))),
        ("/status/page/items/1/id", json!("")),
        ("/status/page/items/1/id", json!("a".repeat(129))),
        ("/status/page/items/1/id", json!("a\n")),
        ("/status/page/items/1/label", json!("界".repeat(401))),
        ("/status/page/items/1/value", json!("bad\0control")),
        ("/status/page/items/3/index", json!(3)),
        ("/status/page/items/3/question", json!(" ")),
        ("/previous/to", json!("2026-11-06")),
    ] {
        let mut changed = wire.clone();
        *changed.pointer_mut(pointer).unwrap() = bad;
        assert!(
            serde_json::from_value::<ReviewReadingDetail>(changed)
                .unwrap()
                .check(&manifest, "2026-12-05")
                .is_err(),
            "{pointer}"
        );
    }
    for status in [
        ReviewReadingStatus::Idle,
        ReviewReadingStatus::Running,
        ReviewReadingStatus::Preparing,
        ReviewReadingStatus::Empty,
        ReviewReadingStatus::InProgress,
    ] {
        assert!(
            reading_detail(status)
                .check(&manifest, "2026-12-05")
                .is_ok()
        );
    }
    assert!(
        reading_detail(ReviewReadingStatus::Failed {
            title: "Unavailable".into(),
            detail: "Reason\nTry again".into(),
            code: "MODEL-NONE".into(),
            setup: true
        })
        .check(&manifest, "2026-12-05")
        .is_ok()
    );
    assert!(
        reading_detail(ReviewReadingStatus::Failed {
            title: "Unavailable".into(),
            detail: "x".repeat(801),
            code: "MODEL-NONE".into(),
            setup: true
        })
        .check(&manifest, "2026-12-05")
        .is_err()
    );
    let mut duplicate = detail;
    if let ReviewReadingStatus::Done { page, .. } = &mut duplicate.status {
        page.items.push(page.items[3].clone());
        page.total += 1;
    }
    assert!(duplicate.check(&manifest, "2026-12-05").is_err());
}

#[test]
fn reading_largest_fact_page_stays_under_ordinary_query_cap() {
    let manifest = reading_manifest();
    let row = ReviewReadingRow::Fact {
        id: "🌿".repeat(128),
        label: "🌿".repeat(400),
        value: "🌿".repeat(400),
    };
    let detail = reading_detail(ReviewReadingStatus::Done {
        stale: false,
        generated_on: "2026-12-01".into(),
        by: "🌿".repeat(200),
        page: Page {
            offset: 0,
            limit: 16,
            total: 16,
            items: vec![row; 16],
        },
    });
    assert!(detail.check(&manifest, "2026-12-05").is_ok());
    let value = serde_json::to_value(detail).unwrap();
    assert!(serde_json::to_vec(&value).unwrap().len() <= 64 * 1024);
    let event = Interaction::QueryResult {
        id: "read".into(),
        query: QueryKind::ReviewReading,
        value,
    };
    let inputs = Inputs {
        today: "2026-12-05".into(),
        scope: Scope::Page,
        ..Default::default()
    };
    event
        .check(
            &manifest,
            &[Permission::ReadReview],
            &inputs,
            Slot::ExtensionPage,
        )
        .unwrap();
}

#[test]
fn reading_and_notes_require_owner_actions_exact_grants_and_period() {
    let ordinary = manifest();
    let manifest = reading_manifest();
    let grants = [Permission::ReadReview];
    let selection = summary().selection;
    let inputs = Inputs {
        today: "2026-12-05".into(),
        scope: Scope::Tab {
            tab: PageTab::Review,
        },
        ..Default::default()
    };
    let query = Effect::Query {
        id: "read".into(),
        query: Query::ReviewReading {
            selection,
            page: PageRequest {
                offset: 0,
                limit: 16,
            },
        },
    };
    assert!(
        query
            .check_context(&manifest, &grants, &inputs, None)
            .is_ok()
    );
    assert!(
        query
            .check_context(&ordinary, &grants, &inputs, None)
            .is_err()
    );
    assert!(query.check_context(&manifest, &[], &inputs, None).is_err());
    let mut missing_health = manifest.clone();
    missing_health
        .inputs
        .review
        .as_mut()
        .unwrap()
        .sections
        .retain(|section| *section != ReviewSection::Health);
    assert!(missing_health.check().is_err());
    let action = Interaction::Action {
        id: "open".into(),
        payload: None,
    };
    let reading = |selection, target| Effect::Command {
        command: Command::ReviewReading { selection, target },
    };
    for period in [ReviewPeriod::Week, ReviewPeriod::Month] {
        let active = ReviewSelection {
            period,
            ..selection
        };
        assert!(
            reading(active, ReviewReadingTarget::Generate)
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_err()
        );
        assert!(
            reading(
                active,
                ReviewReadingTarget::Ask {
                    question: "What changed?".into()
                }
            )
            .check_context(&manifest, &grants, &inputs, Some(&action))
            .is_ok()
        );
    }
    let command = |target| {
        reading(
            ReviewSelection {
                back: 1,
                ..selection
            },
            target,
        )
    };
    for target in [
        ReviewReadingTarget::Generate,
        ReviewReadingTarget::Stop,
        ReviewReadingTarget::Fact {
            id: "native.fact".into(),
        },
        ReviewReadingTarget::FollowUp {
            kind: ReviewReadingFollowUp::Highlight,
            index: 0,
        },
        ReviewReadingTarget::Ask {
            question: "What changed?".into(),
        },
        ReviewReadingTarget::ModelSettings,
    ] {
        let effect = command(target);
        assert!(
            effect
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_ok()
        );
        assert!(
            effect
                .check_context(&ordinary, &grants, &inputs, Some(&action))
                .is_err()
        );
        assert!(
            effect
                .check_context(&manifest, &grants, &inputs, None)
                .is_err()
        );
        assert!(
            effect
                .check_context(&manifest, &[], &inputs, Some(&action))
                .is_err()
        );
        let wrong = Inputs {
            scope: Scope::Tab {
                tab: PageTab::Assets,
            },
            ..inputs.clone()
        };
        assert!(
            effect
                .check_context(&manifest, &grants, &wrong, Some(&action))
                .is_err()
        );
    }
    for question in ["", " ask", "ask ", "x\0y", &"界".repeat(401)] {
        assert!(
            command(ReviewReadingTarget::Ask {
                question: question.into()
            })
            .check_context(&manifest, &grants, &inputs, Some(&action))
            .is_err()
        );
    }
    let mut no_notes = manifest.clone();
    no_notes
        .inputs
        .review
        .as_mut()
        .unwrap()
        .sections
        .retain(|section| *section != ReviewSection::Notes);
    assert!(no_notes.check().is_ok());
    for prefix in ["记一下：", "记一下:", "记下：", "Note:", "note:"] {
        let question = format!("{prefix} hello");
        assert_eq!(review_note_text(&question), Some("hello"));
        let note = command(ReviewReadingTarget::Ask { question });
        assert!(
            note.check_context(&manifest, &grants, &inputs, Some(&action))
                .is_ok()
        );
        assert!(
            note.check_context(&no_notes, &grants, &inputs, Some(&action))
                .is_err()
        );
        assert!(review_note_text(prefix).is_none());
        let ordinary_question = command(ReviewReadingTarget::Ask {
            question: prefix.into(),
        });
        assert!(
            ordinary_question
                .check_context(&no_notes, &grants, &inputs, Some(&action))
                .is_ok()
        );
    }
    assert!(review_note_text("NOTE: example").is_none());
    assert!(
        command(ReviewReadingTarget::Ask {
            question: "界".repeat(400)
        })
        .check_context(&manifest, &grants, &inputs, Some(&action))
        .is_ok()
    );
    let note = |day: &str| Effect::Command {
        command: Command::OpenReviewNote {
            selection,
            day: day.into(),
        },
    };
    assert!(
        note("2026-12-05")
            .check_context(&ordinary, &grants, &inputs, Some(&action))
            .is_ok()
    );
    assert!(
        note("2026-12-05")
            .check_context(&no_notes, &grants, &inputs, Some(&action))
            .is_err()
    );
    assert!(
        note("2026-12-06")
            .check_context(&manifest, &grants, &inputs, Some(&action))
            .is_err()
    );
    assert!(
        note("2026-12-05")
            .check_context(&manifest, &grants, &inputs, None)
            .is_err()
    );
}

pub(crate) fn event_manifest() -> Manifest {
    let mut manifest = manifest();
    let spec = manifest.inputs.review.as_mut().unwrap();
    spec.event_details = true;
    spec.event_associations = true;
    manifest
}

fn event_reference() -> ReviewEventRef {
    ReviewEventRef {
        owner: "tracker".into(),
        kind: "walk".into(),
    }
}

fn event_detail(detail: ReviewEventDetailValue) -> ReviewEventDetail {
    let summary = summary();
    ReviewEventDetail {
        selection: summary.selection,
        current: summary.current,
        previous: summary.previous,
        previous_full: summary.previous_full,
        detail,
    }
}

fn kind_row() -> ReviewEventKindRow {
    ReviewEventKindRow {
        event: summary().events.unwrap().items.remove(0),
        value: ValueSpec::Occurrence,
        pinned: true,
        archived: false,
    }
}

fn event_record() -> ReviewEventRecord {
    ReviewEventRecord {
        id: "a".repeat(32),
        day: "2026-12-05".into(),
        time: "13:00:00".into(),
        owner_name: "Original provider".into(),
        name: "Original label".into(),
        value: EventValue::Occurrence,
    }
}

#[test]
fn review_event_kind_rows_preserve_exact_counts_and_defs() {
    let manifest = event_manifest();
    let mut detail = event_detail(ReviewEventDetailValue::Kinds {
        page: Page {
            offset: 0,
            limit: 16,
            total: 1,
            items: vec![kind_row()],
        },
    });
    assert!(detail.check(&manifest, "2026-12-05").is_ok());
    let wire = serde_json::to_value(&detail).unwrap();
    for (pointer, bad) in [
        ("/detail/page/items/0/archived", json!(true)),
        ("/detail/page/items/0/event/current", json!("2")),
        (
            "/detail/page/items/0/event/daily",
            json!(["0", "0", "0", "1"]),
        ),
        ("/detail/page/items/0/event/owner", json!("../other")),
        (
            "/detail/page/items/0/value",
            json!({"type":"quantity","unit":"wrong","step":5}),
        ),
        (
            "/detail/page/items/0/value",
            json!({"type":"duration","step_minutes":0}),
        ),
    ] {
        let mut changed = wire.clone();
        *changed.pointer_mut(pointer).unwrap() = bad;
        assert!(
            serde_json::from_value::<ReviewEventDetail>(changed)
                .unwrap()
                .check(&manifest, "2026-12-05")
                .is_err(),
            "{pointer}"
        );
    }
    if let ReviewEventDetailValue::Kinds { page } = &mut detail.detail {
        page.total = 2;
        page.items.push(kind_row());
    }
    assert!(detail.check(&manifest, "2026-12-05").is_err());

    let mut weekly = kind_row();
    weekly.event.daily = vec!["0".into(); 7];
    weekly.event.daily[6] = "1".into();
    weekly.event.previous = "7".into();
    assert!(weekly.check(7).is_ok());
    // Two occurrences on the same day remain two in every period.
    weekly.event.daily[6] = "2".into();
    weekly.event.current = "2".into();
    assert!(weekly.check(7).is_ok());
    weekly.value = ValueSpec::Quantity {
        unit: "ml".into(),
        step: 2,
    };
    weekly.event.unit = "ml".into();
    weekly.event.previous = "4".into();
    assert!(weekly.check(7).is_ok());
    weekly.event.previous = "3".into();
    assert!(weekly.check(7).is_ok());
}

#[test]
fn review_event_record_page_requires_original_provenance_exact_day_and_value() {
    let manifest = event_manifest();
    let detail = event_detail(ReviewEventDetailValue::Records {
        event: event_reference(),
        day: Some("2026-12-05".into()),
        owner_name: "Tracker".into(),
        name: "Walk".into(),
        value: ValueSpec::Occurrence,
        page: Page {
            offset: 0,
            limit: 16,
            total: 1,
            items: vec![event_record()],
        },
    });
    assert!(detail.check(&manifest, "2026-12-05").is_ok());
    let wire = serde_json::to_value(&detail).unwrap();
    for (pointer, bad) in [
        ("/detail/day", json!("2026-12-04")),
        ("/detail/page/items/0/day", json!("2026-12-06")),
        ("/detail/page/items/0/day", json!("2026-12-04")),
        ("/detail/page/items/0/id", json!("A".repeat(32))),
        ("/detail/page/items/0/time", json!("13:00")),
        ("/detail/page/items/0/time", json!("25:00:00")),
        ("/detail/page/items/0/name", json!("")),
        (
            "/detail/page/items/0/value",
            json!({"type":"quantity","value":1}),
        ),
    ] {
        let mut changed = wire.clone();
        *changed.pointer_mut(pointer).unwrap() = bad;
        assert!(
            serde_json::from_value::<ReviewEventDetail>(changed)
                .unwrap()
                .check(&manifest, "2026-12-05")
                .is_err(),
            "{pointer}"
        );
    }
    let mut duplicate = detail.clone();
    if let ReviewEventDetailValue::Records { page, .. } = &mut duplicate.detail {
        page.total = 2;
        page.items.push(event_record());
    }
    assert!(duplicate.check(&manifest, "2026-12-05").is_err());
    let mut missing = wire;
    missing["detail"].as_object_mut().unwrap().remove("day");
    assert!(serde_json::from_value::<ReviewEventDetail>(missing).is_err());
    assert!(
        serde_json::from_value::<ReviewEventQuery>(
            json!({"type":"records","event":event_reference(),"page":{"offset":0,"limit":16}})
        )
        .is_err()
    );
}

#[test]
fn review_sleep_association_checks_measured_groups_and_explicit_health_grant() {
    let manifest = event_manifest();
    let detail = event_detail(ReviewEventDetailValue::SleepAssociation {
        event: event_reference(),
        owner_name: "Tracker".into(),
        name: "Walk".into(),
        observation: ReviewSleepAssociation::Complete {
            logged_days: 2,
            other_days: 2,
            logged_minutes: 0,
            other_minutes: 480,
        },
    });
    assert!(detail.check(&manifest, "2026-12-05").is_ok());
    let mut no_association = manifest.clone();
    no_association
        .inputs
        .review
        .as_mut()
        .unwrap()
        .event_associations = false;
    assert!(detail.check(&no_association, "2026-12-05").is_err());
    for obs in [
        ReviewSleepAssociation::Complete {
            logged_days: 1,
            other_days: 2,
            logged_minutes: 400,
            other_minutes: 420,
        },
        ReviewSleepAssociation::Complete {
            logged_days: 3,
            other_days: 3,
            logged_minutes: 400,
            other_minutes: 420,
        },
        ReviewSleepAssociation::Insufficient {
            logged_days: 2,
            other_days: 2,
        },
        ReviewSleepAssociation::Insufficient {
            logged_days: u32::MAX,
            other_days: u32::MAX,
        },
    ] {
        assert!(obs.check(5).is_err());
    }
    assert!(
        ReviewSleepAssociation::Complete {
            logged_days: 2,
            other_days: 2,
            logged_minutes: 71_582_788,
            other_minutes: 0
        }
        .check(5)
        .is_ok()
    );
    assert!(
        ReviewSleepAssociation::Complete {
            logged_days: 2,
            other_days: 2,
            logged_minutes: 71_582_789,
            other_minutes: 0
        }
        .check(5)
        .is_err()
    );
    assert!(
        ReviewSleepAssociation::Insufficient {
            logged_days: 1,
            other_days: 4
        }
        .check(5)
        .is_ok()
    );
    let mut missing_health = manifest.clone();
    missing_health.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Events];
    assert!(missing_health.check().is_err());
    missing_health
        .inputs
        .review
        .as_mut()
        .unwrap()
        .event_associations = false;
    assert!(missing_health.check().is_ok());
}

#[test]
fn event_queries_and_open_commands_need_exact_period_scope_and_grants() {
    let ordinary = manifest();
    let manifest = event_manifest();
    let grants = [Permission::ReadReview];
    let selection = summary().selection;
    let inputs = Inputs {
        today: "2026-12-05".into(),
        scope: Scope::Tab {
            tab: PageTab::Review,
        },
        ..Default::default()
    };
    let check = |detail: ReviewEventQuery| {
        let effect = Effect::Query {
            id: "detail".into(),
            query: Query::ReviewEventDetail { selection, detail },
        };
        assert!(
            effect
                .check_context(&manifest, &grants, &inputs, None)
                .is_ok()
        );
        assert!(
            effect
                .check_context(&ordinary, &grants, &inputs, None)
                .is_err()
        );
        assert!(effect.check_context(&manifest, &[], &inputs, None).is_err());
        let wrong = Inputs {
            scope: Scope::Tab {
                tab: PageTab::Assets,
            },
            ..inputs.clone()
        };
        assert!(
            effect
                .check_context(&manifest, &grants, &wrong, None)
                .is_err()
        );
    };
    let page = PageRequest {
        offset: 0,
        limit: 16,
    };
    check(ReviewEventQuery::Kinds { page });
    check(ReviewEventQuery::Records {
        event: event_reference(),
        day: Some("2026-12-05".into()),
        page,
    });
    check(ReviewEventQuery::SleepAssociation {
        event: event_reference(),
    });
    let invalid = Effect::Query {
        id: "detail".into(),
        query: Query::ReviewEventDetail {
            selection,
            detail: ReviewEventQuery::Records {
                event: event_reference(),
                day: Some("2026-12-06".into()),
                page,
            },
        },
    };
    assert!(
        invalid
            .check_context(&manifest, &grants, &inputs, None)
            .is_err()
    );
    let command = Effect::Command {
        command: Command::OpenReviewEvent {
            selection,
            event: event_reference(),
            id: "a".repeat(32),
            day: "2026-12-05".into(),
        },
    };
    let action = Interaction::Action {
        id: "open".into(),
        payload: None,
    };
    assert!(
        command
            .check_context(&manifest, &grants, &inputs, Some(&action))
            .is_ok()
    );
    assert!(
        command
            .check_context(&ordinary, &grants, &inputs, Some(&action))
            .is_err()
    );
    assert!(
        command
            .check_context(&manifest, &[], &inputs, Some(&action))
            .is_err()
    );
    assert!(
        command
            .check_context(&manifest, &grants, &inputs, None)
            .is_err()
    );
    let wrong = Inputs {
        scope: Scope::Tab {
            tab: PageTab::Assets,
        },
        ..inputs
    };
    assert!(
        command
            .check_context(&manifest, &grants, &wrong, Some(&action))
            .is_err()
    );
}

fn body_manifest() -> Manifest {
    let mut manifest = manifest();
    manifest.inputs.review.as_mut().unwrap().health_details = true;
    manifest
}

fn body_detail(days: u8) -> ReviewBodyDetail {
    let summary = summary();
    let mut health = summary.health.unwrap();
    health.current.recovery.measured_days = 2;
    health.current.recovery.sleep_seconds = Some(24_000.0);
    health.current.recovery.burned_kcal = Some(1800.0);
    health.current.recovery.burned_days = 1;
    let end = civil(&summary.current.to).unwrap();
    let from = day_shift(end, 1 - i64::from(days)).unwrap();
    let points = (0..days)
        .map(|index| {
            let day = day_shift(from, i64::from(index)).unwrap();
            let kg = if day == end {
                Some(65.0)
            } else if day < civil(&summary.current.from).unwrap() && index % 6 == 0 {
                Some(65.5)
            } else {
                None
            };
            ReviewWeightPoint {
                day: day.to_string(),
                kg,
                trend_kg: (index == 0)
                    .then_some(65.5)
                    .or_else(|| (day == end).then_some(65.0)),
            }
        })
        .collect();
    ReviewBodyDetail {
        selection: summary.selection,
        current: summary.current,
        previous: summary.previous,
        previous_full: summary.previous_full,
        days,
        health,
        trend: ReviewWeightTrend {
            from: from.to_string(),
            to: end.to_string(),
            latest: Some(ReviewWeightReading {
                day: end.to_string(),
                kg: 65.0,
            }),
            goal_kg: Some(64.0),
            change_kg: Some(-0.5),
            goal_delta_kg: Some(1.0),
            points,
            fat: vec![
                ReviewFatReading {
                    day: from.to_string(),
                    algorithm: 0,
                    label: "Estimate".into(),
                    percent: 20.0,
                },
                ReviewFatReading {
                    day: end.to_string(),
                    algorithm: 0,
                    label: "Estimate".into(),
                    percent: 21.0,
                },
            ],
        },
        garmin: ReviewWearableDetail {
            previous_covered: false,
            sync_supported: true,
            state: ReviewWearableSync::Syncing {
                progress: Some(ReviewSyncProgress {
                    completed: 2,
                    total: 3,
                }),
            },
            current_counts: ReviewRecoveryCounts {
                sleep_seconds: 2,
                burned_kcal: 1,
                ..Default::default()
            },
            previous_counts: Default::default(),
        },
    }
}

#[test]
fn body_details_validate_trends_latest_goal_fat_and_recovery_counts() {
    let manifest = body_manifest();
    let good = body_detail(30);
    assert!(good.check(&manifest, "2026-12-05").is_ok());
    let wire = serde_json::to_value(&good).unwrap();
    for (pointer, invalid) in [
        ("/days", json!(31)),
        ("/trend/from", json!("2026-11-05")),
        ("/trend/latest", Value::Null),
        ("/trend/latest/kg", json!(64.9)),
        ("/trend/latest/day", json!("2026-12-04")),
        ("/trend/goal_kg", json!(401)),
        ("/trend/goal_delta_kg", json!(-1)),
        ("/trend/change_kg", json!(-0.3)),
        ("/trend/points/0/day", json!("2026-11-07")),
        ("/trend/points/29/kg", json!(64.9)),
        ("/trend/points/1/trend_kg", json!(0)),
        ("/trend/fat/0/algorithm", json!(90)),
        ("/trend/fat/0/label", json!("Other")),
        ("/trend/fat/0/day", json!("2026-11-05")),
        ("/trend/fat/0/percent", json!(60.1)),
        ("/garmin/current_counts/sleep_seconds", json!(3)),
        ("/garmin/current_counts/sleep_seconds", json!(0)),
        ("/garmin/current_counts/steps", json!(1)),
        ("/garmin/current_counts/burned_kcal", json!(2)),
        ("/garmin/state/progress/completed", json!(4)),
    ] {
        let mut value = wire.clone();
        *value.pointer_mut(pointer).unwrap() = invalid;
        let detail: ReviewBodyDetail = serde_json::from_value(value).unwrap();
        assert!(detail.check(&manifest, "2026-12-05").is_err(), "{pointer}");
    }
    let mut missing = wire;
    missing["trend"]["points"][0]
        .as_object_mut()
        .unwrap()
        .remove("kg");
    assert!(serde_json::from_value::<ReviewBodyDetail>(missing).is_err());
    let mut gap = good.clone();
    gap.trend.points[6].kg = None;
    assert!(gap.check(&manifest, "2026-12-05").is_err());
    gap.trend.change_kg = None;
    assert!(gap.check(&manifest, "2026-12-05").is_ok());
    let mut earlier = good;
    for point in &mut earlier.trend.points {
        point.kg = None;
        point.trend_kg = None;
    }
    earlier.trend.change_kg = None;
    earlier.trend.goal_delta_kg = None;
    earlier.trend.latest = Some(ReviewWeightReading {
        day: "2026-10-01".into(),
        kg: 66.0,
    });
    earlier.health.current.weight_days = 0;
    for day in &mut earlier.health.daily {
        day.weight_kg = None;
    }
    assert!(earlier.check(&manifest, "2026-12-05").is_ok());
    earlier.trend.latest.as_mut().unwrap().day = "2026-09-06".into();
    assert!(earlier.check(&manifest, "2026-12-05").is_err());
}

#[test]
fn body_detail_maximum_fat_labels_stay_under_normal_query_bound() {
    let manifest = body_manifest();
    let mut detail = body_detail(90);
    // A large legal response exercises the 90-day projection and all
    // 90 possible algorithm labels without a special byte allowance.
    detail.trend.change_kg = None;
    detail.trend.fat = detail
        .trend
        .points
        .iter()
        .enumerate()
        .map(|(index, point)| ReviewFatReading {
            day: point.day.clone(),
            algorithm: index as u8,
            label: "🌿".repeat(80),
            percent: 60.0,
        })
        .collect();
    assert!(detail.check(&manifest, "2026-12-05").is_ok());
    let value = serde_json::to_value(&detail).unwrap();
    assert!(serde_json::to_vec(&value).unwrap().len() < 64 * 1024);
    let event = Interaction::QueryResult {
        id: "body".into(),
        query: QueryKind::ReviewBodyDetail,
        value,
    };
    let inputs = Inputs {
        today: "2026-12-05".into(),
        scope: Scope::Page,
        ..Default::default()
    };
    event
        .check(
            &manifest,
            &[Permission::ReadReview],
            &inputs,
            Slot::ExtensionPage,
        )
        .unwrap();
}

#[test]
fn body_queries_and_actions_require_health_opt_in_and_bounded_range() {
    let ordinary = manifest();
    let manifest = body_manifest();
    let grants = [Permission::ReadReview];
    let selection = summary().selection;
    let inputs = Inputs {
        today: "2026-12-05".into(),
        scope: Scope::Tab {
            tab: PageTab::Review,
        },
        ..Default::default()
    };
    let query = |days| Effect::Query {
        id: "body".into(),
        query: Query::ReviewBodyDetail { selection, days },
    };
    for days in [30, 90] {
        assert!(
            query(days)
                .check_context(&manifest, &grants, &inputs, None)
                .is_ok()
        );
    }
    assert!(
        query(31)
            .check_context(&manifest, &grants, &inputs, None)
            .is_err()
    );
    assert!(
        query(30)
            .check_context(&ordinary, &grants, &inputs, None)
            .is_err()
    );
    assert!(
        query(30)
            .check_context(&manifest, &[], &inputs, None)
            .is_err()
    );
    let action = Interaction::Action {
        id: "open".into(),
        payload: None,
    };
    for target in [
        ReviewBodyTarget::CalorieGoal,
        ReviewBodyTarget::BodyProfile,
        ReviewBodyTarget::WeightDay {
            day: "2026-09-07".into(),
        },
    ] {
        let effect = Effect::Command {
            command: Command::OpenReviewBody { selection, target },
        };
        assert!(
            effect
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_ok()
        );
        assert!(
            effect
                .check_context(&manifest, &grants, &inputs, None)
                .is_err()
        );
        assert!(
            effect
                .check_context(&ordinary, &grants, &inputs, Some(&action))
                .is_err()
        );
        assert!(
            effect
                .check_context(&manifest, &[], &inputs, Some(&action))
                .is_err()
        );
        let wrong = Inputs {
            scope: Scope::Tab {
                tab: PageTab::Assets,
            },
            ..inputs.clone()
        };
        assert!(
            effect
                .check_context(&manifest, &grants, &wrong, Some(&action))
                .is_err()
        );
    }
    for day in ["2026-09-06", "2026-12-06", "2026-12-5"] {
        let effect = Effect::Command {
            command: Command::OpenReviewBody {
                selection,
                target: ReviewBodyTarget::WeightDay { day: day.into() },
            },
        };
        assert!(
            effect
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_err()
        );
    }
    let mut invalid = manifest.clone();
    invalid.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Finance];
    assert!(invalid.check().is_err());
}

fn detail_manifest() -> Manifest {
    let mut manifest = manifest();
    manifest.inputs.review.as_mut().unwrap().finance_details = true;
    manifest
}

fn finance_detail(kind: ReviewFinanceDetailKind, row: ReviewFinanceRow) -> ReviewFinanceDetail {
    let summary = summary();
    ReviewFinanceDetail {
        selection: summary.selection,
        current: summary.current,
        previous: summary.previous,
        previous_full: summary.previous_full,
        kind,
        status: ReviewFinanceDetailStatus::Complete,
        selected_spending: None,
        page: Page {
            offset: 0,
            limit: 16,
            total: 1,
            items: vec![row],
        },
    }
}

fn category_row() -> ReviewFinanceRow {
    ReviewFinanceRow::Category {
        account: "支出:餐饮".into(),
        name: "餐饮".into(),
        current_minor: "0".into(),
        previous_minor: "100".into(),
        current_present: true,
        previous_present: true,
    }
}

fn transaction_row(id: &str, currency: ReviewCurrency) -> ReviewFinanceRow {
    ReviewFinanceRow::Transaction {
        spending_type: None,
        new_merchant: false,
        id: id.into(),
        day: "2026-12-05".into(),
        title: "Salary".into(),
        minor: "9007199254740993".into(),
        currency,
    }
}

#[test]
fn selected_spending_preserves_currency_and_full_total_contract() {
    let manifest = detail_manifest();
    let mut value = finance_detail(
        ReviewFinanceDetailKind::SelectedSpendingRecords,
        transaction_row("food", ReviewCurrency::Cny),
    );
    assert!(value.check(&manifest, "2026-12-05").is_err());
    value.selected_spending = Some(ReviewSelectedSpending {
        category: Some("支出:餐饮".into()),
        name: Some("Dining".into()),
        total_minor: "9007199254740993".into(),
    });
    assert!(value.check(&manifest, "2026-12-05").is_ok());
    if let ReviewFinanceRow::Transaction { currency, .. } = &mut value.page.items[0] {
        *currency = ReviewCurrency::Usd;
    }
    assert!(value.check(&manifest, "2026-12-05").is_err());
    let mut value = serde_json::to_value(value).unwrap();
    value["page"]["items"][0]["currency"] = json!("CNY");
    value["selected_spending"]["total_minor"] = json!("0");
    assert!(
        serde_json::from_value::<ReviewFinanceDetail>(value.clone())
            .unwrap()
            .check(&manifest, "2026-12-05")
            .is_err()
    );
    value["selected_spending"]["total_minor"] = json!("01");
    assert!(
        serde_json::from_value::<ReviewFinanceDetail>(value)
            .unwrap()
            .check(&manifest, "2026-12-05")
            .is_err()
    );
    assert!(
        ReviewFinanceDetailKind::SelectedSpendingRecords
            .check_category(Some("支出:餐饮"))
            .is_ok()
    );
    assert!(
        ReviewFinanceDetailKind::SelectedSpendingRecords
            .check_category(Some(""))
            .is_err()
    );
    assert!(
        ReviewFinanceDetailKind::SpendingRecords
            .check_category(Some("支出:餐饮"))
            .is_err()
    );
}

#[test]
fn advanced_finance_pages_validate_exact_kind_dates_status_and_identities() {
    let manifest = detail_manifest();
    let good = finance_detail(ReviewFinanceDetailKind::SpendingCategories, category_row());
    assert!(good.check(&manifest, "2026-12-05").is_ok());
    let wire = serde_json::to_value(&good).unwrap();
    for (pointer, invalid) in [
        ("/kind", json!("investment")),
        ("/status", json!("no-records")),
        ("/page/total", json!(2)),
        ("/page/items/0/current_minor", json!("01")),
        ("/page/items/0/previous_present", json!(false)),
        ("/page/items/0/account", json!("")),
        ("/previous/to", json!("2026-11-06")),
    ] {
        let mut value = wire.clone();
        *value.pointer_mut(pointer).unwrap() = invalid;
        assert!(
            serde_json::from_value::<ReviewFinanceDetail>(value)
                .unwrap()
                .check(&manifest, "2026-12-05")
                .is_err(),
            "{pointer}"
        );
    }
    let mut duplicate = good.clone();
    duplicate.page.total = 2;
    duplicate.page.items.push(category_row());
    assert!(duplicate.check(&manifest, "2026-12-05").is_err());
    let mut zero_present = good;
    if let ReviewFinanceRow::Category {
        current_present,
        previous_present,
        previous_minor,
        ..
    } = &mut zero_present.page.items[0]
    {
        *current_present = false;
        *previous_present = false;
        *previous_minor = "0".into();
    }
    assert!(zero_present.check(&manifest, "2026-12-05").is_err());
    for row in [
        finance_detail(
            ReviewFinanceDetailKind::Investment,
            ReviewFinanceRow::Holding {
                id: None,
                name: "Other".into(),
                minor: "0".into(),
            },
        ),
        finance_detail(
            ReviewFinanceDetailKind::IncomeRecords,
            ReviewFinanceRow::Transaction {
                spending_type: None,
                new_merchant: false,
                id: "tx".into(),
                day: "2026-12-05".into(),
                title: "Salary".into(),
                minor: "0".into(),
                currency: ReviewCurrency::Cny,
            },
        ),
        finance_detail(
            ReviewFinanceDetailKind::Adjustments,
            ReviewFinanceRow::Transaction {
                spending_type: None,
                new_merchant: false,
                id: "tx".into(),
                day: "2026-12-05".into(),
                title: "Correction".into(),
                minor: "0".into(),
                currency: ReviewCurrency::Cny,
            },
        ),
    ] {
        assert!(row.check(&manifest, "2026-12-05").is_err());
    }
    let mut empty = finance_detail(
        ReviewFinanceDetailKind::Investment,
        ReviewFinanceRow::Holding {
            id: None,
            name: "Other".into(),
            minor: "-10".into(),
        },
    );
    assert!(empty.check(&manifest, "2026-12-05").is_ok());
    empty.page.total = 0;
    empty.page.items.clear();
    empty.status = ReviewFinanceDetailStatus::MissingRates;
    assert!(empty.check(&manifest, "2026-12-05").is_ok());
    empty.kind = ReviewFinanceDetailKind::IncomeRecords;
    assert!(empty.check(&manifest, "2026-12-05").is_err());
    let mut txn = finance_detail(
        ReviewFinanceDetailKind::IncomeRecords,
        transaction_row("tx", ReviewCurrency::Cny),
    );
    txn.page.total = 2;
    txn.page
        .items
        .push(transaction_row("tx", ReviewCurrency::Usd));
    assert!(txn.check(&manifest, "2026-12-05").is_ok());
    txn.page.items[1] = transaction_row("tx", ReviewCurrency::Cny);
    assert!(txn.check(&manifest, "2026-12-05").is_err());
    txn.page.items.truncate(1);
    txn.page.total = 1;
    txn.kind = ReviewFinanceDetailKind::Openings;
    assert!(txn.check(&manifest, "2026-12-05").is_ok());
    txn.page.items[0] = transaction_row("tx", ReviewCurrency::Usd);
    assert!(txn.check(&manifest, "2026-12-05").is_err());
    txn.page.items[0] = transaction_row("tx", ReviewCurrency::Cny);
    if let ReviewFinanceRow::Transaction { day, .. } = &mut txn.page.items[0] {
        *day = "2026-12-06".into();
    }
    assert!(txn.check(&manifest, "2026-12-05").is_err());
    let mut holding = finance_detail(
        ReviewFinanceDetailKind::Investment,
        ReviewFinanceRow::Holding {
            id: Some("asset-id".into()),
            name: "Investment".into(),
            minor: "1".into(),
        },
    );
    holding.page.total = 2;
    holding.page.items.push(holding.page.items[0].clone());
    assert!(holding.check(&manifest, "2026-12-05").is_err());
    let mut wire = serde_json::to_value(&holding).unwrap();
    wire["page"]["items"][0]
        .as_object_mut()
        .unwrap()
        .remove("id");
    assert!(serde_json::from_value::<ReviewFinanceDetail>(wire).is_err());
}

#[test]
fn period_flows_and_income_rows_preserve_i128_while_cny_attribution_is_i64() {
    let manifest = detail_manifest();
    let mut summary = summary();
    let huge = i128::MAX.to_string();
    let flow = &mut summary.finance.as_mut().unwrap().income;
    flow.current_minor = huge.clone();
    flow.previous_minor = i128::MIN.to_string();
    assert!(summary.check(&manifest, "2026-12-05").is_ok());
    let mut category = finance_detail(ReviewFinanceDetailKind::IncomeCategories, category_row());
    if let ReviewFinanceRow::Category { current_minor, .. } = &mut category.page.items[0] {
        *current_minor = huge.clone();
    }
    assert!(category.check(&manifest, "2026-12-05").is_ok());
    let mut income = finance_detail(
        ReviewFinanceDetailKind::IncomeRecords,
        transaction_row("tx", ReviewCurrency::Cny),
    );
    if let ReviewFinanceRow::Transaction { minor, .. } = &mut income.page.items[0] {
        *minor = huge.clone();
    }
    assert!(income.check(&manifest, "2026-12-05").is_ok());
    income.kind = ReviewFinanceDetailKind::Adjustments;
    assert!(income.check(&manifest, "2026-12-05").is_err());
    for bad in [
        "170141183460469231731687303715884105728",
        "-170141183460469231731687303715884105729",
        "-0",
        "+1",
        "01",
        "1.0",
    ] {
        assert!(flow_amount(bad).is_err());
    }
}

#[test]
fn spending_records_are_complete_cross_currency_exact_and_prefer_native_money() {
    let manifest = detail_manifest();
    let mut detail = finance_detail(
        ReviewFinanceDetailKind::SpendingRecords,
        transaction_row("tx", ReviewCurrency::Usd),
    );
    if let ReviewFinanceRow::Transaction { minor, .. } = &mut detail.page.items[0] {
        *minor = i128::MIN.to_string();
    }
    detail
        .page
        .items
        .push(transaction_row("tx", ReviewCurrency::Hkd));
    detail.page.total = 2;
    assert!(detail.check(&manifest, "2026-12-05").is_ok());
    let action = Interaction::Action {
        id: "open".into(),
        payload: None,
    };
    let command = Effect::Command {
        command: Command::OpenReviewFinance {
            selection: detail.selection,
            target: ReviewFinanceTarget::Transaction {
                kind: detail.kind,
                id: "tx".into(),
                day: "2026-12-05".into(),
                currency: ReviewCurrency::Usd,
            },
        },
    };
    let inputs = Inputs {
        today: "2026-12-05".into(),
        scope: Scope::Page,
        ..Default::default()
    };
    assert!(
        command
            .check_context(&manifest, &[Permission::ReadReview], &inputs, Some(&action))
            .is_ok()
    );
    detail.page.total = 0;
    detail.page.items.clear();
    detail.status = ReviewFinanceDetailStatus::Unavailable;
    assert!(detail.check(&manifest, "2026-12-05").is_err());
}

#[test]
fn advanced_finance_queries_and_targets_need_specific_opt_in_scope_and_grant() {
    let ordinary = manifest();
    let manifest = detail_manifest();
    let grants = [Permission::ReadReview];
    let summary = summary();
    let selection = summary.selection;
    let inputs = Inputs {
        today: "2026-12-05".into(),
        scope: Scope::Tab {
            tab: PageTab::Review,
        },
        ..Default::default()
    };
    let query = Effect::Query {
        id: "detail".into(),
        query: Query::ReviewFinanceDetail {
            selection,
            kind: ReviewFinanceDetailKind::IncomeCategories,
            category: None,
            page: crate::PageRequest {
                offset: 0,
                limit: 16,
            },
        },
    };
    let event = Interaction::QueryResult {
        id: "detail".into(),
        query: QueryKind::ReviewFinanceDetail,
        value: serde_json::to_value(finance_detail(
            ReviewFinanceDetailKind::SpendingCategories,
            category_row(),
        ))
        .unwrap(),
    };
    assert!(
        query
            .check_context(&manifest, &grants, &inputs, None)
            .is_ok()
    );
    assert!(
        query
            .check_context(&ordinary, &grants, &inputs, None)
            .is_err()
    );
    assert!(query.check_context(&manifest, &[], &inputs, None).is_err());
    assert!(
        event
            .check(&manifest, &grants, &inputs, Slot::ExtensionPage)
            .is_ok()
    );
    assert!(
        event
            .check(&ordinary, &grants, &inputs, Slot::ExtensionPage)
            .is_err()
    );
    assert!(
        event
            .check(&manifest, &[], &inputs, Slot::ExtensionPage)
            .is_err()
    );
    let mut nonfinance = manifest.clone();
    nonfinance.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Notes];
    assert!(nonfinance.check().is_err());
    let action = Interaction::Action {
        id: "open".into(),
        payload: None,
    };
    let check = |target: ReviewFinanceTarget, selection: ReviewSelection, allowed: bool| {
        let effect = Effect::Command {
            command: Command::OpenReviewFinance { selection, target },
        };
        assert_eq!(
            effect
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_ok(),
            allowed
        );
        assert!(
            effect
                .check_context(&ordinary, &grants, &inputs, Some(&action))
                .is_err()
        );
        assert!(
            effect
                .check_context(&manifest, &[], &inputs, Some(&action))
                .is_err()
        );
        assert!(
            effect
                .check_context(&manifest, &grants, &inputs, None)
                .is_err()
        );
        let wrongscope = Inputs {
            scope: Scope::Tab {
                tab: PageTab::Assets,
            },
            ..inputs.clone()
        };
        assert!(
            effect
                .check_context(&manifest, &grants, &wrongscope, Some(&action))
                .is_err()
        );
    };
    for target in [
        ReviewFinanceTarget::Budget,
        ReviewFinanceTarget::Trend,
        ReviewFinanceTarget::ExchangeRate {
            currency: ReviewCurrency::Usd,
        },
        ReviewFinanceTarget::Holding {
            id: "holding".into(),
        },
    ] {
        check(target, selection, true);
    }
    check(
        ReviewFinanceTarget::Budget,
        ReviewSelection {
            period: ReviewPeriod::Week,
            ..selection
        },
        false,
    );
    check(
        ReviewFinanceTarget::Budget,
        ReviewSelection {
            currency: ReviewCurrency::Usd,
            ..selection
        },
        false,
    );
    check(
        ReviewFinanceTarget::ExchangeRate {
            currency: ReviewCurrency::Cny,
        },
        selection,
        false,
    );
    check(
        ReviewFinanceTarget::Holding { id: "".into() },
        selection,
        false,
    );
    for (day, allowed) in [
        ("2026-12-05", true),
        ("2026-11-30", false),
        ("2027-01-01", false),
        ("2026-12-32", false),
    ] {
        check(
            ReviewFinanceTarget::SpendingDay { day: day.into() },
            selection,
            allowed,
        );
    }
    let txn = |kind, day: &str, currency| ReviewFinanceTarget::Transaction {
        kind,
        id: "tx".into(),
        day: day.into(),
        currency,
    };
    check(
        txn(
            ReviewFinanceDetailKind::IncomeRecords,
            "2026-12-05",
            ReviewCurrency::Usd,
        ),
        selection,
        true,
    );
    check(
        txn(
            ReviewFinanceDetailKind::Adjustments,
            "2026-12-05",
            ReviewCurrency::Cny,
        ),
        selection,
        true,
    );
    check(
        txn(
            ReviewFinanceDetailKind::Adjustments,
            "2026-12-05",
            ReviewCurrency::Usd,
        ),
        selection,
        false,
    );
    check(
        txn(
            ReviewFinanceDetailKind::Investment,
            "2026-12-05",
            ReviewCurrency::Cny,
        ),
        selection,
        false,
    );
    check(
        txn(
            ReviewFinanceDetailKind::IncomeRecords,
            "2026-11-30",
            ReviewCurrency::Cny,
        ),
        selection,
        false,
    );
}

#[test]
fn monthly_cash_flow_is_exact_and_representable_only_in_month_review() {
    let mut value = summary();
    let cash:ReviewCashFlow=serde_json::from_value(json!({
        "status":"complete","total_minor":"1200","source_minor":"1000","buys_minor":"150",
        "kept_minor":"0","drawn_minor":"200","source_count":3,"use_count":1,
        "sources":[{"label":"Salary","minor":"800","count":1},{"label":"Other","minor":"200","count":2}],
        "uses":[{"label":"Food","minor":"1050","count":1}]
    })).unwrap();
    let finance = value.finance.as_mut().unwrap();
    finance.cash_flow = Some(cash.clone());
    assert!(finance.check(value.selection).is_ok());
    for (field, invalid) in [
        ("total_minor", json!("1201")),
        ("source_minor", json!("999")),
        ("kept_minor", json!("1")),
        ("buys_minor", json!("-1")),
        ("source_count", json!(2)),
        ("use_count", json!(0)),
        (
            "sources",
            json!([{"label":"Salary","minor":"1000","count":0}]),
        ),
        ("uses", json!([{"label":"Food","minor":"1051","count":1}])),
    ] {
        let mut wire = serde_json::to_value(&cash).unwrap();
        wire[field] = invalid;
        let invalid: ReviewCashFlow = serde_json::from_value(wire).unwrap();
        assert!(invalid.check().is_err(), "{field}");
    }
    let manifest = manifest();
    assert!(value.check(&manifest, "2026-12-05").is_ok());
    let finance = value.finance.as_mut().unwrap();
    finance.budget_minor = None;
    let week = ReviewSelection {
        period: ReviewPeriod::Week,
        ..value.selection
    };
    assert!(finance.check(week).is_err());
    finance.cash_flow = None;
    assert!(finance.check(week).is_ok());
    assert!(finance.check(value.selection).is_err());
    finance.cash_flow = Some(ReviewCashFlow::Unavailable);
    assert!(finance.check(value.selection).is_ok());
}

#[test]
fn review_detail_identity_and_daily_event_counts_are_checked() {
    let manifest = manifest();
    let wire = serde_json::to_value(summary()).unwrap();
    for (pointer, invalid) in [
        ("/finance/spending/categories/0/account", json!("")),
        (
            "/finance/spending/categories/0/account",
            json!("x".repeat(257)),
        ),
        (
            "/finance/spending/categories/0/account",
            json!("Food\nOther"),
        ),
        ("/finance/cash_flow", Value::Null),
        ("/health/goal_kcal", json!(0)),
        ("/health/goal_kcal", json!(-200)),
        ("/events/items/0/owner_name", json!("")),
        ("/events/items/0/daily", json!(["1", "0", "0", "0"])),
        ("/events/items/0/daily", json!(["1", "0", "0", "0", "1"])),
        ("/events/items/0/daily", json!(["2", "-1", "0", "0", "0"])),
        ("/events/items/0/daily", json!(["01", "0", "0", "0", "0"])),
    ] {
        let mut value = wire.clone();
        *value.pointer_mut(pointer).unwrap() = invalid;
        assert!(
            serde_json::from_value::<ReviewSummary>(value)
                .unwrap()
                .check(&manifest, "2026-12-05")
                .is_err(),
            "{pointer}"
        );
    }
    let mut value = wire;
    value["events"]["items"][0]["current"] = json!("9223372036854775807");
    value["events"]["items"][0]["daily"] = json!(["9223372036854775807", "1", "0", "0", "0"]);
    assert!(
        serde_json::from_value::<ReviewSummary>(value)
            .unwrap()
            .check(&manifest, "2026-12-05")
            .is_err()
    );
}

#[test]
fn day_commands_use_declared_sections_and_exact_period() {
    let manifest = manifest();
    let grants = [Permission::ReadReview];
    let inputs = Inputs {
        today: "2026-12-06".into(),
        scope: Scope::Tab {
            tab: PageTab::Review,
        },
        ..Default::default()
    };
    let action = Interaction::Action {
        id: "open".into(),
        payload: None,
    };
    let selection = ReviewSelection {
        period: ReviewPeriod::Week,
        back: 0,
        currency: ReviewCurrency::Cny,
    };
    for day in ["2026-11-30", "2026-12-06"] {
        // Either Monday- or Sunday-start convention.
        let effect = Effect::Command {
            command: Command::OpenReviewDay {
                selection,
                day: day.into(),
            },
        };
        assert!(
            effect
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_ok()
        );
        assert!(
            effect
                .check_context(&manifest, &[], &inputs, Some(&action))
                .is_err()
        );
        assert!(
            effect
                .check_context(&manifest, &grants, &inputs, None)
                .is_err()
        );
    }
    for day in ["2026-11-29", "2026-12-07", "2026-12-6", "2026-12-32"] {
        let effect = Effect::Command {
            command: Command::OpenReviewDay {
                selection,
                day: day.into(),
            },
        };
        assert!(
            effect
                .check_context(&manifest, &grants, &inputs, Some(&action))
                .is_err()
        );
    }
    let previous = ReviewSelection {
        period: ReviewPeriod::Month,
        back: 1,
        ..selection
    };
    assert!(check_review_day(previous, "2026-11-30", "2026-12-06").is_ok());
    assert!(check_review_day(previous, "2026-12-01", "2026-12-06").is_err());
    let day = Effect::Command {
        command: Command::OpenReviewDay {
            selection,
            day: "2026-12-06".into(),
        },
    };
    let mut notes = manifest.clone();
    notes.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Notes];
    assert!(
        day.check_context(&notes, &grants, &inputs, Some(&action))
            .is_err()
    );
    let badscope = Inputs {
        scope: Scope::Tab {
            tab: PageTab::Assets,
        },
        ..inputs
    };
    assert!(
        day.check_context(&manifest, &grants, &badscope, Some(&action))
            .is_err()
    );
}

#[test]
fn an_open_short_month_compares_only_elapsed_days_on_its_last_day() {
    let span = |from: &str, to: &str| ReviewSpan {
        from: from.into(),
        to: to.into(),
    };
    let current = span("2026-11-01", "2026-11-30");
    let previous = span("2026-10-01", "2026-10-30");
    let full = span("2026-10-01", "2026-10-31");
    let today = civil("2026-11-30").unwrap();
    assert!(check_spans(summary().selection, &current, &previous, &full, today).is_ok());
    assert!(check_spans(summary().selection, &current, &full, &full, today).is_err());
}

#[test]
fn selected_projection_is_strict_and_money_is_exact() {
    let manifest = manifest();
    let good = summary();
    assert!(good.check(&manifest, "2026-12-05").is_ok());
    let wire = serde_json::to_value(&good).unwrap();
    for (pointer, bad) in [
        ("/finance", json!(null)),
        ("/selection/currency", json!("USD")),
        (
            "/finance/net_worth",
            json!({"status":"missing-rates","currencies":["CNY"]}),
        ),
        ("/finance/net_worth/change_minor", json!("901")),
        ("/finance/net_worth/change_label", json!(null)),
        ("/finance/spending/change_label", json!("unchanged")),
        (
            "/finance/net_worth/contributions/spending_minor",
            json!("100"),
        ),
        ("/finance/income/current_minor", json!("01")),
        ("/finance/spending/categories/0/current_minor", json!(100)),
        ("/finance/spending/category_count", json!(2)),
        ("/health/current/logged_days", json!(2)),
        ("/health/current/three_meal_days", json!(0)),
        ("/health/daily/0/three_meals", json!(true)),
        ("/health/previous/weight_days", json!(6)),
        ("/health/current/three_meal_average", json!(null)),
        ("/health/current/recovery/sleep_seconds", json!(1234.0)),
        ("/health/daily/0/day", json!("2026-12-02")),
        ("/health/daily/4/weight_kg", json!(405.0)),
        ("/events/items/0/current", json!("-1")),
        ("/events/items/0/current", json!("00")),
        ("/notes/items/0/day", json!("2026-12-06")),
    ] {
        let mut changed = wire.clone();
        *changed.pointer_mut(pointer).unwrap() = bad;
        let valid = serde_json::from_value::<ReviewSummary>(changed)
            .is_ok_and(|summary| summary.check(&manifest, "2026-12-05").is_ok());
        assert!(!valid, "accepted {pointer}");
    }
    let mut missing = wire.clone();
    missing.as_object_mut().unwrap().remove("notes");
    assert!(serde_json::from_value::<ReviewSummary>(missing).is_err());
    let mut scoped = manifest.clone();
    scoped.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Notes];
    assert!(good.check(&scoped, "2026-12-05").is_err());
    let mut notes = good;
    notes.finance = None;
    notes.health = None;
    notes.events = None;
    assert!(notes.check(&scoped, "2026-12-05").is_ok());
    assert_eq!(
        serde_json::to_value(&notes).unwrap()["finance"],
        Value::Null
    );
}

#[test]
fn calendar_and_comparison_semantics_match_native_periods() {
    let mut manifest = manifest();
    manifest.inputs.review.as_mut().unwrap().sections = vec![ReviewSection::Notes];
    let mut value = summary();
    value.finance = None;
    value.health = None;
    value.events = None;
    value.notes.as_mut().unwrap().items.clear();
    let span = |from: &str, to: &str| ReviewSpan {
        from: from.into(),
        to: to.into(),
    };
    for (period, back, today, current, previous, previous_full) in [
        (
            ReviewPeriod::Week,
            0,
            "2026-12-06",
            span("2026-11-30", "2026-12-06"),
            span("2026-11-23", "2026-11-29"),
            span("2026-11-23", "2026-11-29"),
        ),
        (
            ReviewPeriod::Week,
            0,
            "2026-12-06",
            span("2026-12-06", "2026-12-06"),
            span("2026-11-29", "2026-11-29"),
            span("2026-11-29", "2026-12-05"),
        ),
        (
            ReviewPeriod::Week,
            1,
            "2026-12-06",
            span("2026-11-29", "2026-12-05"),
            span("2026-11-22", "2026-11-28"),
            span("2026-11-22", "2026-11-28"),
        ),
        (
            ReviewPeriod::Month,
            0,
            "2026-03-30",
            span("2026-03-01", "2026-03-30"),
            span("2026-02-01", "2026-02-28"),
            span("2026-02-01", "2026-02-28"),
        ),
        (
            ReviewPeriod::Month,
            1,
            "2024-03-02",
            span("2024-02-01", "2024-02-29"),
            span("2024-01-01", "2024-01-31"),
            span("2024-01-01", "2024-01-31"),
        ),
    ] {
        value.selection.period = period;
        value.selection.back = back;
        value.current = current;
        value.previous = previous;
        value.previous_full = previous_full;
        assert!(
            value.check(&manifest, today).is_ok(),
            "{:?}",
            value.selection
        );
        let mut bad = value.clone();
        bad.previous.to = bad.current.to.clone();
        assert!(bad.check(&manifest, today).is_err());
        let mut bad = value.clone();
        bad.current.from = bad.previous.from.clone();
        assert!(bad.check(&manifest, today).is_err());
    }
}

#[test]
fn review_requests_and_navigation_are_permission_scope_and_area_checked() {
    let manifest = manifest();
    let selection = summary().selection;
    let grant = [Permission::ReadReview];
    let query = Effect::Query {
        id: "review".into(),
        query: Query::ReviewSummary { selection },
    };
    let command = Effect::Command {
        command: Command::OpenReviewDay {
            selection,
            day: "2026-12-03".into(),
        },
    };
    let action = Interaction::Action {
        id: "open".into(),
        payload: None,
    };
    let event = Interaction::QueryResult {
        id: "review".into(),
        query: QueryKind::ReviewSummary,
        value: serde_json::to_value(summary()).unwrap(),
    };
    for (scope, allowed) in [
        (Scope::Page, true),
        (
            Scope::Tab {
                tab: PageTab::Review,
            },
            true,
        ),
        (
            Scope::Feature {
                route: "example".into(),
                params: Default::default(),
            },
            true,
        ),
        (
            Scope::Tab {
                tab: PageTab::Records,
            },
            false,
        ),
        (Scope::Today, false),
        (
            Scope::Review {
                from: "2026-12-01".into(),
                to: "2026-12-05".into(),
            },
            false,
        ),
        (
            Scope::Account {
                id: "account".into(),
            },
            false,
        ),
    ] {
        let inputs = Inputs {
            today: "2026-12-05".into(),
            scope,
            ..Default::default()
        };
        assert_eq!(
            query
                .check_context(&manifest, &grant, &inputs, None)
                .is_ok(),
            allowed
        );
        assert_eq!(
            command
                .check_context(&manifest, &grant, &inputs, Some(&action))
                .is_ok(),
            allowed
        );
        assert_eq!(
            event
                .check(&manifest, &grant, &inputs, Slot::ExtensionPage)
                .is_ok(),
            allowed
        );
        assert!(query.check_context(&manifest, &[], &inputs, None).is_err());
        assert!(
            command
                .check_context(&manifest, &grant, &inputs, None)
                .is_err()
        );
        assert!(
            event
                .check(&manifest, &[], &inputs, Slot::ExtensionPage)
                .is_err()
        );
    }
    let inputs = Inputs {
        today: "2026-12-05".into(),
        scope: Scope::Page,
        ..Default::default()
    };
    let mut limited = manifest.clone();
    let spec = limited.inputs.review.as_mut().unwrap();
    spec.max_back = 0;
    spec.sections = vec![ReviewSection::Finance];
    assert!(
        command
            .check_context(&limited, &grant, &inputs, Some(&action))
            .is_err()
    );
    let query = Effect::Query {
        id: "review".into(),
        query: Query::ReviewSummary {
            selection: ReviewSelection {
                back: 1,
                ..selection
            },
        },
    };
    assert!(
        query
            .check_context(&limited, &grant, &inputs, None)
            .is_err()
    );
    limited
        .inputs
        .review
        .as_mut()
        .unwrap()
        .sections
        .push(ReviewSection::Finance);
    assert!(limited.check().is_err());
    limited.inputs.review.as_mut().unwrap().sections.pop();
    limited.permissions.clear();
    assert!(limited.check().is_err());
}

#[test]
fn dining_requires_both_projections_and_reconciles_meal_costs_to_exact_days() {
    let mut manifest = manifest();
    let mut report = summary();
    let empty = ReviewDiningGroup {
        meals: 0,
        minor: "0".into(),
        mean_minor: None,
        mean_kcal: None,
        mean_protein_g: None,
    };
    let meal = ReviewDiningGroup {
        meals: 1,
        minor: "2625".into(),
        mean_minor: Some("2625".into()),
        mean_kcal: Some(340.),
        mean_protein_g: Some(15.),
    };
    let previous = ReviewDiningPeriod {
        logged_meals: 0,
        all: empty.clone(),
        weekdays: empty.clone(),
        weekends: empty.clone(),
        delivery: empty.clone(),
        slots: std::array::from_fn(|_| empty.clone()),
    };
    let current = ReviewDiningPeriod {
        logged_meals: 1,
        all: meal.clone(),
        weekends: meal.clone(),
        delivery: meal.clone(),
        slots: [empty.clone(), meal.clone(), empty.clone(), empty],
        ..previous.clone()
    };
    report.dining = Some(ReviewDining {
        current,
        previous,
        days: vec![ReviewDiningDay {
            day: "2026-12-05".into(),
            linked: meal,
        }],
    });
    for (finance, health) in [(false, false), (false, true), (true, false), (true, true)] {
        let spec = manifest.inputs.review.as_mut().unwrap();
        spec.finance_details = finance;
        spec.health_details = health;
        assert_eq!(
            report.check(&manifest, "2026-12-05").is_ok(),
            finance && health
        );
    }
    for (pointer, bad) in [
        ("/dining/days/0/day", json!("2026-12-06")),
        ("/dining/current/slots/1/minor", json!("2625.0")),
        ("/dining/current/all/mean_minor", json!("2624")),
        ("/dining/current/logged_meals", json!(0)),
        ("/dining/days", json!([])),
    ] {
        let mut value = serde_json::to_value(&report).unwrap();
        *value.pointer_mut(pointer).unwrap() = bad;
        assert!(
            serde_json::from_value::<ReviewSummary>(value)
                .unwrap()
                .check(&manifest, "2026-12-05")
                .is_err(),
            "{pointer}"
        );
    }
}
