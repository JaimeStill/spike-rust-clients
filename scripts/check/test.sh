#!/usr/bin/env bash
# The check's step for the hermetic tests of each workspace; arguments go to nextest.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
begin_left_out
config="$PWD/.config/nextest.toml"
each_workspace cargo nextest run --workspace --locked --config-file "$config" "$@"
