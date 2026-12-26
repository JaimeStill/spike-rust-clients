#!/usr/bin/env bash
# Plants one fault in a copy of the work, shows it, and runs the tests that should see it there.
#
# usage: .agent/scripts/plant.sh [--in WORKSPACE] FILE OLD NEW NEXTEST-ARGS...
#   FILE is relative to the repository's top, in native/ or mikoshi/; the first occurrence of OLD in it becomes NEW.
#   The tests are those of FILE's own workspace, or of WORKSPACE, as where mikoshi's should see a fault in native/.
#   NEXTEST-ARGS are those of `cargo nextest run`, by the check's settings: one that hangs is ended and counts as failed,
#   and a stress test is left out unless they say --ignore-default-filter.
#   exit 0: a test failed, so the fault was seen. 1: the run finished and every test passed, so it wasn't. 2: no test
#   ran, or the fault didn't build. 3: the script was used wrongly, or a plant is still under way. 4: the run didn't
#   finish, for its time, its memory or the build lock, or a test was killed: it says nothing of the fault.
#
# The fault never touches the work itself: the work, with what isn't committed yet, is copied to .state/plant/work by
# copy-work.sh, and that copy builds into its own target folder, .state/plant/t, kept between plants so that each
# builds only what changed. A killed run leaves its fault in the copy alone, which the next run copies over. The build
# runs under the shared build lock, with the caller's toolchain; the copy's mise isn't asked, since it isn't trusted.
set -euo pipefail
workspace=
if [ "${1:-}" = --in ]; then
  workspace=${2:-}
  shift 2 || true
fi
[ $# -ge 4 ] || { sed -n '/^# usage:/,/^#$/p' "$0" >&2; exit 3; }
file=$1 old=$2 new=$3
shift 3
case "${file%%/*}" in native | mikoshi) ;; *) echo "plant: $file is in neither native/ nor mikoshi/" >&2; exit 3 ;; esac
workspace=${workspace:-${file%%/*}}
case "$workspace" in native | mikoshi) ;; *) echo "plant: there is no workspace $workspace" >&2; exit 3 ;; esac
top=$(git rev-parse --show-toplevel)
plant="$top/.state/plant"
# A test's Unix socket lies 21 bytes beneath the target folder (/tmp/iN/instance.sock), and such a path has room for
# 107. Past that every such test fails on its own, and the plant would be "seen" by a fault it never reached.
target="$plant/t"
[ $((${#target} + 21)) -le 107 ] || { echo "plant: $target is too deep for a test's Unix socket beneath it" >&2; exit 3; }
mkdir -p "$plant"
# A backup left by the script before this one means a fault may still be in the work.
left=$(find "$top/.agent/tmp" -maxdepth 1 -name 'plant.??????' 2>/dev/null || true)
[ -z "$left" ] || { printf 'plant: left from a run that ended early, see that the work holds no fault:\n%s\n' "$left" >&2; exit 3; }
exec 9>"$plant/busy"
flock -n 9 || { echo "plant: another plant is under way" >&2; exit 3; }

cd "$top"
.agent/scripts/copy-work.sh "$plant/work" || exit 3
cd "$plant/work"
/usr/bin/python3 -I - "$file" "$old" "$new" <<'PY' || exit 3
import sys
path, old, new = sys.argv[1:]
text = open(path).read()
if old not in text:
    sys.exit(f"plant: the fault's place isn't in {path}")
open(path, "w").write(text.replace(old, new, 1))
PY
diff -u "$top/$file" "$file" || true

log="$plant/log"
status=0
cd "$workspace"
CARGO_TARGET_DIR="$target" "$top/.agent/scripts/bounded.sh" --limit 1500 \
  cargo nextest run --config-file "$top/.config/nextest.toml" --color never --build-jobs 8 --no-fail-fast "$@" >"$log" 2>&1 || status=$?
# One line for each test that failed, by whatever end, from what nextest says again after its summary.
sed -n '/^ *Summary \[/,$p' "$log"
read -r ran passed < <(awk '/^ *Summary \[/ { for (i = 2; i <= NF; i++) { if ($i ~ /^tests?$/) ran = $(i - 1); if ($i ~ /^passed/) passed = $(i - 1) } }
  END { print ran + 0, passed + 0 }' "$log")
failed=$((ran - passed))
# nextest ends with 0 when every test passed, 100 when one didn't, 101 when it didn't build, and 4 when none was run. One
# that the kernel killed, for its memory, may have failed by that alone.
if [ "$status" -eq 100 ] && [ "$failed" -gt 0 ] && ! grep -q '^ *SIGKILL ' "$log"; then
  echo "plant: seen, $failed of $ran failed"
  exit 0
elif [ "$status" -eq 0 ] && [ "$ran" -gt 0 ]; then
  echo "plant: NOT seen, $ran passed" >&2
  exit 1
elif [ "$status" -eq 0 ] || [ "$status" -eq 4 ] || grep -q '^error: could not compile' "$log"; then
  grep -E '^error' -A5 "$log" | head -20 >&2 || true
  echo "plant: no test ran (nextest's exit $status), see $log" >&2
  exit 2
else
  tail -5 "$log" >&2
  echo "plant: the run didn't finish (exit $status) after $ran tests, $failed failed; it says nothing of the fault, see $log" >&2
  exit 4
fi
