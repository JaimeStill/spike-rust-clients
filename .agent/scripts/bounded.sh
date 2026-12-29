#!/usr/bin/env bash
# The one owner of heavy work on this machine: builds, tests, mutants, captures. One at a time in each of two lanes, by
# locks that every worktree shares, within a time, and within a memory that leaves the rest to the person at the
# machine. When the memory is passed, the kernel kills a process of this run and none of the person's, and the run goes
# on if it can.
# What the command started ends with it: systemd holds all of it in one scope, whatever process group it is in, and the
# lock is let go only after that.
#
# On 2026-12-22 a mutant that sent empty pieces for ever took all 30 GB in a minute, and the system closed the
# person's programs, since a run was bounded in time and not in memory.
#
# Beside it stands a light lane, for what is small: 4 GiB and two minutes, with a lock of its own, so that a test of one
# crate doesn't wait for a whole check. There, passing the memory ends the run. On 2026-12-24, 284 of 402 runs were that
# small, and 79 long ones held the lock for 268 of the 397 minutes. One run is let in at a time, and counts what the
# other lane's may still take.
#
# usage: .agent/scripts/bounded.sh [--light | --alone] [--limit SECONDS] COMMAND [ARGUMENT...]
#   --light takes the light lane. A run that passes its memory or its time is ended: it belongs in the other.
#   Tests that run for long go to another machine by remote.sh, where one is named. A whole check is CI's.
#   --alone takes both, for what measures time. A run inside a bounded one keeps that one's lane, whatever it asks.
#   SECONDS bounds the command once the lock is held, 1800 unless given; the wait for the lock, an hour, is apart.
#   Where another machine is named, the build lane refuses more than 1800, with exit 2: others wait for it. --alone may
#   have more. Once somebody has waited for five minutes, the run in the lane says so on its stderr, once.
#   Called by a command it already bounds, it runs the new one as it is, so that a wrapped script may use it too.
#   --help prints this, and waits for nothing.
#   Each run adds a line to mikoshi-runs.tsv beside the locks: when it asked, its lane, the seconds it waited, the
#   seconds it ran, or nothing where it never did, and its exit. The last 10,000 or so are kept.
#   A target folder serves one tree. Where CARGO_TARGET_DIR names one that another tree's build is in, it doesn't run, with
#   exit 2. A folder named only within COMMAND isn't seen.
#   exit 75: it didn't run, for the lock was held or too little memory was free. 124: the time ran out.
#   Otherwise the command's own; 137 when the command itself was killed, mostly for its memory.
set -euo pipefail
usage() { sed -n '/^# usage:/,/^set /{/^#/p}' "$0"; }
lane=build
limit=1800
# In GiB. A build of everything took 6 at its most, measured on 2026-12-22.
memory=${BOUNDED_MEMORY:-12}
case "${1:-}" in
  --light) lane=light limit=120 memory=4; shift ;;
  --alone) lane=alone; shift ;;
  --help | -h) usage; exit 0 ;;
esac
if [ "${1:-}" = --limit ]; then
  # The light lane's time is at most its own.
  [ "$lane" = light ] && [ "${2:?--limit takes seconds}" -gt "$limit" ] || limit=${2:?--limit takes seconds}
  shift 2
fi
[ $# -gt 0 ] || { usage >&2; exit 2; }

# Cargo tells one tree's crates from another's by their dates alone: in one target folder, a build may take the other
# tree's crate for its own. The tree at hand is the nearest folder above with Cargo's settings, as a copy has no git of
# its own. A tree's own target/ is known by where it stands, and any other folder by the name of its tree in it.
# Cargo's build.build-dir would end the fault by construction, each tree building within itself. But copy-work.sh empties
# a copy each time, which would then build from nothing, unless every script that uses one set a second variable.
tree=$(pwd -P)
while [ "$tree" != / ] && [ ! -f "$tree/.cargo/config.toml" ]; do tree=$(dirname "$tree"); done
builds=$(realpath -m "${CARGO_TARGET_DIR:-$tree/target}")
keep_to_one_tree() {
  local of=${builds%/target}
  [ "$tree" != / ] || return 0
  if [ ! -f "$of/.cargo/config.toml" ]; then
    # Cargo tags only a folder that it makes itself, and worktree.sh knows a build's folder by the tag.
    [ -d "$builds" ] || { mkdir -p "$builds" && echo "Signature: 8a477f597d28d172789f06886806bc55" >"$builds/CACHEDIR.TAG"; }
    # Before the run, whole, and never over another's: of two trees that begin at once, one has the folder. One that is
    # empty was cut short, and counts as none.
    if [ ! -s "$builds/built-from" ]; then
      echo "$tree" >"$builds/built-from.$$"
      find "$builds" -maxdepth 1 -name built-from -empty -delete
      ln "$builds/built-from.$$" "$builds/built-from" 2>/dev/null || true
      rm -f "$builds/built-from.$$"
    fi
    of=$(<"$builds/built-from")
  fi
  [ "$of" = "$tree" ] && return
  echo "bounded: $builds holds the build of $of, whose crates Cargo could take for those of $tree; give this tree a CARGO_TARGET_DIR of its own, or remove that folder if its tree was moved or is gone; it didn't run" >&2
  return 2
}
keep_to_one_tree
[ -z "${BOUNDED:-}" ] || exec timeout --kill-after=10 "$limit" "$@"

locks="$(git rev-parse --path-format=absolute --git-common-dir)"
if [ "$lane" = build ] && [ "$limit" -gt 1800 ] && [ -s "$(dirname "$locks")/.agent/remote-host" ]; then
  echo "bounded: $limit s is too long for the build lane, which others wait for; a long run goes by remote.sh, and a series takes the lane once for each of its runs; it didn't run" >&2
  exit 2
fi
spare=2
policy="continue"
[ "$lane" != light ] || policy="kill"
lock="$locks/mikoshi-build.lock" other="$locks/mikoshi-light.lock"
[ "$lane" != light ] || { lock="$locks/mikoshi-light.lock" other="$locks/mikoshi-build.lock"; }
runs="$locks/mikoshi-runs.tsv"
asked=$EPOCHSECONDS began=
note() {
  local code=$?
  printf '%s\t%s\t%s\t%s\t%s\n' "$asked" "$lane" $((${began:-$EPOCHSECONDS} - asked)) "${began:+$((EPOCHSECONDS - began))}" "$code" \
    >>"$runs" || true
  # Its last 10,000 lines are kept. A line that the other lane adds just then may be lost.
  [ "$(wc -l <"$runs")" -le 11000 ] || { tail -n 10000 "$runs" >"$runs.$$" && mv "$runs.$$" "$runs"; } || true
}
trap note EXIT
refuse() { echo "bounded: $1; it didn't run" >&2; exit 75; }
exec 9>"$lock"
flock -w 3600 9 || refuse "$(basename "$lock") stayed held for an hour"
# The build's lock is always taken first, so two that want both can't wait for each other. What waits for the second
# doesn't keep the first, should this script be killed meanwhile.
if [ "$lane" = alone ]; then
  exec 8>"$other"
  flock -w 600 8 9>&- || refuse "the light lane stayed held for ten minutes"
fi

# The scope is named by the lock, so whoever holds the lock may end what is left in it, by a run that was itself killed.
unit_of() { echo "mikoshi-build-$(sha256sum <<<"$1" | cut -c1-12).scope"; }
unit=$(unit_of "$lock")
keep_to_one_tree # again: the folder may have been removed during the wait, as the sentence tells people to
end() { timeout 20 systemctl --user stop "$unit" 2>/dev/null || true; }
end
teller=
trap 'note; end; [ -z "$teller" ] || kill "$teller" 2>/dev/null || true' EXIT
trap 'exit 143' TERM
trap 'exit 130' INT

# One run is let in at a time, until its scope stands: of two that start together, the later sees the earlier.
exec 7>"$locks/mikoshi-admission.lock"
flock -w 200 7 8>&- 9>&- || refuse "another run was being let in for 200 seconds"
meminfo=${BOUNDED_MEMINFO:-/proc/meminfo} # for this script's tests
# What the other lane's run may still take of its memory, in GiB, rounded up. A run that is ending still counts, and one
# of which systemd doesn't say what it took counts whole.
owed() {
  timeout 10 systemctl --user show "$(unit_of "$other")" -p ActiveState -p MemoryMax -p MemoryCurrent | awk -F= '
    { of[$1] = $2 }
    END {
      if (of["ActiveState"] == "") exit 1
      runs = of["ActiveState"] !~ /^(inactive|failed)$/ && of["MemoryMax"] ~ /^[0-9]+$/
      left = of["MemoryMax"] - of["MemoryCurrent"]
      print (runs && left > 0 ? int(left / 1073741824) + 1 : 0)
    }'
}
# Too little memory beside the other lane's run is waited for, for as long as a light run lasts.
for tries in $(seq "${BOUNDED_TRIES:-130}" -1 0); do
  taken=$(owed) || refuse "systemd doesn't say what the other lane takes"
  free=$(($(awk '/^MemAvailable:/ { print int($2 / 1048576) }' "$meminfo") - taken))
  [ "$free" -lt $((memory + spare)) ] || break
  [ "$taken" -gt 0 ] && [ "$tries" -gt 0 ] ||
    refuse "$free GiB is free beside what the other lane may take, and $1 may take $memory with $spare to spare"
  sleep 1
done
# No swap: what is swapped out to make room is the person's programs. It is waited for, and not run in the foreground,
# so that a signal is answered at once. RuntimeMaxSec is the time's bound on what timeout can't reach.
# systemd would put its own values for each $NAME, and $ for $$, in the command it is given: it is told not to.
# A shell starts such a job deaf to INT and QUIT, so env gives them back.
export BOUNDED=1
began=$EPOCHSECONDS
ulimit -c 0
systemd-run --user --scope --quiet --collect --expand-environment=no --unit="$unit" -p MemoryMax="${memory}G" -p MemorySwapMax=0 \
  -p OOMPolicy="$policy" -p RuntimeMaxSec=$((limit + 20)) -p TimeoutStopSec=10 \
  env --default-signal=INT,QUIT nice timeout --kill-after=10 "$limit" "$@" <&0 9>&- 8>&- 7>&- &
run=$!
# Until the scope stands, or the run is already over.
for _ in $(seq 100); do
  kill -0 "$run" 2>/dev/null || break
  ! timeout 10 systemctl --user is-active --quiet "$unit" || break
  sleep 0.05
done
exec 7>&-
# Says once on this run's stderr that others wait, when one has for BOUNDED_PATIENCE seconds. Who waits is
# a flock that has the lane's lock as its 9, and that began as the wait did. /proc/locks names none inside a container.
tell_of_waiting() {
  local patience=${BOUNDED_PATIENCE:-300} pid age ages longest
  while kill -0 "$run" 2>/dev/null; do
    # Not to hold what the run's output is read by, once the run is over.
    sleep $((patience / 10 + 1)) >/dev/null 2>&1
    ages=()
    for pid in $(pgrep -x flock); do
      [ "/proc/$pid/fd/9" -ef "$lock" ] || continue
      # One that has its lane by now is gone.
      age=$(ps -o etimes= -p "$pid" | tr -d ' ') || continue
      ages+=("$age")
    done
    longest=$(printf '%s\n' "${ages[@]}" | sort -n | tail -n 1)
    [ "${longest:-0}" -ge "$patience" ] || continue
    echo "bounded: waiting for this lane: ${#ages[@]}, the first for $longest s; if this is a series, end it after the run at hand, and take the lane once for each" >&2
    return
  done
}
# It speaks on stderr alone. Were stdout left to it, who reads a killed run would wait until it wakes.
tell_of_waiting <&- >/dev/null 7>&- 8>&- 9>&- &
teller=$!
wait "$run"
