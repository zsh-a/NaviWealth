# NaviWealth native client (NSH)

NaviWealth's native client, with a Rust shell and installed native TSX page providers on [NSH](https://github.com/longbridge/nsh)
0.8.1. Capture turns a description or photos into reviewable transaction, meal,
weight, trade, balance, security price or review note drafts using the owner's model. The home has four tabs: Today
(spending, intake and vitals), Records (all history), Assets (accounts, book balances and net worth), and Review
(the week or month, with recorded spending and the attributed net-worth
change). The Personal Agent action accepts text or images, opens a durable
Main thread and keeps editable record cards inline. Saving leaves a receipt
so chat, research and bounded multi-step tasks can continue.
Settings keep each change as it is made;
existing record editing, favorite meals and statement import work without a model account. Design
standards and the motion inventory: `DESIGN.md`.

Meals, weights and Garmin days live on the device in
`naviwealth.sqlite`, photos in the app's data directory, the model and Garmin
keys under their own storage keys. Optional encrypted backups go to the owner's
WebDAV folder. Garmin data comes read-only from Garmin's
Personal API with the user's own key. Photos go straight from the device to the base
URL you configure (Anthropic Messages, OpenAI Chat
Completions, or OpenAI Responses); there is no NaviWealth relay.

```text
src/
  domain/   host account/capture composition and shared health re-exports
  data/     device storage, photos, local time and device network adapters
  ui/       the app's styled components over nsh-base, and its tokens
  pages/    the home (Today, Records, Assets, Review tabs), unified conversation,
            meal editing, Settings and compatibility capture components
  i18n/     English and Chinese copy
  preview.rs  desktop-only preview seeding for design review
App.tsx     mixed entry mounting the retained Rust App and extension surfaces
tsx/        scale interaction and localized copy; no protocol or domain math
android/    Kotlin foreground BLE host and permissions, pinned NSH Java runtime
tests/      headless meal, weight, Garmin, review, backup and mixed scale flows
```

Meals, favorites, validation, repositories, nutrition, health-review calculations,
photo normalization and destination-bound consent live in `../../crates/navi-health`.
The client adapts those contracts to reactive signals and composes capture and
scale transactions with device-local evidence. Recognition, capture and connection tests use pinned pi-rust providers through
`../../crates/navi-assistant`. Capture streams provisional cards and suspends
`ask_user` until the owner answers. A schema-defined result tool returns a
strictly validated draft without executing a business write. Each saved
estimate records its model and prompt version.

## General assistant

The dock Personal Agent action opens a persistent thread. Main is permanent;
Threads contains explicit topics, local history search, durable tasks,
pending actions and approved memories. Earlier messages page into the same
timeline; task details link to the exact response, proposal or receipt. Changing models or rotating a full
context keeps the same thread and all earlier display messages, without replaying
native tool identities across destinations. Consent is bound to the provider,
destination and model: sending can include earlier messages from this thread,
images, account context, recalled memories and local records requested by tools.
Unsent input and attachments are durable local state; v3 consent requires
renewal. Opening the page alone makes no model request. The owner can create
or delete topical threads, stop a run and manage saved memories. Expand Run details on a
submitted message to see provider-visible thinking, tool names, native call IDs
and outcomes. Each explicit retry retains the original task and turn with a
separate durable attempt. Explicit clarification or revision continues
the task associated with the referenced artifact.

`../../crates/navi-assistant` embeds pinned pi-rust `rpi-agent` and `rpi-ai`
v0.29.0, with an eight-request/150-second run budget. Model input is bounded to
120,000 serialized UTF-8 bytes for text context. Current-turn images have a
separate bounded allowance (four images, 2 MiB each); persisted native history
replaces encoded image bodies with omission markers while local file references
remain in UI messages. Related follow-ups reattach only bounded recent images. An explicit new message can trigger a summary
of earlier complete turns using the same configured model; recent turns stay
verbatim and complete stored history is kept. Summary requests share the run's
budget and Stop action. If summarization fails or a turn cannot fit, the app
reports that some earlier context was omitted; reaching the total deadline
stops the task. Saved summaries belong to that
conversation and are reused after restart, without automatically starting work.
Provider-native history is bound to its model destination. There is no CLI,
shell/file tool set, dynamic plugin
loader, application server or unattended background scheduler.

App adapters live in `src/data/assistant*.rs`; the conversation UI lives in
`src/pages/assistant.rs`. Read-only record queries are date-bounded and paged.
Complete-period finance and health summaries reuse the domain Review
calculations, with exact native-currency money, explicit comparison dates,
missing observations and valuation provenance. Memory retrieval uses approved
saved facts. A memory tool creates a proposal that must be accepted before it
is saved. Record proposals appear as inline editable cards; revise_record can
change only a linked pending card and rejects stale edits. ask_user displays
clarification choices without blocking other chat. Account approval remains
local. Confirm and save writes the batch and receipt atomically; the conversation
continues. No second recognition request is needed. Older structured proposals
migrate into cards, and text proposals populate the unsent composer. A tool never receives unrestricted database or shell access.

Opening a pending draft from Today or Records loads its message even beyond the
last 40 turns and scrolls to that card. Back to latest returns to the end without
interrupting a task. A correction target shows the record summary and a Locate
action above the composer; saved receipts retain a short summary too. Batch
save and discard actions name their record count. Discarded cards offer Restore
draft during the current app lifetime; restoring the draft and removing the
discard receipt is one transaction and rejects changed outcomes. Removing one
record offers a transient Undo that rejects any newer draft edit. Neither
recovery path writes business records or calls a model. The attachment menu
also opens favorite meals, including without model setup, preserving unsent text.
`tests/interaction_review.rs` covers these recovery, navigation and favorite flows.

Web search optionally uses a Brave Search API key kept in app-private storage.
Search queries are sent to Brave; public-page fetches are bounded to 1 MiB and
check destinations, redirects and timeouts. Web content is untrusted evidence,
not an instruction to use local tools. JavaScript browsing, logged-in pages and
PDF parsing are not supported. Keys are excluded from backups.

Schema 22 introduced sessions, UI messages, runtime history, pending proposals
and approved memories; schema 23 marks structured proposal bodies and schema 24
adds source-bound conversation summaries. Summary and native history are saved
together and validated before restore; they never approve a proposal or create
a cross-task memory. Process restart marks running sessions interrupted; the
next model request requires another explicit user message. Pending proposals
remain unapproved. Delete and restore invalidate active work, and checkpoint
updates cannot recreate a deleted conversation. Assistant tables are included
in encrypted backups; schema 25 also includes linked record drafts, unsent
attachments and receipts. Legacy single-meal drafts move atomically into
linked cards at startup; the original photo, estimate, date, ID and provenance
remain available without replay. Unfinished drafts resume only on explicit
Send. Unlinked legacy drafts remain excluded. Restore
validates draft references and never executes tools. Pre-22 backups preserve
current assistant data.

The former Agent Runtime dependency has been retired. Review readings and
model connection tests use a bounded text-only call through the same pinned
provider libraries; record and general-assistance turns use the unified agent. See
[runtime architecture](../../docs/architecture/agent-runtime-current.md) and
[delivery gates](../../docs/roadmap/roadmap-nsh.md#general-assistant--owner-authorized-expansion-2026-11-27).

## Commands

```sh
cargo test                                  # unit tests and headless flows
cargo clippy --all-targets -- -D warnings
cargo fmt --check
nsh run                                     # GTK desktop window (phone-sized)
nsh run --target android                    # emulator/device dev host: build, debug-sign, install, launch
nsh check                                   # mixed TSX/native type check
NW_PREVIEW=afu-wl-scale nsh test tests/scale-mixed.test.ts           # mixed scale flow with local host fixtures
nsh test tests/share-mixed.test.ts           # Android host shares received in Rust
bash ../../tool/build-nsh-android-host.sh release # app-owned Android host, unsigned arm64 APK
bash ../../tool/build-nsh-android-host.sh debug   # side-by-side com.naviwealth.app.bledev APK
```

From `apps/nsh-client`, install the local TS formatter with `npm ci` and run
`npm run format` before committing. `npm run format:check` runs the same check as
release CI. Both commands cover `App.tsx`, `tsx/`, `tests/scale-mixed.test.ts` and `tests/share-mixed.test.ts`.
Run `nsh check` for the native bridge and TSX type check.

Debugging on Android from WSL2 against a Windows-side emulator (adb over
mirrored loopback, SDK layout, pitfalls): see *NSH Android debugging from
WSL2* in `../../docs/development/local-development.md`.

The Android release APK is built by the manual GitHub Actions workflow
`nsh client` (`.github/workflows/nsh-client.yml`). After the Linux checks and
Android build pass, the workflow signs the APK with the repository's fixed
Android release key (`KEYSTORE_BASE64`, `KEYSTORE_PASSWORD`, `KEY_ALIAS`,
`KEY_PASSWORD`) and uploads it as an artifact. `tool/sign-nsh-apk.sh`
signs the app-owned Gradle host package using separate store/key passwords from environment
variables, verifies its certificate against the keystore, rejects debug
certificates, and removes temporary key material on exit. Missing secrets or
failed verification fail the build. The unsigned APK used by the signing job
is retained for one day as an intermediate workflow artifact.

From v0.2.1 (build 4), releases keep this certificate for future in-place
updates. Older debug-signed APKs use different certificates and cannot be
overwritten by this release; preserve their data before migrating. Android
device upgrade and restore acceptance remains separate from CI signing checks.

The workflow's `diagnostics` input builds a diagnostic APK instead
(`NW_DIAG=1` at build time, artifact named `…-diagnostic-…`). Its Settings end
with keyboard diagnostics: shows, keyboard height, window and safe-area
changes, and late frames during the last keyboard motion. Release builds
compile none of it.

## AFU-WL scale

Install AFU-WL Scale from the Store to measure body weight over Bluetooth.
The extension includes an **Estimation algorithm** preference for new sessions: Segal BIA (legacy default), Wu 2015 (experimental), and Sun 2003
(experimental). The measurement page exposes the current choice and can recalculate
an unsaved measurement from its original grams, resistance and frozen profile.
This changes only the draft, rotates its review token, and never reconnects,
changes the default, or rewrites history. Failed recalculation keeps the old
review intact. Out-of-range experimental models offer another algorithm or
explicit weight-only saving rather than silently using Segal. Sun estimates
water independently; muscle remains a coarse proportional estimate.
The device's converted input is not verified against these models' original
measurement setup. Wu is limited to adults aged 18–75, 39–125.5 kg, BMI
15.9–43.1; Sun is limited to adults aged 18–94. Confirmed model versions
survive backup/restore, and Review plots each algorithm separately.

The installed, enabled extension contributes its measurement entry to Today
and its settings to Settings. Before installation there is no device entry. Log weight opens a prefilled conversation; the
weight editor corrects existing measurements. Today shows a full-width dated weight, weekly change,
body fat and BMI; composition joins only on that weight’s day. Garmin vitals
use a separate equal-width row. The overview reveals muscle, water, goals and
original measurement details without crowding the daily summary. Complete
height, date of birth and sex first. Birth date supplies completed age on
the local measurement date; legacy entered ages remain labelled until replaced.
Enable system Location and allow precise location
and Nearby devices when prompted; these permissions are needed to receive
this scale's Bluetooth advertisements, without reading location coordinates.
On first use, lightly tap the AFU-WL to wake it, scan
and select it. After a successful connection and initialization, the app remembers
the scale on this device. Next time, wake it and open the measurement page:
it makes one foreground connection attempt without scanning. A failed attempt
offers **Connect saved scale** or **Find another scale**. A retained draft takes
priority and opens for review without reconnecting. Step onto the scale when
prompted; live readings update without creating a save token until stable.
Closing or backgrounding disconnects; there is no background reconnect loop.
Review weight and optional impedance-derived composition before explicitly
confirming the measurement. Rust validates identity and packets,
creates profile/time commands and owns review tokens. Same-day replacement has
a second confirmation; closing keeps a completed local draft, while Discard
removes it. Manual weight changes and Undo reconcile composition and provenance.
BLE data stays on-device and never enters a model request.
Measurement details derive BMI, fat mass, fat-free mass, muscle mass and water
mass from that measurement's original grams, captured profile and estimates.
These are display-only and do not change stored evidence or old algorithms.
They are not guaranteed to match the manufacturer's proprietary composition
model; unknown visceral-fat/body-age/protein scores are not fabricated.

Use NSH CLI **0.8.1** for mixed checks and builds. The host build script pins the
matching Java inputs and extracts the app-linked native library from the NSH
mixed package. Plain `nsh run --target android` uses the generic development
host and does not provide these BLE handlers. The production unsigned APK is
`android/app/build/outputs/apk/release/app-release-unsigned.apk`; signing remains
in CI. Physical scale and signed upgrade acceptance remain open in the roadmap.

## Official package reuse

Built against the released [NSH 0.8.1 source](https://github.com/longbridge/nsh/tree/v0.8.1).
Buttons, fields, selectors, switches, sheets, date pickers and
plots already use `nsh-base`. The local `ui/` layer keeps the app's visual
styles and domain actions; the following additional behavior now uses official APIs:

| Area | Official API now used | App-specific behavior retained |
|---|---|---|
| Toasts (`src/ui/toast.rs`) | [`ToastManager`, `ToastStack` and `Toast`](https://github.com/longbridge/nsh/tree/v0.8.1/crates/nsh-base/src/toast) for lifecycle phases, toast semantics and layout | One message at a time, 4.5-second Undo across sheets without restarting its timer, and retiring only View when a new task opens |
| Scale algorithm choices (AFU-WL Scale extension) | [`Radio` / `RadioGroup`](https://github.com/longbridge/nsh/blob/v0.8.1/crates/nsh-base/src/radio.rs) in the extension and controlled `Toggle` / `ToggleGroup` in the scale picker | Existing styles and persistence. The picker closes when its selected choice is pressed again |
| Measurement algorithm preference (the AFU-WL extension and shared measurement SDK) | [Rust `Memo` as a TSX `Accessor`](https://github.com/longbridge/nsh/pull/3652) keeps the picker in step with the persisted preference | Rust validates and saves the default. Each draft owns its chosen algorithm |
| Choice chips (`src/ui/button.rs`, capture decisions and meal editing) | `Toggle` / `ToggleGroup` for pressed state and group interaction | Callers own selection, optional deselection and draft changes |
| Review month chart (`src/pages/review_calendar.rs`) | [`Calendar`](https://github.com/longbridge/nsh/blob/v0.8.1/crates/nsh-base/src/calendar.rs) for the heat-map month and recorded-day links | Heat shading, weight dots, locale week start and future-date restriction |
| Shared date choice (`src/ui/date_picker.rs`) | `Toggle`, `Button` and `Sheet` | Native press/disabled/pressed semantics, local calendar month, exact caller bounds, record dots and explicit confirmation; browsing a Records month can request Garmin data and empty dates are valid destinations |
| Expandable details in Settings, Assets, Review, editors and grouped Records | `Collapsible` for disclosure content | The app owns each disclosure's state, label and contents |
| Settings and capture disclosure buttons | `Button.expanded` exposes the current state to assistive technology | Existing labels, styles and actions |
| Currency-pair choices (`src/pages/prices_and_rates/rates.rs`) | `Tabs` / `Tab`, also used by the existing segmented control | The selected pair and its rates remain app state |
| Task sheet keyboard placement (`src/ui/sheet.rs`) | [`Sheet`](https://github.com/longbridge/nsh/blob/v0.8.1/crates/nsh-base/src/sheet.rs) now positions the panel using the Android dialog's keyboard inset | Planned sheet height, fixed actions and draft dismissal |
| Encrypted backup export (`src/data/backup_file.rs`) | [`nsh-extra::share`](https://github.com/longbridge/nsh/tree/v0.8.1/crates/nsh-extra/src/share) for the system chooser and its outcome | Sealed backup contents, last successful export time and the save dialog where sharing is unavailable |
| Incoming Android shares (`src/data/incoming.rs`) | [`on_host_event`](https://github.com/longbridge/nsh/blob/v0.8.1/crates/nsh-core/src/element/ambient.rs#L1397) receives host events in Rust, including shares queued before the listener is ready | The host batches text and files, and the app stages an unsent conversation or opens statement review |
| Update checks (`App.tsx`, `src/data/updates.rs`) | [`nsh/updater.checkForUpdate()`](https://nsh.dev/docs/app-updates/#use-it) fetches the manifest and returns the Android update offer | Daily and manual checks, the last successful answer across restarts, and an exact repository and release tag check before opening the link |

The release workflow generates `latest.json` with the official CLI and
publishes it beside the APK. The packaged updater reads it from GitHub's
latest release. The settings page can reuse cached results, including the
previous Rust updater's cache. Development runs without packaged updater
configuration show a disabled check button. Version 0.21.0 is the first
release configured to publish this protocol. See the
[release policy](../../docs/operations/branch-protection.md).

Some adapters still cover behavior absent from these official APIs. Android's
`ShareReceiver` emits individual file URLs without shared text or batch identity;
`IncomingShare.kt` keeps text and up to four images together as one unsent draft.
NSH 0.8.1 has no equivalent BLE transport. Its public Rust `fetch` aggregates the
response, so model SSE streaming uses pi-rust's native HTTP transport. Android's HTTP method
handling does not cover WebDAV's `PROPFIND`/`MKCOL`, which continue through `ureq`.
Money fields retain exact string decimals because the official `NumberInput`
uses floating-point values. SQLite repositories retain accounting and health
truth; NSH's bounded KV store remains a preferences store.
The searchable `Select` in 0.8.1 filters displayed titles. The securities
picker queries an offline index by code, pinyin and aliases, pages results,
and shows listings alongside existing holdings.

## Health review and backups

The Review tab shows a locale-aligned calendar week (Monday for Chinese and
ISO locales) or a calendar month, up to today, with earlier periods one step back; the daily average is compared
with the period before and each day's bar with the goal. Intake and macros average only days with logged meals; missing
days are unknown. Weight change compares trailing seven-calendar-day means at the period's start
and end; Today uses the same comparison seven days apart. Each mean requires
at least three measured days and a measurement in the last three days. Sparse
or stale windows and gaps longer than a week produce no delta. Missing days
are never filled in. Records All shows the day's weight as a chip in its header that opens the editor;
the Weight filter keeps individual measurements without deltas.
Garmin averages each measurement over the days that contain it. Today shows
Garmin's total energy expenditure with the active and resting split in the
Garmin sheet. Review averages the available daily totals and shows their day
count. The first sync after the update backfills the last 30 days.

Settings → Backup also accepts an HTTPS WebDAV folder (for example Jianguoyun,
Nextcloud or Synology), account, app password and a backup passphrase of at
least eight characters. Save passphrase requires two matching entries; Save and
back up explicitly keeps the WebDAV credentials and uploads a snapshot.
Automatic backup may be paused without removing credentials. When enabled,
opening or resuming the app makes one backup per local calendar day; this is a
foreground task, not an Android scheduled background job. Back up now uses
the saved configuration even when automatic backup is paused. Each file has a new timestamped name and a conditional
PUT prevents replacing an existing file. No automatic remote deletion occurs.

Backups contain confirmed meals, favorites, notes, weights, composition and
scale provenance, imported Garmin days, the ledger, holdings, dated manual
prices/FX, price audit and valuation observations, plus assistant conversations,
unapproved proposals, linked conversation drafts and approved memories.
Unlinked historical drafts, scale drafts and local revision guards are excluded. The public
securities catalog, provider quotes and daily bars are excluded as re-fetchable
caches. Statement-import
reviews remain part of the finance backup contract. Save and back up
(by hand) also carries photos referenced by meals, favorites and conversations, named `…-photos.nwbk` and marked "With photos" in the
restore list; the daily automatic backup leaves photos out so it stays small.
Restoring writes back the photos a backup carries and keeps photos already on
the device. **Model/Garmin/search keys, settings, WebDAV credentials and the
passphrase are excluded.** The passphrase is kept in app-private storage and must also be
saved elsewhere to restore on a fresh install. The `NWBK` format uses Argon2id
(32 MiB, three passes) and XChaCha20-Poly1305 with an authenticated header.
Version 2 encrypts a bundle (database plus photos); version 1 files, the
database alone, still restore.

Restore lists the ten newest files and asks before replacing records. Decryption,
schema and record validation happen before one transaction replaces the data.
Photos are written and synced first without overwriting existing files. A
same-name photo with different contents receives a new name in the restored
records. On Android, equal photo contents share one image file identified by
its SHA-256 hash. Each record keeps its own photo reference.
Capture uses lossless PNG for legible screenshots and receipts when it fits the
per-image limit; Retry sends the stored bytes. Photo or database failure removes
newly staged files and preserves current records and photos. On startup, the
app reclaims unreferenced photos and interrupted backup or restore scratch files.
Wrong passphrases, changed files, invalid records and newer schemas leave
existing records intact. Settings and credentials stay on this device. Older
daily-name backups remain readable.

WebDAV uses a Rust `ureq` adapter on a blocking worker for the required
HTTP extension methods. TLS uses WebPKI roots; redirects never carry credentials
onward. Plain HTTP is limited to loopback for isolated tests. The backup flows
start their own HTTP server and exercise real PUT/MKCOL/PROPFIND/GET requests;
they need no live service or personal key.

Backup files need no WebDAV. The backup page leads with status, then the
explicit passphrase editor, file actions and WebDAV settings. Export backup
file uses the saved passphrase, never a partly typed edit. Export seals the
same `NWBK` bundle (photos optional,
on by default) and hands it to the system share sheet through NSH's
`FilesProvider`. On Android, export handoff copies can be cleared by the system.
The app expires them from its cache after 24 hours when it starts or exports
again. Incoming shared files also use Android's cache until the app reads them.
On desktop, a save dialog writes the copy. A dismissed sheet is not an export;
a completed one is shown as Last
exported on the page and, while automatic backups are off, on the Settings row.
Changing the passphrase requires two matching entries and Save; existing
backup files still need their original key. Local and WebDAV restore use the
same staged sheet: choose a backup, enter its key (or use the saved key), then
Verify backup. Authentication, SQLite integrity, schema compatibility and
actual replacement constraints are checked on disposable scratch data; the
resulting counts are compared with this phone. Verification and cancellation
never change settings or records. A separate acknowledgement enables Replace
and restore. The app keeps an encrypted safety copy using the saved current
key when available, otherwise the key that opened the backup; intervening
database writes require verification again. A restored older backup never
changes the active key. Fresh installs can save a new key explicitly afterward.
`tests/backup_file.rs` and `tests/backup.rs` cover these flows, including
wrong keys, malformed files and encrypted safety-copy preservation. Android share-sheet behavior still needs device evidence.

## Desktop previews

`src/preview.rs` (not compiled for phones) seeds a fresh data directory from
environment variables, so each state can be opened and captured without the
picker or a real account:

```sh
XDG_DATA_HOME=$(mktemp -d) \
NW_PREVIEW=account,meals,goal NW_PREVIEW_BASE_URL=http://127.0.0.1:8799/v1 \
NW_PREVIEW_ROUTE=assistant-photo:/path/to/meal.jpg nsh run App.tsx --target linux
```

`NW_PREVIEW` also takes `dark`/`light`, `drafts` (two recognition drafts) and `favorites` (the first seeded meals
saved as favorites); `NW_PREVIEW_ROUTE` takes `assistant-photo:<path>`,
`edit`, `settings`, `model`, `review`, `review-month`, `records`, `records-jump`, `records-day`, `assistant`, `assistant-ready`, `assistant-missing`, and `assistant-ask`; `NW_PREVIEW_PHOTOS` lists photos for the seeded meals;
`NW_PREVIEW_EDITOR=1` opens the first food’s editor on a saved meal or retained draft.

Review notes are single lines (up to 280 characters), saved automatically on
their date. Review shows the latest note in its week or month for editing and
earlier notes above it. Clear the field to remove a note. Notes survive restart
and are included in encrypted backups.


## Ledger: record details, edits and storage

New expenses, income and transfers enter through conversation proposals or
statement import. Drafts do not write until the owner confirms them. Tap a
saved row to read its amount, provenance, account and category, and nearby meal
records. Edit opens the explicit-save form for amount, date/time, payee, note
and existing accounts. Invalid amounts (including more than two decimal
places) never change the record. Dismissal asks before discarding changes;
Delete offers guarded Undo.
Each own account has one currency. Schema 21 adds optional account purpose:
cash, bank, digital wallet, brokerage cash, consumer credit or loan. Existing
accounts retain their names and can be classified in Edit account.
Cross-currency transfers record both sent
and received amounts and balance each currency separately. Spending remains
in its original currency in Today, Records and Review.

Today combines meals and transactions in time order and shows today's spending
beside intake once the ledger has records. Income and transfers do not count as
spending. Records groups both kinds by date, offers a Money filter, and
its calendar includes days containing only transactions. All four filters reuse
the same daily totals and sorted entries. The page adds 21 matching days at a
time, and the native virtual list mounts headers and records near the viewport.

`crates/navi-storage` provides neutral SQLite opening, versioned migrations,
snapshots and atomic table replacement. `finance::repository` owns account,
transaction, posting and mapping-rule SQL, validation and confirmed writes. The
client's `data::finance` only mirrors successfully committed records into UI
signals. Opening an unreadable/unwritable or newer database blocks startup;
only a headless host without a data directory uses memory storage.

Schema 7 adds the financial tables. New encrypted backups restore Health and
Finance together, rejecting unbalanced entries, missing account references and
invalid source identities before replacing current rows. Health-only backups
(schema 1–6) restore Health while preserving the current ledger. Restore remains
explicitly confirmed. Balances and spending are derived, never stored as truth.
Statement import and the optional monthly CNY budget are implemented.
Choose a native reader (Alipay CSV, WeChat XLSX/CSV, CMB statement text), or
use automatic detection. Installed and granted extension file readers appear alongside them. The
[CCB importer example](../../crates/navi-extensions/examples/README.md) is an
installable `.nshpkg` package and independent representative CSV, not an
implicitly enabled importer. Parsed extension drafts retain the typed rows,
source identity and reader version even if the reader is removed; parsing never sends a file or
draft to a model, and Android shares use native detection only.
Import review filters All, Pending, Duplicates and Skipped. Its sticky footer
shows exact selected totals per currency, including net spending after refunds
and income (transfers are separate). Possible duplicates require reviewing the
matching existing records before selecting them; exact duplicates cannot be
selected. The confirmation names accounts and selections outside the filter.
The receipt can undo all unchanged transactions in the batch atomically;
remembered mappings and account definitions stay available for later records.
The initial holdings increment is described below.

Desktop previews accept `NW_PREVIEW=account,meals,finance,light` (or `dark`) and
`NW_PREVIEW_ROUTE=transaction` for saved transaction details, in addition
to `records` and `capture`. These seed synthetic entries only in the selected
preview data directory. The native desktop visual flow uses this fixture:

```sh
NW_PREVIEW=finance,assets,holdings,meals nsh test --target linux tests/finance-native.test.ts
```

Headless tests verify behavior; they are not Android device evidence.


## Settings and connections

Settings leads with a summary of configured services and direct links to any
fixes needed. **You** opens the body profile, scale estimation method, goals
and budget; valid changes save automatically. **Connections** gives each
service its own detail page. A rejected Garmin key can be replaced from the
status alert, preserving local history and resuming sync. Web search has one
masked local key editor, also linked from assistant history. Data flow states
what each service sends and receives, when it happens, and opens the same
connection details with Adjust. Saved memories can be managed from Settings
or assistant history, even without a model connection. The General group
keeps appearance, actual version checks and the app's local-only scope.

## Model API protocols

Settings → Model account uses one form with a compact API protocol picker:
Anthropic,
OpenAI Chat (`/chat/completions`) and OpenAI Responses (`/responses`). The URL
is the API base (for example `https://api.openai.com/v1`); the chosen protocol
appends its endpoint. The owner supplies the model name. Existing Chat profiles
keep their persisted identity; a protocol change requires fresh recognition
consent, while typed custom URLs, model names and keys are preserved.

Responses uses `store: false` and sends the locally kept input history. Native
output items, including encrypted reasoning and function calls, stay with the
draft and replay before the matching `function_call_output`. It does not rely
on server-stored conversations or `previous_response_id`. Images are input
image items, and the same draft/confirmation rules apply to all three APIs.
Unified capture supports Responses streaming and checks the terminal event before enabling review. Connection tests use the selected protocol's own endpoint.
Desktop previews accept `NW_PREVIEW=account,responses,light` and
`NW_PREVIEW_ROUTE=model` to inspect the selected protocol.

## Text and image capture

The global conversation button is the primary text/image entry. Its agent tools
prepare transaction, meal, weight, trade, balance, security-price and review-note
cards. The owner can continue chatting, revise a particular pending card, edit
fields locally or save a batch with one explicit confirmation.

The conversation is the sole new-record entry. The standalone single-call
capture sheet, its desktop harness and typing-preview runtime have been
retired. Existing persisted recognition drafts now open as conversation cards,
including single-meal drafts from older releases. History links to Settings’
Saved memories page; Web search is configured separately in Connections. Old
provider history stays local and is not replayed automatically. The same
review contracts apply:

- `domain/capture.rs` composes the envelope and delegates money, nutrition and
  weight validation to their owning domains. `finance::recognition`
  rejects unsupported currencies, imprecise money and wrong account kinds;
  missing fields remain editable, unconfirmed values.
- `data/capture.rs` keeps input/results in SQLite `capture_drafts` (schema 8),
  and atomically consumes the draft while writing its whole batch. Model
  tasks run in the conversation under the app root. Neither recognition nor
  correction writes records.
  Database failures retain the draft for retry, with no partial batch. The receipt
  offers View and an atomic Undo that checks for intervening edits.
- Consent covers submitted text, images and account context. A separate profile
  option includes bounded recent records, favorite meals and held securities.
  The unified assistant's read tools may inspect records for an explicit task.
- Streaming messages may show progress during a request; validated proposal
  tools create editable cards. The owner can inspect field evidence, approve
  a suggested account, edit a value or remove an individual card.
- Today and Records expose the same drafts. Interrupted runs can be retried
  after restart. Capture accepts up to four images per draft, including image-only follow-up
  answers. Images stay with their original owner turn during history replay;
  unsent evidence is removable and survives closing. Capture normalization
  preserves up to a 4096 px edge / four megapixels / 2 MiB per image, preferring
  lossless PNG and using high-quality JPEG when necessary. Pending model
  questions, unresolved tool continuations and unsent evidence block confirmation.
  Inputs are never logged.
- Saved transaction editing has in-sheet selection views, a calendar and
  secondary details. Task sheets keep their action above the keyboard:
  they plan for it when they open, so it lifts the whole sheet natively
  without resizing it.

`tests/capture.rs` exercises natural-language correction, missing-account
blocking, atomic multi-domain confirmation, a real SQLite failure and retry,
restart, and invalid model output. Both `tests/capture.rs` and
`tests/assistant_flow.rs` exercise the production conversation using real
loopback HTTP/SSE, including images, questions, restart, revision and receipts.
`tests/responses.rs` verifies stateless native Responses history after restart.
Saved-record editing flows and finance tests retain exact posting assertions.
Desktop visual previews include `assistant-ready`, `assistant-missing`,
and `assistant-ask` (a pending tool decision),
`transaction`. Set `NW_PREVIEW_ASSISTANT_IMAGES` to colon-separated
image paths with `assistant-ready` to inspect staged evidence. GTK previews are
not Android evidence.

## Accounts and Assets

Assets leads with one light overview surface: net worth uses a prominent whole
amount with quieter currency/decimals, followed by two compact asset/debt totals.
The exact complete amount remains available to assistive technology. Below it, cash
accounts, open holdings and debts form a flat list with neutral type icons and
spacing instead of repeated dividers. Rows show names and amounts; unverified
accounts and manual-price/cost valuation status remain visible. Quantity,
unit cost and normal balance-check dates live in details. Amounts use digit
grouping for scanning. Without holdings, totals use book balances.

The top-bar Add action opens conversation starters for an account or holding,
or statement import. Closed holdings is linked from the list footer with its
count after a full sale. Its list shows the latest closing date for each
currently closed security, newest first. Fully closed positions leave the
overview automatically and return after another purchase. An account proposal
may include an opening balance or debt. An empty account keeps Set opening
balance on its row. If a transaction was recorded first, the account detail
offers to backfill an opening before it. A confirmed zero displays its zero
balance. The global Personal Agent action stays beside the dock.
Opening a change amount carries the overview’s start and end dates into the
chart and opens the breakdown. The ordinary 30-day window includes today. Valuation basis expands for details on how
backdated entries, prices and balance adjustments change the estimates.
Account details show the latest effective date checked and dated entries,
with older entries loaded in batches. Edit account can deactivate an account.
The Inactive accounts list-foot link opens these accounts and their details
for reactivation. Their history and remaining balances still count toward
net worth.
The owner confirms account proposals and can rename existing asset/liability
accounts without merging them. Renaming updates postings, import mappings, balance observations and
saved recognition references together; a running recognition must finish first.

Balance checking asks only for the actual balance/debt and date. Positive debt
means money owed; negative debt means a credit balance. A separate preview shows
the book value, actual value and difference before confirmation. The domain
repository recomputes the expected balance inside the transaction and rejects a
stale preview. It writes a balanced opening/adjustment entry against equity and a
balance observation atomically. Zero difference saves only the observation;
balance checks never change income/spending. Confirmed balance entries can be
inspected and revoked from all timelines. Revocation and Undo remove or restore
their postings and balance observations atomically. Corrections use another
balance check. Ordinary transactions expose Delete on the editor's main header,
with a saved-record confirmation and retryable Undo; a changed record or account
cannot be overwritten by an old confirmation or Undo action.

Schema 9 adds `finance_balance_checks` to encrypted backup/restore and validation.
`finance::assets` owns book totals and debt presentation;
`finance::holdings` replaces security book cost with dated market values.
The NSH pages only display those values.

Previews: `NW_PREVIEW=account,meals,finance,assets,light` with
`NW_PREVIEW_ROUTE=assets`, `assets-add`, `asset-history`, `asset-account`, or
`asset-balance`; `assets-empty`
with only `NW_PREVIEW=light` checks the empty state. `NW_PREVIEW_WIDTH` and
`NW_PREVIEW_HEIGHT` set the desktop viewport. GTK light/dark captures and
headless 360×640/1.3 text-scale/simulated-IME checks are development evidence;
Android device and real keyboard verification remain outstanding.

## Simple holdings

Holdings live inside Assets, with no additional tab. Conversation drafts an
existing position or a purchase, sale or dividend for the owner to confirm.
A holding opens its quantity, remaining cost, unrealized gain and trade
history. Record trade fills an unsent conversation message for that holding.
Existing trade details expose explicit Edit and Delete actions. Deleting a
trade requires confirmation and replays later trades; a deletion or backdated
sale that would oversell is rejected.

The supported markets are mainland China, Hong Kong and the US, with CNY, HKD
and USD accounts and holdings. Offline catalog search for an existing holding's
Link code action supports code, name, pinyin and aliases; verified catalog
updates come from GitHub Releases. New trades settle through matching-currency
brokerage cash, bank or unclassified asset accounts. A holding's currency
stays fixed after creation.

Tencent provides dated quotes. Unpriced positions explicitly use native cost;
known prices replace cost and are never applied to earlier days. Assets converts
to CNY using dated rates. Frankfurter ECB rates update automatically and can be inspected through the valuation source list-foot link. Same-day manual quotes/rates take priority. Missing rates leave currencies
visibly excluded from the known total; historical dates with missing rates appear as gaps
in the trend, with the affected currencies and dates shown for the selected window. Schema 14 includes exchange rates in backups. Other
currencies and crypto are not supported.

`finance::holdings` owns six-decimal integer quantities/prices, cent rounding,
moving-average cost, realized gains, dividends and journal postings. Buy fees
enter cost; sale/dividend fees reduce proceeds. Existing positions do not deduct
cash. Trade and cash writes commit together. Internal security cost accounts
cannot be selected or altered as cash accounts. Account renaming also updates
trade references. Schema 10 includes securities, trades and prices in encrypted
backups; restore rejects disagreement between trades and generated journal rows.

Meaningful checks cover partial/full sales, dividends/fees, cash rename,
historical valuation, failed writes/retry, unsafe history edits, restart and
backup validation. GTK previews use `NW_PREVIEW=account,meals,finance,assets,holdings,light`
and routes `holdings`, `holding`, `holding-price`.
`closed-holdings` seeds a liquidated holding for the history page; adding
`unpriced` to the preview flags leaves positions visibly valued at cost.
These previews and headless checks are not Android device evidence.


## Price history and recorded valuations

Schemas 15–16 add local immutable raw daily OHLCV revisions, quote/FX audit
records and observed valuation snapshots. Tencent supplies unadjusted daily
bars for mainland China, Hong Kong and US listings; Frankfurter ECB supplies
dated HKD/CNY and USD/CNY reference rates. Values remain integer millionths,
with native currency retained. The day is the market's local trading date.
Unfinished current-market days are excluded conservatively, even after the
session closes; current quotes remain separately labeled. Historical raw daily
closes supersede same-day intraday marks; same-day manual prices take priority.

While the app is active, opening it, resuming, adding a required currency or binding,
and a five-minute timer schedule the required quotes and rates. Opening Prices & rates
also requests both supported foreign rates. A single worker coalesces requests and
backfills the last 30 days independently of current quote success. Selecting a longer
chart period requests history for that holding, currency pair or portfolio. All
shows every local observation. For a holding or currency pair it requests up to a year
of history, extending further when relevant local financial records start earlier.
Portfolio history starts at the first relevant ledger date. The worker divides long
intervals into requests of at most 365 days, with a six-hour success TTL and five-minute failure TTL;
FX requests cover portfolio currencies and the pairs displayed in the rates view. A ten-day price/FX warm-up permits prior
published rates across weekends without using future rates. Empty responses
remain missing data, not a coverage guarantee. No minute/tick history or
corporate-action-adjusted return series is implemented.

The valuation source list-foot link brings current exchange rates, daily closes and saved changes
into one page. Select a currency pair to inspect its dated trend. Opening this view also requests
recent history for both supported pairs. Holdings show their observed unit prices
in the trading currency below quantity, cost and unrealized gain. A single
quote shows its value and provenance. Trades can create and select a cash
account in their own currency. Dividend amounts and unit prices keep separate
draft values. The full charts support dragging, keyboard inspection
and switching date windows. The chart offers 7D, 30D and 90D, with 1Y and All
under More. All is available even with a single observation. Recent windows end
today, including for a stale quote. Net worth also offers YTD and dates its change
from the previous December 31, or the first complete valuation since then. The overview independently
compares today's valuation with the valuation exactly 30 days ago. Expand a daily close for OHLC,
source and revisions. Holding details open the same page filtered to the security.
A changed binding clears only its active network marks: the old observations
and symbol-keyed daily bars remain in the archive. Migration records existing
marks/rates as baselines at migration time, never inventing original fetch times.
Unchanged values add no audit revision. Manual FX rates keep same-day priority.

Asset changes leads with Historical estimates (current ledger and dated
prices and rates) and links to Net worth snapshots (immutable observations at the shown instant) as a secondary page. Automatic capture
runs once per local day when the ledger has transactions or trades, using the
stored observations available after the foreground quote check. Cash-only CNY
portfolios are captured locally. A snapshot copies native balances, positions, prices, actual rates,
calculation inputs and integrity checksums; later edits never rewrite it.
Missing FX leaves a gap on the chart. Schema 19 indexes the existing snapshot
rows for daily lookups and chronological paging. The history view reads 30
summaries per page and loads the full observation when its row expands.
Quote refreshes and history backfills publish holdings and FX together.
Opening a database and restoring a backup still validate the complete ledger. Recorded values
are not end-of-day closing values; past observations are never fabricated.

Backups include audit records and valuation observations. Provider daily bars
and current provider quotes are omitted and rebuilt on demand after restore.
Migration, record roundtrip, malformed history/audit/snapshot rejection and
atomic restore are checked alongside revision precedence, manual overrides
and immutable valuation tests. Live
public TLS checks cover CN 510300, HK 00700, US AAPL/BRK.B and both FX pairs;
Android platform behavior still requires device verification.

Desktop preview: add `history` to the existing `holdings,multicurrency,fx`
flags and use `NW_PREVIEW_ROUTE=prices-and-rates` or `asset-history`.
