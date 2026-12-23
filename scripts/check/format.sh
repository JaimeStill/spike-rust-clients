#!/usr/bin/env bash
# The check's step for formatting, in each workspace, and for what a test presses by hand, scripts/check/keys.sh.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
"$(dirname "$0")/keys.sh"
each_workspace cargo fmt --all --check
