# Local Development Guide

Environment setup for the NSH native client, Rust domain crates, TypeScript extensions and Android debugging.

## Rust Workspaces

Both Rust toolchain files pin `nightly-2026-12-10`, including `rustfmt` and
`clippy`; `apps/nsh-client/rust-toolchain.toml` also includes Android targets
(`aarch64-linux-android` for devices and `x86_64-linux-android` for emulators).
Update both pins together in a verified toolchain-upgrade commit. The Cargo
lockfiles pin dependencies, including pi-rust.

There is no root `Cargo.toml`—each crate is an independent Cargo workspace. Keep
each `Cargo.lock` committed. Install the selected toolchain with
`rustup toolchain install` from the workspace.

## Quick Verification

Run from the repository root:

```bash
./tool/check.sh --plan                   # show the changed-scope commands
./tool/check.sh                          # relevant local checks
./tool/check.sh --rust navi-finance trade # focused crate tests + fmt/Clippy
./tool/check.sh --ci rust-assistant       # Assistant and shell flows
./tool/check.sh --ci rust-business        # remaining native flows
./tool/check.sh --ci agent-replay         # 450 synthetic cases, no live model
./tool/check.sh --full                   # complete local gates (no APK assembly)
```

The default compares the local branch with its `origin/main` merge base,
including staged, unstaged and untracked changes; on clean, up-to-date `main`
it checks the last commit. Use `--base REF` to review another range. It performs
quick checks and targeted tests. For the same input paths, CI uses the same
[planner](../../tool/ci/plan.py) to select whole jobs. To inspect CI selection
for commits only, run `python3 tool/ci/plan.py --base origin/main`. A missing
CI base runs all checks; an invalid explicit local base stops with an error.
The checker reports exact commands and never regenerates committed installers or
fixtures silently. Use the package/build commands below to refresh those inputs.
The verification and release tooling uses Bash, Python 3.11+, Node.js 24, Git
and `jq`; release status and retry commands use the GitHub CLI.

Dependency updates should be explicit `cargo update` commits reviewed with their lockfile diffs.

## TypeScript Extensions & Mixed App Tooling

Extension development uses Node.js 24 and the pinned **NSH 0.9.0** CLI.
Check `nsh --version` before compiling. NSH 0.9 separates CLI upgrades
(`nsh upgrade`) from app module updates (`nsh update`); use the tagged
installer in the [0.9.0 release](https://github.com/longbridge/nsh/releases/tag/v0.9.0)
when installing the exact project pin.

```bash
npm ci --prefix extensions --ignore-scripts --no-audit
npm --prefix extensions run build          # compile & sign installers + offline Store catalog
npm --prefix extensions run check          # Biome, types, tooling tests & installer freshness
node tool/extension-dev.mjs preview extensions/garmin-health --seed garmin-health --watch
```

For `apps/nsh-client/` mixed TSX files (`App.tsx`, `tsx/`, `tests/ui/*.test.ts`):

```bash
npm ci --prefix apps/nsh-client --ignore-scripts --no-audit
npm --prefix apps/nsh-client run format:check
node tool/build-native-test-app.mjs --check   # rebuild without --check after App.tsx/tsx edits
```

See [Extension Development](../../extensions/README.md) and [`apps/nsh-client/README.md`](../../apps/nsh-client/README.md).

## Linux & Android System Prerequisites

- **Linux:** Clang/libclang for Rust and headless tests. For the rendered desktop host also install GTK 4 and GStreamer development packages (Ubuntu: `clang libclang-dev libgtk-4-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev`).
- **Android packaging:** JDK 17, Android SDK, NDK and NSH 0.9.0 CLI matching the pinned versions in `.github/workflows/nsh-client.yml`.

### NSH Android Debugging from WSL2 (Emulator on Windows)

Cross-compile in WSL2 while running the emulator—and therefore the `adb` server—on Windows over WSL2 mirrored networking loopback (`wslinfo --networking-mode` must print `mirrored`).

One-time setup:
- **Windows:** Android Studio → Device Manager → create an API 35+ **Google APIs x86_64** AVD (not Google Play, which hides `adb root`) and launch it before running `adb` from WSL.
- **WSL:** Install JDK 17 and Android SDK components (`cmdline-tools/latest`, `platform-tools`, `platforms;android-35`, `build-tools;35.0.1`, `ndk;27.2.12479018`) matching `.github/workflows/nsh-client.yml`. Export `JAVA_HOME`, `ANDROID_HOME`, `ANDROID_SDK_ROOT`, `ANDROID_NDK_HOME` and add `$JAVA_HOME/bin`, `$ANDROID_HOME/platform-tools` and `$ANDROID_HOME/cmdline-tools/latest/bin` to `PATH` in `~/.zshenv`.
- Run `nsh component add android` to install the NSH Android runtime.

Daily loop from `apps/nsh-client/`:

```sh
adb devices                                       # lists emulator-5554 over loopback
nsh run --target android                          # generic dev host (no BLE handlers)
bash ../../tool/build-nsh-android-host.sh debug   # app-owned arm64 BLE host (.bledev side-by-side)
adb logcat
```

Known pitfalls:
- **Keep `adb` server on Windows.** A WSL-side `adb start-server` hangs under mirrored networking and blocks port 5037. Kill lingering WSL servers with `pgrep -x adb | xargs -r kill`, or connect explicitly with `adb -H 127.0.0.1 -P 5037 devices`.
- **Non-interactive shells skip `~/.zshenv`:** Scripts must export `JAVA_HOME` / `ANDROID_*` explicitly (otherwise `apksigner: exec: java: not found`).
- **Let NSH configure Android linking:** Bare `cargo check --target x86_64-linux-android` fails in `cc-rs` without NSH's NDK environment; use `nsh` or `tool/build-nsh-android-host.sh`.
- **ABI compatibility:** The app-owned BLE host is `arm64-v8a`-only; an x86_64 emulator requires arm64 translation (`ro.product.cpu.abilist`). The `.bledev` debug package keeps production app data separate.
- **Evidence boundary:** Emulator runs cover UI and flow debugging; physical-device roadmap gates still require real hardware.

## Cargo Configuration & Diagnostics

- `.cargo/config.toml` enables backtraces and first-party debug logs while respecting `RUST_BACKTRACE` and `RUST_LOG`, and keeps line-table debug info to limit disk usage.
- For full debugger variable inspection in `apps/nsh-client/`, run `cargo --config 'profile.dev.package.naviwealth-app.debug=2' build` (or `CARGO_PROFILE_DEV_DEBUG=2` in other workspaces).
- Cargo resolves `.cargo/config.toml` and `rust-toolchain.toml` from the **current working directory**, not `--manifest-path`. Enter the crate workspace when you need its workspace-specific toolchain.
- Avoid global linker flags or `target-cpu=native`; optional `RUSTC_WRAPPER=sccache` is supported locally.

### NSH test and build cache

The native client links the shared app into five integration test binaries:
`headless`, `extension_flows`, `backup_file`, `extension_export`, and
`extension_store`. Register each Rust flow in its group’s `mod.rs`. The `assistant`,
`recording`, `health`, `ledger` and `shell` groups belong to `headless`;
`packages` belongs to `extension_flows`. Mixed TSX flows live in `tests/ui/`.
The local `--ci rust-headless` aggregate runs the whole binary and Agent replay.
CI instead runs `rust-assistant` (Assistant and shell), `rust-business` (its
complement) and `agent-replay` in parallel. The replay driver runs only the
ignored benchmark groups and rejects missing or duplicate cases. Use
`--ci rust-extensions` for the separate package flows.
The docs CI phase also checks group registration and dependency boundaries
(`python3 -m unittest tool.tests.test_architecture`).
The share-backed flows and signed Store checks retain separate processes.
From `apps/nsh-client/`, run a single flow module with
`cargo test --locked --test headless capture::` or
`cargo test --locked --test extension_flows extension_review_overview::`.

Before a local full client verification or release build, run from the repository root:

```sh
bash tool/clean-nsh-build-cache.sh           # clean if target reaches 80 GiB
bash tool/clean-nsh-build-cache.sh --force --dry-run # inspect the cleanup without deleting artifacts
bash tool/clean-nsh-build-cache.sh --force   # reclaim app/host dev artifacts now
```

The script uses Cargo's package/workspace cleanup to remove accumulated native
app and generated NSH host builds, including their current dev artifacts. The
next build recompiles those packages, reusing available dependency caches.
Release artifacts, the `.nsh/` APK staging directory and app data are retained.
Run cleanup between builds. If host dependency artifacts themselves become
too large, `cargo clean --profile dev` from `apps/nsh-client/` resets the
entire host dev cache.
