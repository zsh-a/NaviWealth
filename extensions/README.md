# NaviWealth extension development

Extensions are independent TypeScript packages. The
[Extension-first Architecture](../docs/architecture/extension-first.md) defines
the target platform and feature ownership.

## Native component packages

Use NSH's normal TSX component model as in
[`today-overview/src/page.tsx`](today-overview/src/page.tsx) and the other
six bundled page providers.
Use `signal`, native components from `nsh` / `nsh/base`, and the
[`useQuery` and `command` helpers](native-sdk/runtime.ts)
for direct Rust domain services. The shell owns outer navigation and scrolling.
An independently installable page needs its own `manifest.json` and
`src/page.tsx` exporting `Page`. For a minimal example:

```tsx
import { signal, Text } from "nsh";
import { Button } from "nsh/base";

export function Page() {
  const count = signal(0);
  return <Button onPress={() => count.update(n => n + 1)}><Text>{count()}</Text></Button>;
}
```

Declare `api: "2"`, `slots: ["extension-page"]`, and the package identity,
version and permissions in the manifest; optionally declare a `page_tab`
or named routes. The component receives `extension`, `scope`, `granted` and `active`
props. `granted` contains the permissions currently approved by the owner. Native service calls use `NativePages` from `naviwealth/native`.
`active` indicates whether the page is currently exposed, even if the
component remains mounted underneath another page.

```sh
node tool/build-native-extension.mjs path/to/my-extension my-extension.nwx
```

The pinned NSH compiler emits a single ES module into NWX format 2. No
JSON View, `handle(request)`, extra runtime bootstrap or preview contracts
are required. Install the file in Settings → Extensions → Import from file,
review its manifest and grants, then open its page or select it as a tab
provider. Because native modules share the application runtime, install
only code you trust. Metadata validation takes place before consent;
module linking and execution occur when the approved page opens. See the
[independently compiled example](../apps/nsh-client/tests/fixtures/native-page/src/index.tsx).

The seven default semantic providers (Today, Records, Assets, Review, asset
history, valuation maintenance and recorded net worth) use the same package
format and loader as owner-installed pages. They are seeded with the read
grants required by their features. Default provider recovery belongs to the
native shell.
The bundled alternative Review provider
[`budget-spending`](budget-spending/src/page.tsx) uses the same native query,
local signals and confirmed command path. `useDay` subscribes to the host's
local civil day for date-bounded queries.

Built-in native packages use the same builder through
`node tool/build-extensions.mjs <id>`. `npm --prefix extensions run check`
checks both native and remaining handler packages with Biome and checks
installer freshness. The app's `nsh check` checks the native TypeScript
sources against the shared native module declarations. The Rust headless
flows mount the compiled mixed application, rebuilt with
`node tool/build-native-test-app.mjs` when the app entry changes.

### Scoped contributions

A native package can also supply an independent TSX `Contribution` export.
Declare `today-cards`, `review-sections`, `account-details` or `holding-details`
(as appropriate) in its manifest. Author the component in `src/contribution.tsx`;
for a package that supplies both a page and contributions, export both from its
single `src/page.tsx` entry. The same native builder links the module and the
same SDK loader mounts the chosen export. The parent provider chooses where
contributions appear; the host resolves enabled installed packages and passes
each its own identity, approved grants and exact contribution scope.

[`supplement-tracker`](supplement-tracker/src/contribution.tsx) subscribes directly
to its own event observations using `useOwnEvents`. The native quick-log actions
continue to record its declared event kinds; the contribution updates from the
committed observations without an extension handler or serialized view.
[`typed-charts`](typed-charts/src/contribution.tsx) demonstrates native charts
and local display controls without any domain permissions. Both packages use
NWX format 2; approval is metadata-only and components execute when mounted.

Native contributions currently support local TSX state and scoped reads. Native
business commands remain attached to full-page owners; record-kind quick log
remains a host action. Other contribution locations and non-visual handlers are
still being migrated.

### Statement handlers

Non-visual packages use the same NWX format 2 compiler and installed module
loader. Declare the capability in `manifest.json` and export the corresponding
function from `src/handlers.ts`:

| Declaration | Native export |
|---|---|
| `importer` with `import-file` | `parseStatement(file: ImportFile): ImportReport` |
| `statement_enricher` with `enrich-statement` | `enrichStatement(input: EnrichmentInput): EnrichmentOutput` |

See [CCB import](ccb-import/src/handlers.ts) and
[merchant rules](merchant-rules/src/handlers.ts). These functions receive
typed data from the owner-requested workflow after permission review. The Rust
host validates input and output, and ordinary draft confirmation owns the
ledger write. Use independent test samples under `tests/` rather than packaged
preview contracts: `npm --prefix extensions run test:tooling` exercises the
compiled exports. Format 1 no longer accepts these capabilities.

## Existing handler packages during migration

The remaining API 2 handler packages still use NWX format 1. Each has three distinct parts:

```text
my-extension/
  manifest.json             # identity, version, permissions and contributions
  src/
    index.ts                # runtime entry (or index.tsx)
    tsconfig.json           # extends shared TypeScript configuration
  contracts/page.contract.ts # independently authored input/output examples
  nsh.json
  package.json
```

The manifest is the only source of the extension version. Runtime modules
belong under `src/`; contracts are checked TypeScript data bundled separately
and never linked into the runtime script. Build the portable `.nwx` installer
from these sources rather than editing generated packages.

Use the same NSH CLI pinned for the Android client (currently 0.8.0). Install
the locked, development-only tools once, from the repository root:

```sh
npm ci --prefix extensions --ignore-scripts --no-audit
npm --prefix extensions run format          # format all TS/TSX sources
npm --prefix extensions run lint            # static analysis only
npm --prefix extensions run fix             # apply safe fixes and organize imports
npm --prefix extensions run build           # type-check, bundle, regenerate installers
npm --prefix extensions run check           # CI: style, types, tooling tests and freshness
npm --prefix extensions test                # execute packaged contracts in the host
node tool/build-extensions.mjs caffeine     # rebuild just one extension
```

Biome enforces the shared format and lint rules from [`biome.json`](biome.json).
NSH's pinned TypeScript compiler checks and emits ES modules independently for
each package. The pinned esbuild linker bundles that emitted JavaScript; it
is not a second TypeScript compiler or an app runtime. A build rejects imports
outside the allowed runtime source and shared SDK. Only the bundled
`handle(request)` entry is exposed to the sandbox; its script has no module
loader or runtime dependency. Rust builds and the phone do not require
these development tools.

## Source conventions

Use `src/index.ts` or `src/index.tsx` for the exported handler. Keep the handler focused
on dispatching typed requests and delegating to the feature's logic. Use named
exports and relative imports for normal internal modules. For a larger feature,
separate data/model functions, workflows and view components where the boundaries
are meaningful; small contributions can stay in one file. Shared stateless
helpers belong in `sdk/` only when more than one feature actually uses them.
For example, Asset Overview and Asset History are separate providers, and the
subscription package separates detection, views and import-hook proposals.

Use strict TypeScript, explicit control-flow blocks and readable names. The
formatter sets two-space indentation, double quotes and a 100-column line
width; lint checks unused declarations/imports, explicit `any`, non-null
assertions, brace conventions and other recommended rules. The native TSX
vocabulary is not HTML: the browser-only button-type rule does not apply, and the classic JSX factory
import is retained with a narrowly scoped lint annotation. Use the SDK's
snake_case wire fields unchanged; do not rename serialized fields for style.
Prefer typed input/output boundaries and pure formatting/calculation helpers.
Host-owned accounting and health rules remain in Rust. Do not store business
records in extension state or reimplement native totals.

The API v2 SDK [`sdk/index.d.ts`](sdk/index.d.ts) describes the host API, views,
storage, statement readers, hooks and assistant tools. The request discriminant
chooses the operation and the `slot` chooses the view contribution. For example:

```ts
export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "today-cards") {
    throw new Error("Unsupported invocation");
  }
  return {
    views: [{ slot: request.slot, view: { type: "text", text: request.api.today } }],
  };
}
```

There are no NSH app globals, DOM, imports of host modules or Node APIs in the
extension sandbox. The phone runs the generated JavaScript with NaviWealth's
bounded QuickJS host, which filters the snapshot by grants and validates the
returned data. Install the generated file from Settings → AI & extensions →
Extensions; contract checks precede explicit permission review.

## Write installation contracts

Use a named `.contract.ts` file for related cases with the build-only
[`defineContracts`](sdk/contracts.ts) helper. Each contract has a stable,
package-wide unique ID, a type discriminator and a type-specific `case`:

```ts
import { defineContracts } from "../../sdk/contracts";

export default defineContracts([
  {
    id: "view-today-card",
    type: "view",
    case: {
      slot: "today-cards",
      inputs: { today: "2026-12-05", storage: {} },
      expected: {
        views: [{ slot: "today-cards", view: { type: "text", text: "2026-12-05" } }],
      },
    },
  },
]);
```

The types are `view`, `hook`, `tool`, `event` and
`service`. IDs start with a lowercase letter, use lowercase letters, digits
and single hyphens, and are at most 64 characters. Files are collected in
lexical order. Keep expectations independent of the runtime implementation;
do not call the handler to produce them. Include synthetic cases for declared
contributions and meaningful interaction paths. Ordinary development tests
can exercise implementation details separately; only the installation
contracts ship in the package.

The generated installer is compact UTF-8 JSON with the envelope
`{ "format": 1, "manifest": ..., "script": ..., "contracts": [...] }`.
`format` versions the installer structure independently of `manifest.api`
(currently `"2"`) and the extension's own `manifest.version`. It contains one
linked JavaScript script, no TypeScript sources or development dependencies.
The installer is limited to 256 KiB, of which the script may use at most
128 KiB; the existing per-contribution contract limits also apply. The host
executes the contracts in its bounded sandbox using only packaged synthetic
inputs and checks exact typed results before installation and activation.

## Author views with TSX

A TSX package uses `src/index.tsx` and the shared
[`tsconfig.jsx.json`](tsconfig.jsx.json). See the working
[`health-overview`](health-overview/src/index.tsx) package for its `nsh.json` and
`src/tsconfig.json`. The TSX compiler uses the local [`NaviUI.h`](sdk/ui.ts)
factory rather than React or NSH app elements. All existing view types are
intrinsics with the same properties as their JSON nodes:

```tsx
// biome-ignore lint/correctness/noUnusedImports: NSH classic JSX uses NaviUI.h
import * as NaviUI from "../../sdk/ui";

export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  return {
    views: [{
      slot: request.slot,
      view: (
        <page title="Today">
          <section>
            <figure label="Local date" value={request.api.today} scale="lead" />
          </section>
        </page>
      ),
    }],
  };
}
```

Use one `page` root for a full feature: its title, subtitle and up to four
accessible toolbar actions replace the shell's generic title. Compose flat
`section` groups and equal-width `row` columns; reserve `surface` for a distinct
material group and `card` for contributions. `figure` supports display, lead
and tile hierarchy; `action-row`, `action-button` and `segments` use native
interaction and accessibility. A `timeline` contains `timeline-day` groups
with the canonical ISO `day`, optional `caption`, and individually bounded
`facts` that wrap without losing exact values. Set `full_width` on a timeline
at the page gutter to extend day bands to both edges. The renderer localizes
dates, pins headers and connects consecutive action rows along a time rail;
supply stable record keys and times instead of decorative row icons. `ribbon`
expresses proportional breakdowns. The renderer owns spacing, type sizes,
large-text reflow and touch targets. All actions use the same checked owner
lease as a normal button; no custom callbacks or layout coordinates.

Containers accept nested nodes, arrays and conditional children; leaf
nodes take their declared properties directly. Function components return the
same view type and can be composed inside JSX. This is only compile-time
syntax and a JSON factory: the host still validates every returned node and
renders it with its native components. The build links the imported factory
with the author modules into one ordinary script exposing only `handle`.

## Interactive views and host requests

Buttons carry an action identity and optional JSON payload instead of a
JavaScript callback. The host accepts taps only for the current mounted view
and supplies that exact payload to the same entry as an `api.event` of type
`action`. An initial render receives `null`. Return one
`effect` to request a host operation, for example an exact ledger aggregate:

```ts
export function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page") {
    throw new Error("Unsupported invocation");
  }
  const { api, slot } = request;
  if (!api.can("read-finance")) {
    return {};
  }
  if (api.event?.type === "query-result" && api.event.query === "spending") {
    const summary = api.event.value;
    return {
      views: [{
        slot,
        view: {
          type: "metric",
          value: `${summary.total_minor} fen`,
          caption: `${summary.from} – ${summary.to}`,
        },
      }],
    };
  }
  return {
    effect: {
      type: "query",
      id: "today",
      query: { type: "spending", from: api.today, to: api.today },
    },
  };
}
```

Declare `extension-page`, `read-finance`, and a `transactions_days` bound in the
manifest. The `query-result` event is discriminated by `query`, so the SDK
infers the reply type without casts. The response is CNY spending with date
bounds and exact minor-unit strings; refunds can reduce the total. The full
category count accompanies up to 64 largest categories. Contract samples can supply an `event`
so installation validates initial renders, user actions and query-result
renders without accessing live data. `budget-spending` shows a complete flow,
including a `command` effect of type `propose-records` that requires the
`propose-records` grant and `draft_kinds: ["budget"]`, an accepted button tap
and the existing confirmation screen before any budget changes.
It also declares `page_tab: "review"`; the owner may select it as the provider
of the Review tab.

### Keep workflow state scoped to a view

A Settings or full-page view receives `api.state`, initially empty. An output
may replace it with up to 16 KiB of JSON state; a query can stage that state
until its final response is accepted. Unlike `storage`, state belongs to the
current mount and is not backed up. Do not return a state update with a
command. A control with `binding: "state"` edits the same scoped value through
the native host; omitting the binding still edits durable storage. This keeps
an in-progress form separate from settings and business records.

`budget-spending` and `health-overview` use state for their chosen period and
unconfirmed form values. `caffeine` continues to use storage for its personal
estimate and limit settings.

### Open feature pages

Declare a feature route and its exact parameter types in the manifest:

```json
"routes": [ { "id": "observation", "title": "当日健康记录", "params": { "day": "day" } } ]
```

The accepted button can request an `open-page` command with a declared route
and its parameters, e.g. `{"type":"open-page","route":"observation","params":{"day":"2026-12-05"}}`.
The same `handle` renders the `extension-page` slot with
`api.scope.type === "feature"`, its route identity and validated parameters.
The destination has its own transient state and can issue its own queries.
`health-overview` opens the latest recorded weight or meal day this way.

### Keep typed private records

Declare `private_data` for an extension's own structured records. These
records belong only to that extension's namespace; no business database
handle or additional user-data grant is exposed. A schema declares a version,
field types and indexes. For example, a daily checklist can declare:

```json
"private_data": {
  "version": 1,
  "tables": [{
    "name": "tasks",
    "fields": [
      { "name": "day", "type": "day" },
      { "name": "title", "type": "text" },
      { "name": "done", "type": "boolean" }
    ],
    "indexes": [{ "name": "by-day", "fields": ["day", "done"] }]
  }]
}
```

The field vocabulary is text, safe integer, boolean, civil day and exact
string decimal (`decimal`, up to 38 digits with at most 18 fractional digits).
An optional field may be absent or null; required fields must have values.
Table, field and index names use lowercase letters, digits and hyphens
(up to 40 characters); row IDs are nonempty, trimmed text up to 180 UTF-8 bytes.
Use a `private-rows` query to read a bounded page of one table. Equality filters match a contiguous prefix of the selected
index, and a query with no index uses an empty equality map. This example
selects today's incomplete tasks:

```ts
return { effect: { type: "query", id: "tasks", query: {
  type: "private-rows", table: "tasks", index: "by-day",
  equals: { day: api.today, done: false },
  page: { offset: 0, limit: 8 }, descending: false,
} } };
```

Results include the full matching count and the requested page. The host
sorts by all index fields, then by row identity; `descending` reverses that
order. Optional missing and null values compare equal. Indexes are logical
query contracts over a bounded namespace snapshot. Create, replace or delete
rows only in a `private-transaction` command triggered by an accepted owner button. For example:

```ts
return { effect: { type: "command", command: {
  type: "private-transaction", operations: [
    { type: "insert", table: "tasks", row: {
      id: `${api.today}:read`, values: { day: api.today, title: "Read", done: false },
    } },
  ],
} } };
```

The entire batch (up to 32 operations) commits or fails together. An insert
requires an unused identity; an update replaces the complete existing row,
not an upsert, and a delete requires a current row. The total private
namespace is bounded by 2,048 rows and 1 MiB, with each row at most 3 KiB.
Text fields are limited to 256 characters.

A later private schema version declares migrations from supported prior
versions. For an added field, the new table definition owns its type and the
migration names the field and supplies the initial value. For example, a
version adding the `done` field can include:

```json
"migrations": [{ "from": 1, "steps": [
  { "type": "add-field", "table": "tasks", "field": "done", "value": false }
] }]
```

The `daily-checklist` installable extension demonstrates indexed date and
status filtering, pagination and exact row lookup. It stores one named task
per day in its typed table; completing, renaming and deleting tasks use owner
buttons. Renaming atomically replaces the same day's title-derived row key,
so a conflicting name cannot lose the old task. It keeps form text and page
selection in transient state and never writes core records.

### Observe foreground activity

An extension can declare exact `subscriptions` with the separate,
default-off `observe-events` permission. Supported notifications are
`app-foreground`, `page-opened`, `record-confirmed`, `import-committed`,
`holding-updated` and `period-closed`. These are foreground metadata only:
page names, record kinds and counts, holding action, or closed period dates.
They do not include record contents, credentials, or other extensions' data.

The `foreground-event` request contains `event.id`, its civil `day` and a
payload discriminated by `type`. It does not contain an API or storage
snapshot. Return inert suggestions, not effects or state. For example, an
extension with a declared `activity` private table could propose a receipt:

```ts
if (request.type === "foreground-event") {
  const { event } = request;
  if (event.payload.type === "import-committed") {
    return { suggestions: [{
      key: `save-${event.id}`,
      title: "Save import activity",
      subtitle: `${event.payload.count} imported records`,
      operations: [{ type: "insert", table: "activity", row: {
        id: event.id,
        values: { day: event.day, kind: "import-committed", count: event.payload.count, kinds: null },
      } }],
    }] };
  }
}
```

The host shows a current receipt-bound suggestion. Operations, if any, are
only applied when the owner reviews and confirms them; stale receipts are
not executed. The callback itself cannot write tables or make queries.
Declare a named `event` contract for every subscribed type; its `case.event` and
expected suggestions are ordinary JSON, checked before installation. Nothing
is replayed on restart or restore.

`activity-journal` is an installable example observing only native record
confirmations and statement commits. Its suggestions let the owner save
activity dates, types and counts in a private table. The page shows indexed
history and allows confirmed deletion of summaries. Revoking observation
stops future notifications without hiding already saved private data.

### Compose read-only extension services

An extension can declare a versioned read-only service that another owner-
authorized extension calls. For example, `daily-checklist` publishes a count
of matching tasks for a given date and completion status. Its declared
`services` entry is:

```json
{
  "id": "daily-status",
  "version": "1.0.0",
  "label": "每日事项数量",
  "input": [
    { "name": "day", "type": "day" },
    { "name": "done", "type": "boolean" }
  ],
  "output": [{ "name": "count", "type": "integer" }],
  "source": {
    "table": "tasks", "index": "by-day",
    "bind": { "day": "day", "done": "done" },
    "fields": ["done"], "limit": 1, "descending": false,
    "day_field": "day"
  }
}
```

Input and output use the same scalar field types as private table schemas;
each object is limited to 16 fields and 4 KiB.
The optional source selects **only** a declared table and field projection
with typed index filters, at most 16 rows and a complete matching count.
The service handler receives the projected field maps, not row IDs or the
provider's other data. A pure calculation omits `source`. A dated source
requires a `day_field` bound to a required day input; service calls from the
Review scope cannot request dates outside the selected period.

The unified dispatcher processes a separate `service` invocation with no
view API, storage, queries, commands or other side effects. For a counting
service, use the complete matching count rather than the number of projected
rows:

```ts
if (request.type === "service" && request.id === "daily-status" &&
    request.version === "1.0.0" && request.source !== null) {
  return { count: request.source.total };
}
```

Declare `publish-services` on the provider. A consumer declares the named
provider and the **full exact service contract** in `dependencies[].services`.
Both publication and the specific consumer/provider access grant default off;
revoking either or changing the exact contract/version suspends the calls.
A service-enabled provider upgrade need not change its private schema.

From a view, the consumer issues a `service-call` query:

```ts
return { effect: { type: "query", id: "pending", query: {
  type: "service-call", provider: "daily-checklist",
  service: "daily-status", version: "1.0.0",
  input: { day: api.today, done: false },
} } };
```

The `service-call` query result echoes provider, service, version and input
with the validated output under `value`. Declare a named `service` contract for
each published service. Its `case` contains the service `id`, `version`, `input`,
optional `source` and `expected` output. The outer contract ID identifies the
test case. The generated installer checks these before use.

Install `daily-checklist` and `checklist-review` to try a composed feature.
On the checklist detail, grant publication; on the progress detail, grant
access to the checklist. Add or complete a daily task, then open the progress
page. Its two queries obtain the exact pending and completed counts for the
selected date; the task title stays entirely within the checklist package.
The progress page stages the first count for its second query, retains only
the selected date after rendering, and requests current counts each time it
opens. Private checklist rows stay available to their owner even if service publication is revoked.

### Request a model result with owner consent

For a feature that needs AI processing, declare a bounded `model_tasks`
entry and request the separate, default-off `model-tasks` grant. A task has
an ID and label, its instructions, exact scalar input and output fields and
an output token budget (64–2,000). Text fields may declare `max_chars`
(1–2,000, default 256); day, boolean, integer and exact decimal fields use
their ordinary scalar types. For example:

```json
"model_tasks": [{
  "id": "reflect", "label": "Review note suggestion",
  "instructions": "Summarize the supplied reflection and suggest one action.",
  "input": [{ "name": "text", "type": "text", "max_chars": 160 }],
  "output": [
    { "name": "summary", "type": "text", "max_chars": 90 },
    { "name": "next-action", "type": "text", "max_chars": 60 }
  ],
  "max_output_tokens": 320
}]
```

Only a direct owner button action may request a declared task. Return the
model effect alone, supplying exactly the intended input fields:

```ts
return { effect: { type: "model", id: "reflection", task: "reflect", input: {
  text: ownerText,
} } };
```

The native consent sheet discloses the actual input, task and configured
model. The call uses the owner's selected model configuration; extensions
cannot read credentials or set an endpoint. Cancelling the consent sheet
sends nothing; a running request may be stopped. The extension receives
only the validated structured output in an interaction:

```ts
if (api.event?.type === "model-result" &&
    api.event.id === "reflection" && api.event.task === "reflect") {
  const summary = api.event.value.summary;
  if (typeof summary === "string") {
    return { views: [{ slot, view: { type: "text", text: summary } }] };
  }
}
```

A model-result interaction may return only views and transient state. It
cannot propose a record, issue another effect, publish a fact or write
storage automatically. Include both an owner-action sample returning the
model effect and a synthetic model-result sample for every declared task.
Installation checks these contracts without calling a model.

`review-note-ai` is an installable example. Enter a short reflection, save
that local form input and tap **生成复盘建议**. Review the model request before
sending. The result is a title, summary and next action displayed as an AI
suggestion; changing the original text clears the associated suggestion.
A separate `propose-records` grant for `note` enables **预览复盘笔记草稿**.
Only an explicit second owner action opens the ordinary review editor, where
you can edit, confirm or discard the suggested note. The extension does not
store the original reflection or AI output in persistent extension data. The
native assistant history retains the checked result and exact sent fields as
a readable receipt, without replaying the task.

### Read a text file that the owner chooses

An extension can declare up to four `file_tasks` and request the separate,
default-off `file-tasks` grant. A task has a stable ID and label, an exact
list of supported extensions (`txt`, `md`, `csv`, `tsv`, `json`) and a byte
limit from 1 to 65,536. For example, a small personal note reader declares:

```json
"file_tasks": [{
  "id": "read-note", "label": "Choose review note text",
  "extensions": ["txt", "md"], "max_bytes": 8192
}]
```

Only an accepted owner button can request a file task. Return a file effect
alone; the extension cannot specify a path or open a file itself:

```ts
return { effect: { type: "file", id: "note-file", task: "read-note" } };
```

The native disclosure sheet shows the task, permitted extensions and byte
limit. The owner's **Choose file** action opens the single-file system
picker. Cancelling sends no file to the extension. The host rejects an
unsupported suffix, oversized content or invalid UTF-8; the result contains
only a validated basename and the selected text, never its path or MIME
information.

```ts
if (api.event?.type === "file-result" &&
    api.event.id === "note-file" && api.event.task === "read-note") {
  const { name, text } = api.event.file;
  return { views: [{ slot, view: { type: "text", text: name } }],
    state: { name, preview: [...text].slice(0, 140).join("") } };
}
```

A file-result interaction can return views and transient state only. It
cannot write storage or core data, issue another effect, publish a fact or
call a model automatically. Include an owner-action sample returning the
file effect and a synthetic file-result sample with the same ID and task
for every declaration; sample checks never open the system picker.

`file-note-import` is an installable example. It previews a TXT or Markdown
file of up to 8 KiB, and accepts only a nonempty single-line note of at most
280 characters without leading or trailing whitespace. An invalid note
gets a specific explanation and no draft button. The preview may be shorter
than the original, but a valid draft uses the full unchanged text. With the
separate `propose-records` grant for `note`, tap **预览原文笔记草稿** to open
the ordinary native editor and explicitly confirm the draft. A later file
selection replaces the preview; no file content is stored persistently by
the extension.

### Search a public source with owner consent

For a feature that benefits from public references, declare up to four
`source_tasks` and the separate, default-off `source-tasks` permission.
The supported source is `public-search`. For example:

```json
"source_tasks": [{
  "id": "lookup", "label": "Look up public references",
  "source": "public-search"
}]
```

Only a direct owner action may request a declared task. Return the source
effect alone, with a nonempty trimmed query of at most 160 characters and
no control characters:

```ts
return { effect: { type: "source", id: "public-search", task: "lookup",
  input: { query: ownerInput.trim() } } };
```

The native request sheet discloses the exact query and fixed provider
before sending. The owner must have configured the app's public search
key and approve each request. Extensions cannot read the key, choose
an endpoint, provide headers or fetch an arbitrary URL. Cancellation
before approval sends nothing; a running lookup may be stopped.

A checked `source-result` interaction carries the exact query, a bounded
list of up to five `{title,url,snippet}` results and a `truncated` flag.
Titles and snippets are at most 160 characters, URLs at most 2,048 bytes.
These are untrusted public leads, not verified facts or downloaded pages.
The callback may return only views and transient state; it cannot chain
another effect, publication or write. Include an owner-action sample and
a synthetic result with the same ID, task and query for each declaration.
Sample checking makes no real network request.

`public-reference-search` is an installable example. Enter and save a
keyword phrase, tap **查阅公开资料** and approve the native request. The page
shows the returned lead titles, snippets and source addresses without
making them clickable. Long addresses are explicitly identified as a
140-character preview. Editing the keyword clears the previous result;
there is no persistent extension cache or automatic requery.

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
return { effect: { type: "query", id: "review", query: {
  type: "review-summary", selection: { period: "week", back: 1, currency: "CNY" },
} } };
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
its end date. The monthly CNY budget compares exact minor units using BigInt.
Only the chart geometry is normalized, and the `progress` node accepts an
exact display string and an optional pacing marker. For example, an
overspent budget displays its true percentage while the bar fills to its end:

```tsx
<progress label="Budget used" value={10001} max={10000} over={true}
  display="123%" marker={{ value: 1600, label: "Day 5 of 31" }} />
```

`value: 10001` is the bounded over-budget indicator, not the raw money or
actual ratio; the host validates that `over` agrees with `value > max`.
The marker value shares the normalized scale and stays within `0..max`.

Body renders a month calendar with null observation gaps and weight marks.
Calendar `day_actions` bind an owner tap on an exact day;
`marks` and `mark_label` describe a second observation type. Events display
one selected event's daily chart at a time.

To render all financial categories or exact attribution details, declare
`finance_details: true` under `inputs.review` and obtain the expanded
`read-review` consent. Adding the flag in a package update does not silently
retain an older summary-only grant. Use a separate page for each detail kind:

```ts
return { effect: { type: "query", id: "finance-detail", query: {
  type: "review-finance-detail", selection: currentSelection,
  kind: "spending-categories", page: { offset: 0, limit: 8 },
} } };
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
return { effect: { type: "command", command: {
  type: "open-review-finance", selection: currentSelection,
  target: { type: "holding", id: selectedHoldingId },
} } };
```

For the advanced Body page and its independently mounted `body-trends`
feature, declare `health_details: true` and obtain the expanded `read-review`
consent. `review-body-detail` requests the same selected period plus a 30- or
90-day trailing trend window ending on the actual selected period end:

```ts
return { effect: { type: "query", id: "body-detail", query: {
  type: "review-body-detail", selection: currentSelection, days: 90,
} } };
```

This result includes actual logged-day nutrition and Garmin averages with
per-metric measurement counts, current/prior sync coverage, native status,
raw weights and rolling seven-day trend points, weight goal and trend
comparison, plus dated body-fat estimates grouped by algorithm. A latest
reading can precede the shorter window; absent data remains null.
`review-overview` renders one selected series at a time. On a `sparkline`,
`inspect: true` enables the expandable native inspection chart, `reference`
adds a labelled goal line and `connect_observed: true` connects raw measured
points without inventing intermediate observations. Rolling trend gaps are
left disconnected, and body-fat algorithms never share a curve.

```tsx
<sparkline label="Measured body weight" unit="kg" points={observations}
  inspect={true} connect_observed={true}
  reference={{ value: 68, label: "Weight goal" }} />
```

Native `open-review-body` targets are `calorie-goal`, `body-profile`,
`garmin-settings`, `sync-garmin`, and `weight-day` with an exact measured
civil day. Reading a summary never starts Garmin transport; only the
owner's Sync or Retry action requests the exact current and full previous
period while connected and within the supported range. Syncing states and
failures remain visible, as do retained observations after disconnection.

For the Events page, declare `event_details: true`. The independently
mounted `event_associations: true` scope also requires both Health and Events
sections; it authorizes only a selected-period aggregate sleep comparison.
Adding either flag requires expanded `read-review` consent. Use the typed
`review-event-detail` query to page all visible kinds, select a specific kind's
original records (all days or an exact civil day), or compare measured sleep:

```ts
return { effect: { type: "query", id: "event-detail", query: {
  type: "review-event-detail", selection: currentSelection,
  detail: { type: "records", event: { owner: "events", kind: "coffee" },
    day: null, page: { offset: 0, limit: 8 } },
} } };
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

A granted Review page can also place a native foreign contribution mount:

```tsx
<review-contributions selection={currentSelection} />
```

The host mounts enabled extensions' own `review-sections` at that exact
selection, with their own independent grants, without disclosing their
views or outputs to the parent extension script. Only one mount is permitted
in a combined output.

For Notes, `review-summary.notes` contains the complete selected period,
one original note per day (up to 31). Keep its exact text; split across
160-character text nodes as needed, and page longer lists locally. Use
`open-review-note` with the selection and the actual day within that period
to open the native note editor. A state-bound date control can select an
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
characters, so use multiple view text nodes for longer content.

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
return { effect: { type: "query", id: "portfolio", query: {
  type: "portfolio",
  accounts: { offset: accountOffset, limit: 8 },
  holdings: { offset: holdingOffset, limit: 8 },
  debts: { offset: debtOffset, limit: 8 },
} } };
```

Unknown balances and unavailable group totals remain null rather than zero.
Each group discloses missing conversion currencies; quoted holdings retain
exact native unrealized gain, and cost-based positions do not contribute an
invented gain. The aggregate gain reports the known CNY portion and how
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
return { effect: { type: "query", id: "allocation", query: {
  type: "portfolio-allocation", dimension: "type", key: "holdings",
  page: { offset: 0, limit: 8 },
} } };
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
Those commands require `read-portfolio` and a direct owner button tap.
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
return { effect: { type: "query", id: "account", query: {
  type: "account-detail", id: accountId,
  transactions: { offset: transactionOffset, limit: 8 },
  checks: { offset: checkOffset, limit: 8 },
} } };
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
One `{type:"account-contributions"}` node mounts the independent native
AccountDetails providers against the exact account; their contents never
return to the parent script. A read-only account contribution can use
`account-detail` with its own approved grants in its exact account scope.

### Holding detail and sparse price observations

The same Assets provider can declare `read-holding-details` (independent
approval alongside `read-portfolio`) and the semantic
`{ "kind": "holding-detail", "route": "holding" }` entry with a single
text `id` parameter. Native holding links, including the closed-position
list, resolve the authorized provider or show the provider recovery surface.

```ts
return { effect: { type: "query", id: "holding", query: {
  type: "holding-detail", id: securityId, period: "year",
  trades: { offset: tradeOffset, limit: 5 },
  prices: { offset: priceOffset, limit: 8 },
} } };
```

The fixed period is `week`, `month`, `quarter`, `year-to-date`, `year` or
`all`. The native response preserves exact quantity and scaled unit price,
cost, value, gain/return, realized proceeds and dividends, closed date,
listing identity, latest quote source and observation time, and the
selected period bounds. Trade history and price observations are independent
complete pages. The trend is at most 90 actual observations, in date order;
for a longer series it is a deterministic sample of the selected range.
Use `sparse:true` with `inspect:true` and `connect_observed:true` on a
sparkline for strictly increasing observed dates; it uses the native date
axis, not equal spacing or filled gaps. Show the sample status and full
paged amounts.

`holding-action` with the selected security ID supports native
`record`, `edit-holding`, `update-price`, `bind-listing`, `price-history`,
exact `open-trade` (trade ID and date), and
`refresh-prices` for a selected supported period. The owner tap is
required to initiate the native price refresh; a query never fetches.
Trade edit, deletion, Undo, manual quote and binding confirmation stay
native. The `holding-contributions` node mounts independently authorized
HoldingDetails providers for the exact security, without sharing their
data with the parent script.

The generic `portfolio-history` query independently uses the separate
default-off `read-portfolio-history` grant and an inclusive
`inputs.portfolio_history_days` bound. Each request covers at most 90 days,
with explicit complete, missing-FX and unavailable statuses. Values are
estimated historical valuations, not recorded net value snapshots. The
extension preserves exact decimal strings for display, only plots safe
numeric chart geometry, and keeps out-of-scope or unavailable values as gaps.
Page offsets and period choices are view state; no asset or history data is
stored by the package.

### Complete estimated asset history and archived objects

`asset-history` is the bundled default for the separately selectable feature, with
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
`{type:"valuation-action",target:{type:"edit-rate",currency:"USD",day:api.today}}`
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

The bundled `recorded-net-worth` package is the default for this independent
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
return { effect: { type: "query", id: "records", query: {
  type: "records", from, to,
  kinds: ["transaction", "meal", "weight"],
  search: searchText || null,
  page: { offset: 0, limit: 8 },
} } };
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
Records tab. Additional utility targets open native assistant entry,
statement import, and Garmin settings. The host supplies exact Garmin
coverage/progress/failure and optional earlier ranges in the day index;
`sync-garmin` requires a current owner action with a supported range of
at most 90 days. Browsing the timeline or calendar does not initiate sync.

Use a separate `pending-drafts` query to show pending drafts independently
of timeline dates, filters and pagination. It exposes only metadata such
as status and record count, never raw input or a conversation transcript.
Keep the pending projection only in staged query state for the combined
render, then remove it before accepting the terminal view. This avoids
duplicating pending drafts in saved-record totals.

To open, edit, delete or review a record, an accepted owner tap returns a
`record-action` command with the same `RecordRef` and an allowed action:

```ts
return { effect: { type: "command", command: {
  type: "record-action", record: selectedRecord, action: "edit",
} } };
```

The host revalidates the exact current record and its actions and opens the
ordinary native confirmation/review flow. Date selection, kind filter, search
and pagination use transient view state; no timeline data is persisted.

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
`log-weight`, `garmin`, `sync-garmin`, `garmin-settings`, `review`,
`settings` and `scale`. No command supplies credentials, a record value
or an arbitrary date. Logging weight opens an unsent conversation.

An accepted extension page may include one `{type:"today-contributions"}`
node to mount other providers' Today cards and suggestions, and native
event quick-log controls using their own grants and action leases. The parent
does not receive their data. The native shell retains foreground confirmations.

`today-overview.nwx` supplies the bundled default Today provider; both read
grants are approved on the fresh bundled install. Owner-installed alternatives
require their own grants.

`health-overview` is an installable full-page extension. It declares the
31-day `read-health-series` scope (nutrition and weight) and requests an
inclusive seven- or thirty-day `health` query. It renders measured days only,
with explicit gaps in the trend. It declares `draft_kinds: ["weight"]` and
can propose a real owner-entered weight through the same command registry:

```ts
return { effect: { type: "command", command: {
  type: "propose-records",
  records: [{ kind: "weight", day: api.today, weight_kg: measuredKg }],
} } };
```

In a draft, money amounts are exact major-currency decimal strings, not the
queries' minor-unit strings; weights are measured kilograms. All draft kinds
use the ordinary capture editor and never commit without confirmation.

| Source package | Example |
|---|---|
| `activity-journal` | Installable foreground metadata observer with reviewed receipt summaries in private tables |
| `valuation-maintenance` | Default bundled feature provider: prices/rates, source versions and audit archive |
| `recorded-net-worth` | Default bundled feature provider: historical snapshot archive, immutable detail and missing-FX gaps |
| `asset-overview` | Default Assets provider: paginated portfolio, object details, archived accounts and closed holdings |
| `asset-history` | Default bundled feature provider: full estimated asset history, exact comparisons and attribution |
| `budget-spending` | Built-in spending page, live ledger query and budget proposal; optional Review tab provider |
| `caffeine` | Coffee event estimate, private settings, assistant tool |
| `ccb-import` | Exact CCB CSV statement reader |
| `checklist-review` | Installable daily progress page reading only the granted checklist count service |
| `daily-checklist` | Installable daily checklist with typed private tables, atomic owner CRUD and a read-only count service |
| `subs` | Built-in subscription tracker, settings, post-import account-change proposal |
| `events` | Built-in declarative event kinds and owner-authorized review (no executable script) |
| `file-note-import` | Installable owner-picked text-file preview and unchanged, independently confirmed note draft |
| `health-overview` | Installable health observation and owner-confirmed weight draft |
| `merchant-rules` | Selected statement-row enrichment with an explicit merchant rule |
| `public-reference-search` | Installable owner-consented public search and bounded inert reference leads |
| `today-overview` | Default bundled Today provider, daily summaries, pending confirmation, device workflows and scoped timeline |
| `records-overview` | Default bundled Records provider with date/kind/search filters, exact detail and native actions |
| `review-note-ai` | Installable consented model task and optional owner-confirmed review note draft |
| `review-overview` | Default bundled Review provider, exact period summaries and native drill-down workflows |
| `scoped-analysis` | Scoped Review, holding and saved-record snapshot views |
| `supplement-tracker` | Event kinds and daily progress, also used by the assistant proposal preview |
| `typed-charts` | Synthetic views demonstrating the native chart vocabulary |

Generated installers live in [`crates/navi-extensions/examples/`](../crates/navi-extensions/examples/).
Do not edit them by hand. Commit source and generated installers together so
Rust builds and installs need no TypeScript toolchain. See the
[example guide](../crates/navi-extensions/examples/README.md) for the installable
samples and `cargo test --manifest-path crates/navi-extensions/Cargo.toml --locked`
for the real sandbox and output-contract checks.
