# NaviWealth Agent Guide

## Project context

NaviWealth is a local-first finance and health app for one owner on one Android phone.
Desktop is for development and tests. Flutter and Sync v3 are archived at `flutter-final`.

Start with the [task map](docs/agent-map.md) for code paths and minimum checks.
Before planning, read [product scope](docs/product/scope.md) and [open gates](docs/product/roadmap.md).
Use the [architecture overview](docs/architecture/overview.md) to place changes and the
[documentation index](docs/index.md) for deeper references.

## Architecture rules

- Keep four fixed tabs and one Personal Agent (permanent Main plus topics).
  Do not restore retired features or duplicate extension pages in Rust.
- Default to [signed TSX extensions](docs/architecture/extension-platform.md) using
  `naviwealth-sdk`. The [NSH host](apps/nsh-client/README.md#shell-responsibilities--layout)
  owns navigation, reusable capabilities, system adapters, permissions, confirmation and recovery.
- Keep deterministic calculations in `navi-finance` and `navi-health`. Neither domain
  imports the other. Share SQLite primitives through `navi-storage`.
- Use integer minor units and decimal strings, never floats, for accounting. Balance
  postings per currency. Keep price, FX and valuation provenance; never overwrite
  manual entries dated the same day or later.
- Keep [Agent orchestration](docs/architecture/agent/overview.md) local. Use pinned
  pi-rust through `navi-assistant` for bounded, cancellable calls to authorized endpoints.
  Review readings and connection tests use one text call; conversations use the tool loop.

## Development workflow

- Inspect current changes, callers and tests before editing. Preserve unrelated work.
  Use CodeGraph for symbols and dependencies, `rg` for text and configuration.
- Prefix shell commands with `rtk`. Run examples from the repository root unless noted.
- Each [Rust workspace](docs/development/setup.md) has its own committed lockfile.
  Use the pinned nightly, `--locked`, rustfmt and Clippy with `-D warnings`.
  Return `Result` and map errors to user-facing strings at the UI boundary.
- Follow [extension authoring](extensions/README.md). For live preview:
  `rtk node tool/extension-dev.mjs preview extensions/garmin-health --seed garmin-health --watch`.
  Regenerate signed installers, `roots.json` and the offline catalog with
  `rtk npm --prefix extensions run build`; never edit generated artifacts by hand.
- After changing `apps/nsh-client/App.tsx` or `apps/nsh-client/tsx/`, rebuild the
  mixed test bundle with `rtk node tool/build-native-test-app.mjs`.

## Verification

- Default to `rtk ./tool/check.sh` for the changed scope. Use `--plan` to inspect
  selection, `--ci PHASE` to reproduce a job and `--full` for all non-release checks.
  Before full client verification or release builds, run `rtk bash tool/clean-nsh-build-cache.sh`
  to reclaim build artifacts when the target reaches 80 GiB.
- Follow the [test strategy](docs/testing/strategy.md). Register Rust flows in the owning
  group's `mod.rs`. Pass a single mixed test file to `nsh test` to avoid rerunning Cargo.
- For UI or interaction changes, use [ADB on an Android emulator](docs/testing/strategy.md#android-interaction-checks).
  Exercise the affected flow with synthetic data, inspect screenshots and verify resulting state.
  Emulator and headless checks never close [physical-device gates](docs/testing/device-acceptance.md).
- For [Agent evaluation](docs/testing/agent-evaluation.md), default to local replay:
  `rtk ./tool/check.sh --ci agent-replay`. Obtain explicit approval before a live model
  call or sending evaluation data to an external service.

## Safety boundaries

- Follow the [data policy](docs/architecture/local-first.md): no NaviWealth login, sync
  or backend. Keep plain SQLite in app-private storage and NSH KV for preferences only.
  Encrypt `NWBK` backups with a passphrase. Invalid restores must leave live data intact.
- Keep record proposals editable inline. Require explicit confirmation for records and
  saved memories. Commit business writes with their receipts atomically. Never replay
  tools after restart or restore.
- Keep credentials out of source, logs and backups. Use CI secrets for signing.
- Commit, push or publish only as requested. Keep versions stable during development.
  For an explicit [APK release](docs/operations/release.md), run `rtk ./tool/release.sh`
  from clean `main`. It pushes the release commit; CI signs, tags and publishes.

## Completion criteria

- Update the owning documentation and affected examples. If the index changes,
  regenerate `llms.txt` with `rtk node tool/check-docs.mjs --write`. For documentation
  changes, run `rtk ./tool/check.sh --ci docs` per the [maintenance guide](docs/operations/maintenance.md).
- Review the final diff against the request. Report the result, relevant verification
  and any unmet requirement or blocked check with its next step.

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
