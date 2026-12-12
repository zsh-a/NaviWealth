# Extension Platform Architecture

Status: active architecture and runtime reference (revised 2026-12-08).

## Document Contract

This document is the single architectural SSOT for NaviWealth's extension-first platform: layer boundaries, module trust model, semantic provider routing, capability families, external integrations, generic BLE hardware, unified statement import, Store distribution and completion criteria.

- [Product Scope](../product/product-scope.md#extension-platform) owns which user-facing features and packages are in scope.
- [Personal Local Scope](personal-local-scope.md) owns the local-only, privacy and security policy.
- [Local Data and Resource Runtime](data-runtime.md) owns SQLite reads, query queuing, caching and media lifecycle.
- [Personal Agent](personal-agent.md) owns conversation threads, AI proposals and active-agent capability invocation.
- [`extensions/sdk/index.d.ts`](../../extensions/sdk/index.d.ts) and [`crates/navi-extensions/src/`](../../crates/navi-extensions/src/) are the executable authority for exact wire types, limits and manifest schemas.
- [Extension Development](../../extensions/README.md) is the developer tutorial and authoring workflow.
- [NSH Roadmap](../roadmap/roadmap-nsh.md) owns remaining physical-device and capability gates.

## Core Decision

New user-facing features default to independent signed TypeScript/TSX packages running in NSH's shared application runtime (`api: "3"`). Bundled and owner-installed packages share the exact same SDK (`naviwealth-sdk`), signed `.nshpkg` format, module linker and capability checks.

**Architecture rule:** Author UI, feature composition, derived analysis, statement parsers and vendor device/API protocols as TypeScript extensions. The extension runtime is an unconditional part of the NSH client. Keep Rust focused on authoritative domain truth (`navi-finance`, `navi-health`), neutral storage (`navi-storage`), reusable typed host capabilities, credential/permission isolation, atomic confirmation/Undo and native recovery. Do not restore retired duplicate native business pages or add feature-specific Rust pages when the SDK can express them.

## Layer And Ownership Model

```text
Native App Shell (apps/nsh-client/)
  Four fixed tabs, Personal Agent, Settings, Extension Manager & Store,
  navigation chrome, confirmation dialogs, credential forms, native recovery
                  |
Feature Extensions (extensions/, installed .nshpkg revisions)
  6 core bundled | 5 curated Store | owner file-imported | AI-drafted
  Pages, scoped contributions, non-visual handlers, integrations, BLE flows
                  |
Versioned Extension SDK (extensions/sdk/ — naviwealth-sdk nshm)
  UI/Design primitives, useQuery/useExtensionData, commands, BLE, measurements
                  |
Extension Host & Contracts (crates/navi-extensions/ + app src/extension_host/)
  Manifest & signature verification, grants & pair grants, module staging,
  scope/revision freshness, query scheduler, effect dispatch, audit
                  |
Native Capability Providers (Rust crates & Android host)
  navi-finance | navi-health | navi-storage | navi-assistant
  SQLite, Android BLE/share adapters, clock, TLS transport, encrypted backups
```

| Layer | Owns | Does not own |
|---|---|---|
| Shell | Fixed tabs, Personal Agent, Settings, provider selection, confirmation, recovery | Feature-specific layouts or calculations expressible in SDK |
| Feature extension | Views, local signals, feature workflows, preferences, private tables, parsers, vendor API/BLE protocols | Direct SQLite access, ledger truth, raw credentials, system UI or permission changes |
| SDK (`naviwealth-sdk`) | Typed queries/commands, reactive hooks, shared Porcelain & Ink UI helpers | Privileged globals or raw native handles |
| Host kernel | Signed package identity, module staging, grant/pair-grant checks, bounds, cancellation, audit | Feature-specific business calculations |
| Native capabilities | Domain queries/commands, exact math, transactions, credentials, network/BLE transport, backups | Feature-specific presentation |

## Native Module & Trust Model

- **One module linker, no secondary VM:** There is no secondary extension QuickJS kernel, WebView, JSON view renderer or native binary plugin loader. The [native builder](../../tool/build-native-extension.mjs) compiles each package into a standalone ES module and signs it with its business manifest (`extension.json`) using NSH's binary `.nshpkg` format (caps: 256 KiB package, 128 KiB compiled script; metadata-only packages such as `events` have empty script).
- **Engine integration:** The [pinned NSH engine patch](../../third_party/nsh-engine/VENDORED.md) stages approved module source for the standard ES importer. [`apps/nsh-client/tsx/extensions/Pages.tsx`](../../apps/nsh-client/tsx/extensions/Pages.tsx) and [`extensions/sdk/modules.tsx`](../../extensions/sdk/modules.tsx) mount `Page` and `Contribution` components and dispatch named non-visual exports (`readFacts`, `readSuggestions`, `onImportCommitted`, `assistantTool`, `onForegroundEvent`, `callService`, `parseStatement`, `enrichStatement`, `integrationTask`).
- **SDK 5:** Review composition and spending-category detail use the signed `review-overview` routes and typed finance detail queries. The obsolete native `open-review` and `open-review-category` commands and native Review renderer have retired; native record/note edits and explicit confirmation remain host-owned. The built-in Review 2.1.21 cutover follows the existing signed bundle update transaction without changing grants or owner choices. Incompatible prior official revisions remain authenticated history, not runnable rollback targets.
- **Trust boundary:** Installed modules share the main NSH JavaScript/native runtime and are **not** isolated by an instruction/memory sandbox. Signing proves integrity and publisher identity; capability APIs enforce manifest scopes, grants and data bounds, but owners must only install trusted code. Metadata review never executes package code.
- **Persistence & cutover:** SQLite and encrypted backups store `{root, package}` (verification public key + exact signed bytes) alongside grants, version history, private namespaces and audit logs. Schema 59 retired unsigned installers; active core slots re-seed from signed built-ins while preserving business records, private namespaces and explicit uninstall markers.

## Navigation, Contributions & Provider Registry

The four semantic tabs (**Today**, **Records**, **Assets**, **Review**), Personal Agent, Settings and native Back/safe-area chrome remain shell-owned. No extension may add main tabs, replace the conversation shell or intercept Back.

- **Semantic provider registry (`extension.providers.v3`):** Tracks the owner-selected provider for each of the four tabs (`today-overview`, `records-overview`, `asset-overview`, `review-overview`) plus standalone feature families (`valuation-maintenance`, `garmin-health`), as well as semantic sub-entries (`records-day`, `account-detail`, `holding-detail`, `archived-accounts`, `closed-holdings`, `asset-history`, `asset-history-at`, `asset-changes`, `net-worth-snapshots`, `snapshot-detail`, `historical-rate`, `garmin-day`).
- **Recovery without duplicate pages:** If an owner-selected alternative becomes unavailable, the registry falls back to the canonical first-party provider when installed and authorized. Missing optional Store providers open a native recovery surface offering installation and resuming the exact route after approval; disabled/revoked core providers open extension management and permission review. Only out-of-window Records dates keep a narrow native exact-day inspector.
- **Scoped contributions:** Packages may declare `today-cards`, `review-sections`, `account-details`, `holding-details`, `record-details` or `settings` slots. The native Settings index derives its extension rows dynamically from enabled, ready packages declaring `settings`.
- **Feature routes & native tasks:** Packages declare typed `routes` (up to 16 routes, max 8 active extension stack frames). An optional `title_en` localizes a route. A declared `toolbar` may request Search and More; these actions and a calendar jump on `records-day` reach the mounted frame as revisioned input, not a route replacement. Native editing/confirmation overlays (account, holding, FX, goal, budget, record editors) present via [`apps/nsh-client/src/shell/presentation.rs`](../../apps/nsh-client/src/shell/presentation.rs) over the invoking page and release their lease on close without pushing blank stack frames. Arbitrary extension-declared sheet routes remain a roadmap item.

## Capability Families

Exact TypeScript wire types live in [`extensions/sdk/contracts/`](../../extensions/sdk/contracts/); Rust validation lives in [`crates/navi-extensions/src/`](../../crates/navi-extensions/src/).

### 1. UI, Design & Reactive Observations
- Extensions use ordinary NSH TSX with signals, `Design` tokens (`DesignSurface`, `DesignGlyph`, Porcelain & Ink palette/typography from [`apps/nsh-client/DESIGN.md`](../../apps/nsh-client/DESIGN.md)), shared chart primitives (`InteractiveTrend`, `Sparkline`), SDK controls built on NSH's own components (`Tabs`, and `DateField`, which opens the native date sheet through `DesignDateField`) and host-scoped `RecordPhoto` (resolves saved meal images natively without exposing paths or bytes).
- `NativePages.data` (`useExtensionData`) delivers grant-filtered passive observations and private preferences.

### 2. Typed Domain Queries
- All authoritative calculations (double-entry totals, CNY valuation/attribution, moving-average cost, nutrition/weight trends, period comparisons) remain in Rust. Money crosses the JS boundary as exact integer minor-unit or millionth decimal strings; missing observations stay `null` rather than zero.
- Bounded paginated queries return complete totals/counts independently of page size. Key query families include:
  - **Today & Records:** `today-summary` (`read-today`), `records` / `record` / `record-days` / `pending-drafts` (`read-records`, optional `day_index`). Today counts each saved expense or refund once in `spending_count`, regardless of split postings or currencies, independently of the recent-record page. The pending query also returns counts for unconfirmed payment receipts and an active file-import flag when transaction and draft kinds are granted; native review remains the only write boundary. Calendar selection can anchor the mounted Records timeline or move its single-day view without replacing the page. “All days” returns to the timeline and clears its date range and cutoff while keeping its search and record type. From that view, `record-utility` → `new-entry-on` opens a local draft for a day inside the granted window.
  - **Assets & Valuation:** `portfolio`, `portfolio-allocation`, `asset-archive` (`read-portfolio`), `account-detail` (`read-account-details`), `holding-detail` (`read-holding-details`), `portfolio-history` (`read-portfolio-history`), `asset-history` / `asset-history-breakdown` (`read-asset-history`; the Assets tab provider may read only its own `day` breakdown ending today), `valuation-rates` / `valuation-closes` / `valuation-close-versions` / `valuation-changes` / `historical-rates` (`read-valuation-records`), `snapshot-history` / `snapshot-detail` (`read-valuation-snapshots`). Full history can request an exact `cursor` observation independently of the sampled trend. A change detail frame can explain only its selected endpoints, and a snapshot detail frame can read only its selected identity. Allocation excludes negative cash balances and reports their exact totals by original currency in `negative_balances`.
  - **Review & Health:** `review-summary`, `review-finance-detail`, `review-body-detail`, `review-event-detail`, `review-reading` (`read-review` with granular section/detail flags), `health` (`read-health-series`), `spending`. In `review-summary`, `finance.spending_daily[].minor` is null on unrecorded dates; signed minor-unit strings include real net-zero days when refunds offset spending. A `spending-day` target opens transactions for the selected observed day.
- Queries run asynchronously through [`query_runtime.rs`](../../apps/nsh-client/src/extension_host/queries/query_runtime.rs) with immutable committed snapshots, revision tracking, deduplication, cancellation and fresh grant revalidation (see [Data Runtime](data-runtime.md)). Queries never write data or trigger network fetches.

### 3. Scoped Commands & Draft Proposals
- Commands require an active, visible owner interaction (covered/hidden pages cannot authorize commands).
- Navigation and object-action commands (`open-page`, `record-action`, `record-utility`, `today-action`, `open-account`, `open-holding`, `open-asset-tool`, `account-action`, `holding-action`, `asset-history-action`, `valuation-action`, `open-review-*`, `review-reading`) validate exact target identity and delegate writes to native confirmation workflows. `open-settings` opens the shell's Settings from a tab provider's corner action and reads or writes nothing.
- `propose-records` (`propose-records` grant + manifest `draft_kinds`) validates 1–10 records through the shared [record proposal parser](../../apps/nsh-client/src/features/capture/record_proposal.rs) and creates an ordinary editable card in the conversation with `Source::Extension` provenance; final confirmation and guarded Undo remain native.

### 4. Private State, Typed Tables & Shared Events
Three distinct state lifetimes apply:
1. **Transient view state:** NSH component signals (retained across Back, discarded on unmount/revision change, never backed up).
2. **Private JSON preferences:** Up to 64 KiB per namespace; `setPreference` uses compare-and-swap against the observed value and commits atomically with audit.
3. **Typed private tables (`private_data`, schema 34):** Versioned declarative schemas (max 16 tables, 32 fields/table, 8 composite logical indexes, 2,048 rows, 1 MiB/namespace, 3 KiB/row). Queried via `private-rows` and mutated atomically on owner action via `private-transaction` (1–32 ops). Schema evolution is declarative and committed atomically with package updates; incompatible downgrades are refused.
4. **Shared typed event kinds:** Declared in metadata (e.g. `events`); rows join Today, Records and Review under explicit provenance.

### 5. Foreground Events & Read-Only Service Composition
- **Foreground subscriptions (`observe-events`):** Subscribes to `app-foreground`, `page-opened`, `record-confirmed`, `import-committed`, `holding-updated` and `period-closed`. `onForegroundEvent` receives occurrence metadata only and returns up to four inert suggestions (optionally proposing reviewed `private_data` batches). Strictly foreground-only; no background scheduling or replay on restart/restore.
- **Inter-extension composition:** Providers publish named facts, shared event kinds or versioned read-only `services` (`publish-services`). Consumers declare exact matching contracts and obtain an explicit owner pair grant. `service-call` queries invoke `callService` with caller input and an optional bounded projection of the provider's own private table—never raw tables, row IDs, ambient APIs or nested/cyclic calls.

### 6. Consent-Mediated AI, File & Source Tasks
- **Standalone model tasks (`model-tasks`):** `requestModel` shows native consent disclosing exact prompt, scalar input/output schema and configured destination, runs one bounded text-only `navi-assistant` call and records a durable conversation receipt.
- **Active assistant capabilities (`assistant-tools`):** Packages may expose read-only `assistantTool` handlers, canonical `agent_contexts` (reusing host bounded queries) and opt-in `model_tasks` (`agent: true`) to the active Personal Agent turn (see [Personal Agent](personal-agent.md#tools-web-research--extension-capabilities)).
- **File tasks (`file-tasks`):** `requestFile` runs native review before the system picker and returns bounded validated UTF-8 `{name, text}` only (no path or handle).
- **Source tasks (`source-tasks`):** `requestSource` uses allowlisted native adapters (currently configured Brave Search) with per-call consent and returns up to 5 unverified public leads.

### 7. External Integration Services & Health Observations
- Packages declare `integration` with exact HTTPS `origins`, native credential form metadata, optional `foreground` trigger, explicit task IDs and `health_observations` capability. `run-integration` and `write-health-observations` are independent default-off grants.
- Credentials stay host-isolated and are injected only into allowed HTTPS `GET`/`POST` requests via a single-flight unguessable task lease (`integrationFetch` with declared `accept` media type `any`/`json`/`text`, redirects disabled, bounded size/duration).
- `integrationTask` owns protocol, region discovery, paging, rate-limit backoff and parsing; `integrationPublish` atomically merges validated measurements into source-tagged `wearable_days` (schema 61) and updates device-local coverage. Reading or switching charts never starts transport; historical observations remain readable if the package is disabled or uninstalled.
- **Reference implementation:** `garmin-health` implements Garmin Personal API entirely in TypeScript; host code contains no Garmin API paths or token logic.

### 8. Generic BLE Hardware & Measured Records
- Hardware packages declare reviewed GATT profiles (service, write and notify UUIDs plus optional advertisement prefixes) under default-off `use-ble`.
- Android (`apps/nsh-client/android/`) and [`hardware.rs`](../../apps/nsh-client/src/extension_host/bridge/hardware.rs) provide generic foreground BLE permission, scan, connect, write and notify sessions bound to an active owner lease—no vendor or packet logic lives in Kotlin or Rust. Backgrounding or losing scope closes the session.
- Under separate `write-measurement-drafts`, the package submits normalized weight (grams) and optional impedance (ohms) via `naviwealth-sdk/measurements`. The host freezes the body profile, computes versioned composition estimates, rotates confirmation tokens and commits atomically on explicit owner approval (schema 62).
- **Reference implementation:** `afu-wl-scale` owns device identification, packet/checksum decoding, initialization and measurement UI in TypeScript.

### 9. Unified Statement Import
- Both automatic detection (including Android shares) and explicit importer selection dispatch through the signed `parseStatement` contract (`import-file`). Rust decodes the picked file (UTF-8, GB18030, XLSX) on a worker and passes bounded name/text.
- Rust no longer contains a second statement parser. Review drafts persist validated typed reports. A retained raw draft from the retired reader cannot write records until the owner explicitly reparses it through the current signed importer; failed reparse preserves the original draft and edits, and successful reparse resets only unconfirmed row selections/corrections.
- The bundled `statement-importers` package owns Alipay, WeChat Pay, CMB credit-card, normalized bank SMS receipt and generic rules and alone may emit canonical source IDs (`alipay`, `wechat`, `cmb-credit`, `bank-sms`, `generic`) with extended bundled bounds (20 MiB raw / 32 MiB text / 64 MiB report / 100,000 candidates). Optional readers (such as `ccb-import`) remain in their `ext:<id>` namespace (256 KiB / 2,000 candidates).
- Validated reports persist in SQLite; native review owns deduplication, mapping, correction, atomic commit and Undo without re-executing parser code on resume or restore. The retired Rust row parser is removed. A legacy raw-text draft remains inert and blocks new imports until the owner reparses it using the signed bundled parser or explicitly discards it. Successful reparse resets unconfirmed row edits and mappings; committed records and rules remain intact. Failed or cancelled recovery preserves the original draft exactly.
- Explicitly shared complete single-payment receipts, local RustO!/PP-OCRv6 Tiny recognition on single owner-shared images (`navi-ocr`), and opt-in local Android Accessibility captures from allowlisted WeChat/Alipay payment screens all feed the same bundled parser. Incomplete shared-image recognition retains the original image in the unsent composer; accessibility captures spool normalized text atomically in app-private `naviwealth-auto-receipts/` without retaining raw screen content. The bounded Rust finance queue owns deduplication: identical provider references are idempotent; payment results without an order number match the same provider and amount within 10 seconds of the first accepted observation, including already-confirmed entries. Distinct provider order numbers and notification/SMS evidence are not collapsed by this heuristic. The queue stores validated source-tagged rows, not raw receipt text; a review freezes one source/revision batch while further receipts can arrive. Confirmation consumes selected evidence with ledger writes and Undo restores it atomically. When the last pending receipt leaves the queue, Android clears the local reminder only if the capture spool is also empty. A later formal statement with the same source/reference, currency and amount consumes the pending receipt; a differing amount remains available for inspection.
- Normalized bank SMS receipts use the same queue and review for CNY card purchases. The parser accepts the bank, card kind, last four digits, civil transaction time, exact amount, local evidence identity and optional merchant; no raw SMS is part of the report. `bank-sms` is a separate provider namespace, and its local evidence ID is not a bank transaction reference. Cross-provider mapping requires a matching named bank in addition to card kind and suffix. If separate evidence has the same mapped account, amount and date, review treats it as a possible duplicate instead of collapsing it into one transaction.
- Opt-in Android notification capture from allowlisted WeChat Pay/Alipay uses the same queue and canonical payment provider. Normalized notices carry a local `notice-` evidence ID and observed notification time, explicitly distinguished from a transaction reference and exact payment time in review. Identical deliveries are idempotent; separate notices and screen evidence with overlapping mapped account, amount and nearby dates are possible duplicates in the same batch or against the journal. Only explicit confirmation writes entries.

## Packaging & Extension Store Distribution

| Tier | Count | Packages | Distribution |
|---|---|---|---|
| Core bundled | 6 | `today-overview`, `records-overview`, `asset-overview`, `review-overview`, `valuation-maintenance`, `statement-importers` | Embedded in the APK (`BUILT_INS` in [`examples.rs`](../../crates/navi-extensions/src/examples.rs)); seeded on fresh install with declared default read/import grants |
| Curated Store (optional) | 5 | `events`, `subs`, `ccb-import`, `garmin-health`, `afu-wl-scale` | Downloaded on owner action from the rolling `extension-store` GitHub prerelease; require explicit review & grants |

- **Signed Store catalog (format 2):** Publishes immutable `.nshpkg` assets and an Ed25519-signed `catalog.json` pinning package ID, version, host API, minimum app version, public verification root, size and SHA-256 digest. The client pins the Store's public key at build time (`NW_EXTENSION_STORE_PUBLIC_KEY`).
- **Offline metadata vs execution trust:** `extensions/store-offline.json` supplies browsable offline descriptions only. Builds without a valid Store key offer file import instead of refresh, install or update requests. Downloads verify both the remote catalog signature and the `.nshpkg` signature before review. Guided dependency installs review each package and pair grant individually.
- **File import & AI drafts:** External `.nshpkg` imports require a companion `.pub` root; AI-drafted `source_json` is signed locally with an ephemeral root before the identical review flow.

## Code Authority Map

| Concern | Authoritative Code |
|---|---|
| Manifest, package & capability schemas | `crates/navi-extensions/src/` |
| Bundled/Store installer inventory | `crates/navi-extensions/src/examples.rs`, `extensions/store-metadata.json` |
| Host capability adapters & Store client | `apps/nsh-client/src/extension_host/` |
| Host TSX loader & BLE JS bridge | `apps/nsh-client/tsx/extensions/Pages.tsx`, `apps/nsh-client/tsx/extensions/BleTransport.ts` |
| Host contextual UI surfaces & manager | `apps/nsh-client/src/features/extensions/ui/extension_surfaces/mod.rs`, `apps/nsh-client/src/features/extensions/ui/manager/mod.rs` |
| Shared SDK & type declarations | `extensions/sdk/` (`contracts/`, `nsh.json`, `runtime.ts`, `ui/`, `ble.ts`, `measurements.ts`) |
| Build, sign, Store & local dev tools | `tool/build-native-extension.mjs`, `tool/build-extensions.mjs`, `tool/build-extension-store.mjs`, `tool/extension-dev.mjs` |

## Completion Criteria

The extension-first transition closes when:

1. All in-scope user-facing areas run on first-party packages through the public SDK without duplicate native business pages or a privileged private SDK.
2. Independent packages can be authored, checked, previewed and installed without an APK rebuild whenever needed host capabilities already exist.
3. Capability contracts enforce exact domain truth, authorization, cancellation, stale-result rejection, atomic migration/restore and safe native recovery.
4. Physical Android device acceptance passes for startup latency, memory/frame pacing, light/dark themes, large text, reduced motion, BLE/integration lifecycle, large statement parsing and signed in-place upgrades (tracked in [roadmap](../roadmap/roadmap-nsh.md)).
