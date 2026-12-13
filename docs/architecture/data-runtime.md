# Local data and resource runtime

Status: implemented, physical-device performance acceptance pending.

NaviWealth keeps SQLite as the durable source of truth and presents committed
domain snapshots to the native UI and installed TypeScript extensions.
The runtime does not replace finance or health domain invariants.

## Database, committed state and startup

`apps/nsh-client/src/infrastructure/database/` owns the local connection.
`migrations.rs` defines the schema order; `snapshot.rs` prepares exports.
`restore.rs` coordinates namespace preservation, photo remapping and
validation on a scratch copy before atomic replacement.
Opening, migrating and preparing the initial ledger and catalog run on a
worker. Other large initial reads and read-only SQL projections use
the asynchronous `db::read` boundary: a read-only connection and one WAL
read transaction per operation. Only the committed result reaches an
application signal. In-memory headless tests use their isolated connection.

The initial screen shows a non-interactive skeleton until its authoritative
stores are ready. Three independent reader chains progress without a shared
batch barrier. Capture is published before conversation draft migration.
Built-in archive verification starts alongside database preparation. The
registry reuses the same verified immutable bundles for the life of the process.
Installed archive verification, grant/state reads and the version metadata
index are prepared before publishing the extension registry.
Settings and Store status use the committed metadata index, including recovery
readiness; installing, rolling back, uninstalling and restoring update it only
after their transaction succeeds.
Catalog installation and compression remain inside that initialization
because they can mutate the catalog. The primary connection belongs to the
application thread for short, explicit atomic confirmation transactions and
the final restore swap. Snapshot creation, backup inspection, restore staging
and other heavy reads run on workers. A restore rechecks the source revision
before it replaces live data; backup photo references come from the actual
exported database, not a later live view.

After a successful transaction, the owning repository publishes the changes to
its affected immutable slices. Capture confirmation and Undo share the same
receipt-driven reflection; a meal or weight edit does not refresh the entire
ledger. An imported batch publishes the committed entries and accounts. The
application batches related signals so a cross-domain transaction is observed
as one logical change. Full validation and rebuilding mirrors are reserved for
opening or restoring an authoritative snapshot and exceptional reloads.
Nutrition totals are indexed by civil day and recomputed only for affected
days; measured weight/body evidence is validated in bulk when loading and
refreshed by committed date on mutation. Read-only health projections take
immutable source snapshots instead of reading evidence from SQLite per point.

Shared account, holding, allocation, archive, valuation-window, Today,
Records and Review projections live in the data layer rather than native
pages. Both signed TSX queries and the remaining native editors/recovery
surfaces consume the same calculations, identities and record labels.

## Query runtime

`extension_host/queries/query_sources.rs` maps typed queries to their committed
source dependencies. A finite set of shared native revision accessors provides
the data version; record dependencies also follow the requested record kinds.
Query-specific resource subscriptions do not observe unrelated package grants.
A pull on a home tab advances only that tab’s local read sequence. The
sequence participates in the cache key and the data field of the subscription,
leaving the authorization fields unchanged. This reissues mounted queries
without remounting the provider or starting a network refresh. Pending reads
release their refresh indicator on completion, failure or cancellation.
Health queries use only their declared series' source masks and project the
exact authorized date interval inside the shared queue. Equivalent health
series share results across packages after independent permission validation.
Wearable observation data, connection/coverage and transient sync status
use separate memo revisions. Progress does not invalidate a historical trend or
Review summary; changes to the body weight goal do not invalidate finance or
unrelated health projections. Integration status queries retain their own package cache identity.
Audit-only activity is separate from extension data revisions, so a successful
read-only service call cannot invalidate its own result.

`extension_host/queries/query_runtime.rs` owns the shared query queue. It allows
three running jobs and up to 64 pending distinct jobs. Interactive requests
outrank visible-page and background requests; at most two running jobs may
be non-interactive and at most one may be background. This reserves capacity
for interaction without serializing all queries. Equal authorized
projections of the same query, scope and source revision share computation;
private and service requests additionally retain their owner identity. Each
caller is independently validated on entry and again before result delivery.
The result LRU is bounded to 96 entries and an estimated 8 MiB. Derived current
portfolio and historical valuation models retain only their latest immutable
snapshot/view, so bounded pagination does not repeatedly calculate the same
valuation. Imperative native reads bypass the result cache so explicit stale
selection checks see the current data. Native consumers can cancel individual
tickets, removing their queued work or detaching from shared running work.
When no consumer remains, cancellation is signaled to the running job. A
running worker retains its permit until completion; a canceled job neither
accepts new waiters nor warms the result cache. Record index construction,
range projection and serialization check cancellation cooperatively; historical
portfolio valuation stops at observation and date checkpoints. Slow queue
waits, slow work and unexpected failures enter the local diagnostic recorder
without payloads. Repeated observations aggregate by fixed reason at most
once every ten seconds, reporting occurrences and maximum observed duration.

## Operational diagnostics

The native client's `infrastructure/diagnostics/mod.rs` defines the Rust adapter for the
Android-owned local structured event recorder. Android services emit to the
same recorder even while the mixed runtime is absent; Rust emits through
`diagnostics.record` and uses explicit random trace IDs for asynchronous
operations. The host validates a closed event vocabulary before writing it.
The diagnostics reader, level filtering, temporary detailed recording and
user-initiated JSONL export are described in the
[Android diagnostics guide](android/diagnostics.md).

The recorder is distinct from SQLite business data and extension permission
audit history. A pending payment receipt carries only its opaque diagnostic
trace ID in SQLite so review and commit can be correlated after restart; the
diagnostic event history itself is not included in business backups. Main runtime
operations (assistant/model calls, OCR and
receipt ingestion, BLE, market/FX updates, extension integrations/commands,
database initialization and backup/restore) record fixed stage/outcome codes
and elapsed durations rather than arguments or error bodies. High-frequency
query diagnostics and slow ledger load/refresh/save measurements are bounded.
The keyboard's prior build-only performance report is replaced by a finite
sample in the same owner-controlled detailed runtime mode. Existing NSH development logs remain available
for engine debugging; arbitrary log text is not collected into the owner's
export. Neither diagnosis nor its failure may affect business authorization,
transactions or network scheduling.

## Record projections and display state

Record browsing indexes each authorized record kind by immutable source
identity, date/time and stable ID. A merged index supports normalized search,
binary date ranges, nearest-day navigation, exact counts, page slices and
lazy daily totals. Source replacement invalidates obsolete derived indexes.
Today, spending and health/Review projections use worker computation; review
finance totals are cached independently of health, event and reading changes.

The shared SDK resource distinguishes an exact requested result (`data`)
from the displayed result (`display`). By default a new request detaches
the preceding projection. A view can declare a stable presentation subject
for period, paging or other read-only display variants of the same dataset.
While the next request runs, `display` retains the last authorized projection
and `previous` identifies a parameter mismatch. Commands and paging clamps
use the exact result or the displayed result's own parameters; the UI never
labels an old response as the newly requested period. A change of object,
scope, installed revision, grant or dependency authorization removes the
old projection immediately. Native requests and delivery remain independently
validated. Successful publication batches the result and loading state.

### Paging and continuous lists

The SDK's `useInfiniteQuery` accumulates bounded pages for one exact query
subject and selected collection, including nested or independently paged
fields, without replacing the displayed prefix on append. A source revision
change refreshes the loaded prefix against one revision; a query shape or
authority change discards it. `ContinuousList` renders native recycled rows
in the existing shell scroll viewport and shares append/loading/error
behavior across Records, asset and Review detail, and valuation maintenance.
Overview groups use explicit append so other sections remain reachable;
Today shows a bounded preview linking to the exact day. Records uses one
sticky header per date. Paged reads can address the full declared history window (up to
3,660 civil days) while returning at most 16 rows; calendar reads remain
limited to 42 days. Explicit date filters bound the timeline.

### Chart continuity

`QueryContent` mounts a result subtree once while an authorized display exists
and hands children a reactive accessor. Pending feedback belongs in the
existing controls or chart area. The shared trend retains its native plot,
readout and touch layer; empty/error states preserve plot geometry and
identical series do not invalidate geometry during pagination. Changing an
accepted period resets inspection to the latest date, while same-period
refresh retains the selected civil day when available.

The Assets hero requests one bounded 366-civil-day portfolio-history series
on the existing worker and projects the five preset periods locally. The
current portfolio and individual account/holding/debt pages are independent
resources. Source revisions invalidate the historical series; changing the
period does not dispatch a native query or replace other page sections.
Holding detail, estimated history, saved net worth, valuation maintenance
and Review use the same presentation lifecycle for asynchronous variants.

## Automatic foreground services

`infrastructure/tasks.rs` provides a separate admission queue for automatic quote/rate
refreshes, extension foreground integrations, scheduled backup and update
checks. At most two services run simultaneously, including at most one
maintenance task (backup or updates). Refresh work takes precedence and
waiting duplicate launches coalesce; each service revalidates its own current
state before execution. Manual operations keep their own path and authority.
Historical price requests keep their existing interactive priority and pacing.
The visual query queue is independent of network service admission.

The device and market calendar dates refresh on foreground entry, timezone
changes and upcoming civil-day boundaries. A 15-minute foreground-only check
covers manual wall-clock changes not reflected in NSH locale settings; the
timer is cancelled in the background. Automatic backup and update checks skip
known-offline periods and retry only on a subsequent eligible foreground or
network trigger, with an in-session failure backoff of 15, 30, 60 and at most
120 minutes. A manual backup/update bypasses that backoff. A successful
attempt clears it; changing backup credentials or enabling automatic backup
again also clears it.

Market refresh uses a single foreground deadline rather than a repeating
poll. Regular weekday CN/HK/US sessions refresh visible valuation surfaces
every five minutes, other surfaces hourly, with slower six-hour off-session
checks and a post-close refresh. These schedules use the exchange's local
time, including US daylight saving; exchange holidays are not modeled.
ECB FX checks have a six-hour session cache and an earlier weekday
publication deadline (17:00 Central European local time); cold starts and
newly needed currencies still check immediately. Failed quotes wait at least
15 minutes, failed FX one hour. The manual refresh paths remain immediate.
The daily valuation attempt stops after a successful capture for that day;
the default historical range is submitted when dates or required instruments
change, and pending failed range requests retain their own five-minute retry
deadline only while foreground and online.

## Durable conversation

`apps/nsh-client/src/features/assistant/persistence/` uses normalized tables introduced in schema 56: session headers,
composers, messages, replay history, run metadata, proposals, outcomes,
record actions and prior attempts. The historical JSON body is consumed
by a one-time migration; the runtime does not maintain a second live copy.

Schema 65 removes cached display steps and fills missing retry boundaries
from the stored attempt-to-turn links. The app derives run details from
native history and retries only a turn with a recorded history boundary.
Display-only messages remain readable but cannot trigger a retry.

The header records storage usage. Composer edits and record receipts update
their own rows without rewriting unchanged transcript and replay rows.
The conversation list loads metadata; selected or running conversations
hydrate their content. Model replay and record confirmation still require
complete validated data at their owning boundary. The backup inventory
includes the normalized child tables and validates their relationships.

## Media and mounted pages

`infrastructure/photos/media.rs` owns per-image resources, up to two simultaneous
decode jobs, a shared 24 MiB decoded-pixel warm LRU, and independent
invalidation by photo identity and display size. Mounted image leases and
platform-side textures are outside the warm-cache budget. Thumbnail,
card/detail and original display sizes share storage, not an unbounded
Base64 image cache. Model requests and encrypted backups use the original
kept photo bytes. Native scoped image views keep filesystem paths out of
extension data.

Home tabs and extension components mount on their first active visit.
Visited pages retain scroll, controls and local signals; inactive query and
media resources stop requesting new work. This avoids rebuilding the view
tree to recover an owner's unsent input or period selection. The common
glass viewport continues to provide live sampling, separately from the
data and media runtime. Each tab shares one fade with its ambient field;
background parallax samples use half-point increments to avoid redundant
native transforms of the diffuse field.

## Verification

Check transaction and Undo invariants, in-memory and on-disk WAL read
consistency, normalized storage migration, backup/restore, cache limits and
source invalidation, large transcript and record fixtures, both themes and
native Android navigation. Debug emulator frame timing is comparative
evidence; it does not replace physical-device performance and signed-upgrade
acceptance in the [roadmap](../product/roadmap.md).
