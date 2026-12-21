#!/usr/bin/env bash
# Plants one fault in a copy of the work, shows it, and runs the tests that should see it there.
#
# usage: .agent/scripts/plant.sh FILE OLD NEW CARGO-TEST-ARGS...
#   FILE is relative to the repository's top, in native/ or mikoshi/, whose workspace runs the tests; the first
#   occurrence of OLD in it becomes NEW.
#   exit 0: a test failed, so the fault was seen. 1: every test passed, so it wasn't. 2: no test ran, or the fault
#   didn't build. 3: the script was used wrongly, or a plant is still under way.
#
# The fault never touches the work itself: the work, with what isn't committed yet, is copied to .state/plant/work, and
# that copy builds into its own target folder, .state/plant/t, kept between plants so that each builds only what
# the fault changed. A killed run leaves its fault in the copy alone, which the next run copies over. The build runs
# under the shared build lock, with the caller's toolchain; the copy's mise isn't asked, since it isn't trusted.
set -euo pipefail
[ $# -ge 4 ] || { sed -n '4,8p' "$0" >&2; exit 3; }
file=$1 old=$2 new=$3
shift 3
workspace=${file%%/*}
case "$workspace" in native | mikoshi) ;; *) echo "plant: $file is in neither native/ nor mikoshi/" >&2; exit 3 ;; esac
top=$(git rev-parse --show-toplevel)
lock="$(git rev-parse --git-common-dir)/mikoshi-build.lock"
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
git ls-files -z --cached --others --exclude-standard |
  rsync -a --delete --from0 --files-from=- ./ "$plant/work/"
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
CARGO_TARGET_DIR="$target" timeout 1500 flock "$lock" cargo test -j 8 "$@" >"$log" 2>&1 || status=$?
grep -E '^test .* (FAILED|ok)$' "$log" | sort -u || true
read -r ran failed < <(awk '/^test result:/ { ran += $4 + $6; failed += $6 } END { print ran + 0, failed + 0 }' "$log")
if [ "$ran" -eq 0 ]; then
  grep -E '^error' -A5 "$log" | head -20 >&2 || true
  echo "plant: no test ran (cargo's exit $status), see $log" >&2
  exit 2
elif [ "$failed" -gt 0 ]; then
  echo "plant: seen, $failed of $ran failed"
  exit 0
else
  echo "plant: NOT seen, $ran passed" >&2
  exit 1
fi
