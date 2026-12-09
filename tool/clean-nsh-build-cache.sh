#!/usr/bin/env bash
# Reclaim versioned app/host debug builds without discarding dependency builds.
set -euo pipefail
repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_dir/apps/nsh-client"

force=false
dry_run=()
for arg in "$@"; do
  case "$arg" in
    --force) force=true ;;
    --dry-run) dry_run+=(--dry-run) ;;
    *) echo 'usage: clean-nsh-build-cache.sh [--force] [--dry-run]' >&2; exit 64 ;;
  esac
done

[[ -d target ]] || exit 0
size_kib=$(du -sk target | cut -f1)
limit_kib=$((80 * 1024 * 1024))
echo "NSH target: $((size_kib / 1024 / 1024)) GiB (cleanup threshold: 80 GiB)"
if ! $force && ((size_kib < limit_kib)); then
  exit 0
fi

# Cargo owns artifact layout and locking. Both workspaces use the same target;
# explicitly select that directory and the dev profile.
clean=(cargo clean --offline --profile dev --target-dir "$PWD/target" --config "build.build-dir='$PWD/target'" "${dry_run[@]}")
clean_dev() {
  "${clean[@]}" "$@" --locked -p naviwealth-app
  if [[ -f .nsh/rust/Cargo.toml ]]; then
    # NSH owns this generated workspace and may refresh its local lockfile.
    "${clean[@]}" "$@" --manifest-path .nsh/rust/Cargo.toml --workspace
  fi
}
clean_dev
for triple in aarch64-linux-android x86_64-linux-android; do
  if [[ -d target/$triple/debug ]]; then
    clean_dev --target "$triple"
  fi
done

du -sh target
