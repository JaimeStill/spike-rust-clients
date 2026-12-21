#!/usr/bin/env bash
# The check's step for private details: scripts/lint-private.sh, which the pre-push hook runs too.
set -euo pipefail
exec "$(dirname "$0")/../lint-private.sh"
