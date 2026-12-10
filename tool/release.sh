#!/usr/bin/env bash
# Prepare one Android release commit; CI owns the signed release and tag.
set -euo pipefail
exec python3 "$(dirname "${BASH_SOURCE[0]}")/release.py" prepare "$@"
