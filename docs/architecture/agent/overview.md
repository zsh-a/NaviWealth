# Personal Agent

One dock entry serves general questions, recording, corrections and research. Main is permanent; topics isolate separate conversations. The client keeps the durable state. A model can propose changes, but never supplies authority to commit them.

| Question | Contract |
|---|---|
| Who receives the request? | [Model profiles, consent, budgets and failure handling](runtime.md) |
| What travels with a message? | [Threads, compaction, selected sources and images](context.md) |
| What can persist across tasks? | [Memory approval, ranking and invalidation](memory.md) |
| What can a model do? | [Tools, review plans, proposals and receipts](tools.md) |
| How do we measure it? | [Local replay and opt-in live evaluation](../../testing/agent-evaluation.md) |

## From Send to receipt

1. Resolve the selected destination and consent. Freeze the selected context and create a task, message and attempt together.
2. Run the bounded loop. Check each tool against the capabilities of this turn. Persist ordered messages and artifacts, including pending questions and draft references. Record proposals accept one batch of 1–10 records. Clarifications use `ask_user` separately.
3. Render the answer or request owner review. Confirmation consumes the draft in the same transaction as the business write and its receipt. A retry starts a new attempt, not a new approval.
4. On restart, mark unfinished attempts interrupted and reload the timeline from [normalized tables](../data-runtime.md#durable-conversation). Never replay a tool to reconstruct a screen.

## Backup, Restore & Legacy Migration

- **Normalized backup scope (schema 56+):** Encrypted backups include logical threads, context segments, normalized messages/replay/tasks/attempts/artifacts/receipts, unapproved proposals, all approved memory versions (including revoked streams from schema 66), **conversation-linked** `capture_drafts` and, when enabled for this backup, their referenced photos. Unlinked legacy capture drafts and all API keys are excluded.
- **Atomic restore:** Validates IDs, foreign references, context-summary hashes, record values and safe photo filenames before replacing tables in one transaction. Photo name collisions remap all message/draft references; missing incoming photos receive fresh unavailable names so unrelated local files are never bound as evidence. Pre-assistant backups preserve existing assistant data.
- **Legacy migration:** Historical `meal_drafts` and unlinked standalone capture drafts migrate atomically into linked conversation cards on startup without making model calls or replaying retired capture tool loops.

## Implementation map

| Layer | Code Authority |
|---|---|
| Model resolution, native Agent loop & shared bounded provider request | `crates/navi-assistant/src/provider.rs`, `crates/navi-assistant/src/runner.rs`, `crates/navi-assistant/src/request.rs` |
| Source-bound context compaction & projection | `crates/navi-assistant/src/compaction.rs` |
| Turn lifecycle, consent & proposals | `apps/nsh-client/src/features/assistant/mod.rs`, `apps/nsh-client/src/features/assistant/approvals.rs` |
| Live corrections, pending drafts and retry text | `apps/nsh-client/src/features/assistant/queue.rs`, `apps/nsh-client/src/features/assistant/ui/compose/delivery.rs` |
| Cancellation, guarded dispatch and dependent tool plans | `apps/nsh-client/src/features/assistant/runtime.rs`, `apps/nsh-client/src/features/assistant/orchestration.rs` |
| Read-only local tools & memory/record proposals | `apps/nsh-client/src/features/assistant/tools.rs` |
| Page context, native reports, local routines & category changes | `apps/nsh-client/src/features/assistant/studio/mod.rs`, `apps/nsh-client/src/features/assistant/studio/changes.rs`, `apps/nsh-client/src/features/assistant/ui/studio/mod.rs` |
| Foreground insights and feedback | `apps/nsh-client/src/features/assistant/studio/insights/mod.rs`, `apps/nsh-client/src/features/assistant/ui/studio/insights.rs` |
| Per-turn source selection and prompt budget | `apps/nsh-client/src/features/assistant/context.rs`, `apps/nsh-client/src/features/assistant/ui/compose/sources.rs` |
| Approved memory retrieval | `apps/nsh-client/src/features/assistant/recall/mod.rs` |
| Complete-period finance & health aggregate tools | `apps/nsh-client/src/features/assistant/reports.rs` |
| Extension capability registry for active turns | `apps/nsh-client/src/features/assistant/extension_drafts.rs`, `apps/nsh-client/src/extension_host/capabilities/assistant_tool.rs` |
| Durable composer, attachments, questions & inline cards | `apps/nsh-client/src/features/assistant/conversation.rs` |
| Structured record proposal & capture validation | `apps/nsh-client/src/features/capture/record_proposal.rs`, `apps/nsh-client/src/features/capture/model.rs` |
| Optional Brave Search & bounded public-page fetch | `apps/nsh-client/src/features/assistant/search.rs` |
| Normalized threads, segments, messages, replay & memories | `apps/nsh-client/src/features/assistant/model.rs`, `apps/nsh-client/src/features/assistant/persistence/` |
| Conversation, Threads directory, tasks & trace UI | `apps/nsh-client/src/features/assistant/ui/`, `apps/nsh-client/src/features/assistant/directory.rs` |

See [product behavior](../../product/scope.md#personal-agent-general-assistant), [data policy](../local-first.md), [extension capabilities](../extension-platform.md) and the [Rust runtime API](../../../crates/navi-assistant/README.md).
