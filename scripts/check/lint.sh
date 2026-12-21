#!/usr/bin/env bash
# The check's step for Clippy, every target of each workspace, its warnings failing it.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
each_workspace cargo clippy --workspace --all-targets --locked -- -D warnings
