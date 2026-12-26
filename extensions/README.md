# Build a NaviWealth extension

Create a page outside `extensions/` to try the SDK without changing the distributed packages. Use [SDK recipes](../docs/development/extensions.md) to connect it to real data and [host permissions](../docs/architecture/extensions.md) to decide which capabilities to request.

## Quickstart: Native Component Package

Each package lives in its own directory with `manifest.json` and a TypeScript entry under `src/` (`src/page.tsx` exporting `Page`, `src/contribution.tsx` exporting `Contribution`, and/or `src/handlers.ts` exporting named functions; metadata-only packages need no script).

SDK 1.0.0 targets host API 4. Import from the `naviwealth-sdk` subpath that owns the operation: `queries` for domain reads, `commands` for actions, `services` for your own tracker events, `storage` for preferences and `runtime` for page props and reactive sections.

The complete signed `.nshpkg` (script, manifest and signatures) must fit within 256 KiB. The signer and installer enforce the limit on both the file and its uncompressed NSH envelope.

Create `counter/manifest.json`:

```json
{
  "id": "counter",
  "name": "Counter",
  "version": "1.0.0",
  "api": "4",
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

## Reading preferences and running actions

Use `usePreference(extension, () => props.scope, key)` from `naviwealth-sdk/storage` when a control only needs one setting. Its `data()` is undefined until loaded and null for a missing key. Pass the value you read as the expected value to `setPreference`. Use `useOwnEvents` for tracker rows and `useExtensionData` only when the component needs its other declared inputs.

Asset controls take an `id` for testing and a `run` callback or typed command for behavior. Bind to the object rather than its position, for example `run={{ type: "open-account", id: row.id }}`. For a price series, use `mode` (line, day, week or month); the returned mode reflects available observations.

## Build and preview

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

Use exact SemVer for `manifest.version` (up to 40 bytes; each release component below 1,048,576). For example, `1.0.0-rc.2` → `1.0.0` → `1.0.1` are updates. Changing only `+build` metadata is not an update. The host applies the same rule to files, Store packages and Agent proposals.

Generated `.nshpkg` files and `roots.json` live in [`crates/navi-extensions/examples/`](../crates/navi-extensions/examples/)—do not edit them by hand. Freshness checks compare verified compiled source and manifest so unchanged revisions keep identical bytes and public roots; any published behavior change requires a version bump. Private signing keys are ephemeral and never committed.

Set `min_app_version` in [Store metadata](store-metadata.json) to the first release that supports both the package format and every host capability the module uses. Rebuild and sign a new package version after changing a bundled SDK dependency.

### Standalone authoring & live desktop preview (`extension-dev.mjs`)

```bash
node tool/extension-dev.mjs check extensions/garmin-health
node tool/extension-dev.mjs build extensions/garmin-health --out /tmp/nw-local
node tool/extension-dev.mjs inspect /tmp/nw-local/garmin-health.nshpkg
node tool/extension-dev.mjs preview extensions/garmin-health --seed garmin-health --wait-for id:native-garmin-dashboard --watch
```

- Uses the real NSH debug desktop host with an isolated Linux test database, fixture grants and network disabled.
- Options: `--placement tab|page|today|review|settings`, `--scheme dark|light`, `--out <dir>`, `--replace-local`, `--watch`.
- For manual device install: build with `node tool/build-native-extension.mjs <dir> <out>.nshpkg`, then import the `.nshpkg` and its companion `.pub` verification root under **Settings → Extensions → Import from file**. Updates signed with the same key for the same extension reuse its installed root.

## Package inventory

Only real personal-use packages are distributed; synthetic capability fixtures live under `apps/nsh-client/tests/fixtures/extensions/`. Store metadata lives in [`store-metadata.json`](store-metadata.json) and publishing is handled by the manual `extension-store` workflow ([release policy](../docs/development/release.md#extension-store-publishing)).

### Bundled with the APK

| Source directory | Role |
|---|---|
| `today-overview` | Default Today tab provider (daily summary, pending drafts, 1-day timeline, Today contributions) |
| `records-overview` | Default Records tab provider (multi-kind timeline, calendar, exact-day entry, pinned drafts) |
| `asset-overview` | Default Assets tab provider (portfolio, allocation, watchlist, account details, cash forecasts, security details with prices, candles and close versions, net worth history with saved snapshots) |
| `review-overview` | Default Review tab provider (period summaries with notes, finance/body/events drill-downs, AI reading) |
| `valuation-maintenance` | Default Exchange rates provider (rate lines, missing historical rates, affected balances and saved changes) |
| `statement-importers` | Offline bundled Alipay, WeChat Pay, CMB credit-card, CCB debit-card CSV and generic statement parser |

### Optional Store packages

Set the icon and search terms in [Store metadata](store-metadata.json) for official listings. For a standalone package, put the same optional field in its signed manifest:

```json
{ "display": { "icon": "calendar", "keywords": ["habit", "打卡"] } }
```

Use `calendar`, `watch`, `scale`, `wallet`, `heart`, `receipt`, `chart` or `chip`. Supply up to 16 nonblank keywords of at most 32 characters each. Settings searches installed providers by name, ID and keywords. The Store also searches descriptions. Listing metadata takes precedence for a listed ID.

| Source directory | Role |
|---|---|
| `events` | [Daily tracking](events/src/page.tsx): reorderable Today shortcuts, custom trackers, 7/30-day summaries and host-confirmed journal edits |
| `subs` | Recurring payments: schedule income, expenses and card repayments, adjust or skip one occurrence, and share confirmed plans with account forecasts |
| `garmin-health` | Garmin Personal API sync, recovery/sleep/activity dashboard, dated detail and contributions |
| `afu-wl-scale` | AFU-WL Bluetooth scale protocol, foreground measurement workflow and estimation settings |
