# NaviWealth Extension Development

Developer guide for authoring, checking, previewing and packaging TypeScript/TSX extensions for NaviWealth (`api: "3"`).

- **Architecture & boundaries:** [`docs/architecture/extension-platform.md`](../docs/architecture/extension-platform.md)
- **Query/cache lifecycle:** [`docs/architecture/data-runtime.md`](../docs/architecture/data-runtime.md)
- **TypeScript API:** [`sdk/index.d.ts`](sdk/index.d.ts) exports the [capability contracts](sdk/contracts/) as `NaviExtension`.
- **Design system:** [`apps/nsh-client/DESIGN.md`](../apps/nsh-client/DESIGN.md)
- **Rust validation contracts:** [`crates/navi-extensions/src/`](../crates/navi-extensions/src/)

> **Trust model:** Installed extensions run as native ES modules in NSH's shared application runtime rather than an instruction-level sandbox. Signing proves integrity and publisher identity; install only trusted code.

## Quickstart: Native Component Package

Each package lives in its own directory with `manifest.json` and a TypeScript entry under `src/` (`src/page.tsx` exporting `Page`, `src/contribution.tsx` exporting `Contribution`, and/or `src/handlers.ts` exporting named functions; metadata-only packages such as `events` need no script).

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

### Shared SDK (`naviwealth-sdk`)

[`sdk/nsh.json`](sdk/nsh.json) publishes `naviwealth-sdk` as an NSH TSX module (`nshm`), pinned by `apps/nsh-client/nsh.json`. Import from explicit subpaths rather than sibling paths:
- `naviwealth-sdk/runtime` — `useQuery`, `useInfiniteQuery`, `QueryContent`, `useExtensionData`, `setPreference`, `NativePages`
- `naviwealth-sdk/ui` — optional Porcelain & Ink helpers (`Screen`, `Surface`, `ContinuousList`, `InfiniteContent`, `DesignText`, `DesignIcon`, `Metric`, `Tabs`, `PillSwitch`, `Action`, `Note`, `InteractiveTrend`, `Sparkline`, `RecordPhoto`)
- `naviwealth-sdk/contributions` — `<Contribution />` helper for mounting child scoped contributions (`today`, `review`, `account`, `holding`)
- `naviwealth-sdk/ble` — `createBleSession` for declared GATT profiles
- `naviwealth-sdk/measurements` — source-bound body measurement draft submission
- `naviwealth-sdk/types` — type-only declarations from [`sdk/index.d.ts`](sdk/index.d.ts)

The shell owns safe-area viewport, dock, outer scroll and Back. Tab providers (`page_tab`) own their header, controls, gutters and layout. `NativePageProps` delivers `{ extension, scope, granted, active }`.

## Core SDK Patterns

### Reactive Queries (`useQuery` + `QueryContent`)

Use `useQuery` for host-computed domain reads. Results deduplicate and cache by committed source revision, exact scope and authorized projection, and cancel stale tickets on parameter/visibility changes. Pass a 5th `subject` argument when switching presentation variants (period, pagination) of the **same authorized object** so `display()` retains the prior view while `previous()` indicates loading:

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
- Label retained views with `value().period` (the actual returned parameters) and guard commands against stale parameters.
- Money arrives as exact minor-unit or millionth strings (`BigInt` for exact comparisons); missing observations stay `null` rather than zero.

### Continuous Lists

Use `useInfiniteQuery` for one paged collection in an authorized native
query. The request callback receives the bounded `PageRequest`; the result
selector identifies its page, including nested fields. Use independent
resources for independent collections and keep other page requests bounded.

```tsx
const records = useInfiniteQuery<NaviExtension.RecordsResult, NaviExtension.RecordRow>(
  extension,
  scope,
  (page) => ({ type: "records", from: from(), to: to(), kinds: ["meal"], page }),
  active,
  16,
  (result) => result.page,
);

return (
  <InfiniteContent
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

`first()` exposes the first accepted envelope, `pages()` the full prefix,
and `items()` its flattened selected rows. Source revisions refresh the
prefix atomically; changing the filters, scope or authority discards it.
A selector may return null for an accepted non-paged state, for example an
AI reading that is not ready yet.

`ContinuousList` uses the native parent viewport, stable row keys, automatic
append, inline retry and loading states. Set `autoLoad={false}` for compact
overview groups that should expand only by explicit action. Lists whose
bounded result is already complete need only `items` and `keyExtractor`,
not a paging resource. Analysis period controls remain independent.

### Observations, Preferences & Commands

- **Passive observations & preferences:** `useExtensionData(extension, () => scope)` exposes grant-filtered observations and private JSON `storage` (max 64 KiB). Update preferences on visible owner actions via `setPreference(extension, scope, key, nextValue, observedPreviousValue)` (CAS-checked and audited atomically). Keep transient UI filters/inputs in local NSH signals.
- **Commands:** `NativePages.command(extension, scope, command)` requires an active visible owner tap. Navigation (`open-page`, up to 16 declared routes / 8 active frames) and object actions (`record-action`, `record-utility`, `account-action`, `holding-action`, `valuation-action`, `open-review-*`, `today-action`, `propose-records`; `open-settings` from tab providers) validate exact target identities and delegate business writes to native confirmation.

## Slots, Semantic Entries & Non-Visual Handlers

- **Contribution slots:** `extension-page`, `today-cards`, `review-sections`, `account-details`, `holding-details`, `record-details`, `settings` (enabled packages declaring `settings` appear automatically in Settings → Extension settings).
- **Semantic entry points:** `records-day`, `account-detail`, `holding-detail`, `archived-accounts`, `closed-holdings`, `asset-history`, `asset-history-at`, `asset-changes`, `valuation-maintenance`, `historical-rate`, `net-worth-snapshots`, `snapshot-detail`, `garmin-day`.
- **Route controls:** A route may add `"title_en": "Day"` and `"toolbar": ["search", "more"]`. Consume each `props.input.revision` once in the mounted page. Its `action` is `"search"`, `"more"` or, for a `records-day` calendar jump, `{ day }`. Keep this input out of the query scope key so filters survive a jump. Use `record-utility` with `{ type: "new-entry-on", day }` to start a dated draft from the day view.
- **Assets drill-down:** `asset-history-at` takes `{ day }` and keeps the full range. Read `cursor` for an exact selection that may be absent from the sampled trend. Push `asset-changes` with distinct ordered `{ from, to }` dates for the matching `comparison` breakdown, or `snapshot-detail` with `{ id }` for one saved snapshot. Leave both Back actions to the shell.

| Manifest capability | Named export | Contract |
|---|---|---|
| Published facts | `readFacts(data)` → `Fact[]` | Runs without mounting UI; citable by Review/Agent |
| Today suggestions | `readSuggestions(data)` → `Suggestion[]` | Host owns dismissal by stable `key` |
| `import_committed` | `onImportCommitted(input)` → `HookOutput` | Exact receipt-bound post-import suggestions |
| `tools` | `assistantTool({ id, data })` → `ToolOutput` | Read-only text/facts for active Personal Agent |
| `subscriptions` | `onForegroundEvent(event)` → `ForegroundEventOutput` | Metadata-only foreground events; max 4 inert suggestions |
| `services` | `callService({ id, version, input, source })` → scalar object | Versioned read-only cross-package service (requires pair grant) |
| `importer` | `parseStatement(file)` → `ImportReport` | Parses decoded file text into inert statement review drafts |
| `statement_enricher` | `enrichStatement(input)` → `EnrichmentOutput` | Suggests categories/merchants/kinds on drafts |
| `integration` | `integrationTask(input)` → `{ ok, message? }` | Async HTTPS integration (`connect`, `foreground`, explicit tasks) |

## Specialized Capabilities

Full request/response types live in [`sdk/contracts/`](sdk/contracts/):

- **Typed private tables (`private_data`):** Versioned declarative schemas (max 16 tables, 32 fields/table, 8 composite logical indexes, 2,048 rows, 1 MiB/namespace, 3 KiB/row). Read via `private-rows` query; mutate via `private-transaction` (1–32 ops, atomic on owner action). Declare non-destructive migrations for schema upgrades.
- **Consent tasks:** `NativePages.requestModel` (`model-tasks`), `NativePages.requestFile` (`file-tasks`, returns UTF-8 `{name, text}` only) and `NativePages.requestSource` (`source-tasks`, allowlisted Brave Search) each enforce native per-call consent and stale-scope rejection.
- **Active assistant capabilities (`assistant-tools`):** Declare canonical `agent_contexts` (`today-summary`, `spending`, `health`, `review-summary`, `portfolio`, `asset-history`, `asset-history-breakdown`—no handler needed) or mark `model_tasks` with `"agent": true` so the active model can fulfill the typed schema inside the current conversation turn.
- **Statement importers (`import-file`):** Receive bounded decoded text (never file paths) and emit signed minor-unit strings plus complete candidate accounting. Bundled `statement-importers` owns canonical sources (`alipay`, `wechat`, `cmb-credit`, `bank-sms`, `generic`) with larger limits; optional readers such as `ccb-import` stay under `ext:<id>`. The bank SMS receipt parser takes normalized purchase fields, never raw SMS.

- **External integrations (`run-integration`, optional `write-health-observations`):** Declare exact HTTPS `origins` and native credential form fields. Credentials never enter script scope. Inside `integrationTask`, call `NativePages.integrationFetch(ticket, { url, method, accept, ... })` (`accept`: `"any"` | `"json"` | `"text"`, redirects disabled) and `NativePages.integrationPublish(ticket, patch)` to update state or atomically merge source-tagged health observations. Use short local error codes (never echo response bodies or keys). Reference: [`garmin-health/src/service.ts`](garmin-health/src/service.ts).
- **Bluetooth measurements (`use-ble`, `write-measurement-drafts`):** Declare reviewed GATT service/write/notify UUIDs and optional advertisement prefixes. Use `createBleSession` (`naviwealth-sdk/ble`) for foreground scan/connect/write/notify and `naviwealth-sdk/measurements` to submit normalized weight (grams) and optional impedance (ohms) for host composition estimation and native confirmation. Close sessions on cleanup. Reference: [`afu-wl-scale/`](afu-wl-scale/).

The bundled importer also accepts an explicitly shared, single-payment text receipt. The owner can share text in this format to retain it in the local pending queue without opening a separate flow or sending it to a model. Today opens the ordinary statement review for the next batch:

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
- For manual device install: build with `node tool/build-native-extension.mjs <dir> <out>.nshpkg`, then import the `.nshpkg` and its companion `.pub` verification root under **Settings → AI & extensions → Extensions → Import from file**.

## Maintained Packages & Extension Store

Only real personal-use packages are distributed; synthetic capability fixtures live under `apps/nsh-client/tests/fixtures/extensions/`. Store metadata lives in [`store-metadata.json`](store-metadata.json) and publishing is handled by the manual `extension-store` workflow ([release policy](../docs/operations/branch-protection.md#extension-store-publishing)).

### Core Bundled Packages (6 — embedded in APK)

| Package | Role |
|---|---|
| `today-overview` | Default Today tab provider (daily summary, pending drafts, 1-day timeline, Today contributions) |
| `records-overview` | Default Records tab provider (multi-kind timeline, calendar, exact-day entry, pinned drafts) |
| `asset-overview` | Default Assets tab provider (portfolio, allocation, account/holding details, archives, unified estimated history & immutable snapshots) |
| `review-overview` | Default Review tab provider (period summaries, finance/body/events/notes drill-downs, AI reading) |
| `valuation-maintenance` | Default Prices & Rates provider (FX rates, OHLC close versions, historical rates, audit archive) |
| `statement-importers` | Offline bundled Alipay, WeChat Pay, CMB credit-card and generic statement parser |

### Curated Optional Store Packages (5 — downloaded on demand)

| Package | Role |
|---|---|
| `events` | Declarative custom life event kinds, quick logging and sleep co-occurrence review (metadata-only) |
| `subs` | Recurring charge detection, renewal reminders, account deductions and post-import hook |
| `ccb-import` | China Construction Bank UTF-8 CSV statement parser |
| `garmin-health` | Garmin Personal API sync, recovery/sleep/activity dashboard, dated detail and contributions |
| `afu-wl-scale` | AFU-WL Bluetooth scale protocol, foreground measurement workflow and estimation settings |
