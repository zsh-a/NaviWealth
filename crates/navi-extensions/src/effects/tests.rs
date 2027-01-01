use super::*;
use crate::{PrivateRowsResult, RecordsResult, Slot};
use serde_json::json;

fn check_command(
    value: Value,
    manifest: &Manifest,
    grants: &[Permission],
    inputs: &Inputs,
) -> Result<(), String> {
    let command: Command = serde_json::from_value(value).map_err(|e| e.to_string())?;
    command.check_context(manifest, grants, inputs)
}

#[test]
fn integration_status_and_actions_require_declared_owner_grant_and_scope() {
    let manifest = Manifest::parse(
            r#"{
            "id":"health-provider","name":"Health provider","version":"1.0.0","api":"4",
            "slots":["extension-page","today-cards","review-sections","settings"],
            "permissions":["run-integration","write-health-observations"],
            "integration":{"origins":["https://service.example"],"credential":{"label":"Key","placeholder":"Your key","hint":"Owner API key"},"foreground":true,"tasks":["sync","backfill"],"health_observations":true}
        }"#,
        ).unwrap();
    let run = [Permission::RunIntegration];
    let write = [Permission::WriteHealthObservations];
    let inputs = Inputs {
        today: "2026-12-08".into(),
        scope: Scope::Page,
        ..Default::default()
    };
    let scoped = Inputs {
        scope: Scope::Review {
            from: "2026-12-05".into(),
            to: "2026-12-10".into(),
        },
        ..inputs.clone()
    };
    let status = Query::IntegrationStatus {};
    assert!(status.check_context(&manifest, &run, &scoped).is_ok());
    assert!(status.check_context(&manifest, &write, &scoped).is_err());
    for command in [
        Command::OpenIntegrationCredentials {},
        Command::StopIntegration {},
        Command::RunIntegration {
            task: "sync".into(),
            input: serde_json::json!({"from":"2026-12-05","to":"2026-12-08"}),
        },
    ] {
        assert!(command.check_context(&manifest, &run, &inputs).is_ok());
        assert!(command.check_context(&manifest, &run, &scoped).is_ok());
        assert!(command.check_context(&manifest, &write, &scoped).is_err());
    }
    for task in ["connect", "foreground", "unknown"] {
        let command = Command::RunIntegration {
            task: task.into(),
            input: serde_json::json!({}),
        };
        assert!(command.check_context(&manifest, &run, &inputs).is_err());
    }
    let oversized = Command::RunIntegration {
        task: "sync".into(),
        input: serde_json::json!({"text":"x".repeat(5000)}),
    };
    assert!(oversized.check_context(&manifest, &run, &inputs).is_err());
}

#[test]
fn portfolio_quote_retry_and_missing_rate_require_asset_scope_and_grant() {
    let manifest = Manifest::parse(
        r#"{"id":"portfolio","name":"Portfolio","version":"1.0.0","api":"4","slots":["extension-page"],"page_tab":"assets","permissions":["read-portfolio"]}"#,
    ).unwrap();
    let grant = [Permission::ReadPortfolio];
    assert!(
        Command::OpenMissingPortfolioRate {
            currency: "CNY".into()
        }
        .check_permission(&manifest, &grant)
        .is_err()
    );
    for (scope, allowed) in [
        (Scope::Page, true),
        (
            Scope::Tab {
                tab: crate::PageTab::Assets,
            },
            true,
        ),
        (
            Scope::Tab {
                tab: crate::PageTab::Today,
            },
            false,
        ),
        (Scope::Today, false),
    ] {
        let inputs = Inputs {
            scope,
            ..Default::default()
        };
        for command in [
            Command::RetryPortfolioQuotes {},
            Command::OpenMissingPortfolioRate {
                currency: "HKD".into(),
            },
        ] {
            assert_eq!(
                command.check_context(&manifest, &grant, &inputs).is_ok(),
                allowed
            );
            assert!(command.check_context(&manifest, &[], &inputs).is_err());
        }
    }
}

fn manifest() -> Manifest {
    Manifest::parse(
            r#"{"id":"test","name":"Test","version":"1.0.0","api":"4","slots":["extension-page","review-sections","record-details"],"inputs":{"transactions_days":10},"permissions":["read-finance","propose-records"],"draft_kinds":["budget"]}"#,
        ).unwrap()
}

fn portfolio_query() -> Query {
    Query::Portfolio {
        currency: Default::default(),
        order: None,
        accounts: PageRequest {
            offset: 0,
            limit: 16,
        },
        holdings: PageRequest {
            offset: 0,
            limit: 16,
        },
        debts: PageRequest {
            offset: 0,
            limit: 16,
        },
    }
}

fn review() -> Inputs {
    Inputs {
        today: "2026-12-06".into(),
        scope: Scope::Review {
            from: "2026-12-01".into(),
            to: "2026-12-05".into(),
        },
        ..Default::default()
    }
}

#[test]
fn private_reads_and_writes_are_confined_to_the_declared_namespace() {
    let mut manifest = manifest();
    let page = Inputs {
        scope: Scope::Page,
        ..review()
    };
    let detail = Inputs {
        scope: Scope::Holding {
            id: "holding".into(),
        },
        ..review()
    };
    let query = |table: &str| Query::PrivateRows {
        table: table.into(),
        index: Some("by-day".into()),
        equals: Map::from_iter([("day".into(), json!("2026-12-06"))]),
        page: PageRequest {
            offset: 0,
            limit: 16,
        },
        descending: false,
    };
    assert!(query("tasks").check_context(&manifest, &[], &page).is_err());
    manifest.slots.push(Slot::HoldingDetails);
    manifest.private_data = Some(
        serde_json::from_value(json!({
            "version":1,"tables":[{"name":"tasks","fields":[
                {"name":"day","type":"day"},{"name":"done","type":"boolean"}
            ],"indexes":[{"name":"by-day","fields":["day"]}]}]
        }))
        .unwrap(),
    );
    manifest.check().unwrap();
    for inputs in [&page, &detail] {
        query("tasks")
            .check_context(&manifest, &[], inputs)
            .unwrap();
        assert!(
            query("foreign")
                .check_context(&manifest, &[], inputs)
                .is_err()
        );
    }

    let row = json!({"id":"task-id","values":{"day":"2026-12-06","done":false}});
    let mut result = json!({
        "table":"tasks","index":"by-day","equals":{"day":"2026-12-06"},"descending":false,
        "page":{"offset":0,"limit":16,"total":1,"items":[row]}
    });
    let schema = manifest.private_data.as_ref().unwrap();
    serde_json::from_value::<PrivateRowsResult>(result.clone())
        .unwrap()
        .check(schema)
        .unwrap();
    result["page"]["items"][0]["values"]["day"] = json!("2026-12-05");
    assert!(
        serde_json::from_value::<PrivateRowsResult>(result)
            .unwrap()
            .check(schema)
            .is_err()
    );

    let mut write = json!({"type":"private-transaction","operations":[
        {"type":"insert","table":"tasks","row":row}
    ]});
    check_command(write.clone(), &manifest, &[], &page).unwrap();
    assert!(check_command(write.clone(), &manifest, &[], &detail).is_err());
    write["operations"][0]["row"]["values"]["unknown"] = json!(true);
    assert!(check_command(write, &manifest, &[], &page).is_err());
}

#[test]
fn spending_queries_are_date_and_scope_bounded() {
    let manifest = manifest();
    let inputs = review();
    let query = |from: &str, to: &str| Query::Spending {
        from: from.into(),
        to: to.into(),
    };
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_ok()
    );
    for (from, to) in [
        ("2026-11-30", "2026-12-05"),
        ("2026-12-01", "2026-12-06"),
        ("2026-12-04", "2026-12-03"),
        ("2026-12-01", "2026-12-32"),
    ] {
        assert!(
            query(from, to)
                .check_context(&manifest, &manifest.permissions, &inputs)
                .is_err()
        );
    }
    let mut page = inputs.clone();
    page.scope = Scope::Page;
    assert!(
        query("2026-11-26", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &page)
            .is_err()
    );
    assert!(
        query("2026-11-27", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &page)
            .is_ok()
    );
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &[], &page)
            .is_err()
    );
    page.scope = Scope::Account { id: "cash".into() };
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &page)
            .is_err()
    );
}

#[test]
fn record_proposals_check_batch_size_and_declared_kinds() {
    let manifest = manifest();
    let check = |records: Value, granted: &[Permission]| {
        check_command(
            json!({"type":"propose-records","records":records}),
            &manifest,
            granted,
            &review(),
        )
    };
    let budget = json!({"kind":"budget","day":"2026-12-06","budget":{"monthly":"1.00"}});
    for records in [
        json!([]),
        json!([{}]),
        json!([{"kind":"unknown"}]),
        json!([{"kind":"weight"}]),
        json!([{"kind":null}]),
        json!([{"kind":"budget","data":"x".repeat(64 * 1024)}]),
        json!(vec![budget.clone(); 11]),
        json!({"kind":"budget"}),
    ] {
        assert!(check(records, &manifest.permissions).is_err());
    }
    assert!(check(json!([budget]), &[Permission::ReadFinance]).is_err());
    check(json!([budget]), &manifest.permissions).unwrap();

    let mut manifest = manifest.clone();
    manifest.draft_kinds.clear();
    assert!(manifest.check().is_err());
    manifest
        .draft_kinds
        .extend([DraftKind::Budget, DraftKind::Budget]);
    assert!(manifest.check().is_err());
    manifest.draft_kinds.pop();
    manifest
        .permissions
        .retain(|p| *p != Permission::ProposeRecords);
    assert!(manifest.check().is_err());
}

#[test]
fn health_series_drop_all_conflicts_but_preserve_authorized_empty_series() {
    use crate::{HealthInput, HealthSeriesKind::*, HealthSpec};
    let spec = HealthSpec {
        days: 3,
        series: vec![Weight, Garmin, Body, Nutrition],
    };
    let dates = Some(("2026-12-01".parse().unwrap(), "2026-12-03".parse().unwrap()));
    let input: HealthInput = serde_json::from_value(json!({
        "weight": [
            {"day":"2026-12-03","kg":70.0},
            {"day":"2026-12-02","kg":71.0},
            {"day":"2026-12-01","kg":0.0},
            {"day":"2026-12-02","kg":72.0},
            {"day":"2026-12-01","kg":73.0},
            {"day":"2026-12-02","kg":74.0}
        ],
        "garmin": [
            {"day":"2026-12-02","sleep_score":101,"steps":100},
            {"day":"2026-12-03","sleep_score":101},
            {"day":"bad","steps":12}
        ],
        "body": [
            {"day":"2026-12-01","body_fat_percent":20.0,"muscle_percent":50.0,"water_percent":55.0},
            {"day":"2026-12-01","body_fat_percent":20.0,"muscle_percent":50.0,"water_percent":55.0}
        ]
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_value(input.clone().filter(&spec, dates)).unwrap(),
        json!({
            "weight":[{"day":"2026-12-01","kg":73.0},{"day":"2026-12-03","kg":70.0}],
            "garmin":[{"day":"2026-12-02","steps":100}],
            "body":[]
        })
    );
    assert_eq!(
        serde_json::to_value(input.filter(&spec, None)).unwrap(),
        json!({"weight":[],"garmin":[],"body":[]})
    );
}

#[test]
fn health_queries_and_results_respect_inclusive_window_and_declared_series() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadHealthSeries);
    manifest.inputs.health = Some(crate::HealthSpec {
        days: 40,
        series: vec![crate::HealthSeriesKind::Weight],
    });
    let query = |from: &str, to: &str| Query::Health {
        from: from.into(),
        to: to.into(),
    };
    let mut inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    assert_eq!(
        Query::Health {
            from: "2026-12-01".into(),
            to: "2026-12-06".into()
        }
        .kind(),
        QueryKind::Health
    );
    for (from, to) in [
        ("2026-10-27", "2026-10-28"),
        ("2026-11-05", "2026-12-06"), // 32 inclusive days
        ("2026-12-07", "2026-12-08"),
        ("2026-12-04", "2026-12-03"),
        ("2026-12-01", "2026-12-32"),
    ] {
        assert!(
            query(from, to)
                .check_context(&manifest, &manifest.permissions, &inputs)
                .is_err()
        );
    }
    assert!(
        query("2026-10-28", "2026-10-28")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_ok()
    );
    assert!(
        query("2026-11-06", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_ok()
    );
    assert!(
        query("2026-12-01", "2026-12-06")
            .check_context(&manifest, &[Permission::ReadFinance], &inputs)
            .is_err()
    );
    inputs.scope = review().scope;
    assert!(
        query("2026-12-01", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_err()
    );
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_ok()
    );
    let spec = manifest.inputs.health.as_ref().unwrap();
    let dates = Some(("2026-12-01".parse().unwrap(), "2026-12-05".parse().unwrap()));
    let filter = |series: Value| {
        serde_json::from_value::<crate::HealthInput>(series)
            .unwrap()
            .filter(spec, dates)
    };
    let result = filter(json!({"weight":[
        {"day":"2026-12-03","kg":72.0},
        {"day":"2026-12-06","kg":72.0},
        {"day":"2026-12-04","kg":0}
    ], "nutrition":[]}))
    .unwrap();
    assert!(result.nutrition.is_none());
    let weight = result.weight.unwrap();
    assert_eq!(weight.len(), 1);
    assert_eq!(weight[0].day, "2026-12-03");
    assert!(filter(json!({})).is_none());
    assert!(filter(json!({"nutrition":[]})).is_none());
    inputs.scope = Scope::Body {
        day: "2026-12-06".into(),
    };
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_err()
    );
}

#[test]
fn feature_scope_keeps_page_read_grants_and_own_route_actions() {
    let mut manifest = manifest();
    manifest.routes = vec![
        serde_json::from_value(json!({
            "id":"detail","title":"Detail","params":{"day":"day"}
        }))
        .unwrap(),
    ];
    manifest
        .permissions
        .extend([Permission::ReadPortfolio, Permission::ReadHealthSeries]);
    manifest.inputs.health = Some(crate::HealthSpec {
        days: 7,
        series: vec![crate::HealthSeriesKind::Weight],
    });
    let params = [("day".into(), crate::RouteParam::Text("2026-12-06".into()))].into();
    let inputs = Inputs {
        scope: Scope::Feature {
            route: "detail".into(),
            params,
        },
        ..review()
    };
    assert!(inputs.scope.matches(Slot::ExtensionPage));
    assert!(inputs.scope.is_general());
    assert!(!inputs.scope.matches(Slot::ReviewSections));
    for query in [
        Query::Health {
            from: "2026-12-01".into(),
            to: "2026-12-06".into(),
        },
        Query::Spending {
            from: "2026-12-01".into(),
            to: "2026-12-06".into(),
        },
        portfolio_query(),
    ] {
        query
            .check_context(&manifest, &manifest.permissions, &inputs)
            .unwrap();
        assert!(query.check_context(&manifest, &[], &inputs).is_err());
    }

    let open = |route: &str, params: Value| {
        check_command(
            json!({"type":"open-page","route":route,"params":params}),
            &manifest,
            &[],
            &inputs,
        )
    };
    assert!(open("foreign", json!({"day":"2026-12-06"})).is_err());
    assert!(open("detail", json!({})).is_err());
    assert!(open("detail", json!({"day":"2026-12-32"})).is_err());
    open("detail", json!({"day":"2026-12-06"})).unwrap();
}

#[test]
fn portfolio_requires_current_scope_and_exact_grant() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadPortfolio);
    let query = portfolio_query();
    let grant = [Permission::ReadPortfolio];
    assert_eq!(query.kind(), QueryKind::Portfolio);
    for (scope, allowed) in [
        (review().scope, false),
        (Scope::Page, true),
        (Scope::Holding { id: "one".into() }, false),
        (
            Scope::Tab {
                tab: crate::PageTab::Assets,
            },
            true,
        ),
    ] {
        let inputs = Inputs { scope, ..review() };
        assert_eq!(
            query.check_context(&manifest, &grant, &inputs).is_ok(),
            allowed
        );
        assert!(
            query
                .check_context(&manifest, &[Permission::ReadFinance], &inputs)
                .is_err()
        );
    }
    manifest
        .permissions
        .retain(|p| *p != Permission::ReadPortfolio);
    let inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    assert!(query.check_context(&manifest, &grant, &inputs).is_err());
}

#[test]
fn portfolio_requires_three_bounded_pages() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadPortfolio);
    let inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    let parse = |query: Value| {
        let query: Query = serde_json::from_value(query).map_err(|e| e.to_string())?;
        query.check_context(&manifest, &manifest.permissions, &inputs)
    };
    assert!(parse(json!({"type":"portfolio"})).is_err());
    for offset in [0, u32::MAX] {
        assert!(
            parse(
                json!({"type":"portfolio","accounts":{"offset":offset,"limit":16},
                "holdings":{"offset":0,"limit":1},"debts":{"offset":0,"limit":1}})
            )
            .is_ok()
        );
    }
    for limit in [0, 17, 255] {
        assert!(
            parse(
                json!({"type":"portfolio","accounts":{"offset":0,"limit":limit},
                "holdings":{"offset":0,"limit":1},"debts":{"offset":0,"limit":1}})
            )
            .is_err()
        );
        assert!(
            parse(json!({"type":"portfolio","accounts":{"offset":0,"limit":1},
                "holdings":{"offset":0,"limit":limit},"debts":{"offset":0,"limit":1}}))
            .is_err()
        );
        assert!(parse(json!({"type":"portfolio","accounts":{"offset":0,"limit":1},"holdings":{"offset":0,"limit":1},"debts":{"offset":0,"limit":limit}})).is_err());
    }
}

#[test]
fn portfolio_history_authorization_is_independent_and_civil_date_bounded() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadPortfolioHistory);
    assert!(manifest.check().is_err());
    manifest.inputs.portfolio_history_days = Some(0);
    assert!(manifest.check().is_err());
    manifest.inputs.portfolio_history_days = Some(367);
    assert!(manifest.check().is_err());
    manifest.inputs.portfolio_history_days = Some(100);
    assert!(manifest.check().is_ok());
    let query = |from: &str, to: &str| Query::PortfolioHistory {
        currency: Default::default(),
        from: from.into(),
        to: to.into(),
    };
    let mut inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    assert_eq!(
        Query::PortfolioHistory {
            currency: Default::default(),
            from: "2026-12-06".into(),
            to: "2026-12-06".into()
        }
        .kind(),
        QueryKind::PortfolioHistory
    );
    // The 100-day grant includes both endpoints.
    assert!(
        query("2026-08-29", "2026-08-29")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_ok()
    );
    for (from, to) in [
        ("2026-08-28", "2026-08-28"),
        ("2026-12-07", "2026-12-07"),
        ("2026-12-06", "2026-12-05"),
        ("2026-12-1", "2026-12-06"),
    ] {
        assert!(
            query(from, to)
                .check_context(&manifest, &manifest.permissions, &inputs)
                .is_err()
        );
    }
    assert!(
        query("2026-08-29", "2026-12-06")
            .check_context(&manifest, &[Permission::ReadPortfolioHistory], &inputs)
            .is_ok()
    );
    manifest.inputs.portfolio_history_days = Some(366);
    assert!(
        query("2025-12-06", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_ok()
    );
    assert!(
        query("2025-12-05", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_err()
    );
    assert!(
        query("2026-12-06", "2026-12-06")
            .check_context(&manifest, &[Permission::ReadPortfolio], &inputs)
            .is_err()
    );
    inputs.scope = review().scope;
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_ok()
    );
    assert!(
        query("2026-11-30", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_err()
    );
    assert!(
        query("2026-12-01", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_err()
    );
    inputs.scope = Scope::Holding {
        id: "holding".into(),
    };
    assert!(
        query("2026-12-04", "2026-12-04")
            .check_context(&manifest, &manifest.permissions, &inputs)
            .is_err()
    );
    manifest
        .permissions
        .retain(|p| *p != Permission::ReadPortfolioHistory);
    assert!(manifest.check().is_err());
}

#[test]
fn asset_tools_require_a_known_target_and_portfolio_grant() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadPortfolio);
    let inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    let parse = |tool: &str, granted: &[Permission]| {
        check_command(
            json!({"type":"open-asset-tool","tool":tool}),
            &manifest,
            granted,
            &inputs,
        )
    };
    for tool in [
        "statement-import",
        "exchange-rates",
        "asset-history",
        "asset-history-all",
        "buy-security",
        "create-debt",
        "refresh-quotes",
    ] {
        parse(tool, &manifest.permissions).unwrap();
        assert!(parse(tool, &[Permission::ReadPortfolioHistory]).is_err());
    }
    assert!(parse("settings", &manifest.permissions).is_err());
    assert!(parse("route:assistant", &manifest.permissions).is_err());
}

#[test]
fn record_query_and_response_are_bounded_by_grant_kinds_window_and_review_scope() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadRecords);
    assert!(manifest.check().is_err());
    manifest.inputs.records = Some(crate::RecordReadSpec {
        day_index: false,
        days: 3660,
        kinds: vec![RecordType::Weight, RecordType::Garmin],
    });
    assert!(manifest.check().is_ok());
    let grant = [Permission::ReadRecords];
    let inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    let query =
        |from: &str, to: &str, kinds: Vec<RecordType>, search: Option<String>| Query::Records {
            from: from.into(),
            to: to.into(),
            kinds,
            search,
            weights_only: false,
            money: None,
            page: PageRequest {
                offset: 0,
                limit: 16,
            },
        };
    let selected = vec![RecordType::Weight];
    let within_history = query("2016-11-29", "2026-12-06", selected.clone(), None);
    assert!(
        within_history
            .check_context(&manifest, &grant, &inputs)
            .is_ok()
    );
    assert!(
        query("2016-11-28", "2026-12-06", selected.clone(), None)
            .check_context(&manifest, &grant, &inputs)
            .is_err()
    );
    let mut narrower = manifest.clone();
    narrower.inputs.records.as_mut().unwrap().days = 366;
    assert!(
        within_history
            .check_context(&narrower, &grant, &inputs)
            .is_err()
    );
    assert!(
        query("2025-12-06", "2026-12-06", selected.clone(), None)
            .check_context(&narrower, &grant, &inputs)
            .is_ok()
    );
    assert!(
        query("2026-12-06", "2026-12-07", selected.clone(), None)
            .check_context(&manifest, &grant, &inputs)
            .is_err()
    );
    assert!(
        query(
            "2026-12-06",
            "2026-12-06",
            selected.clone(),
            Some("字".repeat(120))
        )
        .check_context(&manifest, &grant, &inputs)
        .is_ok()
    );
    for search in ["字".repeat(121), "line\nbreak".into()] {
        assert!(
            query("2026-12-06", "2026-12-06", selected.clone(), Some(search))
                .check_context(&manifest, &grant, &inputs)
                .is_err()
        );
    }
    for kinds in [
        vec![],
        vec![RecordType::Meal],
        vec![RecordType::Weight, RecordType::Weight],
    ] {
        assert!(
            query("2026-12-06", "2026-12-06", kinds, None)
                .check_context(&manifest, &grant, &inputs)
                .is_err()
        );
    }
    assert!(
        query("2026-12-06", "2026-12-06", selected.clone(), None)
            .check_context(&manifest, &[Permission::ReadHealthSeries], &inputs)
            .is_err()
    );

    let mut inputs = review();
    assert!(
        query("2026-12-01", "2026-12-05", selected.clone(), None)
            .check_context(&manifest, &grant, &inputs)
            .is_ok()
    );
    assert!(
        query("2026-11-30", "2026-12-05", selected.clone(), None)
            .check_context(&manifest, &grant, &inputs)
            .is_err()
    );
    assert!(
        query("2026-12-01", "2026-12-06", selected.clone(), None)
            .check_context(&manifest, &grant, &inputs)
            .is_err()
    );
    let result = |kind: RecordType, day: &str| {
        serde_json::from_value::<RecordsResult>(json!({
            "from":"2026-12-01","to":"2026-12-05","kinds":[kind],
            "page":{"offset":0,"limit":16,"total":1,"items":[{
                "record":{"kind":"weight","id":day,"day":day},"time":null,
                "title":"Weight","summary":{"type":"weight","kg":72.0},"actions":["open"]
            }]}
        }))
        .unwrap()
    };
    result(RecordType::Weight, "2026-12-03").check().unwrap();
    assert!(result(RecordType::Weight, "2026-12-06").check().is_err());
    assert!(result(RecordType::Meal, "2026-12-03").check().is_err());

    let single = |day: &str| Query::Record {
        record: RecordRef {
            kind: RecordType::Weight,
            day: day.into(),
            id: day.into(),
        },
    };
    single("2026-12-03")
        .check_context(&manifest, &grant, &inputs)
        .unwrap();
    assert!(
        single("2026-12-06")
            .check_context(&manifest, &grant, &inputs)
            .is_err()
    );
    inputs.scope = Scope::Holding {
        id: "holding".into(),
    };
    assert!(
        single("2026-12-03")
            .check_context(&manifest, &grant, &inputs)
            .is_err()
    );
    manifest
        .permissions
        .retain(|p| *p != Permission::ReadRecords);
    assert!(manifest.check().is_err());
}

#[test]
fn record_action_requires_grant_kind_and_selected_period() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadRecords);
    manifest.inputs.records = Some(crate::RecordReadSpec {
        day_index: false,
        days: 7,
        kinds: vec![
            RecordType::Weight,
            RecordType::Garmin,
            RecordType::Draft,
            RecordType::Event,
        ],
    });
    let grant = [Permission::ReadRecords];
    let inputs = review();
    let parse = |record: Value, action: &str, granted: &[Permission]| {
        check_command(
            json!({"type":"record-action","record":record,"action":action}),
            &manifest,
            granted,
            &inputs,
        )
    };
    let weight = json!({"kind":"weight","id":"2026-12-04","day":"2026-12-04"});
    parse(weight.clone(), "edit", &grant).unwrap();
    assert!(parse(weight.clone(), "edit", &[]).is_err());
    assert!(parse(weight.clone(), "review", &grant).is_err());
    assert!(parse(weight.clone(), "discard", &grant).is_err());
    let draft = json!({"kind":"draft","id":"draft-1","day":"2026-12-04"});
    parse(draft.clone(), "discard", &grant).unwrap();
    assert!(parse(draft, "discard", &[]).is_err());
    assert!(parse(weight, "delete", &[]).is_err());
    let tomorrow = json!({"kind":"weight","id":"2026-12-06","day":"2026-12-06"});
    assert!(parse(tomorrow, "open", &grant).is_err());
    for (record, verb) in [
        (
            json!({"kind":"garmin","id":"2026-12-04","day":"2026-12-04"}),
            "delete",
        ),
        (
            json!({"kind":"event","id":"1234567890abcdef1234567890abcdef","day":"2026-12-04"}),
            "edit",
        ),
        (
            json!({"kind":"draft","id":"draft-1","day":"2026-12-04"}),
            "open",
        ),
        (
            json!({"kind":"transaction","id":"txn-1","day":"2026-12-04"}),
            "open",
        ),
        (
            json!({"kind":"weight","id":"wrong","day":"2026-12-04"}),
            "open",
        ),
    ] {
        assert!(parse(record, verb, &grant).is_err());
    }
}

#[test]
fn portfolio_navigation_requires_a_valid_identity_and_grant() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadPortfolio);
    let inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    for kind in ["open-account", "open-holding"] {
        let open = |id: &str, grants: &[Permission]| {
            check_command(json!({"type":kind,"id":id}), &manifest, grants, &inputs)
        };
        for invalid in ["", " cash", "cash ", "cash\n", &"x".repeat(181)] {
            assert!(open(invalid, &manifest.permissions).is_err());
        }
        assert!(open("资产:银行卡", &[Permission::ReadFinance]).is_err());
        open("资产:银行卡", &manifest.permissions).unwrap();
        assert!(
            serde_json::from_value::<Command>(json!({
                "type":kind,"id":"资产:银行卡","storage":{}
            }))
            .is_err()
        );
    }
}

#[test]
fn a_cash_projection_requires_its_feature_grant_and_valid_boundaries() {
    use crate::RouteParam;
    let manifest = Manifest::parse(r#"{
      "id":"funds","name":"Funds","version":"1.0.0","api":"4","slots":["extension-page"],
      "page_tab":"assets","permissions":["read-portfolio","read-cash-flow","read-account-details"],
      "routes":[{"id":"flow","title":"Flow","params":{"id":"text","day":"text"}},{"id":"account","title":"Account","params":{"id":"text"}}],
      "entry_points":[{"kind":"cash-flow","route":"flow"},{"kind":"account-detail","route":"account"}]
    }"#).unwrap();
    let inputs = Inputs {
        today: "2027-01-01".into(),
        scope: Scope::Feature {
            route: "flow".into(),
            params: BTreeMap::from([
                ("id".into(), RouteParam::Text(String::new())),
                ("day".into(), RouteParam::Text(String::new())),
            ]),
        },
        ..Default::default()
    };
    let page = PageRequest {
        offset: 0,
        limit: 8,
    };
    let query = |days| Query::CashFlow {
        id: "资产:Bank".into(),
        days,
        event_day: None,
        accounts: page,
        events: page,
        unassigned: page,
    };
    let grants = &manifest.permissions;
    for days in [7, 30, 90] {
        assert!(
            query(days)
                .check_context(&manifest, grants, &inputs)
                .is_ok()
        );
    }
    assert!(query(31).check_context(&manifest, grants, &inputs).is_err());
    assert!(
        query(30)
            .check_context(&manifest, &[Permission::ReadPortfolio], &inputs)
            .is_err()
    );
    let plan = Command::AccountAction {
        id: "资产:Bank".into(),
        target: AccountAction::ManagePlan {},
    };
    assert!(plan.check_context(&manifest, grants, &inputs).is_ok());
    let tab = Inputs {
        scope: Scope::Tab {
            tab: crate::PageTab::Assets,
        },
        ..inputs.clone()
    };
    assert!(query(30).check_context(&manifest, grants, &tab).is_err());
    let ask = |day: &str| Command::AskAsset {
        question: AssetQuestion::Forecast {
            id: "资产:Bank".into(),
            day: day.into(),
            days: 7,
        },
        from: inputs.today.clone(),
        to: inputs.today.clone(),
        currency: crate::ReviewCurrency::Cny,
    };
    assert!(
        ask("2027-01-08")
            .check_context(&manifest, grants, &inputs)
            .is_ok()
    );
    assert!(
        ask("2027-01-09")
            .check_context(&manifest, grants, &inputs)
            .is_err()
    );
    assert!(
        ask("2026-12-31")
            .check_context(&manifest, grants, &inputs)
            .is_err()
    );
    assert!(
        ask("2027-01-02")
            .check_context(&manifest, &[Permission::ReadPortfolio], &inputs)
            .is_err()
    );
    assert!(
        ask("2027-01-02")
            .check_context(&manifest, grants, &tab)
            .is_err()
    );
    let risk = Query::CashRisk { days: 30 };
    assert!(
        Query::CashRisk { days: 60 }
            .check_context(&manifest, grants, &tab)
            .is_err()
    );
    assert!(risk.check_context(&manifest, grants, &tab).is_ok());
    assert!(
        risk.check_context(&manifest, &[Permission::ReadPortfolio], &tab)
            .is_err()
    );
    for cmd in [
        Command::OpenCashPlan {
            key: "due-2027-01-02-rent".into(),
        },
        Command::FundAccount {
            id: "资产:Bank".into(),
            days: 30,
        },
        Command::AccountAction {
            id: "资产:Bank".into(),
            target: AccountAction::CheckBalance {},
        },
    ] {
        assert!(cmd.check_context(&manifest, grants, &inputs).is_ok());
        assert!(cmd.check_context(&manifest, grants, &tab).is_err());
        assert!(
            cmd.check_context(&manifest, &[Permission::ReadPortfolio], &inputs)
                .is_err()
        );
    }
    assert!(plan.check_context(&manifest, grants, &tab).is_ok());
    assert!(
        Command::AccountAction {
            id: "资产:Bank".into(),
            target: AccountAction::EditAccount {}
        }
        .check_context(&manifest, grants, &tab)
        .is_err()
    );
    assert!(
        plan.check_context(
            &manifest,
            grants,
            &Inputs {
                scope: Scope::Page,
                ..inputs
            }
        )
        .is_err()
    );
}
