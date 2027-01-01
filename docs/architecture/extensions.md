# How a signed extension runs

A bundled tab and an installed tool use the same [SDK contracts](../../extensions/sdk/contracts/) and [native validation](../../crates/navi-extensions/src/). An extension owns its presentation, parser or device protocol. The host owns identity, permission checks and the business transaction.

**Install only code from a trusted publisher.** A signature authenticates the package against its verification root. Modules share NSH's runtime without instruction or memory isolation. A permission check on a host API is not a sandbox.

## From package to page

NaviWealth accepts only API 4 signed NSH packages with named exports. The [module source
resolver](../../third_party/nsh-engine/VENDORED.md) serves the selected revision
on demand, including installations made while the app is running. NSH 0.12 can install its own
extensions at runtime, but activates a different entry point and manages
its own trust store and update directory. A NaviWealth page instead exports
named components and runs only for an approved revision from the local database.

1. The [builder](../../tool/build-native-extension.mjs) packages a manifest and optional ES module source. Inspect metadata without evaluating the code.
2. Verify the package and its root. Review dependencies, access and any pair grants. Select all applies only to the listed permissions being added; it neither changes retained choices nor grants access to another extension. Save the signed bytes, root, grants, private namespace and version metadata transactionally.
3. The [linker](../../apps/nsh-client/tsx/extensions/Pages.tsx) loads the approved revision. Observe tab providers separately from navigation so a tab press does not resolve or serialize every package again. Once the home screen settles, link the remaining bundled tab modules one at a time. Only a visit mounts a page and starts its queries. Replacements load on demand, even under a bundled ID. The registry resolves a semantic entry, such as an account or a recorded day, to the owner's chosen provider.
4. The shell retains navigation, Back, safe areas and native overlays. A toolbar action goes to the mounted frame as revisioned input. A native editor borrows the invoking page's scope and releases it on dismissal.
5. The [query queue](data.md#query-runtime) checks each caller's authority at entry and delivery. A visible owner interaction is required for a command. Revalidate the object, installed revision, lease and grants before acting.

A provider registers the parent, scope, contribution kind and optional Review selection once. The [host](../../apps/nsh-client/src/extension_host/bridge/native_pages.rs) resolves contributors and action eligibility from that mount. Each contributor uses its own grants. Unmounting ends both observation and action access.

A contribution stays mounted behind a sheet or an inactive tab. The host disables its native controls and hides them from accessibility until the surface is active again. Removing the owner or its grants invalidates the mount. During a period switch, a retained result is for display only: use the exact current result to start a reading or ask about a period.

The exact signed modules shipped in this APK have the access required for the four tabs, valuation maintenance and statement parsing. The owner can disable or replace them. A matching extension ID does not confer this access on replacement code. Each extension can store private data and offer owner-triggered actions for its own declared event kinds without an extra grant.

The [host](../../apps/nsh-client/src/extension_host/access.rs) groups declared scopes by purpose: assets, health, AI, health sync and Bluetooth measurement. One switch commits a group atomically and invalidates stale results. The SDK still checks individual scopes. Installation choices are editable. Updates offer only new or expanded scopes, never silently restoring revoked access.

An unavailable alternative falls back to an authorized canonical provider. If none is available, offer installation or permission review and resume the intended route after approval. The shell has a narrow inspector for dates outside the Records window, not a second copy of each business page.

## Choosing a capability

The SDK sends typed [queries](../../crates/navi-extensions/src/effects/query.rs) for reads and [commands](../../crates/navi-extensions/src/effects/command.rs) for owner actions. Check both against the manifest, current grants and invocation scope. [Contract tests](../../tool/tests/test_contracts.py) compare SDK query results with the host’s serialized Rust types.

For a [rolling read window](../../crates/navi-extensions/src/io.rs), `N` means `N` calendar days **including today**. A grant of one day covers today alone. Review intersects that window with the selected dates; an empty intersection grants no dates. The same boundary applies to snapshots, individual records, query results and provider shares. A detail scope still limits access to the selected object.

[Health series](../../crates/navi-extensions/src/health.rs) omit undeclared fields. An empty array means the requested series was present but no observations survived filtering. Within each series, the host returns a day only if exactly one valid observation remains for that date.

Pages, published facts and Agent tools share [one input builder](../../apps/nsh-client/src/extension_host/inputs/mod.rs). It resolves dependency grants before exposing any rows. An unavailable provider suspends the request. Numeric transaction rows outside JavaScript’s exact integer range are omitted; money returned as decimal strings keeps its full precision.

The `record-choices` query pages distinct account or category IDs from transaction postings in the authorized date window, newest use first. `account_id` and `category_id` select exact postings; each replaces its corresponding keyword filter. Calendar and record pages apply the same inclusive minor-unit bounds. Review can request `open-review-dining` only with both finance and health details. It receives a count, not the candidate records. The native receipt editor handles each confirmation.

The installer and extension details use the same [capability groups](../../apps/nsh-client/src/features/extensions/ui/manager/permissions.rs). Show a combined device prompt only for the matching pair: integration and health writes, or Bluetooth and measurement drafts.

| Intent | Host boundary |
|---|---|
| Display a total or trend | Return an authorized projection. Full totals are independent of page length. Money crosses as exact strings; missing measurements remain absent. |
| Change a business record | Open an editor or submit declared draft kinds through the [proposal validator](../../apps/nsh-client/src/features/capture/record_proposal.rs). Keep extension provenance, review and Undo. |
| Remember a setting | Compare the observed value and commit the preference with its audit entry. Transient view signals do not survive unmount. |
| Keep private rows | Use a versioned declarative schema. Changes commit with the package update; reject incompatible downgrades. An owner action commits a bounded batch atomically. |
| Share a fact | Match versioned service contracts and require a pair grant. Supply only a bounded provider projection. No raw tables, nested calls or cycles. |
| React to an event | Deliver foreground occurrence metadata only. Handlers return inert suggestions. Never schedule background work or replay an event after restore. |
| Use a file, model or search source | The system picker authorizes one chosen file. Review the outgoing content before a standalone model request or allowlisted search. Return bounded text without handles, paths or keys. Active [Agent tools](agent/tools.md#web-and-extension-tools) have separate turn authority. |

### Import a statement

Automatic detection and explicit reader selection both dispatch to `parseStatement`. Rust decodes UTF-8, GB18030 or XLSX on a worker. The reader gets bounded content, never a path. Only [the bundled reader](../../extensions/statement-importers/) can issue canonical provider identities. Other importers use their own provenance.

For a single payment, accept exactly one row without issues. The bundled reader reports malformed payment evidence as a malformed-row issue so the host can distinguish rejection from an interrupted parse.

Persist the validated report. Resume and restore show it without running the parser again. Native review owns account mapping, refund and transfer classification, duplicate detection, correction and atomic Undo. A parser cannot obtain [automatic posting](android/capture.md#auto-record-known-payments) authority.

### Connect a service or device

[Garmin Health](../../extensions/garmin-health/) owns region discovery, pagination, backoff and parsing. The host injects credentials only for declared HTTPS origins under one live task lease, bounds requests and refuses redirects. Health sync enables both the integration and saving its observations. Reading saved health history remains independent. The host merges partial readings by source and day. An identical merged day keeps its stored timestamp and does not trigger an observation refresh. Sync coverage advances independently. Source-tagged readings survive disconnection and uninstall. Browsing a chart never initiates a connection.

[AFU-WL](../../extensions/afu-wl-scale/) identifies the device and decodes frames. [Android BLE](android/hardware.md) enforces a foreground lease on the reviewed GATT profile. Bluetooth access and measurement drafts are granted together and checked separately at runtime. The host freezes the body profile, computes estimates and presents evidence for confirmation.

### Forecast fixed payments

With both `publish-cash-plans` and `read-finance`, a Today suggestions provider returns the next confirmed terms alongside its ordinary reminders. The [host](../../apps/nsh-client/src/extension_host/storage/publications/cash.rs) validates the entire publication and accepts only one enabled source. A changed grant, schedule, ledger or civil day invalidates the old terms. Missing or conflicting providers cannot override native debt plans. The Assets provider needs both `read-cash-flow` and `read-portfolio` for a shortfall summary on the Assets tab or combined balances on its forecast page. The signed built-in provider has both grants.

Cash publishers use `account_keys` for durable references: keep the supplied key or, when absent, the canonical account ID. Resolve labels for display only. A rename preserves the reference and a reissued name receives a new key. Transaction-only projections and import hooks receive mappings only for visible accounts. Archived accounts are flagged with portfolio access. The host resolves published references to current accounts before projection.

The [forecast](../../apps/nsh-client/src/extension_host/effects/cash_flow.rs) groups debits by account and date. A shortfall takes precedence over the ordinary reminders it covers. Opening it rechecks the current forecast; dismissing it also dismisses those occurrence keys. The reminder opens the selected account and day. The host resolves an edit by matching the occurrence key against the live publication and opening the publishing extension’s `edit-plan` route. It never exposes the provider's private plan storage to Assets. Transfer drafts take the target account and period, not an amount: the host rechecks the latest shortfall before opening the native editor. Neither action can post a transaction.

### Today budget reserves

For an owner-selected reserve, a Today card with `read-finance` and `publish-facts` can publish a pair of nonnegative `cny_minor` facts: `budget-reserve` (still due this month) and `budget-paid-today` (posted against reserves today). Use actual due dates, not annual averages. Publish neither when both are zero. The host accepts one current pair, never overlapping estimates from several publishers. It caps the paid amount at today's gross expenses. Missing, denied or ambiguous input leaves the ledger-only pace in effect.

The daily allowance is the floor of (monthly budget − spending before today − pending reserve − paid today) divided by remaining calendar days, including today. Subtract only today's net spending **less** the paid portion from that allowance. Neither forecasts nor repayments modify ledger spending.

## Distribution and upgrades

- **APK:** [resolve](../../apps/nsh-client/src/extension_host/registry/registry_snapshot.rs) six signed defaults directly from the app. Store enablement and grants separately. Only a reviewed installation or override writes package bytes to SQLite. APK updates refresh defaults, never replace a user-installed override based on its version number. Keep one active revision per ID. Disabling a built-in keeps it available; removing an override reveals the disabled default. An ID identifies the provider role, not the code’s origin. Only the exact APK package receives built-in access. A replacement appears as an installed add-on, and the shell keeps Settings reachable even if a replacement Today page omits it.
- **Updates:** use exact SemVer. Store, file and Agent candidates must outrank the active revision. Build metadata alone does not advance precedence. To remove a replacement, uninstall it rather than installing an older version over it.
- **Store:** verify the format-3 Ed25519 catalog against the build's pinned key, then check package identity, compatibility, size, digest and signature before review. The offline catalog is for discovery only. Without a valid Store key, use file import.
- **File or generated draft:** check bundled roots and the installed public key for this same extension before asking for a companion public root. Same-key updates get a short review when mounts, dependencies, record definitions and schema are unchanged and no additional grants are requested. Sign a generated draft locally with an ephemeral root. Both still need installation review.

[Build a package](../../extensions/README.md) · [SDK recipes](../development/extensions.md) · [Publish the Store](../development/release.md#extension-store-publishing)
