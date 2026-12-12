# NaviWealth Agent Guide

NaviWealth is a local-first personal finance and health app for one Android
phone. The client is NSH (Rust shell + TypeScript/TSX extensions + Kotlin BLE/share host)
in `apps/nsh-client/`; business truth lives in `crates/navi-finance/` and
`crates/navi-health/`. The Flutter client and Sync v3 backend retired on
2026-11-15 and are archived at the `flutter-final` git tag. Read
`docs/product/product-scope.md` and `docs/roadmap/roadmap-nsh.md` before
planning work. Start with `docs/agent-map.md` to load the smallest authoritative
context for a task.

## Repository Map

| Area | Path | Language |
|---|---|---|
| NSH client (shell, adapters, Android host) | `apps/nsh-client/` | Rust, TSX, Kotlin |
| Finance (ledger, holdings, catalog) | `crates/navi-finance/` | Rust |
| Health (meals, nutrition, wearable observations) | `crates/navi-health/` | Rust |
| Local receipt OCR | `crates/navi-ocr/` | Rust |
| Neutral SQLite infrastructure | `crates/navi-storage/` | Rust |
| Personal Agent & bounded LLM runtime | `crates/navi-assistant/` | Rust, pi-rust |
| App extensions (manifest, signed pkg, contracts) | `crates/navi-extensions/` | Rust |
| First-party extensions & shared `naviwealth-sdk` | `extensions/` | TypeScript, TSX |
| Pinned NSH engine patch | `third_party/nsh-engine/` | Rust |
| Market data SDK (Tencent) | `third_party/market-data-rs/` | Rust |
| Catalog source CSVs & build/publish pipeline | `tool/asset_catalog/` | CSV, Python |
| Project docs | `docs/` | Markdown |
| CI/CD | `.github/workflows/` | GitHub Actions |

NSH client layout:

```text
apps/nsh-client/
  src/
    app/              startup, foreground services and desktop preview
    shell/            routes, native actions, presentation, dock and retained slots
    features/         assistant, capture, finance, health, records, review, import,
                      extensions, models, backup and settings; each owns its ui/
    extension_host/   registry, runtime, queries, effects, capabilities and NSH bridge
    infrastructure/   SQLite lifecycle, backup formats, photos, TLS, diagnostics and tasks
    platform/         incoming shares, capture services, keyboard and system updates
    ui/               shared components, materials, typography, motion and tokens
    i18n/             English and Chinese copy, failure messages and formatting
  App.tsx     mixed entry mounting the Rust shell, extension pages & BLE bridge
  tsx/        extension TSX module linker (`Pages.tsx`) and generic BLE bridge (`BleTransport.ts`)
  android/    app-owned Kotlin/Gradle foreground BLE & incoming-share host
  tests/      headless Rust flows (`nsh-testing`) and mixed TSX acceptance flows
```

## Architecture Rules

- Domain truth lives in Rust crates. `navi-finance` owns ledger, holdings and
  catalog repositories; `navi-health` owns meal/favorite models and repositories,
  nutrition, weight/review calculations, body measurement estimates and
  source-tagged wearable observations. `navi-storage` supplies neutral SQLite
  migrations, snapshots and atomic table replacement. Domain crates depend only
  on neutral infrastructure, never on sibling domain business models. Keep
  deterministic calculations out of any model.
- New user-facing features default to independent signed TypeScript/TSX
  extensions per `docs/architecture/extension-platform.md`. Bundled and
  installed packages share `naviwealth-sdk`, the signed `.nshpkg` format and the
  NSH module linker. Six core packages are bundled (`today-overview`,
  `records-overview`, `asset-overview`, `review-overview`,
  `valuation-maintenance`, `statement-importers`); five curated optional
  packages (`events`, `subs`, `ccb-import`, `garmin-health`, `afu-wl-scale`)
  ship via the signed Extension Store. Do not restore retired duplicate native pages. Add Rust code only for
  reusable host capabilities, domain rules, device/system adapters, permission
  and confirmation boundaries, or essential shell/recovery interactions.
- Local-only: no Sync, no login, no NaviWealth backend. Business data lives in
  plain SQLite (`rusqlite`, bundled) in the app's private directory (no
  SQLCipher, no Keystore); NSH KV is a 5 MiB preferences store. Only exported
  `NWBK` backups are passphrase-encrypted (`docs/architecture/personal-local-scope.md`).
- Scope follows `docs/product/product-scope.md`: personal use, four fixed tabs,
  unified Personal Agent (permanent Main + topical threads). Do not port removed
  Flutter features (KnowledgeOS, ExecutionOS, seven named agents, legacy Memory
  Runtime, FIRE, options, rebalance, Runway, broker statement import).
- AI is device-only against user-owned LLM profiles (`docs/architecture/personal-agent.md`).
  Model resolution and provider protocols live in pinned pi-rust
  (`rpi-runtime` / `rpi-ai` / `rpi-agent`) through
  `navi-assistant`; Review readings and connection tests use a single bounded
  text call, while Personal Agent uses the bounded multi-step loop. Runs are
  bounded and cancellable; restart/restore never replays tools. Record proposals
  render as inline editable cards inside the thread; explicit confirmation owns
  the atomic business write and receipt. Saved memories require confirmation and
  travel with threads/linked drafts in encrypted backups.
- Dated observations (prices, FX, valuations) keep provenance and never
  overwrite manual entries on the same or newer day.
- Android-only for releases; desktop builds exist for development and headless
  tests. Web and iOS are out of scope.

## Build And Test

Each crate is an independent Cargo workspace; there is no root `Cargo.toml`.
Keep each workspace's `Cargo.lock` committed and use `--locked`.

```bash
rtk cargo fmt --manifest-path <crate>/Cargo.toml --all -- --check
rtk cargo clippy --manifest-path <crate>/Cargo.toml --all-targets --locked -- -D warnings
rtk cargo test --manifest-path <crate>/Cargo.toml --locked
```

Run for `apps/nsh-client`, `crates/navi-finance`, `crates/navi-health`,
`crates/navi-storage`, `crates/navi-assistant`, `crates/navi-extensions` and `crates/navi-ocr`.
Prefer `./tool/check.sh` for changed-scope local verification, `--plan` to
inspect commands, `--full` for the complete local non-release gates, and
`--ci PHASE` to reproduce a CI failure. CI runs the required suites in parallel
once per candidate; explicit APK release commits also build and sign Android.

Before a full local NSH client verification or release build, run
`bash tool/clean-nsh-build-cache.sh` to reclaim accumulated app/host dev builds
when the target reaches 80 GiB. Register new Rust flows in their test group’s `mod.rs`
(`tests/packages/` for extension flows, otherwise the corresponding headless group); use module-name filters for
focused testing. Keep app version/build numbers stable during development;
bump them only when preparing an actual tagged release (see
`docs/operations/branch-protection.md`).

Extensions (`extensions/README.md`):

```bash
rtk npm ci --prefix extensions --ignore-scripts --no-audit
rtk npm --prefix extensions run build          # regenerate signed .nshpkg installers & offline catalog
rtk npm --prefix extensions run check          # Biome, types, tooling tests & installer freshness
node tool/extension-dev.mjs preview <pkg-dir>  # isolated desktop preview with --watch
```

Generated `.nshpkg` installers and `roots.json` in
`crates/navi-extensions/examples/` are committed build artifacts—never edit them
by hand. After editing `apps/nsh-client/App.tsx` or `apps/nsh-client/tsx/`,
rebuild the mixed test bundle with `node tool/build-native-test-app.mjs`.

Securities catalog and docs:

```bash
./tool/build-asset-catalog.sh                  # stub bake from committed CSVs
python3 -m pytest tool/asset_catalog/tests
python3 -m tool.asset_catalog.validate_release
node tool/check-docs.mjs                       # first-party documentation link/path check
node --test tool/tests/check-docs.test.mjs     # document checker regressions
```

Release only on explicit user request: from clean `main`, run
`./tool/release.sh` (optional `--version X.Y.Z` and `--notes TEXT`). It prepares
and pushes the version/fixture commit; unified CI alone signs, tags and publishes.
Use the printed SHA to inspect the run or retry failed jobs. See
`docs/operations/branch-protection.md`.

## Search Workflow

Use CodeGraph for structural questions and `rg` for text/prose.

CodeGraph:

- Find symbol: `codegraph_search`
- Focused task context: `codegraph_context`
- Callers/callees/impact: `codegraph_callers`, `codegraph_callees`, `codegraph_impact`
- Directory inventory: `codegraph_files`

Use `rg` for exact strings, comments, config literals, and generated-file checks.

## Conventions

- Rust: pinned dated nightly per workspace; `rustfmt` and strict clippy with
  `-D warnings`; errors are `Result`, UI-facing errors are strings mapped at
  the seam.
- Money is exact: integer minor units and string decimals; floating point
  never touches accounting truth; postings sum to zero separately within
  each currency.
- Documentation: update the owning SSOT (see `docs/agent-map.md`); run
  `node tool/check-docs.mjs` after doc changes; keep `README.md` and
  `llms.txt` consistent with the docs tree.

## Testing Rules

- Crates express contracts as tests: property tests for ledger invariants,
  fixtures for catalog, body-composition and wearable data. Statement parser,
  Garmin and AFU-WL protocol fixtures live in their TypeScript extensions.
- NSH client has headless flows (`nsh-testing`) and mixed TSX flows for
  conversation, review, extensions, BLE/scale, backup and atomic restore
  (malformed backups must never touch current data).
- Physical Android device evidence (TLS, BLE, IME/Back, performance, signed
  in-place upgrade) is tracked separately in `docs/roadmap/roadmap-nsh.md`;
  headless or emulator checks never close a physical-device gate.

## Environment

- No secrets in the repository. Android release signing arrives via
  `KEYSTORE_BASE64`/password secrets (`tool/sign-nsh-apk.sh` keeps passwords out
  of argv); Extension Store signing uses `EXTENSION_STORE_SIGNING_KEY` and
  `EXTENSION_STORE_PUBLIC_KEY`.
- Local development defaults: pinned nightly per workspace; WSL2 + Windows
  emulator topology is in `docs/development/local-development.md`.
- NSH generates `.nsh/` and `target/` inside `apps/nsh-client/`; both are
  gitignored. Pass a single test file to `nsh test` (e.g.,
  `NW_PREVIEW=afu-wl-scale nsh test tests/ui/scale-mixed.test.ts` from
  `apps/nsh-client/`) to avoid re-running `cargo test`.

## Documentation Index

| Doc | Use |
|---|---|
| `docs/agent-map.md` | Task → SSOT router |
| `docs/product/product-scope.md` | Product scope SSOT |
| `docs/roadmap/roadmap-nsh.md` | Active open gates & operating rules |
| `docs/architecture/personal-local-scope.md` | Personal, local-only scope policy |
| `docs/architecture/extension-platform.md` | Extension-first architecture, capabilities, Store, BLE & integrations |
| `docs/architecture/personal-agent.md` | Personal Agent runtime, threads, tasks, tools & diagnostics |
| `docs/architecture/data-runtime.md` | Local SQLite, query queue, caches & media runtime |
| `docs/development/local-development.md` | Local setup and Android debugging |
| `docs/operations/branch-protection.md` | CI checks, Extension Store & APK release policy |
| `extensions/README.md` | Extension authoring, SDK & local preview guide |
| `tool/asset_catalog/README.md` | Securities catalog pipeline |

<!-- headroom:rtk-instructions -->
# RTK (Rust Token Killer) - Token-Optimized Commands

When running shell commands, **always prefix with `rtk`**. This reduces context
usage by 60-90% with zero behavior change. If rtk has no filter for a command,
it passes through unchanged — so it is always safe to use.

## Key Commands
```bash
# Git (59-80% savings)
rtk git status          rtk git diff            rtk git log

# Files & Search (60-75% savings)
rtk ls <path>           rtk read <file>         rtk grep <pattern>
rtk find <pattern>      rtk diff <file>

# Test (90-99% savings) — shows failures only
rtk pytest tests/       rtk cargo test          rtk test <cmd>

# Build & Lint (80-90% savings) — shows errors only
rtk tsc                 rtk lint                rtk cargo build
rtk prettier --check    rtk mypy                rtk ruff check

# Analysis (70-90% savings)
rtk err <cmd>           rtk log <file>          rtk json <file>
rtk summary <cmd>       rtk deps                rtk env

# GitHub (26-87% savings)
rtk gh pr view <n>      rtk gh run list         rtk gh issue list

# Infrastructure (85% savings)
rtk docker ps           rtk kubectl get         rtk docker logs <c>

# Package managers (70-90% savings)
rtk pip list            rtk pnpm install        rtk npm run <script>
```

## Rules
- In command chains, prefix each segment: `rtk git add . && rtk git commit -m "msg"`
- For debugging, use raw command without rtk prefix
- `rtk proxy <cmd>` runs command without filtering but tracks usage
<!-- /headroom:rtk-instructions -->
