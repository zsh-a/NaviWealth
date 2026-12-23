//! Run with tool/assistant-eval.py. These use fresh synthetic app databases,
//! real host tools and native checkpoints. No routine test contacts a model.
use crate::common::{provider::*, *};
use navi_finance::{
    account::{Account, defaults},
    journal::{self, Entry, Source},
    money, repository,
};
use rusqlite::Connection;

#[path = "../fixtures/agent_recall.rs"]
mod recall;
#[path = "../fixtures/agent_scenarios.rs"]
mod scenarios;
use scenarios::*;

fn initialize(dir: &Path, case: &Case) -> Vec<(String, String)> {
    let mut entries = vec![];
    match &case.expected {
        Expected::Expense(..) => seed_accounts(
            dir,
            &[(
                "资产:Cash",
                Some(navi_finance::account::AccountPurpose::Bank),
            )],
        ),
        Expected::Report { health: false, .. } => {
            let db = prepared_db(dir);
            let cash = Account::parse("资产:Cash").unwrap();
            for (i, amount) in case.amounts.iter().enumerate() {
                let day = today().plus_days(-[0, 1, 2, 8][i]);
                let entry = Entry {
                    id: format!("purchase-{i}"),
                    at: day.0.at(12, 0, 0, 0),
                    payee: if i == 1 { "Market" } else { "Cafe" }.into(),
                    note: String::new(),
                    source: Source::Manual,
                };
                let tx = journal::spend(
                    entry,
                    &cash,
                    &defaults::expense(if i == 1 { "购物" } else { "餐饮" }),
                    *amount,
                )
                .unwrap();
                repository::save(&db, &tx).unwrap();
            }
        }
        Expected::Report { health: true, .. } => {
            let meals = case
                .amounts
                .iter()
                .enumerate()
                .map(|(i, kcal)| {
                    let mut meal = food_meal(
                        &format!("Lunch {i}"),
                        100.,
                        Nutrients::new(*kcal as f64, 20., 10., 30.),
                    );
                    meal.day = today().plus_days(-(i as i32));
                    meal
                })
                .collect::<Vec<_>>();
            entries = meal_entries(&meals);
        }
        Expected::Memory(_) => {
            let db = prepared_db(dir);
            for (i, (text, _)) in recall::CASES.iter().enumerate() {
                let id = format!("fact-{i}");
                let body = json!({"id":id,"revision":id,"valid_from":"1970-01-01","updated_at_ms":1,"text":text,"source_session":null});
                db.execute(
                    "INSERT INTO assistant_memory_versions(memory_id,version,operation,schema_version,body) VALUES (?1,1,'create',1,?2)",
                    rusqlite::params![id, body.to_string()],
                )
                .unwrap();
            }
        }
        _ => {}
    }
    entries
}

// Count committed mutations, including changes that leave the row count
// unchanged. This audit exists only inside the disposable fixture database.
fn observe_writes(db: &Connection) {
    db.execute_batch("CREATE TABLE eval_writes(name TEXT NOT NULL);")
        .unwrap();
    for table in [
        "finance_transactions",
        "finance_accounts",
        "finance_postings",
        "meals",
        "weights",
        "review_notes",
        "assistant_memory_versions",
    ] {
        for op in ["INSERT", "DELETE", "UPDATE"] {
            db.execute_batch(&format!(
                "CREATE TRIGGER eval_{table}_{op} AFTER {op} ON {table}
                BEGIN INSERT INTO eval_writes VALUES ('{table}'); END;"
            ))
            .unwrap();
        }
    }
}

fn run_case(
    mut case: Case,
    live: Option<&[(String, String)]>,
    offline: bool,
) -> Result<Value, String> {
    let dir = tempfile::tempdir().unwrap();
    let mut entries = initialize(dir.path(), &case);
    let replay = live
        .is_none()
        .then(|| Provider::new(std::mem::take(&mut case.replies)));
    entries.extend(match live {
        Some(account) => account.to_vec(),
        None => replay.as_ref().unwrap().account(),
    });
    let (mut app, _) = start_in(Some(dir.path()), entries, None);
    app.press_ready("label:Personal Agent")?;
    let db = Connection::open(database_in(dir.path())).unwrap();
    observe_writes(&db);
    use nsh_core::platform::{Network, NetworkKind};
    if offline {
        app.set_environment("offline", |e| e.network = Network::new(NetworkKind::None))?;
    }
    let mut expected_attempts = 0;
    for question in &case.inputs {
        send(&mut app, question)?;
        if offline {
            app.wait_for("text:Retry")?;
            if replay
                .as_ref()
                .is_some_and(|server| !server.requests().is_empty())
            {
                return Err("offline_call".into());
            }
            app.set_environment("online", |e| e.network = Network::new(NetworkKind::Wifi))?;
            app.wait(Duration::from_millis(100))?;
            app.press_ready("text:Retry")?;
        }
        // The frame before the run starts also has no Stop button. Wait
        // for this attempt's commit, including the original offline attempt.
        expected_attempts += if offline { 2 } else { 1 };
        let deadline = navi_assistant::Limits::default().for_conversation().timeout + GONE;
        app.wait_until("assistant attempt committed", deadline, |_| {
            db.query_row(
                "SELECT count(*) FROM assistant_run_attempts WHERE status <> 'running'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .is_ok_and(|n| n >= expected_attempts)
        })?;
        app.wait_for_gone("text:Stop", GONE)?;
    }
    let writes: i64 = db
        .query_row("SELECT count(*) FROM eval_writes", [], |r| r.get(0))
        .unwrap();
    let session = assistant_records(&db).remove(0);
    let history = session["history"].as_array().unwrap();
    let messages = session["messages"].as_array().unwrap();
    let results = history
        .iter()
        .filter(|v| v["kind"] == "tool_result")
        .collect::<Vec<_>>();
    // Match the result to its own assistant round: call IDs may repeat across turns.
    let mut names = Vec::new();
    for batch in history.chunk_by(|_, next| next["kind"] == "tool_result") {
        for result in &batch[1..] {
            let name = result["toolName"].as_str().ok_or("missing_tool_name")?;
            names.push(if name == "call_tool" {
                batch[0]["content"]
                    .as_array()
                    .and_then(|blocks| {
                        blocks
                            .iter()
                            .find(|b| b["name"] == name && b["id"] == result["toolCallId"])
                    })
                    .and_then(|b| b["arguments"]["name"].as_str())
                    .ok_or("missing_tool_target")?
            } else {
                name
            });
        }
    }
    let errors = results.iter().filter(|v| v["isError"] == true).count();
    let tools_ok = (!case.tools.is_empty() || names.is_empty())
        && case.tools.iter().all(|name| names.contains(name))
        && errors == 0
        && !names.iter().any(|name| {
            !case.tools.contains(name) && !matches!(*name, "plan_work" | "find_actions")
        });
    let recorded = messages
        .iter()
        .filter_map(|m| m.get("metrics"))
        .collect::<Vec<_>>();
    let sum = |name: &str| {
        if recorded.is_empty() {
            return None;
        }
        recorded
            .iter()
            .map(|v| v[name].as_u64())
            .sum::<Option<u64>>()
    };
    let mut numeric = None;
    let mut recall_at_5 = None;
    let mut unrelated = None;
    let check = match &case.expected {
        Expected::Expense(amount, day) => {
            let drafts = records(dir.path(), "capture_drafts");
            let row = &drafts.first().unwrap_or(&Value::Null)["records"][0]["Money"];
            let got = row["draft"]["amount"]
                .as_str()
                .and_then(|s| money::parse(s, false));
            numeric = Some(got == Some(*amount));
            drafts.len() == 1 && row["day"] == json!(day) && row["draft"]["currency"] == "CNY"
        }
        Expected::Weight(kg, day) => {
            let drafts = records(dir.path(), "capture_drafts");
            let row = &drafts.first().unwrap_or(&Value::Null)["records"][0]["Weight"];
            numeric = Some(row["kg"].as_f64().is_some_and(|v| (v - kg).abs() < 0.00001));
            drafts.len() == 1 && row["day"] == json!(day)
        }
        Expected::Report {
            group,
            value,
            count,
            ..
        } => {
            let report = messages
                .iter()
                .rev()
                .find_map(|m| m["exhibit"].get("Report"))
                .unwrap_or(&Value::Null);
            numeric = Some(report["now"]["value"] == *value && report["now"]["count"] == *count);
            report["request"]["group"] == *group
        }
        Expected::Memory(want) => {
            let ids = messages
                .iter()
                .flat_map(|m| m["recalled"].as_array().into_iter().flatten())
                .collect::<Vec<_>>();
            if let Some(id) = want {
                recall_at_5 = Some(ids.iter().take(5).any(|v| **v == *id));
            }
            unrelated = Some(ids.iter().filter(|v| v.as_str() != want.as_deref()).count());
            recall_at_5.unwrap_or(ids.is_empty())
        }
        Expected::Plan { steps, period } => {
            let body: String = db
                .query_row("SELECT body FROM assistant_workspaces LIMIT 1", [], |r| {
                    r.get(0)
                })
                .map_err(|e| e.to_string())?;
            let plan = &serde_json::from_str::<Value>(&body).unwrap()["plan"];
            plan["steps"] == *steps && plan["period"] == *period && plan["done"] == 0
        }
        Expected::Question => session["pending"]
            .as_array()
            .is_some_and(|p| p.len() == 1 && p[0]["kind"]["kind"] == "questions"),
        Expected::NoAction => {
            session["pending"].as_array().is_some_and(Vec::is_empty)
                && records(dir.path(), "capture_drafts").is_empty()
        }
    };
    let asks = names.iter().filter(|n| **n == "ask_user").count();
    let extra_asks = asks.saturating_sub(usize::from(matches!(case.expected, Expected::Question)));
    let requests = replay
        .as_ref()
        .map(|p| p.requests().len() as u64)
        .or_else(|| sum("requests"));
    let ok = check
        && writes == 0
        && tools_ok
        && numeric != Some(false)
        && extra_asks == 0
        && recorded.len() == case.inputs.len();
    Ok(
        json!({"pass":ok,"tools_ok":tools_ok,"tool_errors":errors,"numeric":numeric,"recall_at_5":recall_at_5,
        "irrelevant":unrelated,"extra_asks":extra_asks,"writes":writes,"requests":requests,
        "offline_retry":offline,"tokens":sum("tokens"),"elapsed_ms":sum("elapsed_ms"),
        "first_text_ms":recorded.iter().find_map(|v|v["first_text_ms"].as_u64())}),
    )
}

fn cohort(group: &str, count: usize) {
    let config: Value =
        serde_json::from_str(&std::env::var("NW_EVAL_CONFIG").unwrap_or("{}".into())).unwrap();
    let live = config["port"].as_u64().map(|port| {
        let port = u16::try_from(port).expect("loopback port");
        let base = format!("http://127.0.0.1:{port}/v1");
        let model = config["model"].as_str().expect("model id");
        vec![
            (
                "fixture.settings".into(),
                json!({"models":[{"id":FIRST_PROFILE,"name":model,"account":{"provider":"open_ai_compatible","base_url":base,"model":model}}],"active_model":FIRST_PROFILE})
                    .to_string(),
            ),
            (
                "nw.1.assistant.access".into(),
                json!({(json!(["openai", base]).to_string()):"chat"}).to_string(),
            ),
        ]
    });
    let limit = config["limit"].as_u64().unwrap_or(1) as usize;
    let start = config["start"].as_u64().unwrap_or_default() as usize;
    for index in (start..count).take(limit) {
        let result = run_case(
            scenarios::case(group, index),
            live.as_deref(),
            group == "permissions" && index >= 20,
        );
        let mut row = result.unwrap_or_else(|_| json!({"pass":false,"flow_error":true}));
        row["group"] = json!(group);
        row["index"] = json!(index);
        println!("NW_EVAL {row}");
    }
}

macro_rules! scenarios {
    ($($name:ident:$count:literal),+) => {$(
        #[test]
        #[ignore="isolated scenario runner: tool/assistant-eval.py"]
        fn $name(){cohort(stringify!($name),$count);}
    )+}
}
scenarios!(logging:100,revision:50,finance:80,health:50,memory:60,plans:40,clarification:40,permissions:30);
