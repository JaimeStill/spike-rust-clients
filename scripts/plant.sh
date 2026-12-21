#!/usr/bin/env bash
# Plants one fault, shows it, runs the tests that should see it, and takes the fault out again.
#
# usage: scripts/plant.sh FILE OLD NEW CARGO-TEST-ARGS...
#   OLD must occur in FILE; its first occurrence becomes NEW. The tests run under the shared build lock.
#
# The file is put back whatever the tests do, and touched, since cargo trusts a source file's time and the one put back
# is older than the build with the fault: without the touch the next run would still test the fault.
set -euo pipefail
[ $# -ge 3 ] || { sed -n '4,5p' "$0" >&2; exit 2; }
file=$1 old=$2 new=$3
shift 3
kept="$(mktemp "${TMPDIR:-.agent/tmp}/plant.XXXXXX")"
cp "$file" "$kept"
restore() { cp "$kept" "$file"; touch "$file"; rm -f "$kept"; }
trap restore EXIT
python3 -I - "$file" "$old" "$new" <<'PY'
import sys
path, old, new = sys.argv[1:]
text = open(path).read()
if old not in text:
    sys.exit(f"plant: the fault's place isn't in {path}")
open(path, "w").write(text.replace(old, new, 1))
PY
diff "$kept" "$file" || true
timeout 1200 flock "$(git rev-parse --git-common-dir)/mikoshi-build.lock" cargo test -j 8 "$@" 2>&1 |
  grep -E '^test .*(FAILED|ok)$|^test result' | sort -u || true
