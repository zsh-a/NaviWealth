# What travels with a message

The visible timeline spans the whole thread. A model request uses a bounded segment, selected evidence and the current turn's permissions. Scrolling further back does not add messages to a request.

## Threads and segments

Main is permanent. A topic materializes at the first draft change. Pinning, folding and archiving affect local presentation; archiving does not remove pending proposals. Earlier display messages page from SQLite. A search or action resolves the original segment.

A segment holds at most 4 MiB; local history holds up to 256 MiB and 4,096 segments. On a new submission near the limit or after a destination change, move the composer atomically into a fresh segment of the same thread. Keep provider tool IDs and attempts in the old segment. Quote any earlier display excerpt as untrusted data.

## Selecting evidence

An empty composer can inherit a page, selected report or record. The owner can remove it, choose one period or report and attach up to four references. Message excerpts exclude images and folded content. Save selection at Send. Late results cannot add evidence to a submitted request.

- **Date:** starting from Records carries the selected day into the message and any retry. Keep unrelated drafts separate. If the model proposes a different day, resolve it per row before confirmation.
- **Memory:** match locally after typing pauses. Preselect at most three strong matches. Removing a memory disables additional lookup for the turn and retries. Recheck the [exact revision](memory.md) on retry; never silently substitute a revision.
- **Local findings:** offer up to three relevant dated snapshots, initially unchecked. Selecting one does not create a memory.
- **History:** budget supplemental excerpts by prompt size and image presence. Select newest first, then restore chronological order. Do not duplicate the active transcript when native history exists.

## Compaction

A turn allows 120,000 serialized UTF-8 bytes of text context. If a new submission exceeds the budget, summarize earlier complete turns while retaining the two latest prior user turns verbatim. Up to two tool-free calls share the run's request limit and Stop action.

Bind the summary to a digest of the canonical image-redacted history prefix. Persist summary and source together. On failure or an oversized turn, trim whole turns with a visible notice. A summary carries neither authority nor cross-task memory.

## Image evidence

Accept up to four images per request, each at most 4 MP, 4,096 pixels on an edge and 2 MiB after preparation. Strip metadata. Keep thumbnail attachments (`images`) separate from what was sent (`request_images`). A retry uses the latter. Both sets participate in retention and backup remapping.

Replace inline image bytes with omission markers in history. A proposed meal cites a numbered sent image via `source_image` or explicitly gives no image. This keeps an unrelated screenshot out of the saved meal.

[Conversation lifecycle](overview.md) · [User controls](../../guides/personal-agent.md)
