# NaviWealth extension development

Extensions are independent TypeScript packages. The
[Extension-first Architecture](../docs/architecture/extension-first.md) defines
the target platform and feature ownership; this guide covers the SDK that is
implemented today. Write `index.ts` or `index.tsx`, declare the
identity, permissions, contributions and sample cases in `extension.json`, and
build the portable `.nwx` installer. The sample inputs and expected outputs are
ordinary JSON data, not strings embedded in source code.

Use the same NSH CLI pinned for the Android client (currently 0.8.0). From the
repository root:

```sh
node tool/build-extensions.mjs caffeine       # compile and package one extension
node tool/build-extensions.mjs                # compile every source package
node tool/build-extensions.mjs --check        # CI: type check and detect stale installers
```

From an individual package, `nsh check` reports TypeScript errors. The build
uses `nsh check -- --noEmit false` to emit sandbox-compatible JavaScript; no
additional TypeScript compiler, bundler or `npm install` is required. The API
v2 SDK [`sdk/index.d.ts`](sdk/index.d.ts) describes the host API, views, storage,
statement readers, hooks and assistant tools. Every executable script exposes
one global `handle(request)` function; the request discriminant chooses the
operation and the `slot` chooses the view contribution. For example:

```ts
function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "today-cards")
    throw new Error("Unsupported invocation");
  return {
    views: [{ slot: request.slot, view: { type: "text", text: request.api.today } }],
  };
}
```

Use a single global script per executable package. NSH's normal app bundler
adds its application runtime and bytecode, which a NaviWealth extension does
not use. There are no NSH app globals, DOM, imports of host modules or Node
APIs in the extension sandbox. The phone runs the generated JavaScript with
NaviWealth's bounded QuickJS host, which filters the snapshot by grants and
validates the returned data. Install the generated file from Settings →
AI & extensions → Extensions; sample checks precede explicit permission review.

## Author views with TSX

A TSX package uses `index.tsx` and the shared
[`tsconfig.jsx.json`](tsconfig.jsx.json). See the working
[`health-overview`](health-overview/index.tsx) package for its `nsh.json` and
`tsconfig.json`. The TSX compiler uses the local [`NaviUI.h`](sdk/ui.ts)
factory rather than React or NSH app elements. All existing view types are
intrinsics with the same properties as their JSON nodes:

```tsx
function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page")
    throw new Error("Unsupported invocation");
  return { views: [{ slot: request.slot, view: <card title="Today">
    <metric value={request.api.today} />
    <text text="Rendered using the native view vocabulary." />
  </card> }] };
}
```

Cards and stacks accept nested nodes, arrays and conditional children; leaf
nodes take their declared properties directly. Function components return the
same view type and can be composed inside JSX. This is only compile-time
syntax and a JSON factory: the host still validates every returned node and
renders it with its native components. The build encloses the compiled
factory and author code in one ordinary script exposing only `handle`.

## Interactive views and host requests

Buttons carry an action identity and optional JSON payload instead of a
JavaScript callback. The host accepts taps only for the current mounted view
and supplies that exact payload to the same entry as an `api.event` of type
`action`. An initial render receives `null`. Return one
`effect` to request a host operation, for example an exact ledger aggregate:

```ts
function handle(request: NaviExtension.Invocation): NaviExtension.InvocationResult {
  if (request.type !== "view" || request.slot !== "extension-page")
    throw new Error("Unsupported invocation");
  const api = request.api;
  if (!api.can("read-finance")) return {};
  if (api.event?.type === "query-result" && api.event.query === "spending") {
    const summary = api.event.value as NaviExtension.SpendingSummary;
    return { views: [{ slot: "extension-page", view: {
      type: "metric", value: `${summary.total_minor} fen`,
      caption: `${summary.from} – ${summary.to}`,
    } }] };
  }
  return { effect: {
    type: "query", id: "today",
    query: { type: "spending", from: api.today, to: api.today },
  } };
}
```

Declare `extension-page`, `read-finance`, and a `transactions_days` bound in the
manifest. The response is CNY spending with date bounds and exact minor-unit
strings; refunds can reduce the total. The full category count accompanies up
to 64 largest categories. Contract samples can supply an `event`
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

### Host query and command examples

`asset-overview` requests the current `portfolio` under the `read-portfolio`
grant. Pass two independent page requests, each with an offset and a limit
from 1 to 16. The host returns both pages and their complete counts, plus the
complete CNY totals (not a subtotal of the displayed rows):

```ts
return { effect: { type: "query", id: "portfolio", query: {
  type: "portfolio",
  accounts: { offset: accountOffset, limit: 8 },
  holdings: { offset: holdingOffset, limit: 8 },
} } };
```

Each page includes dated quote, FX and account-check provenance. Unknown
balances remain null rather than zero. The account and holding buttons carry
an exact host-bound object identity; `open-account` and `open-holding` open
the native details. `open-asset-tool` can open statement import, archived
accounts, closed holdings, prices and rates, native asset history, or net
value snapshots. Those commands require `read-portfolio` and a direct owner
button tap. The extension can provide the Assets tab itself.

The `history` feature route independently requests `portfolio-history` with
the separate default-off `read-portfolio-history` grant and an inclusive
`inputs.portfolio_history_days` bound. Each request covers at most 90 days,
with explicit complete, missing-FX and unavailable statuses. Values are
estimated historical valuations, not recorded net value snapshots. The
extension preserves exact decimal strings for display, only plots safe
numeric chart geometry, and keeps out-of-scope or unavailable values as gaps.
Page offsets and period choices are view state; no asset or history data is
stored by the package.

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
| `asset-overview` | Built-in paginated portfolio, estimated history and native maintenance; optional Assets tab provider |
| `budget-spending` | Built-in spending page, live ledger query and budget proposal; optional Review tab provider |
| `caffeine` | Coffee event estimate, private settings, assistant tool |
| `ccb-import` | Exact CCB CSV statement reader |
| `subs` | Built-in subscription tracker, settings, post-import account-change proposal |
| `events` | Built-in declarative event kinds and owner-authorized review (no executable script) |
| `health-overview` | Installable health observation and owner-confirmed weight draft |
| `merchant-rules` | Selected statement-row enrichment with an explicit merchant rule |
| `scoped-analysis` | Scoped Review, holding and saved-record snapshot views |
| `supplement-tracker` | Event kinds and daily progress, also used by the assistant proposal preview |
| `typed-charts` | Synthetic views demonstrating the native chart vocabulary |

Generated installers live in [`crates/navi-extensions/examples/`](../crates/navi-extensions/examples/).
Do not edit them by hand. Commit source and generated installers together so
Rust builds and installs need no TypeScript toolchain. See the
[example guide](../crates/navi-extensions/examples/README.md) for the installable
samples and `cargo test --manifest-path crates/navi-extensions/Cargo.toml --locked`
for the real sandbox and output-contract checks.
