#!/usr/bin/env bash
# The check's step for the hermetic tests of each workspace; arguments go to nextest. CHECK_EXCLUDE names crates whose tests
# are neither built nor run, with a space between.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
begin_left_out
config="$PWD/.config/nextest.toml"
exclude=()
for crate in ${CHECK_EXCLUDE:-}; do exclude+=(--exclude "$crate"); done
# A workspace that has no such crate says so and goes on. The expansion holds for the bash 3.2 of macOS, where an empty array is unset.
each_workspace cargo nextest run --workspace ${exclude[@]+"${exclude[@]}"} --locked --config-file "$config" "$@"
