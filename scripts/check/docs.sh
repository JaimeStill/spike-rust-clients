#!/usr/bin/env bash
# The check's step for the documentation of each workspace. A warning fails it: a link that leads nowhere, or from what is
# public to what isn't.
set -euo pipefail
# shellcheck source=scripts/check/workspaces.sh
source "$(dirname "$0")/workspaces.sh"
RUSTDOCFLAGS="${RUSTDOCFLAGS:-} -D warnings" each_workspace cargo doc --workspace --no-deps --locked
