# NaviWealth

Start with the [task map](docs/agent-map.md). Before planning, read [product scope](docs/product.md) and [open acceptance checks](docs/acceptance.md). Use [architecture](docs/architecture/overview.md) to place changes.

## Architecture

- One owner, one Android phone. Keep four fixed tabs and one Personal Agent (permanent Main plus topics). Desktop is for development and tests. Stay within product scope.
- Default to [signed TSX extensions](docs/architecture/extensions.md) with `naviwealth-sdk`. The [NSH host](apps/nsh-client/README.md#shell-responsibilities--layout) owns navigation, shared capabilities, system adapters, permissions, confirmation and recovery. Never duplicate extension pages in Rust.
- Keep deterministic calculations in `navi-finance` and `navi-health`. Neither imports the other. Share neutral SQLite primitives through `navi-storage`.
- Use integer minor units and decimal strings, never floats, for accounting. Balance postings per currency. Preserve valuation provenance and manual prices or FX dated the same day or later.
- Keep [Agent orchestration](docs/architecture/agent/overview.md) local. Use pinned pi-rust through `navi-assistant` for bounded, cancellable calls to authorized endpoints. Review and connection checks use one text call; conversations use the tool loop.

## Development

- Inspect changes, callers and tests first. Preserve unrelated work. Use CodeGraph for symbols and dependencies, `rg` for text and configuration. Prefix shell commands with `rtk`. Run examples from the repository root unless noted.
- Follow the [compatibility policy](docs/architecture/overview.md#compatibility-and-data-preservation). Default to one current implementation. Update all callers and remove obsolete code, configuration, tests, fixtures and docs in the same change. Add abstractions, adapters or fallbacks only for a concrete current need.
- Preserve owner data across refactors. Within a generation, migrate the schema forward and keep release versions increasing. For an explicitly approved generation reset, convert older backups offline rather than adding legacy readers to the app.
- Each [Rust workspace](docs/development/setup.md) owns a committed lockfile. Use the pinned nightly, `--locked`, rustfmt and Clippy with `-D warnings`. Return `Result` and map errors to user-facing strings at the UI boundary.
- Follow [extension authoring](extensions/README.md). Regenerate signed installers, `roots.json` and the offline catalog with `rtk npm --prefix extensions run build`; never edit generated files by hand.
- After changing `apps/nsh-client/App.tsx` or `apps/nsh-client/tsx/`, rebuild the mixed fixture with `rtk node tool/build-native-test-app.mjs`.

## Verification

- Default to `rtk ./tool/check.sh`. Use `--plan` to inspect scope, `--ci PHASE` for one job and `--full` for non-release checks. Before full client verification or release builds, run `rtk bash tool/clean-nsh-build-cache.sh` (80 GiB threshold).
- [Register Rust flows](docs/development/testing.md#flow-registration) in the owning group's `mod.rs`. Pass one mixed file to `nsh test`. For UI changes use ADB on an Android emulator with synthetic data, inspect screenshots and verify resulting state. Keep physical-device checks separate.
- [Agent evaluation](docs/development/evaluation.md) defaults to `rtk ./tool/check.sh --ci agent-replay`. Obtain explicit approval before live model calls or sending evaluation data to external services.
- Update the owning docs and examples. After index changes regenerate `llms.txt` with `rtk node tool/check-docs.mjs --write`. For [documentation](docs/development/documentation.md) run `rtk ./tool/check.sh --ci docs`. Review the final diff and report relevant evidence, remaining gaps and next steps.

## Safety and release

- Follow [data policy](docs/architecture/privacy.md): no NaviWealth login, sync or backend. Keep plain SQLite in app-private storage and NSH KV for preferences only. Encrypt `NWBK` backups with a passphrase. Invalid restores must leave live data intact.
- Keep proposals editable inline. Require explicit confirmation for records and saved memories. Commit business writes and receipts atomically. Never replay tools on restart or restore.
- Keep credentials out of source, logs and backups. Use CI secrets for signing.
- Commit, push or publish only as requested. Keep versions stable in development. For an explicit [APK release](docs/development/release.md), run `rtk ./tool/release.sh` from clean `main`. It pushes the release commit; CI signs, tags and publishes.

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
