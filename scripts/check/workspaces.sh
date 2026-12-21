# shellcheck shell=bash
# Sourced by each step of the check: runs a command in each Cargo workspace, platform first.
# See context/decisions/0008-foundation-corrections.md
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit
# Both workspaces build into one target folder. Named here by its whole path, since the one each workspace's
# .cargo/config.toml names, ../target, keeps its `..` in every path beneath it, and a Unix socket's path in a test
# has room for about 107 bytes. `pwd -W` gives Windows its own form of the path.
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$(pwd -W 2>/dev/null || pwd)/target}"
export CARGO_TARGET_DIR

# Runs "$@" in native/, then in mikoshi/, and stops at the first that fails.
each_workspace() {
  local workspace
  for workspace in native mikoshi; do
    echo "== $workspace: $*" >&2
    (cd "$workspace" && "$@")
  done
}
