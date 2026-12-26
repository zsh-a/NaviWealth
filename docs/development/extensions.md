# Extension SDK patterns

Start with a [working package](../../extensions/README.md#quickstart-native-component-package). Use these examples to connect it to the host. Follow the [TypeScript declarations](../../extensions/sdk/contracts/) for exact payloads and [capability rules](../architecture/extensions.md#choosing-a-capability) for grants.

## Request the narrowest capability

1. Choose a slot or handler, then declare the required capabilities in the manifest. Prefer a scoped query over a broader read. Use a proposal for business edits.
2. Handle denial, revocation, a replaced package and an inactive page. Never keep using data after the owning scope has changed.
3. Exercise both granted and denied paths for optional access in [native and mixed tests](testing.md). Declare `write-events` for your own trackers; it follows the extension’s enabled state. Authorize cross-package services separately from package permissions.

## Build a page

SDK 1.0.0 targets host API 4. Import page props and `section` from `naviwealth-sdk/runtime`. Use the `queries`, `commands`, `services` and `storage` subpaths for data access and shared [controls](../../extensions/sdk/ui/) from `naviwealth-sdk/ui`.

The shell supplies the safe area, outer scroll, dock and Back. A tab owns its header, controls and gutters.

### Layout and selection

For tabs, use `<Screen pinTitle tab="today">`, naming your tab, to keep the title and actions visible. `tab` lets the header gain its finish only after content scrolls beneath it. To pin a control below the title, offset it by the height from `onHeaderHeight`. The title scales down at 32 points of scrolling and expands at 16 without moving adjacent controls. Put a date in `context`, toolbar buttons in `actions` and a control with its own track, such as `PillSwitch`, in `control`.

Use a `FocusBand` for related figures, a chart and its readout, or a connection. Use `SettingsGroup` for related controls. Keep ordinary rows flat.

Call `const p = palette()` once in the component. Read `p()` in the reactive style, for example `...p().glass.date` on a sticky date header. The host selects the tint, edge and blur for each surface. An appearance or effects change updates mounted pages through the same accessor. Apply the material to the header, not to each transaction or photo.

`Tabs` and `PillSwitch` use the same moving selection; choose `PillSwitch` for compact headers. Both use the native segmented control. Supply the committed `selected` value and handle `onChange` once on release, tap or keyboard selection. A horizontal drag previews choices locally, so it does not reload the page or rerun queries while crossing options.

Choose an `Action` variant by what happens on tap. Use `variant="link"` to open a destination such as model settings; the SDK adds the chevron. Use `variant="inline"` for Show more, Retry or a follow-up question, and `variant="quiet"` for a secondary action such as Cancel. All three use unfilled text with a full touch target. Keep `tonal` for shortcuts and `primary` for the main decision.

Let the control own touch feedback. `Tabs`, `PillSwitch` and `DateField` already signal changes in the host. `Action` with `selected` and `SelectRow` signal a new choice. For a toggle that can turn off, or a previous/next button, use `feedback="selection"` and disable unavailable steps. Primary actions give a light impact. For a save, use `feedback="none"` and call `outcomeHaptic(success)` from `naviwealth-sdk/ui` once the result is known. Cancellation stays silent.

Dated charts using `useChartCursor` already emit a tick when the active point changes. For other custom charts, create one `const tick = dragHaptic()` per chart and call it only when the pointer crosses into another data point. The host spaces ticks by motor capability and skips repeated ticks on basic motors. Packages that use `dragHaptic` or `InteractiveTrend` need app 1.0.9 or later. Use `thresholdHaptic()` once when a swipe first crosses its action threshold. Keep `selectionHaptic()` for discrete user choices outside shared controls. Never trigger feedback from data refreshes.

Pass exact strings to `Metric`, including sign and currency. Use `scale="report"` for a summary, `tile` for comparisons.

For a changing amount, call `const motion = rollingMotion(() => amount())` once in the component and place `<View style={motion}><Metric value={amount()} /></View>` inside a clipped parent. Only the new value moves; the first render and reduced motion are immediate.

For multi-step work, pass the actual counter to `TaskStatus`. Omit `progress` for an unknown total. Put retry or cancellation beside it; the owner of the operation handles those actions.

```tsx
import { TaskStatus } from "naviwealth-sdk/ui";

<TaskStatus label={statusLabel()} state="running" progress={syncProgress()} />
```

Use `DateField` for a single date on a page. Inside an open sheet, use an inline `Calendar` from `naviwealth-sdk/ui`. Pass inclusive ISO limits as `earliest` and `latest`; omit `latest` for an open-ended schedule. In `mode="day"`, keep the choice local until the owner confirms it, as in the [plan editor](../../extensions/subs/src/editor.tsx). For a week or range, pass the first and last selected days as `value` and `through`. A tap reports one civil day; month mode reports the first selectable day in the chosen month. Keep a partial range local and disable Apply until both ends are set. See the [range filter](../../extensions/records-overview/src/filters.tsx) and [Review picker](../../extensions/review-overview/src/period.tsx).

For an interactive month, pass `Heatmap` a continuous series of `{ day, value }` points in ascending order. Use `null` for an empty day and `0` for a measured zero. For money, provide the exact formatted `label` and use `value` only for color intensity. Set `rolling` for a moving date window so seven days fit on one row. For a secondary measure, pass `marks: { days, label }` and include both observations in each marked point's accessible `label`. Use `MonthTile` for a one-button month overview, then show the daily grid on selection. The [annual record view](../../extensions/records-overview/src/year.tsx) uses `record-days` with `day_index`: up to 366 inclusive days within the manifest window, confirmed kinds only.

Pass the same `search`, `weights_only` and transaction-only `money` filters to `records`, `record-days` and the `choose-timeline-day` or `choose-day` utility. The utility's optional `within: { from, to }` narrows the granted window and must include the initial day. `account` and `category` match name fragments. The account, currency and inclusive absolute `min_minor` / `max_minor` bounds must match one owned posting. Use unsigned decimal integer strings and specify `currency` (CNY, USD or HKD) with either bound. Filtering precedes pagination, counts and daily totals.

An unsearched timeline with day-index, transaction and meal access may return a transaction’s `linked_meal` reference for an exclusive same-day single-diner link. Present the pair together only when both rows are loaded. Keep the original rows for pagination, counts, actions and totals.

### Task sheets

Use `TaskSheet` from `naviwealth-sdk/ui` for a task that should keep the underlying page mounted. Pass `id`, `open`, `title`, a localized `closeLabel` and one `close` handler. Choose `mode="compact"` for short choices, `"detail"` for expandable reading and `"editor"` for longer forms. The sheet owns the scroll container and footer insets. For [year and month navigation](../../extensions/records-overview/src/year.tsx), `heading` replaces the visible title with controls. Set `onBack` to go up one level on Android Back or Escape while keeping a separate close button. For an editor substep, set `step`, pass a localized Back label and use `close` to return to the form. Put actions in `footer` instead of scrolling them with the inputs. See the [Records filters](../../extensions/records-overview/src/filters.tsx) and [price sources](../../extensions/asset-overview/src/price-sources.tsx).

Use `LineInput` from `naviwealth-sdk/ui` for an ordinary single-line value. Pass the accessible `label`, `placeholder`, `value`, `maxLength` and `onChange`. For a percentage, set `numeric` and `unit="%"` so the unit sits on the focus line but stays out of the value. For saved data, compare parsed values with the opening values. Pass that check, the pending state, a close callback and translated labels to `useDraftExit`. Bind `exit.cancel` to `TaskSheet.close` and disable saving while `exit.blocked()` is true. See the [plan editor](../../extensions/subs/src/editor.tsx). Temporary filters can close without confirmation.

### Interactive charts

For a dated observation series, pass every date (including null values) and `observations` to `InteractiveTrend` from `naviwealth-sdk/charts/trend`. With fewer than three observations the plot shows individual points. Use `health` for the health series color.

Use `selectionKey` for the displayed series, not the pending request. Tap or drag to inspect. Pass `headline` when the page’s own figure follows the selection; the chart then offers a way back to the latest value. For a projection, pass `resetLabel` to name the end of the forecast period. A null observation keeps its date without inventing a value.

Reserve each changing line above the plot with `ReadoutSlot` from `naviwealth-sdk/charts/readout`. Match `variant` to the preferred type size, even if the number fits at a smaller size. Pick `lines` from the layout or chart mode, never from the inspected point. For example, the [price header](../../extensions/asset-overview/src/price-view.tsx) keeps two lines for candle changes and dates, including at the first observation where no change is available.

For a custom plot, use `ChartPanel` from `naviwealth-sdk/charts/panel`. Pass the header as `readout`, a fixed-height `ChartSurface` as children, and `ChartRange` from `naviwealth-sdk/charts/range` in `toolbar`. Keep price and date formatting in the page. Static `Sparkline` previews leave touches to their parent.

Keep the selected day in one place. Bind the [cursor](../../extensions/sdk/charts/cursor.ts) to the displayed series so a refresh or an earlier page of data cannot move the selection to a different day:

```tsx
const day = seriesSelection<string | null>(() => history.display()?.period, null, initialDay);
const cursor = useChartCursor({
  rows: () => history.display()?.points ?? [],
  day,
  change: day.set,
});
```

The initial day applies only to the first series. Use `cursor.point()` for the current row and `cursor.inspected()` when the live quote differs from the last sample. Reset with `cursor.reset()`. Supply `latestIndex` if the default should be the last measurement rather than the last calendar day.

[Daily bars](../../extensions/review-overview/src/daily.tsx) use `InspectionLayer` from `naviwealth-sdk/charts/inspection`. Map its horizontal fraction to a slot or call `nearestRow(rows, domain, fraction)` for a sorted numeric axis, then pass the index to `cursor.select`. Use `cursor.step` for adjacent readings. The [candle viewport](../../extensions/asset-overview/src/price-viewport.ts) handles pan and pinch separately; a long press reads a candle.

### Track an activity

[Daily tracking](../../extensions/events/src/page.tsx) uses an `extension-page`, `owner_defined_kinds`, `write-events` and `inputs.events_days: 30`. This includes today and the preceding 29 days. Call `useOwnEvents(extension, () => props.scope)` for reactive definitions and that package’s dated records, newest first. Use the stable kind ID rather than the editable name.

Declare a `tracker` route with one text parameter, `kind`, to open a tracker from Today. With `today-cards`, export a [Contribution](../../extensions/events/src/today.tsx) to choose the visible rows, expand them and persist their order by ID using `setPreference`. Inside that contribution, render `<EventAction extension={props.extension} kind={kind.id} pin={false} />` from `naviwealth/native`. The native button handles one tap to log the configured step (or select a level), a long press for a manual entry, and Undo. Use `pin={true}` for the owner-operated bookmark toggle. Neither control gives a script a write function.

Keep the contribution mounted across snapshot updates. Use `<If when={source.data()}>` with a function child to read the latest snapshot and `<Each of={items()} key={(item) => item.kind.id}>` for the rows. Read `item()` and `index()` inside drag and accessibility handlers so a second move uses the new order. A bookmark changes the native button and the collapsed selection, not the identity of the row.

Use `openTrackingSheet(extension, props.scope, request)` to request a host action: `log` or `configure` by kind, `record` by visible record ID, or `create` with optional template defaults from the `new-tracker` route. The owner confirms changes in the host. A quantity or duration step is the quick action value, not a restriction on manual amounts.

For `event_review`, the declared primary kind can include its named companions and authorized sleep context. With `other_kinds: true`, other kinds offer just the selected observation and its seven-day count up to that entry. Declare `model-calls` for event review. The extension’s AI switch covers this scope and any declared `assistant-tools` or `model-tasks`; the owner still confirms the event to send.

### Settings contributions

The host supplies the extension title, page margins, package controls and permissions. Use `SettingsGroup` from `naviwealth-sdk/ui` for related controls in the `settings` slot. Each group draws its own surface within the page gutter. Separate rows with `Hairline` rather than nesting another surface. Lead with connection status or a useful measurement. For a module with an `extension-page`, include a named `ActionRow` to open it. When a settings contribution is present, the generic open action moves into Package.

For example, [Garmin Health](../../extensions/garmin-health/src/page.tsx) puts connection controls before the trend link:

```tsx
<FocusBand>{connectionControls}</FocusBand>
<SettingsGroup>
  <ActionRow label={tr("日记录")} run={() => actions.openDay(clock.day())} disabled={!clock.day() || actions.pending()} />
  <ActionRow label={tr("健康趋势")} run={actions.openDashboard} disabled={actions.pending()} />
</SettingsGroup>
```

### Keep the current view while a query loads

For a local clock or an extension's own data, use `useDay`, `useOwnEvents`
or `useExtensionData`. These subscribe through NSH's async `computed`. Scope
changes hide the previous subscription until the replacement is ready.
Put a `Loading` boundary around the component that creates a resource, as
in [Recurring payments](../../extensions/subs/src/page.tsx). Keep independent
reads outside it: a report should not wait for its optional interpretation.

A tab change or sheet only changes `active`. Keep the same module and scope
mounted. Use `<If when={resource.data()}>` with an accessor child for the
ready state and `<Each>` keyed by stable IDs for rows. Read the accessor
inside the action so a recycled cell opens the current record.

When a fresh response repeats an unchanged part of the page, use
`section(() => value().selection)` from `naviwealth-sdk/runtime` to keep that
projection stable. Compare only small immutable values or individual rows,
not the entire query. See the [review summary](../../extensions/review-overview/src/overview.tsx)
and [record timeline](../../extensions/records-overview/src/timeline.ts).

Use `useQuery` for host-computed domain reads. Results deduplicate and cache by committed source revision, exact scope and authorized projection, and cancel stale tickets on parameter/visibility changes. Pass a 5th `subject` argument when switching presentation variants (period, pagination) of the **same authorized object** so `display()` retains the prior view while `previous()` indicates that the displayed parameters differ from the request:

```tsx
const history = useQuery<NaviExtension.AssetHistoryResult>(
  extension,
  scope,
  () => ({ type: "asset-history", period: period(), page: page(), gaps: gaps() }),
  active,
  () => "asset-history",
);

return (
  <QueryContent
    query={history}
    render={(value) => <History data={value()} pending={history.previous()} />}
  />
);
```

- Always include actual object IDs in the subject key for object-specific views; never retain a different account, record, scope or permission.
- Label retained views with `value().period` (the actual returned parameters). Use `data()` for commands that require the requested parameters.
- Keep the result mounted at full opacity. `QueryContent` delays the initial skeleton by 160 ms. For inline refresh feedback, `useSwitchHint(history)` returns `"updating"` after that delay, `"failed"` on failure, or `null`. The delay is visual only. Gate commands on the displayed identity or the exact requested data, never on a hint.
- Money arrives as exact minor-unit or millionth strings (`BigInt` for exact comparisons); missing observations stay `null` rather than zero.

Use `DetailPage` from `naviwealth-sdk/assets/detail` for a page about one
holding, account, series or rate: pass the headline as `summary`, the plot as
`chart`, its period control as `range`, key figures as `facts` and commands as
`primary`, `secondary` and `shortcuts`; records are its children. Give `Page` a
toolbar item with `menu` for actions used too rarely for their own icon.

For `account-detail`, pass `period` explicitly (for example `"month"`), along with
the transaction and balance-check page requests. Use the same period when
paging through the account.

On the Assets tab, use `portfolio-history` within `inputs.portfolio_history_days`
(up to 366 days). For the full series, check `read-asset-history` and request
`asset-history` with `period: "all"`. The `watchlist` array is part of every portfolio
result, not a signal of history access. Other `asset-history` periods and gap
details require the history page’s scope. The trend includes up to 90
complete closes and real missing observations between samples. Keep those
null values in the plot to avoid drawing a line across a valuation gap.

For the [Assets overview](../../extensions/asset-overview/src/page.tsx), pass
`currency` (CNY, USD or HKD) to the portfolio, history, breakdown and holding
queries. Converted amounts use the effective rate at each close. Account rows,
unit prices, cost, fees and dividends retain their native currency. Missing
rates never authorize substituting today’s rate for a historical observation.
`unchecked_count`, `cost_count` and `earlier_count` describe the whole portfolio.
An account amount without `checked_day` is ledger movement, not proof of cash on hand.

Use `order: { field: "gain", ascending: true }` to sort before paging. Unknown
values sort last in either direction. Keep the same request across all pages.
Use `asset-directory` to search by name or symbol, review valuation checks,
list commitments or drill into a named allocation group. The host resolves
the object identity behind each row. `account-action` with `manage-plan`
opens the native reserve or repayment editor; `plan-reminder` opens a
separate confirmation. Neither command accepts a posting.

Open a forecast with `{ type: "open-asset-tool", tool: "cash-flow" }`.
From Assets use `open-page` with `route: "cash-flow"` and
`params: { id, day: "" }` for a specific account. Both entry parameters
are text. A nonempty ISO day focuses that day on the specified account.
Both `read-portfolio` and `read-cash-flow` are required.

- On the Assets tab, `cash-risk` takes `days` (7, 30 or 90) and returns the earliest account with a shortfall, if any.
- On the [forecast page](../../extensions/asset-overview/src/cash-flow.tsx), `cash-flow` takes `id`, `days` and page requests for `accounts`, `events` and `unassigned`. An empty ID selects the earliest shortfall first. Keep the selected ID when changing periods. Optional `event_day` filters before pagination, grouping overdue items under today. Use the returned daily closes, not totals derived from one page.
- Use `open-cash-plan` with the event’s `plan_key` as `key` to edit an existing plan. The `fixed-plans` asset tool opens the publisher, its permissions or the relevant store listing. `account-action` with `check-balance` opens reconciliation. `fund-account` takes `id` and `days`; the host computes the incoming amount and opens a transfer draft for review.

In a security detail, the chart toolbar shows either line ranges or daily,
weekly and monthly candles. The right-hand icon switches charts only when
bars are available. Switching back restores the last choice for that chart
in the open detail. A candle query covers all dates; keep its response
period separate from the owner's selected line range.
The holding action `share-change` opens a quantity-only adjustment. A
split, consolidation or bonus has no cash settlement. Until a new price
arrives, `metrics.quote_quantity_scaled` gives equivalent units at the old
quote and `metrics.adjusted_price_scaled` gives the new per-unit readout.

Allocation covers positive convertible assets only. `by_market` separates
cash, bound listings and positions without a known market. `by_member` shows
accounts and positions, including names from later pages. Above six members
it groups all but the five largest as `remainder`. Names carry a rank prefix
to distinguish duplicates. These groups never infer an institution from a name.

On the Assets tab, `asset-history-breakdown` accepts a preset and an end
date. Use the returned `from` and `to` for the actual comparison. To keep a
preset and the exact inspected day, open `history-at` with both `period`
and `day`. Two presets can cover the same dates. In the history feature, pass `period: "comparison"` with `range: { from, to }` to
select two closes. Pass that same period, range, display currency and
inspected end date on drill-down. Request a single `source` to page its
receipts or positions. Use stable IDs for navigation. The activity dates
are leads, not explanations of the day's change.

With `read-valuation-snapshots`, request `snapshot-history` with `period: "all"`
and the visible `range`. For a single inspected date use equal bounds.
`snapshot-diff` takes two distinct capture IDs in chronological order and
a page request. Compare the immutable CNY totals only when both are complete.

`ask-asset` opens a question with the visible dates, currency and one typed
selection: `change`, `holding`, `reconcile`, `repayment`, `liquidity` or
`allocation`. The originating page and grants must match the object.
The host writes the prompt; the draft grants no tool access. Only the
owner sends the question. The `buy-security` and `transfer` tools open native
forms; neither writes until the owner confirms.

For expandable details, put the trigger inside `Reveal` and pass the details as
`content`. Bind `open`, the trigger's `accessibilityState.expanded` and
`DisclosureChevron.expanded` to one signal. The native region clips content
through the closing animation and honors reduced motion. Use `pressed` for
press feedback.

### Continuous lists

Use `useInfiniteQuery` for one paged collection in an authorized native
query. The request callback receives the bounded `PageRequest`; the result
selector identifies its page, including nested fields. Use independent
resources for unrelated queries. If several collections share a first
response, use `usePageGroup`. For example, the portfolio reads accounts,
holdings and debts together. Each collection requests only its own additional
offsets. Keep the other offsets at zero and the limits fixed. Wrap the group
in `QueryContent` and pass each collection to its own `ContinuousList`.

For a [timeline grouped by day](../../extensions/records-overview/src/page.tsx), keep each date and its rows in one recycled cell. Put `position: "sticky"`, the measured filter inset, `zIndex` and the glass background on the same view. Android can flatten a layout-only wrapper and hide the date under the filter.

Render short days with keyed `Each` rows. Only dense days need another `List` sharing the parent viewport. When the final day is dense, let its row count trigger pagination instead of the outer date count. A page can extend that day without adding a new date.

Use `onViewableItemsChange` to track the leading cell rather than publishing scroll offsets every frame. Keep the date tint throughout the list. Only the pinned heading and its approach need live blur over moving rows.

For interactive entries, create `useJournalActions(active, records.display, run)` once per page and pass the result as `actions` to each `JournalRow` from `naviwealth-sdk/journal`. Bind the page container’s `onMoveShouldSetResponderCapture` to `actions.dismissOnScroll` so scrolling closes any open actions without claiming the gesture. The [shared row](../../extensions/sdk/journal/row.tsx) reveals only host-provided actions, inline on the right. Put meal photos in the row’s children so they stay still during the swipe. The page's `run` dispatches the command; the host resolves the exact record again and confirms deletion.

A list can also stand alone. It shows initial and filter-switch feedback
above the rows and pagination feedback below them. When `QueryContent` and
its nested list share a query, the parent owns the error and retry. Supply
the empty state through `empty`, not as a substitute for an unresolved read.

```tsx
const records = useInfiniteQuery<NaviExtension.RecordsResult, NaviExtension.RecordRow>(
  extension,
  scope,
  (page) => ({ type: "records", from: from(), to: to(), kinds: ["meal"], page }),
  active,
  16,
  (result) => result.page,
  () => "meal-timeline",
);

return (
  <QueryContent
    query={records}
    render={() => (
      <ContinuousList
        items={records.items()}
        resource={records}
        keyExtractor={(row) => row.record.id}
        testID="meal-records"
      >
        {(row) => <DesignText>{row().title}</DesignText>}
      </ContinuousList>
    )}
  />
);
```

`display()` exposes the first displayed envelope, `pages()` the full prefix,
and `items()` its flattened selected rows. Use this envelope for the chart
and totals instead of running a separate first-page query. Source revisions
refresh the prefix atomically. Changing filters resets the offset to zero.
An optional seventh argument keeps one old prefix visible within the same
scope, query type and subject. During that handoff, `previous()` is true,
`data()` is undefined and appends are disabled. Detaching the query or
losing authorization clears the presentation immediately.
A selector may return null for an accepted non-paged state, for example an
AI reading that is not ready yet.

`ContinuousList` uses the native parent viewport, stable row keys, automatic
append, inline retry and loading states. Set `autoLoad={false}` for compact
overview groups that should expand only by explicit action. Lists whose
bounded result is already complete need only `items` and `keyExtractor`,
not a paging resource. Analysis period controls remain independent.

## Act on a selection

Keep transient filters in signals. Read grant-filtered observations with `useExtensionData`. Persist a setting with `setPreference(extension, scope, key, nextValue, observedPreviousValue)` so an intervening edit cannot be overwritten.

Call `NativePages.command` from a visible owner action. For a new record, declare the draft kinds and use `propose-records`. Business writes go through native confirmation. For a route with a toolbar, consume each `props.input.revision` once in the mounted frame. An `extension-page` can also declare a root `page_toolbar`, for example `["settings"]` in [Recurring payments](../../extensions/subs/manifest.json).

To open a blank local expense editor, Today can send `{type: "today-action", target: "quick-expense"}`. A Records provider with transaction and day-index access can send `{type: "record-utility", target: {type: "quick-expense", day}}` for a day in its granted window. Only the owner can enter the amount and save.

On the [Today tab](../../extensions/today-overview/src/page.tsx), import the three placements from `naviwealth-sdk/contributions`. Place `TodaySuggestions` below the summary and pass the provider’s [pending review actions](../../extensions/today-overview/src/attention.ts) as `pending`. Keep the native tracker controls and installed contributors mounted independently of the summary:

```tsx
<TodayQuickLog extension={ID} scope={props.scope} />
<Contribution kind="today" extension={ID} scope={props.scope} />
```

A receipt queue counts as one destination even when its label describes several receipts. The host combines these actions with reminders, failures, one ranked insight and live extension suggestions. Only host controls can act on another owner's item. The provider sees none of its content.

## Choose a handler

Export named handlers from `src/handlers.ts`. Start with the [manifest and SDK contracts](../../extensions/sdk/contracts/).

| Manifest capability | Named export | Contract |
|---|---|---|
| Published facts | `readFacts(data)` → `Fact[]` | Runs without mounting UI. Review readings use only `review-sections` facts for the selected dates. Today facts are not historical evidence. |
| Today suggestions | `readSuggestions(data)` → `Suggestion[]` | Put urgent items first. The host shows one priority task across all sources, keeps the rest in Today’s task sheet, and owns dismissal by extension and stable `key`. Outside the fixed plan contract below, with `read-portfolio` the handler also receives `data.funding`: up to 128 active cash asset balances (`id`, `currency`, decimal-string `balance_minor`, `checked_day` of the latest opening or check). Treat missing balances as unknown. Use a distinct key for each occurrence and severity, independent of changing balances. Optional `covers` lists up to 64 keys in this extension to dismiss together, for example a due reminder superseded by a shortfall. Set `route` to an owner feature declaring exactly `{"key":"text"}` for a direct link. The host rechecks the live suggestion and passes its key, never a command or a destination owned by another package. |
| Today suggestions with `publish-cash-plans` and `read-finance` | `readSuggestions(data)` → `CashPublication` | Return `{ suggestions, lead_days, plans }` instead of the array when **both** grants are live. Use a 1, 3 or 7 day lead and at most 512 confirmed plans. Each plan supplies a unique occurrence key, name, kind, positive CNY minor-unit string, next unpaid date, monthly anchor, cycle (1, 3 or 12 months) and an account ID or `null`. A repayment may supply a `debt` ID distinct from its funding account. `first_minor` overrides only the next occurrence, and `end` is an inclusive ISO date. Declare an `edit-plan` route with `{"key":"text"}` and resolve the live key again on entry. The host computes balances and shortfalls. This handler receives no `funding` array. Use only positive ledger rows with `income: true` when matching income; an expense refund can also be positive. See [Recurring payments](../../extensions/subs/src/model.ts). |
| `import_committed` | `onImportCommitted(input)` → `HookOutput` | Exact receipt-bound post-import suggestions |
| `tools` | `assistantTool({ id, data })` → `ToolOutput` | Read-only text/facts for active Personal Agent |
| `subscriptions` | `onForegroundEvent(event)` → `ForegroundEventOutput` | Metadata-only foreground events; max 4 inert suggestions |
| `services` | `callService({ id, version, input, source })` → scalar object | Versioned read-only cross-package service (requires pair grant) |
| `importer` | `parseStatement(file)` → `ImportReport` | Parses decoded file text into inert statement review drafts |
| `statement_enricher` | `enrichStatement(input)` → `EnrichmentOutput` | Suggests categories/merchants/kinds on drafts |
| `integration` | `integrationTask(input)` → `{ ok, message? }` | Async HTTPS integration (`connect`, `foreground`, explicit tasks) |

## Adapt an existing package

- [Subscription tracking](../../extensions/subs/) shows how to expose a read-only tool. A published service also requires a grant for the specific consumer and provider.
- [Garmin Health](../../extensions/garmin-health/) declares HTTPS origins and credential fields. Declare both sync scopes. Let the host offer the sync action; keep history usable independently.
- [AFU-WL](../../extensions/afu-wl-scale/) uses `createBleSession` for a reviewed GATT profile and submits measurement evidence via `naviwealth-sdk/measurements`.
- [Statement readers](../../extensions/statement-importers/) receive bounded decoded content and return typed candidates. Test unsupported input and duplicates with [redacted fixtures](../../extensions/statement-importers/tests/fixtures/README.md).

Read private rows with `private-rows` and group edits in an owner-triggered `private-transaction`. Validate upgrades and incompatible downgrades. For an explicit model, file or public-source request use the corresponding `NativePages` task. The system picker is the file confirmation; never request a key or a file path from a page.

### Test a shared payment

Share this synthetic text to exercise the bundled reader. Open the pending receipt in Today and verify the amount and account before confirming:

```text
微信支付
交易类型：商户消费
交易状态：支付成功
支付时间：2026-12-08 12:10:03
实付金额：¥38.50
交易单号：example-001
交易对方：示例餐厅
支付方式：零钱
```

For Alipay, use `支付宝` as the heading and `交易订单号` as the reference field. Only completed CNY purchases with an explicit transaction identity and exact timestamp are accepted; other shared text remains unsent in Personal Agent. This is a supported text format, not a claim that either payment app exports it verbatim. Review reuses canonical source rules and exact-reference deduplication.
