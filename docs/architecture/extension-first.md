# Extension-first Architecture

Status: active target architecture, authorized 2026-12-06.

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

NaviWealth will implement most user-facing features as TypeScript extensions
running in the app's existing bounded QuickJS runtime. First-party bundled
features, owner-installed packages and AI-authored packages use the same SDK,
capability checks and native renderer. Adding a product feature should normally
mean authoring or revising an extension, without requiring a new APK once the
necessary host capabilities exist.

The Rust application is a small, reliable shell and a provider of native
services. The financial ledger, holdings, valuation, nutrition and health
calculations remain authoritative Rust models. Moving a feature to an extension
means moving its presentation, workflow, composition and feature-specific logic,
not porting the accounting or health domain into JavaScript.

The previous add-on model remains useful for smaller contributions, but fixed
mount points alone cannot support complete features. API 2 is the breaking
platform contract; there is no API 1 adapter or parallel compatibility runtime.
This does not remove the requirement to preserve confirmed domain data,
provenance and recovery. Do not use a package API break to delete user records.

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

The target is first-party extension implementations as the normal providers of
core product pages after coverage and device acceptance. A package that covers
only a subset may be offered as an explicitly selected alternative, but must
not silently replace complete native functionality. The shell retains a
built-in default/recovery path independent of executing a package; the owner
can restore it directly from the tab. Disabling, uninstalling, incompatible
updates, missing dependencies or a failed provider must never prevent access to
records, Settings, backups, the conversation or extension management. Retain
existing complete native pages until their functionality has been accepted in
the extension-owned replacement; after acceptance, keep a reliable recovery
surface rather than developing duplicate feature implementations.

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
foundation for this tree, not a second rendering system.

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
snapshots remain useful for cheap passive contributions; they are not a
separate compatibility API or a reason to deliver full databases into scripts.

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
or Sync. Execution remains gated off in release builds until physical-device
resource and lifecycle acceptance is recorded.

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

## Review Provider Increment

`review-overview` is the first dedicated TypeScript Review tab provider.
It controls calendar week/month selection, bounded historical navigation,
native currency selection, summary/compare presentation, health series
charts, visible event aggregates and period notes. The default-off
`read-review` grant requires an explicit `inputs.review` declaration
of sections and maximum periods back. The `review-summary` query returns
only those typed sections, with complete native totals, exact minor-unit
strings, measured-day averages, explicit missing values, a comparable
finance interval and the full prior health/event period. The native
calculation remains the authority; no script gets raw finance or health
record lists from this query. A package may explicitly add `finance_details:true`
under that same declaration. This widens the owner-reviewed grant to paged
category identities, holdings and selected income/spending/bookkeeping record projections;
updating from summary-only requires fresh authorization. `health_details:true`
separately discloses up to 90 days of date-specific weights and body-fat
estimates, weight goal, and Garmin measurement counts and sync status.
`event_details:true` discloses complete paged visible event kinds, original
record values, dated times, recorded labels and exact record identities.
`event_associations:true` additionally requires both Events and Health and
authorizes native selected-period sleep comparisons for a chosen event.
Each expansion requires fresh owner authorization.

Same-package Finance, Body and Events routes receive the exact selection.
Finance displays category comparisons and monthly cash flow, with source/use
buckets conserved by the native checked calculation. The currency-aware
Sankey renders exact minor-unit labels; amounts outside chart geometry's
range remain available as an exact table. Body presents daily measured
nutrition and weight with a marked, interactive calendar. Events display
selected-kind daily trends with their originating package label. All three
routes use the same typed query and the normal extension page stack.

Direct owner `open-review-category` and `open-review-day` commands validate
section grants, current action lease, selected period and real expense or
measured-day records before opening native record detail/edit workflows.
Calendar day actions are generic accepted-view buttons, not callbacks into
arbitrary script; marks also work for weight-only days with no intake value.
The focused Records route does not change the selected Records provider.
Finance's same-package breakdown route pages complete category lists and
investment/opening/adjustment attribution rows through `review-finance-detail`.
The complete summary is independent of page size, and net-zero recorded
categories are distinct from absent categories. Ordinary income and spending
record rows exclude investment sources and retain their native currency; they
are not a converted attribution subtotal.
Missing rates suppress partial CNY attribution. The provider organizes budget
progress with an exact caption and calendar-paced reference marker, and the
six economic/bookkeeping contributions; `open-review-finance`
validates the exact selected period and current object before opening the native
budget editor, spending list, dated asset trend, missing FX, holding or record
workflow. No separate native Finance detail page is needed by the provider.
Body uses `review-body-detail` for the selected period and a 30/90-day
trailing window ending on that period's last day. Native seven-day means,
actual weigh-ins, known/missing change, goal distance and dated composition
estimates stay separate; algorithm IDs are stable across 30/90 switching.
The same-package trend route renders one selected curve at a time and uses
the reusable native inspectable sparkline (reference line, exact date readout,
expand and recorded-point connection). Missing measurements stay null.
Garmin recovery averages disclose per-metric measured-day counts, current and
prior coverage, connection status, progress and typed failure. No query sends
network requests. `open-review-body` validates a current owner action for
native weight detail, goal/profile/connection settings and exact supported
current+prior Garmin sync. The provider needs no separate native Body page.
Events uses `review-event-detail` to page all visible kinds and the exact
records for a selected owner/kind, optionally filtered to a selected day.
Weekly/monthly aggregations retain the native value semantics; actual record
rows retain the original typed value and recorded labels. Direct
`open-review-event` validates the current owner, kind, identity, day, grant
and action lease before opening the native saved-record sheet. The native
association calculation compares measured sleep only on days with and without
the selected event log. Each group needs at least two measured days; missing
logs are not evidence of event absence, and the result is not causal.
Other extensions' Review contributions mount through the typed
`review-contributions` node (once per ExtensionPage). The host uses the
selection's calendar dates, independently evaluates each provider's existing
grants and owns its actions. The parent does not receive child outputs; preview
is inert and nested composition is rejected. The child mount expires with the
parent's accepted view, current grants and visible scope.
Notes use the selected-period summary's complete original dated text.
The provider chooses a day and renders all retained lines; the direct
`open-review-note` command opens the existing native editor for exactly that
day (including a new or empty note). The host owns saving and deletion.
No extension gets a direct note-write API.

The explicit `reading_details:true` declaration requires Finance, Health and
Events and widens the owner-reviewed grant to saved, fact-filled AI readings
and the associated direct owner actions. `review-reading` returns the selected
period's typed empty/in-progress/preparing/idle/running/failed/done status.
Done content is paged as bounded body/claim/note chunks, cited fact labels and
values, and indexed follow-up questions. Native generation uses the existing
complete-period fact collector and checked citation parser; only a direct
Generate action followed by native destination consent sends a request.
The extension cannot provide figures, instructions or raw model replies to
that workflow. Stop cancels the native run. A fact action opens the stored
calculation; follow-up and arbitrary question actions open an unsent
conversation carrying the exact dates and currency. A nonblank note prefix
requires the Notes section and explicit native confirmation of the selected
period's last actual date and note content. The owner can cancel without
changing data.

The `open-review` command retains native recovery at the same selection.
Back returns to the extension detail and overview with the selection intact.
All Review presentation chapters use the same selectable extension provider;
native Review remains the default and recovery provider until device acceptance.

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

The initial API 2 proofs, `budget-spending` and `asset-overview`, validate
full-tab ownership and the native effect boundary. Assets now owns the
grouped cash/holding/debt overview, full subtotals and allocation dimension
and paged member presentation, archived accounts and closed holdings.
The independent `asset-history` provider owns all estimated valuation periods,
exact Review comparisons, missing-rate and attributed change detail pages.
Native valuation and asset-entry confirmation remain shared workflows.
An independently selected `valuation-maintenance` provider owns prices,
rates, exact historical Review/missing-date intervals, dated revisions and
audit presentation. Related semantic entries share one feature-family
selection and grant; native saves and refresh
remain shared operations. `recorded-net-worth` owns the immutable snapshot
archive independently of the main Assets provider; the kernel preserves
actual capture revisions, missing-FX gaps, and original valuation inputs
through bounded presentation queries. Account detail uses the exact semantic account entry, independently
approved history and native editor actions. Holding detail follows the same
semantic resolver with independently approved price/trade history, sparse
actual-date charts, native owner tasks and contribution composition.
The dedicated
`review-overview` owns the Review presentation chapters, while
`records-overview` owns the timeline, calendar, focused day, filters,
complete daily totals, pinned drafts and shared native record actions.
The selectable `today-overview` owns daily presentation using the dedicated
`read-today` projection and one-day Records query. The host retains exact
domain aggregates, latest dated body evidence, pending confirmation, event
quick logging, independent Today contributions and hardware/settings actions.
These remain selectable until their feature/device acceptance gates pass. The
installable health overview exercises date-scoped health queries and weight
proposals. All twenty-three package installers use the same SDK and validation.
Further migrations must close actual capability gaps through the shared
platform rather than obtain private access to app internals.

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
