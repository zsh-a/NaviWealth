# From a write to a visible record

SQLite holds committed facts. The app projects those facts into immutable snapshots shared by native editors and signed extensions. A failed write must leave both the database and the visible snapshot unchanged.

## Opening the database

[Database startup](../../apps/nsh-client/src/infrastructure/database/) initializes `naviwealth-v1.sqlite` from a single baseline on a worker. Photos live in `photos-v1/`; the orphan sweep only sees that directory. The primary connection loads the ledger and catalog and marks interrupted Agent runs before publishing. Valuation and the market view share the same quotes. Signed installer verification runs alongside database preparation.

Startup, backup and restore verify each [valuation snapshot](../../crates/navi-finance/src/valuation.rs) using the transaction JSON as captured. Check the ledger fingerprint and the snapshot checksum before applying defaults for newer transaction fields. Then recompute totals from the captured inputs without rewriting the snapshot.

Startup groups the remaining projections into three concurrent WAL reads: drafts and food, measurements and notes, and conversations. Publish the three groups together on the UI thread only after all three reads succeed. The shell waits for the signed package registry before accepting input.

Use the [standalone converter](../guides/backup-restore.md) before restoring a 0.31.72 export. The app never opens the old database or adopts old settings, grants or credentials. Opening or restoring a conversation never executes its proposals.

[Portable settings](../../apps/nsh-client/src/features/settings/preferences/persistence.rs) live in the single-owner `app_preferences` SQLite row. Write through `preferences::edit` and publish to the UI only after the write succeeds. New personal preferences go here by default. NSH KV (`nw.1.`) holds only device-local state such as the selected thread, service consent, connection status and credential slots (`nw.1.secret.`). Never serialize the KV store into a backup.

## Confirming a record

1. Recheck the selected account, evidence and source revision at the write boundary. The app thread owns the short transaction. Finance validates exact postings; health validates dated observations.
2. Commit the rows, monthly budget, consumption of the pending draft and its receipt together. Undo checks the current budget against the committed value before reverting the batch. For [automatic posting](android/capture.md#auto-record-known-payments), check the separate grant and remove the matched evidence in the same transaction.
3. Publish the affected slices together. A meal edit revises the relevant day's totals, not the ledger. An import publishes the new accounts and entries. Undo uses the same receipt-driven update path.
4. Rebuild derived indexes on demand. Records sorts compact source positions by time and kind. A detail lookup narrows the search to the selected day and compares IDs in the source snapshot, without copying an ID for every timeline row. Full snapshot reconstruction belongs to startup, restore and recovery.

The [quick expense sheet](../../apps/nsh-client/src/features/finance/ui/transactions/quick.rs) accepts a date, never a prefilled amount or a write command. It uses the same account and category pickers and balanced postings as the transaction editor. A first cash account and its expense are saved together. The Undo action compares the complete saved entry before removing it.

The [statement draft](../../crates/navi-finance/src/import/store.rs) stores the parsed file and review decisions. It shares one immutable journal in memory rather than copying all prior transactions into every edit and backup. Opening a draft rebuilds matches from the current ledger. Transaction changes and account renames mark an open draft for review in the same SQLite transaction. After a change, prior duplicate approvals and refund links must be reviewed again. Confirmation still compares the reviewed journal and mapping rules with the live ones.

[Refund links](../../crates/navi-finance/src/import/refunds.rs) pair a refund with one original purchase without changing either posting date. Review offers simple purchases from the same merchant, including selected rows in the current file. Confirmation checks the account, direction, dates and cumulative amount before committing both records and links. Edits, undo and restore must leave valid links. Removing a record removes its links, not the other records; undo restores those links atomically.

### Meal days and payment links

Migration 12 separates local occurrence time from capture time. Meals and weights keep `logged_at_ms`; an explicit wall time overrides it for the timeline, while an undated clock on a backfill is shown as unknown. A corrected transaction keeps its first known timestamp in `original_at`. The effective date drives daily totals and ordering. Weight moves advance both days’ revisions in one transaction.

[Migration 9](../../apps/nsh-client/src/infrastructure/database/schema/dining.sql) creates the meal payment links. [Migration 15](../../apps/nsh-client/src/infrastructure/database/schema/meal_coverage.sql) archives earlier owner confirmations for backup only. [Meal coverage](../../crates/navi-health/src/meal.rs) is derived from distinct breakfast, lunch and dinner slots. When all main meals have explicit times, their span must be at least four hours. Snacks contribute nutrients but never establish coverage. Neither logged nor three-meal averages certify total intake. The host joins a meal to one ordinary purchase only after confirmation. The bill owns the diner count and delivery flag; removing the last link removes the bill metadata. Both detail workflows restore dependent links in the same transaction as the deleted record.

[Dining reports](../../apps/nsh-client/src/features/dining/report.rs) split the gross purchase before filtering on meal dates. Finance rounds the personal share once to the nearest minor unit and assigns remaining units in stable meal ID order. Review only shares aggregates with a provider declaring both finance and health detail access. Meal photos, names, merchant identities and transaction IDs stay out of this projection.

### Securities

[Migration 16](../../apps/nsh-client/src/infrastructure/database/schema/investments.sql) stores watch membership separately from trades, and dated investment notes with shared attachment links. An untraded listing reuses the same security and binding when a trade is later added. Only positions with a nonzero quantity enter current allocation.

One price refresh commits as a batch and checks the resulting valuations once; a rejected quote does not hold back the others. Daily valuations and that check [move forward](../../crates/navi-finance/src/holdings.rs) through trades and prices, applying each one once. Never replay the whole history for every day.

[Portfolio performance](../../crates/navi-finance/src/performance.rs) uses integer minor units and fixed-point daily returns. Day-start deposits and day-end withdrawals exclude settlement cash from the securities portfolio. Rates and prices use observations no later than the valuation date. XIRR uses actual days and a 365-day year for conventional cash flows. Only the chart is sampled.

### Reminders

[Migration 17](../../apps/nsh-client/src/infrastructure/database/schema/reminders.sql) stores each rule as validated JSON with its notices, and converts earlier condition alerts. [One evaluator](../../apps/nsh-client/src/features/reminders/data.rs) serves live checks, previews and plans. A missing or stale observation (a price older than four days) neither fires nor re-arms a rule. Saving a condition that is already true waits for its next change.

While the app is active, every committed change recalculates the [plan](../../apps/nsh-client/src/features/reminders/schedule.rs) for up to 60 days, assuming no further records. [Android](../../apps/nsh-client/android/app/src/main/java/com/naviwealth/app/Reminders.kt) receives only the resulting times and texts, keeps one alarm for the earliest, and re-arms after a restart, an update or a clock change. It never opens the database. Actions pressed on a notification wait in a private file until the app next checks.

- Conditions on new records or prices are checked only while the app runs. A payment captured in the background counts after the app is next opened. No reminder starts a network request.
- Without the exact-alarm grant, delivery can be up to about 10 minutes late on an awake phone and later in deep idle. After a force stop nothing fires until the app is opened.
- Changes noticed between 22:00 and 08:00 wait for the morning; chosen times are kept. A phone that was off shows each rule once, and only for the last 24 hours.

## Query runtime

[Query sources](../../apps/nsh-client/src/extension_host/queries/query_sources.rs) bind a typed request to its exact source revisions and permitted scope. A pull to refresh advances the active tab's read sequence without changing grants, remounting the page or refreshing network data.

Review requires a selected week or month and a projection. Load only the requested sections for that period and its comparison span. A reading checks the selected key in memory and, on a miss, reads that one saved result without populating the live cache.

[Record search](../../apps/nsh-client/src/extension_host/effects/records/index.rs) can narrow a completed prefix search when its ordered source indexes, language and weight filter match. Scan the smallest available candidate set in timeline order. Recompute day totals and neighbors for the new text. Never wait on a shorter search or mix indexes across revisions or authorized windows.

The [event catalog](../../apps/nsh-client/src/extension_host/storage/events.rs) separates record visibility from current tracker settings. Records match the saved owner, kind ID and value type. Today uses the presence of records for its first-use state. Review summaries and event lists include pinned trackers even without records; reading facts use names, archive state and publication grants, not pins.

The [queue](../../apps/nsh-client/src/extension_host/queries/query_runtime.rs) checks each caller both before admission and before delivery. Equivalent authorized projections can share work. Private queries and services retain owner identity. Storage writes advance that owner’s data revision and the dependency revision of its direct and transitive readers. Unrelated extensions keep their results. Imperative validation reads bypass the result cache.

- Interactive work has priority. Of three running slots, at most two accept non-interactive work and one accepts background work. The queue holds at most 64 distinct pending jobs. The result cache is bounded by both count and estimated bytes.
- Cancellation removes a waiter. The last waiter signals the worker to stop; a running job holds its permit until it exits. Cancelled work cannot acquire new waiters or warm the cache.
- Source revisions invalidate derived projections. A grant, package, subject or scope change removes the previous display immediately. Slow work and failures emit [diagnostic codes](android/diagnostics.md), never query payloads.

### Keeping a page stable

`data` is the exact result for the request. `display` may retain an authorized result for the same subject while a new period loads. `previous` marks the mismatch. Commands and paging use exact data. A chart keeps its selection on a same-period refresh and resets to the latest date when the new period arrives.

[Continuous lists](../development/extensions.md#continuous-lists) append within one revision. A revision change refreshes the loaded prefix together. A different query shape or permission drops the prefix. Inactive tabs retain scroll and controls but stop requesting query and media work.

When the app enters the background, release the warm photo and query result caches. Mounted images keep their pixels. In-flight work can still serve its callers without refilling the caches. Resume queued image decoding when the app becomes visible. A temporary loss of focus alone keeps both caches warm.

[Photo resources](../../apps/nsh-client/src/infrastructure/photos/media.rs) key decoded images by identity and size. Two decode workers share a 24 MiB warm cache, separate from mounted leases and platform textures. Timeline cells reserve the thumbnail height before decoding and keep that height while the tab is hidden. Only the active, authorized cell holds the image lease. Extensions receive scoped images, not paths. The [host codec](../../apps/nsh-client/src/infrastructure/photos/codec.rs) corrects orientation and strips metadata. Ordinary photos can use a 1280 px JPEG; text-like images and higher-detail captures get up to 4096 px, 4 Mi pixels and 2 MiB. The Android library shares identical bytes across logical names. Inventory counts each backing object once, separately from the decoded display cache. Archived names point at a small local preview. A confirmed archive requires a fresh snapshot and authenticated readback of the full image. Portable backups fetch the original and model inputs require the owner to download it first. Never silently send the preview.

[Record attachments](../../apps/nsh-client/src/features/records/attachments.rs) link each saved record to ordered image resources by storage key. Transactions, meals and events use their IDs, weights use the day, and Garmin uses source and day. Move weight links with date corrections. Deletion releases the resource row only after its last record link disappears; startup checks other references before reclaiming files. Meals and favorites derive their cover from position zero. Saving a favorite and logging it again each copy the ordered links in the same transaction, sharing files but keeping edits independent. [Migration 14](../../apps/nsh-client/src/infrastructure/database/schema/favorite_attachments.sql) moves remaining embedded covers into these links. The native gallery checks the extension’s active scope before displaying images and never passes file names to scripts.

[Storage management](../../apps/nsh-client/src/features/storage/mod.rs) joins physical objects to saved records, favorites, drafts and conversation segments. Directory changes invalidate the in-memory file inventory. The local estimate index caches byte counts by backing object, size and modification time, outside the database and photo bundle. Analysis prioritizes selected and visible objects and checkpoints every 32 objects. Optimization and archive estimates are independent; only enabled and applicable variants are computed. Confirmed actions preempt analysis. A shared exclusive lease identifies which file operation is running without overwriting the last WebDAV result. Changing the encoding policy requires a new estimate cache key. Reference dates, not file timestamps, decide which originals qualify for manual archiving. Drafts are protected. Shared objects count only once; a conversation reference excludes the object from irreversible compression.

The [storage worker](../../apps/nsh-client/src/features/storage/jobs.rs) shares the backup lease. It verifies originals before replacement, honors stop between objects, and updates changed names without reloading every thumbnail. Confirmations and retry selections refer to logical names rather than positions in the current sort order. A retry never needs to repeat an already completed download.

## Foreground services

[Automatic work](../../apps/nsh-client/src/infrastructure/tasks.rs) has a separate queue. Two services can run together, at most one of them maintenance. Refreshes have priority over backups and updates. Coalesce duplicate launches and recheck eligibility on admission.

Recompute civil dates at foreground entry, timezone changes and day boundaries. Daily WebDAV backup uses that same local day signal while active and online. If another file operation spans midnight, check again when it releases the lease. Backups and updates skip known offline periods and back off after failure; manual requests bypass the backoff. Market refresh observes surface visibility, exchange-local trading hours and close times, not exchange holidays. Historical range requests retry only while foreground and online.

## Durable conversation

[Conversation storage](../../apps/nsh-client/src/features/assistant/persistence/) separates headers, composers, messages, replay history, attempts, proposals and receipts. The directory loads metadata; selected and running conversations hydrate their contents. Each thread owns one workspace in `assistant_workspaces`. Editing the composer writes neither the workspace nor history. A saved-record edit has one tagged receipt on its source message. The directory and task list query the same `assistant_edit_receipts` view; confirming, discarding or undoing the edit changes that receipt without rewriting a second status. A readable message is retryable only with a saved attempt boundary. Restart marks unfinished attempts interrupted.

[Memory versions](agent/memory.md) are durable. Current heads, text and vector search indexes are derived.

## Backup and restore

`NWBK` v4 uses libsodium-compatible XChaCha20-Poly1305 secretstream with the version and header authenticated for every frame. Each full 1 MiB plaintext frame uses MESSAGE; a shorter (possibly empty) FINAL is required. NWBD holds SQLite and named images. A zero-length entry instead points to an earlier image index. The restore worker stages photos in a private temporary directory and rejects missing, truncated, reordered or trailing frames before review. Argon2id derives the key from the passphrase (32 MiB, three passes).

- **Include** personal settings, non-secret model profiles, ledger, monthly budget, holdings, manual prices and FX, valuation snapshots, health observations, notes, conversations, attempts, linked drafts, receipts, all memory versions including revoked ones, signed packages, roots, grants, audits and private extension data.
- **Exclude** the device’s automatic posting grant, credentials and passphrases, unlinked capture and scale drafts, operational logs and refetchable catalog and market caches. Take photo references from the exported snapshot, never a later live view.
- **Transport:** portable files and safety copies embed image bytes. WebDAV snapshots with photos hold encrypted references to immutable `.nwimg` objects. Derive distinct identifier and encryption keys from a destination-scoped Argon2id key. Each object uses a keyed identifier, fresh nonce and authenticated encryption bound to that ID. Verify new objects by readback before publishing the snapshot. Restore requires all listed objects to authenticate. The automatic image switch only affects scheduled uploads. Changing the WebDAV destination requires a fresh password. Stage it in the inactive credential slot before saving the folder and slot together. WebDAV uses conditional writes and never prunes automatically. Android streams the picked document to a private temporary file and shares sealed exports with a 24-hour handoff cache.

New WebDAV snapshots live in `backups/`. Shared objects use `images/<first hex nibble of ID>/<id>.nwimg`; the sixteen buckets bound the number of depth-one listings. Include flat files in history and deduplication. Read flat images only on a missing bucket object. Browsing history never scans image buckets or downloads snapshots.

[Cloud storage](../../apps/nsh-client/src/features/backup/cloud.rs) is manual, for a folder with one writer. Hold the exclusive file lease through preview, confirmation and execution. Authenticate every snapshot before planning. A move uses a conditional same-folder-tree WebDAV MOVE with overwrite disabled. Cleanup protects retained references, the latest photo snapshot, the last known complete cloud backup and local archive links. Authenticate unattached uploads under the current vault before reclaiming them. Recheck inventory and local links after confirmation, require strong ETags and conditional requests, remove obsolete snapshots first and verify the remaining inventory before deleting images. Interruption may leave extra objects. Never resume destructive operations without a new review.

Every table has one owner. Its [`Store`](../../apps/nsh-client/src/infrastructure/database/store.rs) lists the columns a backup carries, the rows that stay on the phone, the refetchable caches, the validator and the photo references. The [store list](../../apps/nsh-client/src/app/stores.rs) runs parents first, and a test fails when a table is missing from it. SQL for weights, compositions, scale and wearable data lives in [navi-health](../../crates/navi-health/src/store/); the watchlist and investment notes live in [navi-finance](../../crates/navi-finance/src/research.rs).

File export, WebDAV and local recovery seal the same kind of isolated snapshot. Check installed packages on that copy. If a package fails verification, remove its code, access decisions and pending work from that copy. Keep its records, storage and private tables. Startup applies the same repair to the live registry. Before sealing, check the finished copy with SQLite quick and foreign-key checks and the same domain validators used on restore. A failed check stops publication without repairing the live data. When including originals, report missing files separately; any other read failure stops the backup.

The [restore workflow](../../apps/nsh-client/src/features/backup/workflow.rs) decrypts and rehearses replacement on a scratch database. Validate integrity, schema, IDs, references, summaries, versions and photo names. Remap collisions across record attachments, meals, favorites, messages, drafts and pending receipt screenshots; a missing incoming photo must never resolve to an unrelated local file.

Local files, WebDAV and the previous safety copy share one verification flow. The settings switch selects either the incoming personal settings or the local ones before atomic table replacement. If the snapshot has no settings, keep the local ones. Check account, topic and provider references against the restored database. A model that needed a key must not become keyless. Strip credential revisions on export, reject incoming credential references and only reuse a local slot for the same profile ID and model destination. A restored WebDAV address and username can prefill the editor but never authorize a connection.

Show before/after counts and distinguish included photos from missing references. Hand the verified bundle directly to the restore worker; if replacement fails, verify again before retrying. After acknowledgement, seal the current settings, records and available originals with the saved passphrase or, if none, the passphrase that opened the incoming file. Recheck the live revision and reject an open transaction or busy cursor before replacing data. The database commit also clears the local automatic posting grant and recent transaction links. At that boundary keep the restored photos and the new safety copy. If detach or reloading fails after commit, stop the old UI and ask the owner to reopen the app, not repeat the restore. The local recovery action uses the same verification and acknowledgement as any other restore. Never replay tools. Reclaim orphaned photos and interrupted scratch files on startup.

[Restore instructions](../guides/backup-restore.md) · [Upgrade checks](../acceptance.md)
