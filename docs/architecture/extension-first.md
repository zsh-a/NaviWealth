# Extension-first Architecture

Status: active target architecture, revised 2026-12-07.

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

NaviWealth will implement user-facing extension pages as native NSH TypeScript
components running in the application's existing QuickJS host. The owner
authorized replacing the previous invocation-based JSON view protocol without
requiring a compatibility layer or separate extension VM. Native modules
expose typed business services; NSH owns component state, layout and rendering.
Adding a feature should normally mean authoring or revising a native module.

### Native TSX transition

All seven default page providers and the bundled alternative Review provider
(`budget-spending`) are native NWX format 2 modules. Their
TypeScript sources live in their own `extensions/<id>/src/page.tsx` packages,
with shared native UI and query helpers in
[`extensions/native-sdk/`](../../extensions/native-sdk/). The host's generic
[`Pages.tsx`](../../apps/nsh-client/tsx/extensions/Pages.tsx) imports the
selected installed revision at mount time. It has no built-in component
registry or alternate compiled-in page implementation. The shared
[`modules.tsx`](../../extensions/native-sdk/modules.tsx) loader mounts either
`Page` or `Contribution` exports using the same module identity and error recovery.
The Rust shell owns the tab and navigation frames, including a retained native
slot for each extension detail frame. The direct
[`NativePages` module](../../apps/nsh-client/src/data/extensions/native_pages.rs)
exposes the existing typed domain queries and commands. Page hooks keep source
revision subscriptions and bounded query results; an independent change such
as a chart period does not require another whole-page invocation. Financial
valuation and attribution queries run in a background worker.

Native page providers can place scoped Today, Review, account and holding
contributions. The host resolves the placement to an exact scope and enabled
package revisions; NSH mounts each independent `Contribution` directly. The
same scope definition drives the remaining legacy contribution renderer during
migration. Supplements and Typed charts now use these native mounts. Own event
observations are reactive, bounded by the declared event window and filtered by
package identity. Native contribution reads and local component state are
implemented; the generic business command path still belongs to full pages.

Statement parsers and selected-row enrichment now run as named
`parseStatement` and `enrichStatement` exports of installed native modules.
The owner-initiated workflow stages the same package revision and calls the
NSH linker; Rust retains file validation, exact minor-unit and row contracts,
revision checks and draft confirmation. Their former QuickJS jobs, sample
contract variants and preview UI have been removed. Both capabilities require
NWX format 2.

The following sections describe the remaining API 2 capability contracts until
they have been migrated. They are not a second target UI architecture. The
installed package manager, independent contribution hooks and non-page
packages still use that runtime; it cannot be removed while they are the only
implementations of those capabilities.

Bundled and independently installed pages both use NWX format 2. The
[native module builder](../../tool/build-native-extension.mjs) compiles a
named component or handler exports as a standalone NSH ES module, without app bootstrap.
At navigation time the host stages the exact enabled package revision;
the [pinned NSH engine patch](../../third_party/nsh-engine/VENDORED.md)
supplies it to the existing split-module importer. The engine resolves the
same native components and business services as the bundled app. Module
identity changes on package revision or permission changes; the renderer
remounts the new module rather than reusing an old namespace. Package review
validates metadata without executing the module, and owner consent is
required before import. Native modules share the app's runtime and are
trusted code; business writes still use native confirmed workflows.

The remaining migration is to move the remaining contributions, additional
mount locations and non-page handlers onto the native runtime, and remove the previous JSON view/handler
implementation. The old seven built-in handler sources and view contracts
have been retired. Exact previously shipped provider revisions are upgraded
atomically without granting additional permissions or replacing user code.

The Rust application is a small, reliable shell and a provider of native
services. The financial ledger, holdings, valuation, nutrition and health
calculations remain authoritative Rust models. Moving a feature to an extension
means moving its presentation, workflow, composition and feature-specific logic,
not porting the accounting or health domain into JavaScript.

Extensions can provide either scoped contributions or complete feature pages
through the same API 2 platform contract. Confirmed domain data, provenance
and recovery remain native responsibilities.

**Architecture rule:** implement new user-facing functionality as an extension
by default. Add native code for a new generic host capability, domain invariant,
system permission, device adapter, security boundary or essential shell and
recovery interaction. A feature-specific Rust page is a migration exception, not
the preferred way to add product behavior. Before adding a host capability,
identify its reusable contract and the extension or extensions that consume it.

## Layer And Ownership Model

```text
Native App Shell (NSH)
  Four semantic tabs, shared conversation, Settings, extension management,
  navigation chrome, confirmation and recovery
                  |
Feature Extensions (TypeScript)
  First-party bundled packages | Owner-installed | AI-authored
  Full pages, cards, controls, feature state, analysis, workflows, tools
                  |
Versioned Extension SDK
  UI, Navigation, State, Query, Command, Storage, Events, AI, Services
                  |
Extension Kernel (Rust / QuickJS)
  Manifest + grants, invocation scheduler, validation, resource budgets,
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
| SDK | Versioned typed data and effect protocol, authoring ergonomics, component vocabulary | Privileged app globals or mutable native object handles |
| Kernel | Package identity and validation, bounded execution, dispatch and result acceptance, permission/dependency enforcement, lifecycle, audit | Feature-specific business calculations or UI decisions |
| Native capabilities | Canonical domain queries and commands, exact calculations, transactions, storage, devices, model and network transport | Feature-specific composition and presentation |

The kernel sits in `crates/navi-extensions/`; application adapters in
`apps/nsh-client/src/data/extensions/` bridge neutral typed effects to domain and
system operations. The native renderer in `apps/nsh-client/src/ui/ext_view/`
uses the shared theme and components. Extension sources live in `extensions/`,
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
alternative becomes unavailable, the registry resolves the built-in provider.
If that provider cannot run, the shell shows one recovery surface with access
to extension management and permissions. Native duplicate business pages and
commands to open them are retired. The shell retains Settings, backups,
conversation, confirmed record inspection and editing, and system recovery
independently of extension execution. Records dates outside a provider's
declared read window retain a narrow native exact-day inspector. No failed
provider relaxes a grant or bypasses the native confirmation boundary.

Within an extension, API 2 supports declared page routes with typed parameters
and a bounded native stack for workflows or drill-downs. Declared sheet routes
remain a target.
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

Authors should be able to build a whole native-feeling feature from reusable
layout, text, list, form, search/filter, chart, button and feedback primitives.
The SDK supports declarative TypeScript/JSX (TSX), compiled
into the validated view tree using the pinned NSH compiler and pure JSON
component factory. JSX is authoring syntax; it does not add a native
component handle, arbitrary HTML, WebView, injected application runtime or an
unbounded renderer to the sandbox. The current JSON view vocabulary is the wire
foundation for this tree, not a second rendering system. Full-page providers
compose a single `page` root with their own header and toolbar, flat sections,
figures, action rows, segments, material surfaces, grouped sticky timelines
and proportional ribbons. Timeline days have canonical dates, optional
captions and individually wrapping facts; the renderer localizes headings,
maintains sticky bands and a continuous rail, and supports full-width page
bands without changing record identity. Contribution mounts retain their bounded card
presentation; the renderer interprets the same semantic nodes using native
components. Page actions, toolbar actions and selection actions share the
same accepted-view payload and owner-lease validation.

Use the host's typography, spacing, colors, light/dark theme, accessibility,
touch targets, keyboard and focus behavior from the
[NSH design system](../../apps/nsh-client/DESIGN.md). The host validates view depth,
size, numeric bounds and supported node types; long collections need bounded
paging or rendering rather than an unbounded tree. Loading, empty, unavailable,
error and retry states are part of the supported page contract. Shared
components should express semantic actions and data; custom feature layout
belongs to the extension. Sensitive confirmation, consent and credential forms
remain native.

An action has a stable identity and an optional bounded typed payload from the
currently accepted view. Inputs and controls may change private preferences or
transient feature state; business fields may populate a review draft but never
commit a core record on change. Compose existing host-owned capture and review
flows rather than restoring deleted manual core entry forms or bypassing the
unified conversation. Native confirmation, receipts and Undo retain their
meaning even if the initiating UI is scripted.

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

Current API 2 on-demand queries include `spending`, grouped paginated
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
package provenance. Record operations open the native detail, editor, guarded
delete confirmation or draft-review workflow for supported saved timeline kinds. Further migration
of other domain detail presentations and navigation remains work.

The Records day-index grant extends the existing record contract, not a
second timeline database. Confirmed timeline pages carry complete native
daily summaries and nearest matching dates; the same index powers a
bounded monthly calendar including empty days. Body can retain both Garmin
and weight rows on measured weight days. Draft metadata is independently
paged and pinned, regardless of the selected date and kind filters. The
extension controls layout, calendar, date/range navigation, grouping and
filters; native record edit/delete/review and statement import remain
ordinary confirmation workflows. `record-utility` opens the shared native
entry points and exact supported Garmin sync without automatic network
requests from calendar queries.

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

The state model is pure rendering plus event handling, not a permanently
resident JS object with stale capabilities. Settings and extension pages now
receive host-owned `api.state` (16 KiB), including transient control bindings.
A query chain stages state changes until its accepted terminal view; changing
mount scope or revision discards accepted state. Transient state never enters
backup. JSON private storage has a 64 KiB bound. Separately, `private_data`
declares versioned typed tables with bounded fields and composite indexes;
`private-rows` queries return exact paged results by a declared index prefix,
and `private-transaction` commits an owner-initiated batch atomically. The
current implementation stores each namespace as one bounded SQLite value
(1 MiB, 2048 rows) and evaluates the declared logical indexes over that
snapshot, rather than creating package-controlled physical SQLite indexes.
No arbitrary SQL, storage path or other package namespace is exposed. A named
custom record kind has stable identity, typed fields, date/unit semantics and
explicit owner actions; shared timeline/filter/detail contributions reference
the same persisted record rather than keeping duplicates. Keep current General
events behavior, including preserved historical units and archive semantics.

Storage migration is declarative, deterministic and bounded. A candidate may
add tables or optional fields, rename tables/fields or add required fields with
a typed default, while preserving existing rows and field types. Sample view
contracts are checked independently; the host checks compatibility against the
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

A fresh bounded invocation of `handle({type:"foreground-event",event})`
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

Generic model tasks are implemented through the default-off `model-tasks`
grant and `manifest.model_tasks`. Each task declares its instructions,
bounded scalar input and output schema, and output token limit. A direct
owner button action may return a single model effect, without preceding
queries or writes. Before any request, the native review shows the exact
instructions, input, response schema and configured destination. Send starts
one bounded, cancellable text-only `navi-assistant` call. The host checks the
result against the declared schema and current invocation lease. Revocation,
navigation, backgrounding, changed inputs or model settings discard late
results. The extension receives a typed `model-result` for terminal views
and transient state only, never credentials, raw provider responses or a
follow-on effect. Each checked call becomes a durable local conversation
receipt before the extension resumes. A separate later owner action may
prepare an ordinary record draft; business writes still require native
confirmation. Synthetic request and result samples are checked without
contacting a model.

AI authors extensions through inert, sample-checked package/revision proposals;
it never installs, enables, grants, selects a provider or changes live data by
a proposal alone. Extensions may register bounded tools for the shared
assistant subject to the same capabilities and request scope. Read-only tools
return named facts/results; any future proposal capability must reuse the
trusted draft and confirmation path.

External source tasks implement the allowlisted network boundary through
declared host adapters, not arbitrary destinations. Up to four
`source_tasks` require the default-off `source-tasks` permission.
The first source is `public-search`, reusing the owner's configured Brave
Search connection and existing fixed native HTTPS endpoint. A current owner
button supplies one bounded query; the native review identifies the exact
query and destination before explicit Send. The host makes one read-only
request, bounded in duration, transport bytes and typed result size, without
redirects, retries or script-controlled credentials. A checked result carries
up to five public search leads, with inert source URLs and explicit
truncation. They are unverified evidence, not facts. The continuation can
only update views and transient state. Cancelling, revoking, changing the
connection or losing the foreground lease drops late results. The script
has no ambient `fetch`, sockets, arbitrary URLs, credential access,
filesystem or device shell. Further source adapters need their own concrete
product permission and bounded typed contracts.
Generic file tasks implement the owner-picked boundary. An extension declares
up to four `file_tasks` and needs the separate default-off `file-tasks`
grant. A direct current button may request one task; native review names
the extension, file type and size limit before opening the system picker.
The host reads one selected UTF-8 text document, validates its basename,
suffix, byte limit and content, and delivers only `{name,text}` in a
`file-result` interaction. No path, persistent handle, URI, permission to
enumerate files or network access is exposed. The result can render views
or replace transient page state; a later separate owner action is needed
for a proposal or approved private write. Cancelled, revoked, stale and
malformed results are discarded. No live file content enters package
samples, audit or backup simply because it was read. Installation checks
synthetic request/result pairs without opening a picker. Device connections
stay native. Host-mediated event AI reviews, assistant tools and statement
importers remain useful. Additional external sources beyond public search
remain capability-specific work.

### Services And Composition

Extensions publish versioned, schema-defined read-only services in
`manifest.services`, with the default-off `publish-services` permission.
The consumer declares the exact expected contracts (including their source
projection) in its provider dependency; the existing explicit owner pair
grant records that complete dependency. A matching identifier alone is not
enough: service version, input/output fields and data source must all match.
Adding or changing published contracts requires fresh publishing approval, and
changing a consumer dependency requires a fresh pair grant.

A `service-call` query uses the same bounded Query continuation as native
queries. The handler receives typed caller parameters and, if declared, a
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
calls; the installed dependency graph rejects cycles, while the invocation
query-round budget bounds composition. The older named fact and event-kind
pair grants remain independent parts of the same dependency contract.

The current first-party proof is a checklist provider exposing an exact
per-day, per-status count with only a projected completion flag, and a
separate progress consumer reading that count through its reviewed pair.
Private item titles and identities remain in the owning extension. Broader
native service-source capabilities and nested service composition can be added
only with explicit scope and resource contracts.

## Execution, Trust And Lifecycle

Each invocation is a short deterministic step on a grant-filtered snapshot.
The host owns effect execution and returns a typed result to the same handler;
the script requests operations as data rather than using ambient capabilities.
All executable contributions now enter through `handle(request)`; kind-specific
validation belongs to the host. The API event/Query/Command protocol is the
starting point for the following target interaction model:

```text
mount / accepted user action / authorized foreground event
  -> validated scope + inputs + current state
  -> fresh bounded QuickJS invocation
  -> validated view/state/draft intent or typed effect
  -> capability broker (check grants and scope again)
  -> native domain / storage / navigation / model / service
  -> typed result event -> next bounded invocation
  -> accepted terminal view + permitted private-state commit
```

Keep the scheduler and capability families independent: adding a native query
or command should not create new scheduling or page-lifecycle code. Bind each
turn to extension identity, version, grants, dependency versions, selected
scope, mount/workflow lease, state and relevant committed-data revision. The
host authenticates a UI action by its accepted tree and ticket; a script or an
install preview cannot fabricate an actual owner action. Do not copy private
storage into other namespaces or persist intermediate query state before the
current chain succeeds. Each turn and complete chain has explicit time, memory,
step/output, query, command/draft, storage, model and network budgets. The
current runtime allows one effect per step and up to four query rounds; changes
to limits require evidence. Slow services do not block the UI; cancellation or
revocation stops further effects and makes late results inert. Hidden or covered
pages lose their interactive lease. No mutable interpreter globals survive an
invocation. Restart/backup restore cannot repeat side effects.

Permissions are narrow, declared per package and granted explicitly where
needed; new sensitive permissions start off. The actual capability broker
checks them at every boundary, not merely at installation or in the UI.
Treat package code and model-generated code as untrusted, including bundled
packages for runtime authorization. No direct schema access to core tables,
native FFI, shell, unrestricted network or secret retrieval. Audit identity,
permitted scope, operation and outcome locally without exposing credentials or
unnecessary sensitive values. Isolate errors to the contribution, show recovery
and disable repeated failures. Critical shell and recovery continue independently.

Keep one embedded QuickJS engine; do not add a WebView/server runtime, second
JS engine, native dynamic plugin loader, backend, account system, marketplace
or Sync. Physical-device resource and lifecycle acceptance remains a release
gate. The owner-authorized exception for the 0.31 release candidate is
recorded in the roadmap.

## Authoring And Packaging

Each independently authored package separates static identity, version,
permissions, dependencies and contribution declarations in `manifest.json`,
the runtime handler and modules in `src/`, and named typed fixtures in
`contracts/*.contract.ts`. The manifest owns the extension version. Validate
style with Biome and compile with the pinned NSH compiler. A pinned esbuild
linker bundles the emitted JS into one private script exposing the handler;
the separately bundled fixtures supply synthetic inputs and independent
expected results, with no dependency on the runtime implementation.
The portable `.nwx` installer is compact JSON with required fields
`format: 1`, `manifest`, `script` and `contracts`. The format version is
separate from the host API version. Every contract has a unique ID and a
discriminated type-specific case; the host uses the same checked contracts
for previews, installation and activation.
The same checked output is used
by built-in packaging, file installation and AI proposals; do not maintain
hand-edited generated installers or hidden first-party APIs. Package format and
host API are checked before runtime dispatch. New capabilities must be reflected in the
SDK types, validation and AI authoring contract together.

The intended developer workflow is one independent source package per feature,
with sample fixtures for initial render, controls, actions, query replies,
permission-denied states and expected drafts. Develop toward an extension
studio/preview with contract diagnostics, native visual previews in both themes,
local development reload and bounded audit traces. Live-data execution is a
separate owner-reviewed action; sample checking never accesses user records or
performs effects. Version history, grant review, update/rollback, disable,
export and data/backup management stay available in native extension management.

## Feature Ownership And Migration Acceptance

Migration must preserve the current Product Scope behavior and data semantics.
A demonstration of one card or aggregate is not acceptance for a complete
replacement page. The following matrix describes target ownership and the
conditions for adopting a provider as the normal feature implementation; it is
not delivery order and does not authorize additional product features.

| Feature area | Target extension responsibilities | Native authority and acceptance |
|---|---|---|
| Today | Daily layout, spend/intake overview, health/vitals, recent records, event/suggestion composition | Clock and daily facts, record detail/capture and device status; today only, missing observations and pending drafts stay explicit, all existing entry points remain usable |
| Records | Timeline, date and kind filters/calendar, row/record-kind presentation, drill-down actions | Typed date-bounded record queries, draft and saved-record detail/write contracts; all confirmed kinds and pending drafts appear without duplicate records |
| Assets | Net-worth overview/trends, accounts, holdings, allocation presentation, value and object detail pages, actions | Ledger and complete portfolio/FX/holding computations; preserve exact balances, missing rates, quote/cost basis, history and account/trade draft entry; native confirmation and object recovery remain available |
| Review | Period selection and composed finance/health/event summaries, comparisons, charts, notes and AI reading | Complete-period calculations, fact provenance, selected interval, precise attribution; preserve all current sections, note and AI consent/retry behavior |
| Finance workflows | Importer packages, mapping/enrichment suggestions, budget and domain proposal presentation | Exact row decoding, duplicate review, balanced postings and atomic import/confirmation/Undo; currently supported native readers remain usable until equivalent checked implementations exist |
| Health workflows | Meal/nutrition and weight/body insights, Garmin display, habit/event analyses | Existing `navi-health` repositories and calculations, recognition review, Garmin and scale native adapters; keep original measurement/food provenance, missing days and hardware/error recovery |
| Conversation integration | Feature tools, structured proposal intents and optional feature-specific AI tasks | Shared conversation, memory, consent, configured providers, bounded assistant execution and native confirmation |
| Extensions and system | Package configuration and extension-specific pages | Native shell owns global settings, permission review, package manager, device/credential forms, backup/restore and emergency fallback |

The current first-party providers are `today-overview`, `records-overview`,
`asset-overview` and `review-overview`. Asset history, valuation maintenance
and recorded net-worth snapshots have independently selected feature providers.
These are bundled defaults in the semantic provider registry; alternatives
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
4. Extensions cannot corrupt domain truth or bypass user consent. Integration
   and contract tests cover malformed/ungranted input, revocation and stale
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
