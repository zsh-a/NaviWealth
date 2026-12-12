//! Owner-managed memories and explicit updates.
use super::*;
impl MemoryRule {
    pub fn label(&self) -> String {
        match self {
            Self::ExcludeSpending { term } => format!(
                "{} {term}",
                copy("Exclude from spending by default:", "支出分析默认排除：")
            ),
            Self::Brief => copy("Prefer brief replies", "默认简短回答"),
            Self::Detailed => copy("Prefer detailed replies", "默认详细回答"),
        }
    }
    pub fn style(&self) -> bool {
        matches!(self, Self::Brief | Self::Detailed)
    }
}

pub fn memory_usage(memory: &Memory) -> Result<(i64, Option<Day>), String> {
    let (uses, last) = local(|c| store::memory_usage(c, memory.receipt_id()))?;
    Ok((uses, last.map(clock::day_of)))
}

pub fn memories() -> Vec<Memory> {
    memory_state().with(|s| s.0.to_vec())
}

/// Settings needs the count, not a copy of every saved memory.
pub fn memory_count() -> usize {
    reads().memory_count.get()
}

fn normalized(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

// Similar language is a reason to ask, never proof that two facts are equal.
// Overlapping character pairs also work with unsegmented Chinese text.
fn pairs(text: &str) -> std::collections::HashSet<(char, char)> {
    let chars = text
        .chars()
        .map(|c| if c.is_ascii_digit() { '#' } else { c });
    chars.clone().zip(chars.skip(1)).collect()
}

fn similarity(a: &std::collections::HashSet<(char, char)>, text: &str) -> usize {
    let b = pairs(text);
    let shared = a.intersection(&b).count();
    if shared < 3 {
        return 0;
    }
    200 * shared / (a.len() + b.len())
}

/// Similar wording with different amounts or opposite polarity requires
/// an owner choice, rather than attaching both versions as facts.
pub(super) fn ambiguous(a: &str, b: &str) -> bool {
    let a = normalized(a);
    let b = normalized(b);
    let digits = |s: &str| {
        s.split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let negative = |s: &str| {
        s.contains(['不', '没', '无'])
            || s.split_whitespace()
                .any(|w| matches!(w, "no" | "not" | "never" | "avoid" | "don't" | "without"))
    };
    (digits(&a) != digits(&b) || negative(&a) != negative(&b)) && similarity(&pairs(&a), &b) >= 60
}

pub(super) fn active(m: &Memory, topic: &str, today: Day) -> bool {
    m.thread.as_deref().is_none_or(|t| t == topic) && m.through.is_none_or(|day| day >= today)
}

pub fn active_preferences() -> Vec<String> {
    let topic = selected_thread().unwrap_or_else(|| MAIN_THREAD_ID.into());
    let today = clock::today();
    memory_state().with(|rows| {
        rows.0
            .iter()
            .filter(|m| m.preference && active(m, &topic, today))
            .take(3)
            .map(|m| m.text.clone())
            .collect()
    })
}

pub async fn review_overlap(
    ignored: Vec<(String, String)>,
) -> Result<Option<(Memory, Memory)>, String> {
    let rows = memory_state().get_untracked();
    let version = rows.1.clone();
    let topic = selected_thread().unwrap_or_else(|| MAIN_THREAD_ID.into());
    let today = clock::today();
    let result = blocking(move || recall::overlap(&rows, &topic, today, &ignored))
        .await
        .map_err(|_| "assistant_memory_index")??;
    if clock::today() != today
        || !memory_state().with_untracked(|rows| Arc::ptr_eq(&version, &rows.1))
    {
        return Err(copy(
            "Memories changed. Check again.",
            "记忆已变更，请重新核对。",
        ));
    }
    Ok(result)
}

/// Refuse stale dialogs after edits, restore, or expiration at midnight.
pub fn resolve_overlap(keep: &Memory, remove: &Memory) -> Result<(), String> {
    let topic = selected_thread().unwrap_or_else(|| MAIN_THREAD_ID.into());
    let day = clock::today();
    edit(|tx| {
        let rows = store::memories(tx)?;
        if keep.id == remove.id
            || keep.thread != remove.thread
            || ![keep, remove]
                .iter()
                .all(|m| active(m, &topic, day) && rows.contains(m))
        {
            return Err(copy(
                "Memories changed. Check again.",
                "记忆已变更，请重新核对。",
            ));
        }
        store::delete_memory(tx, &remove.id)
    })
}

pub fn clear_expired(selected: &[Memory]) -> Result<(), String> {
    let today = clock::today();
    edit(|tx| {
        let rows = store::memories(tx)?;
        for m in selected {
            if m.through.is_none_or(|end| end >= today) || !rows.contains(m) {
                return Err(copy(
                    "Memories changed. Check again.",
                    "记忆已变更，请重新核对。",
                ));
            }
            store::delete_memory(tx, &m.id)?;
        }
        Ok(())
    })
}

pub fn related_memory(text: &str, rule: Option<&MemoryRule>) -> Option<Memory> {
    let topic = selected_thread().unwrap_or_else(|| MAIN_THREAD_ID.into());
    let today = clock::today();
    let key = normalized(text);
    let pairs = pairs(&key);
    memory_state().with_untracked(|s| {
        let mut best = None;
        let mut best_score = 0;
        for m in s.0.iter().filter(|m| active(m, &topic, today)) {
            let saved = normalized(&m.text);
            if key == saved {
                return (m.rule.as_ref() != rule).then(|| m.clone());
            }
            if rule.is_some_and(MemoryRule::style) && m.rule.as_ref().is_some_and(MemoryRule::style)
            {
                return Some(m.clone());
            }
            let confidence = similarity(&pairs, &saved);
            if confidence >= 60 && confidence > best_score {
                best = Some(m);
                best_score = confidence;
            }
        }
        best.cloned()
    })
}

pub(super) fn already_saved(
    text: &str,
    rule: Option<&MemoryRule>,
    session: &str,
) -> Result<bool, String> {
    let topic = local(|c| store::thread_for_session(c, session))?.ok_or("thread_missing")?;
    let key = normalized(text);
    let today = clock::today();
    Ok(memory_state().with_untracked(|s| {
        s.0.iter().any(|m| {
            active(m, &topic, today) && normalized(&m.text) == key && m.rule.as_ref() == rule
        })
    }))
}

fn persist(
    c: &rusqlite::Connection,
    previous: Option<&Memory>,
    mut next: Memory,
) -> Result<(), String> {
    let rows = store::memories(c)?;
    if previous.is_some_and(|old| !rows.contains(old)) {
        return Err(copy(
            "Memory changed. Review it again.",
            "记忆已变更，请重新核对。",
        ));
    }
    let key = normalized(&next.text);
    let today = clock::today();
    if next.through.is_none_or(|day| day >= today)
        && rows.iter().any(|m| {
            m.id != next.id
                && m.thread == next.thread
                && m.through.is_none_or(|day| day >= today)
                && normalized(&m.text) == key
        })
    {
        return Err(copy("This memory is already saved.", "已保存相同的记忆。"));
    }
    next.updated_at_ms = clock::now_ms();
    store::save_memory(c, &next)
}

pub(super) fn write(
    c: &rusqlite::Connection,
    text: &str,
    previous: Option<&Memory>,
    source: Option<&str>,
    rule: Option<MemoryRule>,
) -> Result<(), String> {
    let next = Memory {
        id: previous.map(|m| m.id.clone()).unwrap_or_else(id),
        revision: previous.and_then(|m| {
            if m.text == text.trim() && m.rule == rule {
                m.revision.clone()
            } else {
                Some(id())
            }
        }),
        preference: rule.is_some() || previous.is_some_and(|m| m.preference),
        rule,
        text: text.trim().into(),
        thread: previous.and_then(|m| m.thread.clone()),
        through: previous.and_then(|m| m.through),
        source_session: source.map(str::to_owned),
        updated_at_ms: 0,
    };
    persist(c, previous, next)
}

pub fn set_memory_policy(
    old: &Memory,
    thread: Option<String>,
    through: Option<Day>,
    preference: bool,
) -> Result<(), String> {
    let next = Memory {
        thread,
        rule: if preference { old.rule.clone() } else { None },
        revision: if !preference && old.rule.is_some() {
            Some(id())
        } else {
            old.revision.clone()
        },
        through,
        preference,
        ..old.clone()
    };
    edit(|tx| persist(tx, Some(old), next))
}

fn edit(change: impl FnOnce(&rusqlite::Connection) -> Result<(), String>) -> Result<(), String> {
    local(|c| {
        let tx = c.unchecked_transaction().map_err(|_| "assistant_storage")?;
        change(&tx)?;
        tx.commit().map_err(|_| "assistant_storage".into())
    })?;
    refresh_memories()
}

pub fn save_memory(text: String, previous: Option<Memory>) -> Result<(), String> {
    let rule = previous
        .as_ref()
        .filter(|m| m.text == text.trim())
        .and_then(|m| m.rule.clone());
    edit(|tx| write(tx, &text, previous.as_ref(), None, rule))
}
pub fn delete_memory(id: &str) -> Result<(), String> {
    local(|c| store::delete_memory(c, id))?;
    refresh_memories()
}
pub(super) fn refresh_memories() -> Result<(), String> {
    let memories = local(store::memories)?;
    memory_state().set(Memories(memories.into(), Default::default()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_asks_about_changes_but_never_normalizes_away_amounts_or_negation() {
        for (old, new) in [
            ("每月咖啡预算是250元", "每月咖啡预算是300元"),
            ("我喜欢吃辣", "我不喜欢吃辣"),
            ("I prefer short replies", "I prefer shorter replies"),
        ] {
            let old = normalized(old);
            let new = normalized(new);
            assert_ne!(old, new);
            assert!(similarity(&pairs(&old), &new) >= 60);
            if !old.starts_with("i prefer") {
                assert!(ambiguous(&old, &new));
            }
        }
        assert_eq!(normalized("  LIGHT   Roast "), normalized("light roast"));
        assert!(similarity(&pairs("我喜欢喝咖啡"), "我喜欢看电影") < 60);
    }
}
