# Architecture at a glance

NSH mounts signed TSX modules alongside a Rust shell; the shell owns navigation, credentials, confirmation and recovery. There is no server-side copy of the ledger. See [data policy](local-first.md) for outbound requests.

```mermaid
flowchart TD
    Entry["App.tsx · NSH mixed entry"] --> Shell["Rust shell · routes and dock"]
    Entry --> Modules["Signed TSX pages and handlers"]
    Modules --> SDK["naviwealth-sdk"]
    SDK --> Host["extension_host · grants, queries and effects"]
    Host --> Verify["navi-extensions · contracts and signatures"]
    Shell --> Features["Native feature workflows"]
    Host --> Features
    Host --> Platform["Android · BLE and shares"]
    Shell --> Platform
    Platform --> OCR["navi-ocr · receipt candidates"]
    Features --> Agent["navi-assistant · bounded pi-rust calls"]
    Agent --> Endpoint["Owner-selected model endpoint"]
    Features --> Finance["navi-finance · ledger and holdings"]
    Features --> Health["navi-health · meals and observations"]
    Finance --> Storage["navi-storage · SQLite primitives"]
    Health --> Storage
    Features --> Infra["App infrastructure · migrations, photos and restore"]
    Infra --> Storage
```

## Where a change belongs

| Change | Start here | Boundary |
|---|---|---|
| Page, parser, device protocol or integration | [Extension development](../../extensions/README.md) | Use public capabilities. Never import app internals, read SQLite directly or add a duplicate fallback page. |
| Reusable capability | [Extension platform](extension-platform.md) | Pair `extensions/sdk/contracts/` with `crates/navi-extensions/` and `apps/nsh-client/src/extension_host/`. A manifest declaration alone grants nothing. |
| Native workflow | [Client layout](../../apps/nsh-client/README.md#shell-responsibilities--layout) | Group state and UI in `features/`. Keep startup in `app/`, navigation in `shell/`, shared controls in `ui/`, copy in `i18n/` and Android adapters in `platform/`. Business logic does not import screens. |
| Calculation or invariant | [Finance](../../crates/navi-finance/) or [health](../../crates/navi-health/) | Neither domain imports its sibling. Use [neutral storage](../../crates/navi-storage/) below them and compose cross-domain work in the app. Never delegate exact arithmetic to a model. |

## Four paths through the app

1. **Read a tab.** At startup a worker opens and migrates SQLite. The app loads committed stores, migrates drafts and verifies installed packages before publishing their registry. A mounted page requests a typed query. The [query queue](data-runtime.md#query-runtime) checks scope and revisions, reads a snapshot and rejects stale results before display.
2. **Save a proposed record.** A [conversation turn](agent/overview.md) may produce a structured proposal. The host validates it, stores a linked draft and renders an editable card. Confirmation commits domain rows, consumes the draft and records a receipt in one transaction. Only committed state invalidates affected views.
3. **Install an extension.** Verify the [Store catalog and package](extension-platform.md#packaging--extension-store-distribution) or a file with its companion root. Review the requested grants before enabling. The host checks revision, scope and permission again when executing a capability. A missing provider leads to native recovery.
4. **Restore a backup.** Decrypt and validate [the backup](../../apps/nsh-client/README.md#encrypted-backups-nwbk--photo-lifecycle) on a scratch database. Reconcile photos and present counts. After approval, preserve a safety copy, recheck the live revision and swap data atomically. Interrupted tasks never replay on startup.
