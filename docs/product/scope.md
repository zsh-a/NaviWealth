# Product scope

> Record what I spend and eat with almost no effort, see what I own, and review each week how things are going.

The primary user is the owner, on one Android phone. There is no onboarding, account system, product analytics or demand study. Scope is judged by whether the owner uses a feature every day or every week.

See [open acceptance gates](roadmap.md), [data policy](../architecture/local-first.md) and [architecture](../architecture/overview.md). The retired Flutter client (`flutter-final`) is not a parity target.

## Rules For Every Feature

1. **Daily or weekly question.** If a feature does not answer a daily or weekly question, it is not built.
2. **Four fixed tabs, no nested secondary tabs.** Settings is a page reached from a corner action, not a tab.
3. **One Personal Agent entry.** A permanent Main conversation and optional topics support text/image recording, general assistance, clarifying questions, research and explicitly approved memories. Record cards stay editable inline. New drafts and selected expense category changes require explicit confirmation and leave durable receipts. Guarded Undo is available during the same app session. Runs stay bounded and cancellable; no named-agent fleet or background daemon.
4. **Derive everything derivable.** Net worth, positions, monthly balance and averages are computed from truth, never manually maintained as truth.
5. **Record discipline.** Adding a new kind of record requires removing one or a written reason.
6. **Device-local storage.** The authoritative records live in SQLite on the phone. Device backups are passphrase-encrypted. Network features and explicit exports follow the [data policy](../architecture/local-first.md#what-can-leave-the-phone).
7. **Extension-first by default.** New user-facing features are authored as independent signed TypeScript extensions using the shared SDK. The native shell owns the four fixed tabs, Personal Agent, Settings, extension management, confirmation, domain truth and recovery.

## Tabs

### Today — What happened today?

Show pending drafts first. On first use, offer model setup and direct file import without a model. Use the dock pencil for text and the photo action in the Today header for images. History lives in Records.

- Pair spending and intake with counts and daily pace. Expand the allowance for the monthly limit and remaining days, or the intake figure for nutrition details.
- Show the latest dated weight and body metrics, Garmin energy and sleep when available, and extension quick-log or suggestion cards.
- Link the full-day count to all of today's records. Offer up to three recent entries for correction, omitting a weigh-in already shown above.

### Records — What did I record?

Pin pending drafts independently of the continuous timeline of transactions, meals, body records (weight, composition and Garmin summaries) and extension events. Keep kind filters above dated sections. Use the header calendar to open any date, including empty days. Search also holds period and body filters: weight records, Garmin records, or all body records on days with a weigh-in. The day view steps through recorded dates and supports adding an entry for the selected day.

### Assets — What do I own?

Show net worth, with separate asset and debt totals when there is debt. Use Review calculations for today's change since yesterday. Name a single source directly; expand a change with multiple sources to see market moves, income/spending and other effects. Two complete valuations unlock a 30-day preview. Open Net worth history for other ranges. When inspecting a past date, the same link opens full history at that date.

Show separately dated balances, a positive-asset breakdown with a ribbon for multiple groups, cash accounts, open holdings (quantity, cost, market value and P&L), debts and links to inactive accounts, valuation source and closed positions.

### Review — How did this week or month go?

Use one period header with dates, previous/next and a week/month switch. On a one-day period, link straight to the day’s records. Longer periods switch one chart between daily spending, intake and weight. The selected day links to details and records. Show net-worth change, metric details, comparisons, coverage and exact period highlights. Distinguish missing observations from measured zero.

Follow with an optional model reading, spending against the previous period and optional monthly budget, monthly cash-flow Sankey, exact net-worth attribution, intake, weight, body fat and Garmin trends, events and dated personal notes.

The four bundled first-party extensions (`today-overview`, `records-overview`, `asset-overview`, `review-overview`) provide tab content by default. Owners may select an installed alternative in extension management; unavailable providers route to native recovery without keeping duplicate native business pages.

## Interaction Model

- **Personal Agent & Threads:** A single capture button beside the dock opens the Personal Agent with the composer focused (Today's header also offers direct photo entry). **Main** is permanent; the **Threads** directory manages explicit topical threads, local transcript search, submitted tasks, pending actions and saved memories. Earlier messages page smoothly across context boundaries.
- **Capture:** Use the composer (up to four photos, including Android shares) for conversational entry. Statement imports, payment review, dedicated controls and device integrations also work independently of a model. Missing details produce 1–3 structured questions with tap-first options; record proposals render as inline editable cards naming every blocker before **Confirm and save** unlocks. Saved records remain viewable and editable in dedicated detail/edit sheets with explicit Save and guarded Undo.
- **Conversation controls:** Tap the title or swipe from the left edge to switch threads. Use `/` for starter prompts and `@` for references. Long-press a message for actions or the Send button during a reply for [delivery options](../architecture/agent/runtime.md#execution-and-cancellation). An unsent draft survives a trip to model setup.
- **Settings changes:** Ordinary settings apply immediately with inline validation; credentials (model account, web search, WebDAV, backup passphrase, integration secrets) save only via explicit validated Save.
- **Status-first Settings:** Leads with failures or permissions that need attention. Optional setup and backup reminders stay by their controls. Sections: **Records & goals** (receipt capture, body profile, goals, monthly budget), **Personal Agent** (model, web search, memories and send confirmation), **Extensions & devices** (management and ready Settings-slot providers) and **General** (appearance, backup, diagnostics, version and updates). Simple edits use a sheet; privacy disclosures live beside relevant controls.
- **AI-native Review:** The owner explicitly triggers a consented reading using period summary figures only (never raw records or photos). The model writes prose and selects highlights but never emits a number—every figure is filled by the host from domain facts and links to its calculation. There is no rule-written fallback; missing model/network states name the cause and fix.

## Supported workflows

### Personal Agent (General Assistant)

- Uses one explicitly selected default from the owner's saved LLM profiles (Anthropic Messages, OpenAI Chat Completions or stateless OpenAI Responses). Profiles have independent credentials and destination-scoped consent; switch from Settings or the assistant header without moving threads or automatically sending a request.
- Proposes transactions, meals, weights, trades, balance checks, security prices, review notes, new accounts and budget changes as editable inline cards; supports targeted revisions and atomic batch confirmation/Undo.
- Answers multi-turn questions using bounded read-only local record tools, complete-period finance/health summaries, owner-approved cross-task memories, optional Brave Search / public-page fetch (untrusted evidence, no JS/login/PDF) and owner-granted extension capabilities.
- Shows removable page context before sending. **Analysis & plans** compares spending, energy intake, protein, weight, activity and sleep on this phone. It preserves filters across follow-ups and can explain net spending changes by frequency, average payment and refunds. Owners can model a reduction in purchases without editing records. The app checks source records before showing details. Review steps can focus on an earlier top category or merchant, or depend on a change from the previous period. Owners can reuse a routine from another thread without copying messages or results.
- Offers editable, read-only model skills in **Plans**. Owners can preview a suggested skill and explicitly save it for reuse in the thread. Opening a skill fills a draft; only Send invokes the model. Its tool scope is retained on retry.
- **Today** shows at most one local insight at a time. Expand it to inspect the evidence, prioritize a topic, pause it for seven days or hide it. **Analysis & plans** shows enabled findings, personal baselines, goals and a global off switch. These observations require no model call.
- Flags possible duplicate money drafts and proposes category changes to saved expenses. The owner selects and confirms the exact changes and can undo the batch while every affected record still matches.
- Finds approved memories by keyword and related meaning on the phone. The conversation shows which memories a lookup returned to the configured model. Before sending, owners can inspect and remove suggested memories and explicitly include relevant local findings or baselines. Removing a suggested memory disables additional lookup for that turn. Owners can confirm default spending exclusions and reply style, label preferences, pause retrieval and suggestions, restrict memories to a thread or set a seven-day lifetime. A similar suggestion offers a choice between updating the original and saving separately. Owners can review possible overlaps among saved memories and explicitly delete expired items. Version history lets them check what applied on a given day, distinguish a new preference from a correction, and restore an earlier version. Revoking stops recall; deleting forgets every saved version.
- Drafts inert extension packages for explicit owner review; never installs, enables, grants or selects providers autonomously.
- Persists threads, context segments, source-bound summaries, linked drafts, receipts and approved memories in SQLite and encrypted backups (excluding credentials). Restart/restore never replays tools.

See [Personal Agent Architecture](../architecture/agent/overview.md) for runtime contracts.

### Extension Platform

- **Distribution:** The four tabs, valuation maintenance and basic statement import update with the APK. New or expanded access stays off until granted. Disabled extensions stay disabled, and upgrades respect uninstalls and rollbacks. [Optional Store packages](../../extensions/README.md#optional-store-packages) update separately.
- **Capabilities & trust:** Packages declare slots (`extension-page`, `page_tab`, `today-cards`, `review-sections`, `account-details`, `holding-details`, `record-details`, `settings`), semantic entry points, typed queries/commands, preferences, versioned private tables, foreground event observers, read-only cross-package services (with explicit pair grants), importers/enrichers, assistant capabilities, consent-mediated model/file/source tasks, declared-origin HTTPS integrations and generic BLE profiles. Modules run as trusted code in the shared NSH runtime; review never executes code, grants are revocable, disabling retains data, and updates/rollbacks protect persisted schemas.
- **General events (written reason under Rule 5):** Optional `events` extension lets the owner log recurring occurrences not covered by finance or health (coffee, supplements, symptoms, haircuts) with minimal typed fields (occurrence, quantity+unit, 1–5 scale, duration) to answer weekly recall, frequency and observational sleep co-occurrence (≥ 2 days per side, never causal claims). No tags, relations, streaks or free-form schemas.

See [Extension Platform Architecture](../architecture/extension-platform.md) for layer boundaries and contracts.

### Ledger (Double-Entry)

- **Accounts:** Five accounting types (Assets, Liabilities, Expenses, Income, Equity) in CNY, HKD and USD (`type:name` for CNY; `type/CCY:name` for foreign currencies), plus six optional personal purposes (cash, bank, digital wallet, brokerage cash, consumer credit, loan). Supports dated opening balances (distinguishing confirmed zero from unknown), backfill before first posting, renaming and deactivation (retaining historical balances/valuation).
- **Transactions:** Balanced multi-currency postings in exact minor units (zero sum per currency; cross-currency transfers bridge via equity). Ordinary transactions support explicit editing and guarded atomic deletion/Undo.
- **Statement import (primary bulk entry):** Choosing a file detects the source by default. Manual readers are available on demand and expand after a failed attempt. Bundled `statement-importers` parses Alipay CSV, WeChat XLSX/CSV, CMB credit-card text and generic tables offline; optional readers (such as `ccb-import`) plug into the exact same review flow. Explicitly shared single-payment text, a complete receipt recognized locally from a single owner-shared image, opt-in local Android Accessibility capture from WeChat Pay / Alipay, supported completed payment/automatic-deduction notifications and supported bank purchase SMS enter the same durable pending queue, independently of an active file review. Notification and SMS capture default off, accept only supported CNY purchase alerts and never read history. A separate [auto-record setting](../architecture/android/capture.md#auto-record-known-payments) can save new Android captures with exact confirmed account and merchant-category rules and no duplicate or conflict. Today offers batch review of remaining receipts; incomplete or ambiguous shared receipt content stays in the unsent Personal Agent composer. Review remembers payment-method and category mappings, flags exact/possible cross-source duplicates, consumes confirmed matching receipt identities, requires explicit classification for refunds/transfers, persists across restart and offers atomic batch Undo.
- **Balance checks & budget:** Reconcile real account balances on any date against `权益:调整` (revokable with Undo) without distorting income/spending. One optional monthly CNY total-expense budget with calendar-paced progress in Monthly Review (no per-category budgets).

### Holdings

- **Scope:** Mainland China, Hong Kong and US stocks/ETFs (including US ADRs) in CNY, HKD and USD, living inline on Assets. Immutable holding currency with matching-currency settlement accounts.
- **Trades & derived truth:** Conversation drafts existing openings, buys, sells, dividends and fees; quantities, moving-average cost, realized/unrealized P&L and cash balances derive strictly from confirmed trades. Saved trades support editing and guarded deletion (rejecting oversells).
- **Catalog, quotes & FX:** Offline securities search (code/name/pinyin/alias) backed by the rolling GitHub Release catalog. Tencent supplies foreground quotes; Frankfurter ECB supplies HKD/CNY and USD/CNY reference rates. Same-day manual prices/rates always take precedence; unpriced holdings explicitly value at cost; missing FX excludes affected currencies rather than fabricating totals.
- **Price history:** Open the same chart from a holding or a security in Prices & Rates. The line uses effective dated unit prices (including manual overrides), never historical position values. Choose a line range from one week through all history, or view daily, weekly and monthly candles independently of that range. Candles use only recorded, unadjusted OHLC bars; a manual mark does not rewrite a market bar. The app remembers the chart mode. Inspect a date, step between observations, tap a high or low, pinch to zoom, or swipe across a longer series. Fetch additional history explicitly for a linked listing. Open a day’s revisions from the chart. Valuation records below the chart lists the security’s recorded closes and changes; the same link under Prices & Rates covers all securities and rates. Use Back to return to the chart or list.
- **History & allocation:** Positive convertible asset allocation by type and currency (exact 100.0% shares, liabilities outside the denominator). A selected group opens its members directly, with CNY values first and original foreign amounts underneath. Offer a Sankey only on request for a multi-member group alongside other groups. Inside `asset-overview`, the unified **Net Worth History** view switches cleanly between recalculated estimated history (with 7D / 30D / 90D / YTD / 1Y / All periods, FX gaps and change attribution) and immutable captured snapshots. With a single saved snapshot, show its value and any missing currencies directly. The `valuation-maintenance` provider manages rates, daily closes and audit history.

### Health

- **Meals & favorites:** Multimodal conversation logging produces editable food drafts (energy, macros, optional fibre/sugars/sodium/saturated fat; partial totals stay explicit). Favorite meals log in one tap with Undo.
- **Weight & body composition:** Logged via conversation or the optional **AFU-WL Scale** Store extension. Composition (body fat, muscle, water) attaches only to scale measurements with frozen age/height/sex provenance and explicit algorithm selection (**Segal** legacy default, experimental **Wu 2015** and **Sun 2003**); unsaved drafts can recalculate across algorithms without reconnecting; BMI and mass breakdowns derive for display only; Review plots body-fat curves separately per algorithm.
- **Wearable observations (Garmin Health):** Optional **Garmin Health** Store extension fetches read-only daily summaries via Garmin's official Personal API (sleep, HRV, resting HR, Body Battery, steps, stress, total/active/resting energy) using generic host-isolated credentials and source-tagged storage. Historical observations remain visible even if the extension is disconnected or uninstalled. Garmin scale weight and the reverse-engineered Connect client are out of scope.

### Data, Backups & Updates

- **Local SQLite:** Plain SQLite in app-private storage (no SQLCipher/Keystore). Re-fetchable caches (public catalog, provider quotes/bars) stay outside backups.
- **Encrypted backups (`NWBK`):** Argon2id + XChaCha20-Poly1305 passphrase-encrypted bundles covering finance, health, assistant threads/memories/linked drafts, signed extensions and extension data (never credentials). Supports daily foreground WebDAV backups (without photos), manual WebDAV backups (with photos) and local file export/import via system share sheet/picker. Restore uses a staged dry-run preview, explicit acknowledgement, local safety copy and atomic replacement.
- **Update checks:** Read-only check against public GitHub Releases (`latest.json`, at most daily and on demand); downloading/installing remains manual.

## Removed (Out of Scope)

| Removed | Reason / Replacement |
|---|---|
| Options income, rebalance, FIRE, income strategy, life events, analytics dashboards | Planning tools without a weekly question |
| Runway forecasts, Monthly Close workflow, Financial Inbox detectors | Replaced by Records pending drafts and Review |
| Investment notifications, dividend forecasts, multi-provider market data | Single quote provider is sufficient |
| Recovery verdicts, health check-ins, generic health trend explorer, HealthKit / Health Connect | Garmin Personal API + manual/scale logs suffice |
| KnowledgeOS & ExecutionOS | Whole domains retired |
| Seven Flutter named agents, legacy Memory Runtime, voice | Replaced by single local Personal Agent |
| Sync v3, accounts/login, backend dependency | Local-only with encrypted backups |
| Domain opt-in, `DomainPack` registry, command palette, Life signals | Replaced by four fixed tabs + Extension Platform |
| Multi-axis portfolio analytics / rebalance targets | Replaced by concise positive-asset allocation view |
| Broker statement import for trades | Low frequency; conversational trade proposals suffice |
| One-time Flutter data import | Flutter retired via archive export only |
| Web, iOS, Flutter client & Sync backend | Android-only NSH client (`flutter-final` tag holds archive) |

## Records In Scope

- **Core business records:** Account, Transaction + Postings, Import mapping rule, Balance check, Monthly budget, Security, Trade, Dated price / FX / Valuation observation, Meal (with food snapshots and photos), Favorite meal, Weight + Scale body-composition evidence, Source-tagged wearable daily summary, Review note.
- **Assistant records:** Logical threads, context segments, messages, durable tasks/attempts/artifacts/receipts, conversation-linked drafts and approved memories.
- **Extension records:** Signed packages, verification roots, grants/pair grants, audit entries, namespaced preferences/private tables and General events records.
