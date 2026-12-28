# Navi Assistant

Host-independent, bounded agent execution for NaviWealth. The crate embeds
`rpi-runtime`, `rpi-agent`, `rpi-ai` and the `rpi-harness` compaction functions from pi-rust v0.29.0, pinned to commit
`6d697126b4149fd1fd69d4c741c6103b37ddc615`. The harness brings in tools and durable types as build dependencies. No coding tools, plugins, session tree or second storage backend are registered.

Call `run` on a Tokio runtime with an owner-configured provider, serialized
history, a new submitted prompt and explicit host tools. `ToolHandler` performs
only the operations the application registers. The application owns consent,
draft confirmation, business transactions and persistence. Tool failures use
safe machine-readable codes; raw upstream diagnostics are not exposed.

For [OpenCode Go](https://opencode.ai/docs/console/go/#where-can-i-use-it),
supply `Config.session` with the host user agent and a stable local segment
key. The adapter derives an opaque `x-opencode-session` before binding the
model. It adds these headers only to the official HTTPS service under
`opencode.ai/inference/go` or `opencode.ai/zen/go`. A standalone check or
reading uses a new key. Other services ignore this field.

Set `ToolSpec.completion` to `Completion::Continue` for evidence the model needs
to read, or `Completion::EndTurn` for a successful call that should wait for
the owner. For a dispatcher, use `Completion::Dispatch` with the deferred targets
from the current offer. The runtime validates nested arguments against the
target schema and calls the handler with its real name and parameters. Errors allow correction within the remaining request budget.
The runtime does not infer this behavior from a tool name.

Use `run_interactive` to supply an optional `Steering` callback. The loop
polls it between provider turns for owner-approved text. Corrections share the
current run's request budget. The host owns the queue and starts a separate run
for [follow-ups after a reply](../../docs/architecture/agent/overview.md#execution-and-cancellation).

Model resolution and credential binding use `rpi-runtime` with one explicit
owner declaration and an empty environment source. The host supplies a
no-redirect HTTP transport. Agent runs use Pi's native `run_agent_loop`, direct
ordered `AgentEmitter` checkpoints and `AgentLoopConfig` hooks for context,
request limits and usage. Agent, one-shot and summary requests all share one
bounded provider stream driver.

`Event::Checkpoint` contains the complete transcript, retaining native message,
tool-call and reasoning identities. Persist it on the host. Restoring history
does not execute anything; a new submitted turn is required. Interrupted calls
receive error results indicating an unknown outcome, rather than being replayed.
If the host stops waiting before the worker returns, use `close_interrupted_calls`
on the last checkpoint before saving the interrupted turn.
The host must still make proposed mutations idempotent and confirm them before
writing business data; persisted conversation is not an exactly-once transaction.

The default model window is 262,144 tokens (256K). Set `Limits::with_context_window`
to the endpoint's input + output capacity. For a conversation, then apply
`Limits::for_conversation`. This scales the request count to the window divided
by per-call output capacity, clamped to 8–32 calls. The shared deadline allows
20 seconds per budgeted call, up to ten minutes. The default 256K conversation
allows 32 calls and up to 8,192 output tokens per answer. Pi's `transform_context` runs before
each request, including tool continuations. It projects a copy, retaining the
full event transcript. Under pressure it shortens older read results first,
then asks the configured model to update the summary of complete earlier turns.
At most two summary requests, each with a bounded input, share the run's request
budget, deadline and cancellation; no tools are supplied to these requests.
Recent turns and their tool-call/result groups remain intact. A failed or
impossible summary falls back to complete-turn trimming with `ContextTrimmed`;
the original history remains available to the host in either case. `RunResult`
includes the request count and native provider-reported `Usage`, including
reported summary usage; arbitrary owner model prices are not assumed.

Pass a saved `ContextSummary` in `Config.context_summary` to reuse it.
Use `Config.earlier_context` only within the same thread and uninterrupted
model destination. Supply the latest summary, bounded display excerpts and,
when needed, one archived segment with its covered count. Handle
`EarlierSummaryUpdated` by validating and saving against that archive; never
apply its indices to the active transcript. New summaries require five JSON
strings: goal, constraints, decisions, evidence and pending. A split turn
publishes no intermediate summary.

Explicit context-length rejection before output allows one smaller request per
run without replaying tools. The profile window is unchanged. The current
segment's own summary takes precedence. Its
message boundary and SHA-256 digest bind it to a complete native history prefix.
`validate_context_summary` rejects stale or malformed pairs. `SummaryStarted`
is a progress event; `SummaryUpdated` carries the summary and full history for
one atomic host save. The result also carries the latest summary. Summaries are
quoted untrusted conversation data in model input, never system instructions,
owner approval or cross-session memory. Generating, restoring or replaying a
summary never executes a historical tool call. Cross-session memory remains an
explicit host tool.

HTTP adapters use the owner's explicit credentials and never fall back to
environment credentials or follow redirects. HTTP endpoints remain supported
for an explicitly configured local model service; endpoint consent belongs to
the application. Keyless Chat Completions sends no authentication header.
The pinned Responses adapter requires an authentication header name, so a
keyless Responses profile sends an explicitly empty `Authorization` header.
It sends no credential and never inherits an environment key; servers that
reject empty headers need an explicit key or a later upstream anonymous-mode
adapter. Anthropic profiles still require their configured key.

Use `recognition::check_model` to test a profile. It makes one text request
through the conversation provider, requires a single `check_connection` call
with `{"status":"OK"}`, and never dispatches it. Compare the returned model ID
with the requested ID. Missing provider metadata is `None`, not a match.

For a Review reading, use `recognition::complete`
with a text-only `LlmRequest`: one user prompt, optional system instructions,
output limit and optional result schema. It uses the same configured provider
but cannot execute tools, replay history or accept images. The constrained
`emit_result` envelope or bare JSON must pass the same local schema check.
Only terminal output is returned, with the available model identity and native
usage. One request, no retry; dropping or cancelling the call closes the provider stream.

Validation:

```sh
rtk cargo fmt --manifest-path crates/navi-assistant/Cargo.toml --all -- --check
rtk cargo clippy --manifest-path crates/navi-assistant/Cargo.toml --all-targets --locked -- -D warnings
rtk cargo test --manifest-path crates/navi-assistant/Cargo.toml --locked
```

Tests include real local SSE protocol fixtures for Anthropic Messages, OpenAI
Chat Completions and OpenAI Responses; deterministic multi-step runs and
continuation; cancellation; bounded execution and context; and error redaction.
