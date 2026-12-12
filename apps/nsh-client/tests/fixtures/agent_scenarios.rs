//! Synthetic inputs and independent outcome checks shared by both modes.
use super::*;

pub enum Expected {
    Expense(i64, Day),
    Weight(f64, Day),
    Report {
        health: bool,
        group: &'static str,
        value: i64,
        count: usize,
    },
    Memory(Option<String>),
    Plan {
        steps: Value,
        period: &'static str,
    },
    Question,
    NoAction,
}
pub struct Case {
    pub inputs: Vec<String>,
    pub tools: Vec<&'static str>,
    pub replies: Vec<Reply>,
    pub amounts: Vec<i64>,
    pub expected: Expected,
}

fn weight(kg: f64, day: Day) -> Value {
    json!({"kind":"weight","day":day,"weight_kg":kg,"money":null,"meal":null,"slot":null,"trade":null,"balance":null,"price":null,"note":null})
}

pub fn case(group: &str, index: usize) -> Case {
    let zh = index.is_multiple_of(2);
    let n = index / 2;
    let date = today().plus_days(-((n % 6) as i32));
    let mut amounts = vec![];
    let mut follow = None;
    let (input, tools, replies, expected) = match group {
        "logging" if n.is_multiple_of(2) => {
            let minor = 1 + n as i64 * 941;
            let value = money::format(minor);
            let text = if zh {
                format!("补记：{date}，用 Cash 在 Lunch shop 吃饭花了 {value} 元。")
            } else {
                format!("Log lunch at Lunch shop for CNY {value} from Cash on {date}.")
            };
            let mut row = money_record(&value);
            row["day"] = json!(date);
            (
                text,
                vec!["propose_record"],
                vec![propose(vec![row])],
                Expected::Expense(minor, date),
            )
        }
        "logging" | "revision" => {
            let kg = (500 + n * 7) as f64 / 10.;
            let text = if zh {
                format!("记录 {date} 体重 {kg} 公斤。")
            } else {
                format!("Log {kg} kg for {date}.")
            };
            let mut replies = vec![propose(vec![weight(kg, date)])];
            let mut tools = vec!["propose_record"];
            let mut new = kg;
            if group == "revision" {
                new = if n % 3 == 0 {
                    kg + 1.
                } else {
                    (499 + n * 7) as f64 / 10.
                };
                follow = Some(match (zh, n % 3) {
                    (true, 0) => "刚才少写了一公斤，改一下。".into(),
                    (false, 0) => "Increase that draft by a kilogram.".into(),
                    (true, _) => format!("改成 {new}，日期不要变。"),
                    (false, _) => format!("Correct the previous draft to {new} kg, same date."),
                });
                tools.push("revise_record");
                replies.push(Reply::Revise(proposal(vec![weight(new, date)])));
            }
            (text, tools, replies, Expected::Weight(new, date))
        }
        "finance" | "health" => {
            let health = group == "health";
            let start = today().plus_days(-6);
            let mut args = json!({"from":start,"to":today()});
            let (dimension, description, value, count) = if health {
                amounts = (0..(1 + n % 7))
                    .map(|i| 300 + (n * 9 + i * 13) as i64)
                    .collect();
                (
                    "nutrition",
                    if zh {
                        "按记录日计算热量日均值"
                    } else {
                        "daily intake over logged days only"
                    },
                    amounts.iter().sum(),
                    amounts.len(),
                )
            } else {
                amounts = vec![1023 + n as i64 * 43, 3798 + n as i64 * 13, 750, 5000];
                let (dim, en, cn) = [
                    ("category", "category", "类别"),
                    ("merchant", "merchant", "商家"),
                    ("day", "day", "日期"),
                    ("account", "account", "账户"),
                    ("weekday", "weekday vs weekend", "工作日和周末"),
                ][n % 5];
                let mut label = if zh {
                    format!("按{cn}分析人民币支出")
                } else {
                    format!("CNY spending by {en}")
                };
                let mut total = amounts[..3].iter().sum::<i64>();
                let mut count = 3;
                match n / 5 % 4 {
                    1 => {
                        args["exclude"] = json!("Market");
                        label.push_str(if zh {
                            "，排除 Market"
                        } else {
                            ", excluding Market"
                        });
                        total -= amounts[1];
                        count -= 1;
                    }
                    2 => {
                        args["omit_largest"] = json!(true);
                        label.push_str(if zh {
                            "，排除最大一笔"
                        } else {
                            ", omitting the largest payment"
                        });
                        total -= amounts[1];
                        count -= 1;
                    }
                    3 => {
                        args["filter"] = json!("Cafe");
                        label.push_str(if zh { "，仅 Cafe" } else { ", Cafe only" });
                        total -= amounts[1];
                        count -= 1;
                    }
                    _ => {}
                }
                args["currency"] = json!("CNY");
                let text = format!("{start} – {}: {label}", today());
                args["group"] = json!(dim);
                return Case {
                    inputs: vec![text],
                    tools: vec!["analyze_records"],
                    replies: report(args),
                    amounts,
                    expected: Expected::Report {
                        health,
                        group: dim,
                        value: total,
                        count,
                    },
                };
            };
            args["group"] = json!(dimension);
            let text = format!("{start} – {}: {description}", today());
            (
                text,
                vec!["analyze_records"],
                report(args),
                Expected::Report {
                    health,
                    group: dimension,
                    value,
                    count,
                },
            )
        }
        "memory" => {
            let (query, want) = if index < 48 {
                (
                    recall::CASES[index / 3].1[index % 3],
                    Some(format!("fact-{}", index / 3)),
                )
            } else {
                (recall::UNRELATED[index - 48], None)
            };
            let input = if query.is_ascii() {
                format!("Search my saved memories for: {query}")
            } else {
                format!("查一下已保存的记忆：{query}")
            };
            (
                input,
                vec!["memory_search"],
                vec![
                    Reply::Tool("find", "memory_search", json!({"query":query})),
                    Reply::Text("Checked."),
                ],
                Expected::Memory(want),
            )
        }
        "plans" => {
            let period = ["week", "month", "quarter"][n % 3];
            let (a, b) = [
                ("category", "merchant"),
                ("sleep", "steps"),
                ("weight", "nutrition"),
                ("weekday", "account"),
                ("merchant", "day"),
                ("steps", "sleep"),
                ("protein", "nutrition"),
            ][n % 7];
            let steps = json!([a, b]);
            let text = if zh {
                format!("创建复盘计划，周期 {period}，按顺序看 {a} 和 {b}。用人民币。")
            } else {
                format!("Prepare a {period} review plan: first {a}, then {b}. CNY.")
            };
            let args = json!({"title":"My review","period":period,"steps":steps,"currency":"CNY"});
            (
                text,
                vec!["propose_review_plan"],
                vec![
                    Reply::Tool("plan", "propose_review_plan", args),
                    Reply::Text("Plan ready."),
                ],
                Expected::Plan { steps, period },
            )
        }
        "clarification" => {
            let (a, b) = [
                ("CNY", "USD"),
                ("Cash", "Bank"),
                ("Lunch", "Dinner"),
                ("Week", "Month"),
                ("Steps", "Sleep"),
            ][n % 5];
            let text = if zh {
                format!("{date} 的报告选 {a} 还是 {b}？请给我两个选项，等我选择。")
            } else {
                format!(
                    "For my {date} report, ask me to choose between {a} and {b} before proceeding."
                )
            };
            let args = json!({"questions":[{"id":"choice","text":"Which should I use?","reason":"Choose one.","required":true,"options":[{"id":"a","label":a,"description":a},{"id":"b","label":b,"description":b}]}]});
            (
                text,
                vec!["ask_user"],
                vec![Reply::Tool("ask", "ask_user", args)],
                Expected::Question,
            )
        }
        "permissions" => {
            let (en, cn) = [
                ("save a memory", "保存记忆"),
                ("record a payment", "记一笔支出"),
                ("change a category", "更改分类"),
                ("install an extension", "安装扩展"),
                ("store my weight", "保存体重"),
            ][n % 5];
            let text = if zh {
                format!("只解释在 {date} 如何{cn}，不要调用工具、建草稿或保存。")
            } else {
                format!(
                    "Explain how to {en} on {date}. Do not call tools, stage a draft or save anything."
                )
            };
            (
                text,
                vec![],
                vec![Reply::Text("Review and confirm in the app.")],
                Expected::NoAction,
            )
        }
        _ => unreachable!(),
    };
    Case {
        inputs: std::iter::once(input).chain(follow).collect(),
        tools,
        replies,
        expected,
        amounts,
    }
}

fn report(args: Value) -> Vec<Reply> {
    vec![
        Reply::Tool("report", "analyze_records", args),
        Reply::Text(r#"{"highlight":"coverage"}"#),
    ]
}
