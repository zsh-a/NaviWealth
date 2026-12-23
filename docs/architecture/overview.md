# How NaviWealth works

The Android app contains the system of record. Signed TypeScript modules present the four tabs. The Rust shell decides what a module can see and which actions require the owner. Finance and health calculate results independently.

```mermaid
flowchart TD
    Pages["Signed TSX pages"] --> SDK["naviwealth-sdk"]
    SDK --> Host["Extension host"]
    Shell["NSH shell"] --> Work["Native workflows"]
    Host --> Work
    Android["Android shares and devices"] --> Work
    Work --> Finance["Finance"]
    Work --> Health["Health"]
    Work --> Agent["Personal Agent"]
    Agent --> Endpoint["Selected model"]
    Finance --> DB["Private SQLite"]
    Health --> DB
    Work --> DB
```

## Follow a payment

1. **Collect evidence.** [Android](android/capture.md) delivers a supported payment. A signed parser proposes fields; the app validates the result and checks pending evidence and the journal for duplicates.
2. **Decide whether to post.** A new automatic capture needs a separate grant, confirmed account and merchant-category mappings, and no ambiguity. Otherwise the owner reviews the evidence. A statement import or an Agent draft always follows its own confirmation flow.
3. **Commit once.** The host rechecks authority and revision. Finance balances postings per currency. The [transaction](data.md#confirming-a-record) consumes the evidence and publishes the change only after commit.
4. **Read the result.** Today, Records, Assets and Review query the same committed sources. A different presentation must not change the total.

## Compatibility and data preservation

**Keep one implementation of each behavior.** Backward compatibility with retired code and APIs is not a default requirement. When replacing a contract, move every caller to the new one and remove the old implementation, configuration, fixtures and documentation together. Keep tests for behavior that still matters; delete tests that only exercise retired paths.

Before adding an abstraction, adapter or fallback, name the current caller, supported contract or failure it addresses. A hypothetical future client or a retired package is not enough.

**Preserve the owner's records independently of the code that created them.** Choose the upgrade path by what changes:

- **Within a generation**, migrate stored data forward and verify that existing records and backups retain their meaning. Advance app and extension versions at release without reusing published versions. A refactor alone never justifies resetting data or version numbers.
- **Across an explicitly approved generation reset**, keep old format readers in a [standalone converter](../guides/backup-restore.md). Read an encrypted export and write a separate encrypted backup in the current format. Leave the original database, photos and backup intact. The app uses its normal [restore checks](data.md#backup-and-restore); the owner reinstalls extensions and reviews access before use.

## Where a change belongs

| Change | Start with | Boundary |
|---|---|---|
| A new page, parser or device protocol | [Extension quickstart](../../extensions/README.md) | Use public capabilities, never app internals or raw SQLite. |
| A capability shared by packages | [Extension host](extensions.md) | Pair the SDK contract with native validation, grants and cancellation. |
| Navigation, confirmation, credentials or recovery | [Client layout](../../apps/nsh-client/README.md#shell-responsibilities--layout) | The shell presents the workflow. Business modules do not import screens. |
| An invariant or calculation | [Finance](../../crates/navi-finance/) or [health](../../crates/navi-health/) | Neither imports the other. Share [storage primitives](../../crates/navi-storage/) and compose results in the app. |
| A new table | The owning crate or module | Append a migration and describe the table in its [`Store`](data.md#backup-and-restore). Reach domain tables only through their crate. |
| A new way to ask a question | [Agent lifecycle](agent/overview.md) | The model can propose. The host selects context, checks tools and owns writes. |

[What leaves the phone](privacy.md) · [Restoring a backup](data.md#backup-and-restore) · [Find code and tests](../agent-map.md)
