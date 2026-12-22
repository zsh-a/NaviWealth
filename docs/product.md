# What NaviWealth is for

One person uses one Android phone to record purchases and meals, check what they own and understand how their week went. A routine payment should take no attention once the owner has taught the app how to handle it. An unfamiliar one should ask a specific question.

## Four questions, four tabs

| Tab | Question | What belongs here |
|---|---|---|
| Today | What needs my attention? | Spending against the daily allowance beside intake, then the one thing to deal with now, today's records and the latest measurement. Other open work waits behind a count. Pin a personalized view of selected readings that refreshes locally. |
| Records | What happened on a particular day? | One timeline across money, meals, body readings and events. Search, correct or add to a date, even an empty one. |
| Assets | What do I own and owe? | Cash, debts and holdings, their valuation dates and sources, and the reasons net worth changed. |
| Review | How did the week or month go? | Compare like periods, see how many days were recorded and follow a change back to the day or entry that explains it. |

Keep the tabs fixed. Filters and chart choices change the current view; they do not create a second navigation hierarchy. Settings is reached from the Today header.

## Make a record easy to trust

- **Capture once.** A statement and a payment notification can describe the same purchase. Reconcile evidence before adding a transaction. [Automatic posting](guides/recording.md) requires separate permission, an exact account and merchant rule, and no conflict. Ask about exceptions where they appear.
- **Keep proposals editable.** One Personal Agent serves the permanent Main conversation and optional topics. Show what will be saved and let the owner correct it inline. Records proposed in conversation, changes to saved records and saved memories need approval.
- **Make corrections visible.** Link a receipt to its record. Offer Undo while the write is still safe to reverse. Show whether an amount was entered, observed or estimated.
- **Derive the answer.** Compute balances, positions, totals and averages from dated facts. An unknown opening balance, an unpriced currency and an unlogged day are different from zero. Separate estimates from saved snapshots.

## Boundaries

The phone holds the authoritative data. Import, local receipt recognition and ordinary review work without a model. The owner chooses whether to send selected context to a model, install an extension or export an encrypted backup. See [what can leave the phone](architecture/privacy.md#what-can-leave-the-phone).

A feature must answer a daily or weekly question. Add a record kind only if it replaces another or has a written justification. Daily tracking, for example, answers “How long did I read this week?” using a duration rather than a meal or payment. It shares the journal and Review with other records. A comparison with sleep describes an association, not a cause.

Build a new experience as a [signed extension](architecture/extensions.md) unless it needs a shared host capability. Keep permissions, confirmation and recovery consistent across providers.

[Design system](../apps/nsh-client/DESIGN.md) · [System architecture](architecture/overview.md) · [Open acceptance checks](acceptance.md)
