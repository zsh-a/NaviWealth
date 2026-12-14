# Saved memory

A conversation summary belongs to one [context segment](context.md). A saved memory is a separately approved item with its own scope and lifetime.

```mermaid
flowchart LR
    Versions["Approved versions"] --> Rows["Latest non-revoked heads"]
    Versions --> History["Owner history · effective date"]
    Rows --> FTS["FTS5 · keywords"]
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

A model's `propose_memory` only stages a suggestion. Confirmation saves the memory and removes the proposal atomically.

### Managing saved memories

Open **Saved memories** from Settings or the thread directory. The main list shows unexpired, unpaused memories across threads. Search filters the current list by text, topic or visible settings. **Inactive memories** separates paused items from expired ones. Clear expired items only from the unfiltered inactive list.

Five or more active memories can be grouped by personal preferences, finance, health and lifestyle, and other. Explicit defaults and owner-set preference labels take precedence over local Chinese and English keyword matches. Single-category and short lists stay flat. Grouping preserves recency within each section and never writes a preference, calls a model or affects recall.

Tap a row to inspect its full text, scope, expiry, version usage and history. A linked source opens the original conversation segment if it is still available. Closing an edited draft keeps it in memory for this app session. Save starts a change today unless the owner selects **Correct original**. The history calendar looks up the fact effective on a day; highlighting compares each snapshot to its predecessor. **Pause memory** records a revocation; restoring a version and permanently deleting all versions are separate confirmed actions.

### Defaults

An explicit standing preference can propose a brief or detailed reply style, or a literal spending exclusion. **Save default** shows the exact rule before approval. Only the current turn’s selected, unexpired versions apply. Topic-specific reply style takes precedence over global style.

The host applies spending exclusions to new `analyze_records` reports and proposed plans; a selected report inherits its displayed filters instead. Explicit `exclude` (including an empty string) or `reset` overrides defaults. Memory search alone never changes a calculation. Editing the text manually removes the associated rule. Conflicting suggestions with similar wording and different numbers or polarity start unchecked and disable extra lookup.

### Version history

The owner can ask which preference applied on a given day, correct a mistake or recover an earlier version. Schema 66 stores approved changes as full snapshots in `assistant_memory_versions`. Each memory has a stable ID, increasing version numbers and a unique revision ID per snapshot, including scope and expiry edits. Existing rows become one initial snapshot each. The read-only `assistant_memories` view selects the head **before** excluding revocations, so removing a memory from recall never reveals an older version.

- **Create** starts a stream. **Revise** starts a new fact today. Changing just a preference label, scope or expiry retains the fact's effective date.
- **Correct** replaces the last fact from its original effective date. History keeps the mistaken entry. Date lookup uses the latest knowledge about that day; the temporal resolver can also restrict results to what was recorded by a given instant.
- **Revoke** stops recall, retaining history for the owner. **Restore** appends a fresh revision from a chosen snapshot with its original rule, scope and expiry. A restored expired item remains expired.
- **Delete** permanently removes the entire saved stream, including during overlap and expired-item cleanup. This does not erase conversations or existing backup files. Restoring a backup replaces the streams with those in that backup.

Only current heads enter the in-memory index. Effective day (`valid_from`), recording time (`updated_at_ms`) and inclusive recall deadline (`through`) are independent. History is a local management view, never an extra model tool. A message's receipt identifies the exact revision, not whatever replaced it.

Writes check the displayed revision inside the same SQLite transaction as any proposal resolution. Backups copy the version table, not the view or search index. Restore validates every snapshot and the sequence of operations, including superseded and revoked versions. No task, tool or model is replayed.

### Memory changes

Case and whitespace variants with the same rule as an active saved memory in scope do not create new proposals. Similar character pairs (with digits masked) can prompt a choice to update or save separately. This is a suggestion, not a semantic contradiction detector. Updates recheck the original row and keep its identity, preference label, thread and expiry. Changing text invalidates old retrieval receipts so they never present replacement text as a past result.

**Check similar memories** compares active entries visible to this thread with the same scope, expiry and preference label, offering the closest pair above 0.82 cosine similarity. The owner can keep both or delete one. Clearing expired items requires separate confirmation. Both actions recheck the displayed rows within a transaction.

## Retrieval on the phone

### Hybrid retrieval

The SQLite version table is authoritative. A worker builds a disposable in-memory FTS5 index and 256-dimensional vectors using the [bundled Chinese/English Model2Vec subset](../../../third_party/potion-zh-en/VENDORED.md). Only this connection loads the statically linked sqlite-vec functions. There is no embedding request, vector file or separate index backup. Returned memory text still goes to the owner-selected model during a tool call. If a strong keyword and semantic match exists, search excludes weaker single-signal neighbors. Semantic fallback remains available when no such match exists.

### Ranking

Literal matches precede keyword hits (BM25, with semantically supported hits first), short ASCII typo matches and at most three additional cosine matches at or above 0.42. Keyword retrieval uses Unicode segmentation, adjacent Han pairs and limited bilingual aliases. Drink suggestions also look for sugar preferences. Similarity indicates topic, not agreement.

Automatic suggestions use a stricter similarity threshold for semantic-only hits and suppress them when a stronger keyword match exists. For nonempty queries, an explicit preference wins within the same relevance tier. Empty queries preserve recency. Scope and expiry apply before selection.

A lookup returns at most 20 items and 24,000 text bytes. Each owner message retains up to 40 distinct returned version IDs for inspection.

### Invalidation

Edits, deletion and restore replace the snapshot and discard its derived index. Cancellation, a changed run, a replaced snapshot or a date change during retrieval prevents publication of stale results.

[Measure bilingual retrieval](../../testing/agent-evaluation.md#local-evaluation) · [Return to Personal Agent](overview.md)
