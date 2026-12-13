# Tools, proposals and review

A [run](runtime.md) can use only host-registered tools. It has no arbitrary SQL, filesystem or shell access.

## Task and confirmation lifecycle

### Durable tasks & attempts

Submitting a message creates a durable task, owner turn and execution attempt in the same transaction as its display message. Explicit retry retains the task and turn under a new attempt (archiving the replaced native turn for run-details inspection without replaying it into future continuation). Clarification answers and card revisions continue the original artifact's task.

### Authoritative inline drafts

Use `propose_record` for one editable batch of 1–10 records (80,000 bytes maximum). Put the foods in one meal under `meal.foods`; separate meals or different record kinds occupy separate rows in `records`. Ask for missing information with `ask_user`, not a question embedded in a record batch.

The host stores the draft in `capture_drafts` and links it via `Message.capture_id` in one transaction. Model-supplied approval or account evidence is rejected; account matches stay host-marked inferred. `revise_record` binds to the exact draft snapshot offered to that run and rejects stale concurrent edits. Retrying a relative correction returns the idempotent existing outcome rather than applying edits twice.

### Explicit questions

`ask_user` stages 1–3 questions (stable IDs, optional reason, required flag, up to 4 options, nothing preselected) as durable UI proposals distinct from provider-native tool-call IDs. Staged choices persist across navigation and restart; stale question/option IDs are rejected.

### Atomic confirmation, receipts & Undo

Confirming writes all domain records, consumes the draft and records a durable `RecordAction` receipt (`saved` / `discarded` / `undone`, with reviewed snapshot) in one SQLite transaction. Any failure rolls back everything. Guarded Undo checks for intervening edits and remains process-local (never resurrected from restored history). Saved receipts cannot be silently mutated by the model.

### Saved expenses

**Saved expenses** are separate from draft revisions. `propose_reclassification` stages snapshots of up to ten ordinary two-posting expenses for one existing expense category in the same currency. **Confirm changes** writes only selected rows. **Undo category changes** restores their original categories after a second explicit confirmation. Both operations recheck the receipt and every affected transaction inside SQLite, then commit the entire batch and receipt together. A changed or missing record blocks the whole operation. Undo authority is process-local; restarting or restoring a backup keeps the receipt but never re-enables Undo. Discard writes no ledger entry. New money drafts can flag a matching signed amount and account within one day; the owner decides whether it is a duplicate.

## Read-only scopes and dependent calls

### Skills

In **Plans**, open a weekly review, monthly finances, spending check, net worth, health or record-quality skill. Inspect its read-only tools and edit the prompt before sending. Asking to save a new skill calls `propose_skill`: the response is a preview. **Save skill** adds a shortcut to this thread (up to twelve); **Open in composer** fills only an empty draft. An ordinary local review plan needs no model; a skill uses the selected model on explicit Send.

### Skill permissions

Only the visible prompt is used as the question. One to four allowed reads come from `read_records`, `analyze_records`, `summarize_finances`, `summarize_health`, published extension facts and granted `extc_` contexts. The scope filters the actual tool schemas, persists on the draft and submitted turn, and applies again on Retry. It cannot enable writes, memory search, web requests, nested skill creation or extension actions. Normal thread history and selected context still apply. Clearing the draft removes the scope. No skill runs in the background.

### Dependent calls

For a multi-tool question the model can use `plan_work` with up to four ordered tools and a short purpose for each. Only tools advertised in the run are eligible. A proposal or question can only end a plan. After two failures the model must revise, ask the owner or stop. At most two revisions may replace unfinished steps.

The trace derives progress from successful native results, including after restart; it never treats a proposed change as a confirmed write. The last successful public lookup can be reused within that run. Private records, extension grants and proposals are always rechecked. The eight-request budget includes planning.

### Local record & aggregate tools

`read_records` pages through dated records. For a whole period, use the domain Review calculations rather than adding up a page of results. `summarize_finances` keeps spending and income in each original currency and reports net-worth attribution or missing rates. `summarize_health` distinguishes logged and unknown days, averaging energy and macronutrients over days with recorded meals.

## Reports and calculations

**Analysis & plans** works without a configured model. Reports, Plans, Insights and Memory are separate views. The conversation can continue an eligible plan step in place. Asking about a report populates the current thread’s empty composer with its exact scope; sending still requires an owner action.

The local **Net worth & allocation** report shows CNY net worth, debt and the distribution of positive assets by type. It flags missing rates and holdings valued at cost. A configured monthly budget appears only when the period ends today and uses month-to-date spending, even for a weekly report.

For grouped comparisons, a local request and the `analyze_records` tool share one host calculation. Each report saves its request, totals and up to 20 groups. A source revision binds both periods to the matched transactions or daily health sources. Detail rechecks that revision and the calculated report, even if totals are unchanged. Stale or unversioned evidence offers recalculation.

The model can select a single highlight (`change`, `leader`, `coverage`, `drivers`, `trend` or `scenario`); the host renders it from the report. Invalid or unsupported selections leave the native report visible without commentary.

### Spending, scenarios and trends

**Spending breakdown** nets matched postings by transaction before counting payments. The finance crate prices the change in payment count at the prior mean, assigns the remaining gross change to average size and adds the signed refund change. The three effects reconcile to the cent. Both periods need purchases. Group contributions include an exact remainder. With eight prior payments, the large-payment check requires both three times the prior median and a difference of at least 50 currency units. Same-day matches and three evenly spaced payments (6–8 or 26–33 days apart) are review cues, never automatic edits or subscriptions.

**What-if** applies a 1–100% reduction to matched positive payments only. Refunds stay fixed. For current-month CNY the local sheet also shows the effect on the entire monthly budget. No ledger or goal changes.

**Trend** compares the last three equal windows within the requested dates, each at least three days with at least two matching days; health uses logged-day means, spending uses net totals.

### Comparisons and follow-ups

**Follow-ups** inherit omitted dates, comparison dates, currency and spending filters from the selected report. Changing the main date range recalculates the default previous range. `exclude` replaces exclusions, `also_exclude` adds to them, and `reset` starts a fresh scope. Health reports do not inherit spending filters. The same spending scope can be saved in a review routine.

**Money** uses expense postings in one currency, including refunds. Compare by category, merchant, weekday/weekend, day, account or repeat merchant. Repeat groups require at least two entries in either period; the headline covers all matches. Filtering, exclusions and omitting the largest positive transaction apply independently to each period.

**Health** averages energy, protein, weight, steps or sleep over days with that observation. Paired intake splits days with both observations by sleep below or at least seven hours; this is a descriptive comparison.

### Spending selection

`crates/navi-finance/src/review/scope.rs` selects expense postings by currency,
date and account. Text filters search both the stored account path and its
English alias regardless of the interface language. A drill-down excludes
the same largest transaction as its parent before narrowing to a merchant
or category. Display labels remain local to the client.

## Review plans

Create a plan manually or through `propose_review_plan`. Each explicit advance calculates one local report and saves it with the cursor. The first step anchors the week, month or trailing 90 days. Editing the scope or a completed step resets progress; changing upcoming steps preserves it. **Previous step** rewinds once, and completed source steps can be revisited directly. Earlier reports stay visible.

A workspace holds up to 12 reusable routines. The cross-thread picker reads saved templates from other active segments on request. It shows their source, steps and filters. Selecting one creates a fresh plan without messages, results, dates or progress. Restart never advances a plan.

### Linking steps

Define dependencies with `links` in `propose_review_plan`. For example, `[{"step":"merchant","from":"category"},{"step":"day","from":"merchant"}]` shows merchants in the highest-spending category, then daily spending at the leading merchant within that category. Each money step can use one earlier category or merchant result. A result can feed multiple later steps. Health steps never inherit a spending filter. The editor only offers valid links and moves.

### Conditions

Conditional steps use a link such as `{"step":"steps","from":"sleep","when":"decreased"}`. A condition compares the immediately preceding report with its own previous period: exact spending totals or unrounded means over recorded days. A conditional step cannot feed another link. If the direction does not match, the values tie or either period lacks observations, the owner can skip that step without creating a report, or remove the condition. A matched step runs only on request, in the original review scope. Both skip and advance recheck source revisions before saving progress.

### Checkpoints

Checkpoints record the source revision and highest positive net category or named merchant across all groups, before the display cap. The host verifies each ancestor before advancing. Exact account and payee filters apply after omitting the largest match once per period. If the evidence changes, revisit the affected step. Without a positive result, the owner can unlink that step to use the original scope. A saved routine never stores progress or computed winners.

## Local insights

**Today** shows the highest-ranked eligible finding. Opening its source or dismissing the notice clears the slot for the rest of that date. **Analysis & plans** lists enabled findings and lets the owner restore Today, prioritize a kind, pause it for seven days, hide it, reset its rule or turn off local insights. These controls are device preferences. Turning off insights stops new calculations.

| Owner feedback | Change on this device |
|---|---|
| Helpful / Less often | Adjust the ranking. |
| Inaccurate | Lower the rank and pause the topic for seven days. |
| Unusual week | Pause for seven days without learning a negative preference. |
| Handled | Pause for three days. |
| Recheck in 7 days | Hide from Today until then, then boost eligible findings of this type for one week. No background notification is scheduled. |

### Personal baselines

The foreground worker reads immutable domain snapshots. Only the latest result can be displayed.

- **Money.** Spending signals cover CNY budget pace, category changes net of refunds, unusually large purchases, frequent merchants and regular payments. Balance drops include transfers. Net worth comparisons require complete attribution and disclose cost fallback.
- **Health.** Compare the last seven complete days with the preceding 28, requiring at least three and seven recorded days respectively. A week-long gap requires at least 14 earlier observations. Moving farther from a saved energy or weight goal raises priority.
- **Today threshold.** For a Today health-change notice, at least three recent dates must each have two prior samples on the same weekday. The median deviation from those weekday medians must independently meet the metric threshold, agree with the weekly direction and reach twice the median absolute deviation of the matched history. A single spike can still appear in Insights without a Today reminder.

Active preferences are shown separately when recall is enabled; calculated patterns never become saved memories.

### Comparing paired days

Paired evidence compares energy on days with and without a delivery keyword, weekday and weekend spending and energy, or next-morning sleep after days below versus at or above median steps. Both groups need at least four paired days. Small differences stay available on demand but do not trigger Today notices. Expand a finding for the dates and source records. Differences describe recorded samples, not causes.

## Web and extension tools

### Optional web research

Web research uses an owner-provided Brave Search API key (app-private, excluded from backups). Public-page fetches validate non-private destinations, cap redirects/timeouts and bound responses to **1 MiB** (no JS execution, login or PDF parsing). Web text is untrusted evidence, never tool authorization.

### Extension capabilities (per-turn registry)

The registry combines granted extension read handlers (`assistantTool`), declared canonical `agent_contexts` (`extc_<pkg>_<ctx>`, reusing the bounded native query queue) and opt-in structured `model_tasks` (`extm_<pkg>_<task>`, where the active model submits a schema-checked result recorded as a durable artifact without spawning a second provider call). Revoked or changed grants discard late results.

### AI-authored extension proposals

`propose_extension` accepts inert `source_json` (`{manifest, script}`), validates metadata and signs a local `.nshpkg` with an ephemeral key before presenting an unexecuted proposal card. Installation, updates and grants still require the owner's native review flow.

See [runtime limits](runtime.md#execution-and-cancellation), [memory permissions](memory.md) and [extension contracts](../extension-platform.md).
