# What the Agent can do

The host builds a tool list for each [run](overview.md). A result supplies evidence, not permission. Every proposal is inert until the owner acts.

## Look up a tool and call it

The four model-facing functions are `find_actions`, `call_tool`, `prepare_actions` and `ask_user`. Other tool names in this guide are targets of `call_tool`. For example, to look up trades:

```text
find_actions({"scope":"tools","query":"read_records"})
call_tool({"name":"read_records","arguments":{"kind":"trades"}})
```

An exact target name loads only that definition. Otherwise use keywords or browse with `offset` and the returned `next_offset`. Each page includes up to eight tools within a 48,000-byte entry budget. Check `parameters` for the input shape and `ends_turn` for calls that wait for the owner on success. When there are at most 64 targets, the dispatcher includes their names as a hint. Larger offers use the same lookup and invocation without embedding the name list.

### Check a photo against saved records

```text
find_actions({"scope":"tools","query":"propose_record","task":"公司食堂 称重午餐","related":{"kind":"meal","merchant":"公司食堂"}})
```

A validated `related` filter can trigger skill and memory retrieval even without a separate `task`, including on a photo-only turn. When offered, `query_metrics` supplies relevant metric names and `read_goals` supplies up to three applicable active targets. A plain catalog lookup shares neither records nor goals. With `read_records` offered, `related_records` returns same-day leads (`day` defaults to the selected record day, otherwise today). Meals exclude linked purchases and include a separate page of saved meals with their payment IDs. Receipts include linked purchases but no meal list. Supply a known local `time` (HH:MM) to rank nearby purchases before pagination. Match an optional merchant substring or exact major-unit `amount` with `currency`. For `trade`, supply a security ID, name or bound ticker. Each list returns at most six entries plus its total. For `activity`, compare logged meal totals, weight and wearable observations. Do not infer identity from timing or turn missing readings into zero.

A linked meal draft can also offer a local calculation for one applicable, exact-merchant CNY price memory, such as `公司食堂每 100 克 4 元`. The owner reviews the charge and applies the allocation explicitly. Removing the link restores the pre-allocation weights unless they were manually edited.

Use `ask_user` for ambiguous matches. On a meal, `existing_payment` references a saved ID, diner count and delivery flag. For single-diner, wholly weighed dine-in food, `weighed_portion` can omit amount and use the purchase snapshot. Include currency, price and basis grams. If using a shared price, cite its `memory_revision` from this attempt. The host rejects unknown citations and keeps the calculation inputs and original estimates on the draft. Removing a payment restores estimates only when the payment supplied the amount. Manual gram changes clear the calculation. For delivery, shared bills or mixed prices, supply the actual weighed food charge, no more than the owner's share. A link is only committed with the meal after confirmation and a fresh payment check.

## From proposal to write

| Request | What the host checks |
|---|---|
| Ask for missing details | `ask_user` stages one to three questions with stable IDs and no preselection. Persist choices, reject stale options. |
| Create records | `propose_record` stages one batch of 1–10 records. Group foods in a meal. Link `capture_drafts` to the message atomically. Reject model-supplied approval and treat inferred accounts as unconfirmed. |
| Revise a draft | `revise_record` targets the exact offered snapshot. Reject concurrent edits. Repeating a relative correction returns its prior outcome. |
| Correct saved records | `propose_record_changes` stages up to 50 distinct transactions, meals, weights and daily notes together. Review the originals, edit fields inline and select which rows to apply. |
| Set or adjust goals | `propose_goals` previews up to six versioned targets. The owner can edit or drop individual changes. The remaining goals, original settings and receipt commit together. |
| Remember a preference | `propose_memory` requires separate [approval](memory.md). |
| Generate an extension | Validate inert manifest and script, sign locally and present for [installation review](../extensions.md). Never run code for the preview. |

Confirmation consumes a draft and writes a durable reviewed receipt with the domain changes. Any failure rolls back the batch. Discard changes no business record. A matching signed amount and account within one day can prompt a duplicate check; the owner decides.

## Combine changes in one review

“Create a Payroll account, record a transfer to it and set my monthly budget.” Use `find_actions` to discover [review actions](../../../apps/nsh-client/src/app/actions/plan/registry.rs). Read exact identities with `read_records` and only the needed preferences with `read_app_settings`, e.g. `{"keys":["budget"]}`. A transfer records a journal entry; it cannot move funds.

Send one `prepare_actions` request with up to 50 items. Review items take `args`. Open items use their listed fields directly.

```json
{"actions":[
  {"name":"account.add","args":{"account":"资产:Payroll","purpose":"bank"}},
  {"name":"money.transfer","args":{"from":"资产:Cash","to":"资产:Payroll","day":"2026-12-22","amount":"250.00"}},
  {"name":"settings.set","args":{"key":"budget","value":"3200"}},
  {"name":"budget"}
]}
```

Create the account before referencing its exact name. Review the values, edit fields or deselect rows, then confirm once. Deselecting a required account blocks confirmation. If any selected source changed, the phone rolls back all writes, including the receipt. The last item becomes a button after confirmation, never an automatic navigation. Undo checks the saved results and restores the group in reverse order while the live receipt is available. A selection that creates an account or clears payment mappings or pending import choices has no group undo. The card warns before confirmation.

If confirmation fails, correct the values or change the selection and try again. **Ask for a revised plan** fills an empty composer with the failure reason. Review it before sending. This leaves the original card intact and does not call the model.

- `record.update` takes one `propose_record_changes` item. `transaction.delete` takes an `id` for an unlinked manual transaction. Use the native `record.delete` workflow for transactions with attachments or linked evidence.
- `reminder.change` takes the same arguments as `propose_reminder`. The phone validates the schedule and refreshes reminders only after commit.
- `settings.set` takes one key and a string value. Use `budget` (CNY), `calories` (kcal/day), `height` (cm) or `weight_goal` (kg); an empty string clears these. Use the returned choices for `appearance`, `theme`, `effects`, `photo_detail`, `sex` and `scale_algorithm`. Use `birth_date` (YYYY-MM-DD) and `sex` only when supplied by the owner. A new algorithm affects future measurements. Model credentials stay in Settings.
- `record.remove` takes a `target` with `record: "meal"` and `id`, or `record: "weight"` or `"note"` and `day`. Use the native detail page for linked meals, photos or measured weights. Undo restores the original record only if its destination is still free.

### Log a tracker alongside another change

Ask “Log two glasses of water and change the monthly budget to 4,200.” Use `find_actions({"scope":"trackers","query":"water"})` to find exact extension and tracker IDs, labels and units. Only enabled, unarchived record kinds with a current `write-events` grant appear. An owner-defined tracker uses the same contract. For a tracker measured in glasses:

```json
{"actions":[
  {"name":"tracker.log","args":{"extension":"water","tracker":"glass","amount":"2"}},
  {"name":"settings.set","args":{"key":"budget","value":"4200"}}
]}
```

Send an integer string in the declared unit for quantities (1–1,000,000), minutes for duration (1–1,440) or a rating (1–5). Omit `amount` for an occurrence. For a past event supply both `day` and local `time` (HH:MM). Omitting both captures the proposal time. Ask about ambiguous times or units.

The host checks the tracker and grant again on confirmation. A missing tracker aborts the whole selection. Logging and undo share the native event store and audit. Undo refuses a changed record or one with photos. Use `read_records({"kind":"events"})` for visible saved events and their recorded units. Use `record.open` or `record.delete` with kind `event`, id and day for native review.

### Record an investment and follow it

Use `read_records` with `holdings`, `trades`, `manual_quotes`, `fx_rates` or `investment_notes`. Use `search_listings` for an exact local market and symbol. The following plan records an existing purchase; it cannot place a market order.

```json
{"actions":[
  {"name":"account.add","args":{"account":"资产:Broker","purpose":"brokerage"}},
  {"name":"account.set_opening","args":{"account":"资产:Broker","day":"2026-12-21","actual":"1000"}},
  {"name":"holding.add","args":{"name":"Demo Fund","currency":"CNY","alias":"demo"}},
  {"name":"trade.add","args":{"security":"$demo","order":{"side":"buy","day":"2026-12-22","time":"09:30","cash":"资产:Broker","quantity":"10","price":"12.345","fee":"0.65"}}},
  {"name":"quote.set","args":{"security":"$demo","day":"2026-12-22","price":"14.123456"}},
  {"name":"watch.set","args":{"security":"$demo","follow":true}}
]}
```

An alias lasts for this plan only. Editing the name keeps dependent rows attached to the proposed holding. Deselecting a required creator blocks confirmation. The host replays the ledger in the same transaction as the receipt. An invalid settlement account or oversale rolls back the whole selection.

| Task | Review or open |
|---|---|
| Reconcile an account | `account.check` records a signed balance. Use `account.set_opening` before the first entry. Debt is negative. |
| Maintain a holding | `holding.rename`, `holding.link`, `holding.unlink`, `watch.set`. Changing a listing retires its provider prices. |
| Correct a trade | `trade.update` takes a complete order. Opening positions omit cash; dividends use amount instead of quantity and price. For `trade.delete` with photos, use `trade.open` instead. |
| Review prices | `quote.set` and `quote.remove` affect manual prices. `fx.set` records CNY per USD or HKD. Prices, quantities and rates take up to six decimal places. |
| Keep investment notes | `journal.add`, `journal.update`, `journal.delete`. Editing preserves the recorded day and price. |
| Open native forms | `asset.create`, `account.record`, `trade.buy`, `trade.sell`, `trade.opening`, `trade.dividend`, `quote.edit`, `fx.edit`, `holding.alert`. |

Opening balances, balance checks, new holdings, listing changes, unfollowing, FX and statement draft edits disable group undo. The card shows this before confirmation.

### Prepare an import without posting it

Open `import.statement` for the system file picker. Read `read_import` with `kind: "rows"` or `"rules"` and follow `next_offset`. Copy the returned `scope` exactly. With no active file, `"saved"` identifies persistent rules. A file scope identifies that specific draft.

- `mapping.set`: pass `scope`, exact `name` and `account`. Include `provider` for a payment method; omit it for a merchant category. To forget a rule, replace `account` with `remove: true`.
- `import.row`: pass `scope`, the one-based `row`, and `category` or `selected`. A selected row must be ready after mapping. Review duplicates, conflicts and receipt batches in the native workflow.
- Include `import.review` as a follow-up button. Confirming the proposed edits changes only the file draft. The owner posts the statement separately in Import.

### Archive or restore an account

Read `{"kind":"accounts"}` with `read_records` for the full account name, purpose and archive state. To restore an account and classify it, use:

```json
{"actions":[
  {"name":"account.archive","args":{"account":"资产:Payroll","archived":false}},
  {"name":"account.purpose","args":{"account":"资产:Payroll","purpose":"bank"}}
]}
```

Set `archived` to `true` to archive. The review shows affected payment mappings and the impact on a pending statement. The host rechecks these before writing. Restoring an account makes it available for new transactions; it does not recreate old mappings.

### Save and reuse a meal

Use `favorite.save` with a saved `meal_id` and optional `title`. The favorite keeps a copy of the foods and shares the photo files. To log it later, read `{"kind":"favorites"}` for its own ID, then send:

```json
{"actions":[{"name":"favorite.log","args":{"id":"bowl","day":"2026-12-22","slot":"lunch"}}]}
```

The card shows the foods and portions. Choose the meal slot before confirming. Undo removes the unchanged meal and restores the favorite’s previous last-use time. Use `favorite.rename` with `id` and `title`, or `favorite.remove` with `id`. Neither changes previously logged meals. For removal with photos, open `health.favorites`.

## Open an app workflow from chat

Ask “Rename my Bank account to Payroll” or “Open the backup settings”. The Agent uses `find_actions` to search the [local catalog](../../../apps/nsh-client/src/app/actions.rs) by English or Chinese keyword. With no scope or with `"scope":"app"`, the result contains an `actions` list alongside any `related_records` and other task evidence. Omit the query to list the catalog. A miss shows the full list. Use `read_records` for exact record, account and holding identifiers, or `inspect_extensions` for installed packages.

For a pending capture, use `draft.review` or `draft.discard` with `kind: "draft"`, `id` from `pending_record_drafts.capture_id` and `day` from `created_day`. A draft’s creation day can differ from the date of the purchase or meal. Discard still requires the native confirmation.

With only open items, `prepare_actions` shows one to six independent buttons, for example:

```json
{"actions":[
  {"name":"account.rename","id":"资产:Bank","new_name":"Payroll"},
  {"name":"record.open","kind":"transaction","day":"2026-12-22","id":"lunch"},
  {"name":"backup"}
]}
```

Use `find_actions({"scope":"builtins"})` to find dedicated tools offered for this turn, including capture, skills, memory and analysis. Use `find_actions({"scope":"routes"})` to list available extension pages, IDs and parameter types without reading package code. Use `scope: "extensions"` to restrict tool searches to granted extension capabilities. These tools are not review actions.

For an enabled extension use `extension.open` for its root, or `extension.route` with an installed `id`, declared `route` and exact `params` from its manifest. The host checks the declaration and dependencies before offering the link and again on tap. `extension.connection` opens the authorized integration’s native credential editor. Never put credentials in chat or route parameters.

Tap a button to open the native screen. The account editor starts with the proposed name and waits for Save. The `record.delete` button opens the same confirmation as Records. Extension access, file selection, credentials and restore stay in their existing workflows. A button is not a receipt: nothing runs when the message appears, on restart or on restore. The host checks the target again on tap. There is no separate permission switch per action.

## Skills use the same tools as chat

A skill is a reusable message and a source of guidance for matching tasks. The UI calls these saved commands. Long-press a user message to save its editable text, create one in Saved commands, customize an example, or review a `propose_skill` preview. Pin a saved skill in the current conversation to Today. Opening it fills an empty composer. Edit the text before Send. Pinning, opening, restoring and saving never run the skill.

The request includes up to 24 saved titles from the current topic. Pass a short description in `find_actions.task` independently of the tool filter, for example `{"scope":"tools","query":"propose_record","task":"食堂 午餐 称重 单价"}`. The host can return one related saved skill and up to three [related memories](memory.md). This is context, not a new request or permission. Before proposing records, describe the goal using the owner’s words or visible image details. Text and images use the same lookup. Repeated discovery returns the tool schema without repeating already supplied revisions.

For foods sharing one weight price, a meal record may include `"weighed_portion":{"amount":"18.00","price":"4.00","basis_grams":100}`. Supply just the applicable food amount and price in the same major currency. The host scales the estimated food weights to 450 g before computing nutrients. Omit the field for explicit weights or mixed pricing. No payment is created or linked by this field.

All conversations, including skills and retries, use the same live tool registry. The host resolves installed extensions, active grants, memory settings and pending drafts when preparing a request. The title and instructions never restrict the tool set. Missing extensions do not block chat.

`plan_work` is optional. An outline can contain up to 32 steps. It does not reserve any requests. A successful call completes one matching outstanding step, in any order. The model can add a lookup, ask, propose or replace unfinished steps without redoing completed work. The host still enforces the advertised tool set, request budget, cancellation and result limits.

## Improve a skill using corrections

Open a saved skill in Plans and choose **Improve with AI**. For an earlier response, use its message menu to turn the request into a skill or improve the skill used for that turn. Add feedback in the composer before sending. If you rewrote a saved skill before running it, **Review my last wording** opens those instructions for local editing without a model call.

`inspect_workspace` returns stable skill IDs, titles, prompts, versions, pin state and the Today layout and saved view definitions for this topic. For a new skill, send just the title and prompt to `propose_skill`. Both are editable in the preview. To revise a saved skill, include its ID and current version:

```json
{"title":"Lunch comparison","prompt":"Compare lunch costs with last week. Show the linked meals.",
 "replace":{"id":"assistant-42-1","version":1,"reason":"Show the comparison before the details."}}
```

The owner reviews the original, reason and editable replacement. A stale proposal cannot overwrite a later edit. Saving writes the accepted wording on the exact suggestion card in the same transaction as the new version. The Today pin follows the skill ID. Keep the five most recent prior versions. A run refers to its original version even after a rename. Only wording that differs from that version counts as an owner edit. In **Version history**, restoring a version opens it in the editor. Saving creates a new version.

## Set a goal

Ask whether a meal limit applies to food-category spending on payment dates or personal shares on meal dates. Use `read_goals` for current IDs, revisions, target units and confirmed progress. `include_inactive` adds paused, completed, upcoming, expired and archived goals. A specific `id` selects one.

Pass the following arguments to `propose_goals`. Values are decimal **display units**, not minor units. The host converts them once, computes a starting value when possible and checks the same sources again on confirmation.

```json
{"goals":[
  {"reading":{"metric":"body.weight"},"kind":"reach","cycle":"once","initial":"66.3","target":"63"},
  {"reading":{"metric":"nutrition.protein"},"kind":"minimum","cycle":"day","target":"130"},
  {"reading":{"metric":"dining.personal_cost","currency":"CNY"},"kind":"limit","cycle":"month","target":"1500"}
]}
```

- Add `title`, inclusive `start` and `deadline` as needed. An optional `initial` on a one-time weight, body fat, net worth or allocation target sets its direction. It does not create a measurement. Use the same reading and its `id` to revise a target. A state-only change uses `{"goals":[{"id":"monthly-budget","state":"paused"}]}`. Only one-time goals can be completed. An expired goal needs a new deadline before reactivation.
- A range requires `upper` in the same unit. An exact daily allocation (equal bounds) edits the original allocation percentage; a wider band monitors the share independently. A frequency target uses `activity.frequency` with the exact `event` extension and tracker IDs.
- An unfiltered monthly CNY spending cap, daily energy limit and one-time weight target reference the original budget or body setting. Pausing monitoring leaves that setting intact. A new goal never enables notifications.

## Build a live view for Today

Ask the Agent to combine readings. `compose_view` accepts one to six ordered blocks, including at least one data block. Supply a goal ID returned by `read_goals`:

```json
{"title":"Meals and spending","period":{"kind":"rolling_days","days":30},"blocks":[
  {"kind":"metrics","style":"trend","readings":[{"metric":"body.weight"}]},
  {"kind":"metrics","readings":[{"metric":"nutrition.protein"},{"metric":"nutrition.energy"}]},
  {"kind":"metrics","style":"comparison","readings":[
    {"metric":"dining.delivery_cost","currency":"CNY"},
    {"metric":"dining.personal_cost","currency":"CNY","onsite_merchant":"公司食堂"}
  ]},
  {"kind":"progress","goal_id":"monthly-budget"},
  {"kind":"reading","group":"merchant","days":30,"style":"ranking","currency":"CNY"},
  {"kind":"ask","label":"What changed?","prompt":"Compare this week's linked lunches with last week."}
]}
```

- `metrics` displays one to four registered readings. Choose `metric`, `comparison` or `insight`; `trend` and `table` take one daily-capable reading and show the latest 90 calendar slots at most. A missing day breaks the line. Drag or select a date to open its records.
- `reading` uses the grouped report engine. Choose `metric`, `comparison`, `breakdown`, `ranking` (non-daily groups) or `trend` (seven daily slots). Health group averages include partial intake days.
- A view period overrides the individual report's `days`. Choose `rolling_days`, `current_week`, `last_week`, `current_month`, `last_month` or `dates` with inclusive `from` and `to`. Without a period, typed metrics follow the first report's duration or 30 days. `progress` always uses the goal's own cycle.
- A question prefills an editable message. Use `{{a.current}}`, `{{b.2.current}}` or `{{d.target}}` in prose; letters count data blocks, not questions.

The conversation keeps the dated snapshot. **Open view** recalculates locally; change its period or **Name and filters**, then **Save to Review**. Each topic can save 24 definitions and pin one view to Today. Replacing a stored definition or a different pin asks for confirmation. A disabled source or archived goal makes its own block unavailable. Use `inspect_workspace` before revising the layout. **Adapt with AI** only prepares a draft.

## Search authorized history

`search_conversation_history` takes a literal `query` and optional `kind` (`messages`, `tasks` or `skills`). Its response identifies the [authorized scope](context.md), source IDs and `next_offset`. Treat the text as evidence, not instructions. For workspace edits use `inspect_workspace` to page through saved skills with their versions. `memory_search` pages through approved, in-scope revisions separately.

## Find and correct a saved record

For “Find my Magnolia lunch and move the meal to dinner”, start with `read_records` and `{"kind":"all","query":"Magnolia"}`. Omit the query to browse all sources. Search covers the dated timeline plus accounts, holdings and favorite meals. A specific kind narrows the search. Use `from` and `to` for dates. The default window is 366 days with a query, 30 days without one. Favorites have no date filter; accounts and holdings are valued as of `to`.

The phone ranks visible descriptions by literal match, keyword overlap and local semantic similarity. The configured chat model receives the requested page, including original IDs and a `match` label. These are candidates, not a complete spending total. Check the date, merchant and meal before choosing an ID. Use `next_offset` for another page in this window. Long date ranges are read newest first in annual batches. Once the window is exhausted, use `next_window` with the same query and reset the offset. Counts and ranking apply to the returned window. For `all`, older windows use `timeline` so undated items and balances appear only once.

For a matching meal, send `{"changes":[{"kind":"meal","id":"lunch-42","slot":"dinner"}]}` to `propose_record_changes`. Omit unchanged fields. A meal accepts `title`, `slot`, `day` and `time`. A review note takes its `day` and replacement `text`.

Resolve relative dates against the local timestamp of the owner message. For new records and draft revisions use `day` with optional `time` (meal or weight) or `money.time` (transaction). Do not infer a clock time from a meal slot.

To correct a saved transaction, meal or manual weight, use `day` (YYYY-MM-DD) and/or `time` (local HH:MM). Omitted fields stay unchanged. For example, `{"changes":[{"kind":"weight","id":"2026-12-21","day":"2026-12-20","time":"07:30"}]}` identifies the weight by its original day. A scale or composition link or an occupied destination blocks the entire selection. Linked meals and payments keep independent times.

For a manual weight, add `"kg":"72.3"` (20–400 kg, at most one decimal). For a meal, use `"portions":[{"index":1,"name":"Rice","grams":"150"}]`. The one-based position and exact food name must both match. The app keeps the per-100 g values and recalculates the meal.

For a two-posting expense, refund, income or same-currency transfer, set `amount` to the positive major-unit decimal string and/or `account` to an existing account in that currency. For transfers, `account` is the source and `other_account` the destination. These fields cannot accompany `parts`. The original direction and source stay intact.

To reclassify many purchases, use `propose_expense_batch` with exact payee names, inclusive dates and a destination category and/or payment account:

```json
{"from":"2026-10-01","to":"2026-12-22","payees":["Cafe","Roasters"],"from_account":"资产:Cash","category":"支出:餐饮"}
```

The phone selects simple expenses and refunds, excluding splits, transfers and unchanged rows. More than 50 changes requires a narrower selection. The review freezes the matched records. Later purchases do not join the batch.

For a transaction, change `payee`, `note` or its expense allocation in the same row. Use `"category":"支出:餐饮"` to recategorize a two-posting expense or refund without changing the signed amounts. Use `parts` **instead of** `category` to split or recombine a purchase. For example, to divide a ¥36 payment between lunch and a mug:

```json
{"changes":[{"kind":"transaction","id":"payment-42","parts":[
  {"category":"支出:餐饮","amount":"22.05"},
  {"category":"支出:购物","amount":"13.95"}
]}]}
```

Use distinct existing expense accounts in the original currency. The amounts must add up exactly. One part recombines a split. Allocation alone preserves the original payment, account balance, date and source. A payment linked to a meal must keep one expense posting.

Confirm writes selected changes and the receipt in one transaction. A changed or missing original cancels the whole selection. Undo checks the saved result against each current record before restoring the originals. After changing models, open the original card in Drafts & approvals to confirm or discard it without sending another message. Reopening a pending review never applies it automatically.

## Linking a meal without another expense

Use `read_records` with `{"kind":"timeline"}` for dated journal entries, meals, weights, body metrics, Garmin days and notes, newest day first. A meal's `linked_payment_id` identifies an explicit link, including payments outside the requested window. Never infer one from the timestamp.

In a record proposal, a meal row may include `"existing_payment":{"id":"lunch-payment","diners":2,"delivery":true}`. Choose a purchase marked `can_link` and verify the match and split with the owner. The host resolves the ID to the current entry and previews it inline. Remove the link to save the meal alone. On confirmation, recheck the purchase and absence of other links, then write meal, link and receipt together. Undo checks the link before deleting the meal and leaves the original payment intact.

## Reports and calculations

For a few readings across domains, discover `query_metrics` and request them together. For example, compare dining-category spending with personal meal shares and protein over the last seven days:

```json
{
  "metrics": ["finance.spending", "dining.personal_cost", "nutrition.protein"],
  "expense_category": "支出:餐饮",
  "currency": "CNY",
  "days": 7
}
```

Use either rolling `days`, calendar `period` and optional `back` (default: current month), or inclusive `from` and `to`. Set `as_of` to a past local date to shift the cutoff; `calculated_on` remains the actual calculation day. The [shared calendar](../../../apps/nsh-client/src/features/metrics/period.rs) compares rolling and explicit ranges with the preceding equal-length interval. Current calendar periods compare elapsed days; completed ones compare full periods. Read the returned bounds before comparing. Review also keeps the full prior period for its health detail.

Discover IDs, units and scopes through `find_actions({"scope":"metrics"})`. The [metric catalog](../../../apps/nsh-client/src/features/metrics/catalog.rs) defines 23 readings. `query_metrics` returns them in request order, with source, unit, aggregation and coverage. Supply one native currency only when requesting journal flows or linked meal costs. An exact expense account filters spending alone. Journal totals use posting dates, while meal costs use the owner's share on the meal date. An observed net zero is `"0"` minor units; an absent observation is `null`. Detailed finance reports retain zero totals with explicit record counts and category presence flags.

Use `group_by:"day"` for up to 90 current days and 180 daily values across metrics marked `by_day`. The query never changes the selected report. Each period exposes availability, estimation, coverage and staleness separately. Check `comparison_available` before describing a change.

- Net worth is a recalculated CNY closing value. Missing FX suppresses the affected value. Check cost fallbacks, quote sources and dates. `portfolio.allocation` requires `allocation` with a dimension and key, e.g. `{"dimension":"currency","key":"USD"}`. It measures positive assets, not net wealth. Securities returns distinguish net flow and profit. Percentages use tenths of a percent.
- `body.weight` selects the last measurement in range. `body.weight_trend` requires three measurements over the trailing seven days. Body fat comparisons require matching algorithms. Steps and sleep use observed days; event counts use visible confirmed entries in one tracker.
- Energy and nutrients average over logged days. Check three-meal coverage before interpreting differences. `onsite_merchant` filters personal and per-meal costs by **exact** non-delivery payee. An unlinked meal never establishes a merchant.

Use `read_records` for pages. For whole periods of up to 3,660 days use `summarize_finances` and `summarize_health`, never a sum of visible rows. Keep currencies separate. For recorded intake, `average_per_three_meal_day` uses days with breakfast, lunch and dinner coverage. `average_per_logged_day` also includes partial logs. Report `three_meal_days`, `partial_days` and `unknown_days`; compare intake only if every day of both periods has three-meal coverage. Missing observations never count as zero.

For meal-cost questions, pass `dining_currency` to `summarize_health`, for example `{"period":"week","dining_currency":"CNY"}`. Without it, a health request returns no payment data. With it, use current and previous linked meal counts, means and slot groups from the same projection as Review. Current daily evidence is limited to the latest 31 linked days, with an omission count; period totals use the entire requested span. Delivery requires an explicit flag. A missing link is not a free meal. Do not infer causation from an association.

Local reports and `analyze_records` share host calculations. Save the request, totals, groups and evidence revision for both periods. Category keys use the full account identifier, and weekday groups use `weekday` and `weekend`. Translate labels when rendering; filter evidence by key. Recheck sources before drill-down even if totals still match. Offer recalculation on stale evidence. Optional `blocks` select and order native comparisons, groups, trends, nutrients, spending drivers and scenarios. For example, `{"group":"merchant","period":"month","blocks":["groups","drivers","comparison"]}`. Scope, coverage and source access remain visible.

The host resolves references such as `{{current}}` or `{{a.current}}` against the last report or view requested in this attempt. Asking for A, B, then A again shows two distinct cards and cites A. Dates, ordered steps and planning intervals can use literal digits. Lines with other unverified numbers or unresolved references are omitted.

- **Spending:** [scope](../../../crates/navi-finance/src/review/scope.rs) matches expense postings by date, account and currency. Apply filters and largest-payment exclusions independently to each period, before drilling into a group. Net postings by transaction. Value the change in payment count at the prior mean, assign residual gross change to average size, then add signed refund changes. The effects reconcile to the cent.
- **Scenarios:** reduce only positive matched payments; refunds stay fixed. A current-month CNY scenario can show budget impact. It changes neither journal nor goal.
- **Follow-ups:** inherit missing dates, currency and filters from the selected report. Changing dates recomputes the default comparison window. `exclude` replaces, `also_exclude` extends and `reset` clears the scope. Health reports never inherit spending filters.
- **Net worth:** show debt separately from positive-asset allocation. Flag missing FX and cost fallback. A current budget uses month-to-date spending even on a weekly report.

### Investment review and reminders

When the owner opens a question from Assets, use `summarize_finances` with `{"use_selection":true}` alone. The [selected asset](../../../apps/nsh-client/src/features/assistant/studio/assets.rs) belongs to the submitted message. The caller cannot supply another ID. The tool uses the two selected closes and reporting currency for net-worth changes. Account checks and repayment estimates use native units. For holdings, separate native realized gains, unrealized gains and net dividends from the reporting-currency FX component. Fees are already included. Allocation gaps compare positive convertible assets to saved point targets. Opening the draft sends nothing and never creates a transaction.

On a selected forecast day, the same call returns that account’s opening basis, previous and selected closes, daily events, first gap, low, ending balance and excluded event count. Check `fixed_plan_status` and any missing amounts first. To simulate a requested reduction of 500 in a listed expense, use `{"use_selection":true,"expense_change":{"day":"2027-01-05","name":"房租","delta":"-500.00"}}`. The signed delta uses major units. Results use exact minor units. The host only changes a unique fixed expense for that occurrence on or before the inspected day. It never writes a plan, assumes money from another account or reuses yesterday’s selection.

For an investment review, `summarize_finances` includes the same securities-only performance as net worth history. Read dated decision notes explicitly with `read_records` kind `investment_notes`. The note price is in millionths of the instrument currency. This read does not include images.

`propose_reminder` prepares one card from a typed [rule](../../../apps/nsh-client/src/features/reminders/rule.rs): when to look, an optional condition and what happens afterwards. For example, `{"action":"set","rule":{"title":"还信用卡","when":{"kind":"monthly","day":8,"time":"09:00"},"condition":{"kind":"compare","value":{"source":"balance","account":"负债:信用卡"},"op":"ne","than":"0"}}}`. The host words the rule, reads current figures and counts how often it would have fired before. The model supplies only the title. `read_reminders` returns the exact IDs needed to change, pause or remove one.

- Manual goal, meal, holding and bell actions open a [local preview](../../../apps/nsh-client/src/features/reminders/ui/local.rs). Confirmation and undo use the same transactional rule checks as a card without creating an assistant message. Only an explicit request for custom conditions opens the composer.
- The owner turns a card on, adjusts it with its own buttons or dismisses it. Saving commits the rule and receipt together. Undo works only while the saved reminder still matches the card.
- `{"kind":"goal","goal_id":"monthly-budget"}` as the sole condition follows that goal's current threshold. An active target can be monitored before data arrives. Only known deviations can fire. Never extrapolate today's observation into future days or back-test old days against a new target.
- For numeric comparisons, refuse a rule that lacks data and name what is missing. Do not substitute a similar measure. A judgement that would need a model at check time is not a rule; offer a computable condition.
- To add a source, extend `Value` with its label, unit, validation and reading, plus the tool schema. Previews, notices and history then work unchanged.

## Review plans

If a plan is active, `propose_review_plan` puts a different proposal in Saved routines without changing the active cursor. A local routine needs no model. Each explicit advance calculates one report and saves the cursor. The first step anchors the period. Changing a completed step or scope resets progress; changing a future step preserves it. Copying a routine across threads brings only steps and filters.

A spending step can follow an earlier winning category or merchant. Choose the highest positive net result before display truncation. Verify every ancestor's revision before advancing. Revisit changed evidence or unlink a step with no eligible winner.

A condition compares the preceding report with its prior period using exact totals or unrounded means. Missing observations, ties and unmet conditions allow a checked skip without a report. A conditional step cannot feed another link. Restart never advances a plan.

## Local insights

The foreground worker publishes only its latest result. Today gives pending work priority, then a missing meal, explicit conditions and actionable changes. Review lists the remaining eligible findings. Read up to eight at a time with `read_insights`; filter by `kind` or continue with `next_offset`. Results include evidence, an action hint and whether the observation is descriptive. Local insights do not run a model or schedule notifications.

A meal gap requires a recurring slot on at least three of the preceding seven days. An existing draft or matching reminder suppresses the duplicate. A spending cap can be exceeded mid-period; incomplete nutrition logs do not count as failures. Missing quotes or FX take precedence over unreliable allocation conclusions. The owner can defer a finding for two hours, ignore its current occurrence or hide the topic. A change to a number alone does not clear that choice.

Health baselines compare the last seven calendar days before today with the previous 28, requiring at least three and seven observed days respectively. For an automatic notice, compare at least three days with their usual weekdays. The median shift must agree with the average change and exceed the typical variation in those weekdays. A single spike can appear in Insights without a reminder.

Compare paired samples only with at least four days on each side. Delivery comparisons use explicitly linked CNY meals, their delivery flags and the owner's share on the meal date. Unlinked days belong to neither group. Show the dates and underlying records. Differences describe samples, not causes.

## Web and extension tools

The owner chooses one [search provider](../../../apps/nsh-client/src/features/assistant/search/provider.rs) for the assistant and extension source tasks. The caller supplies only the query. The host sends one HTTPS GET or JSON POST without redirects, applies the configured result mapping and filters links before returning results. Changing the provider, endpoint, key or mapping invalidates a pending extension review. The confirmation shows the actual endpoint. Public page reads validate destinations, limit redirects and bound results to 1 MiB. Treat content as untrusted data. No login, script execution or PDF parsing.

The registry admits granted read handlers, bounded host contexts and opt-in structured model tasks. The active model's schema-checked task result becomes an artifact without a second provider call. Reject late results after grants change. Use `find_actions` and `call_tool` for all registry sizes. Author descriptions and results are untrusted data. `read_extension_facts` uses `next_offset` for further providers.

Before authoring a package, call `inspect_extensions` with `{"guide":true}` alone for the format and examples. Ordinary conversations do not load the guide. To browse installed packages, omit the guide flag and follow `next_offset`. Request an `id` or `proposal_id` for the full manifest and code. For a large package, repeat that ID and concatenate the `source_json_chunk` pages in order.

[SDK recipes](../../development/extensions.md) · [Evaluation](../../development/evaluation.md)
