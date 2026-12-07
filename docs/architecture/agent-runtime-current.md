# Agent Runtime Current Architecture

Status: active native-runtime implementation reference.

## Document Contract

Owns the implemented runtime boundaries used by NaviWealth: recognition and
the general assistant share pinned pi-rust through `crates/navi-assistant`;
app extensions run in the separate bounded QuickJS kernel. The
[Extension-first Architecture](extension-first.md) owns the target architecture
and feature ownership. Source and contract tests are authoritative for exact
current APIs. The former Agent Runtime
submodule and its protocol/client crates have been retired.

## Unified Conversation (2026-11-28)

The owner authorized ongoing conversation, cross-task memory, web research and
multi-step tasks. The embedded assistant uses `rpi-agent` and `rpi-ai` from
[pi-rust v0.29.0](https://github.com/bigfish1913/pi-rust/tree/v0.29.0), pinned to
`6d697126b4149fd1fd69d4c741c6103b37ddc615`. The app does not embed pi-rust's CLI,
TUI, native (`cdylib`) extension loader, shell tools or a remote WebView/server
architecture. The app-level extension platform authorized on 2026-12-05 is
separate; see [App Extensions and the Assistant](#app-extensions-and-the-assistant).
`rpi-harness` is deliberately not required: host SQLite stores the conversations
without pulling the harness's desktop-tool dependencies or its optional
`rusqlite 0.31` backend into the app's `rusqlite 0.43` graph.

| Layer | Authority |
|---|---|
| Provider adaptation and Agent loop | `crates/navi-assistant/` over pinned `rpi-agent` / `rpi-ai` |
| Source-bound conversation summaries and provider context projection | `crates/navi-assistant/src/compaction.rs` |
| Reactive state, consent, cancellation and proposals | `apps/nsh-client/src/data/assistant.rs` |
| Read-only records, memory retrieval and proposals | `apps/nsh-client/src/data/assistant_tools.rs` |
| Complete-period financial and health summaries | `apps/nsh-client/src/data/assistant_analysis.rs`, domain Review and attribution functions |
| Durable composer, image selection, question staging and inline record reviews | `apps/nsh-client/src/data/assistant/conversation.rs` |
| Structured proposal validation | `apps/nsh-client/src/domain/record_proposal.rs` |
| Optional Brave Search and bounded public-page fetch | `apps/nsh-client/src/data/assistant_web.rs` |
| Sessions, messages, native replay history and approved memories | `apps/nsh-client/src/data/assistant_store.rs`, migrations 22–27 |
| Conversation, history and memory UI | `apps/nsh-client/src/pages/assistant.rs` |

The NSH conversation consumes native pi-rust `AgentEvent` message snapshots
and tool lifecycle events. The UI coalesces adjacent streaming snapshots and
shows provider-visible thinking. Run details render the native `AgentMessage`
history, including each tool result's original call ID, name and outcome.
The bounded view (32 steps and 2 KiB per thinking block) is derived in memory.
Opaque signatures, raw tool arguments and provider error bodies are excluded
from the view. Schema 26 display summaries remain readable. On explicit retry,
schema 27 moves the replaced native turn under its original display message in
the local session. Encrypted backups retain those attempts. Only the active
native history is used for continuation and context summaries.

The former assistant and plus-record actions open one conversation page. Opening
continues the most recently selected session; an explicit New conversation action starts
another. Text, image attachments, questions, editable record cards and saved
receipts share this timeline. Unsent text and attachments belong to the session
and survive switching, closing and restart. Record writes still require the
owner to confirm the complete review batch.

The model profile selects Anthropic Messages, OpenAI Chat Completions or OpenAI
Responses. Destination-scoped v2 consent covers submitted text/images, local account
context, recalled memories and requested records; older assistant consent does
not grant the expanded scope. Unsent typing remains local. The runtime preserves native message/tool-call
identity for subsequent turns; the host binds saved history to the model
destination. Context selection bounds serialized model input to 120,000 UTF-8
bytes while keeping native text and tool history. Persisted native image blocks are
replaced with explicit image-omitted text at every checkpoint, including the
pre-network checkpoint, summary update, cancellation and final result. The host
keeps normalized photo filenames on display messages and reattaches only the
images selected for an explicit request. Requests allow at most four images,
2 MiB each, with a separate serialized wire budget. Image bytes never consume
the 4 MiB durable session budget.
On an explicit new turn,
an over-limit context may summarize earlier complete turns using the same
configured model, retaining the two most recent prior user turns when possible.
At most two summary calls take input chunks of at most 64,000 serialized bytes
(or the lower configured context limit). Summaries contain at most 12,000 UTF-8
bytes and are quoted as untrusted user-context data, never system instructions
or approval. They are reused while the resulting context fits. Failed or
impossible compaction falls back to whole-turn trimming with a visible notice;
exhausting the shared deadline stops the task. Saved memories provide explicit
cross-task recall separately.
An individual complete turn larger than the summary input limit is not split
or skipped over to pretend it was summarized. That prefix keeps falling back
to trimming; full-history search and multi-part oversized-turn summarization
are separate future work.

`ContextSummary` binds its covered native message prefix to a SHA-256 digest.
The boundary cannot split a turn or leave an unresolved tool call. Prefix
validation uses canonical native serialization with the same image redaction; old summaries remain valid
when later messages are appended. The host saves summary and full history
together on `SummaryUpdated`, including the current submitted user message.
Startup/restore validates the pair without requesting a summary or executing
past tools. Neither a summary nor its generation writes approved memory or
changes pending proposals. Summary streams have no tools, share cancellation
and the task deadline, and reject tool calls, truncation and oversized output.

Each submitted run is cancellable and bounded to eight model requests and 150
seconds. Provider setup and stream reads select cancellation directly, and the
host drains queued display events without rebuilding the UI after Stop. Only
fixed diagnostic codes cross the provider boundary: authentication, permissions,
quota/rate limits, HTTP/network/TLS, image support, incomplete or empty streams,
truncation and protocol errors. The UI provides a localized hint and code/version;
upstream response bodies and secrets are never retained in diagnostics.
The host registers only its declared tools. Record reads are
date-bounded and paged; aggregate tools use complete snapshots and the domain
Review calculations, with explicit period comparisons and missing data.
Memory tools retrieve approved facts or create a pending proposal; they cannot
save a memory directly. Structured record proposals are bounded to ten cards
and 80,000 serialized bytes, validated through the capture parser. A proposal
creates or revises a `capture_drafts` row and its session message reference in
one transaction; it does not save a business record. The timeline reads the
authoritative draft by `Message.capture_id`. Model-supplied approval/evidence
is rejected; account evidence remains host-marked inferred. Revisions bind to
the exact draft snapshot offered to the run, and submitted messages retain their
explicit revision target for retry. `Message.record_targets` is written in the
same transaction as each proposal/revision; retrying the same request and target
returns the existing outcome instead of applying relative edits twice. The
pre-request `history_start` preserves completed native turns when retry follows
a failure during summary preparation, before the new user turn was appended. Pending question choices are durable,
unselected by default, and checked against the exact pending question identity
before an explicit submission. They are UI proposal identities; provider-native
tool-call identity remains the runtime's responsibility.

Local review owns final atomic business writes and guarded Undo. Confirming or
discarding creates a durable `RecordAction` receipt with the reviewed record
snapshot; undo updates its status. The business write, draft consumption and
receipt update share the same SQLite transaction. A receipt-storage failure
rolls back the entire save or undo. Saved/discarded/undone cards remain in their
original timeline position. Durable receipts do not restore an expired Undo
capability: guarded undo data remains process-local. Legacy pending structured
proposals migrate into linked reviews without sending a request or approving
records; legacy text proposals remain readable as unsent drafts.
Public web content is data, never a grant of
tool permissions. Search needs a separate owner-provided Brave API key, kept
in app-private preferences and excluded from backups. Fetch rejects non-public
destinations and bounds redirects, DNS/network work and response bytes;
JavaScript execution, authenticated browsing and PDF parsing are unsupported.

SQLite holds display messages and image references, unsent composer state,
serialized runtime history, pending questions/proposals, model destination,
record receipts, confirmed/dismissed action outcomes and status. The latest
host outcomes accompany later prompts so an old tool result is not mistaken
for a still-pending proposal. Native replay history is structurally validated
before loading or restoring it. Serialized conversations are capped at 4 MiB
each and 32 MiB in aggregate while the host loads full histories; old chats can
be deleted to free space. Startup marks `Running` sessions `Interrupted`
without executing a request or tool. Deleted sessions cannot be resurrected by
an old worker. Memory provenance can outlive its source conversation. The host
invalidates active work before restoring a backup. Schema 22+ snapshots include
assistant tables; restore validates them before replacing anything, resets
running state, and leaves proposals unapproved. Schema 25 snapshots also include
only capture drafts linked by conversations, plus their referenced photos.
Restore validates IDs, references, record values and photo names before atomic
replacement. Photo collisions remap every session/draft reference; missing
incoming photos receive fresh unavailable filenames, so an unrelated existing
file can never become evidence. Older backups remain readable; pre-assistant
backups preserve current assistant tables and linked drafts. Deleting a session
removes only unshared pending drafts, never saved business records or approved
memories. Photo cleanup includes session messages and unsent attachments.
Memory proposal confirmation and removal from the pending list are one transaction.
Schema 23 marks the new structured proposal JSON format without changing table
columns, so older apps reject newer backups before interpreting those bodies.
Schema 24 similarly marks source-bound summaries in session JSON. Existing
sessions without a summary remain valid and old backups are still accepted.
Schema 25 marks unified composer, image, question-answer and receipt fields;
older sessions deserialize these additions with empty/default values.

Review readings and model connection tests use the same pinned provider
libraries through a separate text-only single-turn API described below. Android target checks are compilation
evidence, not evidence for physical-device TLS, lifecycle or background behavior.

One pinned-provider limitation: keyless OpenAI Chat sends no Authorization
header, while the v0.29.0 Responses adapter needs an explicitly empty header
to suppress its environment-key fallback. A gateway rejecting empty headers
needs an explicit configured key or a future upstream adapter fix. The app
never silently borrows provider credentials from the process environment.

## App Extensions and the Assistant

Authorized on 2026-12-05; extension-first direction authorized 2026-12-06. Extensions extend
the app, not pi-rust. [Product Scope](../product/product-scope.md#extension-platform)
owns what they may do; [Extension-first Architecture](extension-first.md) owns
the target design. This section records the current executable contracts.

The mixed NSH application mounts the four bundled tab providers and the three
asset feature providers as native TSX components. The Rust `NativePages` module
handles their direct typed domain queries, commands and revision accessors.
Only the matching bundled package revision selects these compiled components;
an independently installed revision supplies its own native module. NWX
format 2 uses `{format:2, manifest, script, contracts:[]}`, with `script`
containing a compiled standalone ES module exporting `Page`. It accepts
the `extension-page` slot, including semantic tabs and declared feature
routes. Metadata is checked at package review, but the module executes only
after the owner confirms installation and opens a page. The engine's source
resolver loads the exact staged revision; normal NSH imports, signals and
components work in the main application runtime. Native modules are trusted
code, not isolated from the app. The direct query and command service still
checks the manifest, grants and native domain context.

The remaining API 2 package contracts below govern legacy contributions and
non-page handlers until their migration is complete.

A local `.nwx` file is compact UTF-8 JSON with four required fields:
`{format:1, manifest, script, contracts}`. The installer format version is
independent of the host API and the extension's own release version. Each
entry in `contracts` is a tagged `{id, type, case}` object. IDs are unique
within the package; `type` is `view`, `import`, `hook`, `enrichment`, `tool`,
`event` or `service`, and `case` contains the corresponding typed fixture.
The same package parser checks active and archived revision identities
during loading, review, export and restore for both active formats.
The manifest declares host API
`"2"`, identity, version, slots, permissions, optional `page_tab` and named `routes`, typed
`record_kinds`, optional `draft_kinds` and statement `importer`. A package with only record kinds may declare an
empty script. Record kinds own their native
Today, Records and Review mounts without needing a scripted renderer.
View contracts contain a slot, an input snapshot, optional interaction
event and the exact typed expected outputs. The host checks all declared entry
points and contracts against package data before install review and on every
enable. Beyond the base eight view samples and existing one-shot-family
allowances, up to eight additional samples may exercise exact declared
semantic routes other than the first declared entry's route. The package
byte cap (256 KiB, with at most 128 KiB of script) and per-invocation limits
still apply. Contract identities appear in diagnostics.
Installing is a separate owner action that commits the package and grants
together. No live snapshot is supplied during review.

Schema 55 marks the strict package-body format in SQLite. An incompatible
installed package remains inert and its original bytes are retained until
the owner reviews a replacement. Management offers bundled replacements;
other packages can be reinstalled from a current-format file. Replacement
requires fresh grant decisions (including inbound dependency pairs) and
preserves retained extension data under the existing schema checks.
Unreadable archived revisions are removed only
as part of the confirmed replacement. Native screens remain available.
Restore rejects a backup containing an invalid package body atomically.
Ordinary encrypted backup exports also reject incompatible active or archived
package bodies; replace those packages before exporting. The private
pre-restore safety snapshot preserves the original bytes even if they cannot
be restored by the current package gate.
Unreviewed assistant proposals with incompatible packages are discarded on
local startup without discarding the conversation or unsent composer text.

First-party extensions are authored in independent TypeScript packages under
[`extensions/`](../../extensions/README.md). They use the shared API v2
declarations, ordinary TypeScript modules, NSH's pinned native TypeScript
compiler and a pinned build-time esbuild linker. Each source package keeps
declarations in `manifest.json`, runtime modules in `src/` and independently
authored typed fixtures in `contracts/*.contract.ts`. Contract modules are
bundled separately and cannot import the runtime source; they contribute
only pure data to the installer, never to the runtime script. `.nwx` is the generated
installer, not editable source. Biome enforces formatting and static analysis. Built-ins use those same generated
packages. The linker consumes emitted JavaScript, not source TypeScript; only the
package and SDK modules can be linked. The native NSH application bundle and
its runtime globals are not part of the extension sandbox. CI checks that every committed installer is
current; Rust builds do not require TypeScript tooling. TSX packages compile
through the same NSH compiler, with the shared pure-data JSX factory in
[`sdk/ui.ts`](../../extensions/sdk/ui.ts). Function components and conditional
children produce the existing typed view nodes; no React or DOM runtime is
loaded and only `handle(request)` is global.

### Extension-first page and interaction contract (API 2)

The shell retains Today, Records, Assets, Review, Settings, the conversation
and recovery. A bundled or installed package declares `page_tab` for one of
those four tabs together with `extension-page`. The four first-party tab
packages are bundled defaults. Selecting an alternative is a device-local
presentation preference changed in extension management. The same
`handle(request)` receives `Scope::Tab { tab }` instead of `Scope::Page`.
The kernel checks the declaration against the exact scope. An unavailable
alternative resolves the built-in provider; an unavailable built-in shows
the shell's recovery surface. A covering page or hidden tab ends
the current execution lease, but a retained mount can keep its transient state
for Back.

In API 2 script handlers receive `api.event`: null for rendering,
`{type:"action",id,payload?}` for an actual accepted button, or
`{type:"query-result",id,query,value}` for a typed host reply. The optional
button payload is bounded and comes from the accepted tree, never the caller.
Each script turn still runs in a fresh bounded sandbox. Button IDs are validated unique across the
accepted tree; install previews are inert. The app binds every tap to the
current provider, scope, lease, grants, package revision and accepted output
ticket. It serializes work per extension and discards superseded effects and
results. An interaction can return at most one effect at each turn; at most
four query rounds are allowed, and intermediate private storage does not become
visible before the accepted terminal output.

Effects form a typed Query/Command bus. The runtime schedules both uniformly;
new capabilities do not introduce another callback or execution lifecycle.
`spending` returns complete signed CNY spending total and at most 64 largest
category sums from `navi-finance`, full category count, exact integer strings,
within the declared transaction window and current Review interval. `portfolio`
requires `read-portfolio` (off for new owner-installed packages). The request carries independent
`accounts`, `holdings` and `debts` page requests `{offset,limit}` (limit 1–16,
u32 nonnegative offset). The reply carries complete current-day native CNY
totals, nullable cash/holding/debt subtotals with excluded currencies,
known unrealized gain and unavailable count, archived/closed counts and
three typed row pages. Unknown balances are not zero. Native valuation
order, quote/cost basis and dated FX/quote sources are retained. Totals
never depend on which page is read; the portfolio result bound is 96 KiB.
The exact comparison within the last 30 days keeps its actual complete
endpoints, not a partial or zero-imputed valuation. The live quote refresh
status is a separate fact; a valid owner retry invokes the bounded existing
foreground scheduler. Missing-currency actions revalidate the current
portfolio gap and open the exact valuation-maintenance pair.

`portfolio-allocation` exposes the same native positive-asset distribution
by type or currency, with exact CNY amounts and integer tenth-percent
shares, excluded currencies and liabilities kept outside the denominator.
Select a slice key and bounded member page; null key returns only the
summary. Account and holding native identities and amounts are preserved.
The owner-only `open-account`, `open-holding` and `open-asset-tool` commands
revalidate their native targets and open the existing workflows (including
unsent asset entry, import, archival, prices/rates and valuation history).
Queries never trigger price retrieval or confirmed writes.

The standalone `read-account-details` grant requires
`read-portfolio` for the exact account detail capability. The semantic Assets
entry `account-detail` declares one text account ID parameter; native account
links resolve the authorized provider, otherwise the provider recovery surface.
The scoped `account-detail` query returns current and opening facts, 31
dated exact balances, complete independently paged transaction and check
history with correction provenance. It cannot substitute another account.
An independently granted AccountDetails contribution can read only its
native account scope. One `account-contributions` node composes those
providers without giving their data to the parent. Owner-only
`account-action` delegates balance/check/backfill/edit to native editors,
unsent recording to conversation, and exact-account receipt opening to
the native record owner. Confirmed rename retargets the semantic account
route; cancellation returns without changing the account.

The independently approved `read-holding-details` grant uses the same
semantic asset entry resolver and native contribution leases as account
detail, but is restricted to the exact holding scope. `holding-detail`
provides native quantity, unit cost, quoted or cost valuation, realized
gain/dividends and closed-position facts, listing and quote provenance,
period-bounded complete independent price/trade pages and at most 90
actual dated chart observations (96 KiB holding-detail result bound). The inspected sparse sparkline preserves
nonconsecutive date geometry; larger histories remain fully paged.
`holding-action` delegates manual-price, holding edit, listing picker,
existing trade receipt/edit/delete/Undo and unsent trade recording to
native workflows. Explicit owner refresh calls the native history queue
for the selected supported period and security; reading never fetches.
A `holding-contributions` node composes independently granted exact-scope
providers without exposing their data to the parent.

All selected providers use one device-local registry (`extension.providers.v3`),
keyed by the four tabs and independent feature families. Semantic subroutes
resolve the same owner's choice, validate their declarations and required
grants, and otherwise show the provider recovery surface. The seven
bundled defaults are Today, Records, Assets, Review, asset history,
valuation maintenance and recorded net worth. Fresh bundled providers receive
only their declared read grants; imported packages and expanded access need
owner review, and revocations remain effective. `valuation-maintenance` uses the `read-valuation-records` grant and
exact `security/currency/section` feature parameters. The native resolver
handles global valuation source, holding price history and current FX
links, including the exact retry route when the provider is unavailable.
The typed valuation queries disclose complete paged rates, listing/date
groups, their actual OHLC versions, and audit records. Scoped security
pages cannot query global history or rates. Rate data includes exact
scaled observations, current/historical request status and affected names,
with a bounded actual-dated chart projection; the rate result cap is 96 KiB.
Native archive and rate status dependencies participate in accepted-result
identity. Direct owner commands mount the native rate editor or request
the existing native rate transport; no query fetches or writes.

The optional `historical-rate` semantic entry belongs to that same valuation
family, not a second owner preference. Its exact route tuple is
`{currency,from,to}` (USD/HKD and canonical inclusive dates). Native Asset
changes links preserve their contiguous missing-date span; both native and
extension Finance Review preserve the prior close through the last elapsed
day. `historical-rates` derives its interval solely from the feature scope.
It pages actual in-range observations with one preceding effective rate
when needed, leading missing dates, and one subsequent observation only
when the interval is entirely missing. General valuation and historical
queries/actions cannot cross scopes. Owner navigation retains the native
backfill with a ten-day earlier opening allowance and yesterday-clamped
request status. Owner correction uses the same native rate task with an
exact date bound; retry and recovery derive their scope from the route.
Accepted results track only saved rates and archive/request freshness.

`net-worth-snapshots` uses the same standalone semantic feature resolver,
with a separate `read-valuation-snapshots` grant and an empty
route parameter map. `snapshot-history` reads only immutable dated
observation summaries, not the current ledger: complete capture revisions
are paged by actual capture time/ID, while each date's latest revision by
ID supplies the recorded chart and the paged missing-FX notices. The trend
contains at most 90 actual complete dated observations and retains the
native baseline rule (including YTD). `snapshot-detail` loads one validated
immutable body and projects separately paged original account balances and
holdings, captured rates and provenance; raw journal, trades and complete
calculation inputs never enter the script. All amounts are exact strings,
including partial known net worth. Accepted results track the snapshot
revision rather than current ledger/market edits.

The independent `asset-history` default provider requires `read-asset-history`
and the exact `{from,to}` route (both empty for ordinary navigation, or the
original comparison dates). Its six complete calendar windows and exact
comparison use `Book::valuation_range`: no pre-record dates or partial
net worth are invented. `asset-history` supplies bounded sampled complete
trends, actual daily pages, exact baseline/latest/change, and paged missing
FX/error spans. `asset-history-breakdown` attributes the selected actual day
against the native period baseline, with exact contribution/member pages.
Owner actions open validated native rate, holding and correction workflows,
refresh the selected history range, or navigate to immutable snapshots.
The semantic route preserves the selected period and comparison.
Archived accounts and closed holdings are semantic subroutes of the selected
Assets tab using `read-portfolio`; `asset-archive` pages the complete respective
list, including unknown balances and closed dates. Row actions verify current
archive membership before resolving the existing object detail and native
editor.

`portfolio-history` requires the independent default-off
`read-portfolio-history` grant and `inputs.portfolio_history_days` (1–366
inclusive calendar days); widening the declaration requires fresh approval.
An individual query is at most 90 days within that window, intersected with
Review dates. Its typed response returns every requested date with
`basis: "estimated"`, `currency: "CNY"`, `net_minor` as an exact integer
string on complete valuations and null on `missing-fx` or `unavailable` days.
Missing currencies are explicit. The native calculation uses the complete
ledger, dated quotes and rates available on each day; dates before the first
record are unavailable, not zero. The query uses stored observations and does
not start market-data retrieval. Recalculated estimates remain separate from
immutable recorded valuation snapshots, accessible through the independently
selected feature provider.
The `health` query requires `read-health-series` and the declared inclusive
health series window. It accepts at most 31 requested days inside the grant and
selected Review interval, returns `{from,to,series}` with the same validated
health series as native snapshots, and distinguishes missing observations from
zero. Both the query and typed result are checked against the authorized scope.

The `read-today` permission is separately granted. A `today-summary`
query has no date parameter: it projects the host's current local day,
exact native-currency spending and nutrition, the latest dated body
observation, Garmin state and today's measurements, pending draft count
and brief labels, and setup/Review status. The immutable native snapshot
participates in the same accepted-result identity as other query inputs.
The owner-only `today-action` command delegates to existing native
workflows. One `today-contributions` node mounts independent Today cards,
suggestions and native event shortcuts under their own grants; the parent
script never reads the contributions. Confirmed timeline rows still use
the separately granted one-day Records capability.

The generic `records` and `record` queries use `read-records` (off for new owner-installed packages)
and `inputs.records: {days,kinds,day_index?}` (1–3660 inclusive days and an explicit
subset of `transaction`, `meal`, `weight`, `garmin`, `event`, `draft`). Wider
windows, added kinds or expanded day-index access require fresh approval. A list request specifies an
inclusive interval of at most 366 days, requested kinds, optional bounded
case-insensitive search and `{offset,limit}`; the same typed page contract
returns complete counts in descending day/time order, then stable kind/id.
The window intersects a selected Review period. Every row has an exact
`{kind,id,day}` identity, optional civil time, bounded title, typed summary
and available actions. `record` returns the same projection for one exact
identity. A transaction includes first eight own postings in their native
currencies, the full posting count and exact source; investment trade and
balance entries are ledger records rather than duplicated timeline rows.
Meal totals and measured weight/Garmin data retain native semantics. Extension
record source, event original kind and unit remain explicit. No missing
observation is fabricated; no raw file, private storage, draft text, transcript
or image handle is exposed. Draft rows are status/count summaries, not
confirmed records.

The explicitly declared and granted `event` category includes the event rows
that the native Records timeline displays, including other extensions' visible
records. It does not grant direct provider fact/kind access or another package's
private storage; those composition APIs still require their existing pair grant.

`record-action` accepts `{record,action}` only from an authenticated current
owner action, with the exact kind/date read grant. `open`, `edit`, `delete` and
`review` are checked against live record capabilities and identity. The host
opens the native detail/editor, destructive confirmation or existing draft
review. Neither a query nor a command commits business data by itself; native
confirmation and guarded Undo remain authoritative. Garmin is read-only,
events support open/delete, drafts review, and investment entries open their
native trade workflow. Native record overlays revoke the covered extension's
interaction lease without discarding its mount state.

The explicit `day_index:true` declaration extends this same Records
capability. The scheduler supplies one immutable native record snapshot
across query rounds. An indexed `records` response for confirmed kinds
adds complete daily summaries for its page dates (record count, native
per-currency spending strings, measured intake/weight and Garmin presence),
plus nearest matching dates before and after the interval inside the
authorized window. Totals come from all matching day rows, not partial
pages. The optional weights-only filter requires exactly Weight + Garmin
and retains both kinds on days with a weight. Search filters rows and
daily aggregates. `record-days` returns the same index for 1–42 consecutive
civil days, including empty days for calendar selection. The separate
`pending-drafts` query pages all granted draft metadata within the scope
independently of timeline filters; the confirmed timeline excludes drafts.
The `records` result alone has a 224 KiB bound covering maximal legal
16-row provenance, postings and daily index (conservative bound 211,444
bytes); other result sizes are unchanged.
Garmin's typed native state, coverage and supported current/earlier date
spans appear only for the Garmin category. No query starts a network pull.

`record-utility` opens the native unsent conversation, statement import,
selected Records tab or Garmin setup/sync (category grants required).
An explicit sync owner action validates the live connection, not-syncing
state and exact authorized supported range of up to 90 days. Semantic
`entry_points:[{kind:"records-day",route}]` declares the selected Records
provider's exact day entry with `day:day, filter:text` parameters and all
five confirmed kinds. The shell sends `all` or `transaction` from native
Today/Review navigation after rechecking availability, grants and date
window. Only dates outside the declared window retain a native focused-day
inspector; absent or unauthorized providers use provider recovery. An
extension Review day command pushes over its
invoking feature so Back returns to that feature. The selected provider
preference is unchanged.

The `private_data` manifest declares a positive schema version, up to 16
named tables, 32 typed fields per table and up to eight composite logical
indexes per table (each with at most four distinct fields). Field types are
text, safe integer, boolean, civil day and exact decimal string. Optional
fields may be absent or null. Each row is `{id,values}` and each value is
checked against its declared field. An entire row is limited to 3 KiB; a
namespace to 2048 rows and 1 MiB including its schema. This is distinct from
64 KiB JSON preferences and from typed shared events.

`private-rows` queries only the calling package's declared table, with a
named index (or null for row identity order), exact equality on a prefix of
its indexed fields, ascending/descending typed ordering and a standard page
of at most 16 rows. The reply echoes the request, complete filtered count and
bounded rows. The host validates each invocation against one immutable
namespace snapshot; changing it makes older actions and results stale. Reads
are available to declared view scopes, including record/account/holding
details. No raw SQL, database handle or other namespace enters the sandbox.

`private-transaction` accepts one to 32 insert, full-row update or delete
operations on a current owner action. Insert requires an absent identity;
update and delete require an existing one. The entire candidate is checked
before a compare-and-write SQLite transaction publishes it with its action
receipt. Failed or superseded operations commit nothing. A successful commit
refreshes the package's mounted views while preserving transient filters and
form state. A render or query reply cannot commit a private transaction.

Schema 34 persists one `ext_private_data(ext,body)` value per namespace,
including the normalized effective schema and all typed tables. Indexes are
logical declarations evaluated on the bounded snapshot, not package-controlled
DDL. Updates validate non-destructive schema evolution, including explicit
rename/default operations from a declared older version. Install, grants,
version archive and migration commit in the same SQLite transaction. A
rollback cannot downgrade a namespace or change its definition at the same
schema version; a code-only rollback retains data. Disable preserves data,
uninstall can keep a reviewed namespace for reinstall or explicitly delete it.
Backups validate schema/rows and active or retained package references before
atomic replacement. Pre-schema-34 extension backups preserve current typed
namespaces rather than reverting their package to incompatible older code.

The `propose-records` command requires the default-off `propose-records`
permission and an explicit manifest `draft_kinds` list (money, meal, weight,
trade, balance, price, note, account, budget). Adding a kind on update or
rollback requires fresh permission approval; a subset may retain the existing
grant. A direct accepted owner action can propose one to ten records in a
bounded batch. The shared structured [record proposal](../../apps/nsh-client/src/domain/record_proposal.rs)
parser validates the same domain wire as the assistant (exact major-unit decimal
strings for money, no attached image handles). Missing editable fields remain
missing; inferred accounts require ordinary review. The host creates the
editable card and its local conversation atomically, without a model request
or a business commit. `Draft.extension_origin` names the exact reviewed package
revision; confirmed money records use `Source::Extension`, meal records retain
explicit extension provenance and food estimates are not labeled as model
estimates. The existing Confirm and save and Undo remain authoritative.
Effects never replay on restore/restart; the general snapshot path remains a
cheap read path, not a parallel compatibility runtime.

The bundled `budget-spending` TypeScript package demonstrates query results,
period changes and budget proposals on an extension page or selected Review tab;
`asset-overview` composes independent cash, open-position and debt pages,
allocation by type/currency with paged member detail, a declared history
feature page and native maintenance navigation on the selected Assets
tab. Account and holding details have scoped semantic routes, complete
paged histories and native editor tasks. Page offsets, dimension and history period use transient state.
The native editors and confirmation workflows are independent of the default extension pages.
The installable `health-overview` package exercises date-scoped health queries
a user-entered weight proposal, and a declared day detail page using a fresh
query. It uses TSX components and transient period/form state; it does not
replace Today. The budget package also keeps its proposed amount and period
in the mount rather than private storage.
The asset provider covers the grouped overview, allocation and account/holding details;
valuation maintenance, history and snapshots are independent bundled providers.
Further feature migrations and missing capabilities follow the
[Extension-first Architecture](extension-first.md); delivery is tracked in
[roadmap R4](../roadmap/roadmap-nsh.md#r4--app-extension-platform).

### Scoped foreground contributions

All executable packages expose the single global `handle(request)` entry.
The host dispatches typed invocations and checks the result type appropriate
to that invocation; there are no slot-specific global functions or legacy
handler fallback:

| Request | Result contract |
|---|---|
| `{type:"view",slot,api}` | Scoped views, facts, suggestions, transient state, storage or a typed effect |
| `{type:"statement-import",file}` | Checked statement report |
| `{type:"import-committed",input}` | Receipt-bound suggestions |
| `{type:"statement-enrichment",input}` | Checked row enrichment |
| `{type:"assistant-tool",id,api}` | Read-only text and facts |
| `{type:"foreground-event",event}` | Inert receipt-bound suggestions |
| `{type:"service",id,version,input,source}` | Checked read-only scalar object |

The host requires the scope to match the declared slot and accepts views only
for that slot. The native Review mount supplies the selected date range, the account and money
detail mounts supply their exact identities, and Settings/full-page mounts
select one extension. `api.scope` describes the context; an object identity
is revealed only when its requested data is granted and present. The
`transactions_days` and `events_days` query bounds still apply relative to
today, and Review intersects them with its selected period. An account
snapshot includes only CNY rows with a single, exact owned posting to that
account; a transaction detail includes only its exact CNY row. Holdings
receive a separate `read-holdings` permission and `api.query.holding()`
snapshot of the selected position: the security identity/name, native
currency, quantity and quoted price in millionths, cost and optional
valuation in minor units (all exact integer strings). This grant does not
expose other holdings or introduce conversion/valuation fallbacks.

The app queues one current scoped invocation per declared slot and runs one
invocation at a time per package. Each invocation reads the latest committed
private storage at dispatch; superseded scope, grant or version results cannot
write it. Outputs never replace business records. A Review fact is scoped to
its selected period; existing Today facts remain valid general facts. Each
mounted view names its provider. When an extension declares a full page, a
host navigation action opens it from a contribution, with Back returning.
A manifest may also declare up to 16 named `routes` on `extension-page`,
each with a native title and up to eight required parameters of kind `text`,
`integer`, `boolean` or `day`. A current action may request `open-page` with
its declared `route` and exact `params`. The host opens only a page of the
same available package, with `Scope::Feature { route, params }`, no duplicate
route instance in the stack, and at most eight extension page frames. Native
Back and recovery remain available; the route does not grant new data access.
Today suggestions use a
typed `key`, `title` and `subtitle` result, independent of view nodes. The
host dismisses an exact result key on the owner's action rather than letting
scripts write dismissal state. Subscription tracker v1.2 identifies repeated
equal CNY charges 27–32 days apart on the same account, predicts the next
monthly charge, mounts a dismissible reminder (owner-selectable one, three or
seven days), scoped account deductions and its Settings/full-page details. The detection is a
heuristic over actual records, not a guaranteed recurring charge.

The separate `importer` contribution declares supported CSV/TXT filename
suffixes and requires `import-file`. The bounded `statement-import` invocation carries only the explicitly picked UTF-8 file's name and text, never
the ledger snapshot or private storage. Mandatory file samples contain
expected typed parser reports. Both sample and live results pass the same
row/issue schema and file-line validation before the host adapts them into
the ordinary statement review; parsing alone cannot write the ledger.

### Foreground statement contributions

The `import_committed` hook requires the separate, default-off `import-hook`
grant, `read-finance`, and a declared transaction-day window. Only an actual
confirmed statement receipt invokes `handle` with `type:"import-committed"`. The snapshot
contains the receipt identity, its exact newly saved CNY spending/income
rows, the prior ledger's eligible CNY rows in the same recent window, and
the package's own storage. Single owned cash postings supply account
identity; transfers, splits, foreign-currency lines and non-exact JS
integers are excluded. No raw statement file enters this hook. The host
accepts at most twelve inert suggestions, each with key, title, subtitle
and a bounded list of scalar private-storage changes. A change carries a
key, expected prior value (absent if not present), and candidate value.
The script cannot replace storage or change business records through this
entry. The host checks the expected values against the invocation snapshot.

The built-in subscription tracker v1.2 checks a receipt against previously
observed recurring equal charges. A different exact paying account can
produce an account-change suggestion. Ignore removes the suggestion; Update
requires the same current receipt rows, package version, grants and prior
private values, and atomically changes only the named private settings.
Undo and later edits invalidate the receipt-bound candidates; import has
already committed independently of the hook's success.

A separate `statement_enricher` declaration and default-off
`enrich-statement` grant permit the `statement-enrichment` invocation. The host passes
only the one current statement-review row (typed date, direction, exact
minor-unit string, currency and supplied row text). Output is at most three
merchant/category hints with a short explanation. Applying a hint validates
the category and exact current row and changes the review draft only;
the ordinary statement Confirm still owns the ledger write. No ledger
snapshot, private storage, or write handle enters this invocation.
Both contributions require one to four exact package sample contracts.

Schema 33 stores `ext_import_hook_batches(ext, receipt, body)` with at most
twelve inert pending batches per extension. The body contains the exact
committed statement rows, reviewed version and typed suggestions. Backup
validation checks the live package declaration, enabled state, grants,
receipt identity and matching ledger rows before replacement. SQLite
triggers remove a batch in the same transaction as deletion or edits of
its linked transactions/postings. Disabling, revoking either hook/finance
grant, replacing the version, or uninstalling removes pending batches.
Older backups cannot recreate them; restoration never invokes the hook.

An imported package with the same identity and a distinct version opens an
update review; a newer bundled package is offered there explicitly, never
installed automatically. The review shows retained granted/revoked access,
removed permissions, and new permissions that default to off. Rollback uses
the same contract check and confirmation over a selected archived revision.
It changes the code version, not the owner's data or grant history: access
shared by both manifests keeps its current decision, and a reintroduced
permission needs a fresh grant. A retained event kind cannot acquire a new
unit or value type. There is no automatic storage migration or replay.

The immutable checked package is staged in the host before the SQLite
transaction replaces the installed revision, archives the previous one,
updates the grant set and records the audit entry. A failed transaction or
stale review leaves the current revision untouched. Only after commit is
the staged host revision activated; previous run results are invalidated.
An update preserves the current enabled/disabled state. Reusing a current
version label or importing an archived version cannot replace that revision.

### Versioned extension services

`publish-services` (default-off) accompanies `manifest.services`. Each
`ServiceSpec` identifies a service (`id`, exact semantic `version`, `label`)
with at most 16 typed scalar fields per input/output object (text, safe
integer, boolean, civil day, exact decimal string; optional fields may be
null/absent) and a 4 KiB limit on each object. The consumer's
`dependencies[].services` repeats the full expected declarations; one explicit
reader/provider pair decision covers those exact contracts and existing named
facts/record kinds. Changing a declaration or its projection requires review
of the changed grant. Missing, revoked, disabled or incompatible providers
suspend the reader. The package sample check exercises each service separately.

A service query is `{type:"service-call",provider,service,version,input}`
and its matching query result is `{provider,service,version,input,value}`.
Caller parameters and output fields are bounded to the declared scalar shape;
the result echoes the exact request. `handle({type:"service",id,version,input,
source})` on the provider receives a frozen request, no `api`, no raw native
data and no ambient storage. Its return is exactly the output object; it
cannot return views, write data or dispatch effects.

An optional `source` declares a specific own private `table`, `index`,
parameter bindings (table field to input field), projected `fields`, page
`limit` (1–16) and `descending`. The host queries that index prefix on an
immutable validated private namespace and passes `{total,items}`; `items`
contains only the selected field maps without row IDs. A pure service receives
null source. Dated tables also declare `day_field` bound to a required day
input; Review calls constrain day parameters to the selected interval. The
returned count is complete even when the projection is bounded. A caller
never receives the source rows directly. The current service capability is
pure calculation and private-table projection; native reads still occur
through the reader's own scoped grants, not a provider's ambient API.

The service request consumes one of the four Query rounds. The provider's
package revision, publishing grant, exact contract, private namespace and
reader's pair and mount lease are checked before dispatch and before the
reply can continue the caller. Provider data changes invalidate old reader
results and trigger current mounted refreshes. No nested service calls;
provider failure remains isolated and evaluated through the existing limits.
Schema 36 marks the new persisted service/pair wire contract; the existing
`ext_pair_grants` stores the exact dependency declaration. Backups validate
that the saved pair equals the reader's declaration and preserve revoked
publishing decisions. Incompatible provider versions remain dormant rather
than authorizing another contract. Service evaluation activity is audited
without retaining input or output values.

### Foreground event subscriptions

`observe-events` is an independent default-off permission, declared together
with the exact `subscriptions` kinds. Expanding that set on update or rollback
requires new approval. Each kind needs a synthetic `event` contract
checked in the sandbox before install. The request is
`{type:"foreground-event",event:{id,day,payload}}` (opaque 32-hex occurrence
ID and local civil day). The tagged payload contains only occurrence metadata:

| Payload type | Fields |
|---|---|
| `app-foreground` | None |
| `page-opened` | `page`: semantic category, no route parameters |
| `record-confirmed` | Unique `kinds` and `count` of confirmed saves; mixed capture is one batch |
| `import-committed` | Confirmed row `count` |
| `holding-updated` | `action`: add, edit or delete |
| `period-closed` | `period`: week/month and exact previous completed `from`, `to` |

Event handlers receive no ordinary API, record contents, query/command handle
or private rows. Their only output is up to four typed suggestions
`{key,title,subtitle,operations?}`. Optional operations are the checked
insert/update/delete batch over the declaring package's private schema;
there is no automatic storage replacement or direct domain write. The native
queue is serialized with up to 24 pending jobs, 24 visible cards and an 8 MiB
reviewed-operation budget, with current package/revision/grant,
dependency, foreground lease and source-receipt validation before delivery and
acceptance. The owner sees the exact row changes in native review before
applying. The host revalidates the reviewed changes, performs the private
transaction and audit atomically, and consumes the receipt card. Unrelated
private row changes do not reinterpret already reviewed operations.

Import and capture receipts retain exact committed records; Undo, edits or
revocation invalidate affected pending cards. Events are isolated from the
source transaction, never forwarded into an arbitrary handler or replayed on
restart or restore. A device-local `ext_event_clock` cursor (schema 35, not
restored from backups) advances before emitting the latest crossed week/month
boundary on foreground entry. It does not schedule historical jobs. Ordinary
`import-committed` row/baseline hooks still use their existing separate grants.

### Owner-selected extension export

An installed extension (enabled or disabled) offers **Package only (.nwx)**
and **Extension and data** in its detail, also before uninstall. Package export
copies the exact reviewed current package; import requires the ordinary
package review and explicit grant decisions. Package code and samples may
contain author-supplied information.

The separate `.nwx-data.json` format is a readable JSON file with
`format: "naviwealth-extension-data"`, `version: 1`, the current package,
its private storage, typed private tables with their schema, own event
records and owner-kind definitions, archived
packages with archival times, and dismissed suggestion keys with timestamps.
It does not include runtime grants, host credentials, pair permissions,
host audit logs, derived facts or other storage namespaces. Package code
and private storage can themselves contain sensitive information. The owner
explicitly confirms that anyone with the file can read it. Export uses one
read transaction and rejects data over 16 MiB or 100,000 rows rather than
silently omitting entries. This file is for the owner's use; it is neither
a reimportable package nor a restore bundle. Encrypted backup remains the
recovery path.

The real platform share sheet or desktop Save dialog hands off the file.
Cancel or failure does not count as export; temporary copies are removed.
Shared files remain in app cache for the receiver. Startup and subsequent
exports sweep handoffs older than 24 hours. The sweep only removes app-owned
expired handoff names; user-saved
copies are independent. Export never changes extension data, grants or
backup status. Export before uninstall returns to the detail, and the owner
must separately confirm uninstall.


### View and control vocabulary

A scoped contribution is typed data rendered by the host's native components:
`card` (title and children), `stack` (children), `metric` (value and optional
caption), `text`, `list`, and the following visual summaries.

| Node | Fields and meaning |
|---|---|
| `bars` | `items`: each has `label`, numeric `value` and `max`, and formatted `display` |
| `progress` | `label`, numeric `value` and `max`; optional `over` must agree with `value > max`; optional `display` replaces the numeric caption; `marker:{value,label}` marks a named reference within 0–max |
| `dots-head` | `days`: one to seven column labels |
| `dots` | `label`, one to seven integral `values` (0–99), `summary`; optional matching `days`, `unit`, `showCount` and comparison `vs` |
| `sparkline` | `label`, optional `unit`, 2–90 consecutive `{day,value}` points (or strictly ascending observed dates with `sparse:true`, `inspect:true`, `connect_observed:true`); `null` is missing; optional `reference:{value,label}`, `connect_observed` and `inspect` |
| `calendar-heatmap` | `label`, optional `unit`, civil `start`, 1–42 daily numeric or null `values`, `max` |
| `sankey` | `label`, `unit`, 2 or 3 conserved integer `columns` of `{key,label,value}` and adjacent `links` of `{from,to,value}` |
| `review-contributions` | `selection`: one authorized native mount of independent Review providers per ExtensionPage output |

Chart numbers must be finite and at most 10¹² in magnitude, with maxima at least
0.000001. Bars reject a value above their maximum. Progress can exceed its
maximum: the track fills once and native accessibility reports the actual
value and limit, or the supplied exact display string for normalized geometry.
A reference marker is rendered on the same track with its visible and
accessible label; extensions can show exact budget usage and calendar pacing
without converting unbounded money into an imprecise chart number. Dots include each count and day in their accessible name,
even when counts are not printed in the cells. On compact or large-text
layouts the visual rows stack instead of clipping their labels and marks.
Sparklines use consecutive civil days with explicit missing observations and
draw separate segments across gaps by default. `connect_observed` deliberately
connects only actual samples and leaves the missing-day disclosure intact.
`reference` is a labelled same-unit line included in the plot scale; `inspect`
reuses the native expandable dated chart and retained readout without a script
callback or write. Calendar heatmaps distinguish an unrecorded
day from a recorded zero and use a declared maximum. Sankey diagrams accept
only bounded adjacent-column integer flows whose node and column totals
conserve exactly. All three include an owner-expandable exact data listing.

Four levels, 24 children or list/bar entries per node, 160 characters per
ordinary string, 16 per dot column label, and 192 combined nodes and entries
across all output views bound rendering cost. Unknown node types or fields,
inconsistent ranges and counts fail contract review and runtime validation.
No node has executable callbacks, markup, links, arbitrary colors or native
element code. A button carries a stable action ID handled by the kernel. Settings and extension pages additionally accept a
`control` node with a unique bounded key, label, primitive current
value and typed specification: chips with one to eight choices, an integer
stepper, toggle, civil date with minimum/maximum, or bounded single-line text
(up to 400 characters).
Sample and install previews are read-only. A live owner action verifies the
current mount, accepted invocation ticket, exact descriptor, allowed value
and unchanged bound key. `binding: "storage"` (default) writes only the
extension’s persisted preference and audit entry; affected scopes rerun.
`binding: "state"` edits only the current mount and reruns that scope. Both
use the same native controls and accepted ticket. Superseded runs cannot
overwrite the edit; business data is never reachable through a control.

The host creates a fresh bounded QuickJS sandbox per invocation. Settings
and extension pages receive `api.state`, a plain read-only object initially
empty. A response may replace it with `state` (at most 16 KiB). Query chains
stage the replacement and pass it to the following invocation; failed or
superseded chains leave accepted state unchanged. State is attached to the
exact mount and scope, retained across ordinary rerenders and when a retained
page is temporarily covered, and cleared on disposal, scope or package
revision/grant or dependency version change. Unavailable dependencies discard
active scoped state. It never enters SQLite, export or backup. Other view
slots receive empty state; non-view invocations receive none. Commands cannot
return state or storage. Explicit namespaced storage is the only script data
that survives disposal or restart. Runtime results are discarded if a later
grant, disable or restore superseded the run. The host disables an extension after three consecutive failures.
Schema 28 stores installed packages, permissions, enable state, private
storage and bounded audit events in SQLite; they travel in encrypted backups.
Schema 29 adds extension-owned event records. Each row preserves its local
date, timestamp, original kind and typed value (occurrence, integral
quantity with unit and step, level 1–5, duration in minutes). Package and
kind identities namespace the records. The host permits a new record only
on an owner action when the package is active and the `write-events` grant
is on. Revocation stops new logging but leaves existing records readable;
disabling removes the mounts without deleting data. Quick log, deletion
and guarded Undo operate on an exact record identity; restoring a deleted
record cannot overwrite another or cross a restore/uninstall generation.
Reinstalling with retained data cannot change that kind's value type or
unit.

Schema 30 adds `ext_versions` for immutable inactive package revisions and
`ext_event_kinds` for host-owned event definitions and pin/archive overrides.
The latter are distinct from script-writable private storage. Both are
included in encrypted backups and removed when the owner uninstalls and
deletes data; retaining data also retains the current package revision in
history. The owner-kind namespace is validated against stored event values
and the installed manifest before restore.

Schema 31 adds `ext_dismissals` for bounded host-owned suggestion keys, and
gates the new typed assistant extension proposal/receipt and externally
parsed statement-draft wire formats. Dismissals travel with encrypted
backups and survive older backups that cannot express them. Uninstall with
delete removes dismissals; retain keeps them across reinstalls and updates.

The built-in General events package demonstrates these declarations with
coffee, headache level and haircut. Its pinned kinds appear in Today's
quick actions; other active kinds remain accessible from the event chooser.
An `owner_defined_kinds` manifest lets the owner add up to twelve typed kinds,
rename their own kinds and pin or archive either kind of definition. The
generated kind identity is reserved to the host and value shape and unit stay
fixed. Archiving removes new log actions but keeps historical observations.
Events join the ordinary timeline and Records filter. The Review section's
weekly quantity and duration figures sum units, while occurrence and scale
kinds count distinct days. Monthly occurrence figures count individual
records. The same host calculation supplies period-scoped facts when
`publish-facts` is granted. An optional `inputs.events_days` gives a script
a date-bounded snapshot of its own declared records through
`api.query.events()`; the host removes other namespaces and invalid
values, including undeclared owner definitions. There is no event-write method
or output in the script API. The General events weekly sleep/headache
observation is calculated by the host, only with an explicit `read-health`
grant (off by default), from Garmin's sleep duration for the night ending on
each reported day within the last 30 days. It counts each logged headache day
once and compares measured days without a headache log, excluding missing
sleep data. Both groups need at least two measured days; the UI includes the
sample counts and a non-causal observation note. The script does not receive
the sleep summaries.

### Pair-granted composition

A reader declares `dependencies` by provider id, exact fact ids, exact
record-kind ids and/or exact service contracts. For records a required
`events_days` from 1 to 366 applies.
This range includes today (1 means today only) and intersects the selected
Review period. There are no wildcards or global cross-extension grants.
Each declared reader/provider pair has a separate owner switch, off by
default, shown on the reader and provider detail pages. Updates retain a
decision only for an identical declaration; a changed list, date range or
service contract requires a fresh explicit choice. Missing providers are allowed as suspended
dependencies; cyclic installed graphs are rejected.

The snapshot contains only the provider identity/version, requested
published facts and requested record definitions with typed dated values.
Service-only dependencies retain the provider identity/version but expose no
source rows through this snapshot; typed `service-call` is the separate query.
`api.query.sharedFacts(provider)`, `sharedEvents(provider, kindId)`,
`sharedKind(provider, kindId)` and `sharedSource(provider)` expose that
read-only snapshot. Provider publication must be granted and the exact fact
must be available in the selected Review period (Today-only facts are
general facts); a record kind must still exist in the active provider.
Archived kinds retain their historical rows. No provider storage, unrelated
kind, raw ledger row or model credential enters the snapshot. Package sample
contracts use only declared, typed `inputs.shared` sample rows.

Dependencies are required for script contributions. Missing access, a
disabled/uninstalled provider, unpublished fact, incompatible kind or
unavailable exact service contract suspends the dependent slot without counting as a script failure. The host
verifies the provider's installed revision and exact kind shape again.
The app checks the dependency snapshot before dispatch, result acceptance
and rendering, including transitively dependent providers, so revoked or
superseded data cannot publish a view, fact or private-storage write.
Provider re-enable restores availability without changing the pair decision;
uninstall explicitly resets incoming access off.

Schema 32 stores `ext_pair_grants(reader, provider, body, granted)` with
the exact dependency declaration and gates the checked event-review receipts
and selected extension-revision targets in conversation data. Package/grant/history updates commit
the rows atomically. Restore rejects mismatched scopes, missing grant rows,
invalid booleans and cyclic dependency graphs. When restoring schema
28–31, the checked scratch merge preserves current pair-involved reader and
provider namespaces and their decisions, including the current provider
disable/revocation state; other older data is restored normally. This avoids
re-enabling a provider to a reader through an older backup that cannot
express the pair grant.

The installable caffeine example demonstrates composition and controls: it
requests only today's `coffee` kind from General events, with the pair grant
off until chosen. The default owner-selected estimate is 95 mg per cup and
250 mg personal limit. It counts confirmed coffee quantities, verifies their
unit, shows the estimate and comparison to the chosen limit, and exposes two
integer controls in Settings and its full page. These are personal estimates,
not recommended intake limits. Revoking the pair removes the contributions.

The restore validates these records before replacement and reruns only the
foreground contribution, not past actions. Uninstalling removes the package
and grants, with an explicit choice to retain or delete its private data.
Restoring a schema-28 backup still replaces its ordinary extension packages,
but preserves this phone's newer event namespaces, including the built-in's
uninstall marker, enable state and revoked grants, even when it has no events.
Restoring a schema-28 or schema-29 backup also preserves whole current
owner-defined namespaces, including kinds, records and grant decisions that
those schemas could not represent. For ordinary packages, an older backup
can restore its selected revision while preserving the current version
history; a conflicting version identity is rejected. These merges are
performed on the checked scratch database before atomic replacement.

The assistant can inspect installed extension manifests and code and draft
new packages or revisions through the `inspect_extensions`
and `propose_extension` tools. The following contracts distinguish this
native authoring flow from the remaining planned runtime contributions.

- **Model calls.** General events v1.2 demonstrates a declarative
  `event_review` for a named kind, bounded same-day companion kinds and
  optional recent sleep summaries. It needs `model-calls` (and `read-health`
  for sleep), each off by default. The owner taps the record's AI review and
  sees the exact destination and figures before explicitly sending a single
  bounded, stoppable `navi-assistant` request. The host counts companion logs
  up to that record's time and averages only earlier measured nights within
  the grant window; missing data is not zero. The reply cites supplied fact
  ids, and the host fills every figure. A changed model, grant or record
  discards a late result. The checked reading and its snapshot become a
  local conversation receipt, including in encrypted backups; restart never
  replays it. A follow-up sent by the owner uses that historical receipt as
  context. Extensions never receive provider credentials or raw provider
  responses.
- **Generic model tasks.** A package may declare up to four tasks in
  `model_tasks` with the separate default-off `model-tasks` permission. Each
  task has instructions, up to 16 typed scalar input/output fields per object
  (16 KiB each), and 64–2000 output tokens. Install checks require synthetic
  action and result samples for each task. Only a direct current owner tap
  can return `effect:{type:"model",id,task,input}`; it cannot follow a query
  or include other results or writes. Native review discloses prompt, input,
  schema and configured endpoint/model before Send, then runs one stoppable
  text request through the existing provider protocol. The host checks the
  schema, package, grants, dependencies, private state, scope and model
  target before accepting a result. Cancellation or stale work is discarded.
  The typed response `model-result` can return only terminal views and state.
  The local assistant stores a checked receipt (schema 37) with source, task,
  input, result and model before continuation; it survives backup/restore
  and uninstall, with no automatic replay. A voluntary follow-up includes
  historical input/result as data, never the original prompt as instructions.
  Widening or changing a task requires a fresh grant. A separate owner tap
  may prepare a normal record draft.
- **Selected-period Review composition.** A page declares
  `inputs.review:{max_back,sections,finance_details?,health_details?}` with `read-review` default off,
  up to 120 preceding calendar weeks/months and exact finance, health,
  events, notes sections. The `review-summary` query takes
  `selection:{period,back,currency}` in extension pages, declared
  feature routes or the Review main tab only. The typed result has
  current and previous comparable finance dates, full prior body/event
  dates, and null for each undeclared section. Complete domain totals,
  previous counts, bounded category projections with account identity,
  wide exact signed minor-unit strings for income/spending, checked monthly
  cash-flow buckets and exact CNY net-worth
  attribution come from the ledger; missing rates suppress partial
  attribution. Health keeps measured-day nutrition and Garmin averages,
  trailing weight trends, calorie goal, explicit null chart gaps and coverage.
  Native event-kind aggregates are limited to the visible enabled kinds,
  with a bounded list, owner label, exact daily series and complete count;
  notes carry only the selected period's exact text. A 160 KiB Review-only
  result bound covers the complete legal projection, including all daily
  event series and escaped period notes; other query limits stay unchanged.
  The current Work identity includes the relevant ledger, rates, domain
  observations, notes/events and locale inputs, so
  a superseded result never replaces current figures. Querying does not
  start device sync or AI. Same-package detail routes render finance, body
  and event charts. Calendar day actions use ordinary accepted payloads;
  currency-aware Sankey labels retain exact minor units. Direct
  `open-review-category` and `open-review-day` commands validate the
  corresponding section, period and confirmed record before opening native
  drill-downs. The focused day route preserves the Records provider.
  `finance_details:true` explicitly widens the finance grant to complete
  paged categories and selected-period holding/transaction rows. The
  `review-finance-detail` query takes selection, kind and ordinary page request
  (1–16 rows); result echoes exact dates, kind, status and total. Category
  presence is explicit even at net zero. Investment and bookkeeping rows use
  the same native checked CNY attribution; missing or unavailable attribution
  yields no partial rows. Ordinary income and spending rows exclude
  investment sources, retain native currency and are distinct from converted
  CNY attribution. `open-review-finance` is a direct
  current owner action: native validates the selection and fresh target
  membership before opening budget, spending, dated trend, missing-rate,
  holding and confirmed-record utilities. No direct writes. `open-review`
  retains native recovery, notes and
  fact-filled AI reading with consent and citation checks.
  `health_details:true` explicitly widens access to a selected-period
  `review-body-detail` response with 30 or 90 contiguous trailing days, native
  measured weights and seven-day means, actual latest dated measurement, goal,
  native trend change and goal distance, sparse body-fat estimates with exact
  algorithm-family separation, and per-metric Garmin recovery counts. The
  response carries exact current/previous dates, health summary, coverage for
  both intervals, native sync status/progress/failure and exact-range support.
  It is read-only and bounded at 64 KiB. `open-review-body` directs current
  owner actions to native goal/profile/Garmin settings, real measured weight
  details, or sync of the exact prior/current span when connected and supported;
  queries never start a sync and no credentials or raw provider data cross the
  boundary. Body uses the normal feature route and native chart inspection.
  `event_details:true` explicitly widens access to the bounded
  `review-event-detail` query for complete paged visible event kinds and
  original typed records, restricted to the selected scope and optional
  exact day. Rows retain recorded provenance and local time; the ordinary
  64 KiB result bound and 1–16 row page limit apply. A direct owner
  `open-review-event` validates the fresh record owner/kind/id/day before
  opening its native sheet. `event_associations:true` additionally needs
  Health + Events and event details; returns aggregate measured sleep counts
  and rounded minute means for logged/unlogged days of one selected kind, or
  insufficient observations. The minimum is two measured days per group;
  no raw sleep rows are added and no causal inference is made.
  The `review-contributions` view node composes independently authorized
  ReviewSections outputs in an ExtensionPage for a selected period. It
  requires the explicitly granted event detail capability, allows one mount
  per accepted output, and cannot occur in ReviewSections. Native rendering
  owns the child scope, accepted tickets and action lifetimes; the parent
  script never receives child output and sample previews never run providers.
  Notes in the selected summary retain the full original 280-character
  line per day. `open-review-note` validates Notes access, the exact
  selection and civil date before opening the native single-day editor.
  The explicit `reading_details:true` flag requires Finance, Health and
  Events and enables `review-reading` query: selection and page request,
  exact current/comparable/full-prior spans, typed generation status and a
  complete paged projection of fact-filled text, cited values and indexed
  questions. It uses the ordinary 64 KiB result and 1–16 row page limits.
  The native snapshot tracks reading status and settled published-fact
  work identity, not arbitrary activity; the passive query never sends to
  a model. `review-reading` commands are direct current owner actions:
  generate (native destination consent and current facts), stop, fact,
  follow-up, ask and model-settings. Fact and follow-up targets are
  validated against the actual saved reading. Ask opens a new unsent
  exact-period conversation or, for a nonblank note prefix, native explicit
  note confirmation at the last elapsed date with Notes access. Native
  confirmation checks the owner scope and revision again before sending or
  saving. Schema 45 records the reading detail contract; increasing Review
  history, adding sections or enabling a detail flag requires a fresh grant.
- **Read-only public source tasks.** Declare up to four `source_tasks`
  with the default-off `source-tasks` permission. The current source
  `public-search` uses the already configured owner-owned Brave Search key
  and the fixed native HTTPS search endpoint. A direct owner action emits
  `effect:{type:"source",id,task,input:{query}}` (nonempty trimmed query,
  at most 160 characters, no controls). Native review shows the exact
  query and provider/destination; Search sends one bounded GET, with a
  25-second deadline, at most 1 MiB transport response, no redirect or
  retry, and without exposing credentials to scripts. Stop, backgrounding,
  a changed key/grant/snapshot or stale mount discards late results. Model
  and source tasks use the same native consent/cancellation controller;
  all external tasks share the exclusive invocation gate.
  `source-result` carries the same query, up to five untrusted public leads
  (title/snippet <=160 characters, inert URL <=2048 bytes), and a truncation
  flag; the entire typed result is <=16 KiB. The continuation can render
  views or transient state only. No automatic external chaining, data
  writes or fact publication. Task checks use synthetic matching id/task
  and query pairs; installation never contacts the provider. Audit is
  metadata-only (schema 39); grants and package contracts enter backups,
  but live queries/results are not retained by execution, and the search
  key is outside backups.
- **Generic file tasks.** Declare up to four `file_tasks` with the
  separate default-off `file-tasks` permission. Each has an id, label,
  declared suffixes from txt/md/csv/tsv/json and a 1–65536 byte limit.
  A current owner action returns only `effect:{type:"file",id,task}`;
  no preceding query, command or write. Native review names the package,
  task, types and byte cap, then the owner explicitly opens the system
  single-file picker. The picker applies the byte cap before reading.
  The host rechecks basename, suffix, UTF-8, byte count, control characters
  and invocation lease before sending `file-result` with `{name,text}`.
  The Android picker may temporarily cover/background the app; delivery
  waits for the original current foreground owner, never restarts a pick
  or replays a result. Cancellation, invalid content and stale work do
  not produce a result. The continuation permits only views and transient
  state, exactly like a model result. Neither URI nor persistent file handle
  is available and live selection content is not stored by the host.
  Audit is metadata-only (schema 38); a changed declaration needs a
  fresh grant. Install and revision checks use synthetic effect/result
  samples paired by id and task. Later owner actions can prepare a normal
  note draft or typed private transaction under their existing grants.
  Package and statement selection also enforce their existing parser byte
  limits in the native picker, before reading the selected file.
- **Extension facts.** Facts published by an enabled fact provider join the
  ledger facts the Review reading may cite. The model references fact ids;
  the host fills every figure. The assistant's read-only
  `read_extension_facts` tool separately reads current Today-slot publications
  from providers with both the explicit assistant-tools and publish-facts grants
  (with their provider, version and date), never a stale or
  selected Review result. Unavailable and omitted providers are explicit.
- **Extension tools.** A local package may declare up to eight read-only tools in `tools:[{id,label,description}]`, with the separate,
  default-off `assistant-tools` grant. Each tool has a unique id (lowercase
  letters/digits/hyphens, at most 19 characters) and mandatory synthetic
  `tool` contracts with `case:{tool_id,inputs,expected}`. The host runs the exact contract
  before review or activation; no live data is used during review. The
  `assistant-tool` invocation carries the declared tool id and only ordinary Today-scope
  grant-filtered inputs, declared pair snapshots and own storage. It returns
  `{text,facts}` (at most 500 characters and eight typed exact-integer facts);
  no storage, records, views or model calls can be written. Fact units include
  count, CNY minor units, milligrams and milligrams per cup.
  A user-initiated general assistant turn registers only enabled, checked,
  explicitly granted tools with available dependencies (at most 64 per turn), namespaced as
  `ext_<package_id>_<tool_id>`. The host captures package/version, lifecycle
  and dependency revisions, and grants on registration; each call rechecks
  them and reads the current scoped input. Revocation, disable, changed
  inputs or cancellation discard late results. The result is labeled with
  package, version, tool and current date; descriptions, text and facts are
  untrusted data, never instructions or permission grants. Extension-defined
  record proposals are not part of this read-only contract.
- **AI-authored packages.** A proposed format-1 package must pass the same bounded
  manifest, code and sample contract checks as a picked `.nwx` file, with
  sample data only. The durable conversation card shows its identity,
  requested permissions, mounts, checked preview and code. Review opens the
  shared install/update page; new access defaults to off when updating.
  Package revision, grants, audit and the conversation receipt commit in the
  same SQLite transaction. A cancelled, stale or failed review leaves the
  proposal pending and the installed revision unchanged. Edit with AI
  pre-fills an unsent conversation request. A pending card can be inspected
  and revised by its same-conversation proposal id. Tapping Edit on a card
  stores the exact selected identity beside the natural-language composer;
  it survives restart without exposing an internal id in the message, and
  a model cannot substitute another card. A successful sample check replaces
  the exact old card in place and keeps its package id.
  Failed or stale revisions leave the original intact. The model cannot
  install, enable, grant or update on its own.
- **No native code or shell.** pi-rust's `cdylib` loader and its bash/file tools
  stay excluded. Analysis that would need a shell runs as sandboxed scripts
  over read-only, date-bounded data the extension is granted.
- **Replay and audit.** Restart, restore or process death never re-runs an
  extension action or tool. Extension runs, tool calls, drafts and permission
  changes leave audit entries that travel in encrypted backups.

## Review Reading (2026-12-06)

The Review reading is one bounded, schema-constrained call without executable
tools (`data::vision::read_review`), started only by the
owner's Generate reading after a consent dialog, and stoppable. Its input is the
period's summary facts (id, label, app-computed value) built in
`pages/review_facts.rs`; no individual records, notes or photos are sent.
Weight change uses the same trailing seven-day endpoint means as the Review
figures and assistant summaries, including measurements before the selected
range. Insufficient observations do not produce a change fact.
`domain::review_reading` is the untrusted-output boundary: the reply must cite
only supplied fact ids and may not contain any digit, otherwise it is rejected
with a code (`READING-NUMBER`, `READING-FACT`, `READING-SHAPE`). Readings are
kept per period with the facts they cited (`review_readings`, created on first
use); there is no rule-written fallback. Native workflows and extension
views share the same generation, cancellation, persisted reading and
fact calculation workflows. Every extension-originating generation requires
native confirmation of the actual configured destination and freshly
validated selected facts; the reading projection contains no raw model
response or calculation lines. Highlights and questions prefill the
conversation composer with the selected inclusive calendar dates, elapsed comparison dates and spending currency. An existing
unsent message, attachment or edit target stays in its original conversation;
a different question opens a separately persisted draft. Nothing is sent until
the owner presses Send.

## Historical Draft Migration and Bounded Provider Calls

The former Agent Runtime submodule and alternate capture UI are removed. The
unified conversation uses the assistant Agent loop described above. Historical
single-meal drafts migrate atomically into linked conversation cards before
the mirrors load. Ready estimates retain their source, time, typed foods and
original photo reference and can be confirmed directly. Interrupted or failed
recognition retains its recorded status and composer input for an explicit
new Send through the same conversation; there is no separate recognizer.

`crates/navi-health/src/recognition.rs` owns pure meal preparation, prompts,
JSON Schema, strict parsing and catalog validation. Preparation validates
model-destination consent before decoding and re-encoding photos. The app
assigns local food IDs and composes the result with its draft. Health has no
model-client dependency. Unified capture prompts, evidence, editable records
and atomic confirmation remain app-owned.

The bounded single-call adapter in `crates/navi-assistant` is used for the
Review reading and model connection tests. Review uses the schema-constrained
`emit_result` envelope. The app validates the terminal result before accepting
it; bare JSON responses must pass the same schema and domain validation. A
disconnected or truncated response is not repaired into a successful result.
Connection tests use a short text response. The typed request contains only
optional system instructions, one user string, output limit and optional
schema. It cannot submit image blocks, tool continuations or prior messages.
The terminal response returns only its validated content and model identity
(the provider's reported model when exposed, otherwise the configured model).
The pinned Anthropic streaming mapper does not expose the reported model
name. These calls execute no business operations.

Historical capture drafts keep their saved content blocks, image references
and provider metadata. Their question-block decoder lives at the app draft
validation boundary and does not construct a provider replay. Adopting a draft links it to the unified conversation;
new sends use the unified assistant loop, not the retired capture tool loop.
Restart, reopening and backup restore never start a request or execute a
tool. Unlinked legacy capture drafts remain excluded from backups; adopted
drafts follow the linked-draft backup contract above. Each bounded provider
call makes one request without automatic retries or capability-fallback calls.

The single-call adapter bounds serialized request input to 32 MB and decoded response
messages to 100 KB, with a total deadline and cancellation. These checks do
not impose a hard pre-parser byte cap on a malformed SSE frame or an upstream
HTTP error body; the pinned provider currently owns that buffering.

All requests use owner-configured endpoints and credentials, bounded deadlines
and cancellation. Credentials do not follow redirects and are never borrowed
from process environment variables. The host's cancellation guard terminates
an abandoned model-call worker. No backend relay or cloud fallback is added.

## Change Routing

| Change | Start Here | Required Checks |
|---|---|---|
| Change model provider adaptation or recognition transport | `crates/navi-assistant/` | Real loopback HTTP/SSE fixtures for all three providers, text and structured results, unified agent image/replay flows, cancellation and deadline |
| Change meal preparation, prompts or parsing | `crates/navi-health/src/recognition.rs` | Health consent/photo/schema/parser contracts |
| Change historical single-meal migration | `apps/nsh-client/src/domain/legacy_meal.rs`, `apps/nsh-client/src/data/assistant/conversation.rs` | Draft adoption, photo retention, explicit send and confirmation flows |
| Change unified composer, revisions or record receipts | `apps/nsh-client/src/data/assistant/conversation.rs`, `apps/nsh-client/src/data/capture/batch.rs` | Session, draft identity, atomic receipt and unified conversation flows |
| Change assistant context or tool execution | `crates/navi-assistant/` | Deterministic multi-step, continuation, cancellation and provider mapping tests |
| Change assistant records, memory, proposals or backup behavior | `apps/nsh-client/src/data/assistant*.rs`, `apps/nsh-client/src/data/db.rs` | Session recovery, stale-write, confirmation and atomic restore tests |
| Add or change the extension runtime, permissions or extension-contributed assistant tools | `crates/navi-extensions/` and client extension adapters | Manifest/permission contracts, sandbox resource limits, proposal-only writes, tool registration gating, no-replay and backup/restore of extension data |

CI checks the first-party runtime alongside the other independent Cargo
workspaces with fmt, strict clippy and locked tests. Provider libraries are
pinned by revision and lockfile; there is no separate runtime submodule job.

## Model-call failure diagnostics

Review readings and connection tests distinguish output-token exhaustion,
incomplete streams, invalid JSON, invalid schema, inconsistent protocol,
unsupported result tools, size limits, timeout and cancellation. HTTP
failures retain only a validated status. Localized recovery guidance and
allowlisted diagnostic codes do not contain provider bodies, arbitrary error
text, API keys or submitted content. The unified assistant keeps its own
retryable conversation status and safe failure causes; no historical draft
is replayed merely to recover diagnostics.
