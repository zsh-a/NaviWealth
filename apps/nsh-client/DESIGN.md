---
name: NaviWealth
description: "Mineral Ink — a personal journal for Android."
colors:
  action: "#304DB2"
  action-pressed: "#233B90"
  on-action: "#FFFFFF"
  accent: "#304DB2"
  on-accent: "#FFFFFF"
  accent-ink: "#273F96"
  accent-soft: "#E9EFF9"
  canvas: "#F3F5F9"
  surface: "#FFFFFF"
  surface-2: "#F6F8FB"
  group: "#FFFFFF94"
  sunken: "#F0F3F7"
  line: "#E6E9ED"
  line-strong: "#C9D2DE"
  ink: "#182331"
  body: "#354558"
  muted: "#59687B"
  faint: "#8B8F9B"
  dock: "#FFFFFFBD"
  dock-selection: "#E9EFF9BF"
  on-glass-muted: "#3F4A5C"
  money-mark: "#304DB2"
  meal-mark: "#AF632C"
  body-mark: "#265E61"
  event-mark: "#81659F"
  money-mark-dark: "#AFC0FF"
  meal-mark-dark: "#F1B47F"
  body-mark-dark: "#88D3CE"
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
  action-dark: "#4059B4"
  action-pressed-dark: "#34499A"
  accent-dark: "#A6B6FF"
  on-accent-dark: "#0A0E16"
  accent-ink-dark: "#B8C6FF"
  accent-soft-dark: "#2A3964"
  canvas-dark: "#0A0E16"
  surface-dark: "#1C2431"
  surface-2-dark: "#263142"
  group-dark: "#1C2431B8"
  sunken-dark: "#111722"
  line-dark: "#313C4E"
  line-strong-dark: "#435365"
  ink-dark: "#EDF1F6"
  body-dark: "#D2D7DE"
  muted-dark: "#B4C0D2"
  faint-dark: "#747B89"
  dock-dark: "#1C2431BD"
  dock-selection-dark: "#2A3964BF"
  on-glass-muted-dark: "#D2DAE8"
  danger-dark: "#F0ADA3"
  danger-soft-dark: "#2A1715"
  caution-dark: "#E9C98F"
  caution-soft-dark: "#2A2314"
  positive-dark: "#9AD8BB"
  positive-soft-dark: "#13261E"
  track-dark: "#292D37"
typography:
  display: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "48px", lineHeight: "56px", fontWeight: 500, letterSpacing: "-1.3px" }
  report: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "38px", lineHeight: "46px", fontWeight: 500, letterSpacing: "-1px" }
  lead: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "34px", lineHeight: "42px", fontWeight: 500, letterSpacing: "-0.9px" }
  largeTitle: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "30px", lineHeight: "38px", fontWeight: 600 }
  page-title: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "22px", lineHeight: "29px", fontWeight: 600 }
  title: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "19px", lineHeight: "25px", fontWeight: 560 }
  figure: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "24px", lineHeight: "30px", fontWeight: 500, letterSpacing: "-0.3px" }
  headline: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "17px", lineHeight: "23px", fontWeight: 560 }
  amount: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "16px", lineHeight: "22px", fontWeight: 520 }
  body: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "15px", lineHeight: "22px", fontWeight: 400 }
  callout: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "16px", lineHeight: "22px", fontWeight: 500 }
  subhead: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "14px", lineHeight: "20px", fontWeight: 400 }
  label: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "14px", lineHeight: "20px", fontWeight: 600 }
  caption: { fontFamily: "Adwaita Sans, sans-serif", fontSize: "13px", lineHeight: "18px", fontWeight: 400 }
rounded:
  sheet: "32px"
  dock: "28px"
  composer: "28px"
  card: "22px"
  control: "999px"
  group: "16px"
  well: "12px"
  field: "12px"
  thumb: "12px"
  compact: "10px"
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
  button-tonal: { backgroundColor: "{colors.accent-soft}", textColor: "{colors.accent-ink}", rounded: "{rounded.control}", height: "50px", padding: "0px 22px" }
  button-secondary: { borderColor: "{colors.line-strong}", textColor: "{colors.ink}", rounded: "{rounded.control}", height: "50px", padding: "0px 22px" }
  button-ghost: { textColor: "{colors.ink}", rounded: "{rounded.control}", height: "50px", padding: "0px 22px" }
  button-danger: { backgroundColor: "{colors.danger-soft}", textColor: "{colors.danger}", rounded: "{rounded.control}", height: "50px", padding: "0px 22px" }
  button-media: { backgroundColor: "{colors.media-mask}", textColor: "{colors.on-action}", rounded: "{rounded.control}", height: "50px", padding: "0px 22px" }
  field: { borderColor: "{colors.line-strong}", textColor: "{colors.ink}", typography: "{typography.body}", height: "52px", padding: "0px" }
  chip-selected: { backgroundColor: "{colors.accent-soft}", textColor: "{colors.accent-ink}", rounded: "{rounded.pill}", height: "38px", padding: "0px 16px" }
  group: { backgroundColor: "{colors.group}", textColor: "{colors.ink}", rounded: "{rounded.group}", padding: "4px 12px" }
  dock: { backgroundColor: "{colors.dock}", textColor: "{colors.on-glass-muted}", rounded: "{rounded.dock}", height: "56px", padding: "{spacing.step}" }
  dock-selected: { backgroundColor: "{colors.dock-selection}", textColor: "{colors.accent-ink}", rounded: "{rounded.pill}", height: "48px" }
  assistant-button: { backgroundColor: "{colors.dock}", textColor: "{colors.accent-ink}", rounded: "{rounded.pill}", size: "56px" }
---

# Design System: NaviWealth

## Overview

**Creative North Star: "Mineral Ink"**

A purchase and a meal belong on the same journal page. Put each amount beside the entry it describes. Use dates, generous margins and fine rules to separate days. Set the page in deep ink on porcelain by day and pale ink on midnight blue at night. Lead with the most useful recorded figure, then give its context: remaining allowance, observed days or change since yesterday.

A pending proposal has a translucent surface and one clear way to save. Editing switches to a solid work surface; completing the edit returns to review. Its receipt returns to the quieter rhythm of the conversation.

**Key Characteristics:**

- Open rows with aligned amounts and dates.
- Medium-weight Adwaita numerals with quieter units.
- Indigo actions, softly tinted selections and a separate two-star button for the Personal Agent.

## Colors

The tokens describe the default **Mineral Ink** theme (ID `iris`). A `-dark` suffix gives the night value; unchanged roles share one token. [Rust tokens](src/ui/theme.rs) drive the [design bridge](src/ui/design.rs) and match the base roles in [theme.json](theme.json). Use the active palette in Rust and the [shared SDK](../../extensions/sdk/ui.tsx) in TSX. Jade, Parchment, Terracotta and Graphite keep their own accent and paper tints. Theme and Light / Dark / System are independent choices. NSH uses its primary role for dialog text, so it follows the glyph accent with an inverse foreground. The assistant uses accent ink on the dock surface. Filled app buttons use action and on-action.

- **Indigo:** use `action` with white `on-action` for the main commitment. Use `accent` for marks and `accent-ink` for links or selected labels on `accent-soft`. In dark appearance the action stays deep while the glyph brightens.
- **Porcelain and midnight:** read on `canvas`; use `surface` for menus and sheets, `surface-2` for interaction feedback, and `sunken` for pressed rows. Separate rows with `line`. Use `ink` for titles and amounts, `body` for prose and `muted` for readable context. Reserve `faint` for decoration or inactive controls.
- **Status:** pair amber caution, red danger and green success with words or symbols. Use the matching soft fill when the state needs a background. Keep ordinary text and dock labels at least 4.5:1 against their tested backgrounds.

**The Signed Amount Rule.** Keep absolute balances neutral. Give a change its sign and label even when colored. Color the change, not the date it is measured from. Market direction uses the dedicated gain and loss roles: red for a rise, green for a fall.

## Typography

Use bundled [Adwaita Sans](assets/AdwaitaSans-Regular.ttf) with system sans fallback for Chinese and other scripts. Frontmatter sizes are NSH logical points expressed as CSS pixels for previews. Apply the native font scale at runtime.

- **Display** leads a page with one number. **Report** anchors a chart readout or the editable amount. **Lead** anchors a proposal or detail. **Figure** compares several values. Use tabular digits and reserve negative tracking for these four roles; tightening Chinese titles can wrap their last character.
- **LargeTitle** names a tab, **PageTitle** a pushed page and **Title** a sheet, date range or empty state. Use **Headline** for rows and sections, **Body** and **Callout** for prose and controls. **Subhead** carries secondary actions and short status values. Reserve **Caption** for dates, units and provenance; **Label** marks compact field names. Do not repeat a title in a subtitle or explain a visible navigation arrow.
- Align the currency prefix (60%), whole amount, decimals (70%) and unit on one baseline in a large figure. Keep the sign, amount and decimals in the same semantic color. Expose the complete value and currency as one accessible label. Keep grouped money, exact signs and two decimal places. Compact journal rows use unambiguous symbols (−¥68.00, +US$100.00); a currency code can lead the digits in a native detail (+USD 100.00). Keep decimal input ungrouped. Quantity and unit prices may need six decimal places.

**Information hierarchy.** Lead with the value or action, then show only context that changes how to read it. A status belongs beside its row, not in a second explanation below it. Keep missing observations, stale dates, inferred accounts, permission boundaries and recovery actions visible. Move normal diagnostics and comparison details behind a labeled control. Keep full descriptions in accessibility labels.

**The Missing Value Rule.** Show an unknown as a dash or a short explanation. Leave a gap in a trend. Only a confirmed zero deserves a zero.

## Layout

Use one vertical reading column on the phone. Work in 4 pt steps with 20 pt page gutters and a 16 pt inset inside a separate object. Line up titles and values with the page and start inset dividers at the row title. Let long text grow vertically and stack amounts before sacrificing precision.

- Today pairs spending and intake when width divided by font scale is at least 350 pt, scale is at most 1.2× and the full monetary value fits. Otherwise stack them. On both Today and Records, keep the time rail aligned. If the name and exact amount would compete for width, give the name its own line and pair the meal slot or account with a trailing value below it.
- Review keeps the week/month switch in the tab header from 340 pt of scaled width. Outside the tab header, put the switch below the dates on the same wrapping line as currency. Keep the status caption below the dates.
- The shell owns safe areas, Back, the dock and overlays. Signed tab providers own headings, actions, scroll content and page insets. All four pin the heading and its actions; Records also pins its filters below them. Pinned titles and Settings headings contract at 32 pt and expand at 16 pt. Scale around the leading edge without reflowing adjacent dates or controls. On return or with reduced motion, apply the target size immediately. Full pages need no provider frame; contributions retain attribution. Keep the final row clear of the dock by 16 pt beyond its full bottom inset.

## Elevation & Depth

**Group by task.** Lead with one 22 pt focus band for a figure and its plot or a connection and its controls. Use a 16 pt group for settings, a quiet amber tint for pending work and open rows for related facts. Separate report chapters with 24–28 pt of space. Keep two broad pools of light fixed behind the page: a theme tint at the upper left and a quieter reflection at the lower right. Leave the middle of the reading column neutral.

**Choose the finish in Settings → Appearance → Visual effects.** A small picture above each option shows its look, whichever effect is on. Simple keeps the theme colors on solid surfaces, without backdrop sampling or decorative light. Frosted adds the upper wash and live blur on supported devices. Liquid (default) adds the lower reflection, a top highlight, layered shadows and refraction where supported. The setting is independent of color theme, light/dark mode and reduced motion.

**Frost the backdrop, never the content.** [Native materials](src/ui/material.rs) supply both the host and [SDK surfaces](../../extensions/sdk/ui/layout.tsx) through the design palette. Keep amounts, plot marks, labels and icons sharp. On Android 12 and above, sample a live backdrop only where content moves behind a surface: pinned headers, sticky dates, toolbars, the composer, dock and sheets. Cards and rows lie on the still page wash and take a tint alone.

- Groups, proposals and focus bands: 53% light or 68% dark surface tint, without backdrop sampling. In Liquid, lift the primary reading with a small contact shadow and a wider reflection in the theme accent. Keep repeated groups flat. A 0.5 pt edge catches light at the top. Fade the highlight before the midpoint.
- Use 24 pt blur with just 5% canvas tint to let the light continue through page titles at rest. Once content passes beneath, ease to a 94% tint over 160 ms, match it across the status inset and fade the lower 12 pt so rows never meet a hard edge. Sticky dates use 12 pt blur and the same 94% tint. On Records the wash stays behind the title and settles into a neutral 92% reading plane above the first date, so dates and filters show no band until rows pass beneath them. Enable live sampling as a date approaches the pinned strip. Only overlays need to sample moving entries.
- Floating controls: use one diffuse shadow under each dock surface. Other floating controls pair a narrow contact shadow with a wider, softer shadow. Use 24 pt blur and 74% surface tint on the composer and frosted dock. Keep a separate media mask behind white controls on photos.
- On Android 13 and above, reserve refraction for the dock, assistant button and toolbar controls. Use a single sample: refracted controls need no second blur. Refract the moving backdrop without stretching the entire bar on press. Give the held lens its own rim and contact shadow without sampling again. Disable interactive refraction under reduced motion.
- Sheets, pickers and menus: use the opaque theme surface above the scrim in every effects mode. Keep the rim and continuous corners without sampling the page during motion. Mount record menu controls only when More opens.

## Shapes

Use a capsule for the dock and continuous corners on sheets, the composer and task groups. Filled buttons, chips and exclusive choices are round-ended. For native buttons and SDK actions in informational cards, use `link` for navigation (accent with a trailing chevron), `inline` for in-place actions such as Show more or Retry (accent), and `quiet` for secondary actions (muted). Leave all three unfilled. Keep the 48 pt target and dim the text on press. Keep icon buttons circular. Use 40 pt circles in toolbars and 32 pt circles in sheets with the same 48 pt target, focus ring and press feedback. Use 12 pt continuous corners for the pressed state of compact management rows inside 16 pt groups. Use the shared [line glyphs](src/ui/icons.rs) on a 24 pt grid with 1.8 pt round strokes, filled only for the chosen tab, visible labels for tabs and localized accessible names for actions.

### App mark: Leaf · 翻卷

Two softly curved journal pages form a single silhouette. The open space at
the foot of the spine sweeps up into the right page as a leaf. Keep this
opening clear at small sizes and let the background show through it.

[`brand/leaf.svg`](brand/leaf.svg) is the monochrome vector master.
Use deep ink `#11131F` on light surfaces and moon white `#F3F5F9` on dark
surfaces. The launcher uses moon white on the opaque ink field `#161722`.
All versions share the same outline, without gradients, textures
or shadows.

Edit the single path in the master, then run
`rtk proxy python3 tool/render-nsh-brand.py` from the repository root. It
exports the full-square [SVG](brand/icon-leaf.svg), opaque 1024 px
[PNG](icon.png) and [Android adaptive icon](android/app/src/main/res/mipmap-anydpi/ic_launcher.xml).
Android masks the ink field to the launcher's shape. The themed icon uses
the same outline without the field so the system can apply its own colors.
Inspect 16–64 px renders in `.impeccable/review/leaf/` and check the installed
icon in the Android app drawer.

## Components

### Navigation and motion

The [dock](src/shell/dock.rs) holds Today, Records, Assets and Review in one native tab list. Keep all four 20 pt glyphs and 12 pt labels visible while scrolling. The bar starts at 56 pt, grows with the text scale, and sits 14 pt above the safe area, with a 10 pt gap to the 56 pt assistant button. Both share a glass surface and a soft shadow. Fade scrolling content toward the canvas behind both controls. The assistant’s 25 pt mark pairs a solid four-point star with a smaller one at the upper right. Use accent ink for both stars and a soft accent wash on press. Only the smaller star dims during a run; keep it still with reduced motion. Use the outlined version for inline assistant actions and keep pencils for editing. Tap the button to focus the Personal Agent composer. Hold it to open the photo picker once. Leave attachments in the composer until the owner sends them. Settings remains a corner action on every tab.

During a drag, translate just the lens continuously across the bar, clamping its centre to the outermost tabs. At rest the lens uses the soft accent at 75% opacity, 2 pt inside its tab, without a gradient, rim or shadow. The glass rim and light fade in only while it is held, with at most 4% growth. The previewed tab takes the accent tint and its filled glyph; only the committed tab takes semibold, so labels hold still under the finger. A boundary crossing can give a selection tick and a horizontal spring impulse proportional to finger speed. The optical layer settles even if the finger stops mid-drag. Release commits the destination without another tick. Keep taps and keyboard selection native. Each tap gives one selection tick, including a tap on the active tab to return to the top. Retain each tab’s scroll position. Pause tab reads in the background and defer module preloading until the app is active again. Hide the departing pane immediately, including from touch and accessibility. The lens carries the transition. Keep the incoming text still at its saved position; never crossfade pages. Compact the title at 32 pt and expand it below 16 pt so a small reversal does not toggle the size. Back dismisses the current task first; on Records it clears local context before returning to Today.

Let Android own page navigation and sheet motion. From Assets, carry the account, holding or net worth history label into the native detail title. Pair by object ID, never row index or amount. The title moves on push and returns on Back without waiting for chart data. Use the standard reduced-motion transition when motion is disabled. Within a sheet, shift only the incoming panel by 8 pt and ease it from 80% opacity to full. Use 90 ms for press feedback, 160 ms for control changes, theme changes and steps within a transaction, 240 ms for a proposal changing depth and a 240 ms spring for disclosures. Use a 340 ms spring for the dock lens. Buttons press to 97%, icon buttons to 96%. Under reduced motion skip the press spring, lens lift and dock travel, and show results without staged movement. Show the true first value immediately.

When changing a period or filter, move the control immediately but keep the last authorized result at full opacity until the replacement is ready. Keep the dates, chart, totals and interpretation on the same period. On first visit, reserve the primary content group until its first result arrives. Delay secondary loading hints by 160 ms. Never replace a retained result with a skeleton. In Review, animate the edges of daily marks for 180 ms when the day count is stable; settle the plot as a unit when switching between weeks and months. Always display exact numbers. For a group that changes shape, use the SDK’s `reflowOnChange` on its stable parent. Key it by visible sections, not amounts, search text or the selected date. Use the 160 ms control transition without animating the first layout or unrelated updates.

### Controls, fields and sheets

- **Actions:** use one primary per decision. Native small, medium and large buttons have minimum heights of 38, 50 and 56 pt. Tonal actions use accent ink on a soft tint; secondary actions have a quiet edge; ghost actions recede. Use danger for destructive actions and the media variant over photos. Keep 48 pt touch targets for compact actions. Keyboard focus uses a 2 pt ink outline; disabled primary actions use faint on sunken.
- **Haptics:** give one selection tick when a choice changes, a long press takes effect or a photo joins or leaves a selection. Share drag ticks across native and extension controls: at most one per 80 ms on tick-capable motors, 140 ms on amplitude-only motors, none on basic motors. Give a single soft cue at a swipe threshold, without delaying the visual preview. A primary action gets a light impact; a save reports success or failure **instead** of the impact, including keyboard Done. Keep ordinary navigation, disabled actions, unchanged choices and data refreshes silent. Use [host haptics](src/ui/haptics.rs) or [SDK controls](../../docs/development/extensions.md) at the gesture or result boundary, never in a reactive effect.
- **Choices:** use a sliding surface on a soft track for Records filters and time ranges. Use the SDK `PillSwitch` for compact period choices. Give multiword form choices room to borrow width from shorter neighbors before wrapping. Filters, period controls and native forms share the same horizontal drag: the lens follows the finger, ticks mark changes of preview, and release commits once. Keep labels and touch targets stationary. Vertical swipes scroll the page; cancellation restores the current selection. With reduced motion, preview the nearest choice without travel or a spring. A short fixed set, such as today or yesterday, uses this track. An open-ended set, such as accounts or suggestions, uses borderless chips with a soft fill. Use shared action icons for search, import, calendar and navigation.
- **Fields:** In a single-number sheet, select the current value on focus. Keyboard Done and the primary button share validation and saving. For existing records, compare edits with the opening values: returning to those values disables Save and clears the discard prompt. A tracker’s quantity or duration uses the same Done action with a whole-number keypad. Leave an invalid value in place and explain its range. Keep invalid input editable and dismiss the keyboard with the sheet after success. Put every single-line input directly on a baseline with only a bottom rule. Keep short values and fixed choices opposite their labels, stacking at narrow widths or large type. Group related settings with a single divider between fields. Put URLs, keys and model IDs below a muted label. Use a checkmark for short menus; reserve search for long lists such as provider models. Lead an amount with its currency symbol. Outline only multi-line text. Place Reveal inside the secret field. Keep key storage and destination notes next to the credential. Put test scope behind the information button beside Test model, separate from the request itself. Place body-profile guidance below the fields. Focus changes the edge to the active accent. Use a decimal keypad for amounts and measurements; balance fields also need a minus sign. Put a specific error and an alert glyph beside the affected input. Filter long account or category lists in the same sheet. In a form scroll, a control acts on the first tap with the keyboard open. Tapping empty space or dragging dismisses the keyboard.
- **Task controls:** Use the native `task_sheet` or the SDK `TaskSheet` for fixed headings, close control, scroll body and optional footer. A compact task fits its content. Detail supports longer reading and Editor keeps a stable viewport for fields. Use the same guarded exit for the close button, Back and dismissal. Do not repeat Cancel below Save when it closes the same task. Keep Cancel where it declines consent, aborts a nested edit or exits a destructive confirmation.
- **Tasks:** push sustained reading and management pages. Fit transaction fields, notes and event forms to their content in a Compact sheet. Give long account and category pickers a stable Editor viewport. Use Detail for a receipt. Keep the title and footer fixed above the keyboard while only the body scrolls. In the meal editor, end the scroll viewport above Save and fade its last 24 pt only while there is more to scroll. Back from a nested picker returns to the draft. Guard unsaved edits and destructive actions; offer Undo beside the result when available. In a sheet, place a pending Undo in a flat row above the actions. Keep its original expiry and skip the floating entrance.
- **Dates:** use the shared calendar and SDK `DateField`. Keep one localized month/year heading between fixed arrows. Allow six rows for the day grid and disable a step with no selectable dates. Use one-character Chinese weekdays, accent for today, a filled circle for the selection and a continuous band for a range. Let the year grid use fewer columns on narrow screens. Offer only valid shortcuts: today and yesterday for records, today and tomorrow for future bills. Jump or look up in one tap; confirm a date in an editor before changing the draft. Inside an open sheet use a date step with Back, not a second sheet. Keep the other fields intact and save the form separately.
- **Calendar data:** keep measured zero distinct from an unobserved day. Use a stable outline over the data color. Name any second measure represented by dots and include it in each day's accessible name. Show a rolling seven-day period in a single strip starting on its actual weekday. Identify the start of a new month in longer windows. Put the selected date and amount above the grid. Restore the inspected date on return from a record.

### Secondary pages and inline edits

- **Settings hub:** start with search. Match each search term against the group, action or active device name, in any order. Offer a return to all settings when nothing matches. Show actionable service failures before the grouped rows. The Settings hub title contracts after 24 pt of reading and expands again at 12 pt. Pushed extension, report and configuration pages use a stable PageTitle. Never repeat that title in the first section. Keep the leading edge and Back target fixed.
- **Search and empty states:** use the same capsule with an inline Clear action in Settings, Records, the extension catalog and message history. Local filters respond immediately. The search glyph submits a history lookup. Pair an empty list with a relevant glyph and a plain description; offer setup only when there is a next action.
- **Lists and forms:** keep 28 pt between groups. Set the muted label 8 pt above a group. Each 54 pt row has an unboxed line icon, a Callout label and a trailing state. Long states move below the label. Use an inset separator for dense lists. Use an unclipped form group with 16 pt vertical insets for sustained inputs. Keep calendars outside any clipped list. Place errors near their field and keep the commitment above the keyboard.
- **Extension details:** lead with the service, its latest dated reading or the action needed to connect it. A running package is not evidence of a connection. Use a contextual navigation row for the feature. Put the launch action with package status. Group provider choices, permissions, package details and activity below the service. Show access counts and available updates while collapsed. Keep local packages identifiable. Show full scope before granting a permission; let the owner expand the details of existing grants. Show the active version in both collapsed and expanded package details. Built-in pages can be disabled. For installed packages, keep uninstall inside Package with its export, retention and deletion choices. In installation review show grants and shared access before technical metadata.
- **Receipts:** use a trailing Close for a root receipt. Back from a nested edit returns to the same receipt, after confirming discard if dirty. A direct edit has no receipt to return to. Name the object in delete actions.
- **Editors:** give the main numeric input Report type and a quiet unit outside the editable string. For a single weight, budget or daily target, use a Compact sheet. The title names the input once. Center the Display value, reducing to Lead for long amounts. Signal a successful save only after accepting the value. Use Figure for paired prices, quantities and portions. Keep the same label, value and chevron order when opening a picker from a saved transaction, a meal or a proposal. A selection inside an open proposal edit stays local to that edit; Cancel discards it. Done editing changes the draft, and only Confirm and save posts the record.
- **Choices and confirmation:** keep selection visible with a check mark. Keep the keyboard clear of the final action. In a restore preview put the before/after counts and verification results above the explicit replacement acknowledgement.
- **Loading:** show a non-interactive Today layout while opening storage and loading records. Continue the tab skeleton during extension loading and use compact progress indicators for inline contributions. Use quiet placeholders for the initial figure or list. Pulling a tab refreshes its local queries, not remote prices or integrations. On refresh keep the authorized result mounted for the same subject, with dates tied to its data until the next result arrives. Keep errors and Retry together.

### Daily journal and reports

For pushed analytics, group the selected reading and plot with spacing. Leave financial charts on the page background. Keep range controls with the plot, actions below it and secondary evidence on the page. Label raw observations separately from rolling values. Put calculation notes behind Chart notes; leave missing data and fallback notices visible. The cursor follows horizontal inspection without taking vertical scroll. On narrow Review pages, share one wrapping row for week/month and currency below the date. Keep the comparison dates attached to the displayed result.

- **Today:** keep spending and intake in one focus band. A day without expenses shows zero; an unlogged intake is unknown. Keep budget details and macros expandable. Show one priority row across reminders, pending reviews, failures, insights and fixed payments. Use the neutral group surface for routine work; reserve amber for failures and shortfalls. Tapping the title opens the task. A trailing count opens a bottom sheet without moving the shortcuts. Never swap the count for a completion target under the finger. Completing one alert offers Undo and never records the underlying activity. The header bell manages schedules; keep the rule name and its timing or state visible, with readings and history behind disclosure. Avoid a standalone weekly report prompt. First use pairs Quick expense with Import. Offer text and photo entry or model setup in its own row, separate from weight and calorie goals. After setup use three equal actions: expense, meal and weight. Offer favorites in the meal menu, and authorized scales in the weight editor and body detail. Use up to three compact timeline rows with the same correction tray and Undo as Records, retaining subtitles for ambiguous entries. Avoid repeating weigh-ins and wearable observations in the preview. Keep weight and body fat dated together, separately from today's wearable metrics. In Daily tracking keep management actions under More; long press a name to reorder. Respect owner order and bookmarks.
- **Records:** pin pending work independently of saved totals. Count receipts awaiting review, not inferred transactions. Add a second line only for a specific next step, such as choosing the payment account. Use “To confirm” only for ready drafts, and distinguish automatically recorded payments from receipts still awaiting review. Keep the title, its actions and the kind filter pinned above sticky dates. Collapse multiple pending items into one expandable row. Open the add menu over the timeline, prioritizing the selected kind and carrying the selected date into new entries; Search returns to the first result. Show entry photos as 72 pt tiles, at most three to a row, and open the whole picture on tap. Use a continuous time rail, an inset rule between dates and a consistent date heading even for a single entry. Never put a separate surface behind each day or row. Keep the calendar in the title bar beside Search. Name the measurement on a day that holds only one reading. Focus search on open. Keep presets and transaction filters in a sheet with a result count. Custom dates use two taps in one inline calendar; apply the completed range once. Use the same filtered day index for the timeline, calendar and annual activity. From a year, select a month, step between months and use Back for the year. A date jump leads with that day, even if it has no matching records; it does not rewrite the date filter. Combine an exclusive same-day payment and single-diner meal only in the unsearched mixed timeline. Keep both records accessible from details. On mixed days show net spending by currency. Use the Meal filter to see daily energy totals. Echo active filters with Clear. Omit the return action when the entire list is today. Show time, a category mark and the exact amount in each row. For a single unfiltered entry omit the redundant day total; filtered results retain their full-day context. Keep the payment account or meal slot when it distinguishes entries. Align time, title and signed amounts; resolve meal photos locally. Tap for details. In a transfer receipt, pair each account link with its signed amount, source first. In the editor, put Swap between the two account rows at the trailing edge. Keep date and notes below a single divider. On Today and Records, a left swipe or long press reveals only the row’s available actions at its trailing edge. Use 40 pt circles in 48 pt targets, accent for Edit and danger for Delete. Slide the values together; keep the rail, photos, row height and neighbors fixed. Settle after 40% of the action width. Keep one row open, clear of the dock. Close on a right swipe, a second tap, a vertical scroll, Back or leaving the page. A full swipe never deletes. Keep native confirmation. Retain active filters across day jumps. On a single day, keep Search and More in the title bar. Put the calendar and date between two fixed previous/next record-day targets. Put All dates inside the calendar. Omit the repeated day heading, cross-day options and end marker. Empty days are selectable and offer an entry for that date; an unfiltered empty timeline also offers statement import.
- **Assets:** start an empty portfolio with New account and Import statement. Distinguish an unset balance from a confirmed zero. Lead with net worth and dated change. Change the headline, trend, interval return and analysis together when the owner changes currency. Keep native units on settlements and unit prices. The estimate label opens all valuation checks. Omit the bar and ring when no dimension has multiple slices. Keep the chart in place during price refreshes. Show progress and retry below the overview and retain saved prices with their observation dates. Hide amounts applies to the open overview: replace balances with dots and remove the plot, changes, allocation and subtotals from both display and accessibility. Account and holding names still open their full details. Keep the figure, change, plot, dates and range in one card, in that order, on every asset page. Put one quiet range control under the chart (7, 30 or 90 days, 1 year, this year, all), with the same ranges on Assets, accounts, holdings and net-worth history, and show the range’s change and today’s on one line. Use a compact 112 pt plot on the overview. Tap a change to see its sources, and use the calendar beside the history ranges to select two closing dates. Show the balance sheet only for debt or unresolved liabilities. Analyze opens one detail page with Trend, Allocation and Performance. Use the page background for the Trend and Performance figures and plots. Show Net worth until inspection replaces it with the date in the same slot. Put each signed bar below its label and amount, across the full row. Carry the inspected end date into Performance and mark Allocation as current during historical inspection. In Allocation prefer type, market, currency, then individual assets, with one list serving as the legend. Center the exact amount, including cents, in the ring. Size the ring for the text scale and screen width before selection. The ring and the list select the same slice. Expand its members in place; tap the slice again to restore the total. Edit targets in More and show drift in percentage points and money inline. Put dated activity in a disclosure in full history. Draw the trend from two complete days; scrubbing replaces the headline, date and comparison together. Return to the latest value in one tap. When inspecting the past, label the current accounts and allocation separately. Full history opens on the range read in the overview, or at the inspected date. Name the start of the range instead of offering a comparison with itself. Mark only the latest or inspected point on the net worth curve. Link the inspected day to its snapshot without adding snapshot or event dots. List the change sources directly below the chart; they follow the range and the inspected day. Put daily values and snapshot comparison in one closed disclosure. Show change sources and contributions as signed bars around a common zero. Lead Performance with period P&L and the time-weighted return curve, then the range picker. Pair solid portfolio and dashed comparison lines with aligned readouts above the plot. Show the top contributor and day counts in the collapsed rows. Hide the summaries when expanded. Keep compact legends on one line only when both readings fit throughout inspection. Show concentration only for multiple securities under more metrics. Snapshot details push one level; Back returns to the same range, cursor and scroll position. Keep price refreshes in More. Group change details under their source; only sources with supporting rows expand. Distinguish estimates from saved snapshots. Use a pinned category selector when more than one category is available. All previews at most three rows each from Holdings, Accounts and Liabilities. Tap a group subtotal for the full category. Keep the watchlist and archives out of All. Give account rows a line icon. Align cash, holding and debt rows. Use single-line account rows. Mark an unchecked total as estimated, identify ledger-only amounts to screen readers and leave account type, check status and dates in details. Keep missing rates and archive warnings visible. Move long balances below the label and align their right edges. Remember category, sort and horizontal offset. Use Add for new assets and open search directly from Watchlist. Keep only the security name or US ticker fixed when swiping. Keep codes and quantities in the accessible description and details, and show cost valuation or missing-rate warnings when relevant. Move all rows and headings together through market value, unrealized and daily P&L, price, units, costs, weight, dividends and total return. Allow any resting offset, including partial columns. Coast on quick swipes without snapping; skip inertia with reduced motion. The progress track follows the columns and jumps to either end on tap. Keep the selected sort while scrolling. Mask every metric and remove projected cash when amounts are hidden. Watchlist rows show a one-month shape and price over the change from the previous session. When the quote is manual, stale or has no previous session, put its date on the chip and no change. A swipe or long press moves a watched security to the top or removes it. End the accounts with archived accounts and the holdings with closed ones, each behind one closed row with its count. An archived account that still has money stays among the accounts. Keep search, transfer, statement import, exchange rates, quote refresh, Explain changes and movement colors in More. Add opens a native account, security purchase, debt or watchlist workflow. On account pages, show the checked date beside the balance and the latest outcome beside the check history count. Keep paired footer actions side by side at equal height when a label wraps. Preserve native currencies, dated price sources, cost fallback, unchecked balances and missing FX links.
- **Exchange rates:** one page switches between currencies and shows the rate, its curve, the balances it affects and saved changes in a closed disclosure. Prices never appear here.
- **Security details:** lead with the unit price and one change, with the bar’s open, high, low and volume beside them. Put the chart directly below, with one row for line, day, week and month; remember the style, and start with daily candles once bars exist. Print a price axis, the newest price, the window’s high and low, and volume. Drag moves the window with momentum, pinch zooms and hold then drag reads a day; older bars load before the edge. A line shows its whole range, so a drag reads it directly. Back to latest sits in the middle of the date row, so the page never moves. Mark buys, sells and dividends with letters, and label the dashed cost line. Leave out indicators, drawing tools and news. Below it show one position card, then trades. Put the full US security name in Price sources alongside the dated quote, volume, available close versions and corrections. Pin Record buy and Record sell at the bottom; offer only buy when nothing is held. Keep the watch star in the title bar and reminders, prices, notes and editing in More. Name an existing price in its editor and let saving wait for a change.
- **Asset details:** accounts and exchange rates share an unboxed `DetailPage`: headline figures, a chart with its range control, then key figures and records. Pin everyday actions in a rounded bar above the safe area. In snapshots, show units × price with any earlier quote date. Expand for cost and valuation source; skip identity rates. On a holding with only one price and no candles, show the price and date without a blank chart. Keep the period picker and a route to all prices when earlier prices exist.
- **Account details:** date the first balance and draw the curve from that observation once a second day exists. Compare with the start of the range only when both endpoints are known. While inspecting, replace the current balance with the dated balance and compare it with the first observation. For a holding, distinguish a selected historical unit quote from the current valuation; never infer past quantities from today’s position. In check history, put the signed adjustment below the measured balance. Show the check date separately if it differs from the effective date. Link the row to the original entry. Collapse recurring payments to the monthly expense amount, or the number of plans if none are expenses. One closed Balance checks row holds the opening balance and every check. Show no comparison for an account opened today.
- **Cash forecasts:** keep the available cash disclosure on the current unmasked Accounts overview even before the first plan. Open reserve and repayment setup from the same place. Label a single repayment once. Show the earliest shortfall alongside the forecast link only when expanded. Remember the period and keep the selected account on period changes. Lead with the closing balance, except when a reminder opens its specific day. Inspecting a day shows its previous balance and only its payments. Reset restores the period list, even on the last day. Give the first shortfall and period low dated links into the curve. Combine them if they fall on the same day. Show unknown balances as a reconciliation action, never as zero. Link a payment to its editor and prefill a transfer only as an editable draft.
- **Trends:** draw measured segments in the active accent. Keep gaps for missing observations unless the series explicitly links observations. Omit matching high and low labels on a flat series without moving the plot. The body report holds one weight chart with a 30 or 90-day window and body fat as a third curve. Show a lone weigh-in with its date instead of an empty chart or an implied change.
- **Review:** use one period across the report and its details. Swipe the date to step one period. Tap the title to choose a whole week or a month directly, with shortcuts and comparison dates in the same sheet. Switching between week and month keeps the inspected date and currency. If no date was inspected, use the last day in the visible period. Link spending, net-worth change, intake and weight to their evidence. For one calendar day, replace the plot and stepper with a direct record link. Otherwise switch between observed series above one interactive daily plot. List below it only what the switch does not reach. A weekly finance report links to its month’s money flow in one row. Omit empty income or spending sections only when both periods are empty. Show a peak only when another observation is lower. Use full tint for the selected day, dots for missing days and a short bar for measured zero. Beside the selected date, link to its records. During inspection the main figure becomes that day’s observation, the period value moves to its caption and a reset restores the period. The figure opens the report at the inspected date. Name a lone missing metric; group several under a muted, left-aligned disclosure without losing their detail routes. Keep partial coverage and the last measurement date visible on summary rows. Put comparisons on the selected metric and in its detail. Rank increases across categories observed in both periods before limiting the summary. Combine matching spending and increase leaders in one row. Each opens its own category records. Put factual highlights, notes and events before the optional reading. Show the two latest notes in place; the rest and the day picker expand there. In event details, the sleep comparison is a closed disclosure. With no notes, pair Write a note with the question action. While the period is open, link the availability message to reading details. The owner requests the reading; the host supplies every figure and its calculation link.
- **Inspection:** on range changes, animate the native plot scales, cursor and grid together for 180 ms. Show the accepted dates and amounts exactly, without tweening their text. Horizontal scrubbing, tapping and keyboard stepping update the same dated readout. Keep the plot and its touch surface at the same origin and height from the latest reading through inspection and reset. Size the value, change and date rows by type scale and available width before inspection. Keep quote freshness and candle coverage independent of the cursor. Keep selection after release and leave vertical scroll to the page. Offer no stepping buttons or two-point measurement. Static sparklines pass touches through. For daily Garmin series, lead with the metric and measured-day coverage. The dated chart readout opens that day directly, including after keyboard navigation. Draw one or two observations as separate points at their real dates. Keep isolated points visible and body-fat curves separate by algorithm. Use the allocation ramp for distributions and dim unrelated paths when inspecting a flow.

For low-frequency actions, use one header shortcut or disclosure. In extension management, show recovery and permission issues, updates and installed add-ons before built-ins. Use the same visible, rounded list for each group. Show installation progress and errors on the selected extension. Reserve the catalog spinner for Refresh. Put the trust warning in package review. Keep file export and WebDAV states separate. During upload or a failed attempt, keep the time of the last successful backup visible. Offer retry for network and server errors.

### Proposals, receipts and recovery

- **Personal Agent:** keep the thread and current model or running state in the header. Owner messages have a tonal bubble; assistant prose uses the available width. Render at most one streaming Markdown update per frame. Follow the latest message through keyboard and composer resizing until the owner scrolls up. Then keep the reading position as history or replies arrive and change Back to latest to New messages when a reply grows. Keep Main permanent and offer New topic once in Threads. Show archived topics and pending actions only when populated. Return search results, pending actions and receipts to their source. Without a model, offer statement import and show the favorite-meal shortcut when there are saved meals. Suggestions fill only an empty draft and leave Send to the owner. Show the current step while working. Keep timing, request counts and completed tools in reply details; surface failures and interruptions even when collapsed.
- **Composer:** grow from 48 to 120 pt above the keyboard, with photo and attachment actions, one row of up to four images, and Stop in place of Send during a task. On a short conversation viewport, prioritize actions over the starter hint. The attachment menu keeps local actions available. When a draft needs a model, show the unsent state and a setup action inside the composer. Preserve the draft across navigation. Show an editable, removable date next to a message started from a specific day; repeat it on the submitted message and when logging a favorite. Name the destination and data in consent. A failure keeps the draft with a cause and a recovery action.
- **Proposal:** group editable rows, evidence and blockers in the conversation. For an inferred account or category, let the source open an explanation beside the independent value picker. Place the separate Use action beside the proposed account. It confirms that field only; saving the records still requires Confirm and save. Move into the picker and back within the same card. Pair short category names when both fit. Give long names and accounts the full width. Keep a way to clear a filter that returns no results. Keep date choices in the common calendar. Keep each nutrient with its value and unit. Show weight and energy together, beside the food name when they fit and below it when they do not. Keep portion errors with the named food. Done updates only the draft and identifies the fields the owner changed. When a proposed date differs from the selected one, offer both dates on that row before enabling Save. Group Edit in chat and Discard draft in the card’s More menu. Do not repeat the proposal in a generated message above it. Enable **Confirm and save** only when the entire batch is ready. Replace the editor with a receipt, View and guarded Undo; leave the conversation open. Saving a memory is a separate decision.
- **Saved memories:** lead with the text. Reserve the secondary line for a rule, preference, restricted topic or expiry. Open the detail sheet from the whole row; keep scope, source, usage, history and destructive actions there. Use the history rail to compare adjacent versions, with the current state marked in words. Keep date lookup in the header and inactive memories out of the active list.
- **Saved records:** show identity, date, provenance and exact values before Edit. For one account, show the amount once and link the account name. For transfers and splits, keep amounts beside their respective accounts. Link related meals and transactions. For a weigh-in, show only the available measurements. Keep the captured profile and impedance under measurement details. In a meal edit, put the foods and portion controls before the nutrient breakdown. Show energy once per food, add a total for multiple foods, and repeat it on Save only when the label fits on one line. Keep account checks and trade effects explicit before saving; posted edits and deletions require deliberate actions. For statement review keep selection stable across filters, show unresolved and selected counts in the fixed footer and route an empty selection to the next unresolved account or transaction. Compare related payment sources in rows with methods on the left and tabular times on the right. For possible duplicates, show the saved record and match reason before the decision. Keep type and category edits in a disclosure. Keep the same-payment and separate-review choices unselected until the owner decides. Keep possible duplicates unselected until explicitly approved. Distinguish queued receipts, duplicates and saved transactions in feedback.
- **Settings:** lead with actionable problems, then Records & goals, Personal Agent, Extensions & devices, and General. Use one plain line icon per settings row. Align current values with their labels and move long values below them. Keep optional setup and backup suggestions beside the relevant control. List core providers in dock order. Show exceptions in the list and versions in details. Manage them from details. Keep add-on switches separate from the detail target and review permissions before installation. Keep privacy and recovery guidance by the relevant control. On a browse-only Store build, offer package import rather than download actions. Save validated credentials explicitly. Keep the endpoint and key notice visible; put the scope of a connection test behind a disclosure. Pair results with a symbol and offer a retry after failure. Show each capture channel’s permission and running state separately. Preview restore impact before destructive confirmation.
- **Devices:** distinguish the first Garmin sync from subsequent refreshes and show progress for multi-batch requests. Leave recorded values visible while syncing and after an error. Show actual connection, stable weight and composition stages. Preserve measurement date, method and captured profile. Distinguish experimental algorithms and incomplete readings. Offer retry, another device or explicit weight-only saving where applicable.

## Do's and Don'ts

### Do

- **Do** put the record, date and amount together so the owner can check a result at a glance.
- **Do** keep an explicit path from a summary to its evidence and from a saved record to its editor.
- **Do** check Chinese and English, light and dark, narrow layouts, larger text and reduced motion.

### Don't

- **Don't** count unconfirmed drafts in totals or make a proposal look saved.
- **Don't** shrink or truncate an exact amount to keep two columns.
- **Don't** make color, a hidden gesture or an unlabeled icon the only way to understand an action.
