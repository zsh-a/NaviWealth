# NaviWealth Extension Development

Developer guide for authoring, checking, previewing and packaging TypeScript/TSX extensions for NaviWealth (`api: "3"`).

- **Recipes and permissions:** [SDK patterns](../docs/development/extension-sdk.md)
- **Architecture & boundaries:** [`docs/architecture/extension-platform.md`](../docs/architecture/extension-platform.md)
- **Query/cache lifecycle:** [`docs/architecture/data-runtime.md`](../docs/architecture/data-runtime.md)
- **TypeScript API:** [`sdk/index.d.ts`](sdk/index.d.ts) exports the [capability contracts](sdk/contracts/) as `NaviExtension`.
- **Design system:** [`apps/nsh-client/DESIGN.md`](../apps/nsh-client/DESIGN.md)
- **Rust validation contracts:** [`crates/navi-extensions/src/`](../crates/navi-extensions/src/)

> **Trust model:** Installed extensions run as native ES modules in NSH's shared application runtime rather than an instruction-level sandbox. Signing proves integrity and publisher identity; install only trusted code.

## Quickstart: Native Component Package

Each package lives in its own directory with `manifest.json` and a TypeScript entry under `src/` (`src/page.tsx` exporting `Page`, `src/contribution.tsx` exporting `Contribution`, and/or `src/handlers.ts` exporting named functions; metadata-only packages such as `events` need no script).

Create `counter/manifest.json`:

```json
{
  "id": "counter",
  "name": "Counter",
  "version": "1.0.0",
  "api": "3",
  "slots": ["extension-page"]
}
```

Then create `counter/src/page.tsx`:

```tsx
import { signal, Text } from "nsh";
import { Button } from "nsh/base";
import { type NativePageProps } from "naviwealth-sdk/runtime";
import { Screen } from "naviwealth-sdk/ui";

export function Page(_props: NativePageProps) {
  const count = signal(0);
  return (
    <Screen title="Counter">
      <Button onPress={() => count.set(count() + 1)}>
        <Text>{count()}</Text>
      </Button>
    </Screen>
  );
}
```

With the [toolchain](../docs/development/setup.md) installed, run `node tool/extension-dev.mjs check counter` from the repository root. Keep experiments outside `extensions/`, which is reserved for distributed packages.

## Build, Test, Local Preview & Packaging

Install locked tooling once from the repository root:

```bash
npm ci --prefix extensions --ignore-scripts --no-audit
```

### Maintained repository packages

```bash
npm --prefix extensions run build         # compile & sign generated installers + offline Store directory
npm --prefix extensions run check         # Biome lint/format, tooling tests, installer freshness
npm --prefix extensions run test:tooling  # independent Node tests (builder, Store, query queue, protocols)
npm --prefix extensions run test          # freshness + Rust package contract tests
```

Generated `.nshpkg` files and `roots.json` live in [`crates/navi-extensions/examples/`](../crates/navi-extensions/examples/)—do not edit them by hand. Freshness checks compare verified compiled source and manifest so unchanged revisions keep identical bytes and public roots; any published behavior change requires a version bump. Private signing keys are ephemeral and never committed.

### Standalone authoring & live desktop preview (`extension-dev.mjs`)

```bash
node tool/extension-dev.mjs check extensions/garmin-health
node tool/extension-dev.mjs build extensions/garmin-health --out /tmp/nw-local
node tool/extension-dev.mjs inspect /tmp/nw-local/garmin-health.nshpkg
node tool/extension-dev.mjs preview extensions/garmin-health --seed garmin-health --wait-for id:native-garmin-dashboard --watch
```

- Uses the real NSH debug desktop host with an isolated Linux test database, fixture grants and network disabled.
- Options: `--placement tab|page|today|review|settings`, `--scheme dark|light`, `--out <dir>`, `--replace-local`, `--watch`.
- For manual device install: build with `node tool/build-native-extension.mjs <dir> <out>.nshpkg`, then import the `.nshpkg` and its companion `.pub` verification root under **Settings → Extensions & devices → Extensions → Import from file**.

## Maintained Packages & Extension Store

Only real personal-use packages are distributed; synthetic capability fixtures live under `apps/nsh-client/tests/fixtures/extensions/`. Store metadata lives in [`store-metadata.json`](store-metadata.json) and publishing is handled by the manual `extension-store` workflow ([release policy](../docs/operations/release.md#extension-store-publishing)).

### Bundled with the APK

| Source directory | Role |
|---|---|
| `today-overview` | Default Today tab provider (daily summary, pending drafts, 1-day timeline, Today contributions) |
| `records-overview` | Default Records tab provider (multi-kind timeline, calendar, exact-day entry, pinned drafts) |
| `asset-overview` | Default Assets tab provider (portfolio, allocation, account/holding details, archives, unified estimated history & immutable snapshots) |
| `review-overview` | Default Review tab provider (period summaries, finance/body/events/notes drill-downs, AI reading) |
| `valuation-maintenance` | Default Prices & Rates provider (price lines, daily/weekly/monthly candles, OHLC revisions, FX rates and audit archive) |
| `statement-importers` | Offline bundled Alipay, WeChat Pay, CMB credit-card and generic statement parser |

### Optional Store packages

| Source directory | Role |
|---|---|
| `events` | Declarative custom life event kinds, quick logging and sleep co-occurrence review (metadata-only) |
| `subs` | Recurring charge detection, renewal reminders, account deductions and post-import hook |
| `ccb-import` | China Construction Bank UTF-8 CSV statement parser (manifest ID `ccb`) |
| `garmin-health` | Garmin Personal API sync, recovery/sleep/activity dashboard, dated detail and contributions |
| `afu-wl-scale` | AFU-WL Bluetooth scale protocol, foreground measurement workflow and estimation settings |
