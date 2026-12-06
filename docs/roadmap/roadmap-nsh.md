# NSH Client Roadmap

Status: active sequencing SSOT; replaces the previous Now/Next plans.

Last reviewed: 2026-12-06.

## Contract And Baseline

[Product Scope](../product/product-scope.md) owns what is built;
[Personal Local Scope](../architecture/personal-local-scope.md) owns the
scope policy; [Extension-first Architecture](../architecture/extension-first.md)
owns the target feature/platform design. This roadmap owns delivery order and
gates.

Flutter (`apps/mobile`) and the Sync v3 backend are retired (2026-11-15); their source is
archived at the `flutter-final` tag and is not a parity target. The NSH 0.5.0
meal client and shared `navi-health` are the seed. Phases are dependency
gates, not dates.

## Phase 0 — Freeze And Decisions (done)

Product Scope and Personal Local Scope record
the scope reduction. Runtime ownership is described in
[the current architecture](../architecture/agent-runtime-current.md).

## Phase 1 — Health Experience On The Meal Client

Polish Health first, starting from the current NSH meal client, until the
owner logs meals and weight only in NSH. Ledger and holdings wait. Only build
the tabs that have content: Today, Records (meals and weight) and a
health-only Review; Assets arrives with Phase 3.

1. **Meal storage in SQLite.** Meals move from NSH KV (5 MB, capped at
   3,000 meals) to `naviwealth.sqlite` in the app's private directory, one
   row per meal, with versioned migrations; legacy KV meals move once in a
   transaction and the entry is removed after commit. No SQLCipher or
   Keystore (Personal Local Scope decision 5); the API key stays in app-private KV.
   Implemented in `apps/nsh-client/src/data/db.rs` with headless restart and
   migration flows; remaining evidence is an Android APK build (CI) and a
   device upgrade from a KV build.
2. **Meal logging polish.** Remove friction observed in daily use. Candidates,
   chosen by actual use rather than all built: camera capture besides the
   library, several views per meal as `navi-health` already supports, quick
   re-log of recent foods or meals, a daily energy/macro goal, undo after
   delete, and history beyond the four-week strip. Each change keeps the
   existing consent, estimate-review and confirm-before-save rules.
   Implemented: favorites (save from a meal's page; the capture sheet
   lists them; tap logs with Undo, Edit removes with Undo, no long press)
   replace "log again today"; camera capture is the system picker's own.
3. **Weight.** Manual entry and a trend line, checked against an `nsh-base`
   plot proof (gaps, touch inspection, dark theme). Implemented: one entry per
   day in SQLite, a Today card with the weekly change and a 30-day line drawn
   by `nsh-base` `plot`/`line` (days without an entry are gaps), and a sheet
   to log, correct or delete (with Undo). Since the tab redesign the weight is
   a Today vital and a row in Records; the trend lives on Review. Dark theme
   and on-device rendering still need a look.
4. **Garmin Personal API.** Verify against Garmin's own docs and a real key
   (token exchange; sleep, resting HR, steps, HRV, stress, Body Battery and
   weight fields; history backfill; rate limits; revocation), then import
   daily summaries into `navi-health` and show them on Today. Product Scope's
   Garmin list shrinks to what the API really provides. Verified on
   2026-11-13 with a real garmin.cn key: `POST …/personal-api-key/token`
   with `Authorization: ApiKey` returns a plain-text JWT (24 h, five read
   scopes); the global host answers 404 for a China key; daily summaries,
   sleep summaries and HRV ranges of 90 days work. Implemented: parsing in
   `health::garmin`, pulls and the `garmin_days` table in the NSH
   client, a Today card and a Settings key field. Remaining: rate limits are
   undocumented and unobserved; Garmin scale weight is untested.
5. **Health review and backup.** Weekly intake, macros, weight and Garmin
   averages on Review; automatic local backups and encrypted export/restore
   through a user-picked location. Implemented: seven-day health review with
   previous weeks; encrypted SQLite backups to an owner-configured WebDAV
   folder, once per day on open/resume and manually; confirmed restore with
   schema/record validation and transactional replacement. Timestamped files
   preserve previous backups. Backups made by hand carry meal photos; the
   daily one and credentials are without them. Real HTTP
   headless flows cover folder creation, upload, listing, restoration, errors
   and cross-day resume. Local backup files (2026-11-21) use the NSH 0.6.1
   share sheet for export and a file pick for restore, without WebDAV.
   Remaining: Android device verification. The implementation contract is in
   `apps/nsh-client/README.md`, “Health review and backups”.

6. **Tabs and capture (Product Scope, Interaction Model).** Implemented:
   the home with Today, Records and Review tabs beside one capture button;
   the capture sheet (photo meal, weight, favorites, manual); Today shows
   only today; Records lists every day with its total and filters; a meal's
   date chip moves it to another day. Recognition drafts: a photo's
   recognition runs under the app's root, leaving the review page keeps it
   as a draft (SQLite `meal_drafts`, not in backups) pinned on Today and
   atop Records; it can be confirmed, discarded with Undo, or tried again
   after a restart cut it short. Superseded by unified conversation: local
   single-meal drafts now migrate into linked cards without replay. Review: this week or this calendar month
   (stepping back), the daily average with its change from the period
   before, a bar per day against the goal line (amber past it, ink today),
   weight change and line, Garmin averages. Personal notes are stored by date, saved while typing and included in
   encrypted backups. Remaining: Android device verification.

- Exit: the owner uses NSH as the only meal/weight app for two weeks; meals
  survive restart, upgrade and restore; wrong-key or corrupted backups are
  rejected without touching current data; Garmin failures keep the last data
  visible; `nsh-testing` flows and an Android device run pass.

## Phase 2 — Flutter Health Import (canceled)

Canceled 2026-11-15: Flutter retires directly after archiving its
backup; no data is imported. The owner keeps the full Flutter backup export
and the cloud D1 archive as historical records.

## Phase 3 — Ledger (double-entry)

Started before the (now canceled) Flutter import by the owner's choice
(2026-11-14): statements bring months of history at once.

- Scope: `navi-finance` double-entry journal (accounts of five types,
  balanced postings in CNY minor units, derived balances), statement import
  as the main input, cross-source duplicates, balance checks, an optional
  monthly budget, the Assets tab, and screenshot drafts last.
- Steps, each shippable:
  1. `navi-finance`: money, accounts, transactions and postings with the
     zero-sum invariant, balances, duplicate matching, mapping rules; the
     Alipay, WeChat XLSX and CMB parsers ported from Flutter.
     Implemented in `crates/navi-finance`: the three corpus fixtures match
     the Flutter parsers row for row; rows keep payee, item, provider type,
     payment method and reference for mapping. The original corpus parser
     contract stays pinned; the ledger-review path additionally retains refunds,
     transfers and repayments for explicit classification and counter-account
     correction instead of silently posting them as spending.
  2. SQLite tables (accounts, transactions, postings, mapping rules) in the
     client, restored with backups; manual entry; Records and Today show
     spending.
     Implemented: `navi-storage` owns neutral SQLite opening, migrations,
     snapshots and atomic table replacement; `navi-finance` owns the ledger
     repository. The capture sheet adds expense, income and transfer entries,
     with account creation, edits, guarded dismissal and delete/Undo. Today
     shows spending and mixed records; Records adds a Transactions filter and
     opens transaction-only dates from its calendar. Schema 7 backups include
     accounts, transactions, postings and mapping rules; older Health-only
     backups preserve the current ledger. Disk-open failures block startup
     instead of accepting records into memory. Remaining: Android device
     upgrade, editor/keyboard and mixed-domain backup/restore verification.
  3. Statement import: file picker, account and category mapping asked once,
     the review page, confirmation.
     Implemented: local CSV/XLSX/text files open a durable SQLite review with
     account creation/mapping, row selection, category/direction corrections,
     explicit transfer counterparties and refund review. Duplicate and skipped
     reasons remain visible; possible duplicates start unselected. Schema 11
     keeps the review across restart. Confirmation rechecks the journal and
     atomically posts selected rows plus mapping rules; a stale review must
     be confirmed again. No model or backend receives statement files.
  4. Review: spending by expense account against the period before, the
     monthly budget.
     Implemented: recorded-spending total, largest categories and transaction
     drill-down/editing. Partial current weeks/months compare the same elapsed
     days of the previous period; missing previous records remain explicit.
     Remaining: the optional monthly budget.
  5. Assets tab: asset and liability balances, net worth, balance checks.
     Implemented by owner request (2026-11-14): fourth tab, account details,
     standalone account creation/rename, book net worth and 30-day trend,
     dated balance previews and atomic opening/adjustment confirmation.
     Zero-difference observations are retained without artificial postings;
     schema 9 backs up balance observations. Rename updates journal, mappings
     and recognition-draft references together. Remaining: Android device,
     system Back and real IME verification. Initial holdings are tracked below.
  6. Text/image capture into recognition drafts (brought forward by the owner
     on 2026-11-14). Implemented: one composer for money, meals and weight,
     natural-language corrections, shared durable drafts, explicit consent and
     atomic batch confirmation. Manual entry is secondary and its money
     editor has in-sheet pickers, a calendar and fixed actions. Structured
     statement files use the separate deterministic review in step 3.
     Remaining: real-model quality and
     Android keyboard/device verification.
- Exit: every transaction balances (property tests); exact money and
  rounding tests; statement corpus fixtures pass with pinned
  accepted/rejected counts; importing a statement twice adds nothing;
  nothing is saved without confirmation.

## Phase 4 — Holdings

- Initial increment implemented at the owner's request (2026-11-15), keeping
  capture simple: manually named CNY securities, existing-position opening,
  buy/sell/dividend with optional fees, exact moving-average cost and gains,
  atomic cash/journal updates, dated manual prices and valuation-aware net worth.
  Holdings are inline on Assets with one detail page and compact task sheets.
  The simplified overview groups cash accounts, open holdings and debts;
  Manage contains creation/closed history, while Asset changes owns the trend.
  Schema 10 backups validate positions against generated journal postings;
  unsafe deletion/backdated trades roll back. Core fixtures, headless flows,
  restart/restore and GTK light/dark small-screen checks cover this increment.
  Android device, system Back and real IME verification remain outstanding.
- Catalog and quote increment implemented (2026-11-15): offline code/name/pinyin
  lookup uses the securities catalog, downloaded from the rolling release;
  the picker checks automatically, daily after success and after a short cooldown on failure.
  Schema 12 separates replaceable listing data from explicit holding bindings.
  Existing manual holdings require confirmation; links preserve internal ids,
  accounts, labels, trades and cost. This first catalog increment supported
  mainland CNY stocks/ETFs; the multi-currency increment below extends it.
  Compressed/content hashes, schema, size, header count and checksum are verified
  before atomic catalog replacement; failures retain the offline catalog.
- Tencent is the single quote provider, through the shared market-data SDK.
  Foreground refresh checks each requested symbol or currency at most once per five minutes. Schema 13 stores dated provider marks separately from manual marks.
  Manual prices win on the same or newer day; stale/previous-close marks retain
  their provenance. Failed refreshes keep prior prices, and a changed binding
  atomically archives marks for the previous symbol before clearing the active
  cache, without touching manual data.
  Holdings, journal and net-worth calculations share the effective dated marks.
- Multi-currency increment implemented (2026-11-15): initial markets are
  mainland China, Hong Kong and US stocks/ETFs in CNY, HKD and USD. Account
  identity includes currency; holdings derive immutable currency from their
  accounts. Native trade prices, fees, cost and gains remain exact, with
  matching-currency cash settlement. Cross-currency transfers require both
  native amounts and balance each currency separately. Schema 14 adds dated
  HKD/CNY and USD/CNY rates to validated local backups. Manual rates take
  precedence over network observations on the same day. CNY overview conversion
  uses rates known by the valuation date; missing currencies are explicitly
  excluded from known value, and incomplete history is not plotted as complete.
  Other foreign markets/currencies and crypto remain unsupported.
- Historical observations increment implemented (2026-11-15): schema 15 keeps
  immutable raw OHLCV revisions and transactional price/FX audit; schema 16
  keeps immutable valuation observations. CN/HK/US daily history and HKD/USD
  reference rates backfill 30 days automatically, including when current quotes fail, with
  per-market dates, bounded requests and durable throttling. Longer chart periods
  request relevant prices and rates on selection. Estimates and saved snapshots
  offer 7D, 30D, 90D, YTD, 1Y and All. Holding prices and FX pairs offer
  the same rolling periods and All. Daily closes and
  intraday marks retain distinct provenance; same-day manual values win.
  Rebinding preserves archived observations. Asset changes separates current
  recalculation from observations captured at an actual instant, with missing
  FX explicit. Audit records and valuation observations participate in validated
  atomic backup/restore; provider quotes and daily bars are excluded as
  re-fetchable caches. Tests cover baseline migration, record roundtrip, malformed
  backups, revision precedence and capture immutability. These are daily prices and observed
  valuations, not minute/tick bars, adjusted returns or retroactive snapshots.
- Remaining: Android TLS/physical-device, system Back, keyboard
  and migration verification. Android TLS and physical-device behavior remain
  unverified. The November 22 capture increment adds reviewable trade drafts. This increment does not close the full phase.
- Scope: securities catalog, trades (buy, sell, dividend, fee), derived
  positions, average cost and gains, one quote provider, FX and
  net worth on Assets.
- Exit: derived positions match hand-computed fixtures, including partial
  sells and dividends; quote failures leave last prices marked stale.

## Phase 5 — Full Review, Archive, Retire Flutter

Updated 2026-11-15: the finance import is cut; Flutter retires
directly after archiving.

- Done in the repository (2026-11-15): `apps/mobile`, `apps/backend`, their CI
  and Flutter-only tooling removed; source archived at the `flutter-final`
  tag; securities catalog moved to `assets/catalog/`.
- Owner-side archive, before uninstalling the Flutter app: export the full
  in-app backup and keep it in two places; export the cloud D1 database
  (`npx wrangler d1 export naviwealth --remote --output=d1-archive.sql`; database
  id `77b6d007-be46-432a-a0f6-8c74e3124997`, Worker `naviwealth-backend`); then
  delete the Worker and D1.
- Review now shows recorded spending and the net-worth change with its
  attribution (2026-11-21).
- Exit: restore from an NSH export on a clean install succeeds; two weeks of
  NSH as the only app.

## Remaining increments

Recommended sequence; this is planning, not a claim these items are implemented.

1. **Prove the daily Android path.** Upgrade from the released 0.6.0 APK on a
   physical device; verify migration to the current schema, real statement picking,
   mixed currency settlement, CN/HK/US TLS refresh, background/resume and keyboard/Back
   behavior. Restore an encrypted backup into a clean install and compare
   balances, quantities, prices and recorded valuations. The local
   export/share path exists (2026-11-21, headless only): verify that the
   Android share sheet, Files and the picker round-trip the file.
2. **Close one financial month.** Implemented 2026-11-21: Review's
   net-worth change uses `navi_finance::attribution`, which splits the change
   between two closes into income, spending, investments (unrealized change
   plus realized gains and dividends, per holding), opening balances, balance
   corrections and exchange rates (the exact remainder, zero in CNY alone).
   The parts sum to the change; a missing rate makes the result incomplete
   rather than partial. Investments and corrections drill down in place.
   Contract fixtures cover CNY flows, holdings, FX revaluation and exchange
   spread, mid-period currencies and missing rates; headless flows cover the
   card, drill-down, missing rates and the ledger-only headline. Remaining:
   the optional monthly budget (lower priority) and device evidence.
3. **Weight body composition and the scale link.** Built ahead of the radio
   (implemented): `bodycomp` estimation in `navi-health` (Segal/Deurenberg
   from impedance, ported from the AFU-WL reference tool, fixture-tested), a
   per-day `body_metrics` table with backup validation, the Settings body
   profile (height, birth date, sex) and goal weight, BMI display, Review's 30/90-day
   windows and body-fat line.

   **Implemented 2026-11-18, physical acceptance pending:** a small TSX root
   mounts the existing Rust App and a scale sheet. An app-owned Kotlin/Gradle
   host exposes six session-scoped BLE operations through `host.call` and sends
   bounded events. The original build pinned NSH 0.5.0 Java classes and consumer rules,
   and packages the app-linked mixed `libnsh.so`, never the embedding archive's
   generic native library. `tool/build-nsh-android-host.sh` is the release build
   path; package id and signing policy stay unchanged.

   - Foreground scans request Android permissions on explicit user action,
     including precise location: a physical comparison revealed the target
     in 49 ms after removing `neverForLocation` and granting location.
     Location coordinates are never read. Scans
     expire, and stop with GATT on background/destruction. Session generations
     fence cancelled callbacks; writes are serialized with deadlines. The last
     successfully initialized scale is remembered in device-local preferences
     for one automatic connection attempt when the measurement sheet opens.
     A retained draft instead opens for review. There is no background service
     or reconnect loop. Dynamic readings update before a stable draft exists.
   - Birth date supplies current completed age, frozen with every measurement;
     legacy entered ages are retained honestly until replaced. Display-only
     BMI and estimated fat/fat-free/muscle/water masses reuse the measurement's
     captured profile and model version; preference changes never rewrite saved readings.
   - Algorithm selection supports legacy Segal plus experimental Wu 2015
     and Sun 2003. The default is device-local; switching a reviewed draft
     preserves original evidence, rotates its token and resets replacement
     confirmation. New algorithms have explicit applicability guards and
     versioned provenance, with legacy validation preserved. Sun uses its
     independent TBW equation; muscle remains approximate. Experimental
     device calibration and numerical accuracy are not physical acceptance
     evidence. Review keeps body-fat trends separate by algorithm.
   - `navi-health::scale` validates advertisement identity, packet lengths,
     checksums, stable weight and ADC evidence, preserving original grams.
     Rust creates profile/time commands. Missing valid impedance gives a
     weight-only draft; no BMI fallback is labeled as impedance-derived fat.
   - Rust owns the review token and persists completed drafts locally.
     Confirmation atomically writes weight, optional composition and provenance.
     Same-day replacement requires explicit confirmation and rejects intervening
     edits. Delete/Undo and backups reconcile measuring evidence; live sessions
     and unfinished drafts never leave the device in an exported backup.
   - Evidence: protocol fixtures and malformed/out-of-order cases; mixed
     TSX-to-Rust-to-host headless flows; storage rollback, replacement, Undo
     and backup tests; Android JVM session fencing, strict lint and actual
     arm64 APK assembly. A side-by-side emulator build opens the retained
     Rust pages and the TSX sheet. These are development evidence only.

   **Physical evidence 2026-11-18:** after correcting scan permissions, the
   AFU-WL-TZ-A1 was discovered in 49 ms and completed a DF/08 session with
   live/stable D5 and D6 impedance. The owner confirmed weight and body
   composition on screen. This is one successful foreground measurement.

   **Physical evidence 2026-11-19:** time-only initialization could leave
   the scale weighing without entering impedance measurement. Sending DF/08
   followed by the current D0 profile with impedance enabled restored the
   automatic transition in one real-phone session. Stable D5 was followed
   by D6 7.652 s later; the owner confirmed the scale's measuring sequence
   and the app's composition result. Repeated reconnect/cold-start behavior
   still needs separate verification; see the [Android host evidence](../../apps/nsh-client/android/README.md).

   **Remaining exit gates:** compare physical AFU-WL weight/impedance with the
   scale display and reference capture; verify protocol versions and profile
   initialization, permission denial/revocation, Bluetooth toggles and pause/
   resume on a real phone. Verify a signed in-place upgrade from the previous
   standalone APK preserves SQLite, photos and preferences, plus Back, picker,
   sharing, networking and encrypted restore. No physical-device gate is
   closed by emulator or headless tests.

   Protocol wire examples are independently implemented from the
   [AFU-WL reference](https://github.com/Mzdyl/ant-afu-welland-scale);
   [NSH 0.6.1 embedding](https://github.com/longbridge/nsh/blob/v0.6.1/docs/dev/embedding.md)
   defines the mixed Host Channel boundary.

4. **Conversational capture thread.** Implemented ahead of its gates
   ([capture conversation](../architecture/capture-conversation.md)): the
   composer's text or photo opens the thread as the first message; results,
   structured questions with tap-first options and corrections are turns
   inside the capture sheet, with the input pinned above the keyboard and
   confirm fixed. Requests carry the real message history; questions carry
   text and options in the client-local schema (`PROMPT_VERSION` bump); the
   transcript persists with the draft in `capture_drafts`. Confirmation,
   consent, draft durability and backup exclusion are unchanged. Product
   Scope's Interaction Model and `apps/nsh-client/DESIGN.md` describe the
   thread. Headless flows cover chip answering, multi-turn correction,
   reopen after restart and degraded bare-string questions. Image evidence now
   accepts up to four images per draft, including image-only follow-up turns;
   text-preserving PNG/JPEG preparation, per-turn replay and unresolved-question
   confirmation blocking are covered by headless tests. Decisions now use the
   single `ask_user` tool with editable options, explicit submission and durable
   tool-result continuation. The November 22 increment adds streamed provisional
   cards, seven record types, per-field source explanations, account approval
   and guarded batch Undo. Typing previews and saved examples have separate
   profile-scoped settings. Remaining:
   real-model quality and Android keyboard/device verification.

5. **Share into capture.** Implemented 2026-11-21: the Android host accepts
   shared images, text, CSV and XLSX, copies them into app-private storage and
   announces them to the TSX entry; Rust opens images/text as an unsent
   capture draft and statements in their review (`src/data/incoming.rs`,
   `android/README.md` "Sharing into the app"). Headless flows, mixed TSX
   tests, Kotlin compilation and strict lint pass. Remaining: physical-device
   evidence for sharing from Alipay, WeChat, Gallery and Files, cold start
   versus running, and `singleTask` with notifications and Back.

## Unified Conversation Entry (2026-11-28)

Owner-authorized consolidation of Assistant and the record button. The four
home tabs remain; the single conversation action resumes the last selected
session with visible New conversation and history controls.

Implemented seams:

- Durable text/image composer, structured questions with staged answers,
  inline editable record cards, explicit revision targets and ordinary chat
  while drafts remain pending.
- Native multimodal pi-rust turns with bounded attachments; persisted provider
  history omits image bytes. Local image references remain available for a
  related follow-up and encrypted backup.
- Capture confirmation and saved/undone/discarded receipts share the business
  SQLite transaction. Restart and explicit retry do not automatically replay
  tools or bypass confirmation. Saved records cannot be silently revised.
- Schema 25 includes linked conversation drafts, receipts and photo references
  in encrypted backups. Older proposals and standalone drafts migrate to the
  conversation UI without replay. Older single-meal photo drafts migrate in
  one transaction, preserving estimates and photo provenance.
- The conversation and statement imports are the entry points for new
  records; previously saved records remain editable. No typing-preview runtime
  or manual-entry forms remain.

Acceptance: real loopback provider flows must cover image → question → restart
→ answer → card revision → save → continued conversation, plus atomic failure,
Undo and retry. Headless persistence and malformed-restore tests are separate
from Android visual/keyboard evidence. Physical-device TLS, process death and
signed upgrade retention remain device gates; scripted models do not establish
real-model recognition accuracy.

Validation recorded on 2026-11-28:

- Client coverage: 395 passing tests, four intentionally ignored. The full
  run exposed two outdated return-to-home assertions; both affected suites
  passed after adapting them to return from Conversation (13 tests).
- Eleven loopback-provider conversation flows cover image follow-up, staged
  questions, restart, revision, atomic save/Undo and cancellation/retry.
  Retrying a relative correction cannot apply it twice or duplicate a card.
- The mixed Rust/TSX suite passes all 40 tests, including incoming shares;
  all five Rust workspaces pass formatting and strict clippy checks, with
  the runtime, finance, health and storage tests passing separately.
- Android debug APK builds and installs on the Windows API 36.1 emulator.
  Native checks cover the composer above the IME, unsent text after forced
  process restart, and New conversation preserving the previous draft.
  Android lint and debug JVM tests pass. This is emulator evidence, not a
  physical-device or signed-release acceptance result.

## General Assistant — Owner-Authorized Expansion (2026-11-27)

The owner requested continuous conversation, cross-task memory, web research
and multi-step tasks after evaluating pi-rust. This expands the former
recognition-only scope; it does not restore the retired Flutter agent fleet.
[Product Scope](../product/product-scope.md#general-assistant) owns the feature
boundary; [runtime architecture](../architecture/agent-runtime-current.md)
owns the implementation seams.

Implementation uses a new `navi-assistant` crate over pinned pi-rust
`rpi-agent`/`rpi-ai` v0.29.0. The app owns SQLite sessions and memory (schema 24),
the initial Assistant entry on Today (superseded by the unified entry above),
model-scoped consent, read-only record tools,
explicit memory/record proposals, optional Brave Search and bounded page fetch.
That increment retained the four tabs and ordinary capture; the unified entry
above supersedes its navigation and proposal handoff. Source-bound conversation summaries
and complete-turn fallback trimming keep requests bounded while retaining
stored history. Summary generation starts only with an explicit new message;
background scheduling is not included.

Exit gates:

- Deterministic multi-step tool execution, continuation and cancellation pass;
  provider identity and tool-call results survive persistence without replaying
  completed side effects.
- Restart keeps chats and memory and marks interrupted work; proposal
  confirmation is explicit. Deleted conversations cannot return from stale
  worker callbacks.
- Assistant tables roundtrip through encrypted backups. Older backups preserve
  them, and malformed new backups change neither business records nor chats.
- Headless flows cover entry, consent, sending/stopping, history and memory
  management. Web requests have bounded response sizes, timeouts and checked
  destinations; API keys are excluded from logs and backups.
- Android ARM64 builds and physical-device TLS, keyboard/Back, cancellation,
  process-death recovery and upgrade retention are recorded separately. The
  upstream Android target check from the feasibility probe is compilation
  evidence only; it does not close the physical-device gate.

The owner subsequently authorized retiring the old recognition runtime. The
parity migration uses the same pinned pi-rust providers for recognition, with
a separate single-turn API; image, structured-draft, provider-replay and capture
regressions remain its acceptance criteria.

Verification recorded 2026-11-27: the app's focused data suite passed 113 tests
(three existing ignored cases), including assistant storage, recovery and
atomic backup validation. Three real loopback HTTP/SSE headless flows passed:
memory proposal/confirmation followed by cross-session recall after restart;
cancellation with an unapproved proposal and no automatic replay; and record
proposal confirmation opening an unsent capture with no ledger write. Strict
clippy for the flow target and documentation checks passed. These scripted
provider fixtures establish integration behavior, not real-model answer
quality or physical-device acceptance; those gates remain open.

Next increment implemented 2026-11-27:

- Read-only finance and health aggregate tools use complete local records and
  the Review domain functions. They compare calendar weeks/months or explicit
  ranges, separate currencies, and expose missing observations, FX and price
  provenance rather than deriving totals from a page of records.
- Structured record proposals open editable capture cards with no second
  recognition request. Missing money fields can be completed locally, account
  approval remains explicit, and the existing atomic batch save and Undo apply.
  Schema 23 marks the new pending-proposal format; old text proposals remain
  readable. Model descriptions never become owner-provided account evidence.
- The release's intermittent automatic FX test now binds its worker to the app
  root, matching production. A channel-gated regression reproduced cancellation
  before the fix and passed 20 consecutive runs after it; increasing a timeout
  was not the fix.

The app regression suite, domain suites and strict clippy pass. Focused
contracts cover more than 50 financial records, period boundaries, missing
health/FX data, proposal recovery and atomic malformed-backup rejection.
Five headless flows cover the runtime integration, including
aggregate tools and structured proposal → restart → local edit → batch save →
Undo without another recognition request. Android ARM64 library compilation
passes with four existing unused-function warnings. GTK native previews of
the proposal and editable cards pass at 390×844 light and 360×640 dark; these
are desktop interface checks, not phone evidence. Read-only ADB discovery
returned no connected devices, so physical TLS, keyboard/Back, process-death
and signed upgrade gates remain open. Real-model answer quality remains a
separate gate from scripted provider fixtures.

Long-conversation continuation implemented in the following increment:

- When a new message exceeds the context window, earlier complete turns can be
  summarized by the same configured model. Recent turns remain verbatim and
  the original native history is retained. At most two summary requests share
  the eight-request/150-second task budget and the owner's Stop action.
- A summary is untrusted context for that conversation, not a cross-task memory
  or approval. Summary requests have no tools, and tool calls in a summary
  response are rejected. Source-prefix hashes and turn boundaries are checked
  on persistence and restore; schema 24 marks the new optional cache.
- Restart reuses a saved summary only after another explicit message. It never
  starts summarization or replays prior tools. Oversized single turns that
  cannot fit the summary request fall back to complete-turn trimming with a
  notice; the full original messages remain local. Splitting such turns and
  semantic memory retrieval are still future work.

Validation for this increment: all 23 `navi-assistant` tests and strict clippy
pass; the app suite passes 371 tests with four existing ignored cases, and
app strict clippy passes. Eight assistant headless flows include seven real loopback HTTP/SSE
scenarios and the legacy text-proposal fixture; the new cases cover summary
reuse after restart, cancellation during summarization and rejection of a
tool call returned by the summary request. Storage tests cover schema 23
compatibility and atomic rejection of malformed summaries. Android ARM64
library compilation passes with the same four unused-function warnings.
These fixtures do not establish real-model summary quality or phone evidence.

## V5 Experience Redesign (2026-12-05)

The owner directed a browser prototype (V5, 2026-12-05; local under
`output/ui-prototypes/2026-12-05/v5-refined/`, not in the repository) covering
the visual language, settings and management, object details, conversation
cards, form components and the app extension platform.
[Product Scope](../product/product-scope.md) records the resulting behavior;
visual decisions move into `apps/nsh-client/DESIGN.md` only when R1 is
approved. The prototype's checks run with `node verify/run-all.cjs` from its
directory: browser evidence only, not device or native acceptance.

### R0 — Close the prototype

Done in the prototype (2026-12-05): add holding (catalog search, held and
closed routing, existing positions and buys in CNY/HKD/USD with matching
settlement, unlinked entries valued at cost) and statement import review
(payment-method mapping, duplicates, ambiguous movements, draft, confirm,
undo) and the state catalog (first use, offline, loading and error across
the four tabs and the conversation, with explicit retry) and Android font
scales 1.15 and 1.3 (text scales like sp while layout stays in dp; the
Today figures stack and dense action rows reflow at 1.3; no clipping,
overflow or overlap on 15 key screens). Since then (2026-12-05): the AI-native Review and AI proposals for
accounts, trades, sells, dividends and budgets replaced the account, holding
and trade forms; WeChat and CMB credit card imports, Garmin backfill, the
smart-scale measurement, quote retry, holding unlink and rename, WebDAV clear
and account deactivation with a balance (history and valuation kept,
reactivation available) are prototyped, and no placeholder actions remain.
Exit: no placeholder
actions remain, and all prototype checks pass in both themes.

### Native progress (2026-12-06)

On branch `feat/r1-design-tokens`, the NSH client implements:

- the V5 palette and the tab pages' light field;
- the compact dock;
- the shared Sankey;
- AI account and budget cards beside the existing trade, balance and price cards;
- removal of the creation forms (Assets' add action asks the AI or imports a statement);
- the AI-native Review: period strip, consented reading with app-filled facts, ask bar, and the month's cash-flow Sankey;
- the allocation Sankey;
- status-first Settings with a Data flow page;
- before/after values on corrected cards.

Headless flows cover each item (full client suite passing). Physical-device evidence (blur cost, frame pacing, reduced motion, font scales) and real-model reading quality are still open.

Then, on branch `feat/r2-r3` (2026-12-06):

- R2:
  - the model account saves only through an explicit, validated Save, and its connection test reports diagnostic codes;
  - restore is staged for both WebDAV and backup files: a dry run on a scratch copy, the impact against this phone, an acknowledgement, then a safety copy in private storage and the atomic replacement;
  - Assets has an Add action and list-foot links (inactive accounts, valuation source, closed positions) in place of Manage;
  - the daily goal and the monthly budget are edited where they are read, from Today's goal line and Review's budget line.

  Account and holding detail pages and record edit sheets with an explicit Save were already native.
- R3: an optional Ask before sending lists each message's text, photo count, local context and destination, with an opt-out for one conversation. Naming blockers, before/after values and Stop writing nothing were already in place.
- R4, behind the `extensions` feature:
  - an Extensions page in Settings turns each extension off at once and grants or revokes each permission, persisted in `ext_grants` and `ext_state`;
  - published facts carry a unit (count or CNY minor) and can be cited by the Review reading as `ext:<id>.<fact>`, attributed to the extension.

Further native implementation (2026-12-06):

- Account and holding details use the V5 identity, figures and glass facts/action
  groups. Account trend starts at the first known observation and does not
  invent a balance 30 days earlier. Money and meal records open read-only
  detail sheets, link records within 15 minutes of the same local day, and
  expose separate editing and undoable deletion. Transaction details share one
  sheet host across all navigation entry points. A read-only sheet uses the
  available screen; only its edit panel reserves keyboard space.
- Conversation has contextual starters, the glass composer and the V5 pending
  card hierarchy. The retired typing-preview setting and implementation are
  gone. New weight entry goes through the conversation or the actual scale;
  saved weight editing remains available. New money, meal, account and trade forms are retired; editing a transaction
  selects an existing account, and editing a saved meal retains its food/date
  controls.
- R4 now supports picked `.nwx` packages with bounded manifest/script/sample
  validation, sample-only contract checks, explicit permission review/install,
  individual management pages, enable/disable, revoke/grant and uninstall.
  Private package storage and bounded audit join the encrypted backup at schema
  28. The built-in subscription example still provides the Today card and
  Review facts. The Settings summary shows running extensions and the Data
  flow page derives local access from their actual grants.

Native GTK visual flows at 390×844 light and 360×640 dark verify account,
  holding, money and meal details, the conversation and its blocked card. These
  are desktop checks, not Android material/performance evidence.

Further native delivery:

- V5 body record detail uses the exact saved day and the original measurement
  evidence; edits and undoable deletion no longer compete for the same entry.
- Connection details (model, search, Garmin, scale, backup), Your profile and
  goals and saved memories have direct routes. Data flow has direction, what
  moves, when and a link to each real connection. Known network disconnection
  shows a neutral banner on all four tabs. First-use states lead with a glass
  entry card; Garmin and price refresh status retain existing records.
- The General events extension declares typed event kinds in a manifest. An
  explicit quick-log tap writes its own namespace; events join Today and the
  date-ordered Records timeline, Events filter and calendar, with read-only
  detail, guarded deletion/Undo and period-scoped Review aggregates and facts.
  Schema 29 retains these records in encrypted backups. Disabling hides the
  contributions without deleting data; revoking write access prevents new logs.
  Restoring schema 28 retains newer event namespaces, including their current
  permissions and uninstall state, while restoring the earlier ordinary packages.
- The alternate capture editor, dedicated navigation mode and test harness have
  been removed. Provider and interaction fixtures now exercise the real unified
  conversation and domain contracts. Startup atomically adopts old SQLite
  single-meal drafts into the same cards, retaining their original photo,
  date, estimate, recognition provenance and interruption state. Unfinished
  recognition needs an explicit send; a confirmed estimate needs no new model
  request. The separate Pending screen and recognition runtime are retired.
- General events 1.1 adds owner-defined occurrence, quantity, scale and
  duration kinds, with explicit Save, rename, pin and archive. Archived kinds
  stop new logging but retain historical records and their original units.
  The weekly sleep/headache observation uses only granted Garmin sleep
  summaries from the last 30 days, and appears only with two measured days on
  each side. Days without a headache *log* are not asserted to be headache-free.
- Extension updates and rollback use immutable reviewed revisions and a
  sample-only contract check. New grants are off by default; retained grants
  keep their current owner decisions. Schema 30 backs up version history and
  host-owned event kinds separately from script storage. The read-only view
  vocabulary now includes stacks, bars, progress and daily dot grids with
  typed bounds and accessible figures.
- Statement import has payment mapping, four filters, duplicate evidence,
  exact selected totals by currency and a separate confirmation with
  affected accounts and selections outside the filter. An atomic guarded
  Undo removes the exact committed batch and keeps the account definitions and
  confirmed mappings; changed imported rows prevent that Undo.
- R4 foreground scopes now cover Today cards and dismissible suggestions,
  the exact Review interval, account, holding and transaction detail, Settings,
  and a one-level extension page. Invocation results are tied to their
  current scope and grants. The separate holding grant provides exact
  position quantities and native-currency valuations, not the portfolio.
  Schema 31 retains dismissal keys, typed assistant package proposals and
  parsed extension statement drafts in encrypted backups.
- Statement import chooses a native or explicitly granted installed reader
  separately from the picked file. An external reader receives only bounded
  UTF-8 CSV/TXT input; sample checks precede installation and parsed exact-money
  reports use the same mapping, duplicate review, confirmation and Undo as
  native readers. The CCB `.nwx` package demonstrates this path. Saved drafts
  remain reviewable without the reader or the execution feature.
- The assistant can inspect installed extension code and propose a new package
  or revision. Its checked sample preview, requested access and code remain
  in a durable conversation card. The shared explicit install/update review
  commits the revision, grants and conversation receipt together; Edit with
  AI starts an unsent request. There is no assistant installation tool.
- The independent one-call runtime now accepts only the text input and typed
  result needed by Review reading and connection diagnostics. The unified
  conversation owns capture photos, questions, tool turns and cancellation;
  decoding historical capture data is confined to its migration boundary.
- The model account page shows configuration and test status, rejects stale
  connection-test results and offers explicit removal. Changing the model
  destination restores send-consent checks. Backup encryption requires
  confirming and explicitly saving the passphrase. File and WebDAV restores
  share the old-key entry, actual SQLite scratch replacement check, impact,
  acknowledgement and safety-copy flow; neither verifying nor restoring an
  older backup changes the saved key. A changed live database invalidates
  the verified impact, even if the record counts stay the same. Automatic
  WebDAV backup can be paused independently of manual backups.
- Schema 32 adds exact reader/provider pair grants for published facts and
  selected event kinds with a bounded civil-date range. Both extension
  detail pages expose the decision; an unchanged pair retains its grant,
  a changed scope starts off. Revocation, provider disable and missing
  contributions suppress dependent outputs without failures or stale writes.
  Older backups preserve the pair namespaces and current grant decisions.
- Settings and the one-level extension page support bounded native chips,
  steppers, toggles, dates and single-line text. Only the owner can change an
  accepted current control; its private storage and audit commit together.
  The installable caffeine example reads the granted coffee kind and estimates
  cups × the owner-selected mg per cup, with editable personal limit and
  estimate parameters (250 and 95 mg initially).
- Extension detail exports the reviewed portable `.nwx` or its own data as
  explicitly confirmed readable JSON. The latter excludes grants and other
  namespaces and is not a recovery backup. Export before uninstall leaves
  deletion as a separate choice. Cancelled or failed export is not success.
- General events v1.2 declares the event AI review action with separate model
  and sleep-summary grants, both off by default. The owner can review the
  exact selected event, prior same-day coffee logs and measured sleep facts
  before consenting to one stoppable model request. The model cites supplied
  facts and the checked result enters a durable conversation receipt. Pending
  extension cards can also be revised in place through AI without installing.
- The subscription tracker v1.2 has an owner-selectable 1/3/7-day reminder and
  a default-off post-confirmation import hook. Exact imported CNY rows and
  prior recurring charges can produce a durable account-change suggestion;
  only the owner can apply its private-storage patch. Undo, revocation and
  version changes invalidate pending suggestions. Statement enrichment is
  owner-requested on a selected row and changes only the checked draft.
- Explicit assistant-tool grants expose bounded, read-only extension tools
  to the assistant. The caffeine example reports today's recorded cups,
  configured estimate and limit; the fact-reading tool also requires a
  separate publishing grant and does not read the selected Review period.
- Sparklines, calendar heatmaps and conserved Sankey diagrams use typed native
  views with exact data disclosure. Eight source packages use the shared
  TypeScript SDK and NSH's pinned compiler, producing the portable `.nwx`
  installers. Built-ins consume the same installers as file import.

Native GTK flows at 390×844 light and 360×640 dark cover the first-use surfaces,
saved body detail and editing, Settings/You, Data flow, search, Garmin, scale
and saved memories (one shared management page from Settings and History).
Both themes also exercise the statement mapping, duplicate review,
confirmation, receipt and Undo. The mixed scale flow passes on the headless
host. With the extension feature temporarily enabled for desktop tests, both
themes exercise built-in update/grant review, version history, rollback
review, quick logging, event detail/Review, kind creation and typed charts.
Both themes also exercise scoped Today suggestions, the one-level full page,
account/holding/transaction sections, selected-period Review and extension
Settings, the CCB reader's mapping, exact import totals and Undo, and the AI
proposal, checked preview, owner install review and receipt. Model and backup
credential forms are exercised with saved and mismatched passphrases.
Both themes now exercise the caffeine estimate and controls, both sides of
the pair grant and revocation, extension data export confirmation, pending
proposal edit prefill, and the event-detail review through the real provider
codec with a fixed HTTP reply. The quick-log Undo remains available in the
next short picker without covering its scale choices: the sheet footer now
reserves toast height. The ordinary statement confirmation flow also passes
after that shared layout change.
The new chart examples and import-hook/enrichment flows pass the native GTK
light/dark scripts. The import-hook test emitted a disposed-signal diagnostic
during the native host lifecycle; the assertions passed, but the diagnostic
still needs investigation.
The release feature remains off; Linux appearance does not establish Android
performance or resource bounds.

The subsequent V5 non-extension increment aligns the remaining reading and
navigation paths:

- Review's period figures, cited facts and assistant health summaries use the
  same trailing seven-day measured weight trend. Contextual questions retain
  the selected exact dates, comparison interval and currency; an existing
  unsent draft is preserved in its own conversation.
- Records uses native sticky section rows with a safe-area offset, stable
  timeline keys and an explicit empty focused day. Back resets search, focused
  day and filters before returning to Today.
- One date chooser serves Records, profile and dated edits, with explicit
  date confirmation, local week start, record dots where available, month
  and year navigation where appropriate, and caller-owned date bounds. Its
  calendar scrolls within a fitted sheet or editor panel, with the exact-date
  confirmation fixed at the bottom instead of reserving keyboard space.
- The home composites four iris palettes with parallax, bounded drift,
  receding headers and heroes, tab crossfades and a progressive dock feather.
  Reduced motion disables these effects. The root Back hierarchy preserves
  normal modal and pushed-page dismissal.

GTK flows exercise the scrolling timeline, date selection and confirmation,
and tab/field transitions in both themes. The date picker was also exercised
at a 1.3× GTK DPI setting on a 360×480 window. The desktop FPS monitor reports
near 60 Hz in steady motion, with startup and transition stalls on the
software-rendered host. Android emulator acceptance used ADB `emulator-5554`,
API 36, 1080×1920 at 480 dpi (360×640 dp), both font scales 1.15 and 1.3 and
both themes. The native test
`nsh test --target android --device emulator-5554 tests/v5-android-native.test.ts`
exercised populated Today and Records, sticky scrolling, date choice and
explicit confirmation, Assets, Review period selection, conversation and
Settings navigation and Back. Both runs passed. Emulator rendering exposed
text ghosting through the separate native date dialog, clipped 12-hour
timestamps and an abbreviated Review period strip. Dense sheet tint,
two-line AM/PM, full period dates, large-text figure reflow and a protected
status inset fixed these on the inspected captures. The earlier reduced-motion
Back test also passed on the emulator.

Actual rendered contrast samples (WCAG 2 from glyph-core and local background
pixels) covered 26 text roles/locations per theme in GTK (minima 4.90:1 light,
4.77:1 dark) and 16 per theme on Android at 1.15 (5.13:1 light, 5.05:1 dark).
These are sampled text/background pairs, not whole-app accessibility evidence.
The Android GPU reports SwiftShader software rendering. ADB `gfxinfo` after
reducing ambient drift to 4 Hz counted 20 idle frames in each five-second
window; interaction samples still missed deadlines (1.15: 215/259, p50 69 ms,
p95 250 ms; 1.3: 217/250, p50 69 ms, p95 150 ms). Thus emulator functional
acceptance passes, but hardware frame-pacing and blur-cost acceptance remain
open. Capture directories: `apps/nsh-client/.nsh/android-v5-1.15/` and
`android-v5-1.3/`. Extension implementation resumed with the API 2 work described in R4.

Two follow-up blur experiments replayed the same 1.3× dual-theme emulator
flow. The original material had 217/250 missed deadlines (p50 69 ms,
p95 150 ms). Removing backdrop blur only from in-flow cards while retaining
sticky/float blur produced 224/244 misses (77/150 ms). Preserving card blur
and sharing one blur under the two dock surfaces produced 211/246 misses
(69/250 ms). All three flows passed; neither alternative improved this
software-rendered workload. The original V5 materials are retained. Raw
captures and `gfxinfo` samples are in `.nsh/android-v5-card-tint/` and
`.nsh/android-v5-dock-single-blur/` under the client. Further rendering
tuning needs measured GPU-backed frame timing, rather than changing the
glass recipe to optimize this emulator's SwiftShader path.

V5 headless verification before the API 2 merge: the client passed 448 tests with execution
off (4 ignored); after fitting the date sheet to the available height, the
64 affected caller tests and 3 picker tests passed. The feature-enabled
full run passed 469 tests; five asynchronous
readiness, scroll and backup timeout fixtures were aligned and their four
suites rerun successfully (474 tests covered in total, 4 ignored in each
configuration). Strict Clippy is clean in both. Finance passes 101 tests,
assistant 46, and extension contracts now pass 36 with runtime / 16 without
runtime. The extension-enabled CI-equivalent run at that point passed 251 tests in
13 suites (3 ignored), including the app's library tests, extension
integration tests, event mounts and review. The export tests explicitly
isolate NSH's process-global share fake and exercise the no-share Save dialog
and shared-file handoffs. Default and feature-enabled strict Clippy pass.

The extension-first decision supersedes the original R4 remaining-work list;
see [R4](#r4--app-extension-platform) for the current sequencing and device gate.

### R1 — Visual language and shared components

Adopt light and dark themes that follow the device, one glass recipe in two
levels, a single iris accent, and the action hierarchy (solid primary for
commits, tonal for a row's main non-committing action, neutral glass, quiet
text for cancel/discard, deep-red primary only for irreversible
confirmations). Shared components cover rows, key-values, section titles,
notes, fields, the date picker, option lists and secure fields. Keep the
11 px type floor and 44 px targets; add page light fields, parallax and the
floating tab bar with its sliding lens and compact state. Deliverables are
tokens in `apps/nsh-client/src/ui/theme.rs`, components in `src/ui/` and an
updated DESIGN.md. Exit: headless flows pass with
contrast measured at 4.5:1 or more on rendered output in both themes.
Physical-device evidence must also cover blur cost and frame pacing, reduced
motion, and font scales 1.15 and 1.3.

### R2 — Settings, management and object details

Depends on R1. Settings becomes a status-first page with needs-attention
items, groups, a Data flow page, and goal and budget edits in context.
Connection credentials save explicitly. The model account page tests the
connection and reports diagnostic codes. Backup and restore is staged:
impact, passphrase, dry-run checks, acknowledgement, then a safety backup.
Assets gains the add action and list-foot links in place of Manage. Accounts
and holdings use full-page details (balance check, trades, prices, history);
records use detail sheets with separate explicit-save edit forms. Exit:
headless flows per surface; restore stays atomic and still rejects malformed
or wrong-passphrase backups without touching data; exact-money assertions
cover balance checks, trades, dividends, manual prices and record
edit/delete/undo.

### R3 — Conversation card refinements

Depends on the Unified Conversation Entry. Cards name what blocks saving and
show corrections as before and after values. A send-consent sheet lists text,
photos, local context and the model destination, with a per-conversation
opt-out. Stop writes nothing. Exit: loopback-provider flows for the
blocked-save, correction, consent and stop paths, plus the existing atomic
save/Undo/retry guarantees.

### R4 — App extension platform

Authorized 2026-12-05; widened to extension-first on 2026-12-06. The
[Extension-first Architecture](../architecture/extension-first.md) defines the
complete target, feature ownership and completion conditions. The
[current runtime](../architecture/agent-runtime-current.md#app-extensions-and-the-assistant)
records executable contracts. API 2 is the breaking package API; no API 1
compatibility layer is in scope.

#### Development baseline (2026-12-06)

The API 2 kernel, native renderer, package lifecycle, scoped snapshots,
interactive action/Query/Command execution and explicit tab-provider selection
are implemented. Bundled `budget-spending` and `asset-overview` packages prove
period selection, exact native spending and portfolio calculations, budget
confirmation/Undo, native account/holding navigation and default-page recovery.
Both are selectable partial page providers, not complete replacements for the
native Review or Assets feature sets. All executable packages now use one
typed `handle(request)` entry, including views, importers, receipt hooks,
enrichment and assistant tools.
The installable health overview exercises date-bounded health queries and
weight draft confirmation; the generic record proposal command reuses the
assistant domain parser and records package provenance for mixed record
batches. Statement readers/enrichment, paired fact/event grants, assistant tools,
contract previews and encrypted backup/restore remain part of the baseline.

| Capability family | Implemented on API 2 | Remaining to satisfy the target |
|---|---|---|
| UI, navigation and state | Typed native view tree and TSX components, controls, accepted action IDs/payloads, tab providers, current object navigation, scoped transient state, declared typed same-package page routes, bounded query continuation | Reusable feature layouts, sheet routes and complete multi-step feature workflows |
| Query and Command | Grant-filtered snapshots; spending/health effects, typed paged portfolio with valuation provenance and separately granted history; cross-domain paged record/detail queries with scope and search; native record open/edit/delete/review, asset maintenance commands, generic scoped record-draft batches, exact calendar Review summaries, paged finance breakdown, body trend/coverage and native object/device actions | Broader exact domain queries/computations, remaining domain detail presentations and navigation commands |
| Private data | Namespaced JSON, typed event records, declared private tables with logical composite indexes, typed bounded queries, atomic batches and non-destructive schema migration, compatible rollback, backup/export/restore | Evaluate physical-index storage if device measurements require larger namespaces; general structured shared-record composition |
| Events | UI/action/query-result, specialized import hook, six typed foreground subscriptions with independent grants and receipt-bound private-data suggestion review | General business-draft suggestion actions, further consumers of the unified registry |
| AI and external effects | AI package proposals, read-only extension assistant tools, event reviews, typed model tasks with native consent and local receipts, owner-picked text-file effects, consented public-source search, statement readers | Additional bounded source adapters as concrete feature consumers need them |
| Services | Pair-granted published facts and selected record kinds; exact versioned service contracts, typed callers, read-only pure/private-table projections and freshness checks | Broader scoped service sources and deeper composition when justified by feature consumers |
| Package management | Manifest/sample checks, modular TypeScript authoring with locked formatter/linter/compiler/linker checks, install, grants, update, rollback, disable, uninstall, audit and encrypted backup | Integrated visual preview/reload diagnostics and service contracts |
| Feature migration | Selectable Assets, Records and Review providers (including all Review chapters and Records calendar/timeline/day entry), independently mounted Review contributions | Default provider acceptance; complete first-party implementations for Assets, Today and remaining in-scope workflows |

API 2 development evidence: extension contracts passed 44 tests with runtime
and 23 without it; the client library passed 215 tests with extensions and
204 without (three ignored in each); 39 focused extension integration cases
covered page ownership, exact ledger/portfolio results, detail navigation,
confirmation and Undo, grants, sample previews, imports and restore. Both
client and extension crate configurations passed strict Clippy. All ten
TypeScript packages matched their generated `.nwx` installers at that baseline.

The unified invocation and record-proposal increment passed 51 extension
contract tests with runtime and 25 without it. The extension-enabled client
full library plus five integration suites passed 238 tests (three ignored),
including mixed-record draft restart, confirmation and Undo, package origin,
and health query scope and missing-day behavior. Finance and health domain
checks passed, including preservation of extension estimates when a meal is
saved as a favorite and logged again. All eleven generated installers match
their TypeScript packages.

The next interaction increment on main adds host-owned 16 KiB mount state,
state-bound native controls, declared own-package page routes and TSX
components compiled into the same view tree. The health and budget packages
use transient form/period state; the health package also opens a typed date
detail page and requests fresh data. Both packages are revision 1.1.0.
The extension kernel passed 56 runtime and 29 no-runtime tests, and the
extension-enabled client library plus ten integration suites passed 243 tests
(three ignored). The flows cover staged query state, failure without state
replacement, persisted preferences, disposal/restart, independent page state,
Back restoration, duplicate/depth limits and ordinary draft confirmation.
All eleven generated installers and the documentation checks passed.

The next domain-capability increment replaces the portfolio's truncated lists
with independent typed pages, complete totals and dated provenance. A separate
date-bounded history grant provides 7/30/90-day recalculated estimates with
explicit missing-FX and unavailable observations. Assets provider 1.1.0 uses
TSX, scoped page offsets and a declared history route; six fixed native
maintenance commands keep existing import, archived/closed records, pricing and
snapshot workflows accessible. Native detailed workflows are not yet ported.
The kernel passed 63 runtime and 36 no-runtime tests, and the Assets extension
headless suite passed all three flows, including paging through 35 accounts
and 34 holdings beyond the prior host limit of 32, unchanged exact totals,
separate grant revocation, Back and missing-date behavior. The client library
and seven other affected suites passed another 254 tests (three ignored),
including native assets, holdings, valuation and extension lifecycle. All
eleven installers and the documentation checks passed.

The cross-domain record increment adds a separately granted, date- and
kind-scoped timeline query, exact record detail and native record actions.
Records provider 1.0.0 covers transaction, meal, weight, Garmin, visible event
and draft metadata, with search, period filters, pagination and detail routes.
Native operations preserve confirmation and Undo; drafts still use the ordinary
capture review. Kernel checks passed 69 runtime and 41 no-runtime tests;
health domain checks passed 111 tests. The client library and seven affected
integration suites passed 263 tests (three ignored), with strict Clippy in both
client configurations. Headless flows covered all six timeline kinds, exact HKD
editing, cancel/confirm deletion and Undo, draft confirmation and Undo, and
pushed-page health/meal actions. All twelve generated installers
passed the locked TypeScript checks. Records is a selectable provider; native
calendar presentation and the remaining Today migration are still pending.

The typed private-data increment introduces versioned schemas, exact typed
fields, composite logical indexes and bounded pages, with atomic owner-action
CRUD batches. Schema 34 stores one validated namespace per package; package
updates migrate it in the same transaction as grants and archive changes.
The installable Daily Checklist proves a feature using only its own tables.
The kernel passed 76 runtime and 48 no-runtime tests. The client library
passed 226 tests (three ignored), the default configuration's database suite
passed 30 tests, and nine lifecycle/export/private-data integration cases
passed, including the actual generated checklist add, complete, rename,
and confirm/cancel-delete flow. Seven existing domain/route/control regression
cases also passed. These cover query ordering, stale actions, rollback of a failed batch,
reviewed schema upgrades and rejected downgrades, uninstall/reinstall,
readable export, and atomic backup restoration including retained namespaces.
Both configurations passed strict Clippy; all thirteen installers passed
TypeScript quality and freshness checks.

The foreground-event increment introduces the default-off `observe-events`
capability and six typed metadata notifications through the same sandbox entry.
The device-local schema-35 cursor consumes new calendar boundaries before
notification and is not replayed by restore. Current receipt-bound suggestions
are reviewed as exact private-table changes before atomic acceptance. The
installable Activity Journal observes record confirmations and import commits;
its saved history contains only metadata. The kernel passed 81 runtime and 52
no-runtime tests; the client library passed 230 tests (three ignored), plus
16 affected integration cases. These cover native capture and import,
import Undo and restart, navigation and new foreground entry, grant and source
invalidation, competing private-row changes, one-shot acceptance, period
cursor persistence and restore protection. Both client configurations passed
strict Clippy. All fourteen generated installers passed TypeScript quality and
freshness checks.

The service-composition increment adds exact versioned input/output/source
contracts, the default-off `publish-services` grant and the existing exact
reader/provider pair decision. A typed service query runs a read-only handler
on caller parameters and an optional bounded private-table projection. Schema
36 marks the persisted contract changes. Checklist 1.1.0 publishes exact
per-day/status counts from its unchanged private schema; the separate
Checklist Review consumes them without receiving item identities or titles.
The kernel passed 87 runtime and 57 no-runtime tests, and the client library
plus eight affected integration suites passed 250 tests (three ignored).
The default database suite passed 31 tests. The flows cover both grants,
private projection, selected Review dates, reactive provider freshness,
version mismatch and rollback/reapproval, and tampered backup pair rejection.
Strict Clippy passed in both configurations; all fifteen installers passed
the TypeScript quality and freshness checks.

The generic AI increment adds bounded declared model tasks, native per-call
consent, checked typed results and durable assistant receipts (schema 37).
The installable AI Review Note package demonstrates the same SDK contract:
the owner enters a reflection, checks the actual prompt, input and model
destination, and can later propose a regular note draft with a separate
grant. The host never executes a model during install or restore. The kernel
passed 92 runtime and 61 no-runtime tests. Host integration checks cover
stopping an in-flight call, invalid schema results, background invalidation,
grant revocation, and retaining a valid local receipt even if the extension's
result continuation fails. The generated AI Review Note end-to-end flow
verifies cancel without transport, exact sent input, note review/save/Undo,
and reading the historical receipt without replay. The feature client
library and event-review tests passed 237 (three ignored); six other
affected integration suites passed 17. The default client library passed
212 (three ignored), including typed receipt restoration and atomic
rejection of malformed results. Strict Clippy passed in both client and
kernel configurations. All sixteen
installers pass TypeScript quality and artifact freshness checks.

The generic file increment adds declared owner-picked text tasks, using
the same single-shot action and terminal-result constraints as AI tasks.
Schema 38 persists the declaration/grant and metadata-only audit, not
selected file contents. The File Note Import package previews a TXT or
Markdown file and opens an ordinary note review only after a distinct
owner action with a separate grant. Native package and statement pickers
also enforce their established parser byte caps before reading. Kernel
checks passed 96 runtime and 64 no-runtime tests including all 17
installers. The feature client library and four file/model integration
suites passed 242 tests (three ignored); six affected regression suites
passed 14. The default library passed 213 (three ignored), including
atomic rejection of a malformed file contract during backup restore; five
native statement-import tests also passed. Strict Clippy passed for both
client and kernel configurations. File tests cover both consent and picker cancellation, size/suffix/UTF-8
rejection, stale data, callback-before-resume ordering, exact draft text,
confirmation and Undo. TypeScript quality and generated artifact checks
pass for all seventeen installers. Physical picker lifecycle and resource
measurements remain part of the device gate.

The public-source increment adds the declared read-only `source-tasks`
contract and the fixed native Brave Search adapter. Models and public
sources share their native consent and cancellation controller; file picks
retain their distinct app-resume semantics under the same exclusive gate.
The installable Public Reference Search package shows bounded unverified
leads and clears earlier results when the query changes. Schema 39
persists task contracts, grants and metadata-only audit, with no raw search
data. Kernel checks passed 100 runtime and 67 no-runtime tests; the refreshed
eighteen installers passed sample and TypeScript quality/freshness checks.
The feature client library and six source/model/file integration suites
passed 249 tests (three ignored); seven affected regression suites passed
27. The default library passed 214 (three ignored), including restoration
and atomic rejection of an unsupported source contract. Strict Clippy
passed in both app and kernel configurations. The headless
transport exercises the exact fixed-provider query and headers, cancellation
before and during requests, stale source/credential/lifecycle changes, invalid
results, missing configuration, and no automatic replay. The live provider
and physical-device resource/lifecycle gate remain separate.

The Review migration increment adds the typed `read-review` calendar
summary and `open-review` workflows (schema 40). Review Overview is a
selectable first-party TypeScript provider, with calendar-week/month and
currency controls, complete finance summaries, exact CNY attribution,
measured-day health trends, Garmin coverage, visible event aggregates and
selected-period notes. The remaining native detail workflows open with
the extension's exact selection; returning refreshes changed facts without
resetting the selection. AI generation still uses the native verified-fact
and per-call consent path. Kernel checks passed 104 runtime and 70 no-runtime
tests including the nineteen generated installers; TypeScript quality and
artifact checks passed. The feature client library and six native Review/
finance/attribution/reading/event/provider regression suites passed 280
tests (three ignored); the generated provider end-to-end flow also passed
with real seeded CNY/USD, nutrition, weight, Garmin, events and notes,
exact prior dates, native detail/annotation editing and native fallback.
The narrow 360×640 headless layout at 1.3 font scale passed. The default
library passed 215 (three ignored), including Review contract backup
validation. Strict Clippy passed in both app and kernel configurations.
Physical-device layout/resource acceptance and migrating the
remaining native detail presentation are separate gates.

Review Overview 1.1.0 (schema 41) adds same-package Finance, Body and Events
feature routes. Monthly cash flow and category comparisons use checked native
minor-unit amounts; Sankey currency formatting, marked calendar days and
accepted calendar action payloads are reusable host view contracts. Daily event
series preserve the native weekly/monthly counting rule and owner provenance.
Scoped category and measured-day commands open existing native records,
including edits, without replacing the chosen Records provider. Advanced
native details, note editing and consented AI reading remain available at the
same period. The generated provider flow tested actual CNY and USD cash flow,
category edits and refreshed retained selection, week-to-month navigation,
measured-day calendar actions, event series, notes and native recovery.
The 360×640 large-text headless layout passed. Kernel tests passed 111 runtime
and 76 no-runtime cases, including all nineteen installers and a worst-case
bounded Review result in QuickJS; finance passed 103 tests. The feature client
library and eight affected regression suites passed 301 (three ignored), with
one additional generated-provider end-to-end flow; default library passed 215
(three ignored). Both app/kernel configurations and finance passed strict
Clippy; TypeScript quality, generated artifact freshness and docs checks passed.
GTK capture in this environment did not produce a realized app window, so
rendered-device layout and resource acceptance remain open. Native Review
remains the default and recovery provider.

Review Overview 1.2.0 (schema 42) completes the extension's Finance chapter
presentation. Opt-in `finance_details` widens Review access to paged full
category comparisons, holding contributions, and selected-period ordinary
income/spending and bookkeeping record projections; package updates require
fresh authorization. Shared native flow calculations retain wide exact amounts;
category rows distinguish net zero from absence. The checked CNY attribution
never returns partial rows with missing rates. The extension owns economic
and bookkeeping breakdown routes, exact budget progress and calendar-paced
reference marks; native budget, rate, holding, spending, dated asset trend and
record actions validate the current selected period and target. Native Finance
remains the recovery implementation, not a required provider page.

Two generated-provider headless flows passed, including 11 categories across
two pages, zero-net and prior-only records, exact CNY contributions, native
holding/correction details, original-currency income/spending, editing and
refreshing attribution, missing-rate repair navigation, over-budget and pacing
markers, budget edit, grant revocation and native fallback. Narrow 360×640 at
1.3 font scale passed; the generic progress marker also passed native layout
geometry/accessibility checks at 320 px with 1.8 font scale. Kernel tests passed
116 runtime and 81 no-runtime cases; all nineteen installers passed final
validation. Finance passed 104 tests. Client feature library and five affected
regression suites passed 282 (three ignored), three view tests and two generated
provider flows additionally passed. Default library passed 215 (three ignored);
strict Clippy, TypeScript quality, installer freshness and docs checks passed.
Physical-device acceptance and advanced Body/Events/notes/AI reading migration
remain open.

Review Overview 1.3.0 (schema 43) completes the extension's Body chapter
presentation. The explicitly expanded `health_details` grant exposes native
30/90-day weight and trailing-seven-day trend points, exact dated latest
measurement, goal and native change/distance, plus dated body-fat estimates
separated by algorithm. Native chart inspection, expansion, named reference
lines and recorded-point connections are reusable typed sparkline capabilities;
missing observations remain null. The provider owns one-chart-at-a-time trend
and paged measured-date routes, current/prior Garmin counts, coverage and sync
status/progress/failure. Only an accepted owner action starts the native
connected, supported, exact current+prior Garmin request. Goal/profile,
connection and measured-weight workflows open directly. Native Body remains
a recovery implementation, not a required provider page.

Three generated-provider headless flows passed, covering existing finance,
event/note workflows, 30/90-day and sparse latest weight, mixed body-fat
algorithms, native measurement/settings navigation, narrow 360×640 at 1.3
font scale, and scoped Garmin sync through the test transport. That flow
observed no requests on reads, a held sync with no duplicate action, a 429
failure, explicit retry for the identical prior/current dates, and complete
coverage with actual measured-day counts. Generic inspectable chart layout,
expansion, native touch/readout and missing-data disclosure passed at 320 px
with 1.8 font scale. Kernel tests passed 120 runtime and 85 no-runtime cases;
all nineteen installers passed final validation. Client feature library and
six affected regression suites passed 306 (three ignored), four chart tests
and three provider flows additionally passed. Default library passed 215
(three ignored). Strict Clippy, TypeScript quality, generated artifact
freshness and documentation checks passed. Physical-device acceptance and
advanced Events/notes/AI reading presentation remain open.

Review Overview 1.4.0 (schema 44) completes Events chapter presentation.
The explicitly expanded event detail grant exposes complete paged kinds and
original records for the chosen kind and exact selected period/day.
The separate event association declaration additionally requires Health and
Events and enables native aggregate sleep comparisons using measured days
with and without an event log (at least two measured days per group).
Day actions open the provider's record listing; record actions validate
the current owner/kind/id/day and open the native confirmed record sheet.
The typed contribution node composes independent Review providers with the
same selection; native mounts own their grants, results and actions while
the parent script receives no child data. Preview is inert.

Four generated-provider headless flows passed. The new Events flow traversed
26 kinds across four pages, paged 11 original records with retained
provenance and time, confirmed native Delete/Undo, exact weekly and monthly
day drill-downs, measured sleep averages (7 h 30 min and 6 h 30 min), and
insufficient observations for another kind. A foreign Review contribution
used the exact selected week/month with its own finance grant denied.
The narrow 360 × 640 layout at 1.3 font scale passed. An independent mount
test verified inert preview, child-owned actions and grant revocation.
Kernel tests passed 126 runtime and 90 no-runtime; all nineteen installers
passed final validation. Client feature library and six regression suites
passed 291 (three ignored); default library passed 215 (three ignored).
Strict Clippy, TypeScript quality, installer freshness and documentation
checks passed. Notes and AI reading presentation and physical-device
acceptance remain open.

Review Overview 1.5.0 (schema 45) adds the remaining Notes and AI Reading
presentation chapters. Notes list the original dated text and open the exact
native note editor. The explicit reading detail grant requires Finance,
Health and Events; paged fact-filled reading rows and typed generation
status drive the extension's own reading page. Native consent validates
the configured model destination and current selected facts; Stop,
regenerate, citation details, scoped unsent questions and confirmed
period-end notes share the existing native workflows. No individual
records, notes or photos are sent by the reading request. Review
presentation is now covered by the selectable first-party provider;
physical-device acceptance and default adoption remain open.

Four generated Review provider flows and eleven reading flows passed.
The Notes flow retained a long Unicode original, edited it on its exact day,
created/deleted another dated note, and paged the complete month. Reading
verified independently published selected-period facts, native consent
Cancel/Send, exact fact calculation dialogs, Stop with no late result or
saved reading, number rejection, regeneration and complete content paging.
No-model setup, 190-character confirmed note input, cancellation without
writing, and unsent scoped follow-up/ask were exercised. Restart loaded the
saved fact-filled reading without an additional request. The new reading
layout passed 360 × 640 at 1.3 font scale. Record-only fact publishers
must settle activation before a reading can generate.
Kernel passed 129 runtime and 93 no-runtime tests; the nineteen installers
passed final validation. Client feature library and eight regression
suites passed 296 (three ignored); default library passed 215 (three
ignored). The encrypted restore flow verifies the actual current schema
instead of a stale hard-coded schema number. Strict Clippy, TypeScript
quality, installer freshness and documentation checks passed.

Records Overview 1.1.0 (schema 46) completes the confirmed timeline,
calendar, focused-day and shared entry workflows. Expanded
`day_index` access returns native full daily counts and exact currency,
intake and measured body summaries independently of row pages. The month
calendar includes empty selectable dates, and a focused day steps to
adjacent actual matching dates across the authorized window. Body's
weights-only filter retains that day's Garmin row. Pending drafts use
their own independent bounded page and never enter confirmed totals.
The provider presents native new-entry, import, record edit/delete/review
and Garmin settings/sync utilities. Reading a day or calendar never starts
Garmin transport.

The semantic `records-day` entry is declared against a typed extension
route, not a package ID. Native Today spending, native Review calendar and
extension Review measured-day navigation resolve the selected authorized
Records provider and pass the exact date/filter; missing grants or unavailable
entry points open the native focused day. Native tab links enter Records,
while extension Review's day command preserves the invoking feature's Back
path; All days returns to the chosen Records tab. Records' result-specific
224 KiB cap covers maximal legal
16-row records, provenance and day summaries under the existing bounded
sandbox; other query result bounds are unchanged.

Five domain-effect flows and five generated Review/Records navigation
flows passed. The Records fixtures verified complete day totals across
pages, transaction edit/delete/cancel/Undo, five independent pinned drafts,
weight-day Garmin filtering, recorded and empty calendar dates, exact
adjacent navigation and native new-entry/import. At 360 × 640 and 1.3
font scale the calendar remained within the viewport. The configured Garmin
stub observed no browsing requests, one held exact single-day sync and
429 failure, an explicit retry for the same dates and updated measurement;
the native earlier-range projection also passed its targeted fixture.
Native Today and both Review entry paths used the selected Records
provider, while revoked access recovered the correct filtered native day.
Kernel passed 136 runtime and 99 no-runtime tests; all nineteen final
installers passed contract validation. Client feature library and six
regression suites passed 308 (three ignored); default library and native
Records suite passed 234 (three ignored). Strict Clippy, TypeScript quality,
generated freshness and documentation checks passed. Records and Review
remain selectable pending physical-device acceptance.

Today Overview 1.0.0 (schema 47) adds a selectable daily provider. The
fixed `read-today` grant supplies complete current-day nutrition and
per-currency spending, the latest dated weight and exact-day composition,
Garmin state and retained observations, pending confirmation and setup
status. The confirmed timeline uses a separate one-day `read-records`
grant. No history window is widened for draft teasers or the latest body
record. The provider owns the presentation and uses typed owner commands
for setting a goal, opening native record details or the unsent capture
conversation, navigating to the chosen Records/Review provider, and
starting supported device workflows. Independent Today cards, suggestions
and event shortcuts mount at the declared composition node under their own
grants. Native Today remains the default until acceptance.

Two generated-provider headless flows pass on the final installer,
including independent grant denial, unsent native recording and goal edit,
exact split-currency totals, dated body evidence, contribution isolation,
nine current-day records across pages, and tap-triggered Garmin failure
and retry for the exact day. Confirming a pending draft through native
Records updates Today without duplicating the record. The native snapshot
and independent composition action tests also pass. The extension kernel
passes 141 runtime and 102 no-runtime cases. The client passes 276
feature-enabled library and regression cases plus both generated Today
flows, and 253 default-build library and native regression cases (three
ignored in each configuration). Strict Clippy, all twenty installer
freshness checks and TypeScript checks pass. Physical-device acceptance
remains open.

Asset Overview 2.0.0 (schema 48) completes the grouped Assets overview
and allocation feature. Cash, holdings and debts use independent bounded
pages with native ranking and complete CNY subtotals. Unknown balances,
missing FX, known zero and quote-backed gain versus cost fallback remain
distinct. The native valuation and allocation share checked account
balances and exact integer tenth-percent distribution (100.0% per
nonempty dimension); arithmetic outside the native money range fails
rather than clipping, omitting an asset or inventing a zero. The
`portfolio-allocation` query returns both complete group summaries and a
selected bounded member page. The extension owns dimension switching,
Sankey presentation with exact representable values, complete amount
fallback and native member drill-down. Asset entry opens the unsent
conversation; account/holding detail and valuation maintenance still use
native workflows. History retains its independent read grant.

The generated main-tab flows exercised missing-FX and cost fallback,
separate debt paging, 35 allocation members across pages, exact totals
through independent account/holding pages, native object navigation,
unsent asset entry and history grant denial. Kernel tests pass 146 runtime
and 106 no-runtime cases, including all 48 legal portfolio page rows
through QuickJS under the scoped 96 KiB result cap; all twenty generated
installers and TypeScript quality checks pass. Finance passes 105 cases;
the client passes 267 extension-enabled library/effect cases plus the three
feature-page flows, and 246 default-build library/native regressions (three
ignored in each configuration). Physical-device acceptance and
extension-owned object detail presentation
remain open.

Asset Overview 2.1.0 (schema 49) moves account details into the selected
Assets provider's semantic `account-detail` route. The separately approved
`read-account-details` grant supplies the exact account's opening and
current balance, 31 dated points and signed 30-day change, independent
transaction and check pages, and matched/adjusted/unavailable receipt
provenance. Native account and extension entry links share one resolution
path and recover natively without that grant. Native balance preview and
atomic confirmation reject out-of-range book balances rather than
saturating. The existing editor forms are mounted as native task workflows:
cancel returns untouched and confirmed rename retargets the semantic
account route. The node `account-contributions` mounts independent
AccountDetails packages for that exact account; both read grants are
required to reveal its identity through the new capability.

The generated account page passes the actual installation/selection,
independent grant and exact-account contribution query, transaction/check
paging, native correction receipt, cancelled and confirmed balance check,
rename retarget and unsent recording flow. Native account and asset
regressions preserve the original accessibility labels and editor behavior.
Kernel tests pass 153 runtime and 111 no-runtime cases; Finance passes 106,
and 273 extension-enabled client cases pass (three ignored). The twenty
installers, TypeScript quality and strict Clippy pass. Holding detail and
physical-device acceptance remain open.

Asset Overview 2.2.0 (schema 50) extends the semantic Assets object
resolver to holdings, including closed positions, under the separate
`read-holding-details` grant. The exact current security query returns
quantity, cost, unit cost, quote-backed or cost valuation, realized gain
and dividends, listing and latest quote provenance, complete independent
price and trade pages, and at most 90 actual observed prices across the
chosen period. Longer series use deterministic sampling with first and last
observations retained; sparse inspectable sparklines preserve actual date
geometry and the full amounts remain available through pagination. Reading
does not fetch quotes; an explicit supported-period owner action delegates
to the native history queue. The existing native trade receipt, edit and
Undo, manual quote, listing selector and holding editor are mounted as
native tasks and return to the invoking extension page. Existing account
and holding routes and contribution mounts share one resolver and one
scoped host composition mechanism.

The generated holding detail flow validates independent grant recovery,
exact holding contribution queries, 100 sparse saved prices sampled to 90
with complete paging, trade edit/delete/Undo, binding-picker cancellation,
manual price cancellation/save, holding rename, unsent recording and the
closed-position view. A native reentrant borrow during rename was corrected
at its source. Kernel passes 162 runtime and 117 no-runtime cases,
including the legal 96 KiB holding-detail response and sparse chart
contracts; the client passes 276 extension-enabled and 236 default-build
regression cases (three ignored in each configuration). All twenty
installers, TypeScript quality and strict Clippy pass.

Valuation Maintenance 1.0.0 (schema 51) introduces standalone semantic feature
selection independent of the Assets tab. Its separately granted
`read-valuation-records` queries provide the latest saved USD/HKD rates,
complete dated rate and affected-object pages, sparse actual-date trends,
daily-close groups and immutable versions, and valuation audit pages.
Holding entry points retain the original security scope; missing-rate entry
points retain the original currency. The existing native manual-rate editor
and supported refresh actions remain the owner-controlled write path. Native
archive and extension queries share database pagination and exact timestamp
ordering, including equal-instant revision ties. Disabling or revoking the
provider restores the native entry path without changing the Assets provider.
The generated installer flow verifies selection without the Assets provider,
grant denial and revocation, saved-rate paging, missing-rate exclusions,
native editor cancellation and save, stored close versions and scoped holding
history. A shared native sheet lifecycle fix handles cancellation before the
Open event settles, so a task cannot strand the invoking page. Kernel passes
166 runtime and 120 no-runtime cases; Finance passes 107 and Storage three.
The extension-enabled client passes 274 library and focused integration
cases, including account and holding task regressions; the default build
passes 239 cases (three ignored in each configuration). Strict Clippy,
all twenty-one installers, including eight valuation samples, and TypeScript
quality checks pass.

Recorded Net Worth 1.0.0 (schema 52) introduces a second independent
semantic feature, `net-worth-snapshots`, with a separate default-off
`read-valuation-snapshots` grant. Native Asset changes and the selected
Assets provider's snapshot action use the same independent resolver.
Six date windows select immutable capture revisions, not recalculated
ledger valuations. Complete capture history is paged by actual timestamp
and ID; the day's newest insertion supplies chart and missing-FX data even
when the device clock moved backward. The chart contains up to 90 actual
complete dates; exact amounts, latest partial days and all original capture
revisions remain available through pages. The native comparison baseline
rule is preserved, including YTD. The original captured account balances,
holdings, prices, source dates and exchange rates use independent detail
pages and do not change when current accounts or holdings are renamed.
The snapshot revision invalidates accepted results on capture or restore.
The generated installer flow verifies default-off permission, independent
feature selection from native and extension Assets entry points, exact
partial and complete amounts, all-time and seven-day periods, same-day
revisions, account/holding and archive paging, captured names after live
renames, native recovery and grant revocation. Native projection tests
exercise 102 recorded dates with at most 90 complete chart observations.
Kernel passes 172 runtime and 125 no-runtime cases; Finance passes 108.
The extension-enabled client passes 274 library and focused integration
cases; the default build passes 234 (three ignored in each configuration).
Strict Clippy, all twenty-two installers including eight new snapshot
samples, and TypeScript quality checks across 101 source files pass.

Valuation Maintenance 1.1.0 (schema 53) adds the exact historical FX
entry to the same feature family. Its currency/date scope is fixed by the
invoking missing-rate link; Finance Review uses the close before the
selected period and its last elapsed day. Historical queries, native
recovery and owner correction/retry retain that scope instead of opening
the unrelated current FX overview. The native domain and extension share
one projection of opening evidence, leading missing dates, in-range
observations and the next recorded observation for entirely missing
intervals. The native date picker and save enforce the selected bounds;
missing historical rates do not prefill from today's later observation.
The generalized provider-family registry shares preference, grant and
resolved route freshness across the related semantic entries. The package
sample budget allows bounded additional exact secondary-route samples.
The real installer flow verifies native Review fallback, the extension
Finance Review's exact previous/current week and previous month spans,
next-rate context without out-of-range edits, scoped picker/Save and cancel,
12 actual observations across pages, restoration of complete Review
valuation after correction, and permission revocation. A shared native
editor regression test verifies that arrival of a background rate never
replaces a typed draft. Kernel passes 177 runtime and 130 no-runtime cases;
Finance passes 109. The valuation installer includes 16 checked samples;
the extension-enabled client passes 279 library and focused integration
cases, and the default build passes 240 (three ignored in each configuration).
Strict Clippy, all twenty-two installers and TypeScript checks across 102
files pass.
Physical-device acceptance remains open.

Assets completion (schema 54) replaces the partial 7/30/90-day first-party
history page with the independent Asset History 1.0.0 provider. It uses all
six calendar windows, the original precise Review/Assets comparison,
complete actual date and missing-FX/error pages, bounded chart sampling,
native comparison baselines, exact attributed change and holding/correction
member pages. Refresh, native recovery and snapshot navigation are owner
actions; the native fallback preserves the selected period. Asset Overview
2.3.0 owns paged inactive accounts and closed holdings, including original
account purpose, unknown versus confirmed-zero balance, closed date and
native object recovery. Row actions require current archive membership.
The owner selection registry now stores tabs and independent feature
families together under `extension.providers.v3`; related subroutes resolve
the same preference, declaration, grant and lifecycle checks. Native recovery
remains available. The generic bounded portfolio-history query remains a
separate authoring capability; it is no longer the first-party history page.
The generated installer flows verify the exact native Review comparison,
multi-year complete history, missing-rate drill-down, native YTD recovery,
account archive paging and reactivation, closed-position paging and object
detail. The extension-enabled client passes 301 library and focused
integration cases, including the prior tab and feature provider flows;
the default build passes 255 (three ignored in each configuration).
Strict Clippy passes in both builds. Kernel passes 182 runtime and 135 no-runtime cases; all
twenty-three installers (eight history and fourteen Asset Overview samples)
and TypeScript checks across 106 files pass.

Packaging and authoring (schema 55) now use independent extension manifests, runtime
source modules and named TypeScript installation contracts. The strict
format-1 NWX envelope contains a manifest, one bundled script and a unified
typed contract list; the host API remains version 2. The builder links the
contract and runtime graphs separately, rejects cross-boundary imports and
checks deterministic installer freshness. All twenty-three original manifests
and 138 original input/expected-output cases retain their data and order.
Compact JSON reduces the committed installers from 1,252,614 to 740,003 bytes
(40.9%); the largest package is now 150,607 bytes, below the unchanged 256 KiB
limit. The previous unversioned format is no longer accepted. Package review,
activation, grants, data export and backup use the current envelope.
The host checks all twenty-three installers in QuickJS. Kernel tests pass
in both runtime (183) and no-runtime (136) builds; the client passes 367
extension-enabled library and integration tests (three ignored), including
reviewed package replacement, fresh grants, retained private data, AI
proposal isolation and strict backup export/restore. Strict Clippy passes
in both configurations for the kernel and client. Biome checks 157 TypeScript
files; three tooling tests and all installer freshness checks pass.

The first native R4 slice (2026-12-05) ran on the QuickJS already embedded in
NSH's hosts (`quickjs-jit` 0.14.2), so the app links one engine. Emulator
(Android 16, x86_64) evidence for that slice: crate tests on device, sandbox
creation about 0.25 ms, warm run 0.08 ms, about 105 KB per sandbox; the Today
card rendered from the seeded ledger and revocation removed it. These figures
are not measurements of the final API 2 whole-page runtime on the physical
phone. The release `extensions` feature stays off until the physical-device
gate is met. Development can continue behind the flag.

#### Remaining work and dependency gates

These are delivery gates, not an API 1-to-API 2 compatibility plan. Use the
current API 2 runtime and evolve its capability families as required by real
feature consumers; each changed contract includes SDK types, checked samples,
AI authoring description, permissions and integration tests.

1. **Physical-device runtime baseline and release readiness.** Measure the
   embedded interpreter binary-size delta, startup and warm runs, memory,
   time/memory/step enforcement, cancellation and resource bounds on the actual
   Android phone. Exercise whole-page providers and simultaneous scoped
   contributions, tab/Back transitions, foreground/resume and failure isolation.
   Record actual measurements and accepted limits; retain the feature gate
   until these and signed-upgrade and data-retention checks pass. Repeat the
   affected checks when later capabilities materially change resource cost.
2. **Complete the feature interaction and domain-capability foundation.** The
   existing typed view/effect contract now supports TSX authoring, page
   state and bounded declared page navigation. Expand reusable feature layouts
   and complete multi-step workflows. Complete
   query and command families over the existing finance and health contracts.
   Expand the first-party proofs to exercise exact full-period, portfolio and
   timeline data, paging/provenance, multi-step interaction, typed domain
   drafts, native confirmation and Undo. Assets now owns separate cash,
   holdings and debt pages and complete group subtotals, gain and allocation
   by type/currency with paged members. Account detail has a semantic
   exact-account route with separately granted history and native editor
   tasks. Holding detail uses the same resolver with independently approved
   price/trade history and native editing/refresh tasks. Prices and rates are
   independently selectable through the semantic feature entry registry,
   with stored observations, revisions and audit pages; the native rate
   editor and refresh remain shared. Recorded net-worth snapshots now use
   their own selected semantic provider with immutable list/detail queries.
   Exact historical Review rate entry uses the valuation family and shared
   bounded native correction. Recalculated asset history owns the complete
   calendar windows and exact Review comparison entry. The archived account
   and closed-position lists belong to the selected Assets provider, using
   the unified owner registry. Exit: a complete Assets feature can
   be authored on the SDK and used as the normal tab provider without losing
   in-scope behavior; permission, stale-result, missing-data and cancellation
   contracts pass. Native recovery remains available.
3. **Complete private data and foreground events.** Extension-owned
   typed tables, schema versions, atomic migration and bounded storage/query
   semantics are implemented. Six foreground event subscriptions and native
   receipt-bound private-data suggestion review are implemented. Expand the
   unified registry to further General events and import feature consumers;
   preserve own namespaces, history, retained units, duplicate handling,
   disable/uninstall/export, backup/restore and rollback semantics. Exit:
   migration failure cannot replace current data or revision, and event
   failure/retry cannot replay or duplicate a confirmed business write.
4. **Migrate the everyday record and health features.** Move Today and Records
   composition, calendar/filter/timeline presentation, health analysis and
   permitted finance/health workflows to first-party packages on the same SDK.
   The selectable Records provider covers the confirmed timeline, independent
   paged drafts, complete day summaries, scoped search and body filters,
   month/empty-day calendar, adjacent matching dates, detail/native actions,
   statement import, new-entry and supported Garmin sync. Its semantic
   day-entry contract links Today/Review to the chosen Records provider.
   The selectable Today provider uses fixed current-day native summaries,
   separately granted one-day confirmed records, dated latest body evidence,
   pending confirmation, setup and Review entry, device actions and independently
   mounted Today contributions. Native default remains available.
   Move existing statement readers (including WeChat and CMB) toward checked
   first-party importers, retaining native file/confirmation and recovery
   paths. Preserve the current product's capture, original record evidence,
   measurement and missing-data semantics, hardware connections and Undo.
   Exit: Today and Records can use accepted extension providers for their full
   product questions; no record kind or pending draft disappears or duplicates.
5. **Complete composition, AI and Review.** Versioned typed declarations and
   read-only service calls over the existing pair-grant model are implemented.
   Consent-bound, cancellable typed AI tasks and durable assistant receipts
   and generic owner-picked text-file effects are implemented. The first
   fixed native public-search source adapter is implemented; add further
   adapters only for concrete in-scope features. The dedicated selectable
   Review provider owns calendar period and currency navigation, finance,
   health, events and note summaries plus finance, body and event detail
   routes, cash-flow/category charts and interactive marked health calendar.
   Finance now owns complete paged category and attribution breakdowns,
   budget progress and scoped native object/utility actions. Body owns 30/90-day
   trend and body-fat chart selection, recovery counts and Garmin sync status
   with scoped native settings and exact range actions. Events owns complete
   paged types and original records, measured sleep associations and native
   scoped record detail actions; independent Review contributions mount at
   the selected dates. Notes and AI reading own presentation, dated editor,
   generation status, paged fact-filled content and scoped follow-up actions.
   Complete default provider acceptance while preserving in-scope behavior.
   Exit: composed figures match complete domain periods, missing
   dependencies suspend only dependents, and AI/network consent, exact facts,
   cancellation and data-access limits hold throughout the chain.
6. **Developer experience and default provider adoption.** Complete extension
   authoring ergonomics, sample/visual preview and diagnostics, local reload,
   management and install/update/rollback flows. Adopt complete first-party
   extensions as normal feature providers only after their feature coverage
   and device gates pass; keep an independent native default/recovery path.
   Exit: a representative new feature installs without an APK update when
   the required host capabilities already exist. Both themes, small phone
   layouts, large text, resource/lifecycle limits, backup recovery, signed
   upgrade and on-device interaction acceptance pass.

R4 exits when the
[architecture completion criteria](../architecture/extension-first.md#completion-criteria)
are met. A tested capability or partial page provider settles only that
contract, not the full feature-ownership transition.

## Operating Rules

- Product Scope decides features; a new feature needs a daily or weekly
  question and, for a new record type, a removal or written reason.
- Keep domain truth in `navi-finance` / `navi-health`; new user-facing features
  default to extensions under [Extension-first Architecture](../architecture/extension-first.md).
  The native UI owns rendering, confirmation and system/recovery boundaries.
  New crates need a current caller.
- Pin NSH 0.8.0 behind local UI adapters (owner-requested upgrade, 2026-12-03).
  Headless/build checks and physical-device acceptance remain separate; the
  upgrade still needs keyboard/Back, BLE, TLS and signed data-retention evidence.
- Record headless tests and Android device evidence separately.

Recognition-runtime retirement implemented in the next increment:

- Recognition, capture and connection tests now use pinned pi-rust providers
  through `navi-assistant`; the old submodule, three LLM dependencies and CI
  job are removed. No dependency versions changed in the lockfile cleanup.
- Meal preparation, photo consent and parsing remain pure `navi-health`
  contracts. The app retains capture review, evidence and atomic writes.
- A schema-defined result tool carries structured drafts; its output is
  validated locally and never executes a business write. Streaming previews,
  explicit `ask_user` suspension, image turn ownership and supported legacy
  draft replay remain covered by provider and headless tests.
- The pinned Responses adapter only preserves canonical composite call/item
  IDs; unsupported gateway pairs fail before replay rather than silently
  changing identity. Raw malformed SSE frames and HTTP error bodies still
  depend on upstream buffering, despite elapsed-time and decoded-output limits.
  These limitations are detailed in the runtime architecture.

Validation: the client passes 368 tests with four existing ignored cases;
`navi-assistant` passes 35, `navi-health` 104, `navi-finance` 89 and
`navi-storage` three. All five workspaces pass fmt and strict clippy. Nine
runtime HTTP fixtures cover the three providers and replay boundaries; client
streaming fixtures cover completion, disconnect and cancellation for both text
and result arguments. The summary-cancellation fixture now waits on HTTP-arrival
notification instead of UI frames, and passed 20 consecutive runs with its
unchanged deadline. Android ARM64 library compilation and documentation checks
pass. Physical-device TLS, lifecycle and signed-upgrade acceptance, and live-model
output quality, remain separate open gates.
