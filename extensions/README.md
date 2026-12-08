# NaviWealth extension development

Extensions are independent TypeScript packages. The
[Extension-first Architecture](../docs/architecture/extension-first.md) defines
feature ownership and host boundaries; the [runtime reference](../docs/architecture/agent-runtime-current.md#app-extensions-and-the-assistant)
describes the typed capability contracts. Install only trusted modules: they
share NSH's application runtime rather than running in a separate sandbox.

## Native component packages

A package has a `manifest.json` and a TypeScript entry under `src/`. For a
full page use `src/page.tsx` and export `Page`:

```json
{
  "id": "counter",
  "name": "Counter",
  "version": "1.0.0",
  "api": "3",
  "slots": ["extension-page"]
}
```

```tsx
import { signal, Text } from "nsh";
import { Button } from "nsh/base";

export function Page() {
  const count = signal(0);
  return <Button onPress={() => count.set(count() + 1)}><Text>{count()}</Text></Button>;
}
```

The ordinary NSH component model supports local state, native UI and input
handling. The shell owns the safe-area viewport, dock, outer scrolling and Back. Each tab provider owns its complete header, controls, insets and composition. The
`NativePageProps` from [sdk/runtime.ts](sdk/runtime.ts) contain
`extension`, `scope`, current `granted` permissions and `active` state.
`active` indicates whether a retained page is currently exposed. Declare
`page_tab` for an alternative provider, or `routes` for typed feature pages.
Use shared [native UI helpers](sdk/ui.tsx), host palette and the
[design system](../apps/nsh-client/DESIGN.md) for consistent surfaces.
The shared SDK is a TSX [nshm](https://nsh.dev/docs/nshm/) named
`naviwealth-sdk`. Its [module manifest](sdk/nsh.json) publishes explicit
subpath exports; the app's [`nsh.json`](../apps/nsh-client/nsh.json) and
[`nsh.lock`](../apps/nsh-client/nsh.lock) pin the repository-local dependency.
Import `naviwealth-sdk/runtime`, `naviwealth-sdk/ui` and type-only
`naviwealth-sdk/types` instead of reaching into sibling source directories.
NSH resolves and bundles those source modules during compilation.

Use `Screen` for the standard 20 pt gutter and header, `Surface` for native
content/control/floating/date material, `DesignText` and `DesignIcon` for native
roles, `Metric` for exact numbers and units, and `Tabs` for selection. These are
optional components, not a host-enforced view schema. `Design.palette()` and
`Design.typography()` expose the same design tokens as native Rust surfaces.
Use content for a related group, control for tonal actions, and flat for
ordinary data and lists. Floating faces share the host's live background
sample; date is a sticky reading band. Only independently overlapping
content needs an additional native local effect. The bridge also supplies
card geometry, page gutters and minimum touch size, independent of layout freedom.

Use `useQuery` for native resources: pass the exact scope, typed request and
an active accessor. Results are cached by the committed source revision and
authorized projection, and equivalent reads share one native computation.
A resource cancels its previous ticket when the request or visibility changes.

For related presentation variants of one authorized subject, pass a fifth
argument naming that subject. For instance:

```tsx
const history = useQuery<NaviExtension.AssetHistoryResult>(
  extension, scope,
  () => ({ type: "asset-history", period: period(), page: page(), gaps: gaps() }),
  active,
  () => "asset-history",
);
return (
  <QueryContent query={history} render={(value) =>
    <History data={value()} pending={history.previous()} />
  } />
);
```

`display()` retains the previous authorized projection while a variant loads;
`data()` exposes only the exact requested parameters. Include actual object
identity for object-specific queries and never retain a different account,
record, scope or permission. Label retained results with their actual period
and guard commands against mismatched parameters. `QueryContent` keeps a
mounted subtree while the display exists; keep individual JSX properties
reactive rather than reconstructing the entire screen in a returned closure.
A period selector remains usable during loading. `InteractiveTrend` accepts
empty points and a `status` caption in its fixed plot geometry. Use the exact
selected civil day for inspection, while a genuinely new accepted period
resets to latest. Debounce free-text search and keep large results paged.

Use `RecordPhoto` for a permitted saved meal: its exact `RecordRef` and active
scope resolve the local image inside the host; the query exposes only
`has_photo`, never file paths or image bytes. Today providers may place
`TodaySuggestions` and native quick logs independently.

Compile and install from the repository root:

```sh
npm ci --prefix extensions --ignore-scripts --no-audit
node tool/build-native-extension.mjs path/to/my-extension my-extension.nshpkg
```

The pinned NSH compiler produces a named standalone ES module. The builder
uses NSH's [signed package format](https://nsh.dev/docs/signed-packages/) to
sign that source and the `extension.json` asset containing the domain manifest.
It emits `my-extension.nshpkg` and `my-extension.nshpkg.pub` (the public
verification root). The private signing keys are ephemeral, not build inputs
or repository files. The NSH package format, host API `"3"` and extension
version are independent. A metadata-only package with host-owned event kinds
needs no script. A verified extension is loaded by the app's NSH module
linker as named source, not as an independently mounted root application.

In Settings → Extensions → Import from file, select the `.nshpkg`. For a root
not already known by the app, select the publisher's `.pub` file when asked.
Obtain both from a trusted source. Review the verified manifest, code trust
and requested capabilities before confirming. Package review does not execute
code. Signing proves file integrity and the signing identity; an installed
extension still shares the main app runtime. To export an installed package
for later file import, export **Package only (.nshpkg)** and **Public
verification key (.pub)** from its detail page. The separate readable
`.nshpkg-data.json` export is not an installer or a restore bundle.

The six core packages and seven optional Store packages use exactly the same
builder and loader as owner-installed packages. Core packages receive their
explicit default read grants; Store packages require owner review. Native recovery remains
available when a selected provider is unavailable. The package manager
supports enable/disable, permission review, version updates, rollback,
backup and export; disabling retains data.

For maintained packages use `npm --prefix extensions run build` to regenerate
installers and `npm --prefix extensions run check` for formatting, lint, types
and installer freshness. Run independent tooling tests with
`npm --prefix extensions run test:tooling`. The app's `nsh check` checks its
native TypeScript entry; Rust headless flows run its compiled mixed bundle,
rebuilt with `node tool/build-native-test-app.mjs` after the entry changes.
Keep source, installer, public root and tests together. The maintained
`.nshpkg` files and `roots.json` under `crates/navi-extensions/examples/` are
generated. Freshness checks verify the existing package signature and compare
its source and manifest with the current compiler output; an unchanged
revision retains its exact bytes and public root. A changed published
revision needs a new version, not a re-sign of the same version label.

### Scoped contributions

Declare one or more `today-cards`, `review-sections`, `account-details`,
`holding-details`, `record-details` or `settings` slots and export
`Contribution`. A contribution-only package can use `src/contribution.tsx`;
a package supplying both page and contributions exports both from `src/page.tsx`.
The host resolves exact eligible packages and scopes for native placements.
A parent page may choose where its independent Today, Review, account and
holding contributions appear; record and other host-owned contexts mount
their scoped components through the same loader.

[`subs`](subs/src/page.tsx) supplies Today, account and
Settings contributions and an independent page. The host still owns draft
confirmation and suggestion dismissal.

### Named non-visual handlers

Non-visual operations use the same module loader. Export only the functions
needed by the manifest, from `src/handlers.ts` or the package's component entry.

| Declaration / operation | Native export |
|---|---|
| Published facts | `readFacts(data)` → `Fact[]` |
| Today suggestions | `readSuggestions(data)` → `Suggestion[]` |
| `import_committed` | `onImportCommitted(input)` → `HookOutput` |
| `tools` | `assistantTool({id,data})` → `ToolOutput` |
| `subscriptions` | `onForegroundEvent(event)` → `ForegroundEventOutput` |
| `services` | `callService({id,version,input,source})` → scalar object |
| `importer` | `parseStatement(file)` → `ImportReport` |
| `statement_enricher` | `enrichStatement(input)` → `EnrichmentOutput` |

See [subscription tracking](subs/src/page.tsx) and [CCB import](ccb-import/src/handlers.ts). The host checks declared grants,
scope, dependencies, revision and typed outputs; functions return data, not
native side effects. For parsers and enrichers the ordinary statement review
owns final business writes. Facts and suggestions are independent of mounting
a page. Write independent synthetic inputs and expected results in tests;
installation review does not execute code or perform a live request.

### Read observations and change preferences

Use `useExtensionData(extension, () => scope)` for reactive observations
filtered by the package's permissions and manifest windows. Data includes
current scope, civil day, approved permissions, available finance/health/event
observations, granted dependency projections, and private JSON `storage`.
The hook exposes accessors for `data` and `error`. For a preference in a
visible Settings or full page, pass the exact value that the rendered control
observed:

```tsx
import { useExtensionData, setPreference, type NativePageProps } from "naviwealth-sdk/runtime";
import { Action, Note } from "naviwealth-sdk/ui";
import { signal } from "nsh";

export function Contribution(props: NativePageProps) {
  const { data } = useExtensionData(props.extension, () => props.scope);
  const error = signal<string | null>(null);
  return <>
    <Action label="Remember" disabled={!data()} run={() => {
      const current = data()?.storage.remembered ?? null;
      void setPreference(props.extension, props.scope, "remembered", true, current)
        .catch(problem => error.set(String(problem)));
    }} />
    {error() && <Note error>{error()}</Note>}
  </>;
}
```

Preferences are limited to 64 KiB per namespace. A changed expected value
rejects the write; storage and audit commit atomically. For local filters,
form input, chart selections and temporary workflow state, use NSH signals
instead. Retained mounts preserve that state on Back; it is not backed up.

### Host queries and commands

For domain data use `NativePages.query(extension, scope, query)` or the shared
`useQuery` resource to observe revisions and read bounded cached results.
`NativePages.command(extension, scope, command)` requests a scoped navigation
or native workflow. For example, a `record-action` opens the current saved
record editor, and `propose-records` opens an ordinary reviewed capture card.
Neither commits a core record. Declared `open-page` routes need exact typed
parameters and are limited to eight active extension route frames. Back
returns to the retained component with its local state. Consult the
[SDK declarations](sdk/index.d.ts) for current query and command shapes.

### Keep typed private records

Declare `private_data` with a schema version, typed tables and logical
composite indexes. Field types are text, integer, boolean, civil day and
exact decimal string. Use a `private-rows` query for bounded pages and
complete matching counts, with equality filters matching an index prefix.
For example, given a table `tasks` with indexed `day` and `done` fields:

```ts
const rows = await NativePages.query(extension, scope, {
  type: "private-rows", table: "tasks", index: "by-day",
  equals: { day, done: false }, page: { offset: 0, limit: 8 }, descending: false,
});
```

A visible owner action invokes a `private-transaction` command with 1–32
insert, update or delete operations. Inserts require absent IDs, updates
replace existing complete rows, and deletes require an existing row. The host
validates the whole candidate and commits atomically. A namespace holds at
most 2048 rows and 1 MiB including schema, with each row at most 3 KiB.
Declare deterministic schema migrations for added/renamed fields or tables;
package update and migration commit together. Rollback cannot downgrade an
incompatible schema or overwrite newer data.

### Observe foreground activity

Declare exact `subscriptions` kinds under default-off `observe-events`:
`app-foreground`, `page-opened`, `record-confirmed`, `import-committed`,
`holding-updated` and `period-closed`. The named `onForegroundEvent(event)`
export receives only occurrence metadata (opaque id, civil day and tagged
payload). It can return up to four inert suggestions, optionally containing
typed private-data operations to review. The host validates the actual source
receipt, current grant and revision before showing and accepting suggestions.
No background scheduling, automatic business writes or replay.

### Compose read-only extension services

A provider declares `services` with exact versioned scalar input/output
schemas and optional declared own-table projection. `publish-services`
requires approval; the reader's `dependencies[].services` must repeat the
exact expected contract and receives a separate owner pair grant.
`callService({id,version,input,source})` returns the typed output object. The
projection has complete matching `total` and bounded selected `items`, not
raw tables or row IDs. Pure calculation services receive null source.
A reader calls the normal native query:

```ts
const result = await NativePages.query(extension, scope, {
  type: "service-call", provider: "task-provider", service: "daily-status",
  version: "1.0.0", input: { day, done: false },
});
```

Provider disable, revoke or incompatible contract suspends the dependency.
Review limits dated service requests to the selected period. No nested
service calls or cyclic dependencies. Facts and event kinds use the same
explicit pair-grant system with their own declared scope.

### Request a model result with owner consent

Declare `model_tasks` and the default-off `model-tasks` grant. Each task
specifies instructions, typed scalar input/output and a token limit. A visible
owner action requests `NativePages.requestModel(extension, scope, task, input)`.
The host reviews the actual input, prompt, schema and configured destination
before Send. Checked typed results return to the current component and are
saved as local conversation receipts. Cancellation, stale scope or changes in
relevant configuration reject late results. Native confirmation still owns
any subsequent business write.

### Offer a capability to the active assistant

Set the default-off `assistant-tools` permission and declare one or more
`agent_contexts` entries. Each entry has an `id` (up to 18 ASCII identifier
characters), `label` and one canonical `kind`:
`today-summary`, `spending`, `health`, `review-summary`, `portfolio`,
`asset-history`, `asset-history-breakdown`. Asset history contexts require
the semantic asset-history route; the host derives its scope and bounds.
The corresponding domain grant and declared input window are required too.
No handler export or page mount is needed for a context. The host supplies a
closed argument schema and performs the same bounded native query as a page.
For example, Today declares:

```json
{"id":"day-summary","label":"今日汇总","kind":"today-summary"}
```

To allow the active model to fulfill a declared `model_tasks` contract in
the conversation the owner explicitly requests, mark that task `"agent":true`
and request both `assistant-tools` and `model-tasks`. An agent task ID is at
most 18 characters. The assistant sees the exact input and output schemas,
submits its own result, and the host validates both objects through the same
scalar contract and records the source and result in the current conversation.
It does not invoke the one-shot model endpoint or allow a package to write
business data. A visible package action still uses the standalone per-request
consent flow above. New or changed declarations require fresh authorization;
disabled, revoked and superseded capabilities cannot complete a turn.

### Read a text file that the owner chooses

Declare `file_tasks` and `file-tasks`, with a label, supported suffixes and
byte cap. Call `NativePages.requestFile(extension, scope, task)` on an explicit
owner action. The native review precedes the system picker. It returns only
validated `{name,text}` from the selected UTF-8 document, not a path or
persistent handle. No automatic import or persistence follows.

### Search a public source with owner consent

Declare `source_tasks` and the distinct `source-tasks` grant. Public search
is the current allowlisted native adapter to the configured Brave connection.
Call `NativePages.requestSource(extension, scope, task, {query})`; native
review discloses the exact query and destination before Send. The result
contains up to five bounded public leads and a truncation flag. They are
unverified evidence, not facts; no arbitrary endpoint or credentials are
passed through the SDK. The host enforces request and response bounds and
cancels stale work.

### Build a native-data Review page

`review-overview` is the bundled default Review tab provider. It
requests the distinct `read-review` grant and declares exactly the native
summary sections and historical range it needs:

```json
"page_tab": "review",
"permissions": ["read-review"],
"inputs": { "review": {
  "max_back": 120,
  "sections": ["finance", "health", "events", "notes"],
  "finance_details": true,
  "health_details": true,
  "event_details": true,
  "event_associations": true
} }
```

The default selection is the last completed week in CNY. The page holds
period, offset and currency in mount state, requesting a fresh summary on
any change. `review-summary` accepts a `selection` with period (`week` or
`month`), `back` (0 is the current period, bounded by the declared
`max_back`) and currency (`CNY`, `HKD`, `USD`):

```ts
const result = await NativePages.query(extension, scope, {
  type: "review-summary", selection: { period: "week", back: 1, currency: "CNY" },
});
```

The result names `selection`, `current`, `previous` and `previous_full`
calendar spans. Finance compares the same elapsed days of a partial period;
body and event comparisons use the full previous period. Each declared
section is present, undeclared sections are null. The host owns the exact
spending/income totals, category counts, CNY net-worth attribution,
logged-day nutrition averages, weight trends, observed days, Garmin
coverage, visible event aggregates and dated notes. Money remains an exact
minor-unit string; missing observations remain null. The bounded Review
response is at most 160 KiB. Category and event projections contain complete
counts, so a shorter rendered list does not imply a subtotal. Monthly
finance includes the native exact cash-flow summary with grouped buckets;
health includes the current nutrition goal and contiguous daily observations;
each visible event includes owner provenance and exact daily counts.

The overview opens its own declared `finance`, `body` and `events` feature
pages using the same typed selection. Their independently mounted state
retains period and currency. Finance renders comparison bars and a monthly
Sankey from exact native minor units only within the supported chart range;
large amounts remain exact in tables. A week can open the month containing
its end date. The monthly CNY budget compares exact minor units using BigInt. Only chart
geometry is normalized: the progress track fills once when over budget while
its exact percentage stays visible and its pacing marker uses the same scale.

Body renders a month calendar with null observation gaps and weight marks.
Calendar taps carry the exact civil day; weight marks describe a second observation type. Events display
one selected event's daily chart at a time.

To render all financial categories or exact attribution details, declare
`finance_details: true` under `inputs.review` and obtain the expanded
`read-review` consent. Adding the flag in a package update does not silently
retain an older summary-only grant. Use a separate page for each detail kind:

```ts
const result = await NativePages.query(extension, scope, {
  type: "review-finance-detail", selection: currentSelection,
  kind: "spending-categories", page: { offset: 0, limit: 8 },
});
```

Kinds include `spending-categories`, `income-categories`, `investment`,
`openings`, `adjustments`, `income-records` and `spending-records`. A result
returns the chosen calendar spans, exact status, requested page and complete
row count. Category rows distinguish *no record* from an actual zero net
amount via `current_present` and `previous_present`. Investment rows carry
exact CNY contribution and optional holding identity; opening and adjustment
rows carry exact CNY contribution and transaction identity. Ordinary income
and spending records exclude investment activity and use the original
currency of each row, independent of the CNY attribution total. Incomplete
valuation is explicit; it does not invent partial attribution or zeroes.

The full Finance workflow is now the extension's own pages; native commands
perform only the corresponding object or utility action. Direct owner actions
may request `open-review-finance` for `budget`, `spending`, `trend`,
`exchange-rate`, `holding` or a transaction target belonging to the exact
current period. A missing exchange-rate action opens its currency from the
close before the period through its last elapsed date. For example, an accepted holding row can open its native
holding detail:

```ts
await NativePages.command(extension, scope, {
  type: "open-review-finance", selection: currentSelection,
  target: { type: "holding", id: selectedHoldingId },
});
```

For the advanced Body page and its independently mounted `body-trends`
feature, declare `health_details: true` and obtain the expanded `read-review`
consent. `review-body-detail` requests the same selected period plus a 30- or
90-day trailing trend window ending on the actual selected period end:

```ts
const result = await NativePages.query(extension, scope, {
  type: "review-body-detail", selection: currentSelection, days: 90,
});
```

This result includes actual logged-day nutrition and Garmin averages with
per-metric measurement counts, current/prior sync coverage, native status,
raw weights and rolling seven-day trend points, weight goal and trend
comparison, plus dated body-fat estimates grouped by algorithm. A latest
reading can precede the shorter window; absent data remains null.
`review-overview` renders one selected series at a time. Its native trend
component can include a labeled goal line, connect actual measured points and
retain a dated readout. Missing rolling trend points are not interpolated;
body-fat algorithms never share a curve.

Native `open-review-body` targets are `calorie-goal`, `body-profile` and
`weight-day` with an exact measured civil day. Reading a summary never
starts Garmin transport; the optional Garmin feature owns its independent
Sync and Retry commands. Retained observations remain visible after
disconnection.

For the Events page, declare `event_details: true`. The independently
mounted `event_associations: true` scope also requires both Health and Events
sections; it authorizes only a selected-period aggregate sleep comparison.
Adding either flag requires expanded `read-review` consent. Use the typed
`review-event-detail` query to page all visible kinds, select a specific kind's
original records (all days or an exact civil day), or compare measured sleep:

```ts
const result = await NativePages.query(extension, scope, {
  type: "review-event-detail", selection: currentSelection,
  detail: { type: "records", event: { owner: "events", kind: "coffee" },
    day: null, page: { offset: 0, limit: 8 } },
});
```

The kinds page includes full counts beyond the bounded overview projection;
records preserve their original saved names, owner, local time, typed values
and identities. A selected kind's monthly calendar and weekly day buttons
open records for an actual recorded day. `open-review-event` opens the
ordinary native Event sheet for an accepted record, including the existing
Delete/Undo and consented event reading when supported.

Sleep associations use `detail: { type: "sleep-association", event }`.
Only dates with measured sleep contribute; each group needs at least two
dates, otherwise the explicit result is `insufficient`. The averages are
rounded minutes, grouped by whether that event was logged. A day without a
log does not mean it did not occur, and a difference is observational, not
causal. No model or network request is involved in this query.

A granted Review page can place independent contributions using the native
SDK helper from `naviwealth-sdk/contributions`:

```tsx
<Contribution extension={extension} scope={scope} kind="review" selection={currentSelection} />
```

The host resolves enabled packages' `review-sections` at the exact selected
period and mounts their own components with their respective grants.

For Notes, `review-summary.notes` contains the complete selected period,
one original note per day (up to 31). Keep its exact text and wrap it in native text; page longer lists locally. Use
`open-review-note` with the selection and the actual day within that period
to open the native note editor. A date control backed by a local signal can select an
existing or new note date, bounded to the returned current interval.

Declare `reading_details: true` with Finance, Health and Events to render the
native fact-filled AI Reading within an extension page. This flag requires
expanded `read-review` consent on update. The typed query is
`{ type: "review-reading", selection, page: { offset, limit } }`, with a page
limit of 1–16. Status explicitly covers empty periods, in-progress weeks,
preparing facts, idle, running, failure (with recovery code/setup flag), and
done. Done contains model provenance and a paged ordered list of text,
filled facts, and follow-ups. Render all the rows without reconstructing
figures in JavaScript; fact labels and values may each be up to 400
characters, so allow native text to wrap.

Only an accepted owner action can dispatch the `review-reading` command:
generate/retry, stop, model settings, a cited fact by identity, a follow-up
by kind/index, or an ask of up to 400 characters. Generation uses the
native consent flow for selected-period summary figures and keeps the
reading locally. No model call happens from the query itself. Asking opens
an unsent contextual conversation; a nonempty `Note:` / `记一下：` prefix
requires the Notes scope and opens explicit native confirmation for the
selected period's final day. No note is written automatically by the
extension. Keep the ask text in transient state (not private storage).

`open-review-category` and `open-review-day` open native record detail/editing
using the accepted category account or measured civil day. All commands
are scoped to the exact selection and preserve the selected tab providers.
Record writes and model requests remain under their native confirmation
paths. Back returns to the mounted detail and its page offset; Back again
returns to the original overview. An installed alternative can be selected
in extension management and reset to the bundled provider there.

### Host query and command examples

`asset-overview` requests the current `portfolio` under the `read-portfolio`
grant. Pass three independent page requests, each with an offset and a limit
from 1 to 16. The host returns cash accounts, open holdings and liability
accounts with their complete counts, group subtotals and CNY valuation (not
a subtotal of the displayed rows):

```ts
const result = await NativePages.query(extension, scope, {
  type: "portfolio",
  accounts: { offset: accountOffset, limit: 8 },
  holdings: { offset: holdingOffset, limit: 8 },
  debts: { offset: debtOffset, limit: 8 },
});
```

Unknown balances and unavailable group totals remain null rather than zero.
Each group discloses missing conversion currencies; quoted holdings retain
exact native unrealized gain, and cost-based positions do not contribute an
invented gain. `PortfolioAccount.purpose` carries the owner-defined account
purpose; `PortfolioHolding.binding` carries the actual listing identity and
`unrealized_tenths` the exact native return in tenths of a percent. The same
row types are used inside account and holding detail results. The aggregate
gain reports the known CNY portion and how
many positions were unavailable. Row and aggregate data retain dated quote
and FX provenance. `comparison` is null or the exact complete two-endpoint
comparison within the most recent 30 calendar days, including its actual
dates and signed minor-unit change. `quote_refresh` reports the existing
foreground scheduler's idle, loading or failed state. It does not alter
retained valuations.

The allocation summary contains complete positive convertible assets by
type and currency, debt outside the denominator, excluded currencies and
negative cash account count. Native integer tenths of a percent add up to
100.0% within each nonempty dimension. A detail query selects one bucket and
a bounded member page:

```ts
const result = await NativePages.query(extension, scope, {
  type: "portfolio-allocation", dimension: "type", key: "holdings",
  page: { offset: 0, limit: 8 },
});
```

Use `key: null` for the dimension summary only. Members retain exact native
and converted CNY minor strings, cost-fallback status and native identities.
An unavailable formerly selected bucket returns an empty page so the view
can reset selection without inventing data.

The account and holding buttons carry an exact host-bound object identity;
`open-account` and `open-holding` resolve the authorized Assets detail provider. `open-asset-tool`
can open an unsent asset-entry conversation, statement import, archived
accounts, closed holdings, prices and rates, the independent asset history
provider, or net value snapshots. `open-missing-portfolio-rate` opens the
selected missing currency's valuation scope; `retry-portfolio-quotes`
requests a retry only while the current online refresh status is failed.
Those commands require `read-portfolio` and a direct owner button tap. Native
editors and receipts cover the existing feature instead of adding a blank
page to the back stack. The host retains the originating scope while the
task is open and releases its action lease at native Close.
The extension can provide the Assets tab itself.

### Account detail and semantic object entry

An Assets provider can declare a separate `read-account-details` grant with
`read-portfolio` and a native account entry:

```json
"entry_points": [{ "kind": "account-detail", "route": "account" }],
"routes": [{ "id": "account", "title": "Account detail",
             "params": { "id": "text" } }]
```

The app resolves native account links to the selected, authorized Assets
provider and passes the exact canonical account ID. Without the additional
grant or a matching entry, the shell offers provider recovery. Query only that account:

```ts
const result = await NativePages.query(extension, scope, {
  type: "account-detail", id: accountId,
  transactions: { offset: transactionOffset, limit: 8 },
  checks: { offset: checkOffset, limit: 8 },
});
```

The response contains current balance and purpose, opening observation,
exact 30-day change, 31 dated balance points with an explicit null prefix,
backfill availability and independent complete transaction/check pages.
Notes and titles are bounded excerpts; the original transaction and
correction receipts remain native. A check distinguishes matched, adjusted
and unavailable correction, including the actual observation and dated
receipt identity. Account history is independently approved, not implicit
in the current portfolio grant.

Account actions use `{type:"account-action",id:accountId,target:{type:"check-balance"}}`
and the same accepted owner-tap contract. Other targets are
`backfill-opening`, `edit-account`, `record` and
`open-transaction` with exact transaction ID and date belonging to the account.
The native editor owns confirmation, cancellation, errors and rename
identity. Recording opens an unsent conversation, not a direct write.
The shared `Contribution` helper with `kind="account"` mounts independent
providers against the exact account scope. A read-only account contribution can use
`account-detail` with its own approved grants in its exact account scope.

### Holding detail and sparse price observations

The same Assets provider can declare `read-holding-details` (independent
approval alongside `read-portfolio`) and the semantic
`{ "kind": "holding-detail", "route": "holding" }` entry with a single
text `id` parameter. Native holding links, including the closed-position
list, resolve the authorized provider or show the provider recovery surface.

```ts
const result = await NativePages.query(extension, scope, {
  type: "holding-detail", id: securityId, period: "year",
  trades: { offset: tradeOffset, limit: 5 },
  prices: { offset: priceOffset, limit: 8 },
});
```

The fixed period is `week`, `month`, `quarter`, `year-to-date`, `year` or
`all`. The native response preserves exact quantity and scaled unit price,
cost, value, gain/return, realized proceeds and dividends, closed date,
listing identity, latest quote source and observation time, and the
selected period bounds. Trade history and price observations are independent
complete pages. `HoldingTrade.settlement_minor` comes from the Rust finance
calculation after fees: purchases are signed debits, sales and dividends are
net receipts, and opening positions display positive cost (no cash posting). The trend is at most 90 actual observations, in date order;
for a longer series it is a deterministic sample of the selected range.
Use `InteractiveTrend` with `sparse:true` and `connect_observed:true` for
strictly increasing observed dates. Provide `{day, value, amount}` for each
point: `value` is numeric geometry only, and `amount` is the original exact
formatted display string. The shared chart retains the selected civil day
after touch release and uses the native date axis, not equal spacing or
filled gaps. Use `selectionKey` for a different period or currency; show
the sample status and full paged amounts. `Sparkline` is for static previews.

`holding-action` with the selected security ID supports native
`record`, `edit-holding`, `update-price`, `bind-listing`, `price-history`,
exact `open-trade` (trade ID and date), and
`refresh-prices` for a selected supported period. The owner tap is
required to initiate the native price refresh; a query never fetches.
Trade edit, deletion, Undo, manual quote and binding confirmation stay
native. The shared `Contribution` helper with `kind="holding"` mounts
independent providers for the exact security.

The generic `portfolio-history` query independently uses the separate
default-off `read-portfolio-history` grant and an inclusive
`inputs.portfolio_history_days` bound. Each request covers at most 366 days,
with explicit complete, missing-FX and unavailable statuses. Values are
estimated historical valuations, not recorded net value snapshots. The
extension preserves exact decimal strings for display, only plots safe
numeric chart geometry, and keeps out-of-scope or unavailable values as gaps.
Page offsets and period choices are view state; no asset or history data is
stored by the package.

### Complete estimated asset history and archived objects

`asset-history` is the Store-installed default for the separately selectable feature, with
`read-asset-history`, `extension-page` and the semantic entry
`{kind:"asset-history",route:"history"}`. Its route declares exactly
`{from:"text",to:"text"}`: both empty for ordinary navigation, or both
canonical dates for the invoking Assets or Review comparison. The owner
chooses **Use for asset history** independently of the Assets tab.

Query `asset-history {period,page,gaps}` accepts the six standard periods
or `comparison` for the original comparison dates. The full response
contains actual daily estimate pages, a bounded sample of complete
observations, exact baseline/latest/change and pages of contiguous missing
FX/error intervals. Estimates use stored dated observations and complete
domain calculations, not immutable snapshots. `asset-history-breakdown
{period,end,page}` attributes the selected actual day against the period
baseline and returns exact totals and holding/correction detail pages.
Owner `asset-history-action` targets are `refresh`,
`historical-rate`, `open-holding`, `open-transaction` and `snapshots`.
The host derives dates and validates selected gap/detail membership;
the query never fetches or writes.

Assets-tab providers may declare `archived-accounts` and `closed-holdings`
semantic entries with zero route parameters. They share the Assets tab
choice and `read-portfolio`; `asset-archive {kind,page}` returns the
complete account or holding page, including exact balances or closed dates.
`open-account` and `open-holding` resolve the correct object detail after
checking current membership.

### Independently selected valuation maintenance

The bundled default `valuation-maintenance` package is independent of the
Assets tab provider. Declare `read-valuation-records` and:

```json
"entry_points": [
  { "kind": "valuation-maintenance", "route": "valuation" },
  { "kind": "historical-rate", "route": "historical-rate" }
],
"routes": [
  { "id": "valuation", "title": "Prices & rates",
    "params": { "security": "text", "currency": "text", "section": "text" } },
  { "id": "historical-rate", "title": "Historical rates",
    "params": { "currency": "text", "from": "day", "to": "day" } }
]
```

The extension manager offers **Use for prices and rates**. Once selected and
granted, native valuation-source, holding price-history and current FX links
resolve this provider regardless of the selected Assets main page. Empty
`security` and `currency` are global/default; a nonempty security limits
the page to that holding and does not permit rates or global archive reads.
The initial section is `rates`, `closes` or `changes`. If disabled, removed
or revoked, the same links recover natively.

- `valuation-rates` accepts USD or HKD, a standard six-window period and
  independent `rates` and `affected` page requests. The host supplies
  both current pairs, exact dated rate/source/status, the selected complete
  stored rate page and at most 90 actual chart observations, plus a page of
  names affected by missing FX (null when valuation is unavailable).
- `valuation-closes` accepts exact scoped `security` (null when global)
  and a page. It returns complete listing/date groups with the latest
  native OHLC observation and complete version count.
- `valuation-close-versions` additionally accepts the exact returned
  `group:{market,symbol,currency,day}` and a bounded page. Each observed
  version retains exact prices, source, volume and fetched timestamp.
- `valuation-changes` pages actual dated audit observations, including
  baseline, previous-binding, symbol, provider and receipt timestamp.

Amounts are exact native millionths; unknown data and missing rates are
explicit. The rate result uses a scoped 96 KiB bound. Queries never fetch
or modify price observations. An accepted owner action
`{type:"valuation-action",target:{type:"edit-rate",currency:"USD",day:today}}`
opens the native rate editor. Other targets include `retry-rate`,
and `refresh-rates` for supported longer windows.
The owner controls saving and refresh; no script commits money data.

The secondary `historical-rate` entry shares the valuation-maintenance
provider choice and read grant. Native Asset changes missing-date links and
native or extension Finance Review links supply the exact currency and
inclusive date bounds. Only `historical-rates {page}` can read that interval;
the query has no caller-supplied currency or dates. Its result is
`{currency,from,to,opening,missing,rates,next,status}`. `opening` is the
effective prior observation (null if there is an observation on `from`),
`missing` gives the leading uncovered range or the entire missing interval,
and `rates` pages actual observations within the immutable bounds.
`next` is the first later recorded rate only when the interval has no
effective observation; it is context, never used for historical valuation.
All rate amounts are native millionth strings with dates and sources.
Opening a native missing-rate link requests the existing native backfill;
the query itself never fetches. Direct owner targets within `valuation-action`
are `edit-historical-rate {day}` and `retry-historical-rate {}`.
The native rate task restricts the date picker and save to the exact interval.
No current-rate suggestion is substituted for a missing historical date.

### Recorded net worth snapshots

The optional Store `recorded-net-worth` package is the default for this independent
feature with the `read-valuation-snapshots` grant.
Declare the `extension-page` slot and the semantic feature:

```json
"entry_points": [{ "kind": "net-worth-snapshots", "route": "snapshots" }],
"routes": [{ "id": "snapshots", "title": "Net worth snapshots", "params": {} }]
```

The asset-history provider and the Assets provider's `asset-snapshots`
action both resolve the authorized provider. Choose an alternative in the
extension manager; disabling a provider or revoking its grant uses recovery.

- `snapshot-history` takes a standard six-window `period`, independent
  `page` (capture revisions) and `gaps` (latest partial observation dates)
  `PageRequest` values. It returns the exact period dates and total recorded
  days, complete paged revisions `{id,day,captured_at,net_minor,missing_currencies}`,
  missing-FX day pages, up to 90 actual complete chart dates, and optional
  `baseline`, `latest`, `change_minor` from the native comparison rules.
  Revision order is actual capture timestamp then ID; chart order is actual
  recorded date with the newest insertion superseding previous revisions.
  Partial known amounts are not complete net worth and are never charted as
  zero or carried forward. All dates and captures remain available in pages.
- `snapshot-detail` takes the exact returned string `id` with independent
  `balances` and `holdings` page requests. It returns the original summary,
  assets/debt, captured cash/debt account names and signed native minor
  amounts, holding names/quantity/cost/value/nullable price/day/source, and
  original dated conversion rates. All financial values are exact strings;
  prices/quantities and FX use millionths, money uses native minor units.
  Names and amounts come from the snapshot, not today's ledger or holding.

Both queries require the declared semantic scope. Reading neither creates
a new capture nor fetches history; no raw transaction or private calculation
inputs are returned. Back returns to the invoking extension.

### Records overview

`records-overview` is an installable Records tab provider. Its
`read-records` grant declares the exact readable timeline categories and an
inclusive manifest window of up to 3,660 days. A `records` query requests an
interval of at most 366 days, selected kinds, optional search text (up to 120
characters) and a page of at most 16 summaries:

```ts
const result = await NativePages.query(extension, scope, {
  type: "records", from, to,
  kinds: ["transaction", "meal", "weight"],
  search: searchText || null,
  page: { offset: 0, limit: 8 },
});
```

Rows carry a stable `RecordRef` (`kind`, `id`, `day`), dated summaries and the
native actions currently available. A separate `record` query reads that
exact row on the feature detail page. Bank and wallet postings preserve
their signed native minor-unit strings; no cross-currency sum is inferred.
Event summaries are limited to user-visible timeline kinds in the grant,
not other extensions' private storage or facts. The Records result alone
allows up to 224 KiB to accommodate the maximum legal row projections.

For a full Records provider, declare `day_index: true` in `inputs.records`.
This expands the read scope and requires renewed approval on update.
Queries of confirmed kinds (excluding `draft`) then return the complete
matching-day counts and exact native-currency spending totals for each date
on a result page, alongside measured nutrition, weight and Garmin presence.
The day totals are independent of page size. Querying both `weight` and
`garmin` with `weights_only: true` keeps days with recorded weight and those
days' Garmin rows. A `record-days` query returns each date in a range of at
most 42 days, including dates with no records, for a calendar.

The same index exposes the nearest matching saved day before and after the
range within the approved window. A selectable Records provider can
declare the native semantic entry point:

```json
"entry_points": [{ "kind": "records-day", "route": "record-day" }],
"routes": [{ "id": "record-day", "title": "Day records",
             "params": { "day": "day", "filter": "text" } }]
```

The provider must declare all confirmed kinds. The host resolves native
day navigation to the authorized provider (otherwise the recovery surface;
out-of-window dates use a narrow native day inspector). Focused routes keep the date in transient state for adjacent-day
navigation; `record-utility` target `all-days` returns to the selected
Records tab. The `choose-day` utility opens the native date picker with
the current civil date and kind filter. The host limits dates and marks to
the granted interval and record kinds, and opens the exact-day entry only
on confirmation; choosing another day from an existing focus replaces it.
Additional utility targets open native assistant entry and statement import.
Saved Garmin records use the optional semantic Garmin-day provider or a
read-only receipt. Browsing the timeline or calendar does not initiate sync.

Use a separate `pending-drafts` query to show pending drafts independently
of timeline dates, filters and pagination. It exposes only metadata such
as status and record count, never raw input or a conversation transcript.
Keep pending projections separate from confirmed-record totals and local to the render. This avoids
duplicating pending drafts in saved-record totals.

An owner tap on a confirmed-record row calls `record-action` with the
same `RecordRef` and action `open` to show the native detail sheet directly.
Only actions listed in the row may be used: `edit` and `delete` for
supported confirmed records, and `review` or `discard` for pending drafts.

```ts
await NativePages.command(extension, scope, {
  type: "record-action", record: selectedRecord, action: "edit",
});
```

The host revalidates the exact current record and its actions and opens the
ordinary native confirmation/review flow. Discard is available for
conversation-owned, inactive drafts and requires a native confirmation of
that exact draft; the persisted draft and its conversation receipt are changed
atomically with Undo. Date selection, kind filter, search and pagination use
transient view state; no timeline data is persisted.

### Today overview

Declare `read-today` (explicit approval required) for a fixed local-day
summary in Today, standalone or feature-page scope. No historical date
parameter exists. Query `{type:"today-summary"}` returns today's nutrition
(or null), exact per-currency spending, whether a ledger exists, goal,
latest dated weight with weekly change and verified body composition, Garmin
connection, sync state, last sync day and today's observations, pending draft
count and up to two short labels, Review/setup readiness and scale availability.
It does not return full draft contents, raw device credentials or historical
rows. Use the separately approved `read-records` with `days:1` and the
confirmed transaction, meal and event kinds for the paged timeline.

The owner-action command `{type:"today-action",target:"calorie-goal"}`
opens the corresponding native workflow. Targets are `new-entry`, `records`,
`spending` (semantic exact-day Records entry), `calorie-goal`, `body`,
`log-weight`, `review`,
`settings` and `scale`. No command supplies credentials, a record value
or an arbitrary date. Logging weight opens an unsent conversation.

A Today provider places the shared `Contribution` helper with `kind="today"`
to mount independent native Today cards, host-owned suggestion cards and event
quick-log controls. The native shell retains foreground confirmations.

`today-overview.nshpkg` supplies the bundled default Today provider; both read
grants are approved on the fresh bundled install. Owner-installed alternatives
require their own grants.

In a draft, money amounts are exact major-currency decimal strings, not the
queries' minor-unit strings; weights are measured kilograms. All draft kinds
use the ordinary capture editor and never commit without confirmation.

## Extension Store

The six core packages are embedded in the application: Today, Records,
Assets, Review, valuation maintenance and basic statement import. Everything else is distributed
from the first-party Store. A Store package is the same signed NSH installer
used by file import, which also needs the publisher's verified root. Changing
an extension does not require a new APK unless it needs a newly introduced
host capability.

The Store directory is generated from the maintained package metadata, exact
`.nshpkg` bytes and their public roots. The signed format-2 remote catalog
pins each revision's verification root and content digest; the host verifies
both the catalog and the package before showing installation review.
Regenerate the offline directory whenever a package changes, and run the
tooling checks before publication. The directory ships
as metadata only; optional package modules do not enter the Android APK.
Publishing is a separate, manual workflow; see
[Extension Store publishing](../docs/operations/branch-protection.md#extension-store).
Do not publish a different artifact under an existing extension ID/version;
increase the version and review new declared permissions.

### Statement importer

Declare `import-file` and an `importer` with supported CSV, XLSX and TXT
suffixes. The host decodes the chosen file; `parseStatement(file)` receives
its display name and bounded text, not a path. Return exact signed decimal
minor-unit strings, civil dates, original descriptions and source fields,
and an issue or accepted row for every candidate line. Import results are
inert until the ordinary owner-confirmed ledger review.

The bundled [basic statement importer](statement-importers/src/handlers.ts)
handles Alipay, WeChat Pay, CMB and generic statements. Its exact signed
revision alone may return the optional canonical `source` identity and
receives the larger bundled import limits. External packages such as CCB
omit canonical source and remain confined to their package namespace.

### External integrations

Declare `integration` in the manifest with exact HTTPS `origins`, a `credential`
label/placeholder/hint, `foreground`, explicit `tasks`, and
`health_observations`. Request `run-integration`; health observation publishers
also request `write-health-observations`. Both grants default off. The native
credential task keeps the secret in device-local storage and injects it only
into an allowed request's authorization header. A package can return a
short-lived bearer token in transient handler memory, never in durable state.

Export `integrationTask(input)`. The host calls `connect` for a candidate
credential, `foreground` on first authorization/foreground, and the declared
explicit task IDs on owner action. The handler implements protocol and policy:

- `NativePages.integrationFetch(input.ticket, request)` returns checked
  bounded response status and text; only declared HTTPS origins, GET/POST,
  no redirects and bounded single-flight per-ticket requests. Set `accept` to
  `any` (the default), `json` or `text` for the expected response media type;
  the host does not impose JSON on text token exchanges. The response body
  remains bounded UTF-8 text.
- `NativePages.integrationPublish(input.ticket, patch)` publishes bounded
  object state/progress and optional typed measured observations with a
  completed date range. The host checks the current lease and write grant and
  commits source-tagged observations atomically. Never store credentials or
  bearer tokens in `state`.
- Return `{ok: true}` on completion or `{ok: false, message: ...}` on a handled
  failure. Use short locally generated diagnostic codes such as
  `http-token-406` or `daily-format`; do not include a response body or key.
  The credential page recognizes HTTP status and format error codes, while
  the extension can render stage-specific guidance. Cancellation, grant changes
  and background invalidate the ticket.

A visual component uses `integration-status`, `open-integration-credentials`,
`run-integration` (declared task and small JSON object input) and
`stop-integration`. Health observations are read through the existing scoped
health query; historical record labels remain stable. Garmin Health is the
working service example: see [service.ts](garmin-health/src/service.ts) and
[protocol.ts](garmin-health/src/protocol.ts).

### Bluetooth measurements

Declare `ble.profiles` with named exact GATT service, write and notification
UUIDs (and optional advertisement name prefixes). Grant `use-ble` independently
of `write-measurement-drafts`. The former enables foreground hardware transport;
the latter enables a reviewed measurement draft. Neither is granted silently.

Use `createBleSession` from `naviwealth-sdk/ble` for the active page's scoped
scan, connect, notification, write and close operations. Do not call Android
Host Channel methods directly. Device recognition, packet interpretation,
initialization and measurement sequencing are package-specific.

Use `naviwealth-sdk/measurements` for the source-bound measurement workflow.
Submit stable weight in integer grams and optional impedance in ohms; the host
validates evidence, freezes the profile, computes the selected model, and
persists the review. Render the returned draft and its exact token in the
owner's review; the host presents final confirmation and only it writes the canonical
records. A changed reading or model invalidates prior confirmation. Close the
BLE session on page cleanup; the host also cancels it if foreground authority
or grants are lost.

The AFU-WL Scale package is the first hardware provider; it is installed
manually from the Store and uses Today and Settings contributions.

## Local authoring and preview

From the repository root:

```bash
node tool/extension-dev.mjs check extensions/garmin-health
node tool/extension-dev.mjs build extensions/garmin-health --out /tmp/nw-local
node tool/extension-dev.mjs inspect /tmp/nw-local/garmin-health.nshpkg
node tool/extension-dev.mjs preview extensions/garmin-health --seed garmin-health --wait-for id:native-garmin-dashboard --watch
```

The real NSH debug desktop host opens a fresh, isolated Linux test database,
with declared permissions granted for fixture data and network disabled. It
uses the same signed package compiler, verification and installation path as
the app. `--placement` chooses `tab`, `page`, `today`, `review` or `settings` (auto
selects a supported placement; context-only packages use metadata/Settings).
`--scheme dark` selects the dark theme; `--out` selects the local output.
Watch rebuilds and remounts a fresh test window after source or manifest edits.
It does not retain page state or hot-swap production sessions. The local
installer has a companion `.pub` trust root; a changed artifact at the same
version requires `--replace-local`. Official generated installers are not
overwritten by this workflow.

## Maintained extension packages

Only packages with practical use are distributed. Capability tests use minimal
fixtures under `apps/nsh-client/tests/fixtures/extensions/`, outside the
installable package build.

| Source package | Feature |
|---|---|
| `statement-importers` | Bundled automatic and explicit Alipay, WeChat, CMB and generic import parser |
| `valuation-maintenance` | Default bundled feature provider: prices/rates, source versions and audit archive |
| `recorded-net-worth` | Optional Store provider: historical snapshot archive, immutable detail and missing-FX gaps |
| `asset-overview` | Default Assets provider: paginated portfolio, object details, archived accounts and closed holdings |
| `asset-history` | Optional Store provider: full estimated asset history, exact comparisons and attribution |
| `ccb-import` | Exact CCB CSV statement reader |
| `subs` | Optional Store subscription tracker, settings, post-import account-change proposal |
| `events` | Optional Store declarative event kinds and owner-authorized review (no executable script) |
| `afu-wl-scale` | Optional Bluetooth body measurement workflow, settings and confirmed record drafts |
| `garmin-health` | Optional Garmin dashboard, dated detail, trends, scoped contributions and owner-authorized sync |
| `today-overview` | Default bundled Today provider, daily summaries, pending confirmation and scoped timeline |
| `records-overview` | Default bundled Records provider with date/kind/search filters, exact detail and native actions |
| `review-overview` | Default bundled Review provider, exact period summaries and native drill-down workflows |

Generated installers live in [`crates/navi-extensions/examples/`](../crates/navi-extensions/examples/).
Do not edit them by hand. Commit source and generated installers together so
Rust builds and installs need no TypeScript toolchain. See the
[example guide](../crates/navi-extensions/examples/README.md) for the installable
samples and `cargo test --manifest-path crates/navi-extensions/Cargo.toml --locked`
for manifest and typed business contract checks.
