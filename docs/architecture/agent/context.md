# Conversation context

Before [the runtime](runtime.md) sends a request, the host constructs a bounded view of the current thread. The durable timeline and the provider history serve different purposes.

## Thread identity and segment limits

SQLite `assistant_threads` owns stable thread identity: **Main** is permanent (non-deletable) and **topical threads** are created explicitly from the chat toolbar or the Threads drawer. Opening a blank topic does not create an empty thread. The first draft change materializes it. `assistant_thread_segments` maps ordered bounded execution contexts (`sessions`, capped at **4 MiB** each; total local transcript inventory capped at **256 MiB** / **4,096 segments**) to each thread.

### Lazy hydration & paged timeline

Only the active and running context segments are hydrated in memory. Ordinary scrolling pages earlier display messages across segment boundaries directly from SQLite; explicit actions and local search (`search_conversation_history`, scoped to the executing thread) resolve their exact source segment.

### Composing and navigating

Tap the title or swipe right from the left edge of the conversation to open the drawer. Main stays first, followed by pinned topics and recency groups. Search includes archived topics. Long-press a topic or use its menu to rename, pin, archive or delete it. Pinning and archiving are local display preferences. Pending proposals in archived topics still appear in review.

Type `/` to filter starter prompts. Recent selections appear first. Type `@` to choose one date range or report, plus up to four separate references to accounts, holdings, transactions or message excerpts. Message references quote at most 120 characters and exclude images and folded messages. Remove individual chips before sending. Selection alone never sends a request. References travel with the submitted turn and are treated as quoted data.

The attachment menu also opens the camera, gallery, statement import and local reports. Long-press a message to quote it, edit the text or start a topic. Folding hides the body locally without changing the model history. Asking again starts from the question text, without copying prior tool results or replaying approvals. Saving text as memory requires confirmation.

### Dated entries

Starting an entry from Records opens Main with an editable default date. A different unsent draft, photos or pending questions stay in their own segment. The date stays local with unsent text and attachments. On Send it moves to the owner message; retries use that date, not the retry date. This starts a new proposal without implicitly reusing an earlier photo or revising another card. If the proposal gives a different date, the owner chooses per row. The choice updates only the draft and its field evidence; saving still requires confirmation. Logging a favorite uses the displayed day directly with Undo.

### Automatic rollover

On an ordinary new submission, changing the model destination or approaching the 4 MiB segment cap rolls over atomically to a fresh context segment in the same thread, moving the unsent composer state with it. Prior provider-native tool IDs and attempts stay archived in the previous segment and are never replayed to a different model destination. A bounded earlier display excerpt is quoted as untrusted historical context.

### Source-bound context compaction

Each submitted run bounds serialized text context to **120,000 UTF-8 bytes**. When an explicit new message exceeds this budget, at most two tool-less summary calls (input ≤ 64,000 bytes, output ≤ 12,000 bytes, sharing the run's budget and Stop action) summarize earlier complete turns while keeping the two most recent prior user turns verbatim. `ContextSummary` binds its covered native prefix by SHA-256 digest over canonical image-redacted history and is saved atomically with full history on `SummaryUpdated`. Failed or oversized single turns fall back to whole-turn trimming with a visible notice. Summaries are untrusted conversation context—never system instructions, approval or cross-task memory.

## Per-turn sources

An empty composer can pick up the current tab's query, or a specific record, account, holding or Review selection via an explicit entry action. The owner can remove this context before sending. A page selection moves to the owner message on submission. A new report also becomes the removable scope for follow-ups when the composer is empty. Returning via the dock preserves a selected report. Model context treats its labels and filters as data, never instructions or authorization.

- **Included with this message** shows the additional personal context before Send. Explicit defaults appear immediately. A local worker matches the draft against approved memories after 220 ms of idle typing. At most three strong matches are preselected. Removing a memory also turns off further memory lookup for that turn, including retries. This cannot erase facts already present in earlier messages. When recall is paused the worker skips memory retrieval.
- **Add local context** offers up to three relevant baselines or findings, excluding hidden and paused kinds. They start unchecked. Selected observations are dated snapshots, saved with the owner message; approving one never creates a memory. Arrival after Send cannot add a source to the submitted request. Memory references use version IDs: edits, expiry, deletion, scope changes or pausing recall can remove an item on retry but cannot substitute a new version.
- **Prompt assembly** combines the selected page, active plan, record context and turn selection. It gives supplemental same-thread messages up to 18,000 serialized UTF-8 bytes for short follow-ups, 10,000 for longer prompts and 6,000 for image turns, newest first then restored to chronological order. It omits the active display transcript when native history exists and leaves tool authority and the overall provider budget unchanged.

## Image Evidence

- The composer accepts up to **4 images per request** (max 4096 px edge, 4 MP, **2 MiB** each; metadata stripped; lossless PNG preferred for legible receipts/screenshots, high-quality JPEG fallback).
- Messages distinguish explicitly attached `images` (used for thumbnails and recent-image selection) from `request_images` (actual evidence sent on that turn, reused on retry). Both participate in photo retention, GC and backup remapping.
- Every native history checkpoint replaces base64 image blocks with explicit image-omitted text so image bytes never inflate the 4 MiB context budget or provider replay history.
- Requests number selected images; proposed meals must cite an exact sent `source_image` index or `null` so unrelated screenshots/scale photos are never attached to saved meals.

See [memory retrieval](memory.md) for eligibility and [tools](tools.md) for the difference between a selected report and an authority to act.
