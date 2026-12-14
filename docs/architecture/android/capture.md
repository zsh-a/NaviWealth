# Incoming shares and payment evidence

[Android host and build](../../../apps/nsh-client/android/README.md) · [Device acceptance](../../testing/device-acceptance.md)

## Sharing into the app

`MainActivity` is `singleTask`, so another app's share reaches the running
instance (`onNewIntent`) instead of starting a second engine and SQLite writer.
It accepts `SEND`/`SEND_MULTIPLE` for `image/*`, `text/plain`, CSV and XLSX.
`IncomingShare` copies the shared text (at most 4,000 characters) and up to
four `content:` streams of at most 25 MiB each into app-private
`cache/naviwealth-incoming/` off the main thread; `file:` URIs and this app's
own provider are refused, legacy copies and cache copies older than a day are
removed on start. It then sends one `share.received` event (`{text, files:[{path, name,
mime}]}`). NSH queues the event until the Rust app subscribes, including when
the share launched the app. Rust reads only plain files directly inside that
folder, removes each copy, and opens images and ordinary text as an unsent
capture draft, a statement file in its review, or explicitly shared supported
payment receipts in the local pending queue (`src/platform/incoming.rs`). No remote
model call, ledger write or upload happens without the owner's confirmation.
There is no host call to whitelist.

A single owner-shared image without a text note is checked by Rust's
`navi-ocr` host capability, using RustO! 0.4.1 and the embedded PP-OCRv6 Tiny
models (see [model provenance](../../../third_party/ppocr-v6-tiny/VENDORED.md)).
The Rust share queue keeps arrival order and runs OCR on a blocking worker.
Source decoding is capped at 64 MiB, sampled input at 4 Mi pixels / 4096 px
per edge, and detector/recognizer tensor shapes are bounded. The engine is
released after recognition. The candidate gate checks complete,
high-confidence receipt-shaped text before the existing signed
statement parser performs semantic validation and pending-queue insertion.
The share host no longer performs OCR or includes OpenCV/ONNX Runtime. An
incomplete or conflicting result preserves the original image in
the ordinary unsent conversation. No device screen, other application window,
or remote OCR endpoint is accessed. Receipt recognition coverage and latency on
the owner's actual images remain a physical-device acceptance item.

## Auto-record known payments

In **Settings → Auto-capture receipts**, turn on **Auto-record known payments**
and confirm once. This setting defaults off and does not enable any capture
channel. In review, link the payment method to an account, pick the category
and turn on **Remember category for this payee**. Confirming the review saves
the choices. The next matching payment can go straight to Records.

Only newly queued Android captures qualify. The canonical receipt must show
both the actual payment method and merchant. The method must match a saved
account for that provider exactly; the merchant must have a confirmed expense
category. A card suffix, provider default or category suggestion is insufficient.
Current notification evidence lacks a payment method and bank SMS lacks a
merchant, so both still need review. Manual shares, OCR, statement files and
Agent proposals always follow their own confirmation flows.

The host stages the whole delivery before checking it against the journal and
pending evidence, including other channels. Uncertain matches, conflicting
observations, future dates and payments arriving during another import review
stay pending. A changed database revision or revoked grant cancels the automatic
write. Ledger postings and evidence removal commit together.

**Undo** on the notice or in capture settings returns the latest unchanged
batch to review in this session. Enabling the setting, restarting, redelivery
and Undo never auto-record the pending queue. A backup restore turns the setting
off and clears the Undo action.

For a single pending receipt, Today and Records name the field to check. Tap it
to open account selection, category editing, payment details or a possible
duplicate comparison. Close the editor to inspect the rest before confirming.
If a file import is open, finish it first. Multiple receipts keep the batch
review, with the selected count and per-currency totals.

## Reviewing the same payment across channels

Today and Records open the same pending queue. Review preselects ready new
payments, not possible duplicates. A receipt with a known payment account
keeps that account when the owner corrects its category. A card label such as
`招行信用卡（1234）` can reuse a remembered `招商银行信用卡(1234)` mapping;
conflicting matches require a choice.

For example, a WeChat payment at 12:10:43 and a bank SMS at 12:10:00 for
¥38.50 can refer to one purchase even if the wallet and card were mapped to
different accounts. The [import review](../extension-platform.md#9-unified-statement-import)
shows the saved entry alongside the receipt. **Already recorded** removes only
that receipt from the queue. **Select payment** includes it as a separate
transaction for the next explicit confirmation. If neither payment has been
saved yet, confirm the correct one first; no time match silently drops evidence.

When another batch follows, Undo remains available beside the saved count.
Undo returns the consumed evidence to the queue and removes only unchanged
entries from that batch. Undo after removing a duplicate restores only its
receipt. Both actions preserve unrelated pending work.

## Accessibility auto-capture

`PaymentAccessibilityService` is an opt-in, local-only Android
`AccessibilityService` restricted to WeChat (`com.tencent.mm`) and Alipay
(`com.eg.android.AlipayGphone`). It is inactive until the owner enables both
Android's system Accessibility service and NaviWealth's in-app toggle under
**Settings → Data & privacy → Auto-capture receipts**.

The in-app toggle controls Android event subscriptions at runtime: when off,
the connected service receives no window events or requests for interactive
windows; turning it on restores only the same two allowlisted applications.
When on, rapid layout notifications are coalesced without postponing the first
check indefinitely: the initial window check waits 120 ms after event delivery,
with at least 350 ms between scans. A newly observed window may receive one
bounded settling retry if the active window, text or payment amount is not ready.
At most one snapshot is parsed at a time with one pending window check, and identical snapshots in
the same window are not parsed repeatedly within a short three-second window.
Only the fingerprint of the last parsed snapshot is retained, not its text.
Each read is capped at 320 node slots (including unavailable children), 64
levels below the root and 320 text fields; a screen exceeding a bound is
skipped rather than interpreted as a complete receipt. Password and editable
nodes are also rejected; only active application windows are eligible.

When enabled, `PaymentScreenExtractor` inspects bounded window text in memory
for completed payment-success or bill-detail screens. For immediate payment
results it prioritizes explicit paid amounts over promotional or original prices
and rejects conflicting totals. The extractor uses the provider order ID when
visible and a local observation ID otherwise. It rejects refunds, income,
unpaid states and unrelated screens, and writes normalized receipt text
atomically to app-private `files/naviwealth-auto-receipts/` via
`AccessibilityReceiptSpool` (idempotent SHA-256 filenames, capped at 200 files
/ 4 KiB of receipt text each, plus an opaque trace header). Raw screen text is never persisted or uploaded. `AccessibilityBridge`
drains spooled files into Rust (`src/platform/accessibility.rs`), which validates
paths, removes each copy and enqueues valid receipts into `finance_receipt_queue`
before applying the auto-record rules above. An optional quiet local notification
opens the pending receipt review directly.
Auto-capture settings reports the actual service connection; use **View capture
diagnostics** for the unified trace history of scan and receipt results, including
source, text-field count and rejection reason without raw screen content.
Payments without a readable result page
still require another authorized source or manual receipt sharing.

## Payment notification receipts

The separate **Payment notifications** switch under **Settings → Data & privacy →
Auto-capture receipts** defaults off. Android 8.1+ requires the owner to grant
NaviWealth notification access in system settings. This grant covers all app
notifications at the operating-system level; the service checks the in-app
switch, grant and package allowlist before inspecting notification content.
Only new, freshly posted WeChat Pay and Alipay notifications are eligible;
there is no history query, polling, notification dismissal or network call.

The first parser accepts bounded, explicit completed CNY payment, automatic
deduction, agreement deduction and renewal templates with a unique positive
amount. A labeled merchant is optional. Pending renewals, failures, refunds,
income, verification codes, message-style notifications, grouping summaries
and unknown or conflicting formats are ignored. The fixture templates do not
establish coverage of actual Alipay or WeChat notification versions.

Normalized evidence goes through the same private receipt spool as screen and
SMS captures. The delivery ID distinguishes repeated
notification callbacks, not transactions; the date is the observed notification
time, labeled for review, and the actual payment account/time must be checked.
Possible duplicates with screen or bank evidence are retained for review, not
silently merged. Turning the switch off stops content processing immediately;
the system grant can also be revoked independently. No original notification
content is persisted or uploaded.

## Bank SMS receipts

Bank SMS auto-capture is a separate, default-off owner setting. Enabling it
requests only Android's standard `RECEIVE_SMS` permission; the manifest
receiver stays disabled until the owner has opted in and the permission is
granted. Denial, revocation or an unavailable telephony capability leaves
capture off. Android also restricts which installers may grant this
[permission](https://developer.android.com/reference/android/Manifest.permission#RECEIVE_SMS).
There is no installer/permission workaround, inbox reading, SMS sending,
continuous service or polling. Turning the switch off disables the receiver.

The first parser recognizes only a bounded, complete CNY purchase-notice
grammar signed by 招商银行, 建设银行, 工商银行, 中国银行 or 农业银行,
paired with their national service numbers (95555, 95533, 95588, 95566,
95599). Alternate ports and bank-specific message formats are intentionally
not inferred. These are parser-fixture contracts, not claims of real-bank
coverage; the owner must confirm on the physical phone. Notifications that
include verification, failures, transfers, repayment, foreign currency or
unknown material are not accepted as purchases. No raw SMS or unrelated
information is retained or uploaded. A missing year is inferred only from
an unambiguous transaction date within the 48 hours before delivery (China
local time, allowing five minutes of clock skew); a minute-only time has
seconds `00`. No missing transaction time or amount is invented.

Only normalized bank, card type, last four digits, transaction time, amount
and a local evidence identifier are passed into the existing private receipt
spool. The identifier is not a bank transaction reference: it distinguishes
different observed delivery metadata and is stable for the same delivery.
Sender and message metadata do not leave the receiver, and neither a sender
match nor a local receipt is evidence that a bank authorized a transaction.
SMS capture does not launch the app's activity or NSH engine. The existing receipt bridge
drains the spool on foreground entry or while the app is already active.
The supported SMS formats lack a merchant, so purchases stay pending for review.

If automatic permission is unavailable, a complete, explicitly shared bank
purchase notice can be normalized through the ordinary text share path.
Sharing requires a full transaction date including year, because it supplies
no trusted delivery metadata; it generates a distinct local evidence identity.
Unknown or incomplete shares remain ordinary unsent composer text.
