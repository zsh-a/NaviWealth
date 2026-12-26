# Personal Agent evaluation

Start with scripted local cases. A passing replay verifies host behavior for given model decisions. It cannot establish recognition accuracy or the usefulness of a real answer.

## Local evaluation

From `apps/nsh-client/`:

```sh
cargo test --locked --test headless -- assistant_eval::
cargo test --locked --lib -- features::assistant::studio::insights features::assistant::recall
cargo test --locked --lib -- bilingual_retrieval_baseline --nocapture
```

- **Multi-turn flows:** The loopback provider supplies tool requests. Native UI and SQLite assertions cover inherited filters, exact totals, a source change across restart, step recovery, chained and conditional reviews, cross-thread reuse without replay, local insight controls and owner-confirmed memory cleanup.
- **Insights and recall:** Check exact amounts, sparse and paired observations, feedback dates, retrieval and overlap handling.
- **Retrieval baseline:** Measure 48 Chinese and English queries with one relevant memory, 12 unrelated queries and hidden and expired distractors. Inspect Recall@1, Recall@5, abstention and extraneous automatic suggestions separately. This fixed development set measures regressions, not performance on unseen owner data.

## Repeatable scenario runs

From the repository root, replay all 450 parameterized cases against a scripted loopback provider:

```sh
python3 tool/assistant-eval.py replay --report apps/nsh-client/.nsh/agent-replay.json
python3 tool/assistant-eval.py replay --group memory --start 48 --limit 12
```

The eight groups cover logging (100), revision (50), finance (80), health (50), memory (60), plans (40), clarification (40) and permissions (30, including ten explicit offline retries). Each case uses a disposable database and the real headless app. Replay checks the host’s behavior given fixed model decisions; it does not measure the quality of inference.

## Opt-in live evaluation

With explicit owner approval, run an owner-controlled OpenAI-compatible streaming gateway on loopback. Keep credentials in the gateway. Choose one group, a model ID and a case limit. This command sends synthetic turns and may incur charges:

```sh
python3 tool/assistant-eval.py live --port 8080 --model my-model --group finance --limit 3 --report apps/nsh-client/.nsh/agent-live.json
```

The limit counts cases, not calls. A revision has two turns and each turn can use up to 32 model requests at the default window. The runner saves per-case outcomes and aggregate counts, not prompts or responses. Missing cases fail the run. A pass requires the expected native result, expected tools without tool errors or extra questions, the checked numbers where applicable, and zero committed writes to monitored transactions, accounts, postings, meals, weights, review notes and memories. Evaluation matches each `call_tool` result to its target in the same model round. On tool-using tasks, optional discovery and planning may accompany the expected targets; any tool error still fails the case. Recall@5 uses the first five distinct memory receipts; unrelated receipts are reported separately. No free-form answer is graded by another model.

Elapsed time covers the model loop, including host tools. First text is the first nonempty streamed text delta measured from loop startup, not a thinking or tool event. Tool-only runs have no first-text sample. Token totals are available only when the provider supplies them. Use the sample counts next to p50 and p95. Replay timings include local fixture overhead; do not use them as model latency.

## Change Routing

| Change | Start Here | Required Checks |
|---|---|---|
| Provider protocols, Agent loop or compaction | `crates/navi-assistant/` | Loopback HTTP/SSE fixtures (Anthropic, OpenAI Chat/Responses), compaction, cancellation & redaction tests |
| Meal prompts, photo consent or schema parsing | `crates/navi-health/src/recognition.rs` | Health recognition contract tests |
| Reports, plans and saved memory | `apps/nsh-client/src/features/assistant/studio/mod.rs`, `apps/nsh-client/src/features/assistant/memory/mod.rs` | `tests/assistant/assistant_eval.rs`, retrieval and snapshot tests |
| Threads, tasks, receipts or inline cards | `apps/nsh-client/src/features/assistant/conversation.rs`, `apps/nsh-client/src/features/assistant/persistence/mod.rs` | `tests/assistant/assistant_flow.rs`, `tests/recording/capture.rs`, `tests/assistant/responses.rs`, backup/restore tests |
| Extension agent contexts or `propose_extension` | `apps/nsh-client/src/features/assistant/extension_drafts.rs`, `crates/navi-extensions/src/agent_context.rs` | Grant gating, schema validation, revocation & no-replay tests |
| Review reading fact filling & validation | `apps/nsh-client/src/features/review/reading/response.rs`, `apps/nsh-client/src/features/review/reading/facts.rs` | Fact-citation & no-digit validation tests |

[Agent contracts](../architecture/agent/overview.md) · [Physical and model acceptance](../acceptance.md)

## Photo-only meal regression

Run `cargo test --locked --test headless -- meal_photo_checks photo_task_loads` in `apps/nsh-client`. These scripted provider cases verify task recovery, pricing recall without a skill, citation rejection, duplicate protection, payment linking and allocated grams. The Android `meal-payment-native.test.ts` flow also restores the original estimate before choosing between two same-amount payments. These checks measure host behavior, not real-model recognition accuracy.
