# Saved memory

A [conversation summary](context.md#compaction) follows one segment. A saved memory can outlive that conversation because the owner approved it separately. The history of approved changes is authoritative. Both today's view and the search index can be rebuilt.

```mermaid
flowchart TD
    Versions["Approved revisions"] --> History["History by effective date"]
    Versions --> Head["Latest revision per memory"]
    Head -->|Active| Index["FTS5 and local vectors"]
    Index --> Recall["Check scope and expiry, then rank"]
    Recall --> Suggestions["Suggestions before Send"]
    Recall --> Results["Granted search results"]
```

## Approval and scope

`propose_memory` stages a suggestion. For a recurring correction, supply two short verbatim excerpts in `corrections`. The first must appear in an earlier unfolded owner message of this segment and the second in the current one. This path cannot propose an executable rule. Approval writes a revision and consumes the proposal atomically. A memory may be global or thread-specific, permanent or time-limited. Pausing recall in a conversation removes both memory tools from new runs without erasing earlier messages.

The [management list](../../guides/personal-agent.md#管理记忆) groups items for browsing only. Labels and recency in the list do not change retrieval authority.

## Version history

For each stable memory ID, `assistant_memory_versions` stores ordered full snapshots with unique revision IDs. Check the displayed revision inside the write transaction. The `assistant_memories` view selects the latest revision **before** excluding revoked heads. Otherwise pausing a preference would bring back its previous value.

| Owner action | Result |
|---|---|
| Create or update | Start a new stream or record a changed fact from today. Editing just the label, scope or expiry keeps the effective date. |
| Correct | Replace the mistaken fact from its original effective day. Keep the mistake in history. |
| Pause | Append a revocation. Keep history available to the owner. |
| Restore | Append a copy of a selected revision, including its rule, scope and expiry. An expired item stays expired. |
| Delete | Remove the entire stream, including when clearing expired items. Conversations and existing backup files are separate. |

Effective day (`valid_from`), recording time (`updated_at_ms`) and inclusive recall deadline (`through`) answer different questions. A date lookup uses today's knowledge about that day. A recording cutoff limits the answer to what was known then.

History is local to the owner. A message receipt refers to the exact revision returned, never its replacement. [Restore](../data.md#backup-and-restore) validates every snapshot and the sequence of operations, including revoked and superseded versions.

## Retrieval on the phone

A worker indexes current heads with FTS5 and 256-dimensional [Model2Vec embeddings](../../../third_party/potion-zh-en/VENDORED.md). Only the disposable in-memory connection loads sqlite-vec. Indexing needs no network or separate backup. Selected suggestions and permitted tool results can still reach the chosen model.

1. Filter by scope and expiry. Rank literal and keyword matches ahead of short typo matches and semantic fallback. Memory search supplements Unicode segmentation and neighboring Han characters with aliases from bilingual retrieval cases. Record search does not expand those aliases.
2. Prefer combined keyword and semantic evidence. Composer suggestions require stronger evidence than explicit search. Similar but nonidentical wording can mean a correction. Leave conflicting suggestions unchecked. Exclude each unchecked revision from lookup, not the rest of the index. A queued follow-up inherits exclusions, not attached observations. Scope, expiry and pause still apply.
3. Reject stale results after cancellation, date changes, a new run or snapshot replacement. Edits, deletion and restore discard the derived index.

Tool discovery can retrieve context independently of the composer, including for image-only turns. The phone combines task terms, owner text, selected page titles and validated related-record filters, then adds the matched skill title, if any, and applies the suggestion threshold to approved text memories. The resolver keeps the running topic and exclusions even when the owner switches topics. It omits revisions already supplied to this attempt. An explicit search still returns a stable, paginated result, and a retry rebuilds context from the submitted selection. Pausing memory disables this lookup.

## Portion corrections

[Local suggestions](../../../apps/nsh-client/src/features/assistant/memory/learning.rs) use confirmed meals with one linked payment, one diner, one meal on the bill and no delivery. Match an exact payee, meal slot and food. Within 90 days, five of the last six samples must change in the same direction to the same portion. Reusing a favorite starts a new serving; reversing price allocation is not a correction.

Only Review and the memory manager request this projection. Recheck the examples and memory switch on acceptance. Commit the approved text and one handled meal/food reference together. Ignoring only saves that reference. No sample log, images, conversations, draft observations or unconfirmed suggestions enter the retrieval index.

## Defaults and overlaps

Only selected, unexpired rules apply. Topic-specific reply style outranks the global default. The composer offers spending exclusions regardless of the wording of the question. The host applies them when calculating a new spending report or proposing a plan with spending steps. It does not automatically send their memory text with every question. A selected report keeps its displayed filters. Explicit `exclude` or `reset` overrides defaults. Search alone cannot change a calculation. Manually editing the text removes its rule.

Normalize case and whitespace to suppress identical proposals. Similar wording can prompt a choice to update or save separately. Overlap review compares active entries with matching scope, expiry and preference label. Recheck both versions before deleting one. Clearing expired entries needs separate confirmation.

[Measure bilingual retrieval](../../development/evaluation.md#local-evaluation) · [Conversation lifecycle](overview.md)
