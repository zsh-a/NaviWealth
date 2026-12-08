# Generated extension examples

These `.nshpkg` installation artifacts are generated from independent TypeScript
packages under [`extensions/`](../../../extensions/README.md). The NSH package library signs the compiled named module and business
manifest asset (or empty source for metadata-only packages). Public verification
roots are recorded in `roots.json`; private keys are never committed.
Owners review identity, capabilities and trust before
installing; review does not execute module code. Only maintained user-facing
packages are distributed here. The four tab providers, valuation
maintenance and basic statement import are embedded by the production client; all other installers are
Store downloads or file imports. Generic capability tests use independent test
fixtures. Do not edit generated installers by hand.

## Statement importer example

`statement-importers.nshpkg` is the offline bundled parser for Alipay, WeChat
Pay, CMB credit cards and generic statement tables. It uses the same signed
handler and native confirmation flow as optional readers.

`ccb-import.nshpkg` is an installable **建设银行导入** example for the extension-enabled client. Import the package from Settings → AI & extensions → Extensions, review its manifest and explicitly grant the file-import permission before enabling it. Then open Import statement, choose 建设银行导入, and select a matching UTF-8 CSV. No extension reads a file merely because it is installed or because a file is shared to the app.

`ccb-statement.csv` is a synthetic representative input using the six prototype rows. The reader accepts this documented header, not arbitrary CCB export variants. It parses the picked CSV (including quoted fields), calculates exact signed minor units, and reports rejected lines. The independent compiled-module test sample is intentionally different from this input. The ordinary review owns payment mapping, ambiguous transfers and refunds, duplicates, and the final write; confirmation is still required. A canceled reversal is skipped in this sample; an unresolved nonzero reversal needs review.

The five valid rows total CNY 806.40 spending and CNY 12,003.12 income. With a new checking account mapped to the card, importing them increases its balance by CNY 11,196.72. Undo removes only the unchanged imported rows, not the mapping or account.

## Portfolio example

`asset-overview.nshpkg` is the built-in **资产概览** feature, separately granted
`read-portfolio`. Its complete CNY portfolio totals come from the native
valuation service; missing exchange rates explicitly exclude the affected
currencies from those totals, and cost-based holding values are labeled.
Accounts and holdings retain their native currencies and dated sources. The
cash accounts, holdings and liabilities have independent eight-row pages,
complete group totals and previous/next navigation; an unobserved opening
balance is not zero. The allocation page switches type/currency and pages
exact positive convertible members; liabilities and missing FX are excluded
from shares. Native quote-only gain remains distinct from cost fallback.
Tapping an account opens the authorized semantic account provider under the
independent `read-account-details` grant; otherwise the shell offers recovery. Account balance trends, dated check/transaction pages and
independently mounted account contributions are extension-owned; the native
editors and original receipt workflows remain authoritative. The independently
approved `read-holding-details` grant resolves the selected holding page,
including closed positions; price/trade pages and actual-date sparse charts
are extension-owned, native editors, binding and explicit refresh remain
authoritative. Native unsent asset entry and import, plus extension-owned archived accounts,
closed holdings, prices/rates and valuation history/snapshots remain available
from the extension. Version 2.3.0 owns the complete archived-account and
closed-holding lists with exact paged rows and native object detail actions.
The estimated history action resolves the independent `asset-history`
provider. The TSX extension stores no portfolio data and is the default Assets provider.

## Estimated asset history

`asset-history.nshpkg` is the optional **资产估算历史** provider with `read-asset-history`.
It uses all six calendar periods and the exact original comparison, bounded
chart samples and complete daily/gap pages. The attributed-change detail
uses native exact totals, dated holding/correction rows and owner actions.
Historic estimates and the immutable snapshots provider stay distinct.

## Valuation maintenance

`valuation-maintenance.nshpkg` is the bundled default **估值维护** provider with
`read-valuation-records`. Open valuation source, holding price history or a current FX
link. It presents saved native rate observations, exact OHLC listing/date
groups and complete version pages, and dated audit rows (including prior
binding and baseline provenance). The native rate editor and explicit
refresh remain owner-driven; a holding scope only sees its own archive.
Version 1.1.0 also serves exact historical FX links from Finance Review and
Asset changes under the same selection. It keeps prior opening evidence,
missing dates, actual observations and next recorded evidence distinct;
the shared native editor is bounded to the invoking date interval.

## Recorded net worth

`recorded-net-worth.nshpkg` is the optional **净值快照** provider.
Open Net worth snapshots from the asset-history or Assets provider. Six periods and complete revision/gap pages show
actual saved captures (not reconstructed history). The chart uses the
latest complete actual observations; missing rates leave known partial
values explicit. A selected revision exposes the original paged cash/debt
balances, holdings, quote basis and exchange rates. Subsequent edits cannot
change captured names or amounts.

## Today overview example

`today-overview.nshpkg` is the bundled default **今日总览** provider with the fixed
`read-today` permission and one-day `read-records` scope. Its TypeScript
presentation consumes today's native aggregate, dated latest weight, measured
sleep and energy expenditure, pending draft summary and a paged confirmed timeline. Owner buttons
open native recording, settings and exact-date detail;
the composition node mounts independent Today contributions and event
shortcuts. No script performs a confirmed business write.

## Records overview example

`records-overview.nshpkg` is the bundled default **记录总览** provider. Its `read-records` grant covers the declared six
record kinds and a rolling 3660-day window, with explicit `day_index` access.
The confirmed timeline queries at most 366 calendar days at a time, with
kind and text filters, complete daily summaries and paged results. A monthly
calendar includes empty days; the same-package focused day steps to adjacent
matching records. Pending draft metadata remains separately pinned across
dates and filters. The semantic Records day entry allows native Today and
Review to open this provider at the exact date. A selected row requests its
exact identity through `record` on the
package's detail route. Amounts retain native currencies and exact minor
units, missing Garmin observations remain absent, and draft rows expose only
status and count, never unsent input. Actions open the existing native review,
detail, editor or deletion confirmation according to the host's supported
actions; new entry and import use native owner workflows. Saved Garmin days
open the optional Garmin feature or the native read-only receipt. The package
does not write business data.

## Review overview example

`review-overview.nshpkg` is the bundled default **回顾总览** provider with `read-review`
for the declared finance, health, events and notes sections. The TypeScript
page selects calendar weeks/months and currency, displays complete
domain-calculated summaries and same-package Finance, Body and Events
detail pages, with exact monthly cash flow, category comparisons, marked
health calendar and daily event charts. Expense categories and measured
calendar days open native confirmed record detail workflows. The expanded
finance detail declaration enables complete paged category and attribution
breakdowns and native budget, trend, rate, holding and transaction actions
at the selected period. Expanded health detail access supports 30/90-day
weight and algorithm-specific body-fat curves, native chart inspection,
measured sleep and energy expenditure comparisons with exact recovery counts. Expanded event
detail access pages all visible event kinds and original records at the
selected dates; a separate event association declaration enables native
measured sleep comparisons by event log presence, not causal inference.
The extension mounts other independent Review contributions at the same
selected period. Notes lists the complete original dated text and opens the
native exact-day editor. AI reading uses a separately expanded Review grant
for typed status, paged fact-filled content, citations and follow-up actions;
native consent, cancellation, exact-date notes and unsent questions remain
owner actions. No scripts
recalculate accounting truth, invent missing measurements or call a
model while rendering the overview.

## AFU-WL scale

`afu-wl-scale.nshpkg` is an optional Store extension for foreground Bluetooth
measurement. The manifest declares the reviewed GATT profile and independent
BLE and measurement-draft grants. The TypeScript package recognizes the
device, implements its packet protocol and owns the measurement and settings
pages. The host retains confirmed health evidence and estimates body
composition from normalized measurements; it does not contain AFU-WL
transport or packet logic.

## Garmin health

`garmin-health.nshpkg` is an optional Store package with its own dashboard,
dated health page, Today/Review and Settings contributions. The TypeScript
integration handler owns provider authentication, API protocol, parsing, sync
and backfill. The host provides generic declared-origin transport, credentials,
task leases and atomic source-tagged health observation writes. Independent
`run-integration`, `write-health-observations` and health-read grants are
reviewed locally. The current installer requires NaviWealth 0.31.27.

## Native controls and state

Settings and full-page components own their controls and local signals.
Controls read their current private settings from reactive module data.
An explicit current owner action calls
`NativePages.setPreference(extension, scope, key, value, expected)` with the
exact previous stored value (null only for an absent key). The host checks
scope, permissions, staleness and storage bounds, then commits the private key
and audit atomically. No package code runs in install review. Page filters
and temporary proposed values use local signals and are not backed up.

See the [TypeScript development guide](../../../extensions/README.md) for the
native query, command, preferences and named export contracts. All generated
installers and metadata-only packages use the same standard binary NSH package format.
