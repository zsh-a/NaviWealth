# Trace an Android operation

Open **Settings → About NaviWealth → Diagnostics & logs**, or **View capture diagnostics** from receipt settings. Filter by module, severity and time. Open an event to follow its trace or paste the copied trace ID. The recent list shows up to 200 events per query.

For an intermittent issue, enable detailed recording for the relevant module, reproduce it and refresh. Detailed recording lasts 15 minutes. **Export report** above the filters shares all retained events as JSONL. Clearing logs does not change the ledger or pending receipts.

## Identify an engine error

Filter by **App → Error**. Standard recording distinguishes app load failures, uncaught exceptions, unexpected engine stops, failed hot updates and asset load failures. In an exported report, match `engine_id` with `app.engine_load_requested` to identify the affected instance. The recorder uses only the NSH error category, never its message or stack. NSH itself may write error text to Android logcat before notifying the host; do not share unredacted logcat output.

## Follow a stalled conversation

Select **Personal Agent** and enable detailed recording. In one trace, `assistant.tool` brackets the native call. For a host tool, `assistant.dispatch` starts when the host receives it and succeeds when it sends the reply, even if the tool returned an error. Discovery marks entry into catalog lookup, related records, skills, memory and goals as applicable. A missing end event alone does not prove a hang: detailed recording can expire.

Standard recording keeps `assistant.tool_timeout` and distinguishes a failed conversation save (`assistant.save_session`), attempt registration (`assistant.start_run`) and answer resolution (`assistant.resolve`). These codes do not contain tool arguments or database error text.

## Follow a payment

Android assigns a random trace ID to an admitted capture. The receipt envelope requires a `NAVI-TRACE/1` header with 32 lowercase hex digits. Rust validates and strips the header before calling the reader.

Trace collection, parser decision, duplicate check, handoff, queue insertion, review, discard, commit, refresh and Undo. A duplicate can reference another opaque trace. A pending receipt keeps its trace across restart and backup restore. The log itself is not part of the business backup.

The 30-day counts use UTC posting days: current automatic and owner-reviewed receipt postings, plus duplicate observations aggregated by day. Deleting or undoing a posting removes its contribution. The sample of edits uses only the last 200 ingest events. None of these counts estimates missing payments.

In **Auto-capture receipts**, the five most recent outcomes are grouped by trace. A pending `review.prepared` event explains why a payment stayed in review: an unmatched payment method, unconfirmed merchant, conflicting evidence, an open review or an ineligible payment. For a successful `ledger.committed` event, `auto_record` means automatic posting and `manual_record` means owner confirmation. A later successful `ledger.undone` takes precedence. A successful `review.linked` opens the original payment without counting another commit. A tap resolves the trace against the live queue, then the last 100 on-device receipt links. A pending trace opens that payment and any matching evidence, never the next unrelated batch. An edited review cannot be replaced. Manual and automatic commits write the links atomically, including companion traces. Deleting the transaction removes its links. Links survive restart but are excluded from snapshots and cleared on restore. Transaction IDs never enter the log.

For QR payments, compare the notification and accessibility traces near the payment time. In detailed mode, `root_refreshed` reports the Android refresh result, not whether any text is available. Check `nodes_visited` and `text_entries` next. A scheduled scan with `event_type=notice` is a recheck, not another receipt. A notice with `method_found=true` contained an explicit payment method; other auto-record rules still apply.

Only screen capture can show a quiet local reminder. One outstanding reminder opens the queue and clears when it is consumed. Notification and SMS captures do not generate reminders.

## What is retained

The [Android host](../../../apps/nsh-client/android/README.md) owns one bounded asynchronous writer independent of the activity. The [Rust adapter](../../../apps/nsh-client/src/infrastructure/diagnostics/mod.rs) emits fixed stage and outcome codes. A logging failure must not change authorization, writes or scheduling.

- Standard mode coalesces routine scan results. Overload drops lower-priority events and records the count.
- Detailed mode adds timings, parser rules, field-presence flags and bounded counters without scanning again. Keyboard sampling measures frame intervals and changes for 700 ms, never text or layout values.
- Reports include recording mode, build, device and supported app versions, callback counts and suppressed events. Session IDs identify processes; engine IDs identify Rust engines. Android 11+ may report a fixed prior exit reason without a stack trace.
- Never retain raw screen, notification, SMS, OCR, model, credential or business content. Keep at most five private 2 MiB segments for seven days. Prune on use and bound the temporary export separately. There is no network exporter.

[Payment capture](capture.md) · [Privacy](../privacy.md)
