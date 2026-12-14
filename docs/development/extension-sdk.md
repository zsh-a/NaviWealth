# Extension SDK patterns

Start with a [working package](../../extensions/README.md#quickstart-native-component-package). Use these examples to connect it to the host. Follow the [TypeScript declarations](../../extensions/sdk/contracts/) for exact payloads and [capability rules](../architecture/extension-platform.md#capability-families) for grants.

## Request the narrowest capability

1. Choose a slot or handler, then declare the required capabilities in the manifest. Prefer a scoped query over a broader read. Use a proposal for business edits.
2. Handle denial, revocation, a replaced package and an inactive page. Never keep using data after the owning scope has changed.
3. Exercise the granted and denied paths in [native and mixed tests](../testing/strategy.md). Authorize cross-package services separately from package permissions.

## Shared SDK (`naviwealth-sdk`)

[`sdk/nsh.json`](../../extensions/sdk/nsh.json) publishes `naviwealth-sdk` as an NSH TSX module (`nshm`), pinned by `apps/nsh-client/nsh.json`. Import from explicit subpaths rather than sibling paths:
- `naviwealth-sdk/runtime` — `useQuery`, `useInfiniteQuery`, `QueryContent`, `useExtensionData`, `setPreference`, `NativePages`
- `naviwealth-sdk/ui` — Mineral Ink helpers (`Screen`, `FocusBand`, `Surface`, `ContinuousList`, `InfiniteContent`, `DesignText`, `DesignIcon`, `Metric`, `Tabs`, `PillSwitch`, `Action`, `Note`)
- `naviwealth-sdk/assets/trend` — `InteractiveTrend`, `Sparkline`
- `naviwealth-sdk/contributions` — `<Contribution />` helper for mounting child scoped contributions (`today`, `review`, `account`, `holding`)
- `naviwealth-sdk/ble` — `createBleSession` for declared GATT profiles
- `naviwealth-sdk/measurements` — source-bound body measurement draft submission
- `naviwealth-sdk/types` — type-only declarations from [`sdk/index.d.ts`](../../extensions/sdk/index.d.ts)

The shell owns safe-area viewport, dock, outer scroll and Back. Tab providers (`page_tab`) own their header, controls, gutters and layout. `NativePageProps` delivers `{ extension, scope, granted, active }`.

## Core SDK Patterns

### Reading a page

For tabs, use `<Screen pinTitle>` to keep the title and actions visible. The title shrinks after the first 24 points of scrolling. Put a date in `context` and toolbar buttons in `actions`.

Use a `FocusBand` inside the page gutter for a related set of figures, a chart with its readout, or a connection. It uses the same translucent surface as native groups. Keep rows within the group flat. `Tabs` and `PillSwitch` use the same moving selection; choose `PillSwitch` for compact headers. Both use the native segmented control. Supply the committed `selected` value and handle `onChange` once on release, tap or keyboard selection. A horizontal drag previews choices locally, so it does not reload the page or rerun queries while crossing options. Pass exact strings to `Metric`, including sign and currency. Use `scale="report"` for a summary, `tile` for comparisons. For a dated observation series, pass every date (including null values) and `observations` to `InteractiveTrend` from `naviwealth-sdk/assets/trend`. With fewer than three observations the plot shows individual points. Use `health` for the health series color.

### Settings contributions

The host supplies the extension title, page margins, package controls and permissions. Use `SettingsGroup` from `naviwealth-sdk/ui` for related controls in the `settings` slot. Each group draws its own surface within the page gutter. Separate rows with `Hairline` rather than nesting another surface. Lead with connection status or a useful measurement. For a module with an `extension-page`, include a named `ActionRow` to open it. When a settings contribution is present, the generic open action moves into Package & versions.

For example, [Garmin Health](../../extensions/garmin-health/src/page.tsx) puts connection controls before the trend link:

```tsx
<FocusBand>{connectionControls}</FocusBand>
<SettingsGroup>
  <ActionRow label={tr("日记录")} run={() => actions.openDay(clock.day())} disabled={!clock.day() || actions.pending()} />
  <ActionRow label={tr("健康趋势")} run={actions.openDashboard} disabled={actions.pending()} />
</SettingsGroup>
```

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

Full request and response types live in [`sdk/contracts/`](../../extensions/sdk/contracts/):

- **Typed private tables (`private_data`):** Versioned declarative schemas (max 16 tables, 32 fields/table, 8 composite logical indexes, 2,048 rows, 1 MiB/namespace, 3 KiB/row). Read via `private-rows` query; mutate via `private-transaction` (1–32 ops, atomic on owner action). Declare non-destructive migrations for schema upgrades.
- **Consent tasks:** `NativePages.requestModel` (`model-tasks`), `NativePages.requestFile` (`file-tasks`, returns UTF-8 `{name, text}` only) and `NativePages.requestSource` (`source-tasks`, allowlisted Brave Search) each enforce native per-call consent and stale-scope rejection.
- **Active assistant capabilities (`assistant-tools`):** Declare canonical `agent_contexts` (`today-summary`, `spending`, `health`, `review-summary`, `portfolio`, `asset-history`, `asset-history-breakdown`—no handler needed) or mark `model_tasks` with `"agent": true` so the active model can fulfill the typed schema inside the current conversation turn.
- **Statement importers (`import-file`):** Receive bounded decoded text (never file paths) and emit signed minor-unit strings plus complete candidate accounting. Bundled `statement-importers` owns canonical sources (`alipay`, `wechat`, `cmb-credit`, `bank-sms`, `generic`) with larger limits; optional readers such as `ccb-import` stay under `ext:<id>`. The bank SMS receipt parser takes normalized purchase fields, never raw SMS.

- **External integrations (`run-integration`, optional `write-health-observations`):** Declare exact HTTPS `origins` and native credential form fields. Credentials never enter script scope. Inside `integrationTask`, call `NativePages.integrationFetch(ticket, { url, method, accept, ... })` (`accept`: `"any"` | `"json"` | `"text"`, redirects disabled) and `NativePages.integrationPublish(ticket, patch)` to update state or atomically merge source-tagged health observations. Use short local error codes (never echo response bodies or keys). Reference: [`garmin-health/src/service.ts`](../../extensions/garmin-health/src/service.ts).
- **Bluetooth measurements (`use-ble`, `write-measurement-drafts`):** Declare reviewed GATT service/write/notify UUIDs and optional advertisement prefixes. Use `createBleSession` (`naviwealth-sdk/ble`) for foreground scan/connect/write/notify and `naviwealth-sdk/measurements` to submit normalized weight (grams) and optional impedance (ohms) for host composition estimation and native confirmation. Close sessions on cleanup. Reference: [`afu-wl-scale/`](../../extensions/afu-wl-scale/).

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
