# Local data and resource runtime

Status: implemented, physical-device performance acceptance pending.

NaviWealth keeps SQLite as the durable source of truth and presents committed
domain snapshots to the native UI and installed TypeScript extensions.
The runtime does not replace finance or health domain invariants.

## Database, committed state and startup

`apps/nsh-client/src/data/db.rs` owns the local connection and migrations.
Opening, migrating and preparing the initial ledger and catalog run on a
worker. Other large initial reads and read-only SQL projections use
the asynchronous `db::read` boundary: a read-only connection and one WAL
read transaction per operation. Only the committed result reaches an
application signal. In-memory headless tests use their isolated connection.

The initial screen shows loading until its authoritative stores are ready.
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

## Query runtime

`data/extensions/query_sources.rs` maps typed queries to their committed
source dependencies. A finite set of shared native revision accessors provides
the data version; record dependencies also follow the requested record kinds.
Query-specific resource subscriptions do not observe unrelated package grants.
Health queries use only their declared series' source masks and project the
exact authorized date interval inside the shared queue. Equivalent health
series share results across packages after independent permission validation.
Wearable observation changes and integration connection/coverage/progress
changes use separate memo revisions; a sync status update does not refresh a
trend. Integration status queries retain their own package cache identity.
Audit-only activity is separate from extension data revisions, so a successful
read-only service call cannot invalidate its own result.

`data/extensions/query_runtime.rs` owns the shared query queue. It allows
three running jobs and up to 64 pending distinct jobs. Equal authorized
projections of the same query, scope and source revision share computation;
private and service requests additionally retain their owner identity. Each
caller is independently validated on entry and again before result delivery.
The result LRU is bounded to 96 entries and an estimated 8 MiB. Derived current
portfolio and historical valuation models retain only their latest immutable
snapshot/view, so bounded pagination does not repeatedly calculate the same
valuation. Imperative native reads bypass the result cache so explicit stale
selection checks see the current data. Native consumers can cancel individual
tickets, removing their queued work or detaching from shared running work. A running worker retains
its permit until completion; its obsolete result cannot overwrite a newer
source revision or a cancelled consumer.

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
Live glass remains active.

## Durable conversation

`assistant_store` uses schema 56 normalized tables: session headers,
composers, messages, replay history, run metadata, proposals, outcomes,
record actions and prior attempts. The historical JSON body is consumed
by a one-time migration; the runtime does not maintain a second live copy.
The header records storage usage. Composer edits and record receipts update
their own rows without rewriting unchanged transcript and replay rows.
The conversation list loads metadata; selected or running conversations
hydrate their content. Model replay and record confirmation still require
complete validated data at their owning boundary. The backup inventory
includes the normalized child tables and validates their relationships.

## Media and mounted pages

`data/photos/media.rs` owns per-image resources, up to two simultaneous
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
data and media runtime.

## Verification

Check transaction and Undo invariants, in-memory and on-disk WAL read
consistency, normalized storage migration, backup/restore, cache limits and
source invalidation, large transcript and record fixtures, both themes and
native Android navigation. Debug emulator frame timing is comparative
evidence; it does not replace physical-device performance and signed-upgrade
acceptance in the [roadmap](../roadmap/roadmap-nsh.md).
