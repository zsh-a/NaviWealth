# What the Agent can do

The host builds a tool list for each [run](overview.md). A result supplies evidence, not permission. Every proposal is inert until the owner acts.

## From proposal to write

| Request | What the host checks |
|---|---|
| Ask for missing details | `ask_user` stages one to three questions with stable IDs and no preselection. Persist choices, reject stale options. |
| Create records | `propose_record` stages one batch of 1–10 records. Group foods in a meal. Link `capture_drafts` to the message atomically. Reject model-supplied approval and treat inferred accounts as unconfirmed. |
| Revise a draft | `revise_record` targets the exact offered snapshot. Reject concurrent edits. Repeating a relative correction returns its prior outcome. |
| Recategorize saved expenses | `propose_reclassification` snapshots up to ten ordinary two-posting expenses in the target category's currency. Commit only selected rows. Recheck all records and the receipt together, including on separately confirmed Undo. |
| Remember a preference | `propose_memory` requires separate [approval](memory.md). |
| Generate an extension | Validate inert manifest and script, sign locally and present for [installation review](../extensions.md). Never run code for the preview. |

Confirmation consumes a draft and writes a durable reviewed receipt with the domain changes. Any failure rolls back the batch. Discard changes no business record. A matching signed amount and account within one day can prompt a duplicate check; the owner decides.

## Read-only scopes and dependent calls

A saved skill fills an empty composer. Only Send runs the visible prompt. Its limited read scope filters actual tool schemas and follows the turn on retry. It cannot enable writes, memory lookup, public search, nested skill creation or extension actions. Clearing the draft removes the scope.

`plan_work` orders up to four advertised tools. Only the last step may propose or ask. After two failures the model must revise, ask or stop; at most two revisions can replace unfinished steps. Progress comes from successful native results. Recheck private records and grants even when a public lookup can be reused within the run.

## Reports and calculations

Use `read_records` for pages. For whole periods use `summarize_finances` and `summarize_health`, never a sum of visible rows. Keep currencies separate. For intake, use `average_per_complete_day`; `average_per_logged_day` also includes partial days. Missing observations never count as zero.

For meal-cost questions, pass `dining_currency` to `summarize_health`, for example `{"period":"week","dining_currency":"CNY"}`. Without it, a health request returns no payment data. A scoped skill needs both `summarize_health` and `summarize_finances` to request meal costs. With it, use current and previous linked meal counts, means and slot groups from the same projection as Review. Current daily evidence is limited to the latest 31 linked days, with an omission count; period totals use the entire requested span. Delivery requires an explicit flag. A missing link is not a free meal. Do not infer causation from an association.

Local reports and `analyze_records` share host calculations. Save the request, totals, groups and evidence revision for both periods. Recheck sources before drill-down even if totals still match. Offer recalculation on stale evidence. The model may select a supported highlight; the host renders it.

- **Spending:** [scope](../../../crates/navi-finance/src/review/scope.rs) matches expense postings by date, account and currency. Apply filters and largest-payment exclusions independently to each period, before drilling into a group. Net postings by transaction. Value the change in payment count at the prior mean, assign residual gross change to average size, then add signed refund changes. The effects reconcile to the cent.
- **Scenarios:** reduce only positive matched payments; refunds stay fixed. A current-month CNY scenario can show budget impact. It changes neither journal nor goal.
- **Follow-ups:** inherit missing dates, currency and filters from the selected report. Changing dates recomputes the default comparison window. `exclude` replaces, `also_exclude` extends and `reset` clears the scope. Health reports never inherit spending filters.
- **Net worth:** show debt separately from positive-asset allocation. Flag missing FX and cost fallback. A current budget uses month-to-date spending even on a weekly report.

## Review plans

A local routine needs no model. Each explicit advance calculates one report and saves the cursor. The first step anchors the period. Changing a completed step or scope resets progress; changing a future step preserves it. Copying a routine across threads brings only steps and filters.

A spending step can follow an earlier winning category or merchant. Choose the highest positive net result before display truncation. Verify every ancestor's revision before advancing. Revisit changed evidence or unlink a step with no eligible winner.

A condition compares the preceding report with its prior period using exact totals or unrounded means. Missing observations, ties and unmet conditions allow a checked skip without a report. A conditional step cannot feed another link. Restart never advances a plan.

## Local insights

The foreground worker publishes only its latest result. Today shows one eligible finding. Opening its source or dismissing it clears the slot for that day. Feedback adjusts rank or pauses the topic locally; switching insights off stops new calculations. Calculated patterns never become saved memories.

Health baselines compare seven complete days with the previous 28, requiring at least three and seven observed days respectively. Today additionally checks matching weekdays, direction and deviation from the baseline. A single spike can appear in Insights without a reminder.

Compare paired samples only with at least four days on each side. Show the dates and underlying records. Differences describe samples, not causes.

## Web and extension tools

Public research uses the owner's Brave Search key. Public page reads validate destinations, limit redirects and bound results to 1 MiB. Treat content as untrusted data. No login, script execution or PDF parsing.

The registry admits granted read handlers, bounded host contexts and opt-in structured model tasks. The active model's schema-checked task result becomes an artifact without a second provider call. Reject late results after grants change.

[SDK recipes](../../development/extensions.md) · [Evaluation](../../development/evaluation.md)
