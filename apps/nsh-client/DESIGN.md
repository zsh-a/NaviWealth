# NaviWealth extension-first client: design standards

The NSH client's shared design system and the decisions behind it. Tokens
live in `src/ui/theme.rs`. Native shell and task surfaces use `src/ui/`;
default feature pages are authored as native TSX in the installed TypeScript
packages and share the native SDK's UI and tokens. Independent contributions are native TSX components; the host mounts contextual surfaces through `src/ui/extension_surfaces.rs`. Product
rules come from `docs/product/product-scope.md`: personal use, local-first,
AI capture drafts and a general assistant using the owner's model account.

The approved V5 prototype establishes the visual lineage. The December 8
refinement defines the current Glass & Iris reading and interaction system. The current
feature-specific layouts and controls are defined by the bundled extension
sources, not parallel Rust page implementations. See the extension-first
architecture for ownership and recovery rules.

## The task

- **Primary task:** describe or photograph a record, confirm the result, and
  see what today adds up to; each week, see what changed.
- **Home:** four tabs (Today · Records · Assets · Review) in a floating 56 pt
  liquid-glass bar (`src/pages/dock.rs`, after FlClash's prism_ui
  `NavigationDock`) beside one round 52 pt conversation button of the same glass,
  its speech bubble in neutral ink (`IconBtn`, `Variant::Dock`). Its accessible name
  is Personal Agent / 个人助理; it resumes the selected logical thread. The chosen
  tab rests on a reflected glass lens with its line glyph and label in accent ink. A finger on the bar raises the lens by 3 pt as it grows,
  magnifies the glyph under it and follows the finger across the tabs;
  lifting after a drag onto another tab chooses that tab, while a tap is
  left to the tab's own press. Every tab stays a `Tab` of one `Tabs` list,
  so keyboard focus and screen readers work as for any tab list.
  Settings remains the corner action on Today.
  Pages pushed over the home cover the bar. Hidden tabs stay alive (their
  scroll position stays) and are hidden from screen readers. Each tab scrolls beneath the dock so its live glass samples moving content.
  End padding inside the scroll content clears the full dock, system inset and
  a 16 pt reading gap. The two capsule controls intercept touches within
  their bounds; the space around them is part of the underlying page.
  The persisted appearance choice drives both NSH's native root and script
  environment, so TypeScript text and native glass never use opposite themes.
- **Personal Agent:** one native full-screen page combines recording and assistance.
  It inherits the canvas, typography, controls and safe-area behavior. Main is
  permanent and always titled Personal Agent / 个人助理. Back and Threads open
  the native navigation and thread directory respectively; a new topic is an
  explicit action inside that directory. The directory pins Main above topics,
  shows pending reviews and unsent drafts across threads, searches saved messages
  locally, and opens a task directory and the same Saved memories page as Settings.
  The task directory lists actual durable runs with pending/completed/failed states
  and links each saved result or approval back to its exact source. Web search
  belongs only to Connections.
  The leading title shows the logical thread and current default model or actual
  running state. Tapping the model opens the shared picker: select a saved
  profile for subsequent requests or open model management. Switching never
  sends a request or changes the logical thread. Owner messages use a tonal bubble, assistant Markdown uses the content width,
  and sent images remain beside their message. Remote model-supplied images
  never fetch automatically. The thread follows output near its end; scrolling
  upward preserves reading position. Earlier messages loads saved display
  rows from the same thread in groups of 40, keeping the reader's scroll
  anchor; scrolling across an internal context boundary neither creates
  another topic nor changes the active composer. Only explicitly opening a
  search hit, old pending action or record receipt selects its exact saved
  context; the original thread title remains and Return to latest restores
  the active composer. Ordinary new input is unavailable while inspecting an
  older item; an existing unsent draft or explicit revision can resume there.
  Back to latest is available when reading away from the end. Exact source
  actions reveal their message beyond the drawn window and briefly highlight it.
  The bottom composer grows from 48 to 120 pt, accepts text or up to four images,
  and stays above the keyboard. A quiet attachment button offers photos and favorites. Contextual starters
  fill the unsent composer on an empty thread; they never send a request.
  Favorite meals opens a compact sheet with the existing reusable meals and
  edit controls; logging keeps the conversation's unsent input and offers Undo.
  Without model setup, the empty state opens the model settings.
  Send accepts an image-only message; Stop replaces it during a bounded task.
  A live status directly above the composer describes the actual worker stage.
  Execution summaries follow the owner request and precede its reply; settled
  runs collapse to one quiet disclosure with an explicit outcome.
  Unsent content is saved locally as it changes. Back does not show a discard
  dialog for a durable draft. Switching threads or context sections keeps
  their separate input, images and pending cards; the pending directory is
  an explicit path back to them.
  Clarifying questions show concise reasons, full-width options and Continue.
  Options start unselected and persist when changed. The composer accepts a
  free-text answer or additional evidence. Pending questions and record cards
  do not disable unrelated conversation.
  Record cards appear directly in the thread, with the existing editable
  summaries, field evidence, amount/meal/weight editors and account/category
  pickers. Missing fields and inferred funding accounts prevent saving until
  reviewed. A single Confirm and save commits the whole batch. Modify this
  record makes the target visible above the composer; canceling that target
  leaves the card unchanged. Discard removes only this unconfirmed draft.
  The target includes a dated record summary, a Locate action and input focus.
  Batch confirmation and discard name their record count. Removing one row
  offers Undo while the draft remains unchanged. A discarded batch offers
  Restore draft in its receipt during this app lifetime; restoring keeps newer
  composer input and refuses changed outcomes. Saved receipts retain a brief
  content summary beside their existing status and actions.
  Saving replaces the editor with a quiet receipt, View and guarded Undo. The
  receipt remains in history and conversation continues. An accompanying
  assistant response can be expanded from its compact disclosure; the
  original message remains readable and searchable. Saved records are
  never revised implicitly by later model output.
  Consent names the selected model destination and the submitted conversation,
  images, account context, recalled memories, bounded earlier messages within
  the same thread and requested local records it may receive. Consent reflects
  the currently configured model account and scope. Failures keep
  input and previous cards, offer Retry, and show a safe cause and recovery hint;
  diagnostics never contain provider bodies, images, prompts or keys.
  Memory proposals require a separate Save memory action. Saved memory controls
  expose edit and confirmed deletion. Topic deletion asks for confirmation
  and preserves saved business records and approved memories; Main cannot
  be deleted.
  Older unified capture drafts open in a conversation without replaying model
  calls. The former bounded capture sheet and its separate harness are retired.
  Historical single-meal drafts remain recoverable.
- **Presentation:** full feature pages occupy the native navigation stack.
  `src/presentation.rs` owns contextual native tasks independently: the selected
  feature stays mounted under the real sheet (including account, holding and
  exchange-rate tasks and inline goal/budget edits). Opening a task does not
  push an empty page or start a second feature query. Typed owner commands keep
  the same confirmation and grant boundaries while the covered page cannot
  dispatch actions. Closing retains the modal until native exit completes.
- **Sheets:** one `task_sheet` layout has Compact, Detail and Editor modes.
  Compact and Detail fit their content within the viewport, while Editor gives
  long forms a stable scroll body. Height uses actual keyboard overlap and
  native bottom safe area; no predicted keyboard height is reserved. Header
  and primary actions stay fixed and only the body scrolls. A first-level task
  has a trailing Close/Cancel control; a nested step has a leading Back control.
  Header Back and system Back return to the same step. Initial focus follows
  the native Open event. An explicit deferred discard guard preserves edited
  input; saving or cancelling never mounts a second task before native Close.
  Toasts belong to the active sheet while it is open; its footer reserves the
  toast height. Undo keeps its original deadline. Receipt links suspend a
  detail and restore its identity and reading offset after returning from a
  related page or record; reciprocal links do not build duplicate history.
- **Saved money records:** a read-only detail sheet shows the identity, exact signed
  native-currency postings, date and provenance, account links, category, and
  nearby meal records. Edit opens the explicit-save amount, account/category
  (or from/to), calendar and details form. Pickers replace the body in the same sheet; Back returns
  to the draft. A choice list longer than eight options (accounts, categories)
  shows a filter field above its rows instead of stacking a combobox sheet.
  Time, payee and note live in Details; the time is NSH's `TimeField`
  (hour and minute segments on the numeric keypad), so it is always well formed. Successful saves alone
  update remembered account/category choices. Existing records expose Delete
  quietly at the end of their scroll content, including when the simple editor
  cannot edit their postings. A confirmation names the saved
  record, date and account amounts; cancelling preserves the draft. Balance
  receipts expose Revoke at the end of their content. Successful deletion
  offers Undo; temporary Undo failures keep a retry action, while identity or
  account changes are explained instead of overwriting newer data.
- **No hidden gestures.** Every action is a visible control; nothing
  depends on a long press.
- **Today shows today:** the extension owns the header and Settings action. A
  localized civil date and a shared pending-work group lead to a
  flat glance with intake as a Display figure and exact spending beside it.
  Units are smaller inline spans on the figure's line height; they never
  shorten the figure's native text box. Narrow widths and increased text
  sizes stack the intake and spending figures and reflow Garmin metrics.
  `tests/appearance-mixed.test.ts` checks resolved text colors even when the
  saved appearance differs from the system, the figure's height, and the
  last row's clearance above the dock. For native screenshot verification,
  run `nsh test --target android tests/appearance-native-visual.test.ts`.
  The goal track is neutral ink (caution when exceeded), its caption reports
  the true remaining amount, and the three macros share one compact row.
  Body metrics retain a compact glance. The optional Garmin contribution
  shows a concise status and opens the dated health detail. A dedicated
  dashboard owns trends, exact measurements and synchronization controls. Weight, body and scale actions open the native
  workflows. Today suggestions precede the glance; quick logs and scoped
  contributions follow the body metrics. Favorite meals open the same native quick-log sheet as the Agent. Review availability follows the daily figures. A six-row Today preview uses the same record values and subtitles as Records, includes all confirmed kinds and links to the exact day for the complete timeline; setup remains below. Missing observations
  never become zeroes; weight composition belongs to the measurement day.
  Large text reflows metrics and actions without losing exact amounts.
- **Drafts:** text/image inputs and recognition results are kept on device,
  shown alongside queued payment receipts and an unfinished statement import in a single pending-work group on Today and atop Records. Each type keeps its own review and commit boundary. The Records queue expands automatically while scrolling. Drafts can be left,
  reopened, corrected in a sentence, retried, confirmed or discarded with
  Undo. Confirmation consumes the draft and writes all its records together.
  A draft never contributes to totals. Recognized food nutrition remains an
  estimate, and unknown payment accounts are never silently guessed.
- **Records:** the extension owns the date/search tools, five underlined
  kind choices, pending drafts and a continuous virtualized timeline. The
  date action presents the shared native calendar sheet over the timeline. Saved rows
  open their native detail directly.
  Days appear newest first. A sticky opaque canvas-matched date band carries
  localized day, weekday, relative date, count and complete exact day totals.
  Rows align to a continuous time rail; pending drafts keep title, status
  and exact value with explicit review and discard actions. Meals render their real saved photo
  when the scoped native photo component can resolve it. Money retains each
  signed native currency. Body filters include weight, Garmin or both and
  can restrict to weighed days. The search and filter panel exposes all accessible history by default or 7/30/90/365 days. Active filters remain visible when the panel closes and can be cleared in one action. Scrolling
  automatically appends bounded batches of records, keeping one heading per
  date and preserving the visible position. The calendar shows local
  record-day marks, empty dates and disabled future dates. The Records date chooser only navigates, so pressing an enabled day (or Today/Yesterday) is itself the choice and the sheet has no confirmation footer; date fields that save keep explicit confirmation. From the Records tab, the choice anchors its existing continuous timeline at the chosen day and retains the filters; Clear filters returns to the latest records. Exact-day deep links from other surfaces keep their focused-day inspector and adjacent-day navigation.
  Saved Garmin observations open the optional feature or native read-only receipt.
  Synchronization remains an explicit action in the Garmin feature. Drafts never contribute to confirmed totals.
- **Assets:** net worth leads, flat on the canvas, followed by the dated
  change amount and an interactive trend. The five inline windows cover 7,
  30 and 90 days, one year and this calendar year. The All history action
  opens the independently granted full-history provider (or Store recovery).
  A selected point has a persistent guide and exact dated amount; tap or
  scrub horizontally, while ordinary vertical swipes still scroll the page.
  Missing valuation days remain gaps. The change caption leads with the
  30-day change when records reach back that far, otherwise the change from
  the first complete valuation; missing endpoints do not invent a comparison.
  Asset and debt totals and the compact allocation ribbon follow. Related cash,
  open holdings and debt groups have aligned subtotals and half-point dividers,
  with bounded preview rows that expand cumulatively on demand.
  Allocation is interactive: type/currency switches, category focus, dimmed
  unrelated ribbons and member drill-down using the same exact amount labels.
  With holdings, values use dated native-currency prices, falling back to cost
  when unpriced; without holdings, the basis is book balances. CNY, HKD and
  USD accounts and holdings retain their original amounts. The overview converts
  to CNY using the latest rate on or before its date. When rates are missing,
  the headline and subtotals identify the included amounts. Tapping an excluded
  currency opens its rate and identifies the affected accounts and holdings.
  Each historical FX gap opens its currency pair for the affected dates.
  Complete history exposes the dated change breakdown and the Net worth
  snapshots sub-page. The breakdown uses Review’s attribution over the
  selected interval, without altering the underlying valuation.
  Each holding displays unrealized gain and percentage beside its value when priced,
  and keeps manual price dates, stale dates or cost-fallback status visible (with full
  provenance in the row's accessible label). Unchecked
  accounts keep a visible label (caution-tinted when an unchecked asset balance is negative); ordinary last-check dates live in account
  details and remain in the row's accessible description. Internal holding
  cost accounts stay out of the account list. The top-bar Add action opens
  the conversation or statement import. Prices & rates, inactive accounts and
  closed holdings are available from list-foot links. Closed
  holdings shows its count when there are fully sold positions. Inactive accounts
  appears with its count when any accounts are deactivated. An inactive account
  with a remaining balance also stays in its overview group, labelled Inactive.
  No accounts or holdings
  shows a short empty state with Add as the main action. The global conversation button remains the
  main record entry.
- **Holdings:** flat overview rows show name, value, unrealized gain/percentage when priced,
  and manual/stale/cost-fallback price status; quantity
  and average unit cost live in details. Closed positions remain accessible
  through the Closed holdings list-foot link, ordered by most recent closing sale with
  the date alongside the security name. Their history and trade actions remain available;
  buying again returns a position to the overview automatically. A row opens
  a detail page with the shared identity and valuation hero, Record trade and Update
  price actions, unrealized gain, a compact holding facts group, pricing/listing
  controls and a continuous newest-first activity list.
  An unpriced open holding labels its cost fallback in caution ink.
  The edit action belongs to the object top bar. Quote and holding facts
  share one compact group; expand price history for the dated observations.
  Activity rows lead with the trade kind, date and exact amount, and open
  the original receipt for the remaining details. A single dated price has
  a compact value and source line; unlinked single-price
  holdings omit empty chart period controls.
  Two or more dated prices enable the flat canvas chart. A settled period with insufficient quotes uses a compact status and keeps range/price actions available; a loading selection preserves the preceding plot. A linked market and code opens
  the listing picker, and the top-bar pencil opens Edit holding to rename the security
  or unlink its catalog code with confirmation while preserving trades and manual prices.
  Open holdings (linked or unlinked) can record a dated manual price override or withdraw
  an existing manual price (recording a `manual_retracted` audit entry).
  At large text sizes the price actions stack. Unrealized gain shows its signed
  amount and one-decimal percentage of cost when the cost is positive. Realized gain and dividends
  appear when nonzero; unpriced unrealized gain is a dash. Opening a holding in conversation needs name, quantity and unit cost. Buy/sell
  use quantity, price and a cash account. Dividends use amount and a cash account. The fixed footer shows the
  account’s net debit or credit including fees above Save. Price history opens
  on the source of the displayed price. Optional fees and date
  sit under Details. Dividend amounts and trade unit prices have separate draft
  values. The cash picker selects an existing account in the trade currency. Saving the trade is a separate action. Date and
  cash pickers share the sheet body and Back preserves the trade. Unsaved trade input has a discard guard. Prices
  have their own compact amount-and-date sheet. Activity opens a receipt
  with Edit trade (atomic recalculation of cost, gains and cash postings) and
  confirmed Delete trade with guarded Undo.
- **Own accounts:** conversation proposals create accounts and may include a dated
  opening balance. Editing changes the name or purpose; the type selector offers
  Cash, Bank account, Digital wallet and Brokerage cash for assets, and Consumer
  credit and Loan for debts. Older accounts display their broad accounting type
  until the owner chooses a purpose.
  Accounts without activity or a balance
  observation offer Set opening balance in their row. The account name opens
  its details. After a first check, a confirmed zero is displayed like any
  other amount. If recording started with a transaction, the account detail
  allows an opening balance dated before it. Account details show the book
  balance or debt, latest effective check date and newest-first activity.
  Expanding the last check shows dated observations, including matches.
  Each adjustment opens its original posting. Earlier transactions and checks
  append continuously. The pencil opens Edit account with name and status actions.
  Inactive accounts offer reactivation in the detail. New entries select
  active accounts. The secondary line shows purpose and currency. Daily
  spending prioritizes payment accounts. Investment settlement lists brokerage
  cash, bank accounts and unclassified assets in the trade currency.
- **Balance checks:** one compact task sheet asks for amount and date.
  The calendar and then the difference preview replace its body; Back
  preserves the input. The preview names the account and date, shows book
  balance or debt, actual balance or debt, and the difference before an
  explicit confirmation. A match saves the observation without a posting;
  a difference also records an equity posting (opening balance when there
  is no prior activity, adjustment otherwise), with copy explaining that
  income and spending are unaffected. Debt is presented as an amount owed,
  including in the preview; credit is negative. Unsaved name or amount edits
  have a discard guard. Opening and adjustment entries open a readable
  summary linked to the account; corrections go through another balance check.
- **Review:** a calendar week (Monday first in Chinese and ISO locales) or
  month, read as a short report. The overview opens on the last complete week.
  One period header serves every Review page: a caption naming the period and
  its state (`上周`, `本周 · 进行中`, `前 3 周`), the dates as the title
  (`11月30日 – 12月6日`, `2026年11月`), ‹ › steps to adjacent periods (the newest
  has no forward step) and a compact 周 / 月 pill; choosing week or month opens
  its last complete period. In-progress dates end at today.
  Below the header: the reading card (one invitation and Generate before a
  reading, the prose with host-filled figures after; Expand opens the full
  reading, and Ask this period opens an unsent, period-scoped conversation),
  then four stable metric cards (spending with daily bars, net-worth change
  with start → end, average intake against the goal with daily bars, latest
  weight with its seven-day trend and a sparkline) that update in place, each
  with its comparison note and opening its detail. "本期要点" lists exact facts
  computed from the period (largest and fastest-rising spending category,
  peak intake day, average sleep), never prose. The latest note reads as a
  quote; empty sections (events, highlights) are omitted. The overview totals
  in CNY; currency choices live on Finance and the full reading. Partial
  periods compare matching elapsed days; missing observations never imply a
  zero or an invented comparison.
  Finance and Body share the period header. Each section uses a single
  `Type::Lead` figure, a trailing header link for its secondary destination
  (`全部 ›`, `趋势 ›`, `目标 ›`) instead of stacked "查看…" rows, charts that
  explain themselves without legend sentences, and flat `0.5 pt` hairlines on
  the canvas rather than cards.
  In Finance, Recorded spending shows its rolling total with a Details chevron,
  exact comparison caption, and category rows with share percentages, `ALLOCATION`
  iris-ramp bars, `0.5 pt` between-row hairlines and bidirectional More
  categories / Show fewer folding; Net worth change lists nonzero attribution
  parts with subtle magnitude micro-bars, item counts and aligned right-hand
  amounts.
  In Health, Daily intake leads with its `Scale::Section` average and coverage,
  followed by an interactive weekly bar chart (tapping any logged day reveals
  its exact readout above the plot; amber past goal, iris for today, blank
  tracks for unlogged days) or a month calendar with a compact key (shaded by
  share of the goal, amber past it, a dot on weighed days, today outlined; a
  day opens in Records), and a flat `6 pt` `macro_ribbon` with three aligned
  columns beneath it (replacing grey tiles). An empty intake section shows a
  short message. Weight pairs its 30 / 90 day chips inline with the heading,
  presents a single `InspectionPlot` lead figure (falling back to the latest
  reading when sparse), expands in place, and folds body-fat curves behind a
  `Body fat` disclosure row that keeps each estimation algorithm separate.
  Recovery mirrors Today's hairline 2×2 instrument grid with semantic line icons
  and symmetric day-coverage captions. Daily energy expenditure appears
  beneath it with the number of days that have a usable total. A quiet closing note header pairs its
  title with the entry date, accepts up to 280 characters (counter for the final
  20) and retains failed autosaves with a retry action.
- **Settings:** the status-first index shows only actionable setup issues and
  a quiet summary when no issue is known. Four groups follow the owner's
  tasks: Records & goals, Personal Agent, Extensions & devices, and General. Each navigation row identifies the current value instead
  of repeating its destination's explanatory text. The title of the pushed
  page matches the entry. `pages/settings_kit.rs` owns the large leading title,
  shared scroll viewport, grouped sections, compact navigation and disclosure
  rows, and guarded form layout. Explicit-save forms use the fixed
  `task_footer`; header and system Back share the same discard guard.
  Appearance opens its own page, showing both light/dark palette samples and
  five exclusive theme rows. Appearance and theme changes apply immediately.
  Version & updates shows the installed version, update status and manual check.
  Privacy disclosures appear beside relevant controls; extension grants are
  managed in their package details. Auto-capture shows actual running,
  requested and missing system permission states separately for payment screens,
  payment notices and bank SMS; one working channel never hides another
  channel's failure. Recovery actions appear beside the affected channel.
  Model account / 模型账户 lists saved model profiles with the active default
  clearly marked. Add/edit opens the shared connection form for an optional
  display name, API protocol, base URL, model and key. The first valid profile
  becomes the default; further additions leave it unchanged until explicitly selected. The native select shows Anthropic, OpenAI Chat and
  OpenAI Responses with endpoint paths in the picker. A connection test uses
  the draft endpoint; changing fields cancels stale tests. The test checks
  text connectivity, not image capability. The saved configuration is
  distinct from the test result. Model, search and WebDAV credentials save
  explicitly after validation; the shared masked input never displays the key
  unless requested. A changed model target clears per-conversation send
  exemptions; removing it requires confirmation and revokes its consent.
  Model-specific context preferences expand inside the editor and apply to
  its saved target, never an unsaved draft. Model switches are explicit and
  clear per-thread send exemptions. The model selector is unavailable during
  a running model task. Web search uses a compact guarded credential sheet.
  Saved memories lead with the list and use a focused add/edit task, with
  explicit Save and confirmed deletion. Optional Settings-slot providers
  appear in the extension group only while enabled and ready; opening a row
  mounts the same extension detail with its feature settings first. Package
  versions, permissions and data/activity use progressive disclosure.
  Body profile opens a dedicated editor; independently valid profile changes
  save immediately. The scale opens that same editor directly. Daily calorie
  goal and target weight use compact explicit-save sheets; monthly CNY budget
  is a separate Settings row reusing the same budget sheet as Review.
  Compare methods reveals the scope and calibration notes for all three options.
  The optional scale extension presents three exclusive algorithm rows with
  their scope and limitations. Segal remains the default; Wu 2015 and
  Sun 2003 always carry Experimental. The measurement page keeps the chosen model
  visible in a compact disclosure; choosing before connection changes the
  default, choosing during review updates only the draft. Successful selection
  folds the list to expose the new readings. Saving and dismissing are locked
  during recalculation; late results cannot replace newer evidence. Unsupported
  inputs explain why composition is unavailable and offer a model switch or
  weight-only saving. Saved body metrics show their own model; body-fat charts
  never join observations from different algorithms.
  Body profile asks for an actual birth date using the shared calendar with
  its year view or ISO date entry. The calendar confirms the chosen birth date
  before saving; cancel never changes the profile. Age is computed on the current local day; previous
  entered ages are labelled legacy and never converted to invented birthdays.
  The daily calorie goal and goal weight expand in place. Garmin shows its
  connection or sync state and has explicit connect and disconnect actions.
  The measurement page keeps the reading in its scroll region and the current
  action in a fixed footer. Three restrained stage tracks show actual connection,
  stable weight and composition completion; they never imply a timed percentage.
  The saved scale is a flat device row and signal strength uses plain language.
  Opening measurement makes one foreground auto-connect attempt to the saved
  scale, unless a retained draft needs review. Failures expose retry/change
  device, without repeated connection loops. Valid dynamic weight packets
  update a separate live figure but never enable confirmation before stability.
  Measurement results keep a dated, quiet status above a weight row with
  tabular figures and quieter decimals/unit. Completion retires the stage
  tracks and the connection prompt. Body fat and BMI form the first pair;
  muscle and water form the second, divided by a hairline on the same surface.
  Each composition share carries its mass from the same frozen Rust summary
  as smaller secondary text. Large text stacks the pairs, and compact phones
  use a smaller weight figure. The details row has a rotating chevron and
  reveals device/date and provenance on request. No decorative scores,
  reference-range bars or fabricated comparisons are added.
  Details also show the captured profile, BMI, estimated fat/fat-free/muscle/
  water masses, reference-derived resistance, and the named estimation model.
  Those derived values belong to this measurement, never a newer manual weight.
  After stable weight, the primary action waits for impedance while instructing
  the owner to remain on the scale. After 15 seconds, the sheet says it is still
  waiting, keeps accepting readings and offers Measure again. Interrupted and
  reopened weight-only drafts explicitly say composition is unfinished and also
  offer Measure again. Saving weight alone remains an explicit secondary action;
  only valid composition is labelled complete. Late timers cannot overwrite
  completed, cancelled or reopened reviews.
  The shared `size::TOUCH` is 48 pt; icon controls, compact-button hit areas
  disclosures and segmented choices keep that minimum. All touch actions are at least 48 pt. Backup & restore leads with status
  and local file / WebDAV actions. Encryption and WebDAV credentials open
  dedicated guarded forms. New or changed passphrases use
  two matching masked entries and explicit Save; older backup files still need
  their original key. File export uses only the saved key. Local and WebDAV
  restore share a task sheet: chosen file, restore key, actual verification
  results and impact, acknowledgement, then destructive Replace and restore.
  Verification writes only scratch copies; the live database revision is checked
  again before replacement, which keeps an encrypted safety copy. A cancelled
  restore or share sheet changes neither saved credentials nor business records. About displays the installed version before opening
  update details. A changed model account requires consent again before
  sending text, images and account names.

Missing records never read as zero: an empty day shows "—" and "Nothing
logged yet", never 0 kcal; a day without meals has no filled bar and no shade.

## Visual language: Glass & Iris · quiet instruments

The approved V5 prototype (`output/ui-prototypes/2026-12-05/v5-refined`)
provides the visual lineage. The December 8 refinement keeps the iris light,
exact-number typography and optical dock while separating the reading plane
from raised controls. The main tabs have restrained per-tab ambient colors;
pushed pages share a quieter neutral field independent of the originating tab.
Iris marks actions, selection and current data. Amber marks a value to check;
red marks errors, destructive actions or negative signed changes; green marks
completion or positive signed changes. The signed number and its label always
convey the meaning independently of color. Absolute balances, amounts and
accounting facts remain neutral. Text roles keep 4.5:1 on ordinary surfaces.

| Role | Tokens |
|---|---|
| Surfaces | `CANVAS`, `SURFACE`, `GROUP` (tonal content), `SURFACE_2` (wells), `SUNKEN` (fields, tracks), `LINE`, `LINE_STRONG` |
| Text | `INK` (titles, figures), `BODY`, `MUTED` |
| Decorative / inactive | `FAINT` (tertiary marks such as chevrons, disabled controls and unavailable dates) |
| Accent | `ACCENT` (glyphs, chart lines, the goal ring), `ACCENT_INK` (accent text, on the platter too), `ACCENT_SOFT` (selected chips) |
| Action | `ACTION` (iris fill), `ACTION_PRESSED`, `ACTION_SHEEN`, `ON_ACTION` |
| Floating material | `DOCK_TOP`, `DOCK_CENTER`, `DOCK_BOTTOM`, `DOCK_EDGE`, `LENS_TOP`, `LENS_BOTTOM`, `LENS_EDGE`, `ON_GLASS_MUTED` (dock labels), `GLASS_EDGE` (other overlays) |
| Status | `DANGER(_SOFT)`, `CAUTION(_SOFT)` (past a goal, estimates to check), `POSITIVE` |
| Data | `PROTEIN` / `CARBS` / `FAT` (iris steps), `ALLOCATION` (6-step iris-to-stone ramp), `TRACK`, `HEAT` (calendar shade) |
| Media | `ON_MEDIA`, `MEDIA_SCRIM`, `PHOTO_WELL` |
| Immersion | `FIELD`: subtle iris radial lights behind content (`surface::light_field`; the home composites the per-tab palettes; secondary pages use `READING`). Pointer-transparent, never an interactive surface. |

Core palette from `src/ui/theme.rs`; each adaptive token switches with the
chosen or system appearance.

| Token | Light | Dark |
|---|---|---|
| `CANVAS` | `#F2F3F7` | `#0D0F15` |
| `SURFACE` | `#FFFFFF` | `#171A22` |
| `SURFACE_2` | `#F0F1F6` | `#20242D` |
| `SUNKEN` | `#E8EAF1` | `#11141C` |
| `TRACK` | `#DFE1E8` | `#292D37` |
| `LINE` | `#DFE1E8` | `#292D37` |
| `LINE_STRONG` | `#C7CAD4` | `#414752` |
| `INK` | `#0C0C0E` | `#F3F5F9` |
| `BODY` | `#2D303A` | `#D5D9E2` |
| `MUTED` | `#5A5E6C` | `#A6ADBD` |
| `FAINT` | `#8B8F9B` | `#747B89` |
| `ACCENT` | `#4D56D1` | `#8C98FF` |
| `ACTION` | `#4D56D1` | `#545DD8` |
| `ACCENT_INK` | `#3D46B8` | `#C3C9FF` |
| `ACCENT_SOFT` | `#DFE3F8` | `#252B48` |
| `ACTION_PRESSED` | `#464FC6` | `#4A52CC` |
| `ACTION_SHEEN` | `#5A63DC` | `#5F68E4` |
| `ON_ACTION` | `#FFFFFF` | `#FFFFFF` |
| `DOCK_TOP` | `#FFFFFFC4` | `#3A4456D9` |
| `DOCK_CENTER` | `#F7FAFFB8` | `#242B3ACC` |
| `DOCK_BOTTOM` | `#EAF0FBC9` | `#1A2234DE` |
| `DOCK_EDGE` | `#5F6C8A38` | `#C4D2EE52` |
| `LENS_TOP` / `LENS_BOTTOM` | `#FFFFFFE8` / `#DDE5F9D9` | `#414D67D4` / `#303C59D4` |
| `ON_GLASS_MUTED` | `#3B404A` | `#D6DCE7` |
| `DANGER` / `DANGER_SOFT` | `#A2382F` / `#F7E6E4` | `#F0ADA3` / `#2A1715` |
| `CAUTION` / `CAUTION_SOFT` | `#7A520B` / `#F6EDDB` | `#E9C98F` / `#2A2314` |
| `POSITIVE` / `POSITIVE_SOFT` | `#16694A` / `#E1EFE8` | `#9AD8BB` / `#13261E` |
| `CARBS` / `FAT` / `HEAT` | `#8C93E3` / `#C6CAF2` / `#9AA0EA` | `#4A51A6` / `#2E3266` / `#3C428C` |

Use `MUTED` for readable secondary copy, labels, placeholders, missing-value
dashes, macro percentages and past dates without records. Reserve `FAINT`
for decorative marks and inactive states, including disabled controls and
future dates without records; it is outside the text contrast checks below.
Status color conveys meaning: `DANGER` for errors and destructive actions,
`CAUTION` for estimates to check or a goal exceeded, and `POSITIVE` for a
completed connection. Soft status fills hold their matching foreground.
Absolute financial values stay in neutral ink. Signed gains and losses use
positive/danger roles with an explicit sign; the accent never marks a gain.

Five built-in color themes (`Theme` in `src/data/settings.rs`, persisted in
`settings.v1` and orthogonal to Light / Dark / System appearance) switch live
across native Rust surfaces, ambient light fields, the floating dock and every
TSX extension via `Design.theme()` and `Design.palette(dark)`:
**Iris** (default Glass & Iris), **Jade** (celadon mist & emerald-jade),
**Parchment** (warm cream & burnished amber), **Terracotta** (mineral alabaster
& terracotta), and **Graphite** (neutral paper & monochrome graphite). Every
theme defines complete light and dark tokens, per-tab radial light fields, and
6-step allocation ramps, and is verified by `ui::theme::tests` for WCAG AA
(>= 4.5:1) text contrast on ordinary surfaces and extreme dock backdrops.

- **Type** (`Type`): Display 52/58 300 (the page's one headline number),
  Lead 34/40 300 (a section's or record's lead figure: spending, the
  net-worth change, a record's amount, a chart readout, the amount being
  entered), LargeTitle 24/30 600 (page titles), Title 19/25 560 (sheet titles,
  empty states), Figure 22/28 400 (figures among others), Headline 15.5/21 500
  (rows and section headers), Body 15/22 400, Callout 14.5/20 500, Subhead 13, Label 12/16 600 +0.2 tracking, Caption
  12; only the numeric Display, Lead and Figure roles use negative tracking,
  because negatively tracked CJK text can wrap its last character on Android; tabular numerals everywhere numbers move. Display, Lead and Figure roles
  use bundled Adwaita Sans (`assets/AdwaitaSans-Regular.ttf`, `"Adwaita Sans, sans-serif"`, SIL OFL 1.1)
  so light weights and tabular figures carry an authored Instrument voice while falling back to system sans for CJK. Large numbers are light and
  small labels medium, so the figures lead without shouting.
- **Numbers:** every standalone number is a `stat`: the whole part in ink,
  decimals one step quieter, the unit muted on the same baseline, a
  dash and no unit without a value. `Scale::Hero` (Display) is the one
  headline number of a page; `Scale::Section` (Lead) leads a section;
  `Scale::Tile` (Figure) sits among others. Assets uses its own exact money
  renderer: net worth follows the same baseline hierarchy, while other
  financial amounts keep a single text style.
- **Sections and cards:** headline figures and groups of figures lie flat on
  the canvas. `section` divides a page's parts with a hairline above and
  keeps the title and figures at the page gutter (Review's parts); Today's
  body metrics sit between hairlines. Assets, the Today and Records timelines,
  and a meal's food list lie directly on the canvas. Grouped settings and framed
  tools use an opaque surface with a 0.5 pt hairline edge. Pending drafts have a short contact shadow.
  Cards never nest.
- **Rows** for meals and money share a 28 pt icon column. A group with any meal
  photo reserves 52 pt for every leading cell. Transfers use the source and
  destination as the title, with the transfer label and time below. A meal without
  a photo uses the semantic food icon; financial rows use their semantic
  icon (Check for opening balances and adjustments; Sliders stays Settings).
  Footprint icons are 20 pt and muted so the column aligns without reading
  as a column of icons. Timeline dividers start at the following row's title
  and run to the page gutter. Amount
  and currency share a baseline,
  with a stacked layout for large text or long exact amounts. Asset rows use
  existing semantic icons: Wallet for cash accounts, CreditCard for debt accounts
  and Chart for holdings, without inferring account subtypes from names.
- **Shape:** controls are pills; sheet 28 > card 18 > well 14 > field 12 >
  thumbnail 12 > badge 6, concentric where they nest. Cards and sheet top
  corners use continuous curves.
- **Depth:** only what floats casts a shadow (the dock, its capture button
  and lifted lens, raised buttons); content separates by tone and hairlines.
  Dark uses tone and edges without shadows.
- **Spacing:** the 4 pt scale; page gutter 20, card inset 16, hairlines 0.5 pt.

## App mark: Threshold · 门径

Two mirrored upright forms frame an open passage. The architectural silhouette
expresses a stable personal space and an entrance to the owner's evolving
capabilities. The central channel is part of the silhouette; keep it open at
small sizes. The mark is independent of a letter, domain or technology.

[`brand/threshold.svg`](brand/threshold.svg) is the monochrome vector master.
Use deep ink `#11131F` on light surfaces and moon white `#F3F5F9` on dark
surfaces. The launcher uses moon white on the opaque ink field `#161722`.
All versions share the same mirrored geometry, without gradients, textures
or shadows.

Run `rtk proxy python3 tool/render-nsh-brand.py` from the repository to
export the full-square [`brand/icon-threshold.svg`](brand/icon-threshold.svg) and
1024 px [`icon.png`](icon.png) used by the Android release workflow, plus
mask and 16–64 px review renders in `.impeccable/review/threshold/`.
Presentation corners are previews; the exported icon has a complete opaque
background. Edit the master and regenerate rather than editing the PNG.
Desktop raster previews do not establish Android launcher or adaptive-icon
behavior.

## Elevation & Depth

### Materials

Reading planes, tonal groups and floating glass share the same adaptive
palette. `src/ui/material.rs` owns the native finish. Preserve live blur for
overlapping controls instead of adding optical depth to every button or row.

| Layer | Use | Treatment |
|---|---|---|
| L0 reading plane | Text, metrics, charts, timelines | Flat canvas; space and hairlines; quiet secondary-screen ambient field |
| L1 group | Settings, decisions, task outputs, related rows | `GROUP` neutral translucent face, 18 pt corners, 0.5 pt edge; no cast shadow |
| L1 control | Secondary actions and toolbar buttons | Tonal face, no optical lift; one 48 pt touch target |
| L2 floating | Composer, toast | Denser glass tint, 40 pt live backdrop blur, 1.35× saturation, reflected rim and soft offset depth |
| L2 navigation | Dock and conversation button | Two disjoint capsule-local samples of moving content; 40 pt blur, 1.55× saturation, three-stop translucent tint, reflected rim, contact and offset cast shadows |
| L3 selection | Dock lens | Reflected neutral-to-iris gradient on the sampled glass, independent rim and contact shadow; raises and stretches while touched, no second blur |
| Date band | Sticky day header | Canvas-matched translucent tint, live blur, no lift |
| Page bar | Pushed page header | Quiet canvas face, hairline, stable Back and optional action |
| Sheet | Selection, editor and receipt | Dense neutral finish and local blur over scrim; stable header and fixed actions |
| Media | Controls over photos | Local blur plus `MEDIA_SCRIM` for legibility |

Native and TSX use the same viewport and design bridge. In-flow groups are
matte; a single background sample can support in-flow floating faces without
recursively capturing each other. The dock and conversation button each capture a small local region matching
its rounded silhouette. There is no full-width navigation veil or blur. The
selection lens reuses the captured material; four tabs never add samples.
The shell establishes content at layer 0, navigation at layer 10 and toast
at layer 20; native sheets retain their separate modal presentation. The
bar and conversation action stay 14 pt above the device safe area. Sticky
bands, media and independent overlays retain their local samples.
A separate Android dialog cannot sample the underlying activity through a
local filter; its dense face prevents duplicate legible text behind the form.
The native compositor determines actual filter support. Physical-device
frame timing remains an acceptance item. Re-tapping the current tab scrolls
back to the top. The lens retains ordinary tab presses, focus and
drag-to-select behavior.

The home retains each tab's scroll position. Tab switches crossfade for 220 ms
with no horizontal slide; the departing pane cannot receive input or be read
by assistive technology. The four iris palettes use the same 220 ms crossfade, and
their static radial layers are translated together at 0.22× vertical scroll,
capped at 6% of the viewport height beneath an 8% overhang. Slow, bounded
drift samples a 48-second wave every 250 ms (at most 0.27 pt per sample) rather
than redrawing backdrop layers at display refresh while idle. Android keeps
the field static while idle. Drift stops when the home is covered or the app
is inactive. Header opacity recedes by up to 35%; the hero fades by up to
60%, translates by 22 pt and scales to 97.5% over the first 260 pt of scroll.
Reduced motion switches immediately and disables receding, parallax and drift.
Android Back first gives the native modal/stack its normal dismissal; at the
home, Records resets its search, focused date or filter before returning to
Today, and a plain Today does not intercept system exit.

### Shadow vocabulary

Shadow tuples below are `(x, y, blur, spread, #RRGGBBAA)` in points, from
`src/ui/theme.rs`. Navigation combines inset reflections and outside shadows;
ordinary raised controls suppress decorative lift in dark appearance.

| Token | Layers | Use |
|---|---|---|
| `CONTACT` | `(0, 1, 2, 0, #1111130A)` | Pending drafts, small raised controls and pressed primary buttons |
| `ACTION` | `CONTACT` and `(0, 5, 10, -4, #2F5BEA38)` | Iris actions and compact capture confirmation |
| `FLOAT` | `CONTACT` and `(0, 8, 18, -6, #1111131A)` | Pickers and transient notices |
| `FLOAT_DARK` | `(0, 8, 22, -4, #0000008C)` | Floating overlays in dark appearance |
| `DOCK` / `DOCK_DARK` | Inset specular edge and two offset shadows (contact and cast) | Raised navigation capsules |
| `LENS` / `LENS_DARK`, `LENS_LIFTED` / `LENS_LIFTED_DARK` | Inset reflection plus contact or lifted cast shadow | Dock lens at rest and while following a press |

## Components (`src/ui/`)

V5 extension layout (host API 3, signed NSH packages): native `Page` and
`Contribution` components own their composition, including tab headings,
actions, insets and feature state. The host owns the safe-area viewport, dock,
Back, system tasks and recovery. `Screen` is an optional tab composition, not
an enforced layout. The shared `extensions/sdk/ui.tsx` exports
`Screen`, `Surface`, `DesignText`, `DesignIcon`, `Metric`, `Tabs`, `IconAction`
and `ActionRow` over the same Rust typography, palette, material and glyphs
used by system surfaces (`src/ui/design.rs`). Sections sit directly on the
canvas; surfaces group distinct content. `Surface` has content, control,
floating, and date material roles; in-flow faces use the host's shared live
backdrop, while the sticky date role samples foreground content locally.
The shared `InteractiveTrend` in `extensions/sdk/assets/trend.tsx`
separates plot geometry from exact display labels, keeps the selected date
and value after release, supports native keyboard inspection and horizontal
touch scrubbing, and leaves vertical scrolling to the page. The cursor
uses the same plot scales as the line; missing dated observations do not
become zeroes. Static mini charts do not capture input.
Contribution cards retain
attribution; full feature pages do not add a provider-name frame. On large
text, columns stack and long amounts reflow without changing their precision.

Current composition patterns:
- **Material:** flat reading content, tonal groups, floating optical surfaces.
  Native `card()` and TSX `Surface` use the same group face and geometry;
  `Design.palette()` shares the gutter, card inset, radius and touch size.
- **Navigation:** the four-tab dock is the only home navigation. Push a full
  page for a sustained detail or settings task; use a sheet for a bounded
  selection, edit or receipt, and the centralized confirmation for destructive
  or sensitive actions. Keep the title and Back/Close stable. Actions stay in
  reach above the keyboard and system inset while the body scrolls.
- **Today:** the default Today provider presents dated summaries, pending drafts,
  intake and goal, money, body and device facts, contribution cards and today's records.
- **Records:** the default Records provider owns search and compact tools, category selection, calendar, complete day
  totals and a continuous sticky timeline with native recycled rows. The day
  band spans the page, with the localized date, weekday, relative day and compact wrapping exact facts;
  record rows align to the same gutter and continuous time rail without
  another icon column. A record opens its native receipt or editor directly.
  Pending drafts are pinned with review and confirmed discard actions;
  discarding offers Undo.
- **Assets:** the default Assets provider owns net worth, interactive bounded
  history, allocation ribbon with category focus, and expandable account,
  holding and liability groups. Historical details use continuous native lists. Compact rows show account purpose or market badge,
  exact value and secondary gain/return without repeating the amount in metadata.
  Display amounts use currency symbols; accessible values retain the ISO currency. Full history is Store-installed; valuation maintenance is bundled.
- **Record details:** money and meals share the root sheet hosts, with nearby
  records linked across the two; transaction and meal edits are entered explicitly.
  Meals show their local photo, identity, calories, nutrition ribbon and foods,
  with favorite and undoable delete actions. Body records show the dated weight,
  exact-day composition and original scale evidence, with separate Edit and Undoable
  Delete; an older weight can be edited without creating a new record. Account and holding
  feature details are extension-owned, with native editing and receipt tasks over the same selected feature. Trade
  receipts open the selected holding provider rather than a duplicate native detail.
- **Review:** the default Review provider owns the period header, metric cards,
  period highlights, a compact AI reading card with factual citations and one ask entry,
  Finance, Body, Events, notes and reading detail routes. Detail rows and prose
  read continuously; period navigation is compact; currency choices appear only on financial views. Weekly intake
  bars and monthly heatmap use the daily energy goal as their reference.
  Chart selection reveals exact values in place with an explicit return to latest;
  chapter rows use the flat reading plane. The reading card leads the overview;
  its full page keeps the ask bar and suggested questions. Native consent and confirmation
  stay independent of the rendering.

V5 additions (2026-12-06): `sankey` (shared by the Review month's cash flow
and the allocation breakdown: canvas ribbons in one tonal ramp with labels as
views, 44 pt label targets that grow with the font scale, a 3 pt minimum bar,
and focus on press that dims everything not on the pressed node's paths);
`surface::light_field` (see Immersion above); the dock's compact state (tab
labels hide and the bar drops from 62 to 52 pt while a tab scrolls down past
80 pt; any upward scroll, the top 40 pt or another tab restores it; tabs keep
their accessible names); the Review reading card (model words with app-filled
figures, each cited figure a tonal chip that opens its calculation) and ask
bar; card corrections show the replaced figure as a muted "Was …" line; the
Settings status summary lists actionable model, backup, capture and extension recovery
issues with a `CAUTION` alert glyph.

`Btn` (primary accent with sheen / tonal / secondary raised / ghost /
danger / glass / dock; three pill sizes), `IconBtn` (circles of the same
variants), `ToolbarIcon` / `ToolbarPill` / `toolbar_cluster` (40 pt visual,
48 pt touch light-surface header controls with a quiet tonal face, joining
multi-action corners with `0.5 pt` vertical dividers), `chip` (selected:
`ACCENT_SOFT` with `ACCENT_INK`), `card`, `section`, `row_button`, `hairline`,
`inset_hairline`, `section_header`, `group_label`, `disclosure`, `segmented`
(underline tabs for filter strips) and `pill_segmented` (inset capsule switcher
for 2–3 compact choices such as Week / Month and Appearance), fields (visible
labels and placeholders in `MUTED`, ink focus edge), `checkbox_row` /
`switch_row`, `bottom_sheet` / `task_sheet` with `SheetMode`, `sheet_header`, `step_header`, `sheet_close`
(32 pt circular tonal close with 48 pt touch target), `action_menu_group`,
`action_menu_row`, top highlight edge and soft scroll-edge fades, `confirm`
(centralized destructive confirmations), toast (ink pill with one action,
usually Undo), `spinner`, `shimmer` + `skeleton`, `badge`, `empty_state`,
`appear`, `stat` with `counted` (a figure easing to its new value),
`macro_ribbon` (shared across Today, Meal review and Review), the energy `ring` (an accent arc that turns `CAUTION` past 100%), and one
icon family (24 pt line glyphs, plus four filled tab glyphs for the dock).
Group cards, attention cards, fixed page headers and nested icon wells draw
their own translucent faces, rims and shadows over the shared viewport
backdrop. Native `card()`, toolbar icons and secondary/tonal buttons use the
same in-flow finish as the TSX SDK. Task sheets supply their own material;
their children share that plane. Independent overlays retain local sampling
when they see different underlying content.
Native management and extension list rows use a 32 pt icon slot, 12 pt
spacing, title-aligned inset hairlines, compact title and metadata, and a
single trailing status or action. Compact rows have a 48 pt minimum touch
height, with two-line rows at least 56 pt; long text can increase height. The curated Store uses flat category
sections with the same row structure. Optional pages use the shared canvas,
semantic text tokens, tabs and chart primitives; a compact contribution
shows the most useful value and a single detail action. Reserve glass
surfaces for distinct actions, charts requiring a surface, or task boundaries,
and avoid repeating the full detail page inside Today or account sections. Exclusive filter choices use accent text and a sliding
2 pt underline anchored on a 0.5 pt `LINE` baseline rail. Tabs keep 48 pt
minimum touch heights and labels can wrap. Disclosure chevrons rotate smoothly
over `motion::FAST` (instant with reduced motion). Flat canvas list rows use an
8 pt horizontal press bleed with rounded field corners. Primary icon buttons
share the quiet `SUNKEN`/`FAINT` disabled state of primary buttons. Account details label the account purpose and currency separately. Compact choices such as
food portions and chart ranges use an accent fill on the current value. Portion
shortcuts wrap in groups of three when space is tight. Pushed pages use
tonal `ToolbarIcon` header controls and a leading title. Meal controls use glass over a photo. The shared date picker
(`ui/date_picker.rs`) is NSH's unstyled `nsh_base::calendar` drawn in the
app's tokens: the calendar owns month/year views, keyboard navigation and each
day's ISO screen-reader label; the app draws 44 pt day targets, accent
today/selection and quiet record-day dots (computed across the whole allowed
range, since the calendar turns months itself), maps caller-owned bounds to its
disabled-day matcher and year range, and keeps date-naming confirmation.
Extensions reach the same sheet through the SDK's `DateField` (native
`DesignDateField`), never NSH's default-styled `DatePicker`. SDK `Tabs` are
NSH's `Tabs`/`Tab` with the native segmented look (semibold labels, accent ink,
hairline track and a sliding 2 pt underline), so TSX and Rust switches match. Review retains a separate calendar heat visualization
(`pages/review_calendar.rs`) with direct links to recorded days.

Button feedback is restrained: buttons and chips press to 98%, icon buttons
to 96%. Primary buttons lose their sheen and settle to `shadow::CONTACT`
while pressed. The shared primary button and primary icon button each emit
one light impact on activation, as does the dock's conversation button
(`Variant::Dock`); the home capture action adds no second haptic. Reduced motion keeps scale at 1 without starting the press spring.
Sheets retain `nsh_base`'s entrance, backdrop, back/Escape and swipe-down
behavior; the material layer adds no custom transition.

Assets leads with its overview flat on the canvas, not in a card. Net worth,
account detail balances and holding detail valuations share the baseline money
hero: an ink whole amount (`Type::Display`, light), muted currency (`Type::Figure`)
and muted decimals (`Type::Figure`) on one baseline, exposed as one accessible
element labelled with the full exact amount. The two subordinate totals use
`Type::Headline` values with muted caption labels. Holding and account rows stay
flat on the canvas with inset hairlines between consecutive rows, a shared 28 pt
leading icon column using purpose-specific 20 pt outline glyphs (`Bank`, `Banknote`,
`Wallet`, `Briefcase`, `CreditCard`, `Receipt`, `Chart`) and `FAINT` chevrons.
Activity rows retain between-row hairlines.
Asset changes carries the trend flat on a separate pushed page:
a single accent line with a soft area fill and a dated value above it. Holding unit prices,
FX pairs, estimated net worth and saved snapshots share that inspection surface.
Touch or drag horizontally to inspect an observation. Mouse, keyboard and screen-reader
stepping update the same readout. A single row offers 7D, 30D, 90D and More.
More offers 1Y and All, plus YTD for net worth. Its label shows the selected
period. The controls can wrap at larger text sizes. All is available from the
first observation. Rolling periods include today. YTD uses the previous
December 31 as its comparison date, or names the first complete valuation
when history starts later. The plotted axis starts at the window's first observation, so a short
history fills the plot; axis ends and dates read as local short dates
(Oct 23 / 10月23日), adding the year only when the ends span years.
An empty recent window shows the latest available observation date. History fills automatically while the app is active. A missing FX rate or valuation error breaks the line. Isolated valid days get a dot. The chart lists missing currencies and affected dates in the displayed window. Money keeps
tabular numerals; balances use neutral ink and signed gains/losses use semantic tones. Overview
amounts and primary balance/value figures use grouped thousands and two
decimal places through a display-only formatter that preserves exact minor
units and editable input. Every financial display uses the shared exact currency formatter: CNY has
a ¥ prefix, HKD/USD retain their code, with grouped thousands and two decimals.
Signs precede the currency (−¥68.00, +USD 100.00); accessible names use the
same amounts. Editors retain ungrouped decimal input. Cost and gain figures
come from the domain calculation. Quantity, average
unit cost and unit price retain up to six decimal places.

Holding creation offers offline code/name/pinyin search before quantity and
unit cost, with manual naming still available. Search replaces the body of
the same task sheet at a stable height and shows market,
code and currency; unsupported currencies and instrument types are visibly
unavailable. Existing holdings require a separate link confirmation: catalog
identity never replaces the holding's internal id, label, account or trades.
Results settle after 120 ms and grow in batches of 16. The search footer
offers a compact secondary manual-entry action with a 48 pt touch target. The catalog keeps a
normalized search index; decoding and verification of downloaded updates run
off the engine thread before a short atomic installation. Stale refreshes
cannot replace a newly loaded catalog. The bundled GitHub Releases catalog
checks when the picker opens. Successful checks are cached for 24 hours. A failed
check is retried after five minutes while the picker is in use.
Mainland China, Hong Kong and US stocks and ETFs can be linked in their
CNY, HKD and USD trading currencies. Manual creation offers compact currency
choices; catalog selection sets currency automatically. Existing holdings keep
their currency, and trade cash choices include only matching asset accounts.

A disclosure beside the net worth label counts included holdings valued at cost
and opens links to those positions. Checked accounts keep their last check
date in details and the spoken row label. Account and holding rows stack the
native amount below the name on narrow screens, at large text sizes or for long amounts.
Historical estimates and net worth snapshots are separate views.

Assets displays the last stored observations immediately. The holding price date
identifies the quote used for valuation. Foreground updates fetch newly needed
symbols and currencies, with a five-minute throttle per item. Holding price captions distinguish manual input, Tencent observations,
previous close and earlier dates. A manual mark wins on the same or a newer
date; a failed network request keeps the last dated mark. Unpriced holdings
remain visibly valued at cost. The Rates tab in Prices & rates shows dated HKD/CNY and USD/CNY
observations with their dates and sources. The pair view shows the state of
its automatic fetch. Opening a historical gap keeps its currency and dates in
view. Manual rates take precedence over network rates on the same day. Rates
apply from their recorded date.
Cross-currency transfers require separate sent and received amounts and preserve
both native values. Schema 14 backs up rates with the ledger. Other currencies,
crypto and allocation remain outside this increment. Android
TLS and physical-device behavior remain unverified.
Account, holding and price editors reuse `task_sheet` and the existing
calendar picker, with actions fixed above the keyboard. Quantity and unit
cost/price share one row; secondary trade details remain collapsed initially.

Review calls the money panel “Recorded spending”: its total reflects confirmed
journal entries, with the three largest expense categories initially visible.
The total and category rows open the corresponding editable transactions.
Comparison or missing-comparison copy is a caption below the total. Each
category row has a thin stone share track, calculated only for a positive
net total and clamped to the available width; refunds keep their signed exact
amount and have no positive share fill.
A current partial week or month compares the same elapsed days in the preceding
period; missing earlier records show no comparison rather than invented zeroes.

The “Net worth change” section follows it: the signed CNY change as the
section's figure (Lead, neutral ink), then a caption naming the close it starts
from with both values (`11月15日 周日收盘 ¥55,320.20 → ¥55,433.20`). Below are
only the nonzero parts in a fixed order — income, spending, investments,
opening balances, balance corrections, exchange rates — each a label with a
signed amount in one right-aligned column. Investments expand per holding and
the two correction parts list their entries; those rows are visible
disclosures with a rotating chevron, and an entry opens its editor or balance
summary. A caption says recorded amounts convert at opening rates and that
openings and corrections are bookkeeping, not gains. A missing rate replaces
the figure and parts with one sentence naming the currencies; no partial split
is shown. Without a ledger the card is absent.

Statement files enter through the import action on Records.
This opens a full review page rather than recognition: account
mapping, selected rows, possible duplicates, corrections and skipped-line reasons
stay on device through restart. Only confirmation posts selected entries, with
mapping rules saved together. The fixed footer shows the selected count; long reviews recycle native rows continuously. A single payment receipt omits batch controls when they are unnecessary. A changed journal requires review again.
All, Needs attention and Possible duplicates filters show their counts and keep
row selection stable. The fixed footer also names the unresolved count and,
when filtered, says that all selected rows will be imported, including hidden
ones. Possible duplicates require an explicit selection.

## Platform decisions

- Pages hide the system header and draw their own top bar; the system back
  gesture still pops natively, and the meal page's `pop_on_back` guards an
  unsaved meal.
- The meal page's photo runs under the status bar.
- Photos come only from the system photo picker (it also takes photos).
  Every pick becomes an upright JPEG of at most 1280 px, which drops
  EXIF/GPS.
- Requests go through NSH's `fetch`, straight to the account's base URL.
- Before recognition input leaves the device, a sheet names the server,
  model and data being sent. "Don't ask again" is remembered per account
  fingerprint; old photo-only consent does not authorize text/account context.
- The API key is stored on the device under its own storage key, never with
  the other settings, never logged.

## Motion inventory

Tokens: instant 120 ms, fast 180, slow 380; settle
curve `cubic-bezier(0.22, 1, 0.36, 1)`; press spring (600 / 38); rise 14 pt;
stagger 50 ms (8 at most). Reduced motion: every item below is instant or
still.

| Screen | Change | Motion | Reduced motion |
|---|---|---|---|
| All | Button press | Spring to 0.98 (cards and tiles 0.98, icon buttons 0.96), deeper fill; primary sheen clears and lift lowers | Fill and surface state only; no scale spring |
| Home | Tab chosen | The platter travels to the tab (400 ms spring, ζ 0.85), stretching along its travel (9% per tab, at most 18%, flattening 1.4×) and wobbling back on an underdamped jelly spring (k 100, ζ 0.4) | Jumps; no stretch |
| Home | Finger on the dock | The platter lifts into a lens (×1.14, a 250 ms critically damped spring), the glyph under it magnifies ×1.12, and the lens follows the finger | No lift or magnification; the tint still follows the finger |
| Today | Day's energy changes | The goal arc moves to its new endpoint in 180 ms; the figure eases to its new value | Set at once |
| All | Toast | Slides up and fades, `slow`; its action (Undo) restores | Shown at once |
| Meal page | Scrolling | Photo drifts at half speed; the top bar frosts in once the panel slides under it | Bar switches at once |
| Meal page | Analyzing | A spinner accompanies the status caption | Static status caption |
| Meal page | Results arrive | Rows rise in, staggered; the total eases up | Shown at once |
| Capture | Model output arrives | Newly parsed cards rise 14 pt. The reviewed figure lifts 4 pt and fades in on its first value and after a change. The actual amount is visible throughout. | Cards and figures appear at their final positions |
| Capture | Batch saved | After the sheet exits, compact copies fly from the reviewed rows to the dock over 380 ms. Spending and income land on Records. Today’s meals and weights land on Today, earlier ones on Records. Transfers, trades, balance checks and manual prices land on Assets. Notes land on Review. The receipt and Undo are available immediately. | Only the actionable receipt appears |
| Segmented | Choice | The short underline slides to the selected label | Jumps |
| Sheets | Open / close | Slide from the bottom over a fading scrim; swipe down to close | Appear / disappear |
| Toggles | Checkbox / switch | Fill `instant`; knob slides `fast` | Instant |

Capture emits one selection haptic for the first model card in an open draft and one when the owner accepts a proposed funding account. A successful database commit emits one success haptic. The flight is decorative and lets all touches pass through to the receipt and dock.

Numbers display their actual value on first appearance, including a delayed
initial load. Subsequent changes between present values ease over 180 ms;
they do not count from an invented zero.

Verified on the GTK desktop build with the previews in `src/preview.rs`;
holdings review captures are in `.impeccable/review/holdings/` at the repository
root. The simplified Assets overview, Manage sheet, Asset changes, closed
holdings and empty state are captured in `.impeccable/review/assets-simple/`,
including light and dark overview captures. The subsequent overview-card,
row-icon and quieter-dock refinement is captured in
`.impeccable/review/assets-polished/`. These are desktop development evidence
only; Android device verification remains outstanding.

The dock contrast regression composites all face and lens tint stops over black
and white, requiring 4.5:1 for navigation text in both appearances. Run
`nsh test --target android tests/dock-native.test.ts` from the client directory
to capture expanded and compact navigation over moving records and check drag
selection and end clearance. Linux captures geometry and interaction only:
GTK does not render native backdrop filters.

The palette regression tests compare all NSH base theme roles to the native
roles and verify 66 ordinary foreground/background pairs across both
appearances. The current source-token minimum is 5.34:1. For a rendered
regression, `tests/design-system-native.test.ts` captures the actual tab
and asset-detail providers in both appearances at mobile widths; the
settings, Agent and chart native tests exercise their interactive states.

The historical November 22 Instrument palette audit included the since-retired raised
segment surface. It replaced Ink & Daylight. Calculated from
the source tokens in `src/ui/theme.rs` with the WCAG 2 formula, 90
text/background pairs across both appearances are all at least 4.5:1: `INK`,
`BODY`, `MUTED`, `ACCENT_INK` and the three status colors on `CANVAS`,
`SURFACE`, `SURFACE_2`, `SUNKEN` and `RAISED`; `ON_ACTION` on `ACTION`;
`ACCENT_INK` on `ACCENT_SOFT`; status colors on their soft fills; and dock
text on 0.84 `GLASS` over black and white backdrops. The minimum is light
`MUTED` on `SUNKEN` (4.52:1); light status minima are `POSITIVE` (4.94:1),
`CAUTION` (5.14:1) and `DANGER` (5.66:1), all on `SUNKEN`; the dark minimum
is `ACCENT_INK` on the dock glass over white (4.78:1). This covers those
token pairs, not whole-app WCAG conformance. The four tabs in light and dark
are captured in `.impeccable/review/instrument/`; they are GTK desktop
development evidence only (the desktop dock is the opaque fallback);
Android blur, the lens's touch tracking and frame timing still need device
evidence.

The earlier warm neutral palette refinement (Ink & Daylight) is captured in
`.impeccable/review/palette/`: `assets-light.png`, `assets-dark.png`,
`capture-missing-light.png` and `capture-missing-dark.png`, alongside the
other reviewed states. These captures are also GTK desktop development
evidence only. The source-token calculation in that directory's
`contrast.json` checks 72 text/background pairs across both appearances;
all are at least 4.5:1. The minimum is light `MUTED` on `SUNKEN` (4.56:1).
Light status minima are `DANGER` on its pressed soft fill (4.77:1),
`CAUTION` on `SUNKEN` (4.90:1), and `POSITIVE` on `SUNKEN` (4.72:1).
The dark minimum is `DANGER` on `RAISED` (4.71:1). This is evidence for
those checked token pairs, not a whole-app WCAG conformance claim.

Material review captures in `.impeccable/review/materials/` are GTK desktop
evidence of the opaque dock/sheet fallback, not proof of Android blur.
Those captures predate Instrument. The historical 0.84-opacity `GLASS` dock had
calculated text minima of 4.75:1 light (`ACCENT_INK`) / 4.78:1 dark
(`ACCENT_INK`) over black and white backdrops; inactive labels reach 6.11:1
light / 4.83:1 dark.
Those sheets used the opaque surface text palette. Over a white photo, the media
mask gives 4.79:1 for secondary caption text and 6.38:1 for white text.
These calculations cover the specified material/text combinations only;
they do not establish whole-app accessibility or device performance.

Capture and settings refinement previews in
`.impeccable/review/capture-polish/` show the fitted composer, missing-account
review and collapsed settings in GTK, including light/dark and a narrow
360 × 640 capture review. These are desktop development captures; Android
keyboard, system Back, rendering and performance still need device evidence.

The November 15 refinement is captured in
`.impeccable/review/ui-polish-2026-11-15/`: Today, Records, Assets, Review,
capture and management in desktop light/dark and narrow viewports. Large-text
layout is additionally covered by headless flows with an explicit font-scale
environment; desktop captures do not prove Android blur or frame timing.


Historical financial data stays below the Assets overview. Asset changes leads
directly with recalculated historical estimates, change breakdown and valuation
basis, and opens immutable Net worth snapshots as a secondary pushed page at the
bottom. Both views update automatically. Manage opens Prices & rates with Rates, Daily closes
and Changes tabs. A holding opens directly to its own Daily closes and Changes.
The history lists are paginated, with OHLC, source and revisions expanding inline. Retain
native currency beside security prices, show local observation times without
raw timestamp precision, and suppress empty status messages. Partial FX
observations never masquerade as complete net worth or closing-day values.

History review captures are in `.impeccable/review/history/`, including the
390 × 844 light and 360 × 640 dark price-history page, its corrections view,
and both Asset changes modes. Headless flows cover expansion, mode switching
and appending immutable observations. Desktop captures do not establish Android
native behavior, rendering performance or physical-device TLS behavior.

Home corner actions have localized accessible names and 48 pt touch targets.
Settings uses Sliders and Records uses Import (a page with an inward arrow,
so it never reads as download) beside Calendar. A holding's price history
action is labelled Price history / 价格记录. Assets has a
visible Manage text button. Settings rows use semantic members of the same 24 pt, 1.8 pt
line family: Profile for body profile, Target for daily energy goal, Scale for
goal weight and scale hardware, Watch for Garmin, Server for recognition and
CloudLock for encrypted backups. Icons share the same round strokes. Signed changes use the semantic color roles; balances and unsigned amounts remain neutral.

Weight and body-fat plots use the accent and its 55% step, with the latest
point marked by a dot. Their fixed readout above the line uses the same selection
and accessible description as asset charts. Each chart expands in place, keeping
the selected day. Weight retains its goal line in range and body-fat curves stay
separate by estimation algorithm. Full plots support scrubbing;
mini sparklines pass touches through. Plot motion is unset (instant), and
skeleton shimmer uses a native indefinite loop, stopped when its scope closes,
and rests when reduced motion is enabled.

The December 2026 Warm Editorial Instrument and UX pass adds:
- Bundled Adwaita Sans (`assets/AdwaitaSans-Regular.ttf`) for Display numerals and refined light/dark editorial contrast tokens.
- Inline editing of meal slots/grams/date, money amount/payee/date, and weight/date directly inside Personal Agent capture cards; single-record receipts jump directly to the saved meal, account, or holding. Permanent Main and explicit topics retain their drafts and approvals across transparent context boundaries; the continuous timeline loads earlier display rows without changing the composer, and local search, pending and task directories reopen exact saved items.
- One-tap quick weight logging on Today when no weight is logged today (with auto-focused decimal input), recent payee suggestions and instant error clearing in the manual finance editor, fixed-footer `task_sheet` food editing with per-row macro previews, and full calendar meal date picking beyond 28 days.
- Optional single monthly CNY spending budget (shared Settings/Review explicit-save sheet + Monthly Review calendar-paced progress bar), active-currency-only Review chips, manual FX rate entry and retry on exchange-rate pages, closed-holding realized-return hero headers, anchored Week ↔ Month switching, tappable earlier monthly notes, and single-reading body-fat visibility.
- Polar hit-testing and single continuous clockwise sweep on the Asset Allocation donut ring, relative within-group member bars, Settings access and explicit Save for the Brave Search API key, memory provenance captions, WebDAV configuration removal and backup scope clarity, a Today shortcut and legend on the Records jump calendar, and Scale connecting-state "Find another scale" escape and algorithm lock handling.
- Assets & Review structural modernization: unified retained tap/scrub inspection across all `InspectionPlot` charts without vertical-scroll hijacking, collapsed-state attribution skipping for smooth scrubbing, 7-day padded weekly intake bars with fixed-height readout & Records drill-down, calendar-based manual FX entry and gap recovery on `HistoricalRate`, shared currency/period state across Review Briefing and Chapters, neutral-ink net-worth attribution with bookkeeping separation & Income/Spending/Trend drill-downs, category vs-prior deltas and grouped `spending_page`, 48 pt calendar cells, prior-period Garmin recovery deltas without trailing double hairlines, centered cross-year Review period header with status-bar dissolve, framed Assets totals strip, distinct `Label` group headers, descending CNY value ordering, in-place `"at cost"` disclosure, 6-step `ALLOCATION` palette, `pill_segmented` and ribbon-synced default dimension on Allocation, live-rate FX selector cards, structured tabular snapshot details, and `SheetMode::Detail` trade/balance receipts.
