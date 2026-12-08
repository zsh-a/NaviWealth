# Generated Extension Installers

These `.nshpkg` artifacts and `roots.json` are generated from the TypeScript packages in [`extensions/`](../../../extensions/README.md) using `npm --prefix extensions run build`. **Do not edit generated installers by hand.**

- Each `.nshpkg` signs the compiled named ES module (or empty source for metadata-only packages) and its business manifest asset (`extension.json`); private signing keys are ephemeral and never committed.
- Package contracts are verified by [`examples.rs`](../src/examples.rs) (`cargo test --manifest-path crates/navi-extensions/Cargo.toml --locked`).
- Capability test fixtures live separately under `apps/nsh-client/tests/fixtures/extensions/`.

## Bundled Core Installers (6 — embedded in APK)

| Artifact | Purpose |
|---|---|
| `today-overview.nshpkg` | Default Today tab provider |
| `records-overview.nshpkg` | Default Records tab provider |
| `asset-overview.nshpkg` | Default Assets tab provider (portfolio, allocation, object details, archives) |
| `review-overview.nshpkg` | Default Review tab provider (finance, body, events, notes, AI reading) |
| `valuation-maintenance.nshpkg` | Default Prices & Rates and historical FX provider |
| `statement-importers.nshpkg` | Offline bundled Alipay, WeChat Pay, CMB and generic statement parser |

## Optional Store Installers (7 — distributed via Extension Store)

| Artifact | Purpose |
|---|---|
| `asset-history.nshpkg` | Recalculated estimated asset history and change attribution |
| `recorded-net-worth.nshpkg` | Immutable captured net-worth snapshots and original inputs |
| `events.nshpkg` | Metadata-only General events kinds (coffee, supplements, symptoms, etc.) |
| `subs.nshpkg` | Recurring subscription tracking, Today suggestions and post-import hook |
| `ccb-import.nshpkg` | China Construction Bank UTF-8 CSV statement reader |
| `garmin-health.nshpkg` | Garmin Personal API integration, dashboard, dated detail and sync |
| `afu-wl-scale.nshpkg` | AFU-WL Bluetooth scale protocol, measurement workflow and settings |

## CCB Sample Fixture (`ccb-statement.csv`)

`ccb-statement.csv` is a synthetic 6-row representative CSV matching `ccb-import.nshpkg`'s documented header (separate from the package's unit-test sample). A canceled reversal row is skipped; the 5 valid rows total **CNY 806.40** spending and **CNY 12,003.12** income (net **+CNY 11,196.72** to the mapped checking account). Importing still goes through the ordinary owner-confirmed statement review with atomic batch Undo.
