# NaviWealth Documentation

NaviWealth is a local-first personal finance and health app for one Android
phone, built on NSH 0.8.1 with a Rust native shell/capability host and signed
TypeScript/TSX feature extensions. Business truth lives in `navi-finance` and
`navi-health`; `navi-assistant` embeds pinned pi-rust for the unified Personal
Agent. There is no backend, no sync and no account system—only device-local
SQLite and passphrase-encrypted backups.

This documentation follows a strict single-source-of-truth (SSOT) layout:

- `docs/architecture/` holds four focused architectural pillars (scope policy,
  extension platform, personal agent, data runtime).
- `docs/product/` and `docs/roadmap/` own product scope and open acceptance gates.
- Code-adjacent `README.md` files own engineering workflows and module APIs.
- `AGENTS.md` (`CLAUDE.md`) is the compact AI operating guide; `llms.txt` is the
  LLM entry point.

## Start Here

| Need | Read |
|---|---|
| Route an Agent task to the minimum SSOT set | [Agent Task Map](agent-map.md) |
| Understand product boundaries & removed features | [Product Scope](product/product-scope.md) |
| Check active open gates & physical-device readiness | [NSH Roadmap](roadmap/roadmap-nsh.md) |
| Review local-only, privacy & hardware/network policy | [Personal Local Scope](architecture/personal-local-scope.md) |
| Design or work on extensions, Store, integrations or BLE | [Extension Platform Architecture](architecture/extension-platform.md), [Extension Development](../extensions/README.md) |
| Work on Personal Agent, threads, tasks, tools or Review reading | [Personal Agent Architecture](architecture/personal-agent.md), [`crates/navi-assistant/README.md`](../crates/navi-assistant/README.md) |
| Work on SQLite reads, query queue, caches or media lifecycle | [Local Data and Resource Runtime](architecture/data-runtime.md) |
| Work on the NSH client, visual design or Android host | [`apps/nsh-client/README.md`](../apps/nsh-client/README.md), [`DESIGN.md`](../apps/nsh-client/DESIGN.md), [`android/README.md`](../apps/nsh-client/android/README.md) |
| Work on finance or health domain truth | `crates/navi-finance/` & `crates/navi-health/` (tests are the executable contract) |
| Set up local toolchains or WSL2 Android debugging | [Local Development](development/local-development.md) |
| Understand CI checks, Extension Store & APK releases | [Branch Protection & Releases](operations/branch-protection.md) |
| Refresh the securities catalog | [`tool/asset_catalog/README.md`](../tool/asset_catalog/README.md) |

## Code Roots

```text
apps/nsh-client/            NSH 0.8.1 native shell, adapters, Android BLE/share host, tests
crates/navi-finance/        double-entry ledger, holdings, attribution, securities catalog truth
crates/navi-health/         meals, favorites, nutrition, review, body-composition & wearable models
crates/navi-storage/        neutral SQLite migrations, snapshots and atomic table replacement
crates/navi-assistant/      pinned pi-rust Agent loop, provider adaptation and single-turn calls
crates/navi-extensions/     manifests, signed .nshpkg verification and typed capability contracts
extensions/                 13 first-party TypeScript/TSX packages (6 core + 7 Store) & naviwealth-sdk
third_party/nsh-engine/     pinned NSH 0.8.1 engine with native module source resolver
third_party/market-data-rs/ market-data SDK (Tencent quotes)
tool/asset_catalog/         catalog CSV sources, build, validation and publish pipeline
```

## Maintenance Policy

Keep each topic in one SSOT and point to code declarations/tests instead of
duplicating field inventories in prose. When a document is superseded, update
the owning SSOT and remove the obsolete file. Retired Flutter-era docs remain
reachable at the `flutter-final` tag.
