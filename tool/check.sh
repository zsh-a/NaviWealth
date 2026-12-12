#!/usr/bin/env bash
# Stable entry point from any working directory.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
exec python3 -B tool/ci/check.py "$@"
