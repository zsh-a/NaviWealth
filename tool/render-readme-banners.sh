#!/usr/bin/env bash
# Render the two GitHub headers using the current app icon and Android screenshots.
set -euo pipefail

cd "$(dirname "$0")/.."
profile=$(mktemp -d)
trap 'rm -rf "$profile"' EXIT

render() {
  "${CHROME_BIN:-chromium}" --headless --disable-gpu --disable-background-networking \
    --no-first-run --no-default-browser-check --user-data-dir="$profile" \
    --hide-scrollbars --force-device-scale-factor=1 --window-size=1600,740 \
    --screenshot="$PWD/docs/assets/readme/$2.png" "file://$PWD/tool/readme-banner.html#$1"
}

render zh banner
render en banner-en
