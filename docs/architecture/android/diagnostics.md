# Android diagnostics

[Android host and build](../../../apps/nsh-client/android/README.md) · [Device acceptance](../../testing/device-acceptance.md)

## Local diagnostics and trace history

Open **Settings → Data & privacy → Diagnostics & logs**, or **View capture
diagnostics** from Auto-capture receipts, to inspect retained event history.
Module, level and time filters narrow the recent list; tap an event with a trace
to inspect its timeline or paste its copied trace ID. The native list shows up
to 200 events per query; export includes all retained events. The
standard recorder keeps terminal decisions and service lifecycle events;
select payments, Assistant, Bluetooth, Keyboard & layout or all modules and
start detailed diagnostics to retain finer payment scan, tool and transport
stages or keyboard-show performance samples for 15 minutes. The keyboard
sampler records frame intervals and change counts for one bounded 700 ms
window, without recording text or layout values. Other modules retain their
key operations in standard mode.
Refresh after reproducing the issue. **Export report** shares
a local JSONL report through the Android share sheet; clearing logs does not
change the ledger or pending receipts.

Android owns one bounded asynchronous writer independent of the Activity and
Rust runtime (`DiagnosticEvent.kt`, `DiagnosticStore.kt`, `Diagnostics.kt`).
The private log directory stores up to five 2 MiB segments, with a seven-day
retention window; cleanup happens on use. The temporary export is separately
limited and pruned. There is no background polling, network exporter, or
business backup of diagnostics. Repeated routine scan outcomes are coalesced
in standard mode, and overload drops lower-priority events with an explicit
count. Diagnostic records accept only fixed vocabulary and bounded numeric
measurements. Detailed payment events add the parser rule/version, evaluated
field-presence flags, visited node slots, extracted text-entry count, limit
dimension, timing and cache hit to existing stages. No extra scan or
payment-text retention is performed. An export summary includes the current
session's total, supported-source and disabled supported-source notification
callback counts, dropped and suppressed counts (including zero), recording mode, build/NSH version,
device model and available versions of the two supported payment apps.
Session IDs identify processes; engine IDs identify an Activity's Rust engine.
Raw screen, notification, SMS, OCR, AI, credential and business
data never enter this store, including in detailed mode. Android 11+ also
records a fixed prior process-exit reason when the OS provides it; no stack
trace or exit description is retained.

Each admitted capture has a random trace ID. The atomically saved receipt
envelope carries `NAVI-TRACE/1 <32 lowercase hex>\n` ahead of canonical text;
Rust accepts legacy plain receipts and strips/validates this metadata before
calling the signed importer. Logs distinguish receipt collection, parser
decision, duplicate versus write failure, host handoff, Rust parsing and
review queue insertion. Rust records the duplicate rule and, for an existing
pending receipt, its opaque trace ID, never the amount, merchant or order number.
The pending queue retains the opaque ID across restart
and backup/restore (schema 64); review preparation/opening, explicit discard,
ledger commit, record-state refresh and undo follow the same trace.
Page-capture reminders use one outstanding local notification rather than one notification per observation; the native overlay does not restart while already visible. The receipt queue owns the actual result, clears the reminder after its pending items are consumed, and reports recent success, duplicate and failure outcomes in Auto-capture settings. Notification and SMS sources queue without a local reminder. Correlation uses the random diagnostic
ID, not an order number or business hash.
