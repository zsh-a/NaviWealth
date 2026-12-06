# NaviWealth extension development

Extensions are independent TypeScript packages. Edit `index.ts`, declare the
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
additional TypeScript compiler, bundler or `npm install` is required. The SDK
[`sdk/index.d.ts`](sdk/index.d.ts) describes the host API, views, storage,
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

| Source package | Example |
|---|---|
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
