# Personal Agent Architecture

Status: active runtime implementation reference (revised 2026-12-08).

## Document Contract

This document is the single architectural SSOT for NaviWealth's Personal Agent and bounded LLM runtime: pi-rust embedding, persistent threads and context segments, durable tasks and inline record review, image evidence, tools and extension capabilities, Review readings, failure diagnostics and backup contracts.

- [Product Scope](../product/product-scope.md#personal-agent-general-assistant) owns user-facing capabilities and boundaries.
- [Personal Local Scope](personal-local-scope.md) owns local-only and credential/privacy rules.
- [Extension Platform](extension-platform.md) owns app extension manifests, grants and capability host contracts.
- [Local Data and Resource Runtime](data-runtime.md#durable-conversation) owns normalized conversation table storage and media decoding.
- [`crates/navi-assistant/README.md`](../../crates/navi-assistant/README.md) documents the standalone Rust runtime crate API.

## Pinned Runtime & Layer Ownership

NaviWealth embeds `rpi-runtime`, `rpi-agent` and `rpi-ai` from [pi-rust v0.29.0](https://github.com/bigfish1913/pi-rust/tree/v0.29.0) (pinned commit `6d697126b4149fd1fd69d4c741c6103b37ddc615`) inside `crates/navi-assistant/`. `RuntimeConfig::resolve` selects the explicitly configured model and binds its credentials using an in-memory owner declaration and empty environment source. The app registers its no-redirect HTTP transport; no ambient proxy or credentials are inherited, and a mismatched resolved destination is rejected. The same model-account adapter configures conversation, Review, extension model tasks and connection tests. The owner saves multiple named profiles and selects one global default; `settings::ready_account()` resolves that selected profile for every new runtime call. Protocol, normalized endpoint and model identify a unique destination. A selected profile is not changed by adding other profiles; switching is explicit and independent of session history. Existing requests retain their captured account. Model operations guard switching while an owner task is running. Profile metadata is kept locally; each key has its own separate secret entry, excluded from backups. Existing single-account settings migrate into a named profile without losing credentials.

`rpi-agent::run_agent_loop` owns the native tool/message lifecycle. The host installs `AgentLoopConfig` hooks for bounded context conversion, deadline checks before tools, stopping at the request budget and native usage aggregation. A direct `AgentEmitter` checkpoints ordered message-end events without a second stateful Agent or broadcast queue. All model calls, including compaction summaries, use one bounded provider-request driver for terminal events, cancellation, timeout, error classification and response limits. The runtime exposes native `Usage`; costs remain unconfigured for arbitrary owner models.

The pinned `rpi-harness` always pulls `rpi-tools` (including shell/file and broad image dependencies). Its `durable-sqlite` option uses `rusqlite 0.31`/`libsqlite3-sys 0.28`, which Cargo rejects alongside NaviWealth's `rusqlite 0.43`/`libsqlite3-sys 0.40` due to the shared native `sqlite3` link name. The non-SQLite harness can resolve but adds a second session contract and coding-oriented compaction. Keep the existing source-bound context summary and transactional SQLite conversation store until upstream can provide a lightweight compatible boundary that replaces both rather than layering another store. Pi's CLI/TUI, native plugins, shell/file tools, remote server and background scheduler are out of scope.

| Layer | Code Authority |
|---|---|
| Model resolution, native Agent loop & shared bounded provider request | `crates/navi-assistant/src/provider.rs`, `runner.rs`, `request.rs` |
| Source-bound context compaction & projection | `crates/navi-assistant/src/compaction.rs` |
| Reactive orchestration, consent, cancellation & proposals | `apps/nsh-client/src/data/assistant.rs` |
| Read-only local tools & memory/record proposals | `apps/nsh-client/src/data/assistant_tools.rs` |
| Page context, native reports, local routines & category changes | `apps/nsh-client/src/data/assistant/studio.rs`, `apps/nsh-client/src/data/assistant/studio/changes.rs`, `apps/nsh-client/src/pages/assistant_studio.rs` |
| Approved memory retrieval | `apps/nsh-client/src/data/assistant/recall.rs` |
| Complete-period finance & health aggregate tools | `apps/nsh-client/src/data/assistant_analysis.rs` |
| Extension capability registry for active turns | `apps/nsh-client/src/data/assistant_extension.rs`, `apps/nsh-client/src/data/extensions/assistant_tool.rs` |
| Durable composer, attachments, questions & inline cards | `apps/nsh-client/src/data/assistant/conversation.rs` |
| Structured record proposal & capture validation | `apps/nsh-client/src/domain/record_proposal.rs`, `apps/nsh-client/src/domain/capture.rs` |
| Optional Brave Search & bounded public-page fetch | `apps/nsh-client/src/data/assistant_web.rs` |
| Normalized threads, segments, messages, replay & memories | `apps/nsh-client/src/data/assistant_store.rs`, `apps/nsh-client/src/data/assistant_store/` |
| Conversation, Threads directory, tasks & trace UI | `apps/nsh-client/src/pages/assistant.rs`, `apps/nsh-client/src/pages/assistant_*.rs` |

## Persistent Threads & Bounded Context Segments

One Personal Agent entry beside the dock handles general questions, record capture, corrections, research and contextual tasks. There is no chat/record mode toggle and no standalone capture sheet.

- **Logical thread vs physical context:** SQLite `assistant_threads` owns stable thread identity: **Main** is permanent (non-deletable) and **topical threads** are created explicitly from the Threads directory. `assistant_thread_segments` maps ordered bounded execution contexts (`sessions`, capped at **4 MiB** each; total local transcript inventory capped at **256 MiB** / **4,096 segments**) to each thread.
- **Lazy hydration & paged timeline:** Only the active and running context segments are hydrated in memory. Ordinary scrolling pages earlier display messages across segment boundaries directly from SQLite; explicit actions and local search (`search_conversation_history`, scoped to the executing thread) resolve their exact source segment.
- **Dated entries:** Starting an entry from Records opens Main with an editable default date. A different unsent draft, photos or pending questions stay in their own segment. The date stays local with unsent text and attachments. On Send it moves to the owner message; retries use that date, not the retry date. This starts a new proposal without implicitly reusing an earlier photo or revising another card. If the proposal gives a different date, the owner chooses per row. The choice updates only the draft and its field evidence; saving still requires confirmation. Logging a favorite uses the displayed day directly with Undo.
- **Automatic rollover:** On an ordinary new submission, changing the model destination or approaching the 4 MiB segment cap rolls over atomically to a fresh context segment in the same thread, moving the unsent composer state with it. Prior provider-native tool IDs and attempts stay archived in the previous segment and are never replayed to a different model destination. A bounded earlier display excerpt is quoted as untrusted historical context.
- **Source-bound context compaction:** Each submitted run bounds serialized text context to **120,000 UTF-8 bytes**. When an explicit new message exceeds this budget, at most two tool-less summary calls (input ≤ 64,000 bytes, output ≤ 12,000 bytes, sharing the run's budget and Stop action) summarize earlier complete turns while keeping the two most recent prior user turns verbatim. `ContextSummary` binds its covered native prefix by SHA-256 digest over canonical image-redacted history and is saved atomically with full history on `SummaryUpdated`. Failed or oversized single turns fall back to whole-turn trimming with a visible notice. Summaries are untrusted conversation context—never system instructions, approval or cross-task memory.
- **Consent:** Model profiles support **Anthropic Messages**, **OpenAI Chat Completions** and **OpenAI Responses** (`store: false`, local stateless replay). Destination-scoped v3 consent covers submitted text/images, bounded same-thread history, account context, recalled memories and tool-read records; opening a thread or typing locally sends nothing.

> **Pinned provider note:** Keyless OpenAI Chat sends no `Authorization` header, whereas pinned pi-rust v0.29.0 Responses sends an explicitly empty `Authorization` header to suppress environment-key fallback. Gateways rejecting empty headers require an explicit key. The app never borrows credentials from process environment variables.

## Task Lifecycle, Artifacts & Inline Record Review

1. **Durable tasks & attempts:** Submitting a message creates a durable task, owner turn and execution attempt in the same transaction as its display message. Explicit retry retains the task and turn under a new attempt (archiving the replaced native turn for run-details inspection without replaying it into future continuation). Clarification answers and card revisions continue the original artifact's task.
2. **Authoritative inline drafts:** A structured record proposal (`propose_record`, bounded to 10 cards / 80,000 bytes) creates or revises a `capture_drafts` row and links it via `Message.capture_id` in one transaction. Model-supplied approval or account evidence is rejected; account matches stay host-marked inferred. `revise_record` binds to the exact draft snapshot offered to that run and rejects stale concurrent edits. Retrying a relative correction returns the idempotent existing outcome rather than applying edits twice.
3. **Explicit questions:** `ask_user` stages 1–3 questions (stable IDs, optional reason, required flag, up to 4 options, nothing preselected) as durable UI proposals distinct from provider-native tool-call IDs. Staged choices persist across navigation and restart; stale question/option IDs are rejected.
4. **Atomic confirmation, receipts & Undo:** Confirming writes all domain records, consumes the draft and records a durable `RecordAction` receipt (`saved` / `discarded` / `undone`, with reviewed snapshot) in one SQLite transaction. Any failure rolls back everything. Guarded Undo checks for intervening edits and remains process-local (never resurrected from restored history). Saved receipts cannot be silently mutated by the model.
5. **Bounded execution & recovery:** Runs cap at **8 model requests**, **150 seconds** and **8,192 output tokens per ordinary request**, with direct stream cancellation and coalesced UI streaming (including bounded in-memory Run details: 32 steps, 2 KiB per thinking block, excluding raw tool args/signatures/error bodies). Native provider usage includes summary calls in the run result. Process startup and backup restore mark `Running` attempts `Interrupted` and never auto-replay requests or tools. Deleting a thread removes only unshared pending drafts, leaving confirmed records and approved memories intact.

## Page Context, Reports & Review Plans

An empty composer can pick up the current tab's query, or a specific record, account, holding or Review selection via an explicit entry action. The owner can remove this context before sending. A page selection moves to the owner message on submission. A new report also becomes the removable scope for follow-ups when the composer is empty. Returning via the dock preserves a selected report. Model context treats its labels and filters as data, never instructions or authorization.

- **Analysis & plans** works without a configured model. A local request and the `analyze_records` tool share one host calculation. Each report saves its request, totals and up to 20 groups. A source revision binds both periods to the matched transactions or daily health sources. Detail rechecks that revision and the calculated report, even if totals are unchanged. Stale or unversioned evidence offers recalculation. The model can select a single highlight (`change`, `leader` or `coverage`); the host renders it from the report. Invalid or unsupported selections leave the native report visible without commentary.
- **Follow-ups** inherit omitted dates, comparison dates, currency and spending filters from the selected report. Changing the main date range recalculates the default previous range. `exclude` replaces exclusions, `also_exclude` adds to them, and `reset` starts a fresh scope. Health reports do not inherit spending filters. The same spending scope can be saved in a review routine.
- **Money** uses expense postings in one currency, including refunds. Compare by category, merchant, weekday/weekend, day, account or repeat merchant. Repeat groups require at least two entries in either period; the headline covers all matches. Filtering, exclusions and omitting the largest positive transaction apply independently to each period. **Health** averages only recorded days. Paired intake splits days with both observations by sleep below or at least seven hours; this is a descriptive comparison.
- **Review plans** can be prepared manually or by `propose_review_plan`. Each explicit advance calculates one local report and saves it with the cursor. The first step anchors the week, month or trailing 90 days. Editing the scope or a completed step resets progress; changing upcoming steps preserves it. **Previous step** rewinds once, and completed source steps can be revisited directly. Earlier reports stay visible. A workspace holds up to 12 reusable routines. Restart never advances a plan.
- **Step dependencies** use `links` in `propose_review_plan`. For example, `[{"step":"merchant","from":"category"},{"step":"day","from":"merchant"}]` shows merchants in the highest-spending category, then daily spending at the leading merchant within that category. Each money step can use one earlier category or merchant result. A result can feed multiple later steps. Health steps are independent. The editor keeps steps in execution order and only offers valid links and moves.
- **Checkpoints** record the source revision and highest positive net category or named merchant across all groups, before the display cap. The host verifies each ancestor before advancing. Exact account and payee filters apply after omitting the largest match once per period. If the evidence changes, revisit the affected step. Without a positive result, the owner can unlink that step to use the original scope. A saved routine never stores progress or computed winners.
- **Local notices** compare this week with the same portion of last week: recorded CNY spending up over 25% (at least two entries per period) or mean sleep down over 30 minutes (at least three recorded days per period). The owner can pause notices for a week.
- **Saved expenses** are separate from draft revisions. `propose_reclassification` stages snapshots of up to ten ordinary two-posting expenses for one existing expense category in the same currency. **Confirm changes** writes only selected rows. **Undo category changes** restores their original categories after a second explicit confirmation. Both operations recheck the receipt and every affected transaction inside SQLite, then commit the entire batch and receipt together. A changed or missing record blocks the whole operation. Undo authority is process-local; restarting or restoring a backup keeps the receipt but never re-enables Undo. Discard writes no ledger entry. New money drafts can flag a matching signed amount and account within one day; the owner decides whether it is a duplicate.

## Image Evidence

- The composer accepts up to **4 images per request** (max 4096 px edge, 4 MP, **2 MiB** each; metadata stripped; lossless PNG preferred for legible receipts/screenshots, high-quality JPEG fallback).
- Messages distinguish explicitly attached `images` (used for thumbnails and recent-image selection) from `request_images` (actual evidence sent on that turn, reused on retry). Both participate in photo retention, GC and backup remapping.
- Every native history checkpoint replaces base64 image blocks with explicit image-omitted text so image bytes never inflate the 4 MiB context budget or provider replay history.
- Requests number selected images; proposed meals must cite an exact sent `source_image` index or `null` so unrelated screenshots/scale photos are never attached to saved meals.

## Tools, Web Research & Extension Capabilities

Only host-registered tools are exposed to a run—no arbitrary SQL, filesystem or shell access exists:

- **Local record & aggregate tools:** Date-bounded, paged record queries plus complete-period finance and health summaries reusing domain Review calculations (exact native currencies, explicit comparison dates, missing observations and valuation/FX provenance).
- **Saved memories:** Only owner-confirmed memories are eligible for `memory_search`. The owner can restrict an item to one thread or give it a seven-day lifetime. Expiry excludes it from retrieval without deleting it. Pausing memory in a conversation removes both search and proposal tools for new runs; existing messages and provider history remain. A model's `propose_memory` only stages a suggestion. Confirmation saves the memory and removes the proposal atomically. **Saved memories** filters active preferences and expired items; preference labels are owner-controlled.
- **Memory changes:** Case and whitespace variants of an active saved memory in scope do not create new proposals. Similar character pairs (with digits masked) can prompt a choice to update or save separately. This is a suggestion, not a semantic contradiction detector. Updates recheck the original row and keep its identity, preference label, thread and expiry. Changing text invalidates old retrieval receipts so they never present replacement text as a past result.
- **Hybrid retrieval:** Approved SQLite rows are authoritative. A worker builds a disposable in-memory FTS5 index and 256-dimensional vectors using the [bundled Chinese/English Model2Vec subset](../../third_party/potion-zh-en/VENDORED.md). Only this connection loads the statically linked sqlite-vec functions. There is no embedding request, vector file or separate index backup. Returned memory text still goes to the owner-selected model during a tool call.
- **Ranking:** Literal matches precede keyword hits (BM25, with semantically supported hits first), short ASCII typo matches and at most three additional cosine matches at or above 0.42. Keyword retrieval uses Unicode segmentation, adjacent Han pairs and limited bilingual aliases. Drink suggestions also look for sugar preferences. Similarity indicates topic, not agreement. Empty queries preserve recency. Scope and expiry apply before selection. A lookup returns at most 20 items and 24,000 text bytes. Each owner message retains up to 40 distinct returned version IDs for inspection.
- **Invalidation:** Edits, deletion and restore replace the snapshot and discard its derived index. Cancellation, a changed run, a replaced snapshot or a date change during retrieval prevents publication of stale results.
- **Optional web research:** Uses an owner-provided Brave Search API key (app-private, excluded from backups). Public-page fetches validate non-private destinations, cap redirects/timeouts and bound responses to **1 MiB** (no JS execution, login or PDF parsing). Web text is untrusted evidence, never tool authorization.
- **Extension capabilities (per-turn registry):** Combines granted extension read handlers (`assistantTool`), declared canonical `agent_contexts` (`extc_<pkg>_<ctx>`, reusing the bounded native query queue) and opt-in structured `model_tasks` (`extm_<pkg>_<task>`, where the active model submits a schema-checked result recorded as a durable artifact without spawning a second provider call). Revoked or changed grants discard late results.
- **AI-authored extension proposals:** `propose_extension` accepts inert `source_json` (`{manifest, script}`), validates metadata and signs a local `.nshpkg` with an ephemeral key before presenting an unexecuted proposal card. Installation, updates and grants still require the owner's native review flow.

## Review Reading & Single-Turn Calls

Review readings (`data::vision::read_review`) and model connection tests use `navi-assistant`'s text-only single-turn API (`recognition::complete`: 1 request, no retries, no tool execution/images/history, 32 MB input / 100 KB decoded output bounds). Structured `emit_result` is an output envelope, not an executed tool. The terminal result includes the native model identity and provider-reported usage.

- Review readings send only app-computed period summary facts (`data/review_facts.rs`, never raw records, notes or photos) after explicit destination consent.
- `domain::review_reading` rejects any reply containing digits or uncited fact IDs (`READING-NUMBER`, `READING-FACT`, `READING-SHAPE`); every displayed figure is filled in by the host.

## Failure Diagnostics

Only fixed allowlisted diagnostic codes cross the provider boundary (authentication, permissions, quota/rate limit, HTTP status, network/TLS, image support, incomplete/empty stream, output truncation, JSON/schema/protocol errors, timeout, cancellation) alongside localized recovery hints and app version. Upstream response bodies, thinking text, owner input, images and API keys are never written to diagnostics or logs.

The local operational recorder correlates admitted agent runs, tool and
summary stages and bounded model calls using random diagnostic trace IDs.
It records only fixed outcome codes and elapsed time; no model request or
reply content enters [operational diagnostics](data-runtime.md#operational-diagnostics).

## Backup, Restore & Legacy Migration

- **Normalized backup scope (schema 56+):** Encrypted backups include logical threads, context segments, normalized messages/replay/tasks/attempts/artifacts/receipts, unapproved proposals, approved memories, **conversation-linked** `capture_drafts` and their referenced photos. Unlinked legacy capture drafts and all API keys are excluded.
- **Atomic restore:** Validates IDs, foreign references, context-summary hashes, record values and safe photo filenames before replacing tables in one transaction. Photo name collisions remap all message/draft references; missing incoming photos receive fresh unavailable names so unrelated local files are never bound as evidence. Pre-assistant backups preserve existing assistant data.
- **Legacy migration:** Historical `meal_drafts` and unlinked standalone capture drafts migrate atomically into linked conversation cards on startup without making model calls or replaying retired capture tool loops.

## Local evaluation

From `apps/nsh-client/`, run `rtk cargo test --locked --test headless -- assistant_eval::` for repeatable multi-turn scenarios. The loopback provider supplies tool requests; native UI and SQLite assertions cover inherited filters, exact totals, a source change across restart, step recovery, chained and branching reviews, and memory decisions. These tests exercise the host contract, not a live model’s ability to select the right tool.

## Change Routing

| Change | Start Here | Required Checks |
|---|---|---|
| Provider protocols, Agent loop or compaction | `crates/navi-assistant/` | Loopback HTTP/SSE fixtures (Anthropic, OpenAI Chat/Responses), compaction, cancellation & redaction tests |
| Meal prompts, photo consent or schema parsing | `crates/navi-health/src/recognition.rs` | Health recognition contract tests |
| Reports, plans and saved memory | `apps/nsh-client/src/data/assistant/studio.rs`, `apps/nsh-client/src/data/assistant/memory.rs` | `tests/assistant_eval.rs`, retrieval and snapshot tests |
| Threads, tasks, receipts or inline cards | `apps/nsh-client/src/data/assistant/conversation.rs`, `apps/nsh-client/src/data/assistant_store.rs` | `tests/assistant_flow.rs`, `tests/capture.rs`, `tests/responses.rs`, backup/restore tests |
| Extension agent contexts or `propose_extension` | `apps/nsh-client/src/data/assistant_extension.rs`, `crates/navi-extensions/src/agent_context.rs` | Grant gating, schema validation, revocation & no-replay tests |
| Review reading fact filling & validation | `apps/nsh-client/src/domain/review_reading.rs`, `apps/nsh-client/src/data/review_facts.rs` | Fact-citation & no-digit validation tests |
