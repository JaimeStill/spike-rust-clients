#!/usr/bin/env bash
# Refuses anything beneath the toolkit but accesskit and the router, whatever its features.
# See context/decisions/0002-foundation.md
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
found="$(cargo tree --locked --package native-toolkit --all-features --edges normal,build,dev --target all \
  --depth 1 --prefix none --format '{p}' | tail -n +2 | cut -d' ' -f1 | sort -u | xargs)"
if [ "$found" != "accesskit native-router" ]; then
  echo "lint-toolkit: native-toolkit depends on '$found', and may on accesskit and native-router alone" >&2
  exit 1
fi
