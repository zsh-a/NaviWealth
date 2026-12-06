# Generated extension examples

These `.nwx` files are generated, compact JSON installation artifacts with
`format: 1`, a manifest, one runtime script and named typed contracts. The
editable manifests, runtime sources, independent TypeScript contracts,
API types and NSH build commands are in the
[extension development guide](../../../extensions/README.md).

## Statement importer example

`ccb-import.nwx` is an installable **建设银行导入** example for the extension-enabled client. Import the package from Settings → AI & extensions → Extensions, review its packaged sample checks, and explicitly grant the file-import permission before enabling it. Then open Import statement, choose 建设银行导入, and select a matching UTF-8 CSV. No extension reads a file merely because it is installed or because a file is shared to the app.

`ccb-statement.csv` is a synthetic representative input using the six prototype rows. The reader accepts this documented header, not arbitrary CCB export variants. It parses the picked CSV (including quoted fields), calculates exact signed minor units, and reports rejected lines. The package's independent install sample is intentionally different from this input. The ordinary review owns payment mapping, ambiguous transfers and refunds, duplicates, and the final write; confirmation is still required. A canceled reversal is skipped in this sample; an unresolved nonzero reversal needs review.

The five valid rows total CNY 806.40 spending and CNY 12,003.12 income. With a new checking account mapped to the card, importing them increases its balance by CNY 11,196.72. Undo removes only the unchanged imported rows, not the mapping or account.

## Caffeine estimate example

`caffeine.nwx` is an installable sample, not a default enabled extension. It asks for the exact `events` → `coffee` kind, limited to today. The owner must grant this dependency pair after installing it. The Today card uses recorded coffee cups multiplied by the editable estimate (default 95 mg per cup), compared with the owner's personal limit (default 250 mg). This is an estimate, not a medical recommendation. The Settings and extension page use bounded native steppers to change those two private settings.

The package's contract samples use two synthetic cups, giving 190 mg; no install preview reads the phone's events or writes its settings. The declared shared-kind unit is `杯` with step 1. Incompatible kinds and counts outside the estimate range are reported instead of inventing a total.

## Spending and budget example

`budget-spending.nwx` is the built-in **消费与预算** feature. Its full page
requests net CNY expense postings for the current month or last seven
calendar days, then displays the exact host total
and the largest ten categories with the full category count. Period taps
retain the selection within the current mount, while every opening requests
fresh ledger data.
Refunds retain their signed values; currency strings never pass through a
floating-point conversion. The extension is also a selectable Review provider.

After granting `propose-records` for the declared `budget` kind, the owner sets a proposed amount with a native
stepper and taps 预览月预算草稿. The host prepares an ordinary budget draft;
this transient proposed amount is not the current ledger budget. The business change
still depends on explicit confirmation. Initial request, button and response
sample contracts exercise the interactive protocol without live device data.

## Portfolio example

`asset-overview.nwx` is the built-in **资产概览** feature, separately granted
`read-portfolio`. Its complete CNY portfolio totals come from the native
valuation service; missing exchange rates explicitly exclude the affected
currencies from those totals, and cost-based holding values are labeled.
Accounts and holdings retain their native currencies and dated sources. The
cash accounts, holdings and liabilities have independent eight-row pages,
complete group totals and previous/next navigation; an unobserved opening
balance is not zero. The allocation page switches type/currency and pages
exact positive convertible members; liabilities and missing FX are excluded
from shares. Native quote-only gain remains distinct from cost fallback.
Tapping an account opens the selected semantic account page when the
independent `read-account-details` grant is approved; otherwise it opens
native recovery. Account balance trends, dated check/transaction pages and
independently mounted account contributions are extension-owned; the native
editors and original receipt workflows remain authoritative. The independently
approved `read-holding-details` grant resolves the selected holding page,
including closed positions; price/trade pages and actual-date sparse charts
are extension-owned, native editors, binding and explicit refresh remain
authoritative. Native unsent asset entry, import, archived accounts,
closed holdings, prices/rates and valuation history/snapshots remain available
from the extension. Version 2.3.0 owns the complete archived-account and
closed-holding lists with exact paged rows and native object detail actions.
The estimated history action resolves the independent `asset-history`
provider. The TSX extension stores no portfolio data and is a selectable
Assets provider.

## Estimated asset history

`asset-history.nwx` is the independently selectable **资产估算历史**
provider. Approve `read-asset-history` and choose **Use for asset history**.
It uses all six calendar periods and the exact original comparison, bounded
chart samples and complete daily/gap pages. The attributed-change detail
uses native exact totals, dated holding/correction rows and owner actions.
Historic estimates and the immutable snapshots provider stay distinct.

## Valuation maintenance

`valuation-maintenance.nwx` is an independent installable **估值维护**
provider. Approve `read-valuation-records`, choose **Use for prices and
rates**, and open valuation source, holding price history or a current FX
link. It presents saved native rate observations, exact OHLC listing/date
groups and complete version pages, and dated audit rows (including prior
binding and baseline provenance). The native rate editor and explicit
refresh remain owner-driven; a holding scope only sees its own archive.
The native prices/rates page remains available.
Version 1.1.0 also serves exact historical FX links from Finance Review and
Asset changes under the same selection. It keeps prior opening evidence,
missing dates, actual observations and next recorded evidence distinct;
the shared native editor is bounded to the invoking date interval.

## Recorded net worth

`recorded-net-worth.nwx` is an independent installable **净值快照** provider.
Approve `read-valuation-snapshots`, choose **Use for net worth snapshots**,
and open Net worth snapshots from either the native Asset changes page or
the Assets extension. Six periods and complete revision/gap pages show
actual saved captures (not reconstructed history). The chart uses the
latest complete actual observations; missing rates leave known partial
values explicit. A selected revision exposes the original paged cash/debt
balances, holdings, quote basis and exchange rates. Subsequent edits cannot
change captured names or amounts. Native recovery is available at any time.

## Health observation example

`health-overview.nwx` is an installable **健康记录** extension. Its full page
requests seven or thirty days of measured weight and nutrition series. The
weight chart leaves unmeasured dates as gaps; nutrition shows logged days,
never zero values for missing days. The owner may separately grant
`propose-records` for the declared `weight` kind. Enter and save a measured
weight (in kilograms), then tap 预览体重草稿; the ordinary capture editor
owns the final confirmation. Granting health reads alone does not enable any
record proposal. Tapping a recent observation opens the declared day
detail page with a fresh scoped query; Back returns to the selected period.
The period and unsaved weight input are transient state, not private storage.

## Today overview example

`today-overview.nwx` is the installable **今日总览** selectable Today tab
provider. Approve the fixed `read-today` permission and one-day
`read-records` scope, then choose it as the Today main page. Its TypeScript
presentation consumes today's native aggregate, dated latest weight, Garmin
state, pending draft summary and a paged confirmed timeline. Owner buttons
open native recording, settings, exact-date detail and device workflows;
the composition node mounts independent Today contributions and event
shortcuts. No script performs a confirmed business write. The native Today
page remains available.

## Records overview example

`records-overview.nwx` is an installable **记录总览** extension and selectable
Records tab provider. The owner grants `read-records` for the declared six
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
actions; new entry, import and supported Garmin range sync are native owner
actions. The package does not write business data. Native Records remains
available without this package.

## Daily checklist example

`daily-checklist.nwx` is an installable **每日清单** extension with its own
versioned `tasks` table. It demonstrates the private data contract without
reading finance or health records: date and completion filters use a declared
composite index, results carry complete counts and pages, and a selected
item has a same-package detail route. Adding, toggling, renaming and deleting
items use explicit owner actions and atomic typed transactions. A duplicate
same-day title cannot overwrite an existing item; renaming changes the key
atomically. The local form, date and pagination state are transient. Typed
rows are retained on disable, included in encrypted backup and readable data
export, and kept or removed according to the owner's uninstall choice.

## Checklist service composition

`daily-checklist.nwx` revision 1.1.0 keeps its existing private task schema and
can optionally publish `daily-status` v1.0.0. The service accepts a day and a
completion flag. The host queries the declared date/status index, projects
only that flag, and provides the complete matching count; task titles and
identities remain private. Its `publish-services` grant is off by default.
`checklist-review.nwx` is a separate installable **清单进度** consumer. Grant
its exact reader/provider pair as well, then open its page to compare pending
and completed counts for a selected date. Revoking either grant suspends the
consumer without deleting the checklist or creating duplicate data. The
consumer calls the versioned contract through the standard typed Query bus.

## Activity journal example

`activity-journal.nwx` is an installable **记录活动** extension. It asks for
`observe-events` for record confirmation and statement import completion only.
An actual confirmed save or import produces a metadata-only suggestion on
Today. The owner reviews and applies one private-table insert containing the
occurrence day, category and record/row count. No amount, meal, weight value,
account identity or imported transaction enters this handler. History uses
its own typed table, date index, category filter and paging; it remains
readable when the observer grant is revoked. Pending suggestions expire on
Undo, revocation, backgrounding or restore and are never replayed.

## AI review note example

`review-note-ai.nwx` is an installable **AI 复盘笔记** extension. Grant
`model-tasks`, enter a short personal reflection and tap the generation
action. Native review displays the exact prompt, input and configured model
destination; cancel sends nothing. A checked title, summary and next action
appear on the extension page and in saved conversation history. Grant
`propose-records` separately to prepare an ordinary note draft on a later
tap. The draft still needs explicit save, and Undo uses the normal record
path. Install previews use synthetic data and never contact the model.

## Picked text note example

`file-note-import.nwx` is an installable **文件笔记导入** extension.
Grant `file-tasks` to choose one TXT or Markdown document up to 8 KiB.
Native review identifies the extension and file boundary before opening the
system picker. The file name and preview appear in the current page after
validation; no note is saved by selecting it. A short single-line note that
satisfies the native note limits can be proposed under a separate
`propose-records` grant. Only ordinary Confirm and save commits the note,
and Undo works through the normal record path. The extension retains the
selection temporarily; preview samples contain synthetic text, and no
arbitrary filesystem access is granted.

## Public reference search example

`public-reference-search.nwx` is an installable **公开资料查阅**
extension. Configure the existing Brave Search connection, grant
`source-tasks`, enter a public query and tap the search action. The native
review displays the actual query and fixed provider destination; cancel
sends nothing. The extension displays up to five bounded, unverified
public-source leads with inert source URLs. Editing the query invalidates
the earlier result. Selection, results and query are transient, not saved
as records or facts. No provider key or general network primitive is
available to the script; package samples never contact the provider.

## Review overview example

`review-overview.nwx` is the installable **回顾总览** first-party Review
provider. Grant `read-review` for the declared finance, health, events and
notes sections and choose **Use as main page · Review**. The TypeScript
page selects calendar weeks/months and currency, displays complete
domain-calculated summaries and same-package Finance, Body and Events
detail pages, with exact monthly cash flow, category comparisons, marked
health calendar and daily event charts. Expense categories and measured
calendar days open native confirmed record detail workflows. The expanded
finance detail declaration enables complete paged category and attribution
breakdowns and native budget, trend, rate, holding and transaction actions
at the selected period. Expanded health detail access supports 30/90-day
weight and algorithm-specific body-fat curves, native chart inspection,
Garmin coverage, recovery counts and exact-period sync actions. Expanded event
detail access pages all visible event kinds and original records at the
selected dates; a separate event association declaration enables native
measured sleep comparisons by event log presence, not causal inference.
The extension mounts other independent Review contributions at the same
selected period. Notes lists the complete original dated text and opens the
native exact-day editor. AI reading uses a separately expanded Review grant
for typed status, paged fact-filled content, citations and follow-up actions;
native consent, cancellation, exact-date notes and unsent questions remain
owner actions. Native Review
can be restored from the tab. No scripts
recalculate accounting truth, invent missing measurements or call a
model while rendering the overview.

## Native controls and state

A package declares a control in a `settings` or `extension-page` view, for example:

```json
{
  "type": "control",
  "control": {
    "key": "limitMg",
    "label": "每日个人上限",
    "value": 250,
    "spec": { "type": "stepper", "min": 50, "max": 1000, "step": 25, "unit": "mg" }
  }
}
```

The native host owns the interaction. A control edits one unique, safe key in
its binding; its displayed primitive value must match that key if present. An
absent key can offer its declared initial value. The default `storage` binding
is a persisted preference, read using `api.storage.get(key)`. Set
`binding: "state"` for a temporary page input, read using `api.state[key]`.
The script need not return any write. Install and update previews show values
without active controls.

| `spec.type` | `value` | Additional fields |
|---|---|---|
| `stepper` | Integer | `min`, `max`, `step` (aligned bounded integers), optional `unit` |
| `chips` | Choice key string | `options` (1–8 distinct `{value,label}` entries) |
| `toggle` | Boolean | None |
| `date` | Civil date string | `min`, `max` (`YYYY-MM-DD`, between 1900 and 2100) |
| `text` | Single-line string | `max_chars` (1–400), optional `allow_empty` |

Settings and extension pages accept only the currently mounted descriptor.
Changing (or revoking) the package or its input grant, navigating away, or a
newer storage value makes an old action invalid. There are no script
callbacks, cross-namespace writes or business record writes in these controls.
Separate `button` nodes dispatch accepted action identities to the script;
host requests and drafts are checked independently.
