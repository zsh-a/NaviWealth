#!/usr/bin/env bash
# Local verification and the NSH CI's independently runnable phases.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
app=apps/nsh-client
crates=(navi-storage navi-finance navi-health navi-assistant navi-extensions navi-ocr)
plan=false
mode=changed
base_ref=
workspace=
filter=
phase=

usage() {
  cat <<'HELP'
Usage: ./tool/check.sh [--plan] [--base REF]
       ./tool/check.sh [--plan] --full
       ./tool/check.sh [--plan] --rust WORKSPACE [TEST_FILTER]
       ./tool/check.sh [--plan] --ci PHASE

Default: check changed workspaces and relevant integration paths. Compare HEAD
with the local merge-base of origin/main, include staged, unstaged and untracked
(non-ignored) files; fall back to HEAD^ if origin/main is absent or the tree is
unchanged. --base REF compares to an explicit commit instead (no fetch).

--full  Complete local non-release gates, including Android JVM tests/lint.
        APK assembly remains a separate tool/build-nsh-android-host.sh release.
        Default Rust app checks run library tests and touched flow modules;
        use --full or a named CI phase to exercise all integration flows.
--rust  Format, clippy and tests for one workspace (name or repo-relative path).
        An optional Cargo test filter narrows the tests (not fmt or clippy).
--ci    Run a shared CI phase: app-format, rust-fmt, clippy (or static
        for all three), rust-core, rust-headless, rust-extensions, extensions,
        mixed, store, android-host, docs, catalog or signing.
--plan  Print reproducible commands, without running them.

Use the repository's pinned Rust/NSH, Node dependencies and Android SDK/JDK
when needed. See docs/development/local-development.md and android/README.md.
The checker never regenerates committed installers or mixed test fixtures.
HELP
}

die() { echo "check: $*" >&2; exit 64; }
while (( $# )); do
  case "$1" in
    --help|-h) usage; exit 0 ;;
    --plan) plan=true; shift ;;
    --base) (( $# >= 2 )) || die '--base needs a ref'; base_ref="$2"; shift 2 ;;
    --full) [[ "$mode" == changed ]] || die 'choose one mode'; mode=full; shift ;;
    --rust)
      [[ "$mode" == changed && $# -ge 2 ]] || die '--rust needs one workspace';
      mode=rust; workspace="$2"; shift 2
      if (( $# )) && [[ "$1" != --* ]]; then filter="$1"; shift; fi ;;
    --ci)
      [[ "$mode" == changed && $# -ge 2 ]] || die '--ci needs one phase';
      mode=ci; phase="$2"; shift 2 ;;
    *) die "unknown argument: $1" ;;
  esac
done
[[ -z "$base_ref" || "$mode" == changed ]] || die '--base is only for changed checks'

# GitHub runners do not have rtk. Use it for local commands when available.
command_prefix=()
if command -v rtk >/dev/null 2>&1; then command_prefix=(rtk); fi
run_in() {
  local directory="$1"; shift
  printf '\n+ (cd %q &&' "$directory"
  printf ' %q' "$@"
  printf ')\n'
  if ! $plan; then (cd "$root/$directory" && "${command_prefix[@]}" "$@"); fi
}
run() { run_in . "$@"; }
# Preserve NUL-delimited file names; rtk's default Git formatting is for humans.
git_paths() {
  if command -v rtk >/dev/null 2>&1; then rtk proxy git "$@"; else git "$@"; fi
}

rust_fmt() { run_in "$1" cargo fmt --all -- --check; }
rust_clippy() { run_in "$1" cargo clippy --all-targets --locked -- -D warnings; }
rust_static() { rust_fmt "$1"; rust_clippy "$1"; }
rust_workspace() {
  local ws="$1"; shift
  rust_static "$ws"
  run_in "$ws" cargo test --locked "$@"
}
app_format() {
  run_in "$app" npm run format:check
}
fixture_check() {
  run node tool/build-native-test-app.mjs --check
}
extension_check() {
  # The extension tooling checks sources, tests, signed installers and the
  # offline Store catalog together.
  run_in extensions npm run check
}
mixed_test() {
  local file="$1"
  if [[ "$file" == tests/ui/scale-mixed.test.ts ]]; then
    run_in "$app" env NW_PREVIEW=afu-wl-scale nsh test "$file"
  elif [[ "$file" == tests/ui/*-mixed.test.ts || "$file" == tests/ui/extension-defaults-native.test.ts || "$file" == tests/ui/extension-store-native.test.ts ]]; then
    run_in "$app" nsh test "$file"
  else
    # Other native tests are rendered desktop flows (screenshots, real input).
    run_in "$app" nsh test --target linux "$file"
  fi
}
mixed_all() {
  local file
  for file in "$app"/tests/ui/*-mixed.test.ts "$app"/tests/ui/extension-defaults-native.test.ts "$app"/tests/ui/extension-store-native.test.ts; do
    mixed_test "${file#"$app/"}"
  done
}
docs_links() {
  run node --test tool/tests/check-docs.test.mjs
  run node tool/check-docs.mjs
}
tooling_checks() {
  run node --test tool/tests/check-script.test.mjs
  run env PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tool/tests -p 'test_*.py'
}
run_phase() {
  case "$1" in
    static) app_format; rust_static "$app" ;;
    app-format) app_format ;;
    rust-fmt) rust_fmt "$app" ;;
    clippy) rust_clippy "$app" ;;
    rust-core)
      # All app targets except the separately sharded flow binaries; the
      # package is library-only, so there are no binary unit-test targets.
      run_in "$app" cargo test --locked --no-fail-fast --lib --test backup_file --test extension_export --test extension_store
      run_in "$app" cargo test --locked --doc ;;
    rust-headless)
      run_in "$app" cargo test --locked --test headless
      run python3 tool/assistant-eval.py replay ;;
    rust-extensions) run_in "$app" cargo test --locked --test extension_flows ;;
    extensions) extension_check; fixture_check ;;
    mixed) run_in "$app" nsh check; mixed_all ;;
    store)
      # Public test-only key matching tests/extension_store.rs.
      run_in "$app" env 'NW_EXTENSION_STORE_PUBLIC_KEY=6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=' cargo test --locked --test extension_store -- --ignored ;;
    docs) docs_links; tooling_checks ;;
    android-host)
      run ./tool/build-nsh-android-host.sh runtime
      run ./apps/nsh-client/android/gradlew -p "$app/android" testReleaseUnitTest lintRelease ;;
    signing) run env PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s tool/tests -p test_nsh_signing.py ;;
    catalog)
      run python3 -m pytest tool/asset_catalog/tests
      # Baked catalog is ignored; validation uses the committed CSV inputs.
      run ./tool/build-asset-catalog.sh
      run python3 -m tool.asset_catalog.validate_release ;;
    *) die "unknown CI phase: $1" ;;
  esac
}
full_checks() {
  local crate part
  # Existing threshold-limited cleanup of generated app dev artifacts.
  run bash tool/clean-nsh-build-cache.sh
  run_phase docs
  for crate in "${crates[@]}"; do rust_workspace "crates/$crate"; done
  for part in static rust-core rust-headless rust-extensions extensions mixed store android-host catalog; do run_phase "$part"; done
}
valid_workspace() {
  case "$workspace" in
    nsh-client|naviwealth-app|apps/nsh-client) workspace="$app" ;;
    *)
      local crate
      for crate in "${crates[@]}"; do
        if [[ "$workspace" == "$crate" || "$workspace" == "crates/$crate" ]]; then
          workspace="crates/$crate"; return
        fi
      done
      die "unknown workspace: $workspace" ;;
  esac
}

changed_paths() {
  local base head
  head=$(git_paths rev-parse HEAD)
  if [[ -n "$base_ref" ]]; then
    base=$(git_paths rev-parse --verify "${base_ref}^{commit}") || die "unknown base: $base_ref"
  else
    if ! base=$(git_paths merge-base origin/main HEAD 2>/dev/null); then
      base=$(git_paths rev-parse --verify HEAD^ 2>/dev/null || printf '%s\n' "$head")
    fi
  fi
  # Compare three snapshots independently (both sides of a rename, plus new
  # files). A staged change followed by an unstaged reversal is still visible.
  mapfile -d '' -t paths < <(
    git_paths diff --no-renames --name-only -z "$base" "$head" -- &&
      git_paths diff --no-renames --name-only -z --cached "$head" -- &&
      git_paths diff --no-renames --name-only -z -- &&
      git_paths ls-files --others --exclude-standard -z
  )
  wait "$!"
  if (( ${#paths[@]} == 0 )) && [[ -z "$base_ref" ]] && [[ "$base" == "$head" ]]; then
    if base=$(git_paths rev-parse --verify HEAD^ 2>/dev/null); then
      mapfile -d '' -t paths < <(git_paths diff --no-renames --name-only -z "$base" "$head" --)
      wait "$!"
    fi
  fi
  printf 'Changed scope (base %.12s)\n' "${base:-$head}"
}

changed_checks() {
  local path crate module file
  local -a paths=()
  local app_rust=false app_static=false app_ts=false fixture=false extension=false android=false catalog=false tooling=false replay=false
  local -A touched_crates=() touched_tests=() touched_rust_tests=()
  changed_paths
  for path in "${paths[@]}"; do
    # Ignore prose in a workspace for compile/test selection. Documentation is
    # link-checked below even if only source moves could invalidate its links.
    case "$path" in *.md) continue ;; esac
    case "$path" in
      rust-toolchain.toml|.cargo/*)
        for crate in "${crates[@]}"; do touched_crates[$crate]=1; done
        app_rust=true ;;
      crates/*)
        crate="${path#crates/}"; crate="${crate%%/*}"
        for module in "${crates[@]}"; do
          if [[ "$crate" == "$module" ]]; then touched_crates[$crate]=1; fi
        done
        case "$path" in
          crates/navi-extensions/examples/*) extension=true; app_rust=true ;;
          crates/*/src/*|crates/*/Cargo.toml) app_rust=true ;;
        esac ;;
      third_party/potion-zh-en/*) app_rust=true ;;
      third_party/ppocr-v6-tiny/*) touched_crates[navi-ocr]=1; app_rust=true ;;
      third_party/nsh-engine/*|third_party/market-data-rs/*) app_rust=true; app_ts=true; fixture=true ;;
      "$app"/android/*|tool/build-nsh-android-host.sh) android=true ;;
      tool/assistant-eval.py|"$app"/tests/assistant/assistant_benchmark.rs) replay=true ;;
      "$app"/tests/fixtures/agent_*.rs) replay=true; app_rust=true ;;
      tool/sign-nsh-apk.sh) tooling=true ;;
      "$app"/App.tsx|"$app"/tsx/*|tool/build-native-test-app.mjs)
        app_ts=true; fixture=true; app_rust=true ;;
      "$app"/tests/ui/*-mixed.test.ts|"$app"/tests/ui/*-native.test.ts)
        app_ts=true
        file="${path#"$app/"}"
        [[ -f "$path" ]] && touched_tests[$file]=1 ;;
      "$app"/tests/fixtures/*) app_rust=true; app_ts=true; fixture=true ;;
      "$app"/tests/common/*) app_rust=true ;;
      "$app"/tests/*.rs)
        app_static=true
        module="${path##*/}"; module="${module%.rs}"
        case "$module" in
          headless|extension_flows|backup_file|extension_export|extension_store) touched_rust_tests[$module]=1 ;;
          *) # Match registered module names, not substrings of test bodies.
            if [[ -f "$path" && "$module" != mod ]] &&
              grep -Fxq "mod $module;" "${path%/*}/mod.rs" 2>/dev/null; then
              touched_rust_tests["$module::"]=1
            else app_rust=true; fi ;;
        esac ;;
      "$app"/tests/*.ts) app_ts=true ;;
      "$app"/package*.json|"$app"/nsh.json|"$app"/theme.json) app_ts=true; fixture=true ;;
      # Native module declarations consumed by App.tsx and the shared SDK.
      "$app"/src/lib.rs|"$app"/src/shell/notices.rs|"$app"/src/ui/design.rs|"$app"/src/features/extensions/ui/extension_surfaces/mod.rs|"$app"/src/platform/updates.rs|"$app"/src/extension_host/bridge/hardware.rs|"$app"/src/extension_host/bridge/measurements.rs|"$app"/src/extension_host/bridge/native_pages.rs|"$app"/src/extension_host/runtime/foreground.rs)
        app_rust=true; app_ts=true; fixture=true ;;
      "$app"/Cargo.toml|"$app"/Cargo.lock) app_rust=true; app_ts=true; fixture=true ;;
      "$app"/*) app_rust=true ;;
      extensions/*|tool/build-extensions.mjs|tool/build-extension-store.mjs|tool/build-native-extension.mjs|tool/build-extension-test-fixtures.mjs|tool/extension-dev.mjs|tool/tests/build-extension*.test.mjs|tool/tests/query-queue.test.mjs|tool/tests/extension-dev.test.mjs)
        extension=true; touched_crates[navi-extensions]=1; app_rust=true; fixture=true ;;
      tool/asset_catalog/*|tool/build-asset-catalog.sh|.github/workflows/securities-catalog.yml) catalog=true ;;
      tool/check.sh|tool/ci-plan.py|tool/release*|tool/publish-nsh-release.sh|tool/tests/check-script.test.mjs|tool/tests/test_*.py|.github/*)
        tooling=true ;;
    esac
  done
  docs_links
  if $tooling; then tooling_checks; fi
  if $catalog; then run_phase catalog; fi
  if $extension; then extension_check; fi
  for crate in "${crates[@]}"; do
    if [[ -n "${touched_crates[$crate]+yes}" ]]; then rust_workspace "crates/$crate"; fi
  done
  if $app_ts; then app_format; run_in "$app" nsh check; fi
  if $fixture; then fixture_check; fi
  if $app_rust || $app_static; then
    rust_static "$app"
    if $app_rust; then run_in "$app" cargo test --locked --lib; fi
    for module in "${!touched_rust_tests[@]}"; do
      case "$module" in *::) run_in "$app" cargo test --locked "$module" ;; *) run_in "$app" cargo test --locked --test "$module" ;; esac
    done
  fi
  for file in "${!touched_tests[@]}"; do mixed_test "$file"; done
  if $replay; then run python3 tool/assistant-eval.py replay; fi
  if $android; then run_phase android-host; fi
}

case "$mode" in
  full) full_checks ;;
  rust)
    valid_workspace
    if [[ -n "$filter" ]]; then rust_workspace "$workspace" "$filter"; else rust_workspace "$workspace"; fi ;;
  ci)
    if [[ -n ${GITHUB_STEP_SUMMARY:-} ]]; then
      printf 'Reproduce locally: `./tool/check.sh --ci %s`\n' "$phase" >> "$GITHUB_STEP_SUMMARY"
    fi
    run_phase "$phase" ;;
  changed) changed_checks ;;
esac
if ! $plan; then printf '\nVerification passed (%s).\n' "$mode"; fi
