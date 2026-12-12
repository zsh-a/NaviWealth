# Task → code → verification

Before planning, read [product scope](product/scope.md) and [open gates](product/roadmap.md). Use [architecture](architecture/overview.md) to place new work and [test strategy](testing/strategy.md) to select a command.

## Product and native client

| Task | Read first | Code authority | Minimum verification |
|---|---|---|---|
| Plan or scope product work | [Product Scope](product/scope.md), [Roadmap](product/roadmap.md), [Local-first policy](architecture/local-first.md) | `docs/product/` | Scope rules and [acceptance evidence](testing/device-acceptance.md) |
| Change NSH shell UI, tokens or navigation | [`apps/nsh-client/README.md`](../apps/nsh-client/README.md), [`apps/nsh-client/DESIGN.md`](../apps/nsh-client/DESIGN.md) | `apps/nsh-client/src/`, `apps/nsh-client/App.tsx`, `apps/nsh-client/tsx/` | Headless `nsh-testing` & mixed flows; `nsh check`; device evidence where gated |
| Change ledger, holdings, valuation or catalog truth | `crates/navi-finance/` tests | `crates/navi-finance/src/` | Focused `cargo test --locked` fixtures; exact money/rounding invariants |
| Change meals, nutrition, body-comp or wearable models | `crates/navi-health/` tests | `crates/navi-health/src/`, `apps/nsh-client/src/features/health/wearable.rs` | Focused `cargo test --locked` fixtures |
| Change persistence, migrations or encrypted backup | [`apps/nsh-client/README.md`](../apps/nsh-client/README.md), [Data Runtime](architecture/data-runtime.md) | `crates/navi-storage/`, domain repositories, `apps/nsh-client/src/infrastructure/database/mod.rs`, `apps/nsh-client/src/features/backup/workflow.rs` | Migration, backup roundtrip and atomic malformed-restore tests |
| Change query scheduling, caching or media performance | [Data Runtime](architecture/data-runtime.md) | `apps/nsh-client/src/extension_host/queries/query_runtime.rs`, `apps/nsh-client/src/extension_host/queries/query_sources.rs`, `apps/nsh-client/src/infrastructure/photos/media.rs`, `apps/nsh-client/src/infrastructure/tasks.rs` | Revision invalidation, cancellation, bounded cache & large-data tests |

## Personal Agent and extensions

| Task | Read first | Code authority | Minimum verification |
|---|---|---|---|
| Change Personal Agent, threads, capture, tools or Review reading | [Personal Agent](architecture/agent/overview.md), [`crates/navi-assistant/README.md`](../crates/navi-assistant/README.md) | `crates/navi-assistant/`, `apps/nsh-client/src/features/assistant/`, `apps/nsh-client/src/features/capture/model.rs`, `apps/nsh-client/src/features/assistant/ui/mod.rs` | Loopback HTTP/SSE provider fixtures, compaction/cancellation, `assistant_flow` & `capture` tests |
| Change Agent retrieval or evaluation | [Memory](architecture/agent/memory.md), [evaluation](testing/agent-evaluation.md) | `apps/nsh-client/src/features/assistant/recall/`, `tool/assistant-eval.py` | Bilingual baseline, snapshot invalidation, local replay |
| Author an extension or change host capability contracts | [Extension platform](architecture/extension-platform.md), [SDK patterns](development/extension-sdk.md) | `extensions/sdk/contracts/`, `extensions/`, `crates/navi-extensions/`, `apps/nsh-client/src/extension_host/`, `apps/nsh-client/src/features/extensions/ui/extension_surfaces/mod.rs` | `npm --prefix extensions run check`, `navi-extensions` tests, native/mixed flows |
| Change statement import parsing or review | [Extension Platform](architecture/extension-platform.md#9-unified-statement-import), [Extension Development](../extensions/README.md) | `extensions/statement-importers/`, `extensions/ccb-import/`, `apps/nsh-client/src/features/import/statement_import.rs` | Parser fixtures, `npm --prefix extensions run check`, native import review tests |
| Change Garmin integration or sync policy | [Extension Platform](architecture/extension-platform.md#7-external-integration-services--health-observations), [Extension Development](../extensions/README.md) | `extensions/garmin-health/`, `apps/nsh-client/src/extension_host/capabilities/integrations/mod.rs` | Protocol tests, `npm --prefix extensions run check`, signed integration tests |
| Change AFU-WL scale or Android BLE host | [BLE host](architecture/android/hardware.md), [measurement drafts](architecture/extension-platform.md#8-generic-ble-hardware--measured-records), [`apps/nsh-client/android/README.md`](../apps/nsh-client/android/README.md) | `extensions/afu-wl-scale/`, `apps/nsh-client/src/extension_host/bridge/hardware.rs`, `apps/nsh-client/src/features/health/measurements.rs`, `apps/nsh-client/android/` | Protocol fixtures, `apps/nsh-client/tests/ui/scale-mixed.test.ts`, Android JVM tests & lint; physical gate separately |
| Change local OCR, Android sharing or receipt capture | [Payment evidence](architecture/android/capture.md), [Extension Platform](architecture/extension-platform.md#9-unified-statement-import) | `crates/navi-ocr/`, `apps/nsh-client/src/platform/incoming.rs`, `extensions/statement-importers/` | OCR fixtures, incoming headless flow and Android JVM tests; real payment images remain a physical gate |

## Build, operations and documentation

| Task | Read first | Code authority | Minimum verification |
|---|---|---|---|
| Change the securities catalog | [`tool/asset_catalog/README.md`](../tool/asset_catalog/README.md) | `tool/asset_catalog/` | `python3 -m pytest tool/asset_catalog/tests`, `validate_release` |
| Change CI, Extension Store or APK release flow | [CI](operations/ci.md), [release](operations/release.md) | `.github/workflows/`, `tool/check.sh`, `tool/ci/plan.py`, `tool/ci/check.py`, `tool/release.py`, `tool/publish-nsh-release.sh` | `./tool/check.sh --ci docs`, workflow syntax and affected build phase |
| Change Rust toolchain or local workspace setup | [Local Development](development/setup.md) | `rust-toolchain.toml`, `.cargo/config.toml` | `rtk cargo test --locked` in touched workspaces |
| Change docs, navigation or screenshots | [Maintenance](operations/maintenance.md) | `docs/index.md`, `tool/check-docs.mjs` | `./tool/check.sh --ci docs`; inspect rendered assets |

Code and tests own exact field inventories. Product scope owns behavior, architecture owns runtime boundaries and the roadmap owns open gates. Update the owning page rather than duplicating a contract.
