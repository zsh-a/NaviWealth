# NaviWealth Product Scope (NSH Client)

Status: active product SSOT for the NSH client.

Last reviewed: 2026-12-06.

## Document Contract

Owns what the NSH client is for, which features exist, and which are
deliberately absent. [Personal Local Scope](../architecture/personal-local-scope.md)
records the scope decisions; [Extension-first Architecture](../architecture/extension-first.md)
owns the target feature architecture; the [roadmap](../roadmap/roadmap-nsh.md)
owns delivery order.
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
7. New user-facing features use extensions by default, with first-party and
   owner-installed packages using the same SDK. Native code owns the four
   semantic tabs, shared conversation, extension management, recovery,
   confirmation, domain invariants and system capabilities. Bundled feature
   extensions provide the tab content by default; the owner can choose a
   different extension. The shell provides recovery when no provider is
   available. Extensions never write core business data except through
   ordinary confirmation. The owner authorized the
   [extension-first direction](../architecture/extension-first.md) on 2026-12-06.

## Tabs

| Tab | Answers | Contents |
|---|---|---|
| Today | What happened today? | Today only (history lives in Records): spending and intake so far, Garmin energy expenditure, latest dated body metrics, today's sleep and Body Battery, today's records, and drafts awaiting confirmation |
| Records | What did I record? | One date-ordered timeline of transactions, meals and body records (weight, body composition and Garmin daily summaries); drafts awaiting confirmation (imports, recognition results) pinned on top |
| Assets | What do I own? | Accounts and balances, holdings with quantity, cost and market value, net worth and its trend |
| Review | How did this week / month go? | Spending by category vs the previous period (optional budget planned), net worth and holdings change, average intake and macros, weight trend, Garmin averages including daily energy expenditure, one line of the owner's own notes |

Enabled extensions may contribute to a tab or provide its whole content after
an explicit owner selection; the tab set and each tab's question stay fixed.

## Interaction Model

Updated 2026-11-28.

- Four tabs remain: Today, Records, Assets and Review. A single conversation
  bubble beside the dock opens the Personal Agent. Its permanent Main thread is
  the default home for questions, records and contextual tasks. A Threads
  directory lets the owner explicitly create and revisit topical threads,
  search the local transcript, find pending actions, revisit submitted tasks
  and manage saved memories. Earlier display messages load as part of the
  same thread timeline, without opening a new model context.
  Today has no second assistant entry.
- One composer accepts text and up to four images per request. There is no
  chat/record mode selector. An image-only message can prepare a record; missing
  information can produce one to three questions with selectable options and
  free-text answers. Choices, unsent text and attachments persist across Back,
  switching threads, reviewing earlier items and restarting. Nothing is sent merely by opening a session.
- Record proposals appear directly as editable cards. Transactions, meals,
  weight, trades, balance checks, prices and review notes reuse existing domain
  validation. A purchase alone does not imply a meal. Missing money fields stay
  missing; proposed funding accounts require explicit local review. The owner
  can edit fields or select Modify this record and send a correction. Natural
  corrections may target an unambiguous pending card; ambiguity requires a
  question. Saved receipts cannot be silently changed by the model.
- A pending card names what still blocks saving (a missing amount, an
  unreviewed inferred account, an unanswered question) and keeps Confirm and
  save unavailable until it is resolved; a correction shows the previous value
  beside the new one. When asking before sending is on, a sheet lists the
  text, photos, local context and model destination before any request, with
  an explicit option to stop asking for the rest of that conversation. A
  running task shows Stop; stopping writes nothing (2026-12-05).
- Pending cards do not block conversation or other tasks. Confirm and save
  writes the entire card batch, removes its draft and saves the conversation
  receipt in one transaction. View opens that batch; guarded Undo is available
  during the current app lifetime. Discard removes only that unconfirmed draft.
  Conversation and receipts remain after saving or discarding.
- Android shared photos/text open an unsent conversation draft. Shared Alipay
  CSV, WeChat XLSX and CMB text statements retain their separate import review.
  Opening a share never makes a model request. There are no manual entry
  forms (owner decision 2026-12-05): the composer and photos are the way to
  record, and a draft card is the editing surface. Without a model or a
  network, new money arrives only through statement import; existing records
  stay viewable and editable.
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
  The selectable Records provider displays the confirmed date-ordered
  timeline, native complete daily spending per currency, intake and
  measured body records, and independently pinned draft summaries.
  Calendar selection includes empty days; a focused day steps to adjacent
  recorded dates, with All days returning to the selected main page.
  Body can filter to weight-measured days while retaining their Garmin
  summaries. The native Today spending and Review calendar entries target
  the selected Records provider's exact-day workflow when available.
  New entry, statement import and native saved-record actions use their existing
  host workflows. A saved Garmin day opens the optional Garmin feature when
  ready, otherwise a read-only receipt. Explicit sync uses the extension-owned integration task.
- Today keeps one layout from health-only to finance: the summary card shows
  intake now and spending beside it once the ledger exists.
- No hidden gestures: every action is a visible control, nothing depends on
  a long press. Ordinary settings keep each change as it is made, with inline
  validation; invalid input is never applied. Connection credentials (the
  model account, the WebDAV folder and account, the backup passphrase) save
  only through an explicit, validated Save, so a partly typed address or key
  never becomes active (2026-12-05).
- Settings (reorganized 2026-12-05) open as a page that leads with status: one
  summary of the model, the last backup and running extensions, then
  needs-attention items that open the fix directly. Groups follow: You (body
  profile, goals, budget), Connections (AI model, web search, scale), Data
  and privacy (backup, data flows), AI and extensions (asking before sending,
  saved memories, extensions), and General (appearance, updates, about).
  The Extension settings group lists enabled, ready packages declaring the
  Settings slot; selecting one opens its own settings and permissions. It is
  absent when no package contributes settings. Optional integrations, including
  Garmin, have no fixed native row. The daily
  intake goal and the monthly budget can also be changed where they are read:
  Today's goal line and Review's budget line.
- Assets leads with net worth, compact totals, an optional segmented asset
  allocation ribbon (shown when two or more asset buckets or currencies exist,
  opening an interactive By type / By currency breakdown of positive convertible
  assets) and a continuous list of cash accounts, open holdings and debts.
  The ribbon is a gapped capsule bar in one accent tonal ramp with a ranked
  legend (at most four entries; the tail merges into Other; shares add to
  exactly 100.0%). Its breakdown adds a Sankey from type or currency to the
  accounts and holdings behind it; tapping a type highlights its path and a
  member opens its detail. Liabilities are stated beside the total and never
  drawn as a share; there are no targets, deviations or rebalancing
  (2026-12-05).
  Cost/quantity and normal check dates are details; manual-price dates, cost
  fallback and unchecked status remain visible.
  The Assets header's add action asks the AI (an account, a buy, a budget
  change, from one sentence) or imports a statement (2026-12-05, replacing
  Manage); there are no account, holding or trade forms. Trades, sells and
  dividends are spoken, also from a holding's page, and buying a held
  security adds to it at a quantity-weighted cost. Each list group heads
  with its count and total (holdings add unrealized P&L) and ends with quiet
  links that appear only when relevant: inactive accounts under accounts;
  the valuation source (closing date and rates, opening prices and rates)
  and, once positions are fully sold, closed positions with their count and
  history ordered by latest closing date under holdings. Accounts and holdings open full-page details: balance or
  value with its basis, a short trend, primary actions (balance check and
  recording for accounts; trades and prices for holdings), facts and history.
  Single records open the same structure as a sheet. Editing uses a separate
  form that writes only on Save.
  Asset changes opens the
  dated trend and valuation basis. Opening a change amount carries its actual
  comparison dates into the breakdown. An unused account offers its opening
  balance action until a posting or balance check exists. Closed positions reappear after buying again.
  The single bubble beside the tab bar opens the conversation; its accessible
  name is Personal Agent / 个人助理. Account and holding creation start from the
  Assets add action.
- Review is AI-native (owner-authorized 2026-12-05): a period strip (the
  in-progress week, the last complete week, months), key figures, and a
  reading the user generates explicitly with their model after consent
  (period summary figures only, no individual records or photos), stoppable
  and regenerable. The model writes the text and picks highlights but never a
  number: it cites ledger facts, every figure is filled in by the app and
  opens its calculation. Highlights ask a follow-up in the conversation or
  open the object; an ask bar takes questions and 「记一下：…」 keeps a note
  for the period. There is no rule-written fallback: without a model or a
  network the reading area names the cause and the fix. Charts fold into
  Finance, Body and Events. Its
  net-worth change splits into income, spending, investments, opening
  balances, balance corrections and exchange rates, which sum to the change
  exactly; missing rates are named instead of shown as a partial split;
  a month is a calendar whose days open in Records, which has the same
  calendar; a chosen day is shown alone, stepping to neighbouring days.
  The month adds a cash-flow Sankey (authorized 2026-12-05): income sources
  flow into the month and out to spending categories, holding buys and what
  was kept; when spending and buys exceed income, drawing on savings appears
  as a source instead. It uses confirmed records only, excludes transfers,
  and both sides equal the same exact total; the week links to it.
  The selectable Review Overview extension owns period/currency navigation
  and the summary and detail presentation (finance category comparisons,
  monthly cash flow, body trends and marked day calendar, event trends, notes).
  Its explicitly granted native summary query preserves the domain calculations.
  The finance provider renders complete paged categories, monthly budget
  progress and economic/bookkeeping attribution, including holding and record
  details under an explicitly expanded grant. Category and measured-day
  actions open real native records; native budget editing, dated asset trend,
  holding and missing-rate repair retain their exact workflow.
  Body presents 30/90-day native weight trends, algorithm-specific body-fat
  curves, exact goal reference, and observed sleep and energy-expenditure
  averages. The optional Garmin feature owns its detailed recovery metrics,
  date/range selection, coverage and sync actions. Native settings and
  measured-record actions remain available. Events presents all visible
  types and daily trends, paged original records with native detail actions,
  and measured sleep comparisons on days with and without a chosen event log.
  Comparisons disclose insufficient observations and do not imply causation.
  Other enabled providers' Review contributions appear in the extension's
  selected period under their independent grants. Notes presents the complete
  dated original lines, with a date selector and native exact-day editor.
  AI reading presents the typed generation state, fact-filled text,
  cited figures and follow-up questions from the explicitly expanded
  Review grant. Generation requires native model consent, facts open their
  native calculation, and questions open an unsent period-scoped conversation.
  A note prefix confirms the actual note and final date before saving.
  The native Review tab is still the default/recovery provider until
  physical-device acceptance.

## Kept Features

### General Assistant

Owner authorization (2026-12-05): besides record proposals, the assistant
proposes new accounts (name, type, currency, statement day, limit, opening
balance), holding trades (catalog match, quantity, price, fee, settlement
account of the same currency, date) and budget changes. Each is a draft card
corrected by speaking or by chips, written atomically only on Confirm and
save, with a receipt that can be undone. An unknown security or a missing
settlement currency is stated, never guessed. Model-written text never
contains a number the ledger did not supply. Secure fields (model keys,
WebDAV, backup passphrase) remain forms and never pass through the model.

The assistant answers broader questions over multiple turns, remembers facts
the owner explicitly approves, researches public web sources and combines
bounded tool calls to complete a submitted task. This is a new NSH feature,
not a port of the retired Flutter agents or Knowledge/Execution domains.

- The existing model profile supplies the provider, URL, model and key.
  Consent is scoped to that model destination. It covers submitted messages
  and images, bounded earlier messages in the same thread, local account context,
  recalled memories and records requested by tools. Thread history retrieval
  is local and scoped to the current thread; no content is sent merely by
  opening the assistant. Switching models starts a new provider-native context
  in the same thread after destination consent, without replaying old tools.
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
- Logical threads, bounded context segments, full display history, composer
  attachments, linked pending record drafts, receipts and saved memories stay
  in SQLite and encrypted backups. The Main thread cannot be deleted; topical
  threads can. Historical segments remain accessible through the thread
  directory and search, with exact pending action ownership. Unlinked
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

### Extension Platform

Authorized on 2026-12-05 and widened to extension-first on 2026-12-06.
Most user-facing features are to be implemented through extensions, including
bundled features using the same SDK as owner-installed and AI-authored
packages. [Extension-first Architecture](../architecture/extension-first.md)
owns the complete target design. The
[current runtime](../architecture/agent-runtime-current.md#app-extensions-and-the-assistant)
and [SDK](../../extensions/sdk/index.d.ts) define what is executable today;
the [roadmap](../roadmap/roadmap-nsh.md#r4--app-extension-platform) tracks
remaining features and capabilities. Rust domain crates retain the ledger,
holdings, health calculations and validation; native services own device
connectivity, credentials, storage, model transport and backup.

Maintain only extensions that answer a real personal-use need. Synthetic
capability demos and duplicate standalone workflows are not installable
product packages; their generic contracts are tested using test-only fixtures.

- **Boundary (widened by owner decision 2026-12-06).** Extensions contribute
  inside the four tabs at declared points: record kinds (Records timeline and
  filter, Today's list, capture drafts); Today quick logging, cards and
  suggestion cards; Review sections and facts the Review reading may cite;
  sections and actions on record, account and holding details; statement
  importers; enrichment suggestions on drafts and import rows; assistant tools;
  a Settings page; and the extension's own full pages, opened from its
  contributions. They may register a primary page for one semantic tab;
  the canonical first-party provider is the default and the owner chooses
  alternatives or restores it from extension management. Four semantic tabs
  and valuation maintenance are bundled; optional feature providers are
  installed from the Store. Unavailable alternatives resolve the installed
  default provider; missing optional providers offer installation, and
  unavailable core providers open the shell recovery surface. They never add a main tab, alter shell chrome or claim
  another extension's private contribution.
- **Host API.** Extensions use the versioned, grant-checked API rather than
  core internals. The platform uses host API 3 and signed NSH packages for native
  pages, scoped contributions and named non-visual handlers. A metadata-only
  package can supply host-owned event kinds without code. Native components
  use reactive scoped observations, typed queries and commands, private JSON
  preferences and declared typed private tables. Current domain queries cover
  exact CNY spending, paged current portfolio valuation, separately granted
  dated portfolio estimates, scoped health series, and a separately granted
  paged cross-domain Records timeline (including pending draft metadata),
  declared selected-period Review summaries and native Review workflows, open
  native account or holding details, asset maintenance and declared same-package pages, and
  prepare ordinary record review batches of declared kinds. Native record actions
  open current saved details, editors, guarded delete confirmation or draft
  review; they do not commit on execution. A `read-records` event-kind grant
  explicitly includes visible native timeline events; pair-granted publication
  and direct shared-kind APIs remain separately authorized. The target platform
  also permits broader domain queries and draft commands and additional
  allowlisted data sources. The first read-only source task is public
  search through the existing configured Brave connection: separate
  default-off grant, per-call query/destination review, bounded unverified
  leads and no raw network or credentials. Declared typed model tasks
  require a separate default-off grant and native per-call review of the
  exact data, prompt and destination. Checked results return only to views
  and transient state and are saved as local conversation receipts; any
  later record proposal follows ordinary review. Declared generic file tasks
  use a separate default-off grant, native review and owner-picked bounded
  UTF-8 text. The result updates only views and transient state; no path,
  persistent handle or automatic file import is exposed. Private table changes are
  owner-initiated atomic batches; schema upgrades preserve retained data and
  are committed with reviewed package updates. Incompatible downgrades fail.
  Explicitly granted foreground event subscriptions receive activity metadata
  and may propose native-reviewed changes to their own typed data; neither
  background execution nor automatic business writes is permitted.
  Versioned read-only service calls require exact provider publication and
  reader/provider pair grants; service handlers receive typed parameters and
  optionally a declared private-table projection, not raw host storage.
- **Contribution types.** Importers parse a file the owner picked into the
  existing statement review, labelled with the parsing extension. Fact
  providers publish named facts with provenance; the Review reading and the
  assistant may cite them, the model still never writing a number. Enrichers
  propose categories, merchants or kinds as suggestion chips. Suggestion cards
  appear on Today and are dismissible. Detail sections add views to record,
  account and holding pages. Hooks only suggest, or change the extension's own
  data after the owner confirms.
- **Composition.** An extension may read another extension's published facts
  and record kinds or call exact declared read-only services after the owner
  grants that pair; the grant is listed on both extensions' pages and can be
  revoked. Raw private storage is never shared.
  Dependencies are declared; when a provider is disabled or revokes
  publishing, dependent contributions disappear without failing their
  extension.
- **Views and controls.** Pages and contributions are native NSH TypeScript
  components with reactive state, reusable native UI and direct capability
  calls. Controls can update private preferences or transient state. Core
  data changes only through native domain validation, drafts and confirmation.
- **Package.** A manifest (identity, version, permissions, contributions) and
  independently compiled NSH ES module if executable. The same installed
  module exports pages, contributions and named operation functions.
  Native binary plugins and a device shell are not part of the package model.
- **Permissions.** Each capability is granted per extension and can be revoked:
  namespaced storage; scoped, date-bounded local reads; drafts that pass
  existing domain validation and the ordinary Confirm and save; and files
  only when the owner picks them. Model tasks require the configured profile
  and explicit per-call consent. Source tasks use declared allowlisted native
  adapters (currently public search), explicit consent and bounded foreground
  execution; extensions cannot choose arbitrary network destinations.
  The native service API permits only the declared foreground workflows and
  authorized reads; core writes use confirmed domain operations. Native TSX
  modules share the app runtime and are installed only as owner-trusted code,
  not isolated processes. Native services retain bounded data, task and draft
  contracts; these do not constitute an arbitrary-code sandbox.
- **AI-native.** In the conversation the assistant can draft an extension
  package as a proposal showing its mounts, the permissions it uses, the data it
  requests through native capabilities, and its manifest and code.
  Installing requires a separate permission confirmation; the model cannot
  install, enable, grant, update or choose a primary tab provider. Revisions
  keep versions with rollback.
  Enabled extensions may contribute assistant tools within their grants.
  Counts and correlations are calculated by scripts or the host; the model
  only explains them.
- **Lifecycle.** Packages come from the signed first-party Store, a picked file or an assistant draft and are
  reviewed before execution. Updates show added permissions before applying.
  Disabling keeps data; uninstalling keeps or deletes it, with export first.
  Native modules receive metadata review and explicit trust consent before
  their code is imported; a module-load or render error has its own recovery
  surface. Incompatible old packages cannot execute; exact previously shipped
  core revisions have a controlled local upgrade path, and optional packages
  can be replaced through a reviewed Store or file installation. Each extension's page
  shows the applicable checks, declared access and published facts and who may
  read them. Business operations and permission changes leave audit entries. Packages,
  grants and extension data enter encrypted backups; extension credentials stay
  in app-private storage and are not backed up. The Store has no account, third-party submissions or sync.
- **Distribution.** A new installation includes the four primary page
  providers, valuation maintenance and basic statement import. The curated Store offers six optional
  first-party packages: general events, subscriptions, recorded net worth,
  asset history, CCB importer and Garmin health. Spending is covered by the core Review;
  coffee and supplement check-ins can be recorded as general events.
  Installation and updates remain manual, with dependency and permission
  review. Delisting does not uninstall packages or delete existing data.
- **General events (optional first-party extension).** This is the written reason for
  a new kind of record under rule 5. The owner records occurrences that
  existing records do not cover (coffee, supplements, symptoms, haircuts) to
  answer weekly questions of recall ("when did I last…"), frequency ("how many
  this week") and co-occurrence with existing health and spending data. Kinds
  are owner-defined with at most a few typed fields: occurrence, quantity with
  unit, 1–5 scale or duration. Quick logging is one tap with Undo; events join
  the Records timeline with an Events filter. Review shows counts against the
  previous period and co-occurrence observations only with at least two samples
  on each side, worded as observations, not causes. There are no free-form
  fields, tags, relations, reminders or streaks. This keeps events distinct from
  the removed life-event planning tools, Life signals, health check-ins and
  KnowledgeOS notes.

### Ledger (double-entry)

The ledger is double-entry: every transaction is a balanced set of postings,
so balances, spending and net worth are all derived from one journal and
must agree. Statement import is the main way money is recorded; the
conversation and photos fill gaps.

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
  The Inactive accounts link under the Assets accounts list provides its
  history and reactivation.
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
- **Statement import (primary):** the bundled statement importer handles Alipay
  CSV, WeChat XLSX, CMB credit-card text and generic recognized tables (PDF
  is not decoded). Automatic detection, including Android shares, and explicit
  source selection use the same offline bundled extension. Optional installed
  readers appear only with the owner's file-import grant and run on the selected
  file. The native picker decodes bounded text; the module receives the display
  name and text, never a path, model request or ledger write capability.
  The validated report keeps stable source identity, parser name and version
  in the local draft. Revocation, update, uninstall, restart and backup restore
  do not run that reader again.
  Each row's payment method (`余额`, `花呗`, `招商银行储蓄卡(1234)`) maps to an
  asset or liability account, asked once and remembered; its category hint
  and payee map to an expense or income account through remembered rules.
  A review page filters all, pending, duplicate and skipped rows, shows the
  existing records behind a possible duplicate, and keeps exact selected
  spending (net of refunds) and income per native currency in its footer.
  Transfers count neither as spending nor income. The confirmation names
  affected accounts and selections outside the active filter. Nothing is
  posted or remembered before confirmation; the local review draft survives
  restart. Refunds and ambiguous movements require explicit correction; a
  transfer requires both own accounts. A changed journal is reviewed again
  before committing the batch. The committed receipt can undo the entire batch
  while its exact rows are unchanged; it leaves later records, mappings and
  accounts intact.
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
- Single transactions come from the conversation as draft cards (amount,
  expense or income account, the own account it came from or went to, or a
  transfer between two own accounts); there is no separate entry form.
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
  in Review and tracked with a calendar-paced progress bar in Monthly Review).
  No per-category budgets.

### Holdings (detail required)

Initial delivery (2026-11-15, owner: keep it simple): holdings appear directly
on Assets. Conversation proposals carry a name/code, quantity and unit cost for
an existing position; purchases/sales/dividends also choose a cash account. A
saved trade opens its receipt and explicit edit form. Date and fees are optional
details. Derived quantities, average cost, gains and
cash balances come from confirmed trades. Prices are dated in each security’s
CNY, HKD or USD trading currency;
unpriced positions are explicitly valued at cost. Trade records are
necessary to answer what is owned and how its cost changes; editable standalone
position totals would conflict with the journal. Conversation cards draft these journal entries for explicit confirmation.

The catalog and quote increment is implemented: code/name/pinyin/alias search
uses the catalog downloaded from the rolling GitHub release, checked lazily.
Linking
an existing holding requires confirmation and preserves its identity and trades.
Initial supported markets are mainland China, Hong Kong and US stocks and
ETFs, in CNY, HKD and USD. US listings include American depositary receipts
for ordinary equity. A holding’s currency is immutable; buy, sell and
dividend settlement accounts must match it. The picker lists brokerage cash
first, then bank accounts, then unclassified asset accounts. The trade editor selects an existing matching account; new accounts enter
through reviewed conversation proposals. Completed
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

- Meal logging through conversation text or photos with consent, followed by
  an editable draft; saved food details remain editable. The
  catalog nutrition covers energy and macros plus fibre, sugars, sodium and
  saturated fat; the model's estimate may add these and the owner edits them
  in the food editor. Foods without these values still save; sums show them
  as partial.
- Favorites: a saved meal kept as a favorite (its own copy, photo shared)
  logs again on any day with one tap and Undo; the logged meal is adjusted
  like any other. It
  replaced "log again today", which could only copy a meal still in the
  four-week strip onto today (Rule 5).
- Weight: conversation drafts or a confirmed scale measurement; existing
  weight records remain editable. A weight
  day may carry an estimated body composition — body fat, muscle and water
  shares with the estimating formula and impedance as provenance (Rule 5
  reason: composition answers the same daily question as weight, how the
  body changes beyond mass). BMI is shown, never stored: computed from the
  weight and the frozen measurement height when available (weight-only records use
  the current height in Settings' body profile), which also keeps the birth
  date and sex the estimates need. Completed age is calculated on the local
  measurement day and frozen with the measurement; old entered ages remain
  a labelled fallback until the owner supplies a birth date. The goal weight (Settings) shows the day's
  distance to it in Today's Body metrics overview and as a line in Review's weight chart, which has
  30- and 90-day windows. Weight and body-fat charts expand in place and share the financial charts’ dated readout and inspection gestures. Nothing is estimated from a weight-only
  record: composition arrives only with a scale measurement. Today calls this
  summary Body metrics: a full-width dated weight with a separate weekly trend,
  body-fat and BMI facts. It joins composition on the kept weight's day;
  missing data is a dash. Muscle, water, goals and original measurement details
  are disclosed in its overview. Garmin-specific measurements appear in the optional
  extension; the core glance keeps sleep and total energy expenditure. The scale link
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
  active and resting energy expenditure. Garmin Health owns API requests,
  region discovery, response parsing, date windows, backfill and retry policy
  in TypeScript. The generic integration host grants declared HTTPS origins,
  keeps credentials private and commits checked source-tagged health observations.
  Foreground sync runs at most once every 30 minutes; longer gaps split into
  bounded 30-day chunks, with rate-limit backoff and device-local coverage.
  The dashboard and dated detail offer explicit sync, 90-day / 1-year backfill
  and Stop. Reading or changing periods never starts network transport.
  Independent run-integration and write-health-observations grants are required
  for automatic observation collection; disable, uninstall or withdrawal
  stops transport and discards late results. Imported days remain visible in
  Records and Review, including after disconnecting or uninstalling the source.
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
| Recovery score/verdict, health check-ins, generic health trend explorer, HealthKit, Health Connect | Garmin and manual data cover the owner's needs |
| KnowledgeOS (notes, decisions, relations, BCR library) | Whole domain |
| ExecutionOS (plans, actions, progress) | Whole domain |
| The seven Flutter named agents, legacy Memory Runtime, voice | The new local general assistant is a separate NSH implementation; retired agents and their data model are not ported |
| Sync v3, accounts/login, backend dependency | Local backups only |
| Domain opt-in, `DomainPack` registry, command palette, Life signals | Four fixed semantic tabs. The [Extension Platform](#extension-platform) replaces the registry idea with native contributions and owner-selected page providers; it does not restore domain opt-in, the command palette or Life signals |
| Web and iOS | Decided 2026-11-13 |
| Flutter client and the Sync v3 backend | Retired 2026-11-15; archive at the `flutter-final` tag |
| Multi-axis portfolio analytics / rebalance targets | Replaced by the concise Instrument asset allocation view (authorized 2026-12-01) covering positive assets by type and currency |
| Broker statement import for trades | Fewer than ten trades a year; trades are spoken and become AI trade proposals |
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

Extension-owned records (authorized 2026-12-05): installed extension packages,
their permission grants and audit entries; each extension's namespaced data;
and the event kinds and events of the first-party General events extension.
They are not business truth for the ledger or health domains and change core
records only through confirmed drafts.


Historical prices remain a secondary Assets task: daily closes and corrections
are inspectable beneath Prices and rates or a holding detail. Charts offer the last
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
