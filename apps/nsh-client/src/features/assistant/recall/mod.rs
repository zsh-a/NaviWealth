//! Rebuildable in-memory index. Only approved SQLite rows are authoritative;
//! replacing the memory snapshot (including restore) drops the index with it.
use super::*;
mod records;
pub(super) use records::rank as records;
use rusqlite::Connection;
use unicode_segmentation::UnicodeSegmentation;

fn filler(word: &str) -> bool {
    matches!(
        word,
        "a" | "an"
            | "the"
            | "i"
            | "we"
            | "my"
            | "me"
            | "you"
            | "your"
            | "it"
            | "is"
            | "am"
            | "are"
            | "was"
            | "be"
            | "do"
            | "does"
            | "what"
            | "how"
            | "can"
            | "for"
            | "from"
            | "to"
            | "in"
            | "on"
            | "at"
            | "of"
            | "and"
            | "or"
            | "with"
    )
}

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
        if !single && !filler(word) {
            words.push(word.to_owned());
        }
    }
    words
}

/// Static Model2Vec inference: no model download, LLM request or disk cache.
/// An unknown-only input has no direction and cannot be a semantic match.
fn vector(text: &str) -> Result<Vec<f32>, String> {
    use model2vec_rs::model::StaticModel;
    static MODEL: OnceLock<Result<StaticModel, String>> = OnceLock::new();
    let model = MODEL
        .get_or_init(|| {
            StaticModel::from_bytes(
                include_bytes!("../../../../../../third_party/potion-zh-en/tokenizer.json")
                    .as_slice(),
                include_bytes!("../../../../../../third_party/potion-zh-en/model.safetensors")
                    .as_slice(),
                br#"{"normalize":true,"max_length":512}"#,
                None,
            )
            .map_err(|_| "assistant_memory_model".to_owned())
        })
        .as_ref()
        .map_err(Clone::clone)?;
    Ok(model.encode_single(&text.to_lowercase()))
}

fn embedding(text: &str) -> Result<Option<Vec<u8>>, String> {
    let vector = vector(text)?;
    Ok(vector
        .iter()
        .any(|v| *v != 0.)
        .then(|| vector.into_iter().flat_map(f32::to_ne_bytes).collect()))
}

/// Rank the visible observations themselves, not a list of possible questions.
/// Both vectors are normalized by the same local model as memory search.
pub(super) fn observations(query: &str, labels: &[String]) -> Result<Vec<usize>, String> {
    if labels.is_empty() {
        return Ok(Vec::new());
    }
    let keywords = terms(query);
    let query = vector(query)?;
    let mut hits = Vec::new();
    for (i, label) in labels.iter().enumerate() {
        let exact = terms(label).iter().any(|t| keywords.contains(t));
        let similarity: f32 = query.iter().zip(vector(label)?).map(|(a, b)| a * b).sum();
        if exact || f64::from(similarity) >= MIN_SIMILARITY {
            hits.push((i, exact, similarity));
        }
    }
    hits.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.total_cmp(&a.2)));
    Ok(hits
        .into_iter()
        .take(MAX_RELATED)
        .map(|(i, _, _)| i)
        .collect())
}

// Only memory retrieval needs these cross-language bridges: the bundled
// vectors alone miss these paraphrases in the bilingual recall baseline.
// They do not classify a request or apply preferences to records.
fn memory_terms(text: &str) -> Vec<String> {
    let mut words = terms(text);
    let lower = text.to_lowercase();
    for aliases in [
        &["饮料", "饮品", "喝什么", "下午茶", "beverage", "drinks"][..],
        &[
            "控糖",
            "控制糖分",
            "少糖",
            "低糖",
            "无糖",
            "限制糖",
            "low sugar",
            "sugar-free",
        ],
        &["差旅", "出差", "business trip", "travel expenses"],
        &["工资", "薪水", "发薪", "salary", "payday", "paycheck"],
        &[
            "回复语言",
            "回答语言",
            "用中文回答",
            "用英文回答",
            "reply in",
            "replies in",
            "response language",
        ],
        &["早餐", "早饭", "breakfast"],
    ] {
        if aliases.iter().any(|word| lower.contains(word)) {
            words.push(aliases[0].to_owned());
        }
    }
    words
}

fn index(rows: &[Memory], cancel: &CancellationToken) -> Result<Connection, String> {
    let db = sqlite_vec_memory::open().map_err(index_error)?;
    db.execute_batch(
        "CREATE VIRTUAL TABLE recall USING fts5(terms, embedding UNINDEXED, tokenize='unicode61')",
    )
    .map_err(index_error)?;
    {
        let mut insert = db
            .prepare("INSERT INTO recall(rowid,terms,embedding) VALUES (?1,?2,?3)")
            .map_err(index_error)?;
        for (i, m) in rows.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err("assistant_cancelled".into());
            }
            insert
                .execute(rusqlite::params![
                    i as i64 + 1,
                    memory_terms(&m.text).join(" "),
                    embedding(&m.text)?
                ])
                .map_err(index_error)?;
        }
    }
    Ok(db)
}
fn index_error(_: rusqlite::Error) -> String {
    "assistant_memory_index".into()
}

// Semantic matches are suggestions. Limit their number and reject weak
// neighbors even when no other saved memory is closer.
const MIN_SIMILARITY: f64 = 0.42;
const MAX_RELATED: usize = 3;

#[derive(Default, Clone)]
struct Score {
    keyword: Option<f64>,
    similarity: Option<f64>,
}

fn scores(db: &Connection, query: &str, scores: &mut [Score]) -> Result<(), String> {
    let mut tokens = memory_terms(query);
    // A drink choice can depend on a sugar preference, but not every query
    // about sugar is asking for drinks. Expand only in this direction.
    if [
        "喝什么",
        "下午茶",
        "饮品推荐",
        "what to drink",
        "drink ideas",
    ]
    .iter()
    .any(|phrase| query.contains(phrase))
    {
        tokens.push("控糖".into());
    }
    tokens.sort();
    tokens.dedup();
    if !tokens.is_empty() {
        let expr = tokens
            .iter()
            .take(48)
            .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" OR ");
        let mut stmt = db
            .prepare("SELECT rowid-1,bm25(recall) FROM recall WHERE recall MATCH ?1")
            .map_err(index_error)?;
        let mut result = stmt.query([expr]).map_err(index_error)?;
        while let Some(row) = result.next().map_err(index_error)? {
            let id: i64 = row.get(0).map_err(index_error)?;
            scores[id as usize].keyword = Some(row.get(1).map_err(index_error)?);
        }
    }
    if let Some(vector) = embedding(query)? {
        // At most 1,000 rows. Scan the exact vectors, then apply visibility
        // before selecting neighbors. A global top-k could hide allowed hits.
        let mut stmt = db
            .prepare(
                "SELECT rowid-1, 1-vec_distance_cosine(embedding, ?1)
           FROM recall WHERE embedding IS NOT NULL",
            )
            .map_err(index_error)?;
        let mut result = stmt.query([vector]).map_err(index_error)?;
        while let Some(row) = result.next().map_err(index_error)? {
            let id: i64 = row.get(0).map_err(index_error)?;
            scores[id as usize].similarity = row.get(1).map_err(index_error)?;
        }
    }
    Ok(())
}

/// User-initiated comparison of approved memories. Compare like-for-like
/// policies only: keeping one entry must not silently change its scope.
pub(super) fn overlap(
    rows: &Memories,
    thread: &str,
    today: Day,
    ignored: &[(String, String)],
) -> Result<Option<(Memory, Memory)>, String> {
    let mut cache = rows.1.lock().map_err(|_| "assistant_memory_index")?;
    if cache.is_none() {
        *cache = Some(index(&rows.0, &CancellationToken::new())?);
    }
    let mut query = cache
        .as_ref()
        .unwrap()
        .prepare(
            "SELECT b.rowid-1, 1-vec_distance_cosine(a.embedding,b.embedding)
         FROM recall a,recall b WHERE a.rowid=?1 AND b.rowid>a.rowid
         AND a.embedding IS NOT NULL AND b.embedding IS NOT NULL",
        )
        .map_err(index_error)?;
    let mut best = None;
    let mut threshold = 0.82;
    let ignored = ignored
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect::<std::collections::HashSet<_>>();
    for (i, a) in rows.0.iter().enumerate() {
        if !memory::active(a, thread, today) {
            continue;
        }
        let candidates = query
            .query_map([i as i64 + 1], |r| {
                Ok((r.get::<_, i64>(0)? as usize, r.get::<_, f64>(1)?))
            })
            .map_err(index_error)?;
        for candidate in candidates {
            let (j, score) = candidate.map_err(index_error)?;
            let b = &rows.0[j];
            if score > threshold
                && memory::active(b, thread, today)
                && a.thread == b.thread
                && a.through == b.through
                && a.preference == b.preference
                && !ignored.contains(&(a.id.as_str(), b.id.as_str()))
            {
                best = Some((a, b));
                threshold = score;
            }
        }
    }
    Ok(best.map(|(a, b)| (a.clone(), b.clone())))
}

#[cfg(test)]
fn rank<'a>(
    rows: &'a Memories,
    query: &str,
    thread: &str,
    day: Day,
    cancel: &CancellationToken,
) -> Result<Vec<&'a Memory>, String> {
    matches(rows, query, thread, day, cancel, false, &[])
}

/// Automatic suggestions need stronger evidence than an explicit tool search.
/// A single common word ("the", "my", etc.) must never attach a memory.
pub(super) fn suggest(
    rows: &Memories,
    query: &str,
    thread: &str,
    day: Day,
    cancel: &CancellationToken,
) -> Result<Vec<Memory>, String> {
    let mut seen = std::collections::HashSet::new();
    Ok(matches(rows, query, thread, day, cancel, true, &[])?
        .into_iter()
        .filter(|m| seen.insert(m.text.to_lowercase()))
        .take(3)
        .cloned()
        .collect())
}
fn matches<'a>(
    rows: &'a Memories,
    query: &str,
    thread: &str,
    day: Day,
    cancel: &CancellationToken,
    automatic: bool,
    excluded: &[String],
) -> Result<Vec<&'a Memory>, String> {
    let query = query.to_lowercase();
    let mut signals = vec![Score::default(); rows.0.len()];
    if !rows.0.is_empty() && !query.is_empty() {
        let mut cache = rows.1.lock().map_err(|_| "assistant_memory_index")?;
        if cache.is_none() {
            *cache = Some(index(&rows.0, cancel)?);
        }
        scores(cache.as_ref().unwrap(), &query, &mut signals)?;
    }
    let mut hits = Vec::new();
    for (m, score) in rows.0.iter().zip(signals) {
        // An excluded literal match must not suppress an eligible semantic hit.
        if (automatic && m.rule.is_some())
            || !memory::active(m, thread, day)
            || excluded.iter().any(|id| id == m.receipt_id())
        {
            continue;
        }
        let text = m.text.to_lowercase();
        let similarity = score.similarity.unwrap_or_default();
        let related = similarity >= MIN_SIMILARITY;
        let tier = if text.contains(&query) {
            4
        } else if score.keyword.is_some() {
            if related { 3 } else { 2 }
        } else if (5..=40).contains(&query.len())
            && query.is_ascii()
            && text.unicode_words().any(|word| {
                word.len().abs_diff(query.len()) <= 1 && strsim::levenshtein(word, &query) <= 1
            })
        {
            1
        } else if related {
            0
        } else {
            continue;
        };
        if automatic
            && (query.trim().is_empty() || filler(&query) || (tier < 3 && similarity < 0.62))
        {
            continue;
        }
        hits.push((m, tier, score.keyword.unwrap_or_default(), similarity));
    }
    hits.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| {
                (b.0.preference && !query.is_empty()).cmp(&(a.0.preference && !query.is_empty()))
            })
            .then(a.2.total_cmp(&b.2))
            .then(b.3.total_cmp(&a.3))
    });
    // If both the vocabulary and the meaning agree, avoid disclosing
    // neighbors supported by just one of them (short trips vs short replies).
    if hits.iter().any(|hit| hit.1 >= 3) {
        hits.retain(|hit| hit.1 >= 3);
    }
    let lexical = hits.partition_point(|h| h.1 > 0);
    hits.truncate(lexical + MAX_RELATED);
    Ok(hits.into_iter().map(|x| x.0).collect())
}

pub(super) enum Lookup<'a> {
    Task(String),
    Search(&'a Value),
}

pub(super) async fn search(
    session: &str,
    lookup: Lookup<'_>,
    generation: u64,
    cancel: &CancellationToken,
) -> Result<Value, String> {
    let automatic = matches!(lookup, Lookup::Task(_));
    let (query, offset, limit, budget) = match lookup {
        Lookup::Task(query) => (query, 0, MAX_RELATED, 6_000),
        Lookup::Search(args) => (
            args["query"]
                .as_str()
                .ok_or("invalid_tool_arguments")?
                .trim()
                .to_owned(),
            assistant_tools::offset(args)?,
            20,
            24_000,
        ),
    };
    if query.len() > 2000 {
        return Err("invalid_tool_arguments".into());
    }
    if cancel.is_cancelled() {
        return Err("assistant_cancelled".into());
    }
    let thread = local(|c| store::thread_for_session(c, session))?.ok_or("thread_missing")?;
    // The owner can open a different thread while the original turn is running.
    let (owner, excluded) = state()
        .with_untracked(|s| {
            let running = s.sessions.iter().find(|item| item.id == session)?;
            let request = &s.active.as_ref()?.start.turn_id;
            let message = running.messages.iter().rev().find(|m| &m.id == request)?;
            let excluded = message
                .turn_context
                .as_ref()
                .map(|turn| turn.excluded.clone())
                .unwrap_or_default();
            Some((message.id.clone(), excluded))
        })
        .ok_or("owner_message_missing")?;
    let day = clock::today();
    let snapshot = memory_state().get_untracked();
    let version = snapshot.1.clone();
    let stop = cancel.clone();
    let (value, ids) = blocking(move || -> Result<_, String> {
        let hits = matches(&snapshot, &query, &thread, day, &stop, automatic, &excluded)?;
        let total = hits.len();
        let mut used = 0;
        let items: Vec<_> = hits
            .into_iter()
            .skip(offset)
            .take(limit)
            .take_while(|m| {
                used += m.text.len();
                used <= budget
            })
            .collect();
        let ids = items
            .iter()
            .map(|m| m.receipt_id().to_owned())
            .collect::<Vec<_>>();
        if automatic {
            return Ok((json!(items), ids));
        }
        Ok((
            json!({"memories":items,"matching_count":total,"truncated":total>offset+items.len(),
                "next_offset":(offset+items.len()<total).then(||offset+items.len())}),
            ids,
        ))
    })
    .await
    .map_err(|_| "assistant_memory_index")??;
    // Restore, an owner edit or cancellation may have won during inference.
    if cancel.is_cancelled()
        || day != clock::today()
        || !memory_state().with_untracked(|rows| Arc::ptr_eq(&version, &rows.1))
        || !state().with_untracked(|s| s.is_running(session, generation))
    {
        return Err("assistant_cancelled".into());
    }
    mutate_session(session, |s| {
        if let Some(m) = s.messages.iter_mut().rev().find(|m| m.id == owner) {
            for id in ids {
                context::remember(&mut m.recalled, &id);
            }
        }
    });
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    mod evaluation;
    fn item(text: &str) -> Memory {
        Memory {
            rule: None,
            preference: false,
            revision: text.into(),
            valid_from: "1970-01-01".parse().unwrap(),
            id: text.into(),
            text: text.into(),
            source_session: None,
            updated_at_ms: 1,
            thread: None,
            through: None,
        }
    }
    #[test]
    fn meal_task_finds_an_existing_instruction_without_a_saved_skill() {
        let preference = item("餐食记录需要自动根据支出金额自动计算重量");
        let rows = Memories(
            vec![item("每月分析投资收益"), preference.clone()].into(),
            Default::default(),
        );
        let hits = suggest(
            &rows,
            "午餐 餐食 称重 单价",
            "main",
            "2026-12-12".parse().unwrap(),
            &CancellationToken::new(),
        )
        .unwrap();
        assert_eq!(hits, [preference]);
    }

    #[test]
    fn semantic_review_is_limited_to_matching_policies_and_explicit_choices() {
        let day: Day = "2026-12-12".parse().unwrap();
        let first = item("My monthly coffee budget is 300.");
        let second = item("My monthly coffee budget is 250.");
        let mut hidden = first.clone();
        hidden.thread = Some("private".into());
        let mut expired = first.clone();
        expired.through = Some(day.plus_days(-1));
        let mut other = first.clone();
        other.preference = true;
        let saved = Memories(
            vec![first.clone(), hidden, expired, other, second.clone()].into(),
            Default::default(),
        );
        assert_eq!(
            overlap(&saved, "here", day, &[]).unwrap(),
            Some((first.clone(), second.clone()))
        );
        assert_eq!(
            overlap(&saved, "here", day, &[(first.id, second.id)]).unwrap(),
            None
        );
    }

    #[test]
    fn semantic_neighbors_are_bounded_and_scoped_before_selection() {
        let day: Day = "2026-12-12".parse().unwrap();
        let stop = CancellationToken::new();
        let mut hidden = item("住房费用明细");
        hidden.thread = Some("other".into());
        let mut expired = item("住房费用变更");
        expired.through = Some(day.plus_days(-1));
        let rows = vec![
            hidden,
            expired,
            item("每月房租八千元"),
            item("晚上经常失眠"),
            item("我喜欢素食"),
            item("最近在控制糖分"),
        ];
        let ms = Memories(rows.into(), Default::default());
        for (query, i) in [("住房费用", 2), ("睡眠质量", 3), ("不吃肉", 4)] {
            let words = terms(query);
            assert!(!terms(&ms.0[i].text).iter().any(|w| words.contains(w)));
            assert_eq!(
                rank(&ms, query, "here", day, &stop).unwrap()[0],
                &ms.0[i],
                "{query}"
            );
        }
        assert_eq!(
            rank(&ms, "下午茶喝什么", "here", day, &stop).unwrap()[0],
            &ms.0[5]
        );
        for query in ["护照", "天气预报", "🪐"] {
            assert!(
                rank(&ms, query, "here", day, &stop).unwrap().is_empty(),
                "{query}"
            );
        }
        let pair = Memories(
            vec![item("住房费用"), item("每月房租八千元")].into(),
            Default::default(),
        );
        let hits = matches(
            &pair,
            "住房费用",
            "here",
            day,
            &stop,
            false,
            &["住房费用".into()],
        )
        .unwrap();
        assert_eq!(hits, vec![&pair.0[1]]);
        let repeated = Memories(vec![item("每月房租八千元"); 8].into(), Default::default());
        assert_eq!(
            rank(&repeated, "住房费用", "here", day, &stop)
                .unwrap()
                .len(),
            MAX_RELATED
        );
        assert_eq!(
            rank(&repeated, "房租", "here", day, &stop).unwrap().len(),
            8
        );
    }

    #[test]
    fn search_respects_visibility_expiry_and_replacement() {
        let day: Day = "2026-12-12".parse().unwrap();
        let stop = CancellationToken::new();
        let mut rows = vec![
            item("不喝含糖饮料"),
            item("espresso"),
            item("咖啡"),
            item("不喝含糖饮品"),
            item("饮品偏好"),
        ];
        rows[3].thread = Some("elsewhere".into());
        rows[4].through = Some(day.plus_days(-1));
        let ms = Memories(rows.into(), Default::default());
        for (q, n) in [("下午茶", 0), ("expresso", 1), ("咖啡", 2)] {
            assert_eq!(rank(&ms, q, "here", day, &stop).unwrap(), vec![&ms.0[n]]);
        }
        assert_eq!(rank(&ms, "", "here", day, &stop).unwrap().len(), 3);
        assert!(
            rank(&Memories::default(), "饮品", "here", day, &stop)
                .unwrap()
                .is_empty()
        );
    }
}
