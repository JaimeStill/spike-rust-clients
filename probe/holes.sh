#!/usr/bin/env bash
# Throwaway: puts one hole at a time into the profile, and shows which test falls, and by which try.
set -uo pipefail
sw_vers; xcrun --show-sdk-version
rustup toolchain install 1.100.1 --profile minimal >/dev/null 2>&1
cd "$(dirname "$0")/../native" || exit 1
confine=native-lifecycle/src/child/confine.rs program=native-pdf/src/child.rs
cp "$confine" "$RUNNER_TEMP/confine.rs"; cp "$program" "$RUNNER_TEMP/program.rs"
back() { cp "$RUNNER_TEMP/confine.rs" "$confine"; cp "$RUNNER_TEMP/program.rs" "$program"; touch "$confine" "$program"; }
bad=0
run() { cargo +1.100.1 test --locked -p "$1" "${@:2}" >out.txt 2>&1; }
echo "== without a hole"
for crate in native-lifecycle native-pdf; do
  run "$crate" || { bad=1; echo "FAILED without a hole: $crate"; tail -40 out.txt; }
  grep -E '^test .*(confine|sandbox)|^test result' out.txt
done
hole() {
  local name=$1 rules=$2 want=$3
  back
  WAS='(deny default)"' IS="(deny default)$rules\"" perl -pi -e 's/\Q$ENV{WAS}\E/$ENV{IS}/' "$confine"
  if cmp -s "$confine" "$RUNNER_TEMP/confine.rs"; then echo "NOT PLANTED: $name"; bad=1; return; fi
  if run native-lifecycle a_child_that_is_confined; then echo "NOT CAUGHT: $name"; bad=1; return; fi
  if grep -qE '^error' out.txt && ! grep -q panicked out.txt; then echo "DIDN'T BUILD: $name"; tail -20 out.txt; bad=1; return; fi
  if grep -qE "$want" out.txt; then echo "caught: $name, by: $(grep -oE "$want" out.txt | head -1)"; else echo "CAUGHT BY ANOTHER: $name"; grep -A6 panicked out.txt; bad=1; fi
}
echo "== a hole at a time"
hole 'reading' '(allow file-read-data)' ': read a file$'
hole 'looking for a file' '(allow file-read-metadata)' ': learn that a file is there$'
hole 'making a file' '(allow file-write-create file-write-data)' ': write (a new|to a) file$'
hole 'writing to a file' '(allow file-write-data)' ': write to a file$'
hole 'renaming' '(allow file-write-create file-write-unlink)' ': (write a new|rename a|remove a) file$'
hole 'removing' '(allow file-write-unlink)' ': remove a file$'
hole 'network outward' '(allow network-outbound)' ': join a network$'
hole 'network inward' '(allow network-bind network-inbound)' ': be joined by a network$'
hole 'a packet' '(allow network-bind network-outbound)' ': (join a network|send a packet)$'
hole 'a socket of a program' '(allow network-outbound (remote unix-socket))' ": join a program's socket$"
hole 'a program' '(allow process-fork process-exec*)(allow file-read*)' ': (read a file|start a program)$'
hole 'a second process' '(allow process-fork)' ': (start a program|become two)$'
hole 'a signal' '(allow signal)' ': signal who started it$'
echo "== the answer isn't heeded"
back
perl -pi -e 's/cfg!\(not\(windows\)\) && !is_confined\(\)/{ let _ = is_confined(); false }/' "$program"
if cmp -s "$program" "$RUNNER_TEMP/program.rs"; then echo "NOT PLANTED: answer"; bad=1
elif run native-pdf where_the_system_does_not_confine_it; then echo "NOT CAUGHT: answer"; bad=1
else grep -E '^test .*FAILED|panicked|^error' out.txt; fi
back
exit "$bad"
