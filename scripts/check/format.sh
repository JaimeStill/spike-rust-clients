#!/usr/bin/env bash
# The check's step for formatting, in each workspace, for what a test presses by hand, scripts/check/keys.sh,
# for apostrophes, scripts/check/apostrophes.sh, and for tests that are ignored and that nothing runs, scripts/check/ignored.py.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
"$(dirname "$0")/keys.sh"
"$(dirname "$0")/apostrophes.sh"
python3 -I scripts/check/ignored.py
each_workspace cargo fmt --all --check
