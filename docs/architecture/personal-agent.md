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

NaviWealth embeds `rpi-agent` and `rpi-ai` from [pi-rust v0.29.0](https://github.com/bigfish1913/pi-rust/tree/v0.29.0) (pinned commit `6d697126b4149fd1fd69d4c741c6103b37ddc615`) inside `crates/navi-assistant/`. It deliberately excludes `rpi-harness`, pi-rust's CLI/TUI, native `cdylib` plugins, shell/file tools and any remote server or background scheduler.

| Layer | Code Authority |
|---|---|
| Provider adaptation, Agent loop & bounded single-turn calls | `crates/navi-assistant/` |
| Source-bound context compaction & projection | `crates/navi-assistant/src/compaction.rs` |
| Reactive orchestration, consent, cancellation & proposals | `apps/nsh-client/src/data/assistant.rs` |
| Read-only local tools & memory/record proposals | `apps/nsh-client/src/data/assistant_tools.rs` |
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
- **Automatic rollover:** On an ordinary new submission, changing the model destination or approaching the 4 MiB segment cap rolls over atomically to a fresh context segment in the same thread, moving the unsent composer state with it. Prior provider-native tool IDs and attempts stay archived in the previous segment and are never replayed to a different model destination. A bounded earlier display excerpt is quoted as untrusted historical context.
- **Source-bound context compaction:** Each submitted run bounds serialized text context to **120,000 UTF-8 bytes**. When an explicit new message exceeds this budget, at most two tool-less summary calls (input ≤ 64,000 bytes, output ≤ 12,000 bytes, sharing the run's budget and Stop action) summarize earlier complete turns while keeping the two most recent prior user turns verbatim. `ContextSummary` binds its covered native prefix by SHA-256 digest over canonical image-redacted history and is saved atomically with full history on `SummaryUpdated`. Failed or oversized single turns fall back to whole-turn trimming with a visible notice. Summaries are untrusted conversation context—never system instructions, approval or cross-task memory.
- **Consent:** Model profiles support **Anthropic Messages**, **OpenAI Chat Completions** and **OpenAI Responses** (`store: false`, local stateless replay). Destination-scoped v3 consent covers submitted text/images, bounded same-thread history, account context, recalled memories and tool-read records; opening a thread or typing locally sends nothing.

> **Pinned provider note:** Keyless OpenAI Chat sends no `Authorization` header, whereas pinned pi-rust v0.29.0 Responses sends an explicitly empty `Authorization` header to suppress environment-key fallback. Gateways rejecting empty headers require an explicit key. The app never borrows credentials from process environment variables.

## Task Lifecycle, Artifacts & Inline Record Review

1. **Durable tasks & attempts:** Submitting a message creates a durable task, owner turn and execution attempt in the same transaction as its display message. Explicit retry retains the task and turn under a new attempt (archiving the replaced native turn for run-details inspection without replaying it into future continuation). Clarification answers and card revisions continue the original artifact's task.
2. **Authoritative inline drafts:** A structured record proposal (`propose_record`, bounded to 10 cards / 80,000 bytes) creates or revises a `capture_drafts` row and links it via `Message.capture_id` in one transaction. Model-supplied approval or account evidence is rejected; account matches stay host-marked inferred. `revise_record` binds to the exact draft snapshot offered to that run and rejects stale concurrent edits. Retrying a relative correction returns the idempotent existing outcome rather than applying edits twice.
3. **Explicit questions:** `ask_user` stages 1–3 questions (stable IDs, optional reason, required flag, up to 4 options, nothing preselected) as durable UI proposals distinct from provider-native tool-call IDs. Staged choices persist across navigation and restart; stale question/option IDs are rejected.
4. **Atomic confirmation, receipts & Undo:** Confirming writes all domain records, consumes the draft and records a durable `RecordAction` receipt (`saved` / `discarded` / `undone`, with reviewed snapshot) in one SQLite transaction. Any failure rolls back everything. Guarded Undo checks for intervening edits and remains process-local (never resurrected from restored history). Saved receipts cannot be silently mutated by the model.
5. **Bounded execution & recovery:** Runs cap at **8 model requests** and **150 seconds**, with direct stream cancellation and coalesced UI streaming (including bounded in-memory Run details: 32 steps, 2 KiB per thinking block, excluding raw tool args/signatures/error bodies). Process startup and backup restore mark `Running` attempts `Interrupted` and never auto-replay requests or tools. Deleting a thread removes only unshared pending drafts, leaving confirmed records and approved memories intact.

## Image Evidence

- The composer accepts up to **4 images per request** (max 4096 px edge, 4 MP, **2 MiB** each; metadata stripped; lossless PNG preferred for legible receipts/screenshots, high-quality JPEG fallback).
- Messages distinguish explicitly attached `images` (used for thumbnails and recent-image selection) from `request_images` (actual evidence sent on that turn, reused on retry). Both participate in photo retention, GC and backup remapping.
- Every native history checkpoint replaces base64 image blocks with explicit image-omitted text so image bytes never inflate the 4 MiB context budget or provider replay history.
- Requests number selected images; proposed meals must cite an exact sent `source_image` index or `null` so unrelated screenshots/scale photos are never attached to saved meals.

## Tools, Web Research & Extension Capabilities

Only host-registered tools are exposed to a run—no arbitrary SQL, filesystem or shell access exists:

- **Local record & aggregate tools:** Date-bounded, paged record queries plus complete-period finance and health summaries reusing domain Review calculations (exact native currencies, explicit comparison dates, missing observations and valuation/FX provenance).
- **Memory tools:** Read approved cross-task memories or stage an unapproved memory proposal; only explicit owner confirmation persists a memory (committed atomically with pending-list removal).
- **Optional web research:** Uses an owner-provided Brave Search API key (app-private, excluded from backups). Public-page fetches validate non-private destinations, cap redirects/timeouts and bound responses to **1 MiB** (no JS execution, login or PDF parsing). Web text is untrusted evidence, never tool authorization.
- **Extension capabilities (per-turn registry):** Combines granted extension read handlers (`assistantTool`), declared canonical `agent_contexts` (`extc_<pkg>_<ctx>`, reusing the bounded native query queue) and opt-in structured `model_tasks` (`extm_<pkg>_<task>`, where the active model submits a schema-checked result recorded as a durable artifact without spawning a second provider call). Revoked or changed grants discard late results.
- **AI-authored extension proposals:** `propose_extension` accepts inert `source_json` (`{manifest, script}`), validates metadata and signs a local `.nshpkg` with an ephemeral key before presenting an unexecuted proposal card. Installation, updates and grants still require the owner's native review flow.

## Review Reading & Single-Turn Calls

Review readings (`data::vision::read_review`) and model connection tests use `navi-assistant`'s text-only single-turn API (`recognition::complete`: 1 request, no retries, no tools/images/history, 32 MB input / 100 KB decoded output bounds).

- Review readings send only app-computed period summary facts (`pages/review_facts.rs`, never raw records, notes or photos) after explicit destination consent.
- `domain::review_reading` rejects any reply containing digits or uncited fact IDs (`READING-NUMBER`, `READING-FACT`, `READING-SHAPE`); every displayed figure is filled in by the host.

## Failure Diagnostics

Only fixed allowlisted diagnostic codes cross the provider boundary (authentication, permissions, quota/rate limit, HTTP status, network/TLS, image support, incomplete/empty stream, output truncation, JSON/schema/protocol errors, timeout, cancellation) alongside localized recovery hints and app version. Upstream response bodies, thinking text, owner input, images and API keys are never written to diagnostics or logs.

## Backup, Restore & Legacy Migration

- **Normalized backup scope (schema 56+):** Encrypted backups include logical threads, context segments, normalized messages/replay/tasks/attempts/artifacts/receipts, unapproved proposals, approved memories, **conversation-linked** `capture_drafts` and their referenced photos. Unlinked legacy capture drafts and all API keys are excluded.
- **Atomic restore:** Validates IDs, foreign references, context-summary hashes, record values and safe photo filenames before replacing tables in one transaction. Photo name collisions remap all message/draft references; missing incoming photos receive fresh unavailable names so unrelated local files are never bound as evidence. Pre-assistant backups preserve existing assistant data.
- **Legacy migration:** Historical `meal_drafts` and unlinked standalone capture drafts migrate atomically into linked conversation cards on startup without making model calls or replaying retired capture tool loops.

## Change Routing

| Change | Start Here | Required Checks |
|---|---|---|
| Provider protocols, Agent loop or compaction | `crates/navi-assistant/` | Loopback HTTP/SSE fixtures (Anthropic, OpenAI Chat/Responses), compaction, cancellation & redaction tests |
| Meal prompts, photo consent or schema parsing | `crates/navi-health/src/recognition.rs` | Health recognition contract tests |
| Threads, tasks, receipts or inline cards | `apps/nsh-client/src/data/assistant/conversation.rs`, `apps/nsh-client/src/data/assistant_store.rs` | `tests/assistant_flow.rs`, `tests/capture.rs`, `tests/responses.rs`, backup/restore tests |
| Extension agent contexts or `propose_extension` | `apps/nsh-client/src/data/assistant_extension.rs`, `crates/navi-extensions/src/agent_context.rs` | Grant gating, schema validation, revocation & no-replay tests |
| Review reading fact filling & validation | `apps/nsh-client/src/domain/review_reading.rs`, `apps/nsh-client/src/pages/review_facts.rs` | Fact-citation & no-digit validation tests |
