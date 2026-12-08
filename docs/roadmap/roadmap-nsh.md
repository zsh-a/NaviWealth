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

   **Original implementation 2026-11-18 (superseded by the extension provider below; physical acceptance pending):** a small TSX root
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

   **Extension-first increment 2026-12-08:** the optional AFU-WL Scale package
   owns the vendor protocol, measurement workflow and visual contribution.
   Generic BLE profiles and foreground sessions replace the dedicated bridge;
   the host owns confirmed measurement evidence and body composition models.
   Schema 62 retires unowned old drafts without changing confirmed readings.
   In the new signed package, 34 mixed measurements passed, including exact
   initialization and normalized evidence, native approval/cancel, same-day
   replacement, background and late-notification handling. The focused host
   measurement/migration tests (22), client regression tests (33, two existing
   ignored Store cases), TypeScript protocol tests (4), native kernel tests,
   strict Clippy, Biome, Android JVM tests and release lint passed. Historical
   readings remain available without the package; fresh physical AFU-WL
   transport and lifecycle acceptance are still required.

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
- Earlier R4 supported picked extension packages with bounded package and metadata
  validation, explicit permission review/install,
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
  metadata and compatibility review. New grants are off by default; retained grants
  keep their current owner decisions. Schema 30 backs up version history and
  host-owned event kinds separately from script storage.
- Statement import has payment mapping, four filters, duplicate evidence,
  exact selected totals by currency and a separate confirmation with
  affected accounts and selections outside the filter. An atomic guarded
  Undo removes the exact committed batch and keeps the account definitions and
  confirmed mappings; changed imported rows prevent that Undo.
- R4 foreground scopes now cover Today cards and dismissible suggestions,
  the exact Review interval, account, holding and transaction detail, Settings,
  and an extension page. Access is tied to actual scope and grants. The separate holding grant provides exact
  position quantities and native-currency valuations, not the portfolio.
  Schema 31 retains dismissal keys, typed assistant package proposals and
  parsed extension statement drafts in encrypted backups.
- Statement import chooses a native or explicitly granted installed reader
  separately from the picked file. An external reader receives only bounded
  UTF-8 CSV/TXT input; metadata review precedes installation and parsed exact-money
  reports use the same mapping, duplicate review, confirmation and Undo as
  native readers. The CCB extension package demonstrates this path. Saved drafts
  remain reviewable without the reader or the execution feature.
- The assistant can inspect installed extension code and propose a new package
  or revision. Its requested access and code remain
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
  The former caffeine example demonstrated reading the granted coffee kind and estimating
  cups × the owner-selected mg per cup, with editable personal limit and
  estimate parameters (250 and 95 mg initially).
- Extension detail exports the reviewed portable installer or its own data as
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
  to the assistant. The former caffeine example reported today's recorded cups,
  configured estimate and limit; the fact-reading tool also requires a
  separate publishing grant and does not read the selected Review period.
- Sparklines, calendar heatmaps and conserved Sankey diagrams use typed native
  views with exact data disclosure. Eight source packages use the shared
  TypeScript SDK and NSH's pinned compiler, producing the portable extension installer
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
proposal, owner install review and receipt. Model and backup
credential forms are exercised with saved and mismatched passphrases.
Historical validation in both themes exercised the caffeine estimate and controls, both sides of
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
At that checkpoint the release feature was off; Linux appearance did not establish Android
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
both themes. The historical V5 native-page test (retired with the duplicate pages)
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
open. Local, untracked capture directories under the client’s `.nsh/` were
`android-v5-1.15/` and `android-v5-1.3/`. Extension implementation resumed
with the API 2 work described in R4.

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

The [Extension-first Architecture](../architecture/extension-first.md) owns
feature ownership and completion criteria. The [current runtime](../architecture/agent-runtime-current.md#app-extensions-and-the-assistant)
and [extension development guide](../../extensions/README.md) own the executable
contracts and authoring workflow. The platform uses host API 3, the shared `naviwealth-sdk` nshm and standard signed `.nshpkg` installers for all executable modules and metadata-only packages.

#### Current implementation (2026-12-07)

API 3 moves complete tab composition into the selected native extension,
including headings, actions, gutters and contribution placement. The shared
native design module owns optical materials, typography and icons; TSX
primitives reuse them directly. The bundled Today, Records, Assets and Review
providers implement the V5 visual language with exact metric presentation,
real backdrop blur, sticky reading surfaces and independent detail routes.
The scoped native meal-photo component renders saved local images without
exposing filesystem paths. The shell retains system navigation and recovery.

The native component architecture uses the pinned NSH engine's app-owned
source resolver to link the exact installed module revision. The seven
semantic provider families, alternate Review provider, subscription
tracking and statement handlers use that same linker.
The host mounts native `Page` and `Contribution` exports for tabs, feature
routes, Today, Review, account/holding, Settings and record details. Local
signals retain independent component state; typed observation/query resources
subscribe to source revisions. Financial aggregation and valuation use Rust
calculations on background workers. The former serialized view protocol,
handler interpreter and separate compiler are retired. General events is a
metadata-only package whose native host surfaces and confirmed event records
remain available.

Named exports now supply scoped facts, Today suggestions, import parsing and
enrichment, receipt hooks, assistant tools, foreground suggestions and
versioned read-only services. The same native capability API provides JSON
preferences with expected-value checking, private-table operations, direct
queries/commands and owner-reviewed model, file and source tasks. Package
review validates metadata without executing native code; only trusted modules
should be installed. The host retains domain validation, explicit confirmation,
receipt/Undo and data provenance. Signed bundled revisions with unchanged
business contracts follow app releases by persisted bundle provenance;
other revisions are owner-reviewed. Schema 59 retires unsigned installers,
recovers signed core defaults and preserves optional extension data for
owner-reviewed reinstallation.

| Area | Implemented design |
|---|---|
| Today | Current-day summaries, separately granted daily timeline, latest dated body evidence, pending drafts, device actions, independent contributions and event shortcuts |
| Records | Paged confirmed timeline and independent pending drafts, search/kind and weights-only filters, daily totals, calendar/empty days, exact record entry, native review/edit/delete and import actions; Garmin exact-day semantic entry |
| Assets | Grouped cash, holdings and debt, exact totals, trend preview, allocation, account/holding detail and history, archived accounts/closed holdings; independent history, valuation maintenance and recorded net-worth snapshot providers |
| Review | Complete calendar-period finance, Body, Events, notes and AI reading chapters, scoped charts/lists, measured associations, native consent/editor actions and independent period contributions |
| Platform | Native components, local reactive state, exact scopes, typed native data/query/command APIs, private tables, foreground metadata events, pair-granted services, consented model/file/source tasks, importers and tools |
| Packaging | Independent manifest and TS module, signed NSH package with manifest asset and exact named-module source, permission/trust review, public root, exact revisions, export, audit and encrypted backup/restore |

The curated extension inventory contains 13 practical packages (six core, seven optional), including independent Garmin health presentation and scoped sync. Generic capability
regressions use test fixtures outside the distribution. The 256 KiB package
limit and existing domain data bounds remain.

#### Store distribution

The owner authorized a smaller default install: embed the four tabs,
valuation maintenance and basic statement import; publish the seven optional packages through the
signed first-party Extension Store. The native management surface separates
installed packages from the catalog, and a missing optional semantic provider
can be installed from its original entry. All approval, grant and rollback
rules remain those of a local signed package. The signed catalog authenticates
each revision’s public root as well as its digest; unsigned optional revisions
require fresh installation after the schema 59 cutover. The owner-managed
repository signing key and public pin have
been provisioned for the independently published catalog and Android builds;
publication and key handling follow the
[release policy](../operations/branch-protection.md#extension-store).

#### NSH module and signed package consolidation (2026-12-08)

The shared SDK is a real NSH module with named exports and a local dependency
lock. All thirteen maintained installers use the standard NSH signed
package encoder and verifier, with exact named-module source and a signed
business manifest instead of a separate portable JSON format. The Store
catalog authenticates the package verification root; external file installs
use an owner-supplied public root. Local assistant proposals use the same
signed package and confirmation lifecycle. Schema 59 retains business
namespaces while retiring unsigned code and unconfirmed incompatible drafts.
The independent Store publication must be paired with the first signed-format
APK release.

Local evidence: 119 extension-crate tests, 44 database/migration tests and
54 extension runtime unit tests passed, along with 82 affected Rust integration
tests spanning signature verification, file import/export, Store, assistant
tools, scoped capabilities and revision lifecycle. Dedicated assistant proposal
tests also passed. The actual NSH mixed flow installed and updated a
signed native page, preserving state and scoped access. The native Store
flow, official NSH package verification, pinned CLI typecheck, package
freshness, strict Clippy and documentation checks passed. Android ARM64
library compilation passed; real Store publication and signed physical-device
upgrade remain release work.

#### Stable resource and chart presentation (2026-12-08)

The SDK now distinguishes exact query results from the retained display of
the same authorized subject; a period or pager edit no longer removes the
current content while a worker runs. Native authority changes detach the
display, and obsolete replies are cancelled or ignored. Asset overview
uses one 366-day series with local exact period slices. Holding, estimated
history, recorded net worth, valuation and Review keep their native plots
mounted and label retained periods correctly. The five core providers and
affected optional signed packages have been regenerated.

Evidence: 35 focused Rust integration checks passed; native plot node
identity and dimensions survive holding price-period/paging, estimate and
snapshot history, valuation-rate currency changes, and Review trend changes.
The NSH mixed Assets test exercised rapid 7/30/90-day, year and year-to-date
switches with exact values and stable chart/metric/selector geometry.
The shared resource fixture passed headless and on Android's native
development host (pending, result, empty, and detach transitions).
Review and default-provider mixed tests, SDK tools, installer freshness,
type checks and strict Clippy passed. The full Android Assets import fixture
stopped at the system picker before entering the chart; physical-device
frame pacing and the complete real-device flow remain unmeasured.

#### Native-only cutover evidence (2026-12-07)

The extension kernel's 114 tests and strict Clippy passed. Native integration
flows exercise component state, published facts and suggestions, explicit
preferences, import hooks, assistant tools, pair grants, private data,
foreground receipts and model/file/source consent. The default-provider mixed TSX test, AI proposal review and event management
previews passed. All 13 installers regenerated and passed the freshness
check. The complete Rust client run covered 64 integration binaries,
the library and doctests; four obsolete fixture expectations were corrected
and passed on focused rerun (569 passing, four ignored in combined evidence).

The arm64 app-owned debug APK installed over the emulator's existing
`.bledev` installation. Today, Records, Assets and Review rendered and
switched successfully. Settings reported 10/10 extensions running; the
manager showed subscriptions and events v2.0.0, Today/Review v2.1.1 and
Assets v4.1.1. This is functional emulator evidence, not signed-release
upgrade or physical-device performance acceptance.

#### Previous delivery evidence

The first native page transition reduced the mixed app development bundle
from about 355 KB to 78 KB by linking the seven page packages separately.
The earlier mixed flows exercised native Review and Assets, exact object and
period navigation, independent compiled-package import, local state and
approved module updates. Desktop and emulator checks are functional evidence,
not physical-device performance measurements.

An Android x86_64 emulator rendered native tabs, Review scroll and independently
installed native components. Live blur was enabled. A sampled interaction had
118 janky frames of 147. At 1280 × 2856 an input-dispatch ANR occurred in
Settings navigation, with an approximately 20-second HWUI draw; a second ANR
occurred after reducing display resolution. The owner's decision remains to
enable all live glass effects for actual device testing. No emulator result
closes the physical-device frame-pacing gate.

Earlier emulator default-provider adoption and recovery checks passed, including
clean installation, selected-provider fallback, and exact dated valuation and
Records navigation. The owner explicitly authorized publishing 0.31.0 after
CI and fixed-key signing checks, deferring physical-device performance and
signed-upgrade acceptance for that release only. The unpublished 0.31.0 tag
failed CI; subsequent 0.31.1/0.31.2 retries found native confirmation/readiness
regressions. The 0.31.3 candidate standardized action and input readiness;
its local run passed 583 client tests (four ignored) and
[main CI](https://github.com/zsh-a/NaviWealth/actions/runs/47676175237) passed
formatting, strict Clippy, Rust tests, extension checks and mixed TSX flows.
That evidence predates the complete native-module cutover.

#### Shared rendering and query performance (2026-12-07)

Native and extension pages use a common live glass viewport; nested in-flow
surfaces no longer sample one another. A real NSH mount-batch regression
checks that twelve nested card/control groups add no backdrop capture, while
independent overlay, sticky date and media effects remain live.
Domain workers share committed immutable finance and health snapshots.
Record, account, holding, valuation and financial Review queries dispatch
expensive work off the UI thread; an SDK resource coalesces obsolete queued
requests and preserves unchanged cached data across navigation. A synthetic
10,000-record query verifies exact page and day totals, and a 2,000-message
transcript fixture verifies that a streaming edit changes only its displayed
message projection. Statement review indexes duplicate evidence rather than
scanning the complete journal per candidate.

The arm64 debug APK upgraded all five exact previously bundled provider
revisions on the existing emulator installation and rendered all four tabs,
Conversation, Settings, Backup, Model and Body pages. The independent Android
native development-host flow with 27 seeded meals passed in light and dark
appearance, including scrolling, calendar/day navigation, Back, the four
providers and extension management. At 1280 × 2856, the
eight-tab-switch workload reported P95 frame cost of 85 ms versus 150 ms
before shared glass sampling. Three repeated Conversation open/return
cycles reported unchanged P95 of 150 ms while process RSS fell from
472 MiB to 413 MiB. These are comparative emulator results; frame deadline
misses remain frequent and the physical-device gate remains open.

#### Local data and resource runtime (2026-12-07)

The next performance increment replaces package-local query caches with the
[shared native runtime](../architecture/data-runtime.md): source-specific
revisions, deduplicated bounded work and results, cancellable consumer tickets
and reusable derived valuation models. SQLite initialization, consistent
read transactions and backup staging execute on workers; confirmed writes
publish only the affected committed slices. Schema 56 normalizes Conversation
storage, with independent composer and receipt updates and lazy transcript
hydration. Media decoders share a bounded native pixel cache, and cold page
trees mount only when first visited. Live glass sampling remains enabled.

The 0.31.10 debug upgrade from 0.31.9 on the existing emulator moved the
database to schema 56, replaced all five exact bundled provider revisions,
rendered the four tabs and preserved the existing unsent Conversation text.
The Android native development-host test passed both themes with 27 seeded
meals, exact-day navigation, all default providers and extension management.
The service-version and private-data regressions verify that an audit cannot
invalidate its own read, and explicit stale-selection checks bypass cached
results. Physical-device frame pacing remains unmeasured.

The 0.31.10 release CI blocked publication on recovery and market-date
regressions. The 0.31.12 candidate uses SQLite's standalone `VACUUM INTO`
for pre-restore safety snapshots and observes both device and trading dates
for quote freshness. The unpublished 0.31.11 tag omitted the refreshed
versioned mixed-app fixture; 0.31.12 includes it.

#### Runtime contention and large-history indexes (2026-12-08)

The shared runtime now reserves query capacity for active interaction and
signals cancellation when the last consumer detaches. Foreground automatic
services share a separate two-slot admission queue. Verified extension metadata
and grouped repository loading reduce work at startup and in Settings. Record
queries reuse revision-bound date/ID indexes; nutrition and measurement evidence
are maintained by affected day. Today and Review project immutable snapshots on
workers and finance Review calculations are independent of wearable progress.
Native tab and ambient field fades share one animation per tab; live glass
remains enabled. The [runtime contract](../architecture/data-runtime.md) defines
these budgets and invalidation boundaries. The 50,000-record fixture checks
exact pagination, range summaries and index reuse; 20,000 meals exercise the
nutrition day index. Finance verifies cancellation without partial historical
valuations. On the Android development host, both themes passed dock drag,
tab and Conversation navigation, scroll clearance and expanded/compact states.
Physical-device latency and frame pacing remain open acceptance items.

#### Compact native visual composition (2026-12-07)

The 0.31.14 candidate returns the Today, Records, Assets and Review providers
to the V5 hierarchy, with compact status and activity rows and dedicated
quotation/history details. The shared native trend component retains an
exact selected date and value through touch release; the allocation chart
supports category and member focus. The bounded portfolio history query now
accepts up to 366 authorized civil dates; the independently granted full
history provider opens the All window. Live glass materials are unchanged.

The Android development host exercised a dated chart with a missing day:
taps and horizontal scrubbing retained the exact values, vertical drags
scrolled the page, and allocation ribbon and node selection changed focus.
The Today device appearance flow passed in both themes with eight meals
totaling 1,720 kcal and verified the last content row clears the dock.
Native desktop previews covered populated four-tab, holding and allocation
screens in light and dark. The 0.31.14 arm64 debug APK upgraded the five
bundled provider revisions on the existing emulator installation, retaining
its pending draft. All five providers were running in the manager. The
physical-device gate remains open.

The 0.31.15 refinement uses one compact row anatomy across the default pages
and native management. Records opens the existing native detail directly and
pins pending drafts with scoped review, confirmed discard and Undo. Portfolio
account and holding details reuse the list projection (purpose, listing and
return); the shared trend keeps exact ISO-currency accessibility labels.
Review uses finance-only currency controls, goal-relative health charts and
the same interactive flow renderer as Allocation. The floating dock samples
scrolling content; end padding keeps the final action reachable. Dense native
dialog faces retain the material treatment without background text ghosting.

Populated light/dark GTK captures exercised the four tabs, holdings,
allocation, review chapters and Settings. The development APK installed over
0.31.14 on the existing emulator and replaced all five bundled providers; the
pending draft remained visible after launch. The final native Android tests
passed chart taps/scrubbing and vertical scrolling, Today light/dark appearance
and end clearance, and default-provider navigation and management in both
themes. Physical-device acceptance remains open.

The 0.31.16 presentation refactor separates contextual native tasks from the
feature navigation stack. Account, holding, exchange-rate, goal and budget
editors open over their invoking feature. Compact, Detail and Editor share
one sheet layout with fixed header/actions, actual keyboard overlap and
native-close lifecycle. Related receipt links restore the exact originating
record and reading position. Records uses the native calendar with scoped
day marks and exact-day selection; the old extension calendar and duplicate
native holding pages are removed. Native management uses the same step,
confirmation and footer conventions.

Regression tests cover contextual task dismissal, linked receipt return,
calendar scope, empty-day selection, pending incoming records, keyboard
geometry and the native management workflows. Populated light/dark GTK
sessions exercised the calendar, goal, balance and price tasks, linked
receipts and extension quick-log controls. The Android development host
passed the default-provider navigation, date selection and management flow
in both themes. The 0.31.16 debug APK upgraded Records to 2.0.7 on the
existing emulator installation; all five core providers were running and
the pending draft remained visible. Physical-device acceptance remains open.
The unpublished 0.31.16 release was blocked by the extension SDK formatter;
0.31.17 corrects the format and refreshes the versioned mixed-app fixture.
Its unpublished release was blocked by the headless Records test, which
attempted to scroll a fully visible page and requested native screenshots.
0.31.18 pins the CLI, Rust SDK, existing module-source engine snapshot and
Android embedding SDK to NSH 0.8.1. The Records test checks actual viewport
clearance and scrolls only when required; visual screenshots remain in the
native-only date test. All thirteen generated extension installers and the
offline Store catalog remain byte-identical; the app fixture uses the new
SDK and app version.

#### Remaining work and dependency gates

1. **Physical-device runtime and release readiness.** Measure app size,
   module-load/startup latency, rendering responsiveness, memory, cancellation
   and native capability resource cost on the physical Android
   device. Exercise simultaneous scoped mounts, whole-page providers,
   tab/Back transitions, picker lifecycle, foreground/resume and failure
   recovery. Record accepted limits, signed-upgrade and data-retention
   evidence before subsequent releases. Keep both themes, small
   phone layouts, large text, reduced motion and on-device interaction in
   acceptance.
2. **Default provider acceptance on the physical device.** The owner-directed
   default adoption and emulator recovery checks are complete. Exercise the
   now-default Today, Records, Assets, Review and independent feature providers
   on the owner’s phone against Product Scope behavior, exact values/provenance,
   missing data, pending records, owner confirmation and Undo. Verify recovery
   and current page/period/object navigation without duplicate native pages.
3. **Remaining reusable capability gaps.** Add sheet routes, reusable
   multi-step layouts, wider scoped domain queries and native command families
   only where an in-scope feature needs them. Keep exact complete totals
   separate from bounded pages and preserve stale-result, grant and
   cancellation guarantees. The bundled statement importer now unifies
   Alipay, WeChat, CMB and generic review with the optional reader path;
   large-export device latency and real Android file picking remain gates.
   Exact-interval health queries and separate Garmin data/status revisions
   remove unrelated snapshot work; physical-device latency remains unmeasured.
   The Settings index is driven by declared enabled extension slots; the
   selected health provider owns synchronization and native credential access.
   Garmin's protocol and sync policy now run in its TypeScript integration
   handler; generic transport, task leases, credentials and source-tagged
   observation writes live in the host. Schema 61 preserves prior observations.
   Disable, uninstall and grant withdrawal pause transport and retain records.
4. **Private data, events and composition.** Extend the unified registry to
   additional General events/import consumers and general structured shared
   records when needed. Evaluate physical-index storage only if device
   measurements warrant larger namespaces. Add business-draft suggestions,
   service sources/composition and bounded source adapters for concrete
   consumers. Preserve receipt binding, atomic schema migration, retained
   kind semantics, exact service grants and dependency isolation; no
   automatic business writes or replay.
5. **Developer experience.** The local CLI now checks, signs, inspects and
   previews independent TypeScript packages in the isolated native NSH desktop
   test host. Watch rebuilds and remounts after source edits. A Garmin package
   copied outside the repository was verified, previewed and edited without
   replacing the official installer. Further authoring ergonomics should follow
   concrete new feature needs.
   Each capability change updates SDK types, capability tests, AI authoring
   descriptions, permissions and integration tests together.

Local next-release candidate verification (0.31.27): the signed statement
handler matches the three native statement corpora row for row, including
candidate accounting and review provenance. Native integration covers import,
legacy pending-draft recovery, duplicate review, grant changes, Undo and
backup/restore. The exact-date Garmin query and separate revision regression,
new assistant context contract, four real installed assistant tools and
signed Store install/replacement passed. The Android development host passed
the default-provider flow in both themes with six bundled packages. The
physical-device gates above remain open.

R4 exits when the
[architecture completion criteria](../architecture/extension-first.md#completion-criteria)
are met.

## Operating Rules

- Product Scope decides features; a new feature needs a daily or weekly
  question and, for a new record type, a removal or written reason.
- Keep domain truth in `navi-finance` / `navi-health`; new user-facing features
  default to extensions under [Extension-first Architecture](../architecture/extension-first.md).
  The native UI owns rendering, confirmation and system/recovery boundaries.
  New crates need a current caller.
- Pin NSH 0.8.1 behind local UI adapters (owner-requested upgrade).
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


## Personal Agent — permanent thread identity (2026-12-08)

Supersedes the 2026-11-28 conversation navigation. Main is the durable default
for ordinary questions, record capture and contextual tasks; owners can
create independent topics explicitly. Local history search and the pending
review directory navigate to the exact original context and message/card.
Bounded provider contexts rotate within a thread instead of forcing new
conversations, including after a destination change. Only the current and
running segments are hydrated; earlier transcripts and native attempts stay
in SQLite and encrypted backups. History retrieval does not authorize actions
or share another topic's transcript. Consent is renewed for the expanded
same-thread history scope. Confirmation, cancellation, retry and restore keep
their existing business and permission boundaries.

See [runtime architecture](../architecture/agent-runtime-current.md) and
[Product Scope](../product/product-scope.md) for detailed contracts.

Verification: the client library suite passed 285 checks (three existing
ignored cases), including migration, ordered segment membership, capacity,
scoped retrieval and atomic encrypted restore. Assistant flow and UI tests
covered pending cards, explicit retries and exact history navigation.
The subsequent cross-page regression passed 129 tests across 19 suites,
including a real loopback model destination change with preserved pending
memory and no transfer of prior native tool-call identity. Strict clippy and
documentation checks passed. GTK visual/interaction checks passed in both
light and dark themes; physical Android performance and signed migration
remain separate acceptance gates.


### Personal Agent — durable tasks and capability composition

The second increment separates submitted tasks, owner turns, execution
attempts and artifact references from provider-context storage. Task IDs
survive clarification and retry; attempt IDs and terminal outcomes remain
distinct. Pending action state is derived from the authoritative proposal,
draft and receipt, with terminal proposal resolution retained even after
bounded conversation outcomes are pruned. Task and artifact relationships
participate in migration, encrypted backup validation and atomic restore.

Ordinary thread scrolling loads bounded earlier display-message pages
across physical context boundaries, with reading-position preservation.
The task directory opens the exact original message or action without
replaying it. Older provider-native history is hydrated only for an explicit
source review.

Extension capabilities use one per-turn registry: existing read handlers,
declared canonical native contexts and opted-in structured model tasks.
The active model supplies validated structured task results without another
provider call, and the host commits a durable artifact and receipt. New
grants remain default-off, including the bundled Today 2.1.9 capability
example. Garmin health, subscription estimates and asset history now supply
owner-granted read-only capabilities. Asset history uses a host-derived
semantic route and closed query parameters; subscription estimates reuse the
page’s deterministic charge detection.

Verification: the app library suite and corrected default-provider policy
regression passed 292 checks (three existing ignored cases); the affected
integration suites passed 87 checks, including stable task identity across
clarification and retry, exact source navigation, reading-position preservation,
extension grant revocation, invalid structured output rejection and typed
artifact persistence. The extension crate passed 116 tests. Strict clippy,
extension packaging and documentation checks passed. GTK light and dark
previews exercised the empty and completed task directory, including exact
source navigation after one actual loopback model request per appearance.
Android physical-device performance and signed upgrade remain separate.
