# shellcheck shell=bash
# Sourced by each step of the check: runs a command in each Cargo workspace, platform first. Both build into the
# target folder that .cargo/config.toml names at the top.
# See docs/decisions/0008-foundation-corrections.md
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit

# A warning of rustdoc fails the docs step, whole or layered: a link in what is documented that leads nowhere, or from
# what is public to what isn't.
export RUSTDOCFLAGS="${RUSTDOCFLAGS:-} -D warnings"

# Runs "$@" in native/, then in mikoshi/, whether the first failed or not, and fails if either did: a failure in one
# doesn't hide what the other has to say. The first failure's code is kept: 137 says that the run was killed.
each_workspace() {
  local workspace failed=
  for workspace in native mikoshi; do
    echo "== $workspace: $*" >&2
    (cd "$workspace" && "$@") || failed=${failed:-$?}
  done
  return "${failed:-0}"
}
