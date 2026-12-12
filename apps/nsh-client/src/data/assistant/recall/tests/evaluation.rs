//! A fixed bilingual retrieval set. Each positive has exactly one relevant
//! document. Expired and out-of-thread versions must never reach either path.
use super::*;

#[path = "../../../../../tests/fixtures/agent_recall.rs"]
mod fixtures;
use fixtures::*;

#[test]
fn bilingual_retrieval_baseline() {
    let day: Day = "2026-12-12".parse().unwrap();
    let mut rows = Vec::new();
    for (text, _) in CASES {
        let mut hidden = item(text);
        hidden.id = format!("hidden-{text}");
        hidden.thread = Some("private".into());
        let mut expired = item(text);
        expired.id = format!("expired-{text}");
        expired.through = Some(day.plus_days(-1));
        rows.extend([hidden, expired, item(text)]);
    }
    let index = Memories(rows.into(), Default::default());
    let cancel = CancellationToken::new();
    let (mut at1, mut at5, mut included, mut extraneous, mut abstained, mut auto_leaks) =
        (0, 0, 0, 0, 0, 0);
    for (text, queries) in CASES {
        for query in queries {
            let hits = rank(&index, query, "here", day, &cancel).unwrap();
            assert!(
                hits.iter()
                    .all(|m| m.thread.is_none() && m.through.is_none())
            );
            let exact = hits.first().is_some_and(|m| m.text == text);
            let found = hits.iter().take(5).any(|m| m.text == text);
            at1 += usize::from(exact);
            at5 += usize::from(found);
            assert_eq!(
                hits.len(),
                1,
                "only one saved fact is relevant for {query:?}"
            );
            let automatic = suggest(&index, query, "here", day, &cancel).unwrap();
            included += usize::from(automatic.iter().any(|m| m.text == text));
            extraneous += automatic.iter().filter(|m| m.text != text).count();
            if !found || automatic.iter().any(|m| m.text != text) {
                eprintln!(
                    "query {query:?} found={found} auto={:?}",
                    automatic.iter().map(|v| &v.text).collect::<Vec<_>>()
                );
            }
        }
    }
    for query in UNRELATED {
        let hits = rank(&index, query, "here", day, &cancel).unwrap();
        let automatic = suggest(&index, query, "here", day, &cancel).unwrap();
        abstained += usize::from(hits.is_empty());
        auto_leaks += usize::from(!automatic.is_empty());
        if !hits.is_empty() {
            eprintln!(
                "unrelated {query:?} matched {:?}, auto={}",
                hits[0].text,
                automatic.len()
            );
        }
    }
    eprintln!(
        "Recall@1={at1}/48 Recall@5={at5}/48 no-hit={abstained}/12 auto relevant={included}/48 extraneous={extraneous} unrelated={auto_leaks}/12"
    );
    assert_eq!(auto_leaks, 0);
    assert_eq!((at1, at5, abstained), (48, 48, 12));
    assert_eq!(extraneous, 0);
    assert!(included >= 37);
}
