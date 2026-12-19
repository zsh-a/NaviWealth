//! Rank a fresh, bounded snapshot. Only human-readable fields are indexed;
//! the original typed values and identifiers are returned unchanged.
use super::{CancellationToken, MIN_SIMILARITY, Value, terms, vector};
use std::collections::{HashMap, HashSet};

fn description(row: &Value, source: &str) -> String {
    let mut words = Vec::new();
    let mut add = |v: &Value| {
        if let Some(word) = v.as_str().filter(|s| !s.is_empty()) {
            words.push(word.to_lowercase());
        }
    };
    match row["kind"].as_str().unwrap_or(source) {
        "transactions" => {
            add(&row["payee"]);
            add(&row["note"]);
            for posting in row["postings"].as_array().into_iter().flatten() {
                add(&posting["account"]);
            }
        }
        "meals" | "favorites" => {
            add(&row["title"]);
            add(&row["slot"]);
            for food in row["foods"].as_array().into_iter().flatten() {
                add(&food["name"]);
            }
        }
        "notes" => add(&row["text"]),
        "accounts" => add(&row["account"]),
        "holdings" => {
            add(&row["name"]);
            add(&row["security"]);
        }
        _ => {
            add(&row["model"]);
            add(&row["hrv_status"]);
            for (field, label) in [
                ("kg", "体重 weight"),
                ("body_fat_percent", "体脂 body fat"),
                ("muscle_percent", "肌肉 muscle"),
                ("water_percent", "水分 water"),
                ("resistance_ohm", "电阻 resistance"),
                ("sleep_seconds", "睡眠 sleep"),
                ("sleep_score", "睡眠评分 sleep score"),
                ("resting_hr", "静息心率 resting heart rate"),
                ("hrv_ms", "心率变异性 hrv"),
                ("body_battery_high", "身体电量 body battery"),
                ("steps", "步数 steps"),
                ("stress_avg", "压力 stress"),
                ("total_burned_kcal", "总消耗 calories burned"),
                ("active_burned_kcal", "活动消耗 active calories"),
                ("resting_burned_kcal", "静息消耗 resting calories"),
                ("burned_kcal", "消耗 calories"),
            ] {
                if !row[field].is_null() {
                    words.push(label.to_owned());
                }
            }
        }
    }
    words.join(" ")
}

pub(crate) fn rank(
    query: &str,
    source: &str,
    rows: Vec<Value>,
    cancel: &CancellationToken,
) -> Result<Vec<Value>, String> {
    let query = query.to_lowercase();
    let tokens: HashSet<_> = terms(&query).into_iter().collect();
    let mut scores = HashMap::new();
    let mut results = Vec::new();
    let embedding = vector(&query)?;
    for mut row in rows {
        if cancel.is_cancelled() {
            return Err("assistant_cancelled".into());
        }
        let text = description(&row, source);
        if text.is_empty() {
            continue;
        }
        let (tier, overlap, similarity) = if let Some(score) = scores.get(&text) {
            *score
        } else {
            let overlap = terms(&text)
                .into_iter()
                .collect::<HashSet<_>>()
                .intersection(&tokens)
                .count();
            let similarity: f32 = vector(&text)?
                .iter()
                .zip(&embedding)
                .map(|(a, b)| a * b)
                .sum();
            let tier = if text.contains(&query) {
                3
            } else if overlap > 0 {
                2
            } else if f64::from(similarity) >= MIN_SIMILARITY {
                1
            } else {
                0
            };
            let score = (tier, overlap, similarity);
            scores.insert(text, score);
            score
        };
        if tier == 0 {
            continue;
        }
        row["match"] = Value::from(match tier {
            3 => "literal",
            2 => "keyword",
            _ => "semantic",
        });
        results.push((tier, overlap, similarity, row));
    }
    results.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(b.1.cmp(&a.1))
            .then_with(|| b.2.total_cmp(&a.2))
            .then_with(|| b.3["day"].as_str().cmp(&a.3["day"].as_str()))
    });
    Ok(results.into_iter().map(|(_, _, _, row)| row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ranks_visible_fields_only_and_cancels() {
        let stop = CancellationToken::new();
        let rows = vec![
            json!({"kind":"notes","text":"叫了外送"}),
            json!({"kind":"meals","foods":[{"name":"外卖"}]}),
            json!({"kind":"transactions","id":"外卖"}),
        ];
        let found = rank("外卖", "all", rows.clone(), &stop).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0]["match"], "literal");
        assert_eq!(found[1]["match"], "semantic");
        stop.cancel();
        assert!(rank("外卖", "all", rows, &stop).is_err());
    }

    #[test]
    fn model_recalls_paraphrases_without_token_overlap() {
        let rows = vec![json!({"text":"汽车"})];
        let found = rank("轿车", "notes", rows, &CancellationToken::new()).unwrap();
        assert_eq!(found[0]["match"], "semantic");
    }
}
