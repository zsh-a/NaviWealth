---
name: NaviWealth
description: "Porcelain & Ink — a personal journal for Android."
colors:
  action: "#4055A5"
  action-pressed: "#324483"
  on-action: "#FFFFFF"
  accent: "#4055A5"
  accent-ink: "#35498E"
  accent-soft: "#EAEFFC"
  canvas: "#F7F8FA"
  surface: "#FFFFFF"
  surface-2: "#EFF1F5"
  group: "#FFFFFFE8"
  sunken: "#EBEEF2"
  line: "#E3E6EB"
  line-strong: "#C7CAD4"
  ink: "#171A21"
  body: "#353B45"
  muted: "#606978"
  faint: "#8B8F9B"
  dock: "#F5F8FDB0"
  dock-selection: "#D5DEF5D6"
  on-glass-muted: "#30394A"
  money-mark: "#5268B3"
  meal-mark: "#AF632C"
  body-mark: "#25816C"
  event-mark: "#81659F"
  money-mark-dark: "#AFC0FF"
  meal-mark-dark: "#F1B47F"
  body-mark-dark: "#78CEB0"
  event-mark-dark: "#C6ABEC"
  gain: "#B12D47"
  loss: "#096646"
  gain-dark: "#FF97AA"
  loss-dark: "#75D8AD"
  danger: "#A2382F"
  danger-soft: "#F7E6E4"
  caution: "#7A520B"
  caution-soft: "#F6EDDB"
  positive: "#16694A"
  positive-soft: "#E1EFE8"
  track: "#DFE1E8"
  media-mask: "rgba(5, 5, 6, 0.64)"
  action-dark: "#455CA8"
  action-pressed-dark: "#374B92"
  accent-dark: "#AAB9FF"
  accent-ink-dark: "#B8C6FF"
  accent-soft-dark: "#252E48"
  canvas-dark: "#101216"
  surface-dark: "#191C22"
  surface-2-dark: "#22262E"
  group-dark: "#191C22F5"
  sunken-dark: "#13161A"
  line-dark: "#2A2F38"
  line-strong-dark: "#414752"
  ink-dark: "#F1F3F7"
  body-dark: "#D2D7DE"
  muted-dark: "#A4ADBD"
  faint-dark: "#747B89"
  dock-dark: "#222B3BC9"
  dock-selection-dark: "#2D3B58CE"
  on-glass-muted-dark: "#DCE3F0"
  danger-dark: "#F0ADA3"
  danger-soft-dark: "#2A1715"
  caution-dark: "#E9C98F"
  caution-soft-dark: "#2A2314"
  positive-dark: "#9AD8BB"
  positive-soft-dark: "#13261E"
  track-dark: "#292D37"
typography:
  display: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "48px", lineHeight: "56px", fontWeight: 400, letterSpacing: "-1.3px" }
  report: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "38px", lineHeight: "46px", fontWeight: 400, letterSpacing: "-1px" }
  lead: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "34px", lineHeight: "42px", fontWeight: 400, letterSpacing: "-0.9px" }
  largeTitle: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "28px", lineHeight: "36px", fontWeight: 600 }
  title: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "19px", lineHeight: "25px", fontWeight: 560 }
  figure: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "22px", lineHeight: "28px", fontWeight: 400, letterSpacing: "-0.3px" }
  headline: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "17px", lineHeight: "23px", fontWeight: 560 }
  amount: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "16px", lineHeight: "22px", fontWeight: 520 }
  body: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "15px", lineHeight: "22px", fontWeight: 400 }
  callout: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "15px", lineHeight: "21px", fontWeight: 500 }
  subhead: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "13px", lineHeight: "18px", fontWeight: 400 }
  label: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "12px", lineHeight: "16px", fontWeight: 600, letterSpacing: "0.2px" }
  caption: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "13px", lineHeight: "18px", fontWeight: 400 }
rounded:
  sheet: "28px"
  dock: "28px"
  composer: "26px"
  card: "16px"
  control: "15px"
  well: "14px"
  field: "12px"
  thumb: "12px"
  compact: "11px"
  badge: "6px"
  pill: "999px"
spacing:
  step: "4px"
  related: "8px"
  row: "12px"
  card: "16px"
  gutter: "20px"
components:
  button-primary: { backgroundColor: "{colors.action}", textColor: "{colors.on-action}", rounded: "{rounded.control}", height: "50px", padding: "0px 22px" }
  button-tonal: { backgroundColor: "{colors.surface-2}", textColor: "{colors.ink}", rounded: "{rounded.control}", height: "50px", padding: "0px 22px" }
  button-secondary: { backgroundColor: "{colors.surface-2}", textColor: "{colors.ink}", rounded: "{rounded.control}", height: "50px", padding: "0px 22px" }
  button-ghost: { textColor: "{colors.ink}", rounded: "{rounded.control}", height: "50px", padding: "0px 22px" }
  button-danger: { backgroundColor: "{colors.danger-soft}", textColor: "{colors.danger}", rounded: "{rounded.control}", height: "50px", padding: "0px 22px" }
  button-media: { backgroundColor: "{colors.media-mask}", textColor: "{colors.on-action}", rounded: "{rounded.control}", height: "50px", padding: "0px 22px" }
  field: { backgroundColor: "{colors.surface-2}", textColor: "{colors.ink}", typography: "{typography.body}", rounded: "{rounded.field}", height: "52px", padding: "0px 16px" }
  chip-selected: { backgroundColor: "{colors.accent-soft}", textColor: "{colors.accent-ink}", rounded: "{rounded.pill}", height: "38px", padding: "0px 16px" }
  group: { backgroundColor: "{colors.group}", textColor: "{colors.ink}", rounded: "{rounded.card}", padding: "{spacing.card}" }
  dock: { backgroundColor: "{colors.dock}", textColor: "{colors.on-glass-muted}", rounded: "{rounded.dock}", height: "56px", padding: "{spacing.step}" }
  dock-selected: { backgroundColor: "{colors.dock-selection}", textColor: "{colors.accent-ink}", rounded: "{rounded.pill}", height: "48px" }
  pencil: { backgroundColor: "{colors.action}", textColor: "{colors.on-action}", rounded: "{rounded.pill}", size: "52px" }
---

# Design System: NaviWealth

## Overview

**Creative North Star: "Porcelain & Ink"**

A purchase and a meal belong on the same journal page. Put each amount beside the entry it describes. Use dates, generous margins and fine rules to separate days. Keep the page bright in daylight and charcoal after dark.

Use a stronger boundary when a decision is pending. An editable proposal has a frame and one clear way to save. Its receipt returns to the quieter rhythm of the conversation.

**Key Characteristics:**

- Open rows with aligned amounts and dates.
- Regular-weight Adwaita numerals with quieter units.
- Indigo actions, softly tinted selections and a separate pencil for writing.

## Colors

The tokens describe the default **Iris** theme. A `-dark` suffix gives the night value; unchanged roles share one token. [Rust tokens](src/ui/theme.rs) drive the [design bridge](src/ui/design.rs) and match the base roles in [theme.json](theme.json). Use the active palette in Rust and the [shared SDK](../../extensions/sdk/ui.tsx) in TSX. Jade, Parchment, Terracotta and Graphite keep their own colors and ambient fields. Theme and Light / Dark / System are independent choices.

- **Indigo:** use `action` with white `on-action` for the main commitment. Use `accent` for marks and `accent-ink` for links or selected labels on `accent-soft`. In dark appearance the action stays deep while the glyph brightens.
- **Porcelain and charcoal:** read on `canvas`; use `surface` for objects, `surface-2` for quiet controls and fields, and `sunken` for pressed rows. Separate rows with `line`. Use `ink` for titles and amounts, `body` for prose and `muted` for readable context. Reserve `faint` for decoration or inactive controls.
- **Status:** pair amber caution, red danger and green success with words or symbols. Use the matching soft fill when the state needs a background. Keep ordinary text and dock labels at least 4.5:1 against their tested backgrounds.

**The Signed Amount Rule.** Keep absolute balances neutral. Give a change its sign and label even when colored. Market direction uses the dedicated gain and loss roles: red for a rise, green for a fall.

## Typography

Use bundled [Adwaita Sans](assets/AdwaitaSans-Regular.ttf) with system sans fallback for Chinese and other scripts. Frontmatter sizes are NSH logical points expressed as CSS pixels for previews. Apply the native font scale at runtime.

- **Display** leads a page with one number. **Report** anchors a chart readout. **Lead** pairs two daily figures or anchors a detail. **Figure** compares several values. Use tabular digits and reserve negative tracking for these four roles; tightening Chinese titles can wrap their last character.
- **LargeTitle** names the page; **Title** names a sheet, date range or empty state. Use **Headline** for rows and sections, **Body** and **Callout** for prose and controls. **Subhead** and **Caption** carry metadata and units; **Label** marks compact field names.
- Align whole amounts, smaller decimals and units on one baseline when using a split figure. Expose the complete value and currency as one accessible label. Keep grouped money, exact signs and two decimal places. Compact journal rows use unambiguous symbols (−¥68.00, +US$100.00); a currency code can lead the digits in a native detail (+USD 100.00). Keep decimal input ungrouped. Quantity and unit prices may need six decimal places.

**The Missing Value Rule.** Show an unknown as a dash or a short explanation. Leave a gap in a trend. Only a confirmed zero deserves a zero.

## Layout

Use one vertical reading column on the phone. Work in 4 pt steps with 20 pt page gutters and a 16 pt standard group inset. Line up titles and values with the page and start inset dividers at the row title. Let long text grow vertically and stack amounts before sacrificing precision.

- Today pairs spending and intake when width divided by font scale is at least 350 pt, scale is at most 1.2× and the full monetary value fits. Otherwise stack them. On both Today and Records, keep the time rail aligned. If the name and exact amount would compete for width, give the name its own line and pair the meal slot or account with a trailing value below it.
- Review keeps the week/month switch in the tab header from 340 pt of scaled width. When placed beside the period, move it below the date range under 420 pt or for long titles. Keep the status caption below the dates.
- The shell owns safe areas, Back, the dock and overlays. Signed tab providers own headings, actions, scroll content and page insets. Full pages need no provider frame; contributions retain attribution. Keep the final row clear of the dock by 16 pt beyond its full bottom inset.

## Elevation & Depth

**The Reading Plane Rule.** Keep figures, timelines and charts flat. Draw a boundary around a task or a related group of controls, not around every fact.

[Native materials](src/ui/material.rs) give groups a matte face and a half-point edge. The default page has no ambient light field. The dock and pencil each sample the content behind their own silhouette (16 pt blur, 1.55× saturation). A bright inner edge, translucent middle and cooler base follow the curve. The dock tokens above describe the middle tint and the base of the selection lens. A press raises the lens 1.5 pt and enlarges it by 8.5% without moving the labels or adding a second blur.

A primary press settles from the action shadow to a contact shadow. Reserve the denser floating finish for overlapping surfaces such as the composer. Sticky dates must stay legible over passing rows; dialogs use a dense face above a scrim. Use the media mask behind white controls on photos.

## Shapes

Use a capsule for the dock and continuous corners on sheets, the composer and task groups. Regular buttons have softly squared corners; compact SDK actions and chips are round-ended. Keep icon buttons circular. Use the shared [line glyphs](src/ui/icons.rs) on a 24 pt grid with 1.8 pt round strokes, visible labels for tabs and localized accessible names for actions.

### App mark: Threshold · 门径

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

## Components

### Navigation and motion

The [dock](src/pages/dock.rs) holds Today, Records, Assets and Review in one native tab list. Keep all four 19 pt glyphs and 12 pt labels visible while scrolling. The bar starts at 56 pt, grows with the text scale, and sits 14 pt above the safe area, with a 10 pt gap to the 52 pt primary pencil. The pencil opens Personal Agent with the composer focused. Settings remains a corner action on every tab.

A drag moves the lens within each tab. Each boundary crossing gives one tick and a horizontal spring impulse proportional to finger speed. The optical layer settles even if the finger stops mid-drag. Release commits the destination. Taps and keyboard selection remain native. Re-tapping the active tab returns to the top. Retain each tab’s scroll position and exclude hidden pages from touch and accessibility during the 120 ms exit and 180 ms entrance. Back dismisses the current task first; on Records it clears local context before returning to Today.

Use 120 ms for color feedback, 180 ms for control changes and 300 ms for reveals. Buttons and chips press to 98%, icon buttons to 96%. Under reduced motion skip the press spring, lens lift and dock travel, and show results without staged movement. Show the true first value immediately.

### Controls, fields and sheets

- **Actions:** use one primary per decision. Native small, medium and large buttons have minimum heights of 38, 50 and 56 pt. Tonal and secondary controls share the quiet edged face; ghost actions recede. Use danger for destructive actions and the media variant over photos. Keep 48 pt touch targets for compact actions. Keyboard focus uses a 2 pt ink outline; disabled primary actions use faint on sunken.
- **Choices:** underline the selected Records filter. Use a soft accent fill for selected chips. Use the SDK `PillSwitch` for short period choices, with a raised selection on a recessed track. Use shared action icons for search, import, calendar and navigation.
- **Fields:** keep the label visible above the recessed field. Focus changes the fill to surface and the edge to the active accent. Use a decimal keypad for amounts and measurements; balance fields also need a minus sign. Put a specific error and an alert glyph beside the affected input. Filter long account or category lists in the same sheet. In a form scroll, a control acts on the first tap with the keyboard open. Tapping empty space or dragging dismisses the keyboard.
- **Tasks:** push sustained reading and management pages. Use a Compact, Detail or Editor task sheet for a bounded choice, receipt or edit. Keep the title and footer fixed above the keyboard while only the body scrolls. Back from a nested picker returns to the draft. Guard unsaved edits and destructive actions; offer Undo beside the result when available.
- **Dates:** use the shared calendar and SDK `DateField` with named dates, record marks and disabled out-of-range days. Jumping to a day takes one tap. Saving a date requires confirmation.

### Daily journal and reports

- **Today:** show the civil date and outstanding reviews first. On first use without a model, offer setup and direct statement-file import. With a model, offer the first entry. For returning users, put text and photo capture above the paired figures. Keep pace and goal information compact, macros expandable and body facts dated. When intake has a full row, put goal setup beside the figure. Link the full-day count to Records. Show up to three recent entries on the same time rail, without repeating a weigh-in already shown above.
- **Records:** pin pending drafts independently of saved totals. Keep the kind filter pinned above sticky dates. Focus search on open; expand period choices on demand. Show time, a category mark and the exact amount in each row. For a single unfiltered entry omit the redundant day total; filtered results retain their full-day context. Align time, title, metadata and signed amounts; resolve meal photos locally. Retain active filters across day jumps. On a single day, keep Search and More in the title bar. Put the calendar and date between two fixed previous/next record-day targets. Put All dates inside the calendar. Omit the repeated day heading, cross-day options and end marker. Empty days are selectable and offer an entry for that date; an unfiltered empty timeline also offers statement import.
- **Assets:** start an empty portfolio with New account and Import statement. Distinguish an unset balance from a confirmed zero. Lead with net worth and dated change. Draw the trend from two complete days; scrubbing replaces the headline, date and comparison together. Return to the latest value in one tap. When inspecting the past, label the current accounts and allocation separately. Full history opens at the inspected date without narrowing the range. Show its closing amount once, with the end value secondary when different. Name the start of the range instead of offering a comparison with itself. Change sources and snapshot details each push one level; either Back returns to the same range, cursor and scroll position. Distinguish estimates from saved snapshots. Show asset/debt totals when there is debt. A tapped allocation group opens its members with the same dimension selected. Reserve ribbons for multiple groups and Sankey flows for actual splits; show a single group’s members directly. Align cash, holding and debt rows. Preserve native currencies, dated price sources, cost fallback, unchecked balances and missing FX links. Keep closed holdings, inactive accounts and valuation tools reachable below the list.
- **Account details:** date the first balance and draw the curve from that observation once a second day exists. Compare with 30 days ago only when both endpoints are known. In check history, put the signed adjustment below the measured balance. Show the check date separately if it differs from the effective date. Link the row to the original entry.
- **Trends:** draw measured segments in the active accent. Keep gaps for missing observations unless the series explicitly links observations. Omit matching high and low labels on a flat series without moving the plot. In the body report, show a lone weigh-in with its date instead of an empty chart or an implied change.
- **Review:** use one period across the report and its details. Link spending, net-worth change, intake and weight to their evidence. Switch between observed series above one interactive daily plot. Use full tint for the selected day, dots for missing days and a short bar for measured zero. Place the dated value between adjacent-day controls. It opens that day’s records; the period figure opens the corresponding report with the inspected date selected. Name a lone missing metric; collapse several missing metrics together without losing their detail routes. Show coverage and matching elapsed-day comparisons where available. Put factual highlights, notes and events before the optional reading. The owner requests the reading; the host supplies every figure and its calculation link.
- **Inspection:** horizontal scrubbing, tapping and keyboard stepping update the same dated readout. Keep selection after release and leave vertical scroll to the page. Static sparklines pass touches through. Keep isolated points visible and body-fat curves separate by algorithm. Use the allocation ramp for distributions and dim unrelated paths when inspecting a flow.

### Proposals, receipts and recovery

- **Personal Agent:** keep the thread and current model or running state in the header. Owner messages have a tonal bubble; assistant prose uses the available width. Preserve the reading anchor when loading earlier messages. Keep Main permanent and make topic creation explicit. Return search results, pending actions and receipts to their source. Without a model, offer statement import and show the favorite-meal shortcut when there are saved meals. Suggestions fill only an empty draft and leave Send to the owner.
- **Composer:** grow from 48 to 120 pt above the keyboard, with photo and attachment actions, up to four images, and Stop in place of Send during a task. On a short conversation viewport, prioritize actions over the starter hint. The attachment menu keeps local actions available. When a draft needs a model, show the unsent state and a setup action inside the composer. Preserve the draft across navigation. Show an editable, removable date next to a message started from a specific day; repeat it on the submitted message and when logging a favorite. Name the destination and data in consent. A failure keeps the draft with a cause and a recovery action.
- **Proposal:** group editable rows, evidence and blockers in the conversation. Keep date choices in the common calendar and portion errors with the named food. Done updates only the draft and identifies the fields the owner changed. When a proposed date differs from the selected one, offer both dates on that row before enabling Save. Keep discard and revision quiet. Enable **Confirm and save** only when the entire batch is ready. Replace the editor with a receipt, View and guarded Undo; leave the conversation open. Saving a memory is a separate decision.
- **Saved records:** show identity, date, provenance and exact values before Edit. Link related meals and transactions. For a weigh-in, show only the available measurements. Keep the captured profile and impedance under measurement details. In a meal edit, put the foods and portion controls before the nutrient breakdown. Show energy once per food, add a total for multiple foods, and repeat it on Save only when the label fits on one line. Keep account checks and trade effects explicit before saving; posted edits and deletions require deliberate actions. For statement review keep selection stable across filters, show unresolved and selected counts in the fixed footer and route an empty selection to the next unresolved account or transaction. Keep possible duplicates unselected until explicitly approved. Distinguish queued receipts, duplicates and saved transactions in feedback.
- **Settings:** lead with actionable problems, then Records & goals, Personal Agent, Extensions & devices, and General. Use one plain line icon per settings row. Align current values with their labels and move long values below them. Keep optional setup and backup suggestions beside the relevant control. List core providers in dock order with their version and any exception. Manage them from details. Keep add-on switches separate from the detail target and review permissions before installation. Keep privacy and recovery guidance by the relevant control. On a browse-only Store build, offer package import rather than download actions. Save validated credentials explicitly. Show each capture channel’s permission and running state separately. Preview restore impact before destructive confirmation.
- **Devices:** show actual connection, stable weight and composition stages. Preserve measurement date, method and captured profile. Distinguish experimental algorithms and incomplete readings. Offer retry, another device or explicit weight-only saving where applicable.

## Do's and Don'ts

### Do

- **Do** put the record, date and amount together so the owner can check a result at a glance.
- **Do** keep an explicit path from a summary to its evidence and from a saved record to its editor.
- **Do** check Chinese and English, light and dark, narrow layouts, larger text and reduced motion.

### Don't

- **Don't** count unconfirmed drafts in totals or make a proposal look saved.
- **Don't** shrink or truncate an exact amount to keep two columns.
- **Don't** make color, a hidden gesture or an unlabeled icon the only way to understand an action.
