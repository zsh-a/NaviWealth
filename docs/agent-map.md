# Agent Task Map

Status: active documentation router (revised 2026-12-08).

Use this page to load the smallest authoritative context for a task. It is a
router, not a second source of product or architecture truth.

## Client Direction

[Product Scope](product/product-scope.md),
[Personal Local Scope](architecture/personal-local-scope.md) and the
[NSH Roadmap](roadmap/roadmap-nsh.md) govern scope and acceptance gates.
[Extension Platform Architecture](architecture/extension-platform.md) owns the
extension-first model: new user-facing features default to signed TypeScript/TSX
extensions, while Rust crates own domain truth (`navi-finance`, `navi-health`,
`navi-storage`), Personal Agent runtime (`navi-assistant`) and capability
validation (`navi-extensions`). Android is the only release target; Flutter and
Sync v3 retired on 2026-11-15 (`flutter-final` tag).

## Task Routing

| Task | Read first | Code authority | Minimum verification |
|---|---|---|---|
| Plan or scope product work | [Product Scope](product/product-scope.md), [Roadmap](roadmap/roadmap-nsh.md), [Personal Local Scope](architecture/personal-local-scope.md) | `docs/product/`, `docs/roadmap/` | Scope rules & phase exit evidence |
| Change NSH shell UI, tokens or navigation | [`apps/nsh-client/README.md`](../apps/nsh-client/README.md), [`apps/nsh-client/DESIGN.md`](../apps/nsh-client/DESIGN.md) | `apps/nsh-client/src/`, `apps/nsh-client/App.tsx`, `apps/nsh-client/tsx/` | Headless `nsh-testing` & mixed flows; `nsh check`; device evidence where gated |
| Change ledger, holdings, valuation or catalog truth | `crates/navi-finance/` tests | `crates/navi-finance/src/` | Focused `cargo test` fixtures; exact money/rounding invariants |
| Change meals, nutrition, body-comp or wearable models | `crates/navi-health/` tests | `crates/navi-health/src/`, `apps/nsh-client/src/features/health/wearable.rs` | Focused `cargo test` fixtures |
| Change statement import parsing or review | [Extension Platform](architecture/extension-platform.md#9-unified-statement-import), [Extension Development](../extensions/README.md) | `extensions/statement-importers/`, `extensions/ccb-import/`, `apps/nsh-client/src/features/import/statement_import.rs` | Parser fixtures, `npm --prefix extensions run check`, native import review tests |
| Change Garmin integration or sync policy | [Extension Platform](architecture/extension-platform.md#7-external-integration-services--health-observations), [Extension Development](../extensions/README.md) | `extensions/garmin-health/`, `apps/nsh-client/src/extension_host/capabilities/integrations/mod.rs` | Protocol tests, `npm --prefix extensions run check`, signed integration tests |
| Change AFU-WL scale or Android BLE/share host | [Extension Platform](architecture/extension-platform.md#8-generic-ble-hardware--measured-records), [`apps/nsh-client/android/README.md`](../apps/nsh-client/android/README.md) | `extensions/afu-wl-scale/`, `apps/nsh-client/src/extension_host/bridge/hardware.rs`, `apps/nsh-client/src/features/health/measurements.rs`, `apps/nsh-client/android/` | Protocol fixtures, `scale-mixed.test.ts`, Android JVM tests & lint; physical gate separately |
| Change local receipt OCR or shared-image routing | [Android Host](../apps/nsh-client/android/README.md#sharing-into-the-app), [Extension Platform](architecture/extension-platform.md#9-unified-statement-import) | `crates/navi-ocr/`, `apps/nsh-client/src/platform/incoming.rs`, `extensions/statement-importers/` | OCR fixtures and incoming headless flow; real payment images remain a physical gate |
| Change persistence, migrations or encrypted backup | [`apps/nsh-client/README.md`](../apps/nsh-client/README.md), [Data Runtime](architecture/data-runtime.md) | `crates/navi-storage/`, domain repositories, `apps/nsh-client/src/infrastructure/database/mod.rs`, `apps/nsh-client/src/features/backup/workflow.rs` | Migration, backup roundtrip and atomic malformed-restore tests |
| Change query scheduling, caching or media performance | [Data Runtime](architecture/data-runtime.md) | `apps/nsh-client/src/extension_host/queries/query_runtime.rs`, `apps/nsh-client/src/extension_host/queries/query_sources.rs`, `apps/nsh-client/src/infrastructure/photos/media.rs`, `apps/nsh-client/src/infrastructure/tasks.rs` | Revision invalidation, cancellation, bounded cache & large-data tests |
| Change Personal Agent, threads, capture, tools or Review reading | [Personal Agent](architecture/personal-agent.md), [`crates/navi-assistant/README.md`](../crates/navi-assistant/README.md) | `crates/navi-assistant/`, `apps/nsh-client/src/features/assistant/`, `apps/nsh-client/src/features/capture/model.rs`, `apps/nsh-client/src/features/assistant/ui/mod.rs` | Loopback HTTP/SSE provider fixtures, compaction/cancellation, `assistant_flow` & `capture` tests |
| Author an extension or change host capability contracts | [Extension Platform](architecture/extension-platform.md), [Extension Development](../extensions/README.md) | `extensions/sdk/contracts/`, `extensions/`, `crates/navi-extensions/`, `apps/nsh-client/src/extension_host/`, `apps/nsh-client/src/features/extensions/ui/extension_surfaces/mod.rs` | `npm --prefix extensions run check`, `navi-extensions` tests, native/mixed flows |
| Change the securities catalog | [`tool/asset_catalog/README.md`](../tool/asset_catalog/README.md) | `tool/asset_catalog/` | `python3 -m pytest tool/asset_catalog/tests`, `validate_release` |
| Change CI, Extension Store or APK release flow | [Branch Protection & Releases](operations/branch-protection.md) | `.github/workflows/`, `tool/check.sh`, `tool/ci/plan.py`, `tool/ci/check.py`, `tool/release.py`, `tool/publish-nsh-release.sh` | `./tool/check.sh --ci docs`, workflow syntax and affected build phase |
| Change Rust toolchain or local workspace setup | [Local Development](development/local-development.md) | `rust-toolchain.toml`, `.cargo/config.toml` | `rtk cargo test --locked` in touched workspaces |

## Source-Of-Truth Rules

- Code declarations and tests own exact inventories; do not copy field lists
  across Markdown files.
- Architecture docs own boundaries and implemented runtime invariants; Product
  Scope owns user-facing features; Roadmap owns open delivery/device gates.
- When two documents overlap, resolve ownership in the designated SSOT rather
  than maintaining duplicate prose.

## Verification

Run the focused `cargo test --locked`, `cargo clippy --all-targets --locked -- -D warnings`
and `cargo fmt --all -- --check` for touched workspaces, plus
`npm --prefix extensions run check` when touching extensions and
`node tool/check-docs.mjs` after doc changes. See
[Local Development](development/local-development.md) for full commands.
