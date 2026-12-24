use super::*;
use crate::Slot;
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
    let action = Effect::Command {
        command: Command::OpenIntegrationCredentials {},
    };
    assert!(
        action
            .check_context(&manifest, &run, &inputs, None)
            .is_err()
    );
}

fn parse_effect(
    json: &str,
    manifest: &Manifest,
    grants: &[Permission],
    _slot: Slot,
) -> Result<Effect, String> {
    let body: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let effect: Effect =
        serde_json::from_value(body["effect"].clone()).map_err(|e| e.to_string())?;
    effect.check_permission(manifest, grants)?;
    Ok(effect)
}
use serde_json::json;

#[test]
fn duplicate_native_page_commands_are_not_supported() {
    for retired in [
        json!({"type":"account-action","id":"资产:Cash","target":{"type":"native-detail"}}),
        json!({"type":"holding-action","id":"fund","target":{"type":"native-detail"}}),
        json!({"type":"asset-history-action","target":{"type":"native-detail","period":"all"}}),
        json!({"type":"valuation-action","target":{"type":"native-detail"}}),
        json!({"type":"open-native-asset-archive","kind":"archived-accounts"}),
        json!({"type":"open-native-snapshots"}),
    ] {
        assert!(serde_json::from_value::<Command>(retired).is_err());
    }
}

#[test]
fn portfolio_quote_retry_and_missing_rate_require_accepted_current_action_and_grant() {
    let manifest = Manifest::parse(
            r#"{"id":"portfolio","name":"Portfolio","version":"1.0.0","api":"4","slots":["extension-page"],"page_tab":"assets","permissions":["read-portfolio"]}"#,
        )
        .unwrap();
    let action = Interaction::Action {
        id: "retry".into(),
        payload: None,
    };
    let effects = [
        Effect::Command {
            command: Command::RetryPortfolioQuotes {},
        },
        Effect::Command {
            command: Command::OpenMissingPortfolioRate {
                currency: "HKD".into(),
            },
        },
    ];
    assert!(
        Command::OpenMissingPortfolioRate {
            currency: "CNY".into()
        }
        .check_permission(&manifest, &[Permission::ReadPortfolio])
        .is_err()
    );
    let grant = [Permission::ReadPortfolio];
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
        for effect in &effects {
            assert_eq!(
                effect
                    .check_context(&manifest, &grant, &inputs, Some(&action))
                    .is_ok(),
                allowed
            );
            assert!(
                effect
                    .check_context(&manifest, &[], &inputs, Some(&action))
                    .is_err()
            );
            assert!(
                effect
                    .check_context(&manifest, &grant, &inputs, None)
                    .is_err()
            );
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

fn portfolio_value(day: &str) -> Value {
    json!({
        "day":day,"currency":"CNY","net_minor":"0","assets_minor":"0","debt_minor":"0",
        "missing_currencies":[],"archived_account_count":0,"closed_holding_count":0,"quote_refresh":"idle","comparison":null,
        "accounts":{"offset":0,"limit":16,"total":0,"items":[]},
        "holdings":{"offset":0,"limit":16,"total":0,"items":[]},
        "watchlist":[],
        "debts":{"offset":0,"limit":16,"total":0,"items":[]},
        "cash_subtotal":{"minor":null,"missing_currencies":[]},
        "holdings_subtotal":{"minor":null,"missing_currencies":[]},
        "debt_subtotal":{"minor":null,"missing_currencies":[]},
        "has_values":false,
        "unrealized":{"minor":null,"unavailable_count":0},
        "allocation":{"total_minor":"0","debt_minor":"0","excluded_currencies":[],"negative_asset_accounts":0,"negative_balances":{},"by_type":[],"by_currency":[]}
    })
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
fn private_query_and_transaction_use_only_declared_namespace_and_current_owner_action() {
    let mut manifest = manifest();
    let query = json!({"type":"query","id":"tasks","query":{
        "type":"private-rows","table":"tasks","index":"by-day","equals":{"day":"2026-12-06"},
        "page":{"offset":0,"limit":16},"descending":false
    }});
    assert!(
        parse_effect(
            &json!({"effect":query}).to_string(),
            &manifest,
            &[],
            Slot::ExtensionPage
        )
        .is_err()
    );
    manifest.slots.push(Slot::HoldingDetails);
    manifest.private_data = Some(
        serde_json::from_value(json!({
            "version":1,"tables":[{"name":"tasks","fields":[
                {"name":"day","type":"day"},{"name":"done","type":"boolean"}
            ],"indexes":[{"name":"by-day","fields":["day"]}]}]
        }))
        .unwrap(),
    );
    assert!(manifest.check().is_ok());
    let parse = |effect: Value| {
        parse_effect(
            &json!({"effect":effect}).to_string(),
            &manifest,
            &[],
            Slot::ExtensionPage,
        )
    };
    let parsed = parse(query.clone()).unwrap();
    let mut inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    assert!(parsed.check_context(&manifest, &[], &inputs, None).is_ok());
    inputs.scope = Scope::Holding {
        id: "holding".into(),
    };
    assert!(inputs.scope.allowed_for(&manifest, Slot::HoldingDetails));
    assert!(parsed.check_context(&manifest, &[], &inputs, None).is_ok());
    inputs.scope = Scope::Page;
    let mut bad = query;
    bad["query"]["table"] = json!("foreign");
    assert!(parse(bad).is_err());
    let row = json!({"id":"task-id","values":{"day":"2026-12-06","done":false}});
    let result = Interaction::QueryResult {
        id: "tasks".into(),
        query: QueryKind::PrivateRows,
        value: json!({
            "table":"tasks","index":"by-day","equals":{"day":"2026-12-06"},"descending":false,
            "page":{"offset":0,"limit":16,"total":1,"items":[row]}
        }),
    };
    assert!(
        result
            .check(&manifest, &[], &inputs, Slot::ExtensionPage)
            .is_ok()
    );
    let mut detail_inputs = inputs.clone();
    detail_inputs.scope = Scope::Holding {
        id: "holding".into(),
    };
    assert!(
        result
            .check(&manifest, &[], &detail_inputs, Slot::HoldingDetails)
            .is_ok()
    );
    let mut wrong = result.clone();
    let Interaction::QueryResult { value, .. } = &mut wrong else {
        panic!()
    };
    value["page"]["items"][0]["values"]["day"] = json!("2026-12-05");
    assert!(
        wrong
            .check(&manifest, &[], &inputs, Slot::ExtensionPage)
            .is_err()
    );
    let command = json!({"type":"command","command":{"type":"private-transaction","operations":[
        {"type":"insert","table":"tasks","row":row}
    ]}});
    let command_effect = parse(command.clone()).unwrap();
    assert!(
        command_effect
            .check_context(&manifest, &[], &inputs, None)
            .is_err()
    );
    assert!(
        command_effect
            .check_context(&manifest, &[], &inputs, Some(&result))
            .is_err()
    );
    let owner = Interaction::Action {
        id: "insert".into(),
        payload: None,
    };
    assert!(
        command_effect
            .check_context(&manifest, &[], &inputs, Some(&owner))
            .is_ok()
    );
    assert!(
        command_effect
            .check_context(&manifest, &[], &detail_inputs, Some(&owner))
            .is_err()
    );
    let mut wrong = command;
    wrong["command"]["operations"][0]["row"]["values"]["unknown"] = json!(true);
    assert!(parse(wrong).is_err());
    assert!(manifest.private_data.take().is_some());
    assert!(
        result
            .check(&manifest, &[], &inputs, Slot::ExtensionPage)
            .is_err()
    );
}

#[test]
fn spending_queries_are_date_and_scope_bounded() {
    let manifest = manifest();
    let inputs = review();
    let query = |from: &str, to: &str| Effect::Query {
        id: "q".into(),
        query: Query::Spending {
            from: from.into(),
            to: to.into(),
        },
    };
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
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
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
    }
    let mut page = inputs.clone();
    page.scope = Scope::Page;
    assert!(
        query("2026-11-25", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &page, None)
            .is_err()
    );
    assert!(
        query("2026-11-26", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &page, None)
            .is_ok()
    );
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &[], &page, None)
            .is_err()
    );
    page.scope = Scope::Account { id: "cash".into() };
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &page, None)
            .is_err()
    );
}

#[test]
fn record_proposals_are_bounded_declared_and_require_a_direct_current_action() {
    let manifest = manifest();
    let inputs = review();
    let action = Interaction::Action {
        id: "set".into(),
        payload: None,
    };
    let result = Interaction::QueryResult {
        id: "q".into(),
        query: QueryKind::Spending,
        value: json!({}),
    };
    let parse = |value: Value, granted: &[Permission]| {
        parse_effect(&value.to_string(), &manifest, granted, Slot::ReviewSections)
    };
    let output = |records: Value| json!({"effect":{"type":"command","command":{"type":"propose-records","records":records}}});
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
        assert!(parse(output(records), &manifest.permissions).is_err());
    }
    assert!(parse(output(json!([budget])), &[Permission::ReadFinance]).is_err());
    // The kernel validates declared kinds and size. Their owning domain
    // parser, not this wire layer, determines semantic validity of amounts.
    let effect = parse(output(json!([budget])), &manifest.permissions).unwrap();
    assert!(
        effect
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_err()
    );
    assert!(
        effect
            .check_context(&manifest, &manifest.permissions, &inputs, Some(&result))
            .is_err()
    );
    assert!(
        effect
            .check_context(&manifest, &manifest.permissions, &inputs, Some(&action))
            .is_ok()
    );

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
fn health_queries_and_results_respect_inclusive_window_and_declared_series() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadHealthSeries);
    manifest.inputs.health = Some(crate::HealthSpec {
        days: 40,
        series: vec![crate::HealthSeriesKind::Weight],
    });
    let query = |from: &str, to: &str| Effect::Query {
        id: "health".into(),
        query: Query::Health {
            from: from.into(),
            to: to.into(),
        },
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
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
    }
    assert!(
        query("2026-10-28", "2026-10-28")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_ok()
    );
    assert!(
        query("2026-11-06", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_ok()
    );
    assert!(
        query("2026-12-01", "2026-12-06")
            .check_context(&manifest, &[Permission::ReadFinance], &inputs, None)
            .is_err()
    );
    inputs.scope = review().scope;
    assert!(
        query("2026-12-01", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_err()
    );
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_ok()
    );
    let response = |series: Value| Interaction::QueryResult {
        id: "health".into(),
        query: QueryKind::Health,
        value: json!({"from":"2026-12-01","to":"2026-12-05","series":series}),
    };
    assert!(
        response(json!({"weight":[{"day":"2026-12-03","kg":72.0}]}))
            .check(
                &manifest,
                &manifest.permissions,
                &inputs,
                Slot::ReviewSections
            )
            .is_ok()
    );
    assert!(
        response(json!({}))
            .check(
                &manifest,
                &manifest.permissions,
                &inputs,
                Slot::ReviewSections
            )
            .is_ok()
    );
    for series in [
        json!({"weight":[{"day":"2026-12-06","kg":72.0}]}),
        json!({"weight":[{"day":"2026-12-03","kg":0}]}),
        json!({"nutrition":[]}),
    ] {
        assert!(
            response(series)
                .check(
                    &manifest,
                    &manifest.permissions,
                    &inputs,
                    Slot::ReviewSections
                )
                .is_err()
        );
    }
    assert!(
        response(json!({"weight":[]}))
            .check(
                &manifest,
                &[Permission::ReadFinance],
                &inputs,
                Slot::ReviewSections
            )
            .is_err()
    );
    inputs.scope = Scope::Body {
        day: "2026-12-06".into(),
    };
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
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
    assert!(inputs.scope.allowed_for(&manifest, Slot::ExtensionPage));
    assert!(inputs.scope.allows_health_series());
    assert!(!inputs.scope.allowed_for(&manifest, Slot::ReviewSections));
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
        let effect = Effect::Query {
            id: "query".into(),
            query,
        };
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_ok()
        );
        assert!(effect.check_context(&manifest, &[], &inputs, None).is_err());
    }

    let parse = |route: &str, params: Value| {
        parse_effect(
            &json!({"effect":{"type":"command","command":{
                "type":"open-page","route":route,"params":params
            }}})
            .to_string(),
            &manifest,
            &[],
            Slot::ExtensionPage,
        )
    };
    assert!(parse("foreign", json!({"day":"2026-12-06"})).is_err());
    assert!(parse("detail", json!({})).is_err());
    assert!(parse("detail", json!({"day":"2026-12-32"})).is_err());
    let command = parse("detail", json!({"day":"2026-12-06"})).unwrap();
    let event = Interaction::Action {
        id: "open".into(),
        payload: None,
    };
    let reply = Interaction::QueryResult {
        id: "query".into(),
        query: QueryKind::Portfolio,
        value: json!({}),
    };
    assert!(
        command
            .check_context(&manifest, &[], &inputs, Some(&event))
            .is_ok()
    );
    assert!(
        command
            .check_context(&manifest, &[], &inputs, Some(&reply))
            .is_err()
    );
    assert!(
        command
            .check_context(&manifest, &[], &inputs, None)
            .is_err()
    );
}

#[test]
fn portfolio_query_and_response_need_current_scope_and_exact_grant() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadPortfolio);
    let effect = Effect::Query {
        id: "portfolio".into(),
        query: portfolio_query(),
    };
    assert_eq!(portfolio_query().kind(), QueryKind::Portfolio);
    let parse = |grant: &[Permission]| {
        parse_effect(
            &json!({"effect":effect}).to_string(),
            &manifest,
            grant,
            Slot::ExtensionPage,
        )
    };
    assert!(parse(&[Permission::ReadPortfolio]).is_ok());
    assert!(parse(&[Permission::ReadFinance]).is_err());
    let response = Interaction::QueryResult {
        id: "portfolio".into(),
        query: QueryKind::Portfolio,
        value: portfolio_value("2026-12-06"),
    };
    let mut inputs = review();
    assert!(
        effect
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_err()
    );
    assert!(
        response
            .check(
                &manifest,
                &manifest.permissions,
                &inputs,
                Slot::ReviewSections
            )
            .is_err()
    );
    inputs.scope = Scope::Page;
    assert!(
        effect
            .check_context(&manifest, &[Permission::ReadPortfolio], &inputs, None)
            .is_ok()
    );
    assert!(
        response
            .check(
                &manifest,
                &[Permission::ReadPortfolio],
                &inputs,
                Slot::ExtensionPage
            )
            .is_ok()
    );
    // A generic finance grant must not authorize a current portfolio result.
    assert!(
        response
            .check(
                &manifest,
                &[Permission::ReadFinance],
                &inputs,
                Slot::ExtensionPage
            )
            .is_err()
    );
    inputs.scope = Scope::Holding { id: "one".into() };
    assert!(
        effect
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_err()
    );
    inputs.scope = Scope::Tab {
        tab: crate::PageTab::Assets,
    };
    assert!(
        effect
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_ok()
    );
    assert!(
        response
            .check(
                &manifest,
                &manifest.permissions,
                &inputs,
                Slot::ExtensionPage
            )
            .is_ok()
    );
    // A grant absent from the manifest is never enough.
    manifest
        .permissions
        .retain(|grant| *grant != Permission::ReadPortfolio);
    assert!(
        response
            .check(
                &manifest,
                &[Permission::ReadPortfolio],
                &inputs,
                Slot::ExtensionPage
            )
            .is_err()
    );
}

#[test]
fn portfolio_page_request_breaks_old_unit_shape_and_restricts_limit() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadPortfolio);
    let parse = |query: Value| {
        parse_effect(
            &json!({"effect":{"type":"query","id":"portfolio","query":query}}).to_string(),
            &manifest,
            &manifest.permissions,
            Slot::ExtensionPage,
        )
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
    let query = |from: &str, to: &str| Effect::Query {
        id: "history".into(),
        query: Query::PortfolioHistory {
            from: from.into(),
            to: to.into(),
        },
    };
    let mut inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    assert_eq!(
        Query::PortfolioHistory {
            from: "2026-12-06".into(),
            to: "2026-12-06".into()
        }
        .kind(),
        QueryKind::PortfolioHistory
    );
    // 100 inclusive authorized days end on 2026-12-06. A request may use the full
    // granted window, not just the old 90-day request cap.
    assert!(
        query("2026-08-29", "2026-08-29")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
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
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
    }
    assert!(
        query("2026-08-29", "2026-12-06")
            .check_context(
                &manifest,
                &[Permission::ReadPortfolioHistory],
                &inputs,
                None
            )
            .is_ok()
    );
    manifest.inputs.portfolio_history_days = Some(366);
    assert!(
        query("2025-12-06", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_ok()
    );
    assert!(
        query("2025-12-05", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_err()
    );
    assert!(
        query("2026-12-06", "2026-12-06")
            .check_context(&manifest, &[Permission::ReadPortfolio], &inputs, None)
            .is_err()
    );
    inputs.scope = review().scope;
    assert!(
        query("2026-12-01", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_ok()
    );
    assert!(
        query("2026-11-30", "2026-12-05")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_err()
    );
    assert!(
        query("2026-12-01", "2026-12-06")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_err()
    );
    let result = |day: &str| Interaction::QueryResult {
        id: "history".into(),
        query: QueryKind::PortfolioHistory,
        value: json!({"from":day,"to":day,"currency":"CNY","basis":"estimated",
                "points":[{"day":day,"net_minor":null,"missing_currencies":[],"status":"unavailable"}]}),
    };
    assert!(
        result("2026-12-04")
            .check(
                &manifest,
                &[Permission::ReadPortfolioHistory],
                &inputs,
                Slot::ReviewSections
            )
            .is_ok()
    );
    assert!(
        result("2026-12-06")
            .check(
                &manifest,
                &[Permission::ReadPortfolioHistory],
                &inputs,
                Slot::ReviewSections
            )
            .is_err()
    );
    assert!(
        result("2026-12-04")
            .check(
                &manifest,
                &[Permission::ReadPortfolio],
                &inputs,
                Slot::ReviewSections
            )
            .is_err()
    );
    inputs.scope = Scope::Holding {
        id: "holding".into(),
    };
    assert!(
        query("2026-12-04", "2026-12-04")
            .check_context(&manifest, &manifest.permissions, &inputs, None)
            .is_err()
    );
    manifest
        .permissions
        .retain(|p| *p != Permission::ReadPortfolioHistory);
    assert!(manifest.check().is_err());
}

#[test]
fn native_asset_tools_are_closed_enum_and_require_owner_action_and_portfolio_grant() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadPortfolio);
    let inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    let parse = |tool: &str, granted: &[Permission]| {
        parse_effect(
            &json!({"effect":{"type":"command","command":{"type":"open-asset-tool","tool":tool}}})
                .to_string(),
            &manifest,
            granted,
            Slot::ExtensionPage,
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
        let effect = parse(tool, &manifest.permissions).unwrap();
        assert!(parse(tool, &[Permission::ReadPortfolioHistory]).is_err());
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
        assert!(
            effect
                .check_context(
                    &manifest,
                    &manifest.permissions,
                    &inputs,
                    Some(&Interaction::Action {
                        id: "open".into(),
                        payload: None
                    })
                )
                .is_ok()
        );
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
        |from: &str, to: &str, kinds: Vec<RecordType>, search: Option<String>| Effect::Query {
            id: "records".into(),
            query: Query::Records {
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
            },
        };
    let selected = vec![RecordType::Weight];
    let within_history = query("2016-11-29", "2026-12-06", selected.clone(), None);
    assert!(
        within_history
            .check_context(&manifest, &grant, &inputs, None)
            .is_ok()
    );
    assert!(
        query("2016-11-28", "2026-12-06", selected.clone(), None)
            .check_context(&manifest, &grant, &inputs, None)
            .is_err()
    );
    let mut narrower = manifest.clone();
    narrower.inputs.records.as_mut().unwrap().days = 366;
    assert!(
        within_history
            .check_context(&narrower, &grant, &inputs, None)
            .is_err()
    );
    assert!(
        query("2025-12-06", "2026-12-06", selected.clone(), None)
            .check_context(&narrower, &grant, &inputs, None)
            .is_ok()
    );
    assert!(
        query("2026-12-06", "2026-12-07", selected.clone(), None)
            .check_context(&manifest, &grant, &inputs, None)
            .is_err()
    );
    assert!(
        query(
            "2026-12-06",
            "2026-12-06",
            selected.clone(),
            Some("字".repeat(120))
        )
        .check_context(&manifest, &grant, &inputs, None)
        .is_ok()
    );
    for search in ["字".repeat(121), "line\nbreak".into()] {
        assert!(
            query("2026-12-06", "2026-12-06", selected.clone(), Some(search))
                .check_context(&manifest, &grant, &inputs, None)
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
                .check_context(&manifest, &grant, &inputs, None)
                .is_err()
        );
    }
    assert!(
        query("2026-12-06", "2026-12-06", selected.clone(), None)
            .check_context(&manifest, &[Permission::ReadHealthSeries], &inputs, None)
            .is_err()
    );

    let mut inputs = review();
    assert!(
        query("2026-12-01", "2026-12-05", selected.clone(), None)
            .check_context(&manifest, &grant, &inputs, None)
            .is_ok()
    );
    assert!(
        query("2026-11-30", "2026-12-05", selected.clone(), None)
            .check_context(&manifest, &grant, &inputs, None)
            .is_err()
    );
    assert!(
        query("2026-12-01", "2026-12-06", selected.clone(), None)
            .check_context(&manifest, &grant, &inputs, None)
            .is_err()
    );
    let row = |day: &str| {
        json!({"record":{"kind":"weight","id":day,"day":day},"time":null,
            "title":"Weight","summary":{"type":"weight","kg":72.0},"actions":["open"]})
    };
    let result =
        |from: &str, to: &str, kinds: &[RecordType], record: Value| Interaction::QueryResult {
            id: "records".into(),
            query: QueryKind::Records,
            value: json!({"from":from,"to":to,"kinds":kinds,
                "page":{"offset":0,"limit":16,"total":1,"items":[record]}}),
        };
    let history_inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    let history_result = result("2016-11-29", "2026-12-06", &selected, row("2016-11-29"));
    assert!(
        history_result
            .check(&manifest, &grant, &history_inputs, Slot::ExtensionPage)
            .is_ok()
    );
    assert!(
        history_result
            .check(&narrower, &grant, &history_inputs, Slot::ExtensionPage)
            .is_err()
    );
    assert!(
        result("2016-11-28", "2026-12-06", &selected, row("2016-11-29"))
            .check(&manifest, &grant, &history_inputs, Slot::ExtensionPage)
            .is_err()
    );
    let allowed = result("2026-12-01", "2026-12-05", &selected, row("2026-12-03"));
    assert!(
        allowed
            .check(&manifest, &grant, &inputs, Slot::ReviewSections)
            .is_ok()
    );
    assert!(
        allowed
            .check(&manifest, &[], &inputs, Slot::ReviewSections)
            .is_err()
    );
    assert!(
        result("2026-12-01", "2026-12-06", &selected, row("2026-12-06"))
            .check(&manifest, &grant, &inputs, Slot::ReviewSections)
            .is_err()
    );
    assert!(
        result("2026-12-01", "2026-12-05", &selected, row("2026-12-06"))
            .check(&manifest, &grant, &inputs, Slot::ReviewSections)
            .is_err()
    );
    assert!(
        result(
            "2026-12-01",
            "2026-12-05",
            &[RecordType::Meal],
            row("2026-12-03")
        )
        .check(&manifest, &grant, &inputs, Slot::ReviewSections)
        .is_err()
    );
    let single = |day: &str| Interaction::QueryResult {
        id: "record".into(),
        query: QueryKind::Record,
        value: row(day),
    };
    assert!(
        single("2026-12-03")
            .check(&manifest, &grant, &inputs, Slot::ReviewSections)
            .is_ok()
    );
    assert!(
        single("2026-12-06")
            .check(&manifest, &grant, &inputs, Slot::ReviewSections)
            .is_err()
    );
    inputs.scope = Scope::Holding {
        id: "holding".into(),
    };
    assert!(
        single("2026-12-03")
            .check(&manifest, &grant, &inputs, Slot::HoldingDetails)
            .is_err()
    );
    manifest
        .permissions
        .retain(|p| *p != Permission::ReadRecords);
    assert!(manifest.check().is_err());
}

#[test]
fn record_action_requires_read_grant_direct_owner_action_and_exact_available_kind_scope() {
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
    let action = Interaction::Action {
        id: "row".into(),
        payload: None,
    };
    let parse = |record: Value, action: &str, granted: &[Permission]| {
        parse_effect(
            &json!({"effect":{"type":"command","command":{"type":"record-action","record":record,"action":action}}}).to_string(),
            &manifest,granted,Slot::ReviewSections,
        )
    };
    let weight = json!({"kind":"weight","id":"2026-12-04","day":"2026-12-04"});
    let allowed = parse(weight.clone(), "edit", &grant).unwrap();
    assert!(
        allowed
            .check_context(&manifest, &grant, &inputs, Some(&action))
            .is_ok()
    );
    assert!(
        allowed
            .check_context(&manifest, &grant, &inputs, None)
            .is_err()
    );
    assert!(
        allowed
            .check_context(&manifest, &[], &inputs, Some(&action))
            .is_err()
    );
    assert!(parse(weight.clone(), "review", &grant).is_err());
    assert!(parse(weight.clone(), "discard", &grant).is_err());
    let draft = json!({"kind":"draft","id":"draft-1","day":"2026-12-04"});
    let discard = parse(draft.clone(), "discard", &grant).unwrap();
    assert!(
        discard
            .check_context(&manifest, &grant, &inputs, Some(&action))
            .is_ok()
    );
    assert!(
        discard
            .check_context(&manifest, &grant, &inputs, None)
            .is_err()
    );
    assert!(parse(draft, "discard", &[]).is_err());
    assert!(parse(weight.clone(), "delete", &[]).is_err());
    let tomorrow = parse(
        json!({"kind":"weight","id":"2026-12-06","day":"2026-12-06"}),
        "open",
        &grant,
    )
    .unwrap();
    assert!(
        tomorrow
            .check_context(&manifest, &grant, &inputs, Some(&action))
            .is_err()
    );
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
fn portfolio_navigation_commands_need_read_portfolio_and_current_owner_action() {
    let mut manifest = manifest();
    manifest.permissions.push(Permission::ReadPortfolio);
    let inputs = Inputs {
        scope: Scope::Page,
        ..review()
    };
    let action = Interaction::Action {
        id: "open".into(),
        payload: None,
    };
    let response = Interaction::QueryResult {
        id: "portfolio".into(),
        query: QueryKind::Portfolio,
        value: json!({}),
    };
    for kind in ["open-account", "open-holding"] {
        let parse = |id: &str, grants: &[Permission], storage: Option<Value>| {
            let mut output = json!({"effect":{"type":"command","command":{"type":kind,"id":id}}});
            if let Some(storage) = storage {
                output["storage"] = storage;
            }
            parse_effect(&output.to_string(), &manifest, grants, Slot::ExtensionPage)
        };
        for invalid in [
            "",
            " cash",
            "cash ",
            "cash
",
            &"x".repeat(181),
        ] {
            assert!(parse(invalid, &manifest.permissions, None).is_err());
        }
        assert!(parse("资产:银行卡", &[Permission::ReadFinance], None).is_err());
        let effect = parse("资产:银行卡", &manifest.permissions, None).unwrap();
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, Some(&action))
                .is_ok()
        );
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, Some(&response))
                .is_err()
        );
        assert!(
            effect
                .check_context(&manifest, &manifest.permissions, &inputs, None)
                .is_err()
        );
    }
}
