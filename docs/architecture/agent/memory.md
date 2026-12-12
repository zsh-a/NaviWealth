# Saved memory

A conversation summary belongs to one [context segment](context.md). A saved memory is a separately approved item with its own scope and lifetime.

```mermaid
flowchart LR
    Rows["Owner-approved SQLite rows"] --> FTS["FTS5 · keywords"]
    Rows --> Vec["Model2Vec + sqlite-vec"]
    FTS --> Rank["Scope, expiry and ranking"]
    Vec --> Rank
    Rank --> Suggest["Composer suggestions"]
    Rank --> Tool["Permitted tool results"]
    Suggest -->|Selected on Send| Request["Configured model"]
    Tool -->|Returned text| Request
```

## Approval and scope

Only owner-confirmed memories are eligible for `memory_search`. The owner can restrict an item to one thread or give it a seven-day lifetime. Expiry excludes it from retrieval without deleting it. Pausing memory in a conversation removes both search and proposal tools for new runs; existing messages and provider history remain.

A model's `propose_memory` only stages a suggestion. Confirmation saves the memory and removes the proposal atomically. **Saved memories** filters active preferences and expired items; preference labels are owner-controlled.

### Defaults

An explicit standing preference can propose a brief or detailed reply style, or a literal spending exclusion. **Save default** shows the exact rule before approval. Only the current turn’s selected, unexpired versions apply. Topic-specific reply style takes precedence over global style.

The host applies spending exclusions to new `analyze_records` reports and proposed plans; a selected report inherits its displayed filters instead. Explicit `exclude` (including an empty string) or `reset` overrides defaults. Memory search alone never changes a calculation. Editing the text manually removes the associated rule. Recall settings show usage for that version in retained conversations. Conflicting suggestions with similar wording and different numbers or polarity start unchecked and disable extra lookup.

### Memory changes

Case and whitespace variants with the same rule as an active saved memory in scope do not create new proposals. Similar character pairs (with digits masked) can prompt a choice to update or save separately. This is a suggestion, not a semantic contradiction detector. Updates recheck the original row and keep its identity, preference label, thread and expiry. Changing text invalidates old retrieval receipts so they never present replacement text as a past result.

**Check similar memories** compares active entries visible to this thread with the same scope, expiry and preference label, offering the closest pair above 0.82 cosine similarity. The owner can keep both or delete one. Clearing expired items requires separate confirmation. Both actions recheck the displayed rows within a transaction.

## Retrieval on the phone

### Hybrid retrieval

Approved SQLite rows are authoritative. A worker builds a disposable in-memory FTS5 index and 256-dimensional vectors using the [bundled Chinese/English Model2Vec subset](../../../third_party/potion-zh-en/VENDORED.md). Only this connection loads the statically linked sqlite-vec functions. There is no embedding request, vector file or separate index backup. Returned memory text still goes to the owner-selected model during a tool call. If a strong keyword and semantic match exists, search excludes weaker single-signal neighbors. Semantic fallback remains available when no such match exists.

### Ranking

Literal matches precede keyword hits (BM25, with semantically supported hits first), short ASCII typo matches and at most three additional cosine matches at or above 0.42. Keyword retrieval uses Unicode segmentation, adjacent Han pairs and limited bilingual aliases. Drink suggestions also look for sugar preferences. Similarity indicates topic, not agreement.

Automatic suggestions use a stricter similarity threshold for semantic-only hits and suppress them when a stronger keyword match exists. For nonempty queries, an explicit preference wins within the same relevance tier. Empty queries preserve recency. Scope and expiry apply before selection.

A lookup returns at most 20 items and 24,000 text bytes. Each owner message retains up to 40 distinct returned version IDs for inspection.

### Invalidation

Edits, deletion and restore replace the snapshot and discard its derived index. Cancellation, a changed run, a replaced snapshot or a date change during retrieval prevents publication of stale results.

[Measure bilingual retrieval](../../testing/agent-evaluation.md#local-evaluation) · [Return to Personal Agent](overview.md)
