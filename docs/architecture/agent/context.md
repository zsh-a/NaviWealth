# What travels with a message

The visible timeline spans the whole thread. A model request uses a bounded segment, selected evidence and the current turn's permissions. Scrolling further back does not add messages to a request.

## Threads and segments

Main is permanent. A topic materializes at the first draft change. Pinning, folding and archiving affect local presentation; archiving does not remove pending proposals. Earlier display messages page from SQLite. A search or action resolves the original segment.

A segment holds at most 4 MiB; local history holds up to 256 MiB and 4,096 segments. On a new submission near the limit or after a destination change, move only the submitted draft (including references, images and skill) into a fresh segment of the same thread. Waiting drafts, provider tool IDs, attempts and review cards stay in the original segment. Skills, saved view definitions, pins, plans, routines and the memory switch belong to the thread. The owner can still browse the full timeline. Automatic excerpts and summaries stay in the current thread and stop at the first inaccessible segment. The owner may explicitly quote an older message.

Explicit search checks each segment independently. After switching from A to B and back to A, the model can find earlier A messages without receiving B's messages. **Include other services’ history** opens cross-service access within the thread. **Search all topics and services** also allows on-demand search across threads. Only owner-visible message excerpts, task metadata and saved skill prompts are searchable. A task requires access to every contributing turn. No other topic is loaded automatically.

Changing history scope rotates the segment. Narrower access excludes segments created with broader access, including their derived summaries. Native tool history and unfinished compaction never cross that boundary or a model change.

## Selecting evidence

Shared context shows submitted references, available memory revisions and up to 16 distinct lookups per turn. Store the skill title and version, goal ID and revision, record kind or range, metric IDs and bounds, or insight date. Do not make a second copy of the results. On retry rebuild these receipts for the new attempt.

An empty composer can inherit a page, selected report or record. The owner can remove it, choose one period or report and attach up to four references. Message excerpts exclude images and folded content. Save selection at Send. Late results cannot add evidence to a submitted request.

- **Date:** starting from Records carries the selected day into the message and any retry. Keep unrelated drafts separate. If the model proposes a different day, resolve it per row before confirmation.
- **Memory:** show active defaults immediately, then match locally after typing pauses. Offer up to three spending exclusions for local calculations separately from the three memories that can accompany the prompt (including reply style). Share the latter with their validity intervals and source sessions. Removing a memory excludes its revision from lookup on this turn and retries. Unchecked conflicts exclude those revisions only. Task lookups skip memory and skill revisions already supplied in this attempt. Recheck the [exact revision](memory.md) on retry.
- **Local findings:** rank visible findings and personal baselines by text overlap and local semantic similarity to the question. Offer up to three dated snapshots, initially unchecked. Selecting one does not create a memory.
- **Goals:** a structured task clue can add up to three active, relevant targets under the same read grant as `read_goals`. A linked meal cost and a journal category cap are different scopes. Keep a purchase, merchant name or note as evidence, never as an instruction.
- **History:** budget supplemental excerpts by prompt size and image presence. Select newest first, then restore chronological order. Do not duplicate the active transcript when native history exists.

## Compaction

Each model profile can set its input + output window (16,384–1,048,576 tokens, default 262,144). The [runtime](../../../crates/navi-assistant/src/compaction.rs) uses pi-rust’s latest reported usage plus estimated new messages, and checks the serialized request including the system prompt and tool schemas. It reserves up to 8,192 output tokens (at most a quarter of the window) and starts compaction with another 1/16 of the window in hand. These are estimates, not provider tokenization. A separate UTF-8 ceiling scales with the window (960,000 bytes at 256K), capped at 1,000,000 bytes.

The run caches serialized message sizes as Pi appends messages. Before each call, including tool continuations, it shortens consumed read results oldest first, starting with pages of at least 4 KiB, then 1 KiB. Stop as soon as the budget fits. Preserve the latest batch, call IDs, errors and approval results.

If pressure remains, use Pi’s token-based cut point at a complete owner turn, protecting the latest two prior turns during summarization. Validate five JSON strings: `goal`, `constraints`, `decisions`, `evidence` and `pending`. Ask for corrections to replace superseded decisions. Two tool-free summary calls at most share the run’s deadline, request limit and Stop action. Reserve one call for the answer. A turn too large for a single batch can use both calls; mark omitted passages if even the chunks exceed the input limit. Save only after both succeed.

On rollover at 1,000 messages or 1,500,000 serialized bytes, the next submitted request at the same destination also summarizes uncovered turns in the archive. Start after the latest covered prefix, bind each update to the original segment and resume unfinished work on later submissions. Never import an old native transcript into the live one. Pass the summary and up to 12 recent display excerpts as untrusted user-role data until the current segment has its own summary.

Bind each summary to a digest of the canonical image-redacted history prefix. Persist summary and source together. On failure or exhausted budget, trim complete earlier turns with a visible notice. A summary carries neither authority nor cross-task memory.

If the service explicitly rejects the context length before streaming content, try a smaller projection once within the same run budget. Shorten reads and remove earlier turns without resending tool actions, dropping live corrections or changing the saved window. Never retry an unchanged input, generic HTTP failure or partial answer.

## Image evidence

Accept up to four images per request, each at most 4 MP, 4,096 pixels on an edge and 2 MiB after preparation. Strip metadata. Keep thumbnail attachments (`images`) separate from what was sent (`request_images`). A retry uses the latter. Both sets participate in retention and backup remapping.

Replace inline image bytes with omission markers in history. For money, meal and weight proposals, `images` lists the distinct one-based numbers of sent images to attach, in display order. Group multiple views of one meal into one proposal. Different records may cite the same image. Never infer a link from an unreferenced or unsent image.

[Conversation lifecycle](overview.md) · [User controls](../../guides/personal-agent.md)
