# Find the code and the smallest useful check

Start with the [product](product.md), [open checks](acceptance.md) and [system boundaries](architecture/overview.md). Run `./tool/check.sh --plan` from the repository root. The [test guide](development/testing.md) lists commands for each phase.

## Client and data

Paths beginning with `src/` below are relative to [the client](../apps/nsh-client/README.md).

| Task | Start here | Verify |
|---|---|---|
| Navigation, actions or controls | `src/shell/`, `src/ui/`, [design](../apps/nsh-client/DESIGN.md) | Headless navigation, mixed UI and emulator interactions |
| Ledger, holdings or FX | [Finance](../crates/navi-finance/src/) | Balanced postings, exact rounding, provenance and missing data |
| Meals, body or wearable observations | [Health](../crates/navi-health/src/), `src/features/health/` | Domain fixtures and edits |
| Persistence and backup | [Storage](../crates/navi-storage/), `src/app/stores.rs`, `src/infrastructure/database/`, `src/features/backup/` | Migrate and round-trip; failed restore leaves live data intact |
| Queries, photos and background work | [Data flow](architecture/data.md), `src/extension_host/queries/`, `src/infrastructure/` | Invalidation, cancellation, cache bounds and large inputs |

## Agent and extensions

| Task | Start here | Verify |
|---|---|---|
| Metrics, goals and saved views | [Metric catalog](../apps/nsh-client/src/features/metrics/catalog.rs), [goals](../apps/nsh-client/src/features/goals/), [generated views](../apps/nsh-client/src/features/assistant/studio/views.rs) | [Owner flows](../apps/nsh-client/tests/assistant/personal_intelligence.rs), [Android](../apps/nsh-client/tests/ui/personal-native.test.ts) |
| Conversation, tools or memory | [Implementation map](architecture/agent/overview.md#implementation-map), [evaluation](development/evaluation.md#change-routing) | Loopback fixtures, cancellation, approval, retrieval and replay |
| Package or shared capability | [Authoring](../extensions/README.md), [SDK](../extensions/sdk/contracts/), [validation](../crates/navi-extensions/src/), `src/extension_host/` | Tooling, signature, grants, stale results and mixed flows |
| File or receipt import | [Readers](../extensions/statement-importers/), [OCR](../crates/navi-ocr/), `src/platform/incoming.rs`, `src/features/import/` | Parser fixtures, duplicate review, automatic posting, Undo and Android host |
| Garmin | [Integration](../extensions/garmin-health/), `src/extension_host/capabilities/integrations/` | Protocol, grants and persistence |
| Bluetooth | [Scale](../extensions/afu-wl-scale/), [Android host](../apps/nsh-client/android/README.md), `src/extension_host/bridge/hardware.rs` | Protocol, scale mixed flow, JVM tests and lint; device checks separately |

## Tooling

- [Environment](development/setup.md): update both toolchain pins together. Run locked checks in the owning workspace.
- [Catalog](../tool/asset_catalog/README.md): test the builder and validate the release.
- [CI](development/testing.md#how-ci-selects-jobs) and [release](development/release.md): check [the planner](../tool/ci/plan.py), workflow syntax and affected phases.
- [Docs](development/documentation.md): update the owning guide, indexes and screenshots. Check the rendered result.
