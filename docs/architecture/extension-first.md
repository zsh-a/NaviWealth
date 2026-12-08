# Extension-first Architecture

Status: active architecture, revised 2026-12-08.

## Document Contract

This document owns the target architecture of NaviWealth as an extension-first
application, including layer boundaries, the platform capability model,
feature ownership and the conditions for completing the transition. It is a
direction decision, not a claim that every proposed capability ships today.

- [Product Scope](../product/product-scope.md) owns which user-facing features
  are in scope; this document does not authorize a removed or unrelated feature.
- [Personal Local Scope](personal-local-scope.md) owns the device, privacy and
  security policy.
- [Agent Runtime Current Architecture](agent-runtime-current.md#app-extensions-and-the-assistant)
  and the [SDK declarations](../../extensions/sdk/index.d.ts) document current
  wire contracts; source and contract tests are authoritative.
- [NSH Roadmap](../roadmap/roadmap-nsh.md#r4--app-extension-platform) owns
  outstanding work, sequencing and release gates.
- [Extension Development](../../extensions/README.md) is the developer-facing
  guide for capabilities that can actually be used.

## Decision

NaviWealth implements user-facing extensions as native NSH TypeScript
components and named functions running in the application runtime. Native modules
expose typed business services; NSH owns component state, layout and rendering.
Adding a feature should normally mean authoring or revising a native module.

### Native component and handler model

The eight semantic provider families, subscription tracking and statement
extensions use the
same signed NSH package model. Each independent source package declares its identity,
capabilities and grants in `manifest.json` and exports native NSH components or
named operation functions. Metadata-only packages such as General events need
no executable module. There is one app-owned module linker and no secondary
extension interpreter or JSON view runtime.

The host's generic [`Pages.tsx`](../../apps/nsh-client/tsx/extensions/Pages.tsx)
loads the exact installed revision using the shared
[`modules.tsx`](../../extensions/sdk/modules.tsx) loader. `Page` supplies
full pages; `Contribution` supplies Today, Review, account, holding, record
and Settings components. Native contextual mounts are scoped to the actual
record or detail owner. NSH retains navigation frames and local component state;
the Rust shell owns native confirmation, system surfaces and recovery.
[`NativePages`](../../apps/nsh-client/src/data/extensions/native_pages.rs)
provides reactive scoped observations, preferences, typed queries, commands,
and consent-mediated model, file and source requests. One navigation
subscription drives the lazily mounted, retained tab and feature slots.
Query hooks observe request-specific source revisions. The app-wide native
query runtime owns bounded caching, concurrency, single-flight reads and
consumer cancellation; an unchanged page becomes active without reloading its
data. See the [local data runtime](data-runtime.md).

Non-visual functions share the same installed module linker: `readFacts`,
`readSuggestions`, `assistantTool`, `onImportCommitted`, `onForegroundEvent`,
`callService`, `parseStatement` and `enrichStatement`. The host dispatches
only declared capabilities with current grants, bounded typed inputs and
validated outputs. `readFacts` and `readSuggestions` do not depend on rendering
or mounting a page. The host owns reminder dismissal and receipt validation.

The [native module builder](../../tool/build-native-extension.mjs) compiles the
standalone ES module without application bootstrap. The
[pinned NSH engine patch](../../third_party/nsh-engine/VENDORED.md) supplies
staged installed source to the normal module importer. Revision or permission
changes replace module identity; review validates metadata without executing
code. Exact retired bundled revisions can be replaced automatically as part
of the local upgrade, preserving existing decisions and data; arbitrary old
packages are not interpreted or upgraded as if they were first-party code.
Native modules share the application runtime and must be explicitly trusted.
The host's capability APIs check grants and context but are not an isolation
boundary against arbitrary malicious module code.

**Architecture rule:** implement new user-facing functionality as an extension
by default. Native code owns reusable domain invariants, system permissions,
device adapters, host capabilities and confirmation/recovery. The financial
ledger, holdings, valuation, nutrition and health calculations remain authoritative
Rust models; moving presentation and workflow to TypeScript does not move
accounting truth. Before adding a host capability, identify its reusable
contract and the extension or extensions that consume it.

## Layer And Ownership Model

```text
Native App Shell (NSH)
  Four semantic tabs, shared conversation, Settings, extension management,
  navigation chrome, confirmation and recovery
                  |
Feature Extensions (TypeScript)
  Core packages | Store packages | Owner-installed | AI-authored
  Full pages, cards, controls, feature state, analysis, workflows, tools
                  |
Versioned Extension SDK
  UI, Navigation, State, Query, Command, Storage, Events, AI, Services
                  |
Extension Host (Rust; NSH shared module runtime)
  Manifest + grants, module identity, validation, capability bounds,
  lifecycle and cancellation, effect dispatch, audit, package management
                  |
Native Capability Providers (Rust / device APIs)
  navi-finance | navi-health | navi-storage | navi-assistant
  SQLite, Android adapters, clock, network/credentials, encrypted backup
```

| Layer | Owns | Does not own |
|---|---|---|
| Shell | Stable navigation and system surfaces, provider selection, confirmation, extension management and safe recovery | Individual feature layouts or calculations that can use the SDK |
| Feature extension | Views, feature-specific interaction, preferences, derived analysis, draft intent, its own record types and public services | Direct SQLite access, ledger truth, shared credentials, system UI or permission changes |
| SDK | Versioned typed data and native capability API, reusable components | Privileged app globals or mutable native object handles |
| Kernel | Package identity, native module staging, dispatch and result acceptance, permission/dependency enforcement, lifecycle, audit | Feature-specific business calculations or UI decisions |
| Native capabilities | Canonical domain queries and commands, exact calculations, transactions, storage, devices, model and network transport | Feature-specific composition and presentation |

The kernel sits in `crates/navi-extensions/`; application adapters in
`apps/nsh-client/src/data/extensions/` bridge neutral typed effects to domain and
system operations. Host-owned native surfaces live in `apps/nsh-client/src/ui/extension_surfaces/`. Extension sources live in `extensions/`,
with the common SDK in `extensions/sdk/`. Native services do not depend on
feature packages; extensions consume native services through the SDK. Rust
domain crates remain mutually independent.

## Extension Contributions And Navigation

The four main tabs retain their semantic questions: Today, Records, Assets and
Review. The single conversation entry, Settings, global chrome, system access,
and recovery remain native shell responsibilities. No extension may add main
tabs, replace the conversation shell or intercept system Back.

A package declares its named contributions and capabilities. It may provide:

- A primary page for a semantic tab; a single selected provider owns the tab's
  content. Multiple providers can be installed, but the owner, not an extension
  or model, selects the active one.
- Composable sections, cards, summaries, quick-log controls, suggestion cards,
  record/detail views and extension settings at declared contribution points.
- Its own feature pages and explicit actions linking to relevant native objects,
  drafts or other declared pages.
- Typed record kinds, importers, enrichers, fact providers, foreground event
  handlers and assistant tools. Contributions may exist without a page.

First-party extension implementations are the default providers of the four
tabs and of asset history, valuation maintenance and recorded net worth.
The owner may select an installed alternative in extension management. If an
alternative becomes unavailable, the registry resolves the canonical first-party
provider if it is installed and authorized. The four tab providers and
valuation maintenance are bundled; asset history and recorded net worth are
optional Store packages. Recovery of a missing optional provider offers
installation and resumes the exact semantic route after approval. A disabled
or revoked provider instead opens extension management and permissions. Native duplicate business pages and
commands to open them are retired. The shell retains Settings, backups,
conversation, confirmed record inspection and editing, and system recovery
independently of extension execution. Records dates outside a provider's
declared read window retain a narrow native exact-day inspector. No failed
provider relaxes a grant or bypasses the native confirmation boundary.

Within an extension, API 3 supports declared page routes with typed parameters
and a bounded native stack for workflows or drill-downs. Native tasks are
presented independently of the stack by `apps/nsh-client/src/presentation.rs`:
verified owner commands open account, holding, FX, goal and budget tasks over
the invoking page without mounting a duplicate feature or a blank route. The
body and footer follow a shared semantic sheet mode; the native close event
releases the overlay lease. Arbitrary extension-declared sheet routes remain
a target.
Navigation is an owner-initiated host effect and the shell validates the target
and owns the back stack, safe areas and lifecycle. This does not introduce a
second tab bar, nested navigation system or arbitrary native route access.
Opening a page never automatically commits a draft or sends model data.

The owner may configure composition and provider selection through the shell.
Extensions cannot inject into another extension's private contribution, replace
its UI or claim identifiers outside their own namespace. Shared feature
capabilities use the service contract below.

## SDK Capability Model

The SDK should grow through a small set of reusable capability families rather
than a dedicated callback for each feature. Available capabilities at any point
are exactly those in the versioned SDK and host registry, not everything named
in this target document.

### UI And Actions

Authors use NSH's ordinary TypeScript/JSX (TSX) with native layout, text,
forms, native controls, reusable charts, signals and accessibility semantics.
The shared `extensions/sdk/` provides common UI helpers and theme
roles; feature packages own their layout, interactions, state and feedback.
The host supplies the safe-area viewport, outer scroll, dock and Back; tab
providers own their headers, actions, gutters, layout and contextual placement.
API 3 exposes shared native design primitives (`Design`, `DesignSurface`,
`DesignGlyph`) and a scoped native `RecordPhoto`. The common TSX SDK provides
optional compositions rather than imposing a view hierarchy. Native materials
and typography are the single source for Rust and TSX. In-flow surfaces
share one live backdrop of their host viewport; independent overlapping
surfaces, such as sticky date bands and media controls, retain local sampling.
No JSON view
renderer, serialized action ticket or host-defined widget vocabulary is
required. Custom layout and local interaction do not require a host update.

Use the host's typography, spacing, colors, light/dark theme, accessibility,
touch targets, keyboard and focus behavior from the
[NSH design system](../../apps/nsh-client/DESIGN.md). Long lists use bounded
paging and native rendering. Loading, empty, unavailable, error and retry
states are part of the feature's UI. Sensitive confirmation, consent and
credential forms remain native.

Component actions call the typed SDK directly when the current owner is
active. Local controls may change component signals or persist a preference
with `setPreference`; business intents use `command` and native review. A
hidden or covered page cannot authorize a new native command. The ordinary
confirmation, receipt and Undo remain authoritative.

### Query And Computation

Use typed, versioned queries for data and calculations rather than raw SQL or
arbitrary Rust calls. Each query declares the required capability, data scope,
allowed filters and bounds. Read-only queries cover the permitted finance,
health, record, portfolio, event and published-fact domains and return only the
fields needed for the invocation. A query may be driven by the selected object,
page, civil-date interval, user-provided filter or bounded cursor. Broad and
sensitive reads require distinct grants. Existing small grant-filtered
snapshots serve cheap passive contributions without delivering full databases
into scripts.

Rust owns reusable calculations and invariants (spending and income,
valuation and attribution, nutrition and weight aggregates, period comparison,
co-occurrence with defined samples). Return canonical typed data with exact
units, dates, calculation basis, observation or quote provenance and missing
values where they affect interpretation. Money, currency conversion, prices
and quantities use the domain's exact integer or decimal semantics; use exact
strings at the JS boundary where numeric range would lose precision. The host
returns complete totals separately from bounded detail, page sizes and total
counts. An extension must not calculate a total from a truncated list or
silently substitute cost, zero or a historical observation for missing data.
Scripts may compute feature-specific deterministic analyses over granted
inputs, but must not invent a competing definition of domain truth.

Domain queries capture immutable committed snapshots, perform expensive
filtering, sorting, aggregation or valuation on a background worker, and
return bounded projections to the UI. Complete counts, daily totals and
adjacent recorded dates are independent of the displayed page size. The
native host validates package and grant freshness before returning an
asynchronous result. Query resources deduplicate equivalent authorized
projections, exact scope, request and source revision at the host. Private
requests retain their package identity. New selections cancel the previous
consumer ticket; a shared in-flight computation retains its worker permit
until completion. Search input is debounced before it changes the query.

Current API 3 on-demand queries include `spending`, grouped paginated
`portfolio`, `portfolio-allocation`, `portfolio-history`, date-bounded `health`, and cross-domain `records`/`record`,
`record-days` and `pending-drafts`.
Portfolio and timeline pages share a typed page contract with complete counts.
Portfolio totals retain dated quote/FX provenance; timeline rows retain native
record identity and source. Historical estimates
use their own bounded grant and preserve missing dates as null. Broader query
families are added as feature migrations need them, with contract tests for
complete calculations, exact money and authorization. A successful model
request does not replace a domain query or produce authoritative figures.

### Command And Drafts

Commands express typed intent, not access to a write function. They are
classified as navigation, owner-controlled private state operations or domain
proposals; the kernel selects the correct validation and confirmation path.
The target catalogue covers existing transaction, meal, weight, trade,
balance-check, account, budget, price, note and supported record edit/delete
workflows as authorized by Product Scope. Reuse domain validation and the
existing draft/review transactions; model suggestions, imported data and
extension proposals follow the same trusted confirmation boundary. Commands
identify exact current objects or reviewed batches, preserve source/evidence
and reject stale or invalid input. They never guess missing fields.

Direct navigation or opening a review requires a current owner action. A
foreground hook, assistant tool or model reply may produce an inert suggestion
or proposal, never an autonomous business write or an unexpected navigation.
Only explicit confirmation commits core business changes atomically with the
normal receipt and Undo. Repeating a stale tap, resuming a task, retrying a
query, restoring a backup or restarting cannot duplicate a confirmed write.
Current `propose-records`, `open-account`, `open-holding`, `open-page`,
`open-asset-tool` and `record-action` commands exercise
these boundaries. The generic proposal command shares the assistant record
parser, limits the permission to manifest-declared record kinds and records
package provenance. Record rows open the native detail sheet directly.
Supported actions can open the editor, guarded delete confirmation or draft
review. A conversation-owned draft also exposes guarded discard when it is
not being analyzed; confirmation targets the exact draft, with atomic receipt
and Undo. Related native receipt links retain their origin and return position; the
trade receipt uses the selected Holding detail provider.

The Records day-index grant extends the existing record contract, not a
second timeline database. Confirmed timeline pages carry complete native
daily summaries and nearest matching dates. The native `choose-day`
utility presents a compact, grant-bounded date picker with local record
marks, including selectable empty days; navigation changes only on
confirmation. Body can retain both Garmin
and weight rows on measured weight days. Draft metadata is independently
paged and pinned on the main Records timeline regardless of its range and
kind filters; focused days show confirmed records only. The
extension controls layout, date/range navigation, grouping and
filters; native record edit/delete/review and statement import remain
ordinary confirmation workflows. `record-utility` opens the shared native
entry points without automatic network requests from calendar queries.
Saved Garmin records open the selected optional Garmin-day provider or the
read-only native record receipt.

Semantic entry points are separate from arbitrary page routes:
`entry_points:[{kind:"records-day",route}]` allows the shell to target the
owner-selected provider's exact-day page with the required typed arguments.
The host validates the full confirmed-record declaration, current grant
and authorized date before using it; missing capability or unavailable
provider falls back to the native focused Records page. Native Today and
Review calendar actions and the Review provider's scoped day commands use
the same entry logic rather than hard-coding a package ID or changing
the Records provider preference.

### State And Storage

Keep three distinct lifetimes:

| State | Owner and lifetime |
|---|---|
| View/interaction state | Host-owned mount or workflow; bounded and disposable on scope change, including filter and form input that need not survive restart |
| Extension private data | Package identity namespace; explicit persisted configuration, typed records and private tables |
| Core business data | Owning Rust domain; committed only through host validation and confirmation |

NSH signals hold local component state and survive a retained navigation frame;
mount changes or module revision replacement discard that state. Private JSON
preferences have a 64 KiB bound and `setPreference` compares the expected
previous value before writing a named key and audit atomically. Transient
state never enters backup. Separately, `private_data` declares versioned typed
tables with bounded fields and composite indexes. `private-rows` queries return
exact paged results by a declared index prefix; `private-transaction` commits
an owner-initiated batch atomically. Namespaces are bounded SQLite values
(1 MiB, 2048 rows), not package-controlled physical SQLite indexes. A custom
record kind has stable identity, typed value and date/unit semantics; shared
timeline and detail surfaces refer to one persisted record. Archive preserves
historical units.

Storage migration is declarative, deterministic and bounded. A candidate may
add tables or optional fields, rename tables/fields or add required fields with
a typed default, while preserving existing rows and field types. The host checks compatibility against the
retained namespace without passing live data into the candidate script. On
confirmation it recomputes the migration and commits revision, grants and
private data atomically. Failure leaves the installed version and its data
intact. Rollback requires the same schema version and definition; incompatible
downgrades are refused. It must not silently overwrite newer user data.
An API version break is separate from the duty to protect persisted data.

Installed packages, grants, versions and private data/records are covered by
encrypted backup and atomic restore. Credentials stay outside backups. Package
exports contain the portable reviewed package; readable data exports are an
explicit owner choice distinct from recovery backups. Disable retains data;
uninstall offers keep/delete after export. Restore validates namespaces,
references and migrations before replacement; it never re-executes a handler
as a side effect of loading a package.

### Foreground Events

The foreground subscription registry uses one typed host event vocabulary:
`app-foreground`, `page-opened`, `record-confirmed`, `import-committed`,
`holding-updated` and `period-closed`. The manifest declares an exact set and
requires the default-off `observe-events` grant; adding a kind needs fresh
approval. The owning native service emits only after a real occurrence, and
keeps a local predicate for the exact committed receipt. The event includes an
opaque occurrence ID, civil day and bounded category/count metadata; it never
contains record contents, object identities, raw API access or another
namespace's data.

The named module export `onForegroundEvent(event)`
returns at most four inert suggestions. A suggestion can propose a typed
private-data batch, but never write data itself or emit another host effect.
The host owns the suggestion queue and reviews the exact before/after rows;
acceptance checks the current receipt, grant, revision, dependencies and
reviewed operation preconditions, then commits atomically. Dismissal or stale
receipts remove the suggestion. Event faults do not affect the already
committed native transaction; a consumed card cannot accept twice.

Execution is foreground-only. The app evaluates the latest completed calendar
week/month on a foreground entry after a boundary crosses, using a device-local
cursor; first use has no historical backlog. Backgrounding, restart and restore
discard queued and visible event receipts. No scripts run on arbitrary schedules
or replay previous actions. The existing specialized import-committed hook
remains for its separately granted exact row/baseline suggestions; new metadata
observers use the general registry. Generic business-draft suggestions and
broader approved service calls remain future capabilities.

### AI And External Effects

Generic model tasks require default-off `model-tasks` and `manifest.model_tasks`.
Each declaration specifies instructions, scalar input/output schemas and token
limit. A current component owner invokes `NativePages.requestModel(extension,
scope, task, input)`; native review discloses the exact instructions, data,
response schema and configured destination. Send starts one bounded cancellable
text-only `navi-assistant` call. The host checks the result and current owner
scope, returning typed data to the component and recording a durable
conversation receipt. Revocation, navigation, backgrounding or configuration
changes discard stale results. A separate later owner action may prepare a
record draft; ordinary native confirmation remains necessary.

AI-authored packages are inert metadata-validated proposals; the model cannot
install, activate, grant, select a provider or change live data. Read-only
assistant tools are declared and exported as named functions under explicit
permissions. They return validated named facts and read-only text.

The active conversation's capability inventory combines declared read tools,
canonical `agent_contexts` and opt-in `model_tasks` (`agent: true`). The
owner explicitly grants `assistant-tools` plus the corresponding domain or
model-task capability; wider definitions require fresh authorization.
Canonical contexts use the same typed query kernel and bounded queue without
impersonating a visual page. The active model can submit a structured result
for a declared task only within the owner's requested, bounded conversation.
The native host validates the exact input/output contract and package,
dependency and grant revision before publication of a local conversation
receipt. The task does not trigger another provider call, persistent tool
execution, shell access or direct record writes. Standalone page-triggered
model tasks retain per-request native consent.

Declared `source_tasks` with the distinct default-off grant use
`NativePages.requestSource(extension, scope, task, input)`. Public search is the
current allowlisted adapter, reusing the configured Brave Search connection and
fixed native endpoint. Consent shows the exact bounded query and destination.
It returns up to five public leads with source URLs and truncation; leads are
unverified evidence. Host transport bounds, cancellation and stale-result
checks still apply. The SDK does not expose arbitrary destination or credential
access. This is a capability contract, not a process-level sandbox.

Declared `file_tasks` with the distinct default-off grant use
`NativePages.requestFile(extension, scope, task)`. The native review identifies
the requester, file types and limits before opening the system picker. The host
validates one explicitly selected UTF-8 file and delivers `{name,text}` only,
without a persistent handle or path. Cancellation, revocation, navigation and
malformed input do not deliver a result. Reading a file does not commit an
import or persist it automatically. Statement import and event AI review
remain dedicated owner-authorized native workflows.

### Services And Composition

Extensions publish versioned, schema-defined read-only services in
`manifest.services`, with the default-off `publish-services` permission.
The consumer declares the exact expected contracts (including their source
projection) in its provider dependency; the existing explicit owner pair
grant records that complete dependency. A matching identifier alone is not
enough: service version, input/output fields and data source must all match.
Adding or changing published contracts requires fresh publishing approval, and
changing a consumer dependency requires a fresh pair grant.

A `service-call` query uses the same native query API as domain queries.
The `callService` export receives typed caller parameters and, if declared, a
bounded host projection of the provider's own private table. It sees only
selected fields and matching count, not row IDs, ambient API, full tables,
other storage, domain credentials or native business data. Pure services
receive parameters only; a consumer can supply inputs from its separately
granted native queries. Both sides validate the scalar input/output contract;
private-source filters use a declared index prefix. A dated source binds its
chosen date field to a required day parameter, constrained by a Review
caller's selected dates. No provider can become a proxy for ungranted domain
data. The service response is typed data, not an effect or command.

Provider lifecycle, grants, dependency versions and private source snapshots
participate in the reader's invocation freshness. After an asynchronous
service evaluation the host revalidates the exact reader lease and pair before
returning the checked result. Disable, revoke, provider failure, absent or
mismatched contracts suspend dependent contributions and retain the native
recovery path. Services cannot themselves make further queries or service
calls; the installed dependency graph rejects cycles, while the host validates each service request against its exact declaration. The older named fact and event-kind
pair grants remain independent parts of the same dependency contract.

A regression fixture exercises a checklist provider exposing an exact
per-day, per-status count with only a projected completion flag, and a
separate progress consumer reading that count through its reviewed pair.
Private item titles and identities remain in the owning extension. Broader
native service-source capabilities and nested service composition can be added
only with explicit scope and resource contracts.

## Execution, Trust And Lifecycle

```text
Owner-approved installed module revision
  -> NSH Page / Contribution or named non-visual function
  -> reactive scoped data and local component state
  -> typed native capability calls or checked handler result
  -> host validates identity, grant, dependency and context
  -> domain query / confirmed command / consent-bound request / private operation
  -> reactive result or receipt
```

The same NSH runtime executes bundled and independently installed modules.
The kernel stages the exact enabled revision; each capability validates the
manifest, grant, scope, dependencies and current revision. Writes and requests
that require a visible owner check native lifecycle independently from component
state. Host-controlled asynchronous operations revalidate freshness and discard
late results. Host-defined limits apply to inputs, query/result sizes,
preferences, private tables, queues, drafts, model and network requests.
There is no general instruction or memory sandbox for installed TSX modules.
Install only trusted code. Module and component failures are surfaced through
native recovery; the shell, encrypted backup and confirmation workflows remain
host-owned. Restart and restore never intentionally replay a receipt or task.

No second VM, WebView, native binary plugin loader, backend, account system,
third-party marketplace or Sync is part of this architecture. The public SDK does not
expose raw database handles, device shell or credentials. Native capability
validation and consent are not a guarantee against malicious code sharing the
app's runtime. Physical-device performance, lifecycle and signed upgrade
acceptance remain release gates.

## Authoring And Packaging

The first-party SDK is an NSH TypeScript module (`nshm`) named
`naviwealth-sdk`, with explicit exports in
[`extensions/sdk/nsh.json`](../../extensions/sdk/nsh.json). The application
consumes the local module through its NSH dependency lock; native capabilities
are provided by the existing Rust native module. Extensions use the same
named imports, components and type declarations.

Each independently installable extension has `manifest.json` (identity,
version, permissions, dependencies and contributions) and, for executable
features, a TypeScript module entry in `src/`. The
[native builder](../../tool/build-native-extension.mjs) uses the pinned
NSH split compiler to produce its named ES module. The official
`nsh-package` encoder signs that source and the business manifest asset
`extension.json` into a standard binary `.nshpkg`. NSH verifies the
certificate, signature, file contents and minimum runtime; the host verifies
the signed app identity against the business manifest and validates its
capability contract. A metadata-only extension has empty module source.

The standard standalone app-bundle loader is not the entry point for these
extensions: the host links the verified ES module source into its existing
runtime so pages, contributions and nonvisual exports share the same scopes.
Standalone app bytecode and arbitrary package assets are not loaded by this
module contract. The business manifest is not a second distribution format.

Bundled packages use the public roots in the generated installer inventory.
The authenticated Store directory pins a root for each immutable revision;
for an external package, the owner supplies the publisher's public root
(`.pub`) before reviewing the verified code and requested capabilities.
The assistant proposes inert `source_json` (`{manifest,script}`); the
host signs that source with a fresh local key before the ordinary owner
review. Signing never authorizes execution. The original signed bytes and
their verification root travel together in local storage and encrypted
backups; package export returns the exact bytes and the public root can be
exported separately. Build freshness compares verified source and manifest,
not newly generated signatures. Private signing keys never enter the repository.

Schema 59 retires unsigned installers and archived unsigned code without a
legacy loader. The active core slots recover the signed bundled baseline;
optional extensions must be reinstalled. Business records, private namespaces,
explicit uninstall markers and unrelated conversations stay local. The
bundled provenance record permits future code-only app-bundled updates without
expanding prior grants; changed business contracts follow ordinary review.

The developer workflow uses independent source tests and mixed-app tests for
actual installed components, navigation, commands, grant changes, failure
paths and supported handler outputs. Package/revision review, rollback,
disable, export and data/backup management remain native. Diagnostic and
local reload improvements, native component preview in a trusted development
context, and physical device evidence remain acceptance work.

## External integration services and health observations

An installed TypeScript package can declare an `integration`: bounded, exact
HTTPS origins, a native credential description, opt-in foreground task,
explicit task IDs and optional health observation publication. `run-integration`
and `write-health-observations` are independent, default-off grants. The host
shows declared destinations and preserves credential isolation: the module
receives no saved key. A task uses a current, unguessable lease to request
bounded GET/POST transport with credential-header injection or a temporary
bearer token, and to publish checked results. Integrations declare the expected
textual media type (`any`, `json`, or `text`); the host translates it to a
closed Accept header rather than forcing all services to return JSON.
Redirects are disabled and
origin, request, response, task duration and publication bounds are enforced.
The generic native credential screen is rendered from the package declaration.

The package exports an asynchronous `integrationTask` handler. Reserved
`connect` and `foreground` tasks are invoked by the host; package-declared
explicit tasks are invoked by the owner's visual action. The host owns the
single-flight lifecycle, cancellation, current package/grant revision and
private device-local integration metadata. The handler owns the protocol,
request order, freshness, rate limit, coverage policy and response parser.
Disable, uninstall, update, background and grant withdrawal invalidate the
lease; no later result may write data. No interrupted task is replayed.

For health observations, validated measured rows are committed atomically
under the package source ID and exact civil day in `wearable_days`. Partial
observations merge only within the same source/day; a completed range records
coverage independently of missing measurements. Review/Today/Records read
one selected source rather than mixing devices; an integration's own health
queries are scoped to its source even when another source is selected. The
historical Garmin read wire names remain stable for saved-record references; the storage and service
are source-neutral. Schema 61 migrates old daily rows and retires obsolete
vendor-specific grants/packages. The old device credential is parked under
its original origins and may be reused only after explicit new authorization.
A restored database invalidates device-local integration coverage.

Garmin Health implements the Personal API protocol, region discovery,
normalization of sleep, HRV, activity and energy feeds, date chunking, retries
and history backfill entirely in its TypeScript module. Host code contains no
Garmin API path, token exchange or vendor-specific sync command. Reading or
changing a chart period never starts transport. Historical observations remain
available when the extension is missing or disabled.

The native Settings index derives its rows from installed, enabled and
ready packages declaring a Settings slot, mounting only the chosen package's
settings contribution. Disabled or uninstalled packages disappear from the
index; grant review and reinstallation remain in the extension manager.

## Bluetooth hardware and measured records

A hardware extension declares reviewed BLE profiles (GATT service, write and
notification characteristics, plus optional advertisement name prefixes) and
requests `use-ble`. Android owns permissions, discovery, GATT transport,
connection cancellation and resource disposal. Only the active authorized
extension revision may open an owner-operated session. The shared BLE adapter
has no device vendor, packet format or measurement commands. Session events
are scoped to their owner; losing foreground authority closes the connection.

AFU-WL Scale owns device identification, initialization, packet and checksum
validation, current-weight stability, impedance conversion, connection policy
and the measurement UI in TypeScript. It stores its remembered device in its
own private preferences. No hardware entry exists before the extension is
installed and enabled.

The separate `write-measurement-drafts` grant allows a provider to submit
normalized measurement evidence (grams and optional resistance) into a host
draft. The host freezes the profile, derives versioned body composition,
rotates the review token when the evidence or estimating model changes, and
atomically confirms weight, optional composition and provenance on explicit
owner action in the host confirmation dialog. Measurements are not background observation writes: existing
same-day records require replacement approval, stale revisions cannot
overwrite them, and an interrupted connection cannot replay a confirmation.
Schema 62 retires the old unowned draft authority and preserves confirmed
records, original evidence and backup validation. New drafts belong to the
approved package source and version; changing the package revision or
uninstalling retires only that provider's drafts.
Historical confirmed records remain independent of the extension installation;
manual weight recording remains native. The current GATT contract provides
write and notification characteristics; direct characteristic reads are not
needed by AFU-WL and are not exposed. The physical-device protocol and
lifecycle acceptance gate is separate from test fixtures.

## Unified statement import

The offline `statement-importers` package owns the Alipay, WeChat Pay, CMB
credit-card and generic statement mapping rules. Automatic detection and
explicit source selection invoke the same installed signed `parseStatement`
handler; the optional CCB and other reviewed import packages share this path.
Rust decodes the explicitly picked file (UTF-8, GB18030, XLSX) on a worker and
passes only bounded name/text and the selected canonical source, if any.

The checked report retains exact signed minor units, civil dates, complete
candidate-line accounting, original descriptions, payment methods, source
references and parser revision. Only the exact bundled parser can claim
canonical source identities (`alipay`, `wechat`, `cmb-credit`, `generic`).
Other packages retain their own `ext:<id>` namespace. Ledger identity and
mapping keys therefore remain independent of parser implementation. The
common native review owns duplicate detection, mapping, correction, atomic
entry and Undo. Persist validated draft reports rather than re-executing
package code on resume. Older raw pending drafts retain their narrowly scoped
read path; they do not create a second normal importer. Schema 60 marks the
new typed source identity and extended agent-context declarations; older apps
cannot read the new backup schema.

External parsers retain the 256 KiB/2,000-candidate limits. The bundled reader
accepts raw files up to 20 MiB, decoded text up to 32 MiB, reports up to
64 MiB and 100,000 candidates. Over-limit inputs fail explicitly, never
truncate; full-file JavaScript handler time for large statements remains a
physical-device performance item.

## Extension Store and distribution

Six core extensions are embedded and seeded on a fresh installation:
Today, Records, Assets, Review, valuation maintenance and basic statement import. The valuation
provider remains available offline because missing prices and FX must be
repairable without installing another package. The seven curated optional
packages are general events, subscriptions, recorded net worth, asset
history, CCB import, Garmin Health and AFU-WL Scale. Retired official listings are excluded even from
older signed catalogs; existing local installations remain owner-managed.
Changing distribution does not delete business data or select another provider. The signed-format cutover retires unsigned optional executable revisions as described above.

Catalog availability, installed package identity and selected feature provider
are separate states. The Store is a native shell surface that lists a curated
first-party catalog, with search, categories and installed/update status.
Catalog metadata is available offline, but optional executable packages are
downloaded on explicit owner action. The Store uses the same preparation,
grant/dependency review, atomic installation, version history and rollback
as file imports. A guided dependency plan lists missing packages in dependency
order; each package and pair grant still needs explicit approval. Cancelling
stops the remaining plan without undoing completed approvals. Installing an
alternative tab provider does not select it.

Distribution uses the independent `extension-store` GitHub Release, rather
than an application backend. A signed directory binds exact package identity,
version, host API, minimum app version, public signing root, byte size and SHA-256 digest to an
immutable asset name. The client pins the publisher's Ed25519 public key,
verifies the signed catalog before accepting a download, and validates the
downloaded NSH package through the official verifier before review. Offline catalog hints are not executable trust.
No records, credentials or account information are required for catalog or
package requests. No background installation, update, or grant changes occur.

## Feature Ownership And Migration Acceptance

Migration must preserve the current Product Scope behavior and data semantics.
A demonstration of one card or aggregate is not acceptance for a complete
replacement page. The following matrix describes target ownership and the
conditions for adopting a provider as the normal feature implementation; it is
not delivery order and does not authorize additional product features.

| Feature area | Target extension responsibilities | Native authority and acceptance |
|---|---|---|
| Today | Daily layout, spend/intake overview, health/vitals, recent records, event/suggestion composition | Clock and daily facts, record detail/capture and device status; today only, missing observations and pending drafts stay explicit, all existing entry points remain usable |
| Records | Timeline, date and kind filters, row/record-kind presentation, drill-down actions | Typed date-bounded record queries, native date picker, draft and saved-record detail/write contracts; all confirmed kinds and pending drafts appear without duplicate records |
| Assets | Net-worth overview/trends, accounts, holdings, allocation presentation, value and object detail pages, actions | Ledger and complete portfolio/FX/holding computations; preserve exact balances, missing rates, quote/cost basis, history and account/trade draft entry; native confirmation and object recovery remain available |
| Review | Period selection and composed finance/health/event summaries, comparisons, charts, notes and AI reading | Complete-period calculations, fact provenance, selected interval, precise attribution; preserve all current sections, note and AI consent/retry behavior |
| Finance workflows | Importer packages, mapping/enrichment suggestions, budget and domain proposal presentation | Exact row decoding, duplicate review, balanced postings and atomic import/confirmation/Undo; currently supported native readers remain usable until equivalent checked implementations exist |
| Health workflows | Meal/nutrition and weight/body insights, Garmin display, habit/event analyses | Existing `navi-health` repositories and calculations, recognition review, generic external integration runtime, BLE transport and confirmed measurement repository; keep original measurement/food provenance, missing days and hardware/error recovery |
| Conversation integration | Feature tools, structured proposal intents and optional feature-specific AI tasks | Shared conversation, memory, consent, configured providers, bounded assistant execution and native confirmation |
| Extensions and system | Package configuration and extension-specific pages | Native shell owns global settings, permission review, package manager, device/credential forms, backup/restore and emergency fallback |

The current first-party providers are `today-overview`, `records-overview`,
`asset-overview` and `review-overview`. Asset history, valuation maintenance
and recorded net-worth snapshots have independently selected feature providers.
These are canonical first-party defaults in the semantic provider registry;
the four tabs, valuation maintenance and the basic statement importer are embedded.
The importer is a non-page package with its own reviewed file capability. Alternatives
remain selectable. Device and release acceptance remain separately tracked.
Current behavior and exact capability contracts
are documented in the [runtime reference](agent-runtime-current.md#app-extensions-and-the-assistant);
remaining acceptance belongs to [R4](../roadmap/roadmap-nsh.md#r4--app-extension-platform).
New feature providers use the same SDK and validation as existing packages.

## Completion Criteria

The extension-first transition is complete when:

1. Default first-party implementations cover the in-scope user-facing feature
   areas above, with existing behavior, data semantics and daily workflows
   accepted. Feature-specific presentation and workflow are in independent
   packages; no second privileged first-party SDK is required.
2. A new representative complete feature can be authored, checked and installed
   using the published SDK without an APK update when its necessary native
   capabilities already exist. It can compose approved services, read only
   granted data, keep private state, create an ordinary reviewed draft and
   navigate within the shell.
3. The capability families support typed UI/interaction and scoped navigation,
   domain queries/computations and commands, private schema/data migrations,
   foreground events, cross-package service composition, and consent-bound AI
   and external effects allowed by Product Scope. Each has a real feature
   consumer and checked failure/authorization behavior.
4. The supported capability API preserves domain truth and requires native user consent. Integration
   and capability tests cover malformed/ungranted input, revocation and stale
   results, cancellation, update/rollback/migration failure, dependency failure,
   exact figures, explicit confirmation/Undo, atomic restore and no replay.
   A disabled or failed provider leaves recovery and the core user data usable.
5. Native light/dark renderings and the key interactions work at small phone
   sizes, large text and reduced motion. The physical Android device meets the
   roadmap gate for resource bounds, startup, interactive responsiveness,
   lifecycle, signed upgrade and data-retention/recovery. No headless or emulator
   result substitutes for the physical-device gate.

The roadmap tracks these gates and the remaining capability/feature work. The
current runtime reference, SDK and tests are updated as implementation lands;
this target architecture does not change every time a new query is added.
