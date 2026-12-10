# Local Development Guide

Environment setup for the NSH native client, Rust domain crates, TypeScript extensions and Android debugging.

## Rust Workspaces

The repository uses the rolling `nightly` channel in `rust-toolchain.toml`, matching the NSH client. It installs `rustfmt` and `clippy` with the minimal profile; `apps/nsh-client/rust-toolchain.toml` adds Android targets (`aarch64-linux-android` for devices and `x86_64-linux-android` for emulators).

To refresh nightly locally, run `rustup update nightly`. For an exact compiler reproduction, record `rustc -Vv` and select the dated toolchain with `cargo +nightly-YYYY-MM-DD`. Pinned `pi-rust` sources resolve from committed lockfiles.

There is no root `Cargo.toml`—each crate is an independent Cargo workspace. Keep each workspace's `Cargo.lock` committed and use `--locked`:

```bash
rustup toolchain install
rustup show active-toolchain

for manifest in \
  crates/navi-storage/Cargo.toml \
  crates/navi-finance/Cargo.toml \
  crates/navi-health/Cargo.toml \
  crates/navi-assistant/Cargo.toml \
  crates/navi-extensions/Cargo.toml \
  crates/navi-ocr/Cargo.toml \
  apps/nsh-client/Cargo.toml; do
  cargo fmt --manifest-path "$manifest" --all -- --check
  cargo clippy --manifest-path "$manifest" --all-targets --locked -- -D warnings
  cargo test --manifest-path "$manifest" --locked
done
```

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

For `apps/nsh-client/` mixed TSX files (`App.tsx`, `tsx/`, `tests/*.test.ts`):

```bash
npm ci --prefix apps/nsh-client --ignore-scripts --no-audit
npm --prefix apps/nsh-client run format:check
node tool/build-native-test-app.mjs --check   # rebuild without --check after App.tsx/tsx edits
```

See [Extension Development](../../extensions/README.md) and [`apps/nsh-client/README.md`](../../apps/nsh-client/README.md).

## Linux & Android System Prerequisites

- **Linux desktop host (GTK/headless tests):** Clang/libclang, GTK 4 and GStreamer development packages (Ubuntu: `clang libclang-dev libgtk-4-dev libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev`).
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
`extension_store`. Add new flow files as modules of `tests/headless.rs` or
`tests/extension_flows.rs`, rather than adding another standalone test target.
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
