# One conversation, from Send to receipt

The phone owns the thread, its pending work and the journal. The selected model sees a bounded request. Its answer can propose a change; only the owner can approve it.

## Destination and consent

A profile binds protocol, normalized endpoint and model. Adding a profile does not switch the default. The host resolves the selected profile for new requests, keeps credentials outside backups and checks destination consent before sending any [context](context.md). Opening a thread or editing a draft sends nothing.

[Service access](../../../apps/nsh-client/src/features/assistant/access.rs) is device-local and keyed by protocol and normalized endpoint, including the case-sensitive path. The first approved reading allows selected event and period reviews. Chat also covers reviews. The receiving service needs explicit permission to use other services’ history in a thread or to search across all topics. Revoking a grant or removing the last profile for the service restores first-use confirmation. Recent records, favorites and holdings are available on demand through read tools.

The [Rust runtime](../../../crates/navi-assistant/README.md) uses pinned pi-rust with the app's no-redirect transport, no inherited credentials or ambient proxy, and a destination check. It supports Anthropic Messages, OpenAI Chat Completions and stateless Responses (`store: false`). Keyless Chat omits authorization; Responses sends an empty header to prevent key fallback. Gateways rejecting that header need an explicit key.

For OpenCode Go, select the existing protocol and enter the official Go base
URL. The app identifies itself as `NaviWealth/<version>` and sends a routing
alias for the current conversation segment. Turns, retries and tool follow-ups
reuse that alias, including after restart. A new segment, catalog query, connection test or
independent reading has its own alias. No profile setting is required.

## From Send to receipt

1. **Submit.** Freeze the destination and selected sources. Persist the task, owner message, turn and first attempt together. Keep subsequent questions and revisions attached to that task.
2. **Run.** The native tool loop checks the turn's [permissions](tools.md) before each call. Persist ordered messages and artifacts. A result may be an answer, a question, or an editable proposal.
3. **Confirm.** Validate the displayed draft against current records. Commit business rows, draft consumption and a receipt in the same transaction. Undo requires an unchanged result and live authority in this process.
4. **Recover.** On startup or restore, mark unfinished attempts interrupted. Rebuild the timeline from [saved state](../data.md#durable-conversation). Never run a tool to reconstruct a screen.

## Execution and cancellation

Chat scales the shared budget with the configured context window: 8–32 requests and up to ten minutes, including compaction. At the default 256K, the limit is 32 requests or ten minutes, whichever comes first. Ordinary calls allow up to 8,192 output tokens. One driver handles terminal events, usage, timeout, cancellation and response limits.

The host starts one timer per sequential tool call, from the native start event through its end event. Built-ins have 45 seconds and extension tools have 5 minutes, within the shared run budget. Stop and timeout interrupt both the event wait and asynchronous host work. The host seals unanswered calls in the last checkpoint as unknown and persists a single terminal state without waiting for the worker. Check existing drafts before retrying.

| Delivery while streaming | Effect |
|---|---|
| Next step | Insert a correction at a provider boundary within the original budget. Link it to that question for retry. |
| After reply | Start a new task after success. A correction still waiting at the end can follow this path. |
| Stop and send | Cancel, wait for terminal persistence, then send only the replacement. Leave other drafts paused. |

Each segment can keep five waiting drafts. An unresolved edit to a saved record pauses delivery just like a new record draft. Recheck destination and consent at delivery. A failed or stopped run, unresolved proposal, restart or restore pauses delivery. Only the live process holds delivery permission.

**Continue** prepares an editable follow-up under the interrupted task. Only sending it starts a new turn with a fresh budget. Manual retry creates an attempt under the same task. Use the matching `history_start`, delivered corrections and original `request_images`. A queued draft is not a correction. Keep the replaced attempt for inspection without replaying it as continuation. Deleting a thread leaves confirmed records, personal goals and approved memories intact.

## Single text calls

Opening the model picker queries the [provider catalog](../../../crates/navi-assistant/src/recognition/catalog.rs) using the draft URL and key. Requests share the no-redirect client policy and have a combined 15-second, 4 MiB budget. Anthropic pagination uses only a cursor at the original endpoint. Results are suggestions; owners can enter any model ID manually.

Testing a model sends one fixed text request using the conversation provider and a single inert tool declaration. The client validates the tool name and arguments without executing it. Only an exact match between the requested and reported model IDs passes. A different or unavailable ID gives a warning; the owner can still save a known alias. No personal data, history, photos or retries are involved.

A Review reading uses [one text request](../../../apps/nsh-client/src/features/models/calls/mod.rs) without retries, history, images or tool execution. It requests up to 8,000 output tokens to leave room for models that count reasoning against the same budget as the structured result. Truncated replies are never saved. The owner initiates the reading and approves its destination. Only computed period facts leave the phone. The [validator](../../../apps/nsh-client/src/features/review/reading/response.rs) rejects digits and unknown facts. The host inserts and links every displayed figure.

[Diagnostics](../android/diagnostics.md) retain fixed outcomes, elapsed times and random trace IDs, never provider bodies, thinking text, prompts, images or keys.

## Implementation map

Start in [the client](../../../apps/nsh-client/src/features/assistant/). [Runtime](../../../apps/nsh-client/src/features/assistant/runtime.rs) coordinates a single live attempt and closes it before handing off to the queue. Its [modules](../../../apps/nsh-client/src/features/assistant/runtime/) own distinct phases: `prepare` binds and persists the submission, `worker` runs the provider loop, `dispatch` checks host results against the active attempt, and `stream` updates the visible reply. The [runtime crate](../../../crates/navi-assistant/src/) owns providers, requests and compaction.

For discovery, `find_actions` searches the app catalog, the current turn’s built-in offer, available extension routes or the same granted tool registry used for dispatch. Discovery does not change grants or execute handlers. Only `find_actions`, `prepare_actions`, `ask_user` and `call_tool` have provider schemas. The dispatcher resolves a target against the frozen offer and validates its nested arguments with pi-rust before planning or execution. Native history retains the wire call; progress and plan steps use the target name.

For an app operation, start with [App Actions](../../../apps/nsh-client/src/app/actions.rs). Register a native destination for an owner-tapped workflow, or a [review action](../../../apps/nsh-client/src/app/actions/plan/registry.rs) for a local change. The host resolves identifiers and snapshots current state. A model can propose intent, never submit original rows or a receipt. [Selection](../../../apps/nsh-client/src/app/actions/plan.rs) verifies the live review, applies selected changes and stores the caller’s receipt in one SQLite transaction. Publish projections only after commit. Keep credentials, platform prompts and external effects in their native workflows. See [examples](tools.md#combine-changes-in-one-review).

Add a built-in to [the tool registry](../../../apps/nsh-client/src/features/assistant/tools.rs) with its label, schema and handler. Declare any offer condition and whether success ends the turn there. The same completion policy governs the loop and its last-request budget check. [Orchestration](../../../apps/nsh-client/src/features/assistant/orchestration.rs) tracks optional plan steps; it does not decide what tools a skill can use.

[Context](context.md) · [Memory](memory.md) · [Tools](tools.md) · [Evaluation](../../development/evaluation.md)
