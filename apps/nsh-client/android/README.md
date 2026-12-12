# Android host for the mixed NSH client

This host provides generic foreground Bluetooth LE transport to the NSH/Rust
application. It loads the TSX bundle from APK assets. Installed extensions own
device pairing flows and packet formats; Rust reviews the measurement evidence
and commits confirmed records.

## Build

Use NSH **0.9.0**, Android SDK/API 35, build tools 35.0.1, an Android NDK for
NSH's native build, and JDK 17. The checked Gradle wrapper pins Gradle 8.13;
AGP 8.9.2 and Kotlin 2.1.20 are pinned in the build files. Target API 35 stays
aligned with the validated NSH host; newer SDKs preinstalled on CI runners do
not change this choice. Lint excludes only `OldTargetApi`, the deliberate
phone/arm64 ABI choice and approved icon shape; all other warnings remain errors.

From the repository root:

```sh
./tool/build-nsh-android-host.sh runtime
./apps/nsh-client/android/gradlew -p apps/nsh-client/android testDebugUnitTest lintRelease
./tool/build-nsh-android-host.sh debug
./tool/build-nsh-android-host.sh release
```

`runtime` prepares the Java SDK and icon for Kotlin compilation/tests without
building the mixed native library. `prepare` builds the mixed APK and extracts
inputs without running Gradle. `NSH_BIN` selects the CLI; `NSH_MIXED_APK` can
reuse a previously built mixed APK; `NSH_ANDROID_AAR` can select the matching
SDK. The script checks or installs the CLI-matched Android runtime,
before pinning the runtime path, and verifies the exact 0.9.0 Java SDK digest. The default embedding
SDK download also verifies its pinned official release archive checksum.

The unified `nsh client` workflow checks host changes with JVM tests and strict
release lint; release commits run the same checks during APK assembly before
signing. Use `./tool/check.sh --ci android-host` from the repository root to check
the host without building the NDK library.

Only **classes.jar** and the consumer rules are taken from the embedding AAR.
Its prebuilt `libnsh.so` is never shipped: the application-linked library comes
from the mixed app's own NSH package. Generated files live under `.nsh/` and
`android/app/generated/`; both are ignored. The app id, version and build are
read from `nsh.json`. Its `android.allowBackup` setting disables system backup
in NSH's generated package. The app-owned host has its own manifest and data
extraction rules. The default NSH private storage path is retained. Like the official standalone
runner, `NaviStandalone` gives NSH ownership of system-bar appearance so its
icons follow the app’s light/dark choice.

The release APK is unsigned and non-debuggable:
`app/build/outputs/apk/release/app-release-unsigned.apk`. Apply the existing
`tool/sign-nsh-apk.sh` in CI using the fixed repository release key. A debug APK
uses the local Android debug key and the separate `com.naviwealth.app.bledev`
application id, preserving any installed release and its data.
Building this host does not publish or install anything.

Both APK variants compress native libraries for direct APK distribution.
Android extracts them during installation, reducing the download size at the
cost of additional installed storage compared with mapping uncompressed
libraries directly from the APK.

NSH 0.9.0 analyzes the mixed entry and selects release runner features rather
than building its full default runtime. Keep `plot` in `nsh.json` because
extension bundles loaded after startup use it; JS, SVG and the updater are
selected by the entry. NSH packages the native library with the generated
`runner` profile, which overrides Cargo's release settings. The Android build
script sets `opt-level = "s"`, Thin LTO and eight codegen units on that profile
so LLVM can work in parallel. This favors faster builds at the cost of a
larger extracted library; measure both the compressed APK and the installed
library when tuning. Unwind behavior and NSH's separate crash symbols remain
unchanged.

## Hardware contract

The app-owned bridge registers before extension pages load. The native
`Hardware` service checks the installed revision, active scope, foreground
lifecycle, granted `use-ble` permission, and declared GATT profile. It issues
one session lease at a time; trusted application code binds the Android
transport with a private token not returned to the extension. The platform
checks that token on each operation.

- `ble.status` returns availability, Bluetooth state and permission state.
- `ble.scan.start` receives the leased session ID, reviewed service UUID
  and optional name prefixes, and timeout (1–30 seconds). It requests device
  permission after an owner action. Discovery is filtered by the service UUID
  or a reviewed name prefix. `ble.scan.stop` cancels scanning.
- `ble.connect` receives the leased session, address and reviewed service,
  write and notify characteristic UUIDs. It resolves only after GATT discovery
  and notification subscription for those identities.
- `ble.disconnect` cancels permission continuations, scanning and connection.
- `ble.write` queues a single 1–512-byte base64-encoded GATT write against
  the reviewed characteristic. It prefers Write Without Response when
  available, falling back to Write Request. ATT limits still apply; the
  bridge does not fragment protocol bytes. It resolves on the write callback,
  with at most 16 pending writes and an 8-second per-write deadline.

Events always carry the session ID. Device events include address, name,
RSSI, manufacturer data (decimal company-id keys to base64 bytes), advertised
service UUIDs and service data (UUID keys to base64 bytes). Notifications
include the leased service and characteristic UUID and base64 data.
Connection events report `connecting`, `ready`, `disconnected` or
`scan_stopped`; errors have bounded code and message. The native receiver
rejects events from stale leases. Extension code still validates device
identity and packet format; a matching name or service alone does not prove
a valid measurement.

The host supports Android 8+ with foreground location permission and, on
Android 12+, Nearby devices permissions. Precise location and system Location
must be enabled for scanning: the `neverForLocation` assertion filtered this
AFU-WL-TZ-A1's advertisements on the tested phone. The app does not read
location coordinates. It never requests background
location, advertises, bonds automatically or starts a background service.
Cancellation, backgrounding, destruction and Bluetooth-off close the current
session; generation fences reject late callbacks. Permission dialogs that
complete after cancellation cannot resume an old measurement.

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
for explicit owner review and confirmation. An optional quiet local notification
opens the pending receipt review directly.
Auto-capture settings reports the actual service connection; use **View capture
diagnostics** for the unified trace history of scan and receipt results, including
source, text-field count and rejection reason without raw screen content.
Payments without a readable result page
still require another authorized source or manual receipt sharing.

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

Normalized evidence goes through the same private receipt spool and explicit
review as screen and SMS captures. The delivery ID distinguishes repeated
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
Ledger changes still require explicit owner confirmation and duplicate review.

If automatic permission is unavailable, a complete, explicitly shared bank
purchase notice can be normalized through the ordinary text share path.
Sharing requires a full transaction date including year, because it supplies
no trusted delivery metadata; it generates a distinct local evidence identity.
Unknown or incomplete shares remain ordinary unsent composer text.

## Evidence boundary

The NSH 0.9.0 host passes debug and release JVM tests (49 each), release lint,
and unsigned arm64 assembly (2026-12-10). An initial mixed 0.9.0 migration
build upgraded the development-only `.bledev` app in place on the Android
emulator, preserving its existing records and opening Today, Settings,
diagnostic history and a correlated execution trace. Physical-device checks
remain separate.

The NSH 0.8.0 upgrade passes release lint, debug and release JVM tests and
unsigned arm64 release assembly (2026-12-03). Both the NSH-generated and
app-owned APKs declare `allowBackup="false"` and carry data extraction rules.
On the Android 16 emulator, the weight sheet kept its save action above the
keyboard and preserved the value when Back dismissed the keyboard. The
encrypted backup opened the system chooser, and cancelling it left the
last-export status unset.

The packaged NSH updater checked GitHub at launch and on a manual refresh
on the Android 16 emulator. Settings showed the installed version was up to
date and the manual refresh advanced the stored check timestamp.

Text shares reached the unsent conversation composer from a cold launch
and from a running app on the Android 16 emulator. The running app
received the second share in the same process.

The NSH 0.7.1 upgrade passes verified runtime preparation, release Kotlin/Java
compilation, both BLE session-gate JVM tests, strict release lint and complete
arm64 unsigned release APK assembly (2026-11-26). The
preparation script also rejects the previous CLI and Java SDK. System-bar
appearance follows the official standalone setup; its appearance and
configuration-change behavior still need device verification.

Kotlin compilation, unit tests and Android lint check the host without a
physical scale. Full measurement, GATT behavior, permission revocation,
suspend/resume and upgrade data retention
still require physical-device evidence, as do sharing from Alipay, WeChat,
Gallery and Files (cold start and running) and `singleTask` behavior with
notifications and the system Back.

For the historical AFU-WL host evidence below, the side-by-side debug APK
used its then-current `NaviScale` Logcat tag to record scan/connection timings,
GATT status, notification-frame counts and advertisement identifiers.
The D5 high bit is an unverified wire marker, not proof of a stable reading.
No addresses, profile values, measurements or packet payloads were logged.
The temporary Logcat tags have since been retired. For current Bluetooth
diagnostics, use **Settings → Data & privacy → Diagnostics & logs → Bluetooth**.
The generic bridge records permission decisions, aggregate scan counts,
notification counts and fixed connection/write outcomes in the local history;
detailed mode adds first-result/match and intermediate transport timings.
The Rust lease and Android events share a random diagnostic trace, independent
of device and session identifiers. No advertisement identifiers, addresses,
names, service UUIDs, manufacturer data or packet payloads enter the log.

2026-11-18 scan comparison: with `neverForLocation`, multiple scans received
hundreds of unrelated advertisements but no AFU-WL-TZ-A1. Removing that flag
and granting precise location revealed the target in 49 ms, at -60 dBm.
Its identity was in seven bytes of `27AC` Service Data rather than `27AC`
Manufacturer Data. The same permissions apply to debug and release.

The subsequent DF/08 session connected and subscribed in 3.0 s, received
live D5 notifications, a stable D5 at 19.0 s, and D6 impedance at 27.0 s
from connection start. The owner confirmed that weight and body composition
appeared. This verifies one foreground measurement on this phone; numerical
comparison against the scale display/reference, lifecycle and permission
revocation, and upgrade retention still require separate acceptance.

2026-11-18 physical check: direct connect, service discovery, notification
subscription, and the profile write callback succeeded in 1.0–2.4 s. In a
full 30-second measurement window, the host received four D8 history frames
at startup and no D5 live weight or D6 impedance frames. Both builds used
Write Without Response on this scale. This verifies transport setup on the
tested phone, not successful live measurement. D8 does not create a draft.

The verified `AFU-WL-TZ-A1` advertisement selects the DF/08 time
initialization documented by the
[ScaleMe live protocol](https://github.com/bugwz/ScaleMe/blob/81ab69c53fe3c8b057449498f82b8e68cfb5a421/ScaleMe/Infrastructure/Bluetooth/Protocols/Wolai/WolaiAFUScaleAdapter.swift).
2026-11-19 protocol review of the installed manufacturer's app found that
clock synchronization is followed by a user-profile write. DF/08 alone
does not carry the impedance-enable flag. Initialization now sends DF/08,
then D0 with the current profile and impedance enabled, on every connection.
Both writes must succeed before the UI reports readiness or remembers the
device. Both commands use the supplied timezone offset in quarter hours;
DF/08 no longer hardcodes UTC+8. Other verified AFU-WL models still use D0
profile/time initialization. This does not acknowledge or import D8 history,
or send a clear command.

2026-11-19 physical check of this two-command sequence: both DF/08 and D0
received successful Android write callbacks; live D5 notifications followed.
Stable D5 arrived at 21:26:26.531 and D6 at 21:26:34.183 (7.652 s later).
The owner confirmed that the scale display automatically entered impedance
measurement and the app displayed body-composition results. The resulting
draft remained available for explicit confirmation. This verifies this
phone/scale session; repeated reconnect and cold-start coverage remain
separate from this single successful measurement.
