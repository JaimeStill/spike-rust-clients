#!/usr/bin/env bash
# The stress tests of each workspace, of load, scale and endurance, apart from the suite (STANDARDS C10): nextest's
# stress profile, in release, ignored ones included, since a measure is ignored in a debug build. `mise run stress`
# runs it, and CI on a push to main. A test that passes shows what it measured too, so that main's runs tell a slower
# machine from slower code. Arguments go to nextest.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
config="$PWD/.config/nextest.toml"
each_workspace cargo nextest run --workspace --locked --config-file "$config" --profile stress --run-ignored all \
  --cargo-profile release --no-tests=pass --success-output final "$@"
