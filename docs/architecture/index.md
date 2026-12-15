# System architecture

Start with [a payment from capture to Review](overview.md). The phone holds the journal. The host decides what code can run, what data it can read and when a proposal becomes a record.

## Data and permissions

- [Committed data](data.md) — transactions, query revisions, media, backups and recovery.
- [Privacy](privacy.md) — local storage, consent and outbound requests.
- [Signed extensions](extensions.md) — installation, provider selection, scope and updates.

## Personal Agent

- [Conversation lifecycle](agent/overview.md) — submission, streaming, corrections, cancellation and retry.
- [Context](agent/context.md) — segments, source selection, compaction and images.
- [Saved memory](agent/memory.md) — version history, approval, ranking and invalidation.
- [Tools](agent/tools.md) — drafts, reports, plans, public research and extension calls.
- [Rust runtime](../../crates/navi-assistant/README.md) — provider and loop contracts.

## Android

- [Payment evidence](android/capture.md) — incoming shares, receipt OCR, accessibility, notifications and SMS.
- [Bluetooth](android/hardware.md) — permissions, leases and measurement evidence.
- [Diagnostics](android/diagnostics.md) — local traces, retention and export.
- [OCR validation](../../crates/navi-ocr/README.md) — fixture coverage and limits.
