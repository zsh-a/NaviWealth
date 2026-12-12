# NaviWealth Agent Guide

NaviWealth is a local-first finance and health app for one Android phone.
Start with [task routing](docs/agent-map.md). Read [product scope](docs/product/scope.md)
and the [roadmap](docs/product/roadmap.md) before planning. See the
[architecture overview](docs/architecture/overview.md) and [client layout](apps/nsh-client/README.md#shell-responsibilities--layout)
for ownership and [the index](docs/index.md) for all guides. Flutter and Sync v3
retired on 2026-11-15 and remain at the `flutter-final` tag.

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
  NSH module linker. See the [package inventory](extensions/README.md#maintained-packages--extension-store).
  Do not restore retired duplicate native pages. Add Rust code only for
  reusable host capabilities, domain rules, device/system adapters, permission
  and confirmation boundaries, or essential shell/recovery interactions.
- Local-only: no Sync, no login, no NaviWealth backend. Business data lives in
  plain SQLite (`rusqlite`, bundled) in the app's private directory (no
  SQLCipher, no Keystore); NSH KV is a 5 MiB preferences store. Only exported
  `NWBK` backups are passphrase-encrypted (`docs/architecture/local-first.md`).
- Scope follows `docs/product/scope.md`: personal use, four fixed tabs,
  unified Personal Agent (permanent Main + topical threads). Do not port removed
  Flutter features (KnowledgeOS, ExecutionOS, seven named agents, legacy Memory
  Runtime, FIRE, options, rebalance, Runway, broker statement import).
- AI orchestration is local; inference uses owner-authorized LLM endpoints (`docs/architecture/agent/overview.md`).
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
`docs/operations/release.md`).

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
node tool/check-docs.mjs                       # documentation links, images, headings and index
node --test tool/tests/check-docs.test.mjs     # document checker regressions
```

Release only on explicit user request: from clean `main`, run
`./tool/release.sh` (optional `--version X.Y.Z` and `--notes TEXT`). It prepares
and pushes the version/fixture commit; unified CI alone signs, tags and publishes.
Use the printed SHA to inspect the run or retry failed jobs. See
`docs/operations/release.md`.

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
  `llms.txt` consistent with the docs tree. Generate the latter from `docs/index.md`
  with `node tool/check-docs.mjs --write`.

## Testing Rules

- Crates express contracts as tests: property tests for ledger invariants,
  fixtures for catalog, body-composition and wearable data. Statement parser,
  Garmin and AFU-WL protocol fixtures live in their TypeScript extensions.
- NSH client has headless flows (`nsh-testing`) and mixed TSX flows for
  conversation, review, extensions, BLE/scale, backup and atomic restore
  (malformed backups must never touch current data).
- Physical Android device evidence (TLS, BLE, IME/Back, performance, signed
  in-place upgrade) is tracked separately in `docs/product/roadmap.md`;
  headless or emulator checks never close a physical-device gate.

## Environment

- No secrets in the repository. Android release signing arrives via
  `KEYSTORE_BASE64`/password secrets (`tool/sign-nsh-apk.sh` keeps passwords out
  of argv); Extension Store signing uses `EXTENSION_STORE_SIGNING_KEY` and
  `EXTENSION_STORE_PUBLIC_KEY`.
- Local development defaults: pinned nightly per workspace; WSL2 + Windows
  emulator topology is in `docs/development/setup.md`.
- NSH generates `.nsh/` and `target/` inside `apps/nsh-client/`; both are
  gitignored. Pass a single test file to `nsh test` (e.g.,
  `NW_PREVIEW=afu-wl-scale nsh test tests/ui/scale-mixed.test.ts` from
  `apps/nsh-client/`) to avoid re-running `cargo test`.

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
