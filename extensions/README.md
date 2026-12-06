# NaviWealth extension development

Extensions are independent TypeScript packages. The
[Extension-first Architecture](../docs/architecture/extension-first.md) defines
the target platform and feature ownership; this guide covers the SDK that is
implemented today. Edit `index.ts`, declare the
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
statement readers, hooks and assistant tools. A script exposes only the entry
functions it declares. For example:

```ts
function today(api: NaviExtension.API): NaviExtension.Output {
  return {
    views: [{ slot: "today-cards", view: { type: "text", text: api.today } }],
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

## Interactive views and host requests

Buttons carry an action identity and optional JSON payload instead of a
JavaScript callback. The host accepts taps only for the current mounted view
and supplies that exact payload to the same entry as an `api.event` of type
`action`. An initial render receives `null`. Return one
`effect` to request a host operation, for example an exact ledger aggregate:

```ts
function page(api: NaviExtension.API): NaviExtension.Output {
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
including a `command` effect of type `budget` that requires the separate
`propose-budget` grant, an accepted button tap and the existing confirmation
screen before any budget changes.
It also declares `page_tab: "review"`; the owner may select it as the provider
of the Review tab.

`asset-overview` uses the same query/command bus: it requests a `portfolio`
query under the separate `read-portfolio` grant, and its account and holding
buttons include a host-bound object identity. An accepted tap can issue an
`open-account` or `open-holding` command to the ordinary native details. It
never keeps a copy of portfolio data in storage and can provide the Assets tab.

| Source package | Example |
|---|---|
| `asset-overview` | Built-in portfolio page, asset/holding detail actions; optional Assets tab provider |
| `budget-spending` | Built-in spending page, live ledger query and budget proposal; optional Review tab provider |
| `caffeine` | Coffee event estimate, private settings, assistant tool |
| `ccb-import` | Exact CCB CSV statement reader |
| `subs` | Built-in subscription tracker, settings, post-import account-change proposal |
| `events` | Built-in declarative event kinds and owner-authorized review (no executable script) |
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
