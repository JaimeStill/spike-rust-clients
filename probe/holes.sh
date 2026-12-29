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
tests=native-lifecycle/tests/it/child.rs
perl -0pi -e 's/assert_eq!\(came, expected, "\{what\}"\);/if came != expected { println!("THROUGH: {what}: {came}"); }/' "$tests"
grep -q THROUGH "$tests" || { echo "the test isn't changed"; exit 1; }
hole() {
  back
  WAS='(deny default)"' IS="(deny default)$2\"" perl -pi -e 's/\Q$ENV{WAS}\E/$ENV{IS}/' "$confine"
  echo "== $1"
  run native-lifecycle a_child_that_is_confined -- --nocapture || { bad=1; tail -20 out.txt; }
  grep -o 'THROUGH.*' out.txt
}
hole 'none' ''
hole 'list, by what a read of data allows' '(allow file-read-data)'
hole 'rename' '(allow file-write-create file-write-unlink)'
hole 'rename, with what is read' '(allow file-write* file-read-metadata)'
hole 'packet' '(allow network-bind network-outbound)'
hole 'packet, all of the network' '(allow network*)'
hole 'program' '(allow process-fork process-exec*)'
hole 'program, with files read' '(allow process-fork process-exec*)(allow file-read*)(allow sysctl-read)(allow mach-lookup)'
back
exit "$bad"
