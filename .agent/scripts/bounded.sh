#!/usr/bin/env bash
# The one owner of heavy work on this machine: builds, tests, mutants, captures. One at a time, by the build lock that
# every worktree shares, within a time, and within a memory that leaves the rest to the person at the machine. What
# passes the memory is killed alone. On 2026-12-22 a mutant that sent empty pieces for ever took all 30 GB in a
# minute, and the system closed the person's programs, since a run was bounded in time and not in memory.
#
# usage: .agent/scripts/bounded.sh [--limit SECONDS] COMMAND [ARGUMENT...]
#   SECONDS bounds the command once the lock is held, 1800 unless given; the wait for the lock, an hour, is apart.
#   Called by a command it already bounds, it runs the new one as it is, so that a wrapped script may use it too.
#   exit 75: it didn't run, for the lock was held or too little memory was free. 124: the time ran out.
#   Otherwise the command's own: one killed for its memory ends by SIGKILL.
set -euo pipefail
limit=1800
if [ "${1:-}" = --limit ]; then
  limit=${2:?--limit takes seconds}
  shift 2
fi
[ $# -gt 0 ] || { sed -n '8,12p' "$0" >&2; exit 2; }
[ -z "${BOUNDED:-}" ] || exec timeout "$limit" "$@"

# In GiB. A build of everything took 6 at its most, measured on 2026-12-22.
memory=${BOUNDED_MEMORY:-12}
spare=2
lock="$(git rev-parse --path-format=absolute --git-common-dir)/mikoshi-build.lock"
exec 9>"$lock"
flock -w 3600 9 || { echo "bounded: the build lock stayed held for an hour; $1 didn't run" >&2; exit 75; }

free=$(awk '/^MemAvailable:/ { print int($2 / 1048576) }' /proc/meminfo)
if [ "$free" -lt $((memory + spare)) ]; then
  echo "bounded: $free GiB is free, and $1 may take $memory with $spare to spare; it didn't run" >&2
  exit 75
fi
# No swap: what is swapped out to make room is the person's programs. The lock isn't handed down (9>&-), so that a
# process the command leaves behind doesn't hold it.
export BOUNDED=1
ulimit -c 0
systemd-run --user --scope --quiet --collect -p MemoryMax="${memory}G" -p MemorySwapMax=0 \
  nice timeout --kill-after=10 "$limit" "$@" 9>&-
