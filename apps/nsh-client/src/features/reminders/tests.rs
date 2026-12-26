use super::{schedule::ahead, *};
use jiff::civil::{date, datetime};
use navi_finance::{
    account::{Account, defaults},
    holdings::{Book, Kind, Quote, Security, Trade},
    journal::{self, Entry, Source, Transaction},
    repository::BalanceCheck,
};
use navi_health::meal::{Day, Meal, MealSlot};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

fn entry(id: &str, at: DateTime, payee: &str) -> Entry {
    Entry {
        id: id.into(),
        at,
        payee: payee.into(),
        note: String::new(),
        source: Source::Manual,
    }
}
fn cash() -> Account {
    Account::parse("资产:现金").unwrap()
}
fn spent(id: &str, at: DateTime, payee: &str) -> Transaction {
    journal::spend(
        entry(id, at, payee),
        &cash(),
        &defaults::expense("餐饮"),
        2_000,
    )
    .unwrap()
}
fn meal(day: Date, slot: MealSlot) -> Meal {
    Meal {
        id: format!("{day}-{slot:?}"),
        day: Day(day),
        logged_at_ms: 0,
        occurrence: Default::default(),
        slot,
        title: None,
        foods: vec![],
        model: None,
        prompt_version: None,
        extension_origin: None,
    }
}
fn rule(value: serde_json::Value) -> Rule {
    let rule: Rule = serde_json::from_value(value).unwrap();
    rule.check().unwrap();
    rule
}
fn reminder(value: serde_json::Value) -> Reminder {
    Reminder::new("r".into(), rule(value))
}
fn times(row: &Reminder, data: &Data) -> Vec<DateTime> {
    ahead(std::slice::from_ref(row), data)
        .into_iter()
        .map(|n| n.at)
        .collect()
}
fn holds(row: &Reminder, data: &Data) -> Result<bool, String> {
    data.holds(row.rule.condition.as_ref().unwrap(), data.now)
}

const NOW: DateTime = datetime(2026, 12, 22, 9, 0, 0, 0); // Tuesday

/// The seven agreed examples, in the exact form the tool accepts.
fn agreed_examples() {
    // 每月 8 号还信用卡，没欠款就不提醒。
    let card = Account::parse("负债:信用卡").unwrap();
    let repay = reminder(
        json!({"title":"还信用卡","when":{"kind":"monthly","day":8,"time":"09:00"},
        "condition":{"kind":"compare","value":{"source":"balance","account":"负债:信用卡"},"op":"ne","than":"0"}}),
    );
    let check = |actual| BalanceCheck {
        id: "c".into(),
        account: card.clone(),
        day: date(2026, 12, 1),
        actual,
        checked_at: datetime(2026, 12, 1, 8, 0, 0, 0),
    };
    let owe = journal::opening(
        entry("o", datetime(2026, 12, 1, 8, 0, 0, 0), ""),
        &card,
        -30_000,
    )
    .unwrap();
    let owing = Data::sample(NOW).ledger(vec![owe.clone()], vec![check(-30_000)]);
    assert_eq!(
        times(&repay, &owing),
        [
            datetime(2027, 1, 8, 9, 0, 0, 0),
            datetime(2027, 2, 8, 9, 0, 0, 0)
        ]
    );
    let text = &ahead(std::slice::from_ref(&repay), &owing)[0].text;
    assert!(text.contains("300") && !text.contains('-'), "{text}");
    let clear = Data::sample(NOW).ledger(vec![], vec![check(0)]);
    assert!(times(&repay, &clear).is_empty());

    // Linked reminders follow the current plan, not every day of the month.
    let linked = reminder(
        json!({"title":"账单到期","when":{"kind":"daily","time":"09:00"},
        "condition":{"kind":"compare","value":{"source":"repayment","account":"负债:信用卡"},"op":"gt","than":"0"}}),
    );
    let plan = navi_finance::plans::Plan {
        terms: navi_finance::plans::Terms::Card {
            statement_day: 18,
            due_day: 8,
        },
        funding: None,
    };
    let scheduled = |entries, archived| {
        Data::sample(NOW)
            .ledger(entries, vec![])
            .plans([(card.clone(), plan.clone())].into(), archived)
    };
    assert_eq!(
        times(&linked, &scheduled(vec![owe.clone()], vec![])),
        times(&repay, &owing)
    );
    let paid = journal::repay(entry("p", NOW, ""), &cash(), &card, 30_000, 0).unwrap();
    assert!(times(&linked, &scheduled(vec![owe.clone(), paid], vec![])).is_empty());
    assert!(times(&linked, &scheduled(vec![owe], vec![card.clone()])).is_empty());

    // 沪深300比成本低5%，而且仓位不到两成。
    let fund = Security::new("index", "沪深300").unwrap();
    let other = Security::new("bond", "债券").unwrap();
    let trade = |s: &Security, quantity| Trade {
        id: s.id.clone(),
        security: s.id.clone(),
        at: datetime(2026, 1, 5, 10, 0, 0, 0),
        kind: Kind::Buy,
        quantity,
        price: 1_000_000,
        amount: 0,
        fee: 0,
        cash: Some(cash()),
    };
    let quote = |s: &Security, day, price| Quote {
        security: s.id.clone(),
        day,
        price,
    };
    let holdings = |price, day| {
        Data::sample(NOW).book(Book {
            securities: vec![fund.clone(), other.clone()],
            trades: vec![trade(&fund, 100_000_000), trade(&other, 900_000_000)],
            quotes: vec![quote(&other, day, 1_000_000), quote(&fund, day, price)],
        })
    };
    let dip = reminder(
        json!({"title":"沪深300","when":{"kind":"change"},"condition":{"kind":"all","of":[
        {"kind":"compare","value":{"source":"cost_change","security":"index"},"op":"lte","than":"-5"},
        {"kind":"compare","value":{"source":"share","security":"index"},"op":"lt","than":"20"}]}}),
    );
    assert_eq!(
        holds(&dip, &holdings(950_000, date(2026, 12, 21))),
        Ok(true)
    );
    assert_eq!(
        holds(&dip, &holdings(960_000, date(2026, 12, 21))),
        Ok(false)
    );
    // An old price is missing evidence, not a signal.
    assert!(holds(&dip, &holdings(950_000, date(2026, 12, 10))).is_err());

    // 本周外卖超过三次。
    let takeaway = reminder(
        json!({"title":"外卖","when":{"kind":"change"},"condition":{"kind":"compare",
        "value":{"source":"spending","measure":"count","period":"week","delivery":true},"op":"gt","than":"3"}}),
    );
    let orders = |n: i8, day: i8| {
        (0..n)
            .map(|i| {
                spent(
                    &format!("d{i}"),
                    datetime(2026, 12, day, 1 + i, 0, 0, 0),
                    "美团外卖",
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        holds(&takeaway, &Data::sample(NOW).ledger(orders(4, 21), vec![])),
        Ok(true)
    );
    assert_eq!(
        holds(&takeaway, &Data::sample(NOW).ledger(orders(3, 21), vec![])),
        Ok(false)
    );
    // Sunday belongs to the week before.
    assert_eq!(
        holds(&takeaway, &Data::sample(NOW).ledger(orders(4, 20), vec![])),
        Ok(false)
    );

    // 21:00 还没记晚饭。
    let dinner = reminder(
        json!({"title":"记晚饭","when":{"kind":"daily","time":"21:00"},"condition":{"kind":"compare",
        "value":{"source":"meals","period":"today","slot":"dinner"},"op":"eq","than":"0"}}),
    );
    let tonight = datetime(2026, 12, 22, 21, 0, 0, 0);
    assert_eq!(times(&dinner, &Data::sample(NOW))[0], tonight);
    let logged = Data::sample(NOW).meals(vec![(meal(date(2026, 12, 22), MealSlot::Dinner), NOW)]);
    assert_eq!(
        times(&dinner, &logged)[0],
        datetime(2026, 12, 23, 21, 0, 0, 0)
    );
    let lunch = Data::sample(NOW).meals(vec![(meal(date(2026, 12, 22), MealSlot::Lunch), NOW)]);
    assert_eq!(times(&dinner, &lunch)[0], tonight);

    // 工资到账：对方是公司的新收入。
    let salary = reminder(
        json!({"title":"工资到账","when":{"kind":"change"},"condition":{"kind":"compare",
        "value":{"source":"income","measure":"sum","period":"today","payee":"示例公司"},"op":"gt","than":"0"}}),
    );
    let income = |payee| {
        Data::sample(NOW).ledger(
            vec![
                journal::receive(
                    entry("s", datetime(2026, 12, 22, 8, 0, 0, 0), payee),
                    &cash(),
                    &defaults::income("工资"),
                    100_000,
                )
                .unwrap(),
            ],
            vec![],
        )
    };
    assert_eq!(holds(&salary, &income("示例公司")), Ok(true));
    assert_eq!(holds(&salary, &income("朋友")), Ok(false));

    // 连续三天没称体重，记录后停止。
    let weigh = reminder(
        json!({"title":"称体重","when":{"kind":"daily","time":"08:00"},"condition":{"kind":"compare",
        "value":{"source":"days_since","record":"weight"},"op":"gte","than":"3"}}),
    );
    assert_eq!(
        times(&weigh, &Data::sample(NOW).weights(&[date(2026, 12, 21)]))[0],
        datetime(2026, 12, 24, 8, 0, 0, 0)
    );
    assert_eq!(
        times(&weigh, &Data::sample(NOW).weights(&[date(2026, 12, 22)]))[0],
        datetime(2026, 12, 25, 8, 0, 0, 0)
    );

    // 明天下午三点打给银行，一次。
    let call = reminder(json!({"title":"打给银行","when":{"kind":"once","at":"2026-12-23T15:00"}}));
    assert_eq!(
        times(&call, &Data::sample(NOW)),
        [datetime(2026, 12, 23, 15, 0, 0, 0)]
    );
    assert!(times(&call, &Data::sample(datetime(2026, 12, 23, 15, 0, 0, 0))).is_empty());
}

fn refused_and_missing() {
    let shape = |v| {
        serde_json::from_value::<Rule>(v)
            .ok()
            .and_then(|r| r.check().err())
    };
    let since = json!({"kind":"compare","value":{"source":"days_since","record":"weight"},"op":"gte","than":"3"});
    assert_eq!(
        shape(json!({"title":"x","when":{"kind":"change"},"condition":since})),
        Some("elapsed_days_need_a_time")
    );
    assert_eq!(
        shape(json!({"title":"x","when":{"kind":"change"}})),
        Some("change_needs_condition")
    );
    assert_eq!(
        shape(json!({"title":"x","when":{"kind":"weekly","days":[],"time":"09:00"}})),
        Some("invalid_weekdays")
    );
    assert!(
        serde_json::from_value::<Rule>(json!({"title":"x","when":{"kind":"change"},"mood":"bad"}))
            .is_err()
    );

    let price = rule(
        json!({"title":"","when":{"kind":"change"},"condition":{"kind":"compare",
        "value":{"source":"price","security":"gone"},"op":"lt","than":"1"}}),
    );
    let refused = tools::draft(price, None, &Data::sample(NOW), &[]).unwrap_err();
    assert!(refused.starts_with("missing_data"), "{refused}");
    let late = rule(json!({"title":"x","when":{"kind":"once","at":"2026-12-22T08:00"}}));
    assert_eq!(
        tools::draft(late, None, &Data::sample(NOW), &[]).unwrap_err(),
        "time_already_passed"
    );

    // A known answer decides; a gap only matters when it could change the result.
    let data = Data::sample(NOW);
    let part = |than: &str| json!({"kind":"compare","value":{"source":"meals","period":"today"},"op":"eq","than":than});
    let gap = json!({"kind":"compare","value":{"source":"weight"},"op":"gt","than":"1"});
    let both = |kind: &str, than: &str| {
        data.holds(
            &serde_json::from_value(json!({"kind":kind,"of":[gap,part(than)]})).unwrap(),
            NOW,
        )
    };
    assert_eq!(both("all", "1"), Ok(false));
    assert!(both("all", "0").is_err());
    assert_eq!(both("any", "0"), Ok(true));
    assert!(both("any", "1").is_err());
}

fn looking_back() {
    let takeaway = rule(
        json!({"title":"外卖","when":{"kind":"change"},"condition":{"kind":"compare",
        "value":{"source":"spending","measure":"count","period":"week","delivery":true},"op":"gte","than":"2"}}),
    );
    // Two orders in each of two weeks: one notice per week, not one per day.
    let orders =
        [8, 9, 15, 17].map(|d| spent(&format!("d{d}"), datetime(2026, 12, d, 12, 0, 0, 0), "外卖"));
    let mut early = orders.to_vec();
    early.push(spent("first", datetime(2026, 11, 1, 12, 0, 0, 0), "超市"));
    let result = past(&takeaway, &Data::sample(NOW).ledger(early, vec![])).unwrap();
    assert_eq!(
        (result.days, result.times, result.last),
        (30, 2, Some(date(2026, 12, 17)))
    );
    // Records start on the 8th, so nothing is claimed before then.
    let result = past(
        &takeaway,
        &Data::sample(NOW).ledger(orders.to_vec(), vec![]),
    )
    .unwrap();
    assert_eq!((result.days, result.times), (14, 2));

    assert_eq!(
        schedule::after_quiet(datetime(2026, 12, 22, 23, 10, 0, 0)),
        datetime(2026, 12, 23, 8, 0, 0, 0)
    );
    assert_eq!(
        schedule::after_quiet(datetime(2026, 12, 22, 7, 59, 0, 0)),
        datetime(2026, 12, 22, 8, 0, 0, 0)
    );
    assert_eq!(schedule::after_quiet(NOW), NOW);
}

fn count(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}

/// Saving never rings; each crossing rings once; actions and pauses hold.
fn life_of_a_rule() {
    let c = db::memory_for_tests();
    let takeaway = json!({"title":"外卖","when":{"kind":"change"},"condition":{"kind":"compare",
        "value":{"source":"spending","measure":"count","period":"week","delivery":true},"op":"gte","than":"2"}});
    let at = |now, n: i8| {
        Data::sample(now).ledger(
            (0..n)
                .map(|i| {
                    spent(
                        &format!("d{i}"),
                        datetime(2026, 12, 21, 1 + i, 0, 0, 0),
                        "外卖",
                    )
                })
                .collect(),
            vec![],
        )
    };
    let run = |data: &Data| {
        let mut rows = load(&c).unwrap();
        check(&c, &mut rows, data).unwrap().0
    };
    put(&c, &reminder(takeaway.clone()), &at(NOW, 2)).unwrap();
    assert!(run(&at(NOW, 2)).is_empty(), "already true when saved");
    assert!(run(&at(NOW, 1)).is_empty());
    let first = run(&at(NOW, 2));
    assert_eq!(first.iter().map(|n| n.at).collect::<Vec<_>>(), [NOW]);
    assert!(run(&at(NOW, 3)).is_empty(), "still true");
    // Next week starts at zero and re-arms it. At night it waits for morning.
    let night = datetime(2026, 12, 28, 23, 0, 0, 0);
    let next = |n: i8| {
        Data::sample(night).ledger(
            (0..n)
                .map(|i| {
                    spent(
                        &format!("e{i}"),
                        datetime(2026, 12, 28, 1 + i, 0, 0, 0),
                        "外卖",
                    )
                })
                .collect(),
            vec![],
        )
    };
    assert!(run(&next(0)).is_empty());
    let morning = datetime(2026, 12, 29, 8, 0, 0, 0);
    assert_eq!(run(&next(2))[0].at, morning);
    assert_eq!(
        run(&next(2))[0].at,
        morning,
        "a waiting notice survives another check"
    );
    assert_eq!(
        count(
            &c,
            "SELECT count(*) FROM reminder_events WHERE state='shown'"
        ),
        1
    );

    assert!(
        run(&next(1)).is_empty(),
        "resolved before quiet hours ended"
    );
    assert_eq!(
        count(
            &c,
            "SELECT count(*) FROM reminder_events WHERE state='planned'"
        ),
        0
    );
    assert_eq!(
        run(&next(2))[0].at,
        morning,
        "a new crossing may be scheduled"
    );

    // Paused rules stay quiet and do not catch up when they return.
    let mut row = load(&c).unwrap().remove(0);
    row.state = State::Paused;
    put(&c, &row, &at(NOW, 1)).unwrap();
    assert!(run(&at(NOW, 2)).is_empty());
    row.state = State::On;
    put(&c, &row, &at(NOW, 2)).unwrap();
    assert!(run(&at(NOW, 2)).is_empty());
    remove(&c, "r").unwrap();
    assert_eq!(count(&c, "SELECT count(*) FROM reminder_events"), 0);

    // A one-off is planned, shown when its time passes, then finished.
    let call = json!({"title":"打给银行","when":{"kind":"once","at":"2026-12-22T15:00"}});
    put(&c, &reminder(call), &Data::sample(NOW)).unwrap();
    assert_eq!(run(&Data::sample(NOW)).len(), 1);
    assert_eq!(
        run(&Data::sample(NOW)).len(),
        1,
        "planning twice keeps one notice"
    );
    let later = Data::sample(datetime(2026, 12, 22, 15, 1, 0, 0));
    assert!(run(&later).is_empty());
    assert_eq!(load(&c).unwrap()[0].state, State::Done);
    // Android writes times without zero seconds.
    let log: Vec<Answer> = serde_json::from_value(json!([
        {"rule":"r","at":"2026-12-22T15:00","action":"missed"},{"rule":"other","at":"2026-12-22T15:00","action":"mute"}])).unwrap();
    assert!(answered(&c, &log).unwrap());
    assert_eq!(events(&c, "r", 5).unwrap()[0].state, "missed");
    remove(&c, "r").unwrap();

    // “Not today” drops today's remaining notice, not tomorrow's.
    put(
        &c,
        &reminder(json!({"title":"喝水","when":{"kind":"daily","time":"21:00"}})),
        &Data::sample(NOW),
    )
    .unwrap();
    let mute: Vec<Answer> =
        serde_json::from_value(json!([{"rule":"r","at":"2026-12-22T09:00","action":"mute"}]))
            .unwrap();
    answered(&c, &mute).unwrap();
    let plan = run(&Data::sample(NOW));
    assert_eq!(plan[0].at, datetime(2026, 12, 23, 21, 0, 0, 0));
    assert_eq!(plan.len(), 60);
    // Making it one-time after it has spoken still allows one more notice.
    run(&Data::sample(datetime(2026, 12, 23, 21, 1, 0, 0)));
    let mut row = load(&c).unwrap().remove(0);
    row.rule.once = true;
    let data = Data::sample(datetime(2026, 12, 23, 21, 2, 0, 0));
    put(&c, &row, &data).unwrap();
    assert_eq!(run(&data).len(), 1);
    assert_eq!(load(&c).unwrap()[0].state, State::On);

    row.rule = rule(
        json!({"title":"","when":{"kind":"change"},"condition":{"kind":"compare",
        "value":{"source":"balance","account":"资产:现金"},"op":"lt","than":"100.5"}}),
    );
    put(&c, &row, &data).unwrap();
    let renamed = Account::parse("资产:钱包").unwrap();
    rename_account(&c, &cash(), &renamed).unwrap();
    assert!(load(&c).unwrap()[0].rule.sentence().contains("钱包"));
    validate(&c).unwrap();
}

#[component]
fn Probe() -> impl IntoElement {
    agreed_examples();
    refused_and_missing();
    looking_back();
    life_of_a_rule();
    text("checked")
}

#[test]
fn rules_speak_on_time_once_and_only_from_known_facts() {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("text:checked").unwrap();
}

/// NSH silently drops ungranted calls on the phone; desktop never notices.
#[test]
fn every_host_call_is_granted() {
    fn walk(dir: &std::path::Path, calls: &mut Vec<String>) {
        for file in std::fs::read_dir(dir).unwrap().flatten() {
            let path = file.path();
            if path.is_dir() {
                walk(&path, calls);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let source = std::fs::read_to_string(&path).unwrap();
                for part in source.split(concat!("host_", "call(")).skip(1) {
                    if let Some(name) = part.trim_start().strip_prefix('"') {
                        calls.extend(name.split('"').next().map(str::to_owned));
                    }
                }
            }
        }
    }
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../../../nsh.json")).unwrap();
    let granted = config["capabilities"]["host"].as_array().unwrap();
    let mut calls = Vec::new();
    walk(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut calls,
    );
    assert!(calls.iter().any(|c| c == "reminders.sync"));
    let missing: Vec<_> = calls
        .iter()
        .filter(|c| !granted.contains(&json!(c)))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
