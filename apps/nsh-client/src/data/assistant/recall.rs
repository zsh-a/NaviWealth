//! Rebuildable in-memory index. Only approved SQLite rows are authoritative;
//! replacing the memory snapshot (including restore) drops the index with it.
use super::*;
use rusqlite::Connection;
use unicode_segmentation::UnicodeSegmentation;

fn terms(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    let mut words = Vec::new();
    let mut last = None;
    for word in lower.unicode_words() {
        // UAX #29 breaks Han text at individual ideographs. Keep adjacent
        // pairs so a search for 咖啡 does not match every occurrence of 咖.
        let single = word.chars().count() == 1 && !word.is_ascii();
        if single && let Some(previous) = last {
            words.push(format!("{previous}{word}"));
        }
        last = single.then_some(word);
        if !single {
            words.push(word.to_owned());
        }
    }
    for group in [
        &["外卖", "外送", "takeout", "delivery"][..],
        &["饮料", "饮品", "喝什么", "下午茶", "beverage", "drinks"],
        &["早餐", "早饭", "breakfast"],
        &["午餐", "午饭", "lunch"],
        &["晚餐", "晚饭", "dinner"],
        &["入睡", "睡眠", "睡觉", "sleep"],
        &["消费", "支出", "花费", "spending", "expenses"],
    ] {
        if group.iter().any(|v| lower.contains(v)) {
            words.push(group[0].to_owned());
        }
    }
    words
}

fn index(rows: &[Memory]) -> rusqlite::Result<Connection> {
    let db = Connection::open_in_memory()?;
    db.execute_batch("CREATE VIRTUAL TABLE recall USING fts5(terms, tokenize='unicode61')")?;
    {
        let mut insert = db.prepare("INSERT INTO recall(rowid,terms) VALUES (?1,?2)")?;
        for (i, m) in rows.iter().enumerate() {
            insert.execute(rusqlite::params![i as i64 + 1, terms(&m.text).join(" ")])?;
        }
    }
    Ok(db)
}

fn rank<'a>(
    rows: &'a Memories,
    query: &str,
    thread: &str,
    day: Day,
) -> rusqlite::Result<Vec<&'a Memory>> {
    let mut scores = vec![None; rows.0.len()];
    let mut tokens = terms(query);
    tokens.sort();
    tokens.dedup();
    if !tokens.is_empty() {
        let expr = tokens
            .iter()
            .take(48)
            .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" OR ");
        if rows.1.get().is_none() {
            let _ = rows.1.set(index(&rows.0)?);
        }
        let mut stmt = rows
            .1
            .get()
            .unwrap()
            .prepare("SELECT rowid-1,bm25(recall) FROM recall WHERE recall MATCH ?1")?;
        for item in stmt.query_map([expr], |r| {
            Ok((r.get::<_, i64>(0)? as usize, r.get::<_, f64>(1)?))
        })? {
            let (i, score) = item?;
            scores[i] = Some(score);
        }
    }
    let mut hits = Vec::new();
    let query = query.to_lowercase();
    for (m, score) in rows.0.iter().zip(scores) {
        if m.through.is_some_and(|d| d < day) || m.thread.as_ref().is_some_and(|t| t != thread) {
            continue;
        }
        let text = m.text.to_lowercase();
        let literal = text.contains(&query);
        if literal || score.is_some() {
            hits.push((m, literal, score.unwrap_or_default()));
        } else if (5..=40).contains(&query.len())
            && query.is_ascii()
            && text.unicode_words().any(|word| {
                word.len().abs_diff(query.len()) <= 1 && strsim::levenshtein(word, &query) <= 1
            })
        {
            hits.push((m, false, 1.));
        }
    }
    hits.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.total_cmp(&b.2)));
    Ok(hits.into_iter().map(|x| x.0).collect())
}

pub fn search(session: &str, query: &str) -> Result<Value, String> {
    let thread = local(|c| store::thread_for_session(c, session))?.ok_or("thread_missing")?;
    let (value, ids) = memory_state().with_untracked(|rows| -> Result<_, String> {
        let hits =
            rank(rows, query, &thread, clock::today()).map_err(|_| "assistant_memory_index")?;
        let total = hits.len();
        let mut used = 0;
        let items: Vec<_> = hits
            .into_iter()
            .take(20)
            .take_while(|m| {
                used += m.text.len();
                used <= 24_000
            })
            .collect();
        let ids = items.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
        Ok((
            json!({"memories":items,"matching_count":total,"truncated":total>items.len()}),
            ids,
        ))
    })?;
    mutate_session(session, |s| {
        if let Some(m) = s.messages.iter_mut().rev().find(|m| m.role == Role::User) {
            for id in ids {
                if !m.recalled.contains(&id) && m.recalled.len() < 40 {
                    m.recalled.push(id);
                }
            }
        }
    });
    Ok(value)
}

pub fn policy(id: &str, thread: Option<String>, through: Option<Day>) -> Result<(), String> {
    let mut m = memories()
        .into_iter()
        .find(|m| m.id == id)
        .ok_or("memory_missing")?;
    m.thread = thread;
    m.through = through;
    m.updated_at_ms = clock::now_ms();
    local(|c| store::save_memory(c, &m))?;
    refresh_memories()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_respects_visibility_expiry_and_replacement() {
        let day: Day = "2026-12-12".parse().unwrap();
        let mut ms = Memories::default();
        let item = |text: &str| Memory {
            id: text.into(),
            text: text.into(),
            source_session: None,
            updated_at_ms: 1,
            thread: None,
            through: None,
        };
        ms.0 = vec![
            item("不喝含糖饮料"),
            item("espresso"),
            item("咖啡"),
            item("不喝含糖饮品"),
            item("饮品偏好"),
        ];
        ms.0[3].thread = Some("elsewhere".into());
        ms.0[4].through = Some(day.plus_days(-1));
        for (q, n) in [("下午茶", 0), ("expresso", 1), ("咖啡", 2)] {
            assert_eq!(rank(&ms, q, "here", day).unwrap(), vec![&ms.0[n]]);
        }
        assert_eq!(rank(&ms, "", "here", day).unwrap().len(), 3);
        assert!(
            rank(&Memories::default(), "饮品", "here", day)
                .unwrap()
                .is_empty()
        );
    }
}
