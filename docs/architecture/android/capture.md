# From Android evidence to the journal

A payment screen, notification and SMS can all describe the same purchase. The host keeps evidence separate from transactions, checks the whole delivery against existing records and then decides whether the owner needs to review it.

[Set up capture](../../guides/recording.md) · [Android host](../../../apps/nsh-client/android/README.md) · [Device checks](../../acceptance.md#payment-capture)

## Opening a file

Android Files can send one read-granted `content:` URI via `ACTION_VIEW`. Route CSV and XLSX
to statement review. Stream NWBK into a private temporary file for the existing passphrase
and restore flow. Pass NSHPKG to the same signature and permission review as the picker.
Opening a document never confirms an import, restore or installation. Keep the backup
file alive until the restore flow releases it.

## Sharing into the app

`MainActivity` receives cold and warm shares through a single activity. `IncomingShare` copies bounded text and up to four `content:` streams into the private incoming cache off the main thread. Reject `file:` URIs and this app's own provider. NSH holds the event until the Rust subscriber is ready.

[Incoming handling](../../../apps/nsh-client/src/platform/incoming.rs) accepts only regular files directly inside the cache and removes each copy after reading. Startup sweeps stale files. Route according to the supplied evidence:

- **CSV or XLSX:** open [statement review](../extensions.md#import-a-statement).
- **Complete payment text:** enqueue a normalized receipt after parser validation.
- **One image without a note:** run [local OCR](../../../crates/navi-ocr/README.md) on a worker. Pass high-confidence complete candidates to the signed reader. Preserve the original image in the unsent composer on failure or ambiguity. For a complete receipt, keep a sanitized local image with the pending evidence. Show the image beside amount, time and reference. A review flag blocks posting or linking until the owner checks those fields. Editing the draft never commits the payment.
- **Other text and images:** prepare an unsent message. Sharing never authorizes a model request or an automatic write.

## Capture channels

Every channel requires its own in-app switch and Android grant. When a channel is enabled without its grant, open the corresponding Android permission prompt or settings screen. A service must check both before reading content. Screen capture reminders are optional and off by default. Keep raw screen text, notifications and SMS out of storage, logs and network requests.

### Payment screens

The accessibility service subscribes only to WeChat, Alipay and the JD shopping app. Switching it off removes window subscriptions. Coalesce layout events, allow one settling retry and bound traversal. Skip oversized trees, password fields, editable content and inactive windows. Keep only a short-lived fingerprint to avoid parsing identical snapshots repeatedly.

During a WeChat QR payment, refresh an empty active root once and recheck the active application window if needed. Split a multiline result only when another node identifies a result action or bill detail. An empty window alone never produces a receipt.

Accept completed payment or bill-detail screens. Prefer the actual paid amount over list prices or promotions. Reject conflicting totals, refunds, income and unpaid states. Use a visible order ID when available and a local observation ID otherwise.

### Payment notifications

On Android 8.1+, the system grant covers notifications broadly. The listener checks the package allowlist before reading content. It does not fetch history, poll or dismiss notifications.

Accept fresh, supported WeChat Pay, Alipay, JD shopping or JD Finance CNY purchase, deduction and renewal notices with one positive amount. Reject reminders, failures, refunds, income, verification codes, group summaries, messages and ambiguous text. Keep an explicit merchant and payment method. A labelled discount is not the paid amount; require an explicit total alongside it. Product descriptions, timestamps and navigation hints never supply a merchant or account. A WeChat notice can request one rate-limited scan if that wallet was observed in the last ten seconds and no scan is pending. Only the package name crosses services. The delivery ID identifies a callback, not a transaction. Label the observed time for review; the actual payment time and account may differ.

Both JD apps share the `jd` wallet. JD Finance is notification-only. Require explicit Baitiao funding evidence; do not infer a merchant from a product card or a wallet from the shopping app. Reject repayments, refunds, credit limits and per-installment amounts. A later screen and a notice with different identifiers are candidates for comparison, not proof of identity.

### Bank SMS

Enable the receiver only with explicit opt-in and [receive-SMS permission](https://developer.android.com/reference/android/Manifest.permission#RECEIVE_SMS). Eligibility depends on the phone and installer. Never read the inbox, send SMS or launch the activity on receipt.

Match the bank signature and service number together for supported CNY purchase templates from CMB, CCB, ICBC, BOC and ABC. Reject unknown formats, codes, failures, transfers, repayments and other currencies. Without a year, require one unambiguous date in the preceding 48 hours in China local time, allowing five minutes of clock skew. A minute-only time uses zero seconds. Never infer a missing time or amount.

Keep bank, card type, last four digits, time, amount and an opaque delivery ID. The ID does not establish bank authorization. A manually shared notice requires the full date including year because the receiver's delivery metadata is unavailable.

## Auto-record known payments

Android writes normalized evidence atomically to a bounded private spool. Only the current generation’s `naviwealth-auto-receipts-v1/` folder is drained. Rust requires a trace header and removes the file after SQLite insertion, confirmed duplication or definitive rejection. A transient failure leaves the file for the next drain and prevents automatic posting of the partial batch. Only **new** channel deliveries qualify for the separate, default-off posting grant.

1. Require the actual payment method and merchant. Match the provider's exact confirmed account mapping and the merchant's confirmed category. Card suffixes, defaults and suggestions are insufficient. A complete notification can qualify on its own. Do not borrow fields from another receipt for automatic posting.
2. Check the entire delivery against pending evidence and the journal. Leave duplicates, conflicts, future dates and receipts arriving during another import review pending.
3. Recheck the grant and database revision. Commit postings and evidence removal together. A parser cannot grant itself permission to post.

Undo returns the latest unchanged batch to review in the same process. Enabling the switch, restarting, redelivery and Undo never post the backlog. Restoring a backup clears Undo authority and turns off automatic posting.

## Posting provenance and rule review

The receipt queue retains the delivery channel across review and Undo. A posting and its [payment proof](../../../crates/navi-finance/src/import/receipts/proof.rs) commit together. Proofs store the channel, exact method, posting mode and time, not raw notification text. A statement that consumes matching evidence retains both its file mode and the original channel. Unlike device trace routes, this ledger metadata survives backup and restore.

The [rule review](../../../crates/navi-finance/src/import/audit.rs) groups recent purchases by exact merchant spelling. Aliases disqualify a batch suggestion. Applying a selection checks the journal, rules and open review again within one transaction. Only merchant rules change.

## Reviewing the same payment across channels

Today and Records open the same queue. A single receipt links to the unresolved field; several receipts use a batch review. The owner can reuse an unambiguous card mapping during review even when it is too weak for automatic posting.

Before asking for account mappings, [grouped review](../../../crates/navi-finance/src/import/receipts/group.rs) compares pending CNY receipts of the same amount within two minutes. It groups at most one numbered order, one numberless result screen and one notification from a single wallet with one bank SMS. All pairs must fit the window. Prefer the actual order reference for later statement matching. Correcting an OCR field resets the grouping decision and matches the new details again. Repeated channels or overlapping candidates stay in ordinary review. The owner chooses **Same payment** or **Review separately**. Choosing **Same payment** fills only missing merchant and method fields with unanimous nonempty evidence in the review. Switching back restores the primary fields. Source reports remain unchanged. Only explicit confirmation of the first choice saves one expense, links the other normalized sources and consumes the exact reviewed receipts in one transaction. Undo restores all of them. Separate review leaves the other receipts queued.

[Statement review](../../../crates/navi-finance/src/import.rs) compares the provider and reference with the ledger and other file rows. A matching identity with a different signed amount or currency is a read-only conflict. Neither exact matches nor conflicts can be forced through by changing a category or selecting a row.

[Possible duplicates](../../../crates/navi-finance/src/import/payment_match.rs) include same-account postings on adjacent dates and equal CNY expenses within two minutes across related channels. Compare bank messages, bank statements and wallet evidence with one another and with manual, recognized or extension records. A time match alone never discards evidence or preselects a duplicate. A later order number after a screen observation without one requires review rather than silent collapse. When several saved payments qualify, show the candidates before mapping; do not choose a link for the owner.

When a late receipt or statement row has a unique source reference and exactly one compatible saved expense within that window, **Link to saved payment** attaches the original evidence without posting or teaching rules. This comparison can precede account selection. The [resolution transaction](../../../crates/navi-finance/src/import/store/evidence.rs) checks the current draft, consumes matching pending evidence and records the link. Reimport checks linked identities as well as original ones. Undo restores queued evidence and removes only that link. Undo of the original import cannot silently cascade over a later link.

The single-receipt review uses the same eligibility checks as automatic posting. Merchant suggestions require at least two consistently categorized purchases in the same currency. For suggestions only, fold ASCII case, full-width ASCII forms and repeated whitespace. A suggestion is not a rule until the owner explicitly adopts it and confirms the import.

**Already recorded** removes only the receipt. **Select payment** includes it for explicit confirmation. Undo reverses only that operation, preserving unrelated pending work. Use [the trace](diagnostics.md) to distinguish rejection, deduplication and a failed write.
