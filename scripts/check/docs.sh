#!/usr/bin/env bash
# The check's step for the documentation of each workspace.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
each_workspace cargo doc --workspace --no-deps --locked
