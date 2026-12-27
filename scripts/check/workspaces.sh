# shellcheck shell=bash
# Sourced by each step of the check: runs a command in each Cargo workspace, platform first. Both build into the
# target folder that .cargo/config.toml names at the top.
# See docs/decisions/0008-foundation-corrections.md
cd "$(dirname "${BASH_SOURCE[0]}")/../.." || exit

# A warning of rustdoc fails the docs step, whole or layered: a link in what is documented that leads nowhere, or from
# what is public to what isn't.
export RUSTDOCFLAGS="${RUSTDOCFLAGS:-} -D warnings"

# A test that a machine lacks something for passes, and shows nothing. It writes a line of its name and why into this file,
# and count_left_out, at the step's end, says how many did: so an "all passed" isn't read as more than it is.
begin_left_out() {
  mkdir -p "$PWD/.state"
  CHECK_LEFT_OUT=$(mktemp "$PWD/.state/left-out.XXXXXX")
  export CHECK_LEFT_OUT
  trap count_left_out EXIT
}

count_left_out() {
  if [ -s "$CHECK_LEFT_OUT" ]; then
    echo "== left out, and nothing shown by them: $(wc -l <"$CHECK_LEFT_OUT") tests" >&2
    sort "$CHECK_LEFT_OUT" >&2
  else
    echo "== no test was left out for what this machine lacks" >&2
  fi
  rm -f "$CHECK_LEFT_OUT"
}

# Runs "$@" in native/, then in mikoshi/, whether the first failed or not, and fails if either did: a failure in one
# doesn't hide what the other has to say. The first failure's code is kept: 137 says that the run was killed.
# CHECK_WORKSPACE names one of them, for a job that has only its own half to do. Another name fails, by its missing folder.
each_workspace() {
  local workspace failed=
  for workspace in ${CHECK_WORKSPACE:-native mikoshi}; do
    echo "== $workspace: $*" >&2
    (cd "$workspace" && "$@") || failed=${failed:-$?}
  done
  return "${failed:-0}"
}
