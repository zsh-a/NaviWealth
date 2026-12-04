# NaviWealth Product Scope (NSH Client)

Status: active product SSOT for the NSH client.

Last reviewed: 2026-11-28.

## Document Contract

Owns what the NSH client is for, which features exist, and which are
deliberately absent. [Personal Local Scope](../architecture/personal-local-scope.md)
records the scope decisions; the [roadmap](../roadmap/roadmap-nsh.md) owns delivery order.
The retired Flutter client's feature inventory is not a parity target.

## Promise

> Record what I spend and eat with almost no effort, see what I own, and
> review each week how things are going.

The primary user is the owner, on one Android phone. There is no onboarding,
account system, product analytics, or demand study. Scope is judged by
whether the owner uses a feature every day or every week.

## Rules For Every Feature

1. It answers a question asked daily or weekly. Otherwise it is not built.
2. Four tabs at most, no nested secondary navigation. Settings is a page
   reached from a corner action, not a tab.
3. One persistent conversation combines text/image recording, general assistance,
   clarifying questions, research and explicitly approved memories. The owner
   authorized this unified entry on 2026-11-28. Record cards stay editable inside
   the conversation; only an explicit Confirm and save writes business data.
   Saving leaves a receipt and does not end the conversation. Model tasks remain
   bounded and cancellable. No named-agent fleet or autonomous background work.
4. Anything derivable is derived, not entered: net worth, positions, monthly
   balance, averages.
5. Adding a new kind of record requires removing one or a written reason.
6. Business data stays on the device. Encrypted backup files go only to a
   location the owner configures, including their own WebDAV folder; there is
   no NaviWealth account, server backup or record sync.

## Tabs

| Tab | Answers | Contents |
|---|---|---|
| Today | What happened today? | Today only (history lives in Records): spending and intake so far, Garmin energy expenditure, body metrics, sleep and Body Battery, today's records, and drafts awaiting confirmation |
| Records | What did I record? | One date-ordered timeline of transactions, meals and body records (weight, body composition and Garmin daily summaries); drafts awaiting confirmation (imports, recognition results) pinned on top |
| Assets | What do I own? | Accounts and balances, holdings with quantity, cost and market value, net worth and its trend |
| Review | How did this week / month go? | Spending by category vs the previous period (optional budget planned), net worth and holdings change, average intake and macros, weight trend, Garmin averages including daily energy expenditure, one line of the owner's own notes |

## Interaction Model

Updated 2026-11-28.

- Four tabs remain: Today, Records, Assets and Review. A single conversation
  bubble beside the dock opens a full-screen conversation. It resumes the last
  selected session, with visible New conversation and Conversations controls.
  Today has no second assistant entry.
- One composer accepts text and up to four images per request. There is no
  chat/record mode selector. An image-only message can prepare a record; missing
  information can produce one to three questions with selectable options and
  free-text answers. Choices, unsent text and attachments persist across Back,
  switching sessions and restart. Nothing is sent merely by opening a session.
- Record proposals appear directly as editable cards. Transactions, meals,
  weight, trades, balance checks, prices and review notes reuse existing domain
  validation. A purchase alone does not imply a meal. Missing money fields stay
  missing; proposed funding accounts require explicit local review. The owner
  can edit fields or select Modify this record and send a correction. Natural
  corrections may target an unambiguous pending card; ambiguity requires a
  question. Saved receipts cannot be silently changed by the model.
- Pending cards do not block conversation or other tasks. Confirm and save
  writes the entire card batch, removes its draft and saves the conversation
  receipt in one transaction. View opens that batch; guarded Undo is available
  during the current app lifetime. Discard removes only that unconfirmed draft.
  Conversation and receipts remain after saving or discarding.
- Android shared photos/text open an unsent conversation draft. Shared Alipay
  CSV, WeChat XLSX and CMB text statements retain their separate import review.
  Opening a share never makes a model request. Manual meal, money and weight
  entry and favorites are secondary actions beneath the composer attachment
  menu and remain usable without a model.
- Tasks run under the app root and can be stopped. Leaving the page preserves
  input and lets an active task finish. Restart marks interrupted work and never
  replays tools; Retry explicitly repeats the latest submitted turn with its
  attachments and revision target. Repeating a record proposal cannot silently
  create a second business write.
- Model-scoped consent names submitted text, images, local account context,
  recalled memories and records read by tools. The unified scope requires renewed
  consent from older assistant versions. Model settings select Anthropic
  Messages, OpenAI Chat Completions or OpenAI Responses. Responses uses local
  history and disables server-side response storage. Unsent typing is local.
- Settings' appearance choice shows the app light or dark; matching the
  device (the default) keeps following it. The change applies as it is made.
- Today shows today. Past days are reached in Records; logging for another
  day changes the date on the review page.
- Today keeps one layout from health-only to finance: the summary card shows
  intake now and spending beside it once the ledger exists.
- No hidden gestures: every action is a visible control, nothing depends on
  a long press. Settings keep each change as it is made; there is no Save.
- Assets leads with net worth, compact totals, an optional segmented asset
  allocation ribbon (shown when two or more asset buckets or currencies exist,
  opening an interactive By type / By currency breakdown of positive convertible
  assets) and a continuous list of cash accounts, open holdings and debts.
  Cost/quantity and normal check dates are details; manual-price dates, cost
  fallback and unchecked status remain visible.
  Manage offers creation and prices and rates. When positions are fully sold,
  it also shows their count and history ordered by latest closing date.
  Asset changes opens the
  dated trend and valuation basis. Opening a change amount carries its actual
  comparison dates into the breakdown. An unused account offers its opening
  balance action until a posting or balance check exists. Closed positions reappear after buying again.
  The single bubble beside the tab bar opens the conversation; its accessible
  name is Conversation / 对话. Account and holding creation stay in Manage.
- Review leads with one sentence of what changed against the period before
  (weight, then intake, then net worth for a ledger-only period). Its
  net-worth change splits into income, spending, investments, opening
  balances, balance corrections and exchange rates, which sum to the change
  exactly; missing rates are named instead of shown as a partial split;
  a month is a calendar whose days open in Records, which has the same
  calendar; a chosen day is shown alone, stepping to neighbouring days.

## Kept Features

### General Assistant

The assistant answers broader questions over multiple turns, remembers facts
the owner explicitly approves, researches public web sources and combines
bounded tool calls to complete a submitted task. This is a new NSH feature,
not a port of the retired Flutter agents or Knowledge/Execution domains.

- The existing model profile supplies the provider, URL, model and key.
  Consent is scoped to that model destination. It covers submitted conversation
  and images, local account context, recalled memories and records requested by
  tools; none is sent merely by opening the conversation.
- Read-only record tools query date-bounded local data. Calculations and exact
  money remain in their owning domain crates. The model receives only tool
  results requested for the current task, not a full database dump.
  Finance and health summaries use complete local periods and the Review
  calculations: income, spending and category changes by currency, net-worth
  attribution, logged-day nutrition averages, weight trends and Garmin
  averages. Comparisons name their dates; missing data, missing FX and cost
  fallback remain explicit. Explanatory lists may be bounded; totals are not
  calculated from a partial record page.
- Memory proposals are visible and unapproved until accepted. Cross-task
  memories record their source conversation when available; deleting a chat
  does not silently delete separately approved memories.
- Structured record proposals become inline cards immediately, without a second
  model call or a separate Review and edit handoff. Missing fields and proposed
  accounts use the ordinary capture editor. The model can revise only linked
  pending cards; stale concurrent edits are rejected. Older structured proposals
  migrate into cards; text-only proposals populate the unsent composer.
  There is no arbitrary SQL, shell access or direct model business write.
- Optional web search uses the owner's Brave Search API key. Search queries
  leave the device for that service; fetched public pages are untrusted source
  material, not instructions. Fetching has URL/network, time and size limits;
  authenticated pages, JavaScript browsing and PDF parsing are not included.
- Conversation history, composer attachments, linked pending record drafts,
  receipts and saved memories stay in SQLite and encrypted backups. Unlinked
  legacy capture drafts remain outside backup scope. Credentials and
  consent settings are not backed up. Restored runs remain interrupted and
  proposals still need confirmation.
- On an explicit new message, a long conversation may summarize earlier
  complete turns using the same configured model while keeping recent turns
  verbatim. The full original history remains saved. The summary stays with
  this conversation, is reused after restart and travels in its encrypted
  backup; it is not an approved cross-task memory or permission to write.
  Summarization shares the current task's time/call budget and Stop action.
  An unsummarizable turn falls back to recent context with a notice; reaching
  the total deadline stops the task. No summary work starts merely by opening
  a chat.
- Execution is foreground, cancellable and bounded. Keeping a conversation
  does not promise unlimited model context or unattended background jobs.

Implementation and provider boundaries are defined in
[Agent Runtime Current Architecture](../architecture/agent-runtime-current.md).

### Ledger (double-entry)

The ledger is double-entry: every transaction is a balanced set of postings,
so balances, spending and net worth are all derived from one journal and
must agree. Statement import is the main way money is recorded; manual entry
and screenshots fill gaps.

- **Accounts** of five types: Assets (cash, debit cards, Alipay and WeChat
  balances), Liabilities (credit cards, Huabei), Expenses and Income (these
  are the categories), and Equity (opening balances, adjustments). Names are
  `type:name` for CNY (`资产:招行储蓄卡`, `支出:餐饮`); foreign accounts
  include currency (`资产/USD:Broker cash`). A default set of expense and
  income accounts ships; the owner's own asset and liability accounts are
  created as statements first mention them or from Assets. The owner can
  enter a dated opening balance (or debt) at creation, or backfill it
  before the first posting. A confirmed zero is distinct from an unknown
  opening balance. Deactivating an account removes it from new entry choices
  and releases its remembered statement payment methods for reassignment.
  Its balance and historical records still contribute to valuations.
  Manage → Inactive accounts provides access to its history and reactivation.
  Personal accounts have six optional purposes. Cash, bank, digital wallet
  and brokerage cash belong to assets. Consumer credit and loans belong to
  liabilities. Explicit account creation selects a purpose once. Older
  accounts and new names proposed by recognition can be classified later.
  Changing purpose within the same side preserves currency, postings, totals
  and statement payment methods. For example, a WeChat payment funded by
  a bank card maps to that card, while a payment from WeChat Balance maps to
  the wallet. Everyday spending lists bank, wallet, cash and consumer credit
  accounts first.
- **Transactions:** a date and time, payee, note, source (statement row,
  manual, screenshot) and two or more postings in native currency minor units
  whose sum is zero separately within each currency. Initial currencies are
  CNY, HKD and USD. Cross-currency transfers record both sent and received
  amounts with currency-specific equity bridge postings. A purchase is `支出:餐饮 +31.50 / 资产:支付宝余额 −31.50`; a
  credit-card purchase posts to `负债:…`; a repayment or top-up moves money
  between own accounts; a refund reverses its purchase.
- **Statement import (primary):** the system file picker opens an Alipay CSV,
  WeChat XLSX or CMB credit-card statement text (PDF is not decoded); the
  `navi-finance` parsers match the statement corpus fixtures exactly.
  Each row's payment method (`余额`, `花呗`, `招商银行储蓄卡(1234)`) maps to an
  asset or liability account, asked once and remembered; its category hint
  and payee map to an expense or income account through remembered rules.
  A review page shows new, possible-duplicate and skipped rows; nothing is
  posted before confirmation. The local review draft survives restart; refunds
  and ambiguous movements require explicit correction. A changed journal is
  reviewed again before committing the batch.
- **Duplicates across sources:** a statement row repeats an earlier one when
  it carries the same provider transaction id, or posts the same amount to
  the same own account within a day (an Alipay purchase paid by credit card
  also appears on the card's statement). Possible duplicates start
  unselected.
- **Balance checks:** the owner states an account's real balance on a date;
  the account summary shows the latest effective date checked. The history
  also shows when a backdated check was recorded.
  A difference is shown and can be posted to `权益:调整` with confirmation.
  Opening balances are postings against `权益:期初`. A confirmed balance entry
  can be revoked from its receipt; its postings and associated observation are
  removed together and restored together by Undo.
- Manual entry is a bottom sheet: amount, expense or income account, the own
  account it came from or went to, or a transfer between two own accounts.
- Existing ordinary transactions expose Delete on the main editor, with a
  confirmation of the saved record and Undo after success. Deletion and Undo
  are atomic, reject changed identities, and update balances and records only
  after commit. Investment entries remain governed by their trade deletion
  flow so cash and holdings stay consistent.
- Short descriptions, receipts or payment screenshots become reviewable
  transaction drafts through the owner's own model account. This capture
  path was brought forward by the owner's 2026-11-14 AI-native direction;
  statement import remains the primary bulk ingestion path.
- Implemented: one optional monthly CNY budget against total expenses (configured
  in Settings and tracked with a calendar-paced progress bar in Monthly Review).
  No per-category budgets.

### Holdings (detail required)

Initial delivery (2026-11-15, owner: keep it simple): holdings appear directly
on Assets. A compact editor accepts a name/code, quantity and unit cost for an
existing position; purchases/sales/dividends also choose a cash account. Date
and fees are optional details. Derived quantities, average cost, gains and
cash balances come from confirmed trades. Prices are dated in each security’s
CNY, HKD or USD trading currency;
unpriced positions are explicitly valued at cost. Trade records are
necessary to answer what is owned and how its cost changes; editable standalone
position totals would conflict with the journal. Capture can draft these same journal entries for explicit confirmation.

The catalog and quote increment is implemented: code/name/pinyin/alias search
uses the catalog downloaded from the rolling GitHub release, checked lazily.
Linking
an existing holding requires confirmation and preserves its identity and trades.
Initial supported markets are mainland China, Hong Kong and US stocks and
ETFs, in CNY, HKD and USD. US listings include American depositary receipts
for ordinary equity. A holding’s currency is immutable; buy, sell and
dividend settlement accounts must match it. The picker lists brokerage cash
first, then bank accounts, then unclassified asset accounts. The trade editor
can create and select a matching account while keeping the draft. Completed
trades retain their settlement history when an account is reclassified. Unit prices and dividend amounts
use separate inputs. Costs and gains remain native amounts.
Tencent quotes update automatically for open linked holdings when the app is active.
The earlier-quote indicator compares dates in the security's market timezone.
Unlinked holdings can be priced by hand. Existing manual prices win on the same or newer day. Failed updates retain the previous dated mark.

The asset overview converts to CNY using the latest rate dated on or before
the valuation date. Missing rates exclude those currencies and visibly label
the result as known value; history never presents a partial series as complete.
HKD/CNY and USD/CNY reference rates update automatically. The rates view shows
the saved value, date, source and automatic retrieval state. A historical gap
opens the pair for its affected dates. Existing manual rates win same-day ties. Schema 14 preserves dated rates in local backups. Other
currencies and crypto remain unsupported. Android TLS and physical-device
checks remain unverified.

The full target is:

- Securities from the existing catalog shipped via GitHub Releases.
- Trades: buy, sell, dividend, fee. Positions, average cost, realized and
  unrealized gain are derived from trades.
- Automatic foreground quotes from one market-data provider;
  FX conversion to the base currency.

### Health

- Meal logging as in the current NSH client: photo recognition with consent,
  editable consumed grams, local catalog nutrition, manual entry. The
  catalog nutrition covers energy and macros plus fibre, sugars, sodium and
  saturated fat; the model's estimate may add these and the owner edits them
  in the food editor. Foods without these values still save; sums show them
  as partial.
- Favorites: a saved meal kept as a favorite (its own copy, photo shared)
  logs again on any day with one tap and Undo; the logged meal is adjusted
  like any other. It
  replaced "log again today", which could only copy a meal still in the
  four-week strip onto today (Rule 5).
- Weight: manual entry plus Garmin body composition when available. A weight
  day may carry an estimated body composition — body fat, muscle and water
  shares with the estimating formula and impedance as provenance (Rule 5
  reason: composition answers the same daily question as weight, how the
  body changes beyond mass). BMI is shown, never stored: computed from the
  weight and the frozen measurement height when available (manual weights use
  the current height in Settings' body profile), which also keeps the birth
  date and sex the estimates need. Completed age is calculated on the local
  measurement day and frozen with the measurement; old entered ages remain
  a labelled fallback until the owner supplies a birth date. The goal weight (Settings) shows the day's
  distance to it in Today's Body metrics overview and as a line in Review's weight chart, which has
  30- and 90-day windows. Weight and body-fat charts expand in place and share the financial charts’ dated readout and inspection gestures. Nothing is estimated from a manually entered
  weight: composition arrives only with a scale measurement. Today calls this
  summary Body metrics: a full-width dated weight with a separate weekly trend,
  body-fat and BMI facts. It joins composition on the kept weight's day;
  missing data is a dash. Muscle, water, goals and original measurement details
  are disclosed in its overview. Garmin summaries retain their own equal-width
  row, stacking at large text. The scale link
  uses a foreground AFU-WL/Welland Bluetooth LE flow. A small TSX entry mounts
  the existing Rust pages and the scale sheet; Kotlin owns Android permissions,
  scanning and GATT through an explicit Host Channel whitelist. Rust owns packet
  validation, profile/time commands, estimation and atomic confirmation. A
  completed draft stays local and can be reopened without reconnecting.
  Opening measurement otherwise attempts the remembered scale once in the
  foreground; closing/backgrounding stops it. Dynamic weight updates live but
  cannot be confirmed before stability. Details may derive BMI and estimated
  fat/fat-free/muscle/water masses from the same measurement; estimates keep
  their model provenance and do not claim numerical parity with vendor scores.
  The owner can choose Segal (the legacy default), experimental Wu 2015, or
  experimental Sun 2003 in Body profile for future sessions. The measurement
  sheet can also recalculate its unsaved draft from the same original grams,
  ADCs and captured profile, without reconnecting or changing that preference.
  A changed draft rotates its confirmation token atomically and resets any
  replacement confirmation. Models outside their supported input range return
  weight only, with an explicit explanation and model-switch recovery; they
  never fall back to another composition formula. Sun independently estimates
  total body water; muscle remains a proportional approximation. Experimental
  models use reference-converted impedance, not a verified device calibration.
  Saved readings keep their model/version and are never recalculated by a
  preference change. Review shows body-fat curves separately by algorithm.
  Same-day
  replacement requires a second confirmation; missing valid impedance offers
  weight only and is explicitly unfinished. A slow composition reading keeps
  listening and offers remeasurement rather than claiming completion. Empty
  impedance packets cannot erase valid composition within the same load cycle;
  moving weight starts fresh evidence. Manual edits, deletion, Undo and backup
  preserve the association
  between weight and its measuring evidence. Host builds, packet fixtures and
  headless flows are verified; real-device measurements and signed in-place
  upgrade acceptance remain open (see the roadmap). This does not change
  Personal Local Scope's no-Keystore decision.
- Garmin daily data through Garmin's official Personal API (self-serve key,
  read-only, own data only): sleep duration and score, HRV with its status,
  resting heart rate, Body Battery high, steps, average stress and total,
  active and resting energy expenditure. Foreground sync runs at most once
  every 30 minutes and merges incoming fields without erasing kept history.
  Longer gaps and historical lookups split into bounded 30-day chunks through a
  single-flight foreground queue with rate-limit backoff and device-local
  closed-range coverage tracking. Review, Records' Body view and the
  day-stepping Garmin sheet pull uncovered history on demand, and Settings
  offers explicit 90-day / 1-year backfill with Stop. Imported days stay
  visible in Records and Review even after disconnecting Garmin. Review
  averages use days with a total. The key's region (garmin.com or garmin.cn)
  is found by trying both.
  The reverse-engineered Garmin Connect client (password + MFA) is not
  ported. Garmin weight is not imported yet (no scale data to verify).

### Data

- A local SQLite database in the app's private storage (Android sandbox and
  file-based encryption; no SQLCipher, see Personal Local Scope).
- Automatic local backups plus manual export/restore of a passphrase-encrypted
  backup file to a location the owner picks; meal photos optional in the export.
  Provider market quotes and daily bars are re-fetchable caches, not records:
  snapshots leave them out, and a restored install rebuilds them from each
  holding's first trade.
- Update checks read the app's own public GitHub releases — read-only, no
  credentials, nothing sent — at most daily on open and on demand from
  Settings. A newer `nsh-v*` release shows its notes and a link to its
  release page; downloading and installing stay the owner's steps.
  An owner-configured WebDAV folder receives daily foreground backups
  (without photos) and manual backup/restore (with meal photos), excluding
  credentials. Without WebDAV, Export backup file hands the same encrypted
  file (photos optional) to the system share sheet, and Restore from file
  recovers a fresh install from a picked file with its passphrase.

## Removed

| Removed | Note |
|---|---|
| Options income, rebalance, FIRE, income strategy, life events, analytics dashboards | Planning tools without a weekly question |
| Runway forecasts, Monthly Close workflow, Financial Inbox detectors | The Records drafts list and Review tab replace them |
| Investment notifications, dividend forecasts, multi-provider market data | One quote provider is enough |
| Recovery score/verdict, health check-ins, trend explorer, HealthKit, Health Connect | Garmin and manual data cover the owner's needs |
| KnowledgeOS (notes, decisions, relations, BCR library) | Whole domain |
| ExecutionOS (plans, actions, progress) | Whole domain |
| The seven Flutter named agents, legacy Memory Runtime, voice | The new local general assistant is a separate NSH implementation; retired agents and their data model are not ported |
| Sync v3, accounts/login, backend dependency | Local backups only |
| Domain opt-in, `DomainPack` registry, command palette, Life signals | Fixed composition of four tabs |
| Web and iOS | Decided 2026-11-13 |
| Flutter client and the Sync v3 backend | Retired 2026-11-15; archive at the `flutter-final` tag |
| Multi-axis portfolio analytics / rebalance targets | Replaced by the concise Instrument asset allocation view (authorized 2026-12-01) covering positive assets by type and currency |
| Broker statement import for trades | Fewer than ten trades a year; holdings stay manual entry |
| One-time Flutter data import | Flutter retires directly after archiving its backup  |

Removed data is not lost: the owner exports the full Flutter backup before
uninstalling, and the retired source stays reachable at the `flutter-final`
tag.

## Records In Scope

Account (assets, liabilities, expenses, income, equity), Transaction with
its postings, Import mapping rule, Balance check, Budget (optional),
Security, Trade, Quote,
Meal (with food snapshots and local photos), Favorite meal, Weight, Estimated body composition (per weight day, from a scale),
Garmin daily summary,
Review note. Balances, spending, positions and net worth are derived and not
stored as truth.


Historical prices remain a secondary Assets task: daily closes and corrections
are inspectable beneath Manage or a holding detail. Charts offer the last
7, 30 or 90 calendar days, the past year and All. All includes every local
observation and is selectable from the first day. Net worth also offers
year to date, measured from the previous December 31 or the first complete
valuation available since then. The change names its actual starting date.
Asset changes distinguishes recalculated history from immutable observations
captured at the shown time. Its chart, gap notices and snapshot list follow
the selected dates. The overview compares today with exactly thirty days ago.
Missing FX stays explicit; neither retroactive snapshots nor closing-net-worth
claims are inferred from an ordinary foreground capture. Historical retrieval
uses the existing public data providers and preserves native currencies. The
automatic backfill covers 30 days. Selecting a longer period requests the
relevant price or FX history for that chart.
