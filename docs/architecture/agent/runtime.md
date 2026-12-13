# Model runtime and consent

The [Personal Agent](overview.md) orchestrates requests locally. Inference and summary generation use the configured provider.

## Destination and credentials

NaviWealth embeds `rpi-runtime`, `rpi-agent` and `rpi-ai` from [pi-rust v0.29.0](https://github.com/bigfish1913/pi-rust/tree/v0.29.0) (pinned commit `6d697126b4149fd1fd69d4c741c6103b37ddc615`) inside `crates/navi-assistant/`. `RuntimeConfig::resolve` selects the explicitly configured model and binds its credentials using an in-memory owner declaration and empty environment source. The app registers its no-redirect HTTP transport; no ambient proxy or credentials are inherited, and a mismatched resolved destination is rejected.

The same model-account adapter configures conversation, Review, extension model tasks and connection tests. The owner saves multiple named profiles and selects one global default; `settings::ready_account()` resolves that selected profile for every new runtime call. Protocol, normalized endpoint and model identify a unique destination. A selected profile is not changed by adding other profiles; switching is explicit and independent of session history.

Existing requests retain their captured account. Model operations guard switching while an owner task is running. Profile metadata is kept locally; each key has its own separate secret entry, excluded from backups. Existing single-account settings migrate into a named profile without losing credentials.

### Consent

Model profiles support **Anthropic Messages**, **OpenAI Chat Completions** and **OpenAI Responses** (`store: false`, local stateless replay). Destination-scoped v3 consent covers submitted text/images, bounded same-thread history, account context, recalled memories and tool-read records; opening a thread or typing locally sends nothing.

> **Pinned provider note:** Keyless OpenAI Chat sends no `Authorization` header, whereas pinned pi-rust v0.29.0 Responses sends an explicitly empty `Authorization` header to suppress environment-key fallback. Gateways rejecting empty headers require an explicit key. The app never borrows credentials from process environment variables.

## Execution and cancellation

`rpi-agent::run_agent_loop` owns the native tool/message lifecycle. The host installs `AgentLoopConfig` hooks for bounded context conversion, deadline checks before tools, stopping at the request budget and native usage aggregation. A direct `AgentEmitter` checkpoints ordered message-end events without a second stateful Agent or broadcast queue. All model calls, including compaction summaries, use one bounded provider-request driver for terminal events, cancellation, timeout, error classification and response limits. The runtime exposes native `Usage`; costs remain unconfigured for arbitrary owner models.

### Bounded execution & recovery

While a reply streams, the owner can stop it or type a text message. The first tap on Send shows the destination and delivery options. Subsequent taps queue text after the reply in the same conversation and model, unless send confirmation is enabled. Long-press Send to choose a different mode:

- **Next step** supplies a correction to the agent loop at a provider boundary within the original request budget. A correction appears at its delivery point in the transcript and links back to the original question for manual retry.
- **After reply** starts a separate task after a successful turn. A correction still waiting at the end of the run can also follow this path.
- **Stop and send** cancels the current run, waits for its terminal save, then sends only the replacement. Other waiting drafts stay paused.

Up to five waiting drafts persist per segment. Tap one to withdraw or discard it, or change its delivery mode while live. With text already in the composer, withdrawal swaps the drafts and pauses the displaced text. Only the current process holds delivery permission for a live run. The host checks the destination and consent again before delivery; unresolved proposals, failed runs and ordinary stops leave follow-ups paused. A restart or restore never sends waiting drafts. Withdraw a paused draft to review it before sending again.

Failures and stops show recovery actions at the affected request, even if a local report is appended later. A manual retry of a failed or interrupted run uses the latest owner message and the attempt with the same `history_start`. It combines the original text with corrections delivered to that message and reuses its `request_images`. Waiting drafts are not corrections.

Runs cap at **8 model requests**, **150 seconds** and **8,192 output tokens per ordinary request**, with direct stream cancellation and coalesced UI streaming (including bounded in-memory Run details: 32 steps, 2 KiB per thinking block, excluding raw tool args/signatures/error bodies). Native provider usage includes summary calls in the run result. Process startup and backup restore mark `Running` attempts `Interrupted` and never auto-replay requests or tools. Deleting a thread removes only unshared pending drafts, leaving confirmed records and approved memories intact.

### Why not the full harness?

The pinned `rpi-harness` always pulls `rpi-tools` (including shell/file and broad image dependencies). Its `durable-sqlite` option uses `rusqlite 0.31`/`libsqlite3-sys 0.28`, which Cargo rejects alongside NaviWealth's `rusqlite 0.43`/`libsqlite3-sys 0.40` due to the shared native `sqlite3` link name. The non-SQLite harness can resolve but adds a second session contract and coding-oriented compaction. Keep the existing source-bound context summary and transactional SQLite conversation store until upstream can provide a lightweight compatible boundary that replaces both rather than layering another store. Pi's CLI/TUI, native plugins, shell/file tools, remote server and background scheduler are out of scope.

## Review Reading & Single-Turn Calls

Review readings ([`vision::read_review`](../../../apps/nsh-client/src/features/models/vision/mod.rs)) and model connection tests use `navi-assistant`'s text-only single-turn API (`recognition::complete`: 1 request, no retries, no tool execution/images/history, 32 MB input / 100 KB decoded output bounds). Structured `emit_result` is an output envelope, not an executed tool. The terminal result includes the native model identity and provider-reported usage.

- Review readings send only app-computed period summary facts (`features/review/review_facts.rs`, never raw records, notes or photos) after explicit destination consent.
- [`review_reading`](../../../apps/nsh-client/src/features/review/review_reading.rs) rejects any reply containing digits or uncited fact IDs (`READING-NUMBER`, `READING-FACT`, `READING-SHAPE`); every displayed figure is filled in by the host.

## Failure Diagnostics

Only fixed allowlisted diagnostic codes cross the provider boundary (authentication, permissions, quota/rate limit, HTTP status, network/TLS, image support, incomplete/empty stream, output truncation, JSON/schema/protocol errors, timeout, cancellation) alongside localized recovery hints and app version. Upstream response bodies, thinking text, owner input, images and API keys are never written to diagnostics or logs.

The local operational recorder correlates admitted agent runs, tool and
summary stages and bounded model calls using random diagnostic trace IDs.
It records only fixed outcome codes and elapsed time; no model request or
reply content enters [operational diagnostics](../data-runtime.md#operational-diagnostics).
